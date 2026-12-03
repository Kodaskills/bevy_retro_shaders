// CRT post-processing effect for Bevy
// Adds barrel distortion, chromatic aberration, vignette, scanlines, and occasional glitches.
// Add `CrtSettings` + `CrtGlitch` to a Camera2d entity to enable.

use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::{
    core_pipeline::{
        schedule::{Core2d, Core2dSystems, Core3d, Core3dSystems},
        tonemapping::tonemapping,
        upscaling::upscaling,
        FullscreenShader,
    },
    prelude::*,
    render::{
        extract_component::{
            ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
            UniformComponentPlugin,
        },
        render_resource::{
            binding_types::{sampler, texture_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        view::{ExtractedView, ViewTarget},
        Render, RenderApp, RenderStartup, RenderSystems,
    },
};

// ─── GPU settings (mirrored exactly in crt.wgsl) ────────────────────────────

/// Add to a Camera2d entity to enable the CRT effect.
/// Glitch fields are updated automatically by `update_crt_glitch` if `CrtGlitch` is also present.
#[derive(Component, Clone, Copy, ExtractComponent, ShaderType, Reflect)]
#[extract_app(RenderApp)]
pub struct CrtSettings {
    /// Screen curvature: 0.0 = flat, ~0.1 = subtle CRT curve
    pub curvature: f32,
    /// Chromatic aberration: 0.0 = none, ~0.015 = visible
    pub chromatic_aberration: f32,
    /// Vignette at edges: 0.0 = none, ~1.0 = very dark
    pub vignette_strength: f32,
    /// Scanline darkness: 0.0 = off, 0.95 = near-black gaps
    pub scanline_strength: f32,
    /// Noise / film grain: 0.0 = clean, ~0.15 = heavy grain
    pub noise_strength: f32,
    // ── glitch state — written each frame by update_crt_glitch ──
    pub glitch_intensity: f32,
    pub glitch_seed: f32,
    /// Bitmask: bit0=horizontal_shift, bit1=rgb_split, bit2=noise, bit3=freeze
    pub glitch_flags: f32,
    // 4 × f32 padding (kept for API stability)
    pub _padding: f32,
    pub _padding2: f32,
    pub _padding3: f32,
    pub _padding4: f32,
    /// Opt-in: any non-zero value also covers the UI drawn on this camera; `0` (default)
    /// leaves the UI crisp. When non-zero, the effect runs in [`CrtCoverUiSystems`] instead of
    /// the pre-UI pass. Input is not remapped: with `curvature` above zero, clicks near the
    /// edges miss the distorted widgets. A `u32` because WGSL uniforms cannot hold `bool`.
    pub cover_ui: u32,
    // 3 × f32 padding → 16 × 4 bytes = 64 bytes (multiple of 16, required by WebGL2)
    pub _padding5: f32,
    pub _padding6: f32,
    pub _padding7: f32,
}

impl Default for CrtSettings {
    fn default() -> Self {
        Self {
            curvature: 0.0,
            chromatic_aberration: 0.01,
            vignette_strength: 0.0,
            scanline_strength: 0.95,
            noise_strength: 0.0,
            glitch_intensity: 0.0,
            glitch_seed: 0.0,
            glitch_flags: 0.0,
            _padding: 0.0,
            _padding2: 0.0,
            _padding3: 0.0,
            _padding4: 0.0,
            cover_ui: 0,
            _padding5: 0.0,
            _padding6: 0.0,
            _padding7: 0.0,
        }
    }
}

// ─── Glitch config (CPU only) ────────────────────────────────────────────────

/// Controls glitch timing and which effects fire. Attach alongside `CrtSettings`.
#[derive(Component, Clone, Reflect)]
pub struct CrtGlitch {
    /// Minimum seconds between glitches
    pub interval_min: f32,
    /// Maximum seconds between glitches
    pub interval_max: f32,
    /// Duration of each burst in seconds
    pub duration: f32,
    /// Peak intensity multiplier (0..1)
    pub intensity: f32,
    /// Enable horizontal band displacement
    pub horizontal_shift: bool,
    /// Enable brutal per-line RGB channel split
    pub rgb_split: bool,
    /// Enable pixel noise / grain
    pub noise: bool,
    /// Enable freeze + jump effect
    pub freeze: bool,
    // internal state
    next_glitch: f32,
    glitch_end: f32,
}

impl Default for CrtGlitch {
    fn default() -> Self {
        Self {
            interval_min: 10.0,
            interval_max: 20.0,
            duration: 0.15,
            intensity: 0.65,
            horizontal_shift: true,
            rgb_split: true,
            noise: true,
            freeze: true,
            next_glitch: 10.0,
            glitch_end: 0.0,
        }
    }
}

impl CrtGlitch {
    pub fn new(intensity: f32, interval_min: f32, interval_max: f32, duration: f32) -> Self {
        Self {
            intensity,
            interval_min,
            interval_max,
            duration,
            horizontal_shift: false,
            rgb_split: false,
            noise: false,
            freeze: false,
            next_glitch: interval_min,
            glitch_end: 0.0,
        }
    }
}

/// Render-world set (in both `Core2d` and `Core3d`) running the CRT pass for cameras with
/// [`CrtSettings::cover_ui`] set. It runs after the core post-process and before upscaling.
/// The crate orders it after Bevy UI (`bevy_ui` feature) and egui (`egui` feature); for any
/// other UI library, order it after that library's render system, e.g.
/// `render_app.configure_sets(Core2d, CrtCoverUiSystems.after(my_ui_pass))`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct CrtCoverUiSystems;

pub struct CrtPlugin;

impl Default for CrtPlugin {
    fn default() -> Self {
        Self
    }
}

impl CrtPlugin {
    pub fn new() -> Self {
        Self
    }
}

impl Plugin for CrtPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/crt.wgsl");

        app.add_plugins((
            ExtractComponentPlugin::<CrtSettings>::default(),
            UniformComponentPlugin::<CrtSettings>::default(),
        ))
        .add_systems(Update, update_crt_glitch);

        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };

        // Single system that loads shader and creates pipeline
        render_app.add_systems(
            RenderStartup,
            move |mut commands: Commands,
                  render_device: Res<RenderDevice>,
                  asset_server: Res<AssetServer>,
                  fullscreen_shader: Res<FullscreenShader>| {
                let layout = BindGroupLayoutDescriptor::new(
                    "crt_bind_group_layout",
                    &BindGroupLayoutEntries::sequential(
                        ShaderStages::FRAGMENT,
                        (
                            texture_2d(TextureSampleType::Float { filterable: true }),
                            sampler(SamplerBindingType::Filtering),
                            uniform_buffer::<CrtSettings>(true),
                        ),
                    ),
                );

                let sampler = render_device.create_sampler(&SamplerDescriptor::default());
                let shader = load_embedded_asset!(asset_server.as_ref(), "shaders/crt.wgsl");
                let vertex_state = fullscreen_shader.to_vertex_state();

                commands.init_resource::<SpecializedRenderPipelines<CrtPipeline>>();
                commands.insert_resource(CrtPipeline {
                    layout,
                    sampler,
                    shader,
                    vertex_state,
                });
            },
        );

        render_app.add_systems(Render, prepare_crt_pipelines.in_set(RenderSystems::Prepare));

        // After tonemapping so `cover_ui` never changes which input (HDR vs tonemapped) is read.
        let pre_ui_2d = crt_post_process
            .in_set(Core2dSystems::PostProcess)
            .after(tonemapping);
        let pre_ui_3d = crt_post_process
            .in_set(Core3dSystems::PostProcess)
            .after(tonemapping);
        #[cfg(feature = "egui")]
        let (pre_ui_2d, pre_ui_3d) = {
            use bevy_egui::render::egui_pass;
            (pre_ui_2d.before(egui_pass), pre_ui_3d.before(egui_pass))
        };

        render_app
            .add_systems(Core2d, pre_ui_2d)
            .add_systems(Core3d, pre_ui_3d)
            .configure_sets(
                Core2d,
                CrtCoverUiSystems
                    .after(Core2dSystems::PostProcess)
                    .before(upscaling),
            )
            .configure_sets(
                Core3d,
                CrtCoverUiSystems
                    .after(Core3dSystems::PostProcess)
                    .before(upscaling),
            )
            .add_systems(Core2d, crt_cover_ui_post_process.in_set(CrtCoverUiSystems))
            .add_systems(Core3d, crt_cover_ui_post_process.in_set(CrtCoverUiSystems));

        #[cfg(feature = "bevy_ui")]
        {
            use bevy::ui_render::ui_pass;
            render_app
                .configure_sets(Core2d, CrtCoverUiSystems.after(ui_pass))
                .configure_sets(Core3d, CrtCoverUiSystems.after(ui_pass));
        }

        // egui sits between the two passes: crisp by default, covered with `cover_ui`.
        #[cfg(feature = "egui")]
        {
            use bevy_egui::render::egui_pass;
            render_app
                .configure_sets(Core2d, CrtCoverUiSystems.after(egui_pass))
                .configure_sets(Core3d, CrtCoverUiSystems.after(egui_pass));
        }
    }
}

