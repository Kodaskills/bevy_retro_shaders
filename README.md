<div align="center">

# Bevy Retro Shader

### Retro post-processing shaders for **Bevy 0.20+** — CRT curvature, scanlines, chromatic aberration, vignette, and glitch effects. Works on **Camera2d** and **Camera3d**.

[![Crates.io](https://img.shields.io/crates/v/bevy_retro_shaders?style=for-the-badge&logo=rust&color=orange)](https://crates.io/crates/bevy_retro_shaders)
[![License](https://img.shields.io/badge/License-MIT-green.svg?style=for-the-badge)](LICENSE)
[![Last Commit](https://img.shields.io/github/last-commit/Kodaskills/bevy_retro_shaders/main?style=for-the-badge)](https://github.com/Kodaskills/bevy_retro_shaders/commits/main)

![Kawai Fox](examples/assets/images/fox.png)

### Built with:
[![Rust](https://img.shields.io/badge/Rust-2021-CE422B?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Bevy](https://img.shields.io/badge/Bevy-0.20-232326?style=for-the-badge)](https://bevyengine.org)
[![WGSL](https://img.shields.io/badge/WGSL-Shader-6A0DAD?style=for-the-badge)](https://gpuweb.github.io/gpuweb/wgsl/)
[![egui](https://img.shields.io/badge/egui-0.36-5B8FB9?style=for-the-badge)](https://github.com/emilk/egui)

</div>

---

## ✨ Features

| Effect | Description |
|--------|-------------|
| **Barrel Distortion** | Curved screen simulation — from flat to strong CRT bulge |
| **Scanlines** | Cosine-based horizontal line pattern with adjustable intensity |
| **Chromatic Aberration** | RGB channel offset for authentic retro color fringing |
| **Vignette** | Smooth edge darkening |
| **Glitch Bursts** | Randomized bursts with horizontal shift, RGB split, noise, and freeze |
| **Camera2d + Camera3d** | Works on both 2D and 3D pipelines — same API |
| **Embedded Shader** | No asset file required in the user project — shader is embedded in the lib binary |

![Animated Demo](video_show.gif)

---

## 🚀 Getting Started

**<a href="https://brs.kodaskills.co" target="_blank">▶ Live Demo</a>**

### Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (stable)
- [Bevy 0.20](https://bevyengine.org)

### Quick Start

Add to your `Cargo.toml`:

```toml
[dependencies]
bevy_retro_shaders = "0.1"
```

Add the plugin and attach `CrtSettings` to your camera:

```rust
use bevy::prelude::*;
use bevy_retro_shaders::{CrtPlugin, CrtSettings, CrtGlitch};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(CrtPlugin)
        .add_systems(Startup, setup)
        .run();
}

fn setup(mut commands: Commands) {
    // Camera2d
    commands.spawn((
        Camera2d,
        CrtSettings::default(),
        CrtGlitch::default(), // optional: enables random glitch bursts
    ));
}
```

Since Bevy 0.20, `Camera2d` defaults to `Tonemapping::Linear` (was `None`). Linear is an identity curve, so the default CRT look is unchanged. Two side effects: a `ColorGrading` on the camera now applies, and on an `Hdr` camera the tonemapping pass now runs. Add `Tonemapping::None` to the camera to get the old behaviour back.

Works identically on **Camera3d**:

```rust
commands.spawn((
    Camera3d::default(),
    CrtSettings { curvature: 0.06, scanline_strength: 0.9, ..default() },
    CrtGlitch::default(),
));
```

---

## 📁 Project Structure

```
bevy_retro_shaders/
├── src/
│   ├── lib.rs              # Public API re-exports
│   ├── crt.rs              # Plugin, CrtSettings, CrtGlitch, render graph
│   └── shaders/
│       └── crt.wgsl        # WGSL fragment shader (embedded in binary)
└── examples/
    ├── assets
    │   ├── images          # Images hot reloaded to test effect on sprites or background (only 2D demo)
    ├── crt_example.rs      # 2D interactive demo (images, text, bloom, tonemapping)
    └── crt_3d_example.rs   # 3D interactive demo (PBR scene, bloom, tonemapping)
```

---

## ⚙️ Configuration

### `CrtSettings`

Add to any `Camera2d` or `Camera3d` entity to enable the effect.

| Field | Default | Description |
|-------|---------|-------------|
| `curvature` | `0.0` | Barrel distortion — `0.0` = flat, `0.1` = subtle CRT curve |
| `chromatic_aberration` | `0.01` | RGB channel offset amount |
| `vignette_strength` | `0.0` | Edge darkening — `0.0` = none, `1.0` = very dark |
| `scanline_strength` | `0.95` | Scanline gap darkness — `0.0` = off, `0.95` = near-black |
| `noise_strength` | `0.0` | Film grain — `0.0` = clean, `0.15` = heavy noise |
| `glitch_intensity` | `0.0` | Auto-updated at runtime by `update_crt_glitch` |
| `glitch_seed` | `0.0` | Auto-updated at runtime |
| `glitch_flags` | `0.0` | Auto-updated at runtime (bitmask) |
| `cover_ui` | `0` | Non-zero = the effect also covers this camera's UI (see [Render Pipeline Position](#-render-pipeline-position)) |

### `CrtGlitch`

Attach alongside `CrtSettings` to enable automatic randomized glitch bursts.
The `update_crt_glitch` system updates `CrtSettings` glitch fields every frame.

| Field | Default | Description |
|-------|---------|-------------|
| `interval_min` | `10.0` | Minimum seconds between bursts |
| `interval_max` | `20.0` | Maximum seconds between bursts |
| `duration` | `0.15` | Duration of each burst in seconds |
| `intensity` | `0.65` | Peak intensity multiplier `(0..1)` |
| `horizontal_shift` | `true` | Horizontal band displacement |
| `rgb_split` | `true` | Brutal per-line RGB channel split |
| `noise` | `true` | Pixel noise / grain |
| `freeze` | `true` | Freeze + jump effect |

Use `CrtGlitch::new(intensity, interval_min, interval_max, duration)` to build with all effects disabled by default, then toggle each flag:

```rust
let glitch = CrtGlitch::new(0.8, 5.0, 15.0, 0.2);
// then: glitch.horizontal_shift = true; etc.
```

---

## 💡 Usage Examples

### Minimal — scanlines only

```rust
commands.spawn((
    Camera2d,
    CrtSettings {
        scanline_strength: 0.85,
        ..default()
    },
));
```

### Full retro CRT with glitches

```rust
use bevy::camera::Hdr;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::post_process::bloom::Bloom;

commands.spawn((
    Camera2d,
    Hdr,
    CrtSettings {
        curvature: 0.08,
        chromatic_aberration: 0.015,
        vignette_strength: 0.4,
        scanline_strength: 0.9,
        ..default()
    },
    CrtGlitch {
        intensity: 0.8,
        interval_min: 5.0,
        interval_max: 15.0,
        duration: 0.2,
        horizontal_shift: true,
        rgb_split: true,
        noise: true,
        freeze: false,
        ..CrtGlitch::new(0.8, 5.0, 15.0, 0.2)
    },
    Bloom::NATURAL,
    Tonemapping::TonyMcMapface,
));
```

### Pairing with Bloom

`Bloom` requires `Hdr` on the camera. The CRT effect runs **after** bloom and tonemapping, so it applies to the final composited image.

---

## 🎮 Running the Examples

```bash
# 2D interactive demo — images, text, colors, bloom, tonemapping
cargo run --example crt_example --features "jpeg,hot_reload,examples"

# 3D interactive demo — PBR scene with rotating meshes
cargo run --example crt_3d_example --features examples
```

### Example controls

| Key | Action |
|-----|--------|
| `C` | Toggle CRT effect |
| `T` | Toggle Glitch |
| `B` | Toggle Bloom |
| `T` | Toggle Tonemapping |
| `H` | Show/Hide Panels |

---

## 🔧 Render Pipeline Position

The CRT effect runs as a post-process system in both pipelines:

| Pipeline | Position |
|----------|----------|
| `Core2d` | `PostProcess` set, after bloom/tonemapping |
| `Core3d` | `PostProcess` set, after bloom/tonemapping |

With the `egui` feature, egui is drawn **after** the CRT pass, so its panels are not affected. Bevy UI (`ui_pass`) already runs after `PostProcess`. Without the `egui` feature the crate does not order itself against egui, so egui may or may not get the effect; enable the feature or add the order yourself:

```rust
render_app.configure_sets(Core2d, Core2dSystems::PostProcess.before(bevy_egui::render::egui_pass));
```

To run the effect over the UI too, set `cover_ui` to a non-zero value on the camera's `CrtSettings`. That camera then skips the pass above and is handled by `CrtCoverUiSystems`, a render set placed after `PostProcess` and before upscaling. The crate orders that set after the UI passes it knows, in both `Core2d` and `Core3d`:

| Feature | Covers | Notes |
|---------|--------|-------|
| `bevy_ui` | Bevy UI (`ui_pass`) | On by default (part of `native` and `web`). Pulls bevy's `bevy_ui_render` feature. |
| `egui` | `bevy_egui` (`egui_pass`) | Off by default. Pulls `bevy_egui`. |

```toml
bevy_retro_shaders = { version = "0.2", features = ["egui"] }
```

With `default-features = false`, enable `bevy_ui` yourself: turning on bevy's `bevy_ui_render` alone does not order the set. For another UI library, order the set after its render system, in the schedule matching the camera (`Core2d` for `Camera2d`, `Core3d` for `Camera3d`):

```rust
use bevy::core_pipeline::Core2d;
use bevy::render::RenderApp;
use bevy_retro_shaders::CrtCoverUiSystems;

if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
    render_app.configure_sets(Core2d, CrtCoverUiSystems.after(my_ui_pass));
}
```

Only UI drawn on the camera carrying `CrtSettings` is covered. Bevy UI goes to the highest-order camera by default: with a separate UI camera on top, put `CrtSettings` there or point the UI at the CRT camera with `UiTargetCamera`.

Toggling `cover_ui` at runtime is fine; the ordering itself is fixed when the app is built.

> ⚠️ Input is not remapped. With `cover_ui` and `curvature` above zero, the UI is drawn distorted but clicks still hit the undistorted positions, so clicks near the edges miss. Keep `curvature` at `0.0` on cameras whose UI must stay clickable.

---

## 📦 Features

```toml
[features]
default = ["crt", "jpeg", "native"]
crt     = []                        # CRT effect (always included)
jpeg    = ["bevy/jpeg"]             # JPEG image support
hot_reload = ["bevy/file_watcher"]  # Asset hot-reloading
bevy_ui = ["bevy/bevy_ui_render"]   # Order the cover-UI pass after Bevy UI (in native/web)
egui    = ["dep:bevy_egui"]         # Order the CRT passes around egui
```

---

## 🔄 Bevy Version Compatibility

| `bevy` | `bevy_retro_shaders` |
| ------ | -------------------- |
| 0.20   | next release         |
| 0.19   | 0.1.2+               |
| 0.18   | 0.1+                 |

---

## 📄 License

**MIT License** — See [LICENSE](LICENSE) for details.

---

## 🙏 Acknowledgments

Built with gratitude to the [Bevy](https://bevyengine.org) community and the open-source ecosystem that makes game development in Rust possible.

---

<div align="center">

**Maintained with 🔥 by the [Kodaskills](https://github.com/Kodaskills) team**

[![Bevy](https://img.shields.io/badge/Made%20for-Bevy-232326?style=for-the-badge)](https://bevyengine.org)

</div>
