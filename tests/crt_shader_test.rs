/// Bevy 0.20 dropped naga_oil: a `.wgsl` asset reaches naga verbatim, so a `#import` line or any
/// other preprocessor directive fails to compile at pipeline creation and the effect silently
/// never renders. The shader must be self-contained, valid WGSL.
#[test]
fn crt_shader_is_plain_valid_wgsl() {
    let source = include_str!("../src/shaders/crt.wgsl");
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("crt.wgsl is not valid WGSL:\n{}", e.emit_to_string(source)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::default(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("crt.wgsl fails validation: {e:?}"));

    // The pipeline leaves the fragment entry point unnamed, so there must be exactly one, and it
    // reads the `uv` that bevy's fullscreen vertex shader writes at `@location(0)`.
    let fragments: Vec<_> = module
        .entry_points
        .iter()
        .filter(|e| e.stage == naga::ShaderStage::Fragment)
        .collect();
    assert_eq!(fragments.len(), 1, "exactly one @fragment entry point");
    let input = &module.types[fragments[0].function.arguments[0].ty];
    let naga::TypeInner::Struct { members, .. } = &input.inner else {
        panic!("fragment input must be the FullscreenVertexOutput struct");
    };
    let uv = members.iter().find(|m| m.name.as_deref() == Some("uv"));
    assert!(
        matches!(
            uv.and_then(|m| m.binding.as_ref()),
            Some(naga::Binding::Location { location: 0, .. })
        ),
        "fragment input `uv` must be at @location(0)"
    );
}