// ─── Glitch system ───────────────────────────────────────────────────────────

fn update_crt_glitch(time: Res<Time>, mut query: Query<(&mut CrtSettings, &mut CrtGlitch)>) {
    let t = time.elapsed_secs();

    for (mut settings, mut glitch) in query.iter_mut() {
        // Build flag bitmask from the bool fields
        let flags = (glitch.horizontal_shift as u32)
            | ((glitch.rgb_split as u32) << 1)
            | ((glitch.noise as u32) << 2)
            | ((glitch.freeze as u32) << 3);

        if t < glitch.glitch_end {
            // ── Active burst: bell-curve envelope (0→1→0 over duration) ──
            let burst_start = glitch.glitch_end - glitch.duration;
            let progress = ((t - burst_start) / glitch.duration).clamp(0.0, 1.0);
            let envelope = (progress * std::f32::consts::PI).sin();
            settings.glitch_intensity = glitch.intensity * envelope;
            settings.glitch_seed = t * 73.1;
            settings.glitch_flags = flags as f32;
        } else if t >= glitch.next_glitch {
            // ── Start a new burst ──
            let interval: f32 = rand::random_range(glitch.interval_min..glitch.interval_max);
            glitch.glitch_end = t + glitch.duration;
            glitch.next_glitch = glitch.glitch_end + interval;
            settings.glitch_intensity = 0.01;
            settings.glitch_seed = t;
            settings.glitch_flags = flags as f32;
        } else {
            // ── Idle: no glitch ──
            settings.glitch_intensity = 0.0;
            settings.glitch_flags = 0.0;
        }
    }
}

// ─── Render graph ────────────────────────────────────────────────────────────

#[derive(Component)]
struct ViewCrtPipeline(CachedRenderPipelineId);

type CrtViewQuery<'w, 's> = ViewQuery<
    'w,
    's,
    (
        &'static ViewTarget,
        &'static ViewCrtPipeline,
        &'static DynamicUniformIndex<CrtSettings>,
        &'static CrtSettings,
    ),
>;

/// Pre-UI pass: cameras that did not opt into `cover_ui`.
fn crt_post_process(
    view: CrtViewQuery,
    pipeline_cache: Res<PipelineCache>,
    crt_pipeline: Res<CrtPipeline>,
    settings_uniforms: Res<ComponentUniforms<CrtSettings>>,
    ctx: RenderContext,
) {
    run_crt_pass(
        view,
        false,
        pipeline_cache,
        crt_pipeline,
        settings_uniforms,
        ctx,
    );
}

/// Post-UI pass ([`CrtCoverUiSystems`]): cameras with `cover_ui` set.
fn crt_cover_ui_post_process(
    view: CrtViewQuery,
    pipeline_cache: Res<PipelineCache>,
    crt_pipeline: Res<CrtPipeline>,
    settings_uniforms: Res<ComponentUniforms<CrtSettings>>,
    ctx: RenderContext,
) {
    run_crt_pass(
        view,
        true,
        pipeline_cache,
        crt_pipeline,
        settings_uniforms,
        ctx,
    );
}

fn run_crt_pass(
    view: CrtViewQuery,
    cover_ui_pass: bool,
    pipeline_cache: Res<PipelineCache>,
    crt_pipeline: Res<CrtPipeline>,
    settings_uniforms: Res<ComponentUniforms<CrtSettings>>,
    mut ctx: RenderContext,
) {
    let (view_target, view_pipeline, settings_index, settings) = view.into_inner();

    if (settings.cover_ui != 0) != cover_ui_pass {
        return;
    }

    let Some(render_pipeline) = pipeline_cache.get_render_pipeline(view_pipeline.0) else {
        return;
    };

    let Some(settings_binding) = settings_uniforms.uniforms().binding() else {
        return;
    };

    let post_process = view_target.post_process_write();

    let bind_group = ctx.render_device().create_bind_group(
        "crt_bind_group",
        &pipeline_cache.get_bind_group_layout(&crt_pipeline.layout),
        &BindGroupEntries::sequential((
            post_process.source,
            &crt_pipeline.sampler,
            settings_binding.clone(),
        )),
    );

    let pass_descriptor = RenderPassDescriptor {
        label: Some("crt_pass"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: post_process.destination,
            depth_slice: None,
            resolve_target: None,
            ops: Operations::default(),
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    };

    let mut render_pass = ctx.begin_tracked_render_pass(pass_descriptor);
    render_pass.set_render_pipeline(render_pipeline);
    render_pass.set_bind_group(0, &bind_group, &[settings_index.index()]);
    render_pass.draw(0..3, 0..1);
}

// ─── Pipeline ───────────────────────────────────────────────────────────────

#[derive(Resource)]
struct CrtPipeline {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    shader: Handle<Shader>,
    vertex_state: VertexState,
}

impl SpecializedRenderPipeline for CrtPipeline {
    type Key = TextureFormat;

    fn specialize(&self, format: Self::Key) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            label: Some("crt_pipeline".into()),
            layout: vec![self.layout.clone()],
            vertex: self.vertex_state.clone(),
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                targets: vec![Some(ColorTargetState {
                    format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        }
    }
}

fn prepare_crt_pipelines(
    mut commands: Commands,
    pipeline_cache: Res<PipelineCache>,
    mut pipelines: ResMut<SpecializedRenderPipelines<CrtPipeline>>,
    crt_pipeline: Res<CrtPipeline>,
    views: Query<(Entity, &ExtractedView), With<CrtSettings>>,
) {
    for (entity, view) in views.iter() {
        let pipeline_id = pipelines.specialize(&pipeline_cache, &crt_pipeline, view.target_format);
        commands.entity(entity).insert(ViewCrtPipeline(pipeline_id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::app::SubApp;
    use bevy::asset::io::embedded::EmbeddedAssetRegistry;
    use bevy::ecs::schedule::ScheduleLabel;

    // These prove each edge exists, not that it is strict: cycle detection also counts weak
    // edges (bevy 0.20 `chain_weak`). Every edge the crate adds is a strict `.after`/`.before`.

    /// Builds `CrtPlugin` into a bare render sub-app, runs `setup` on it, and reports whether
    /// the `label` schedule still builds. An order that contradicts the crate's is a cycle.
    fn builds(label: impl ScheduleLabel, setup: impl FnOnce(&mut SubApp)) -> bool {
        let mut app = App::new();
        app.init_resource::<EmbeddedAssetRegistry>();
        app.insert_sub_app(RenderApp, SubApp::new());
        app.add_plugins(CrtPlugin);
        let render_app = app.sub_app_mut(RenderApp);
        setup(render_app);
        let world = render_app.world_mut();
        let mut schedule = world.resource_mut::<Schedules>().remove(label).unwrap();
        schedule.initialize(world).is_ok()
    }

    /// The crate orders the CRT pass after an upstream system: `control` (upstream alone)
    /// builds, and `reversed` (upstream forced after the CRT pass) makes a cycle.
    fn ordered<L: ScheduleLabel + Clone>(
        label: L,
        control: impl FnOnce(&mut SubApp),
        reversed: impl FnOnce(&mut SubApp),
    ) -> bool {
        assert!(
            builds(label.clone(), control),
            "control schedule must build"
        );
        !builds(label, reversed)
    }

    #[cfg(feature = "egui")]
    fn for_both(check: impl Fn(bevy::ecs::intern::Interned<dyn ScheduleLabel>)) {
        check(Core2d.intern());
        check(Core3d.intern());
    }

    #[test]
    fn pre_ui_pass_runs_after_tonemapping() {
        assert!(ordered(
            Core2d,
            |r| {
                r.add_systems(Core2d, tonemapping.in_set(Core2dSystems::PostProcess));
            },
            |r| {
                r.add_systems(
                    Core2d,
                    tonemapping
                        .in_set(Core2dSystems::PostProcess)
                        .after(crt_post_process),
                );
            },
        ));
        assert!(ordered(
            Core3d,
            |r| {
                r.add_systems(Core3d, tonemapping.in_set(Core3dSystems::PostProcess));
            },
            |r| {
                r.add_systems(
                    Core3d,
                    tonemapping
                        .in_set(Core3dSystems::PostProcess)
                        .after(crt_post_process),
                );
            },
        ));
    }

    #[cfg(feature = "bevy_ui")]
    #[test]
    fn cover_ui_pass_runs_after_bevy_ui() {
        use bevy::ui_render::ui_pass;
        assert!(ordered(
            Core2d,
            |r| {
                r.add_systems(Core2d, ui_pass);
            },
            |r| {
                r.add_systems(Core2d, ui_pass.after(CrtCoverUiSystems));
            },
        ));
        assert!(ordered(
            Core3d,
            |r| {
                r.add_systems(Core3d, ui_pass);
            },
            |r| {
                r.add_systems(Core3d, ui_pass.after(CrtCoverUiSystems));
            },
        ));
    }

    #[cfg(feature = "egui")]
    #[test]
    fn egui_sits_between_the_two_crt_passes() {
        use bevy_egui::render::egui_pass;
        for_both(|label| {
            // Default camera: egui drawn after the pre-UI pass, so panels stay crisp.
            assert!(ordered(
                label,
                |r| {
                    r.add_systems(label, egui_pass);
                },
                |r| {
                    r.add_systems(label, egui_pass.before(crt_post_process));
                },
            ));
            // `cover_ui` camera: the CRT pass runs after egui, so panels get the effect.
            assert!(ordered(
                label,
                |r| {
                    r.add_systems(label, egui_pass);
                },
                |r| {
                    r.add_systems(label, egui_pass.after(CrtCoverUiSystems));
                },
            ));
        });
    }
}
