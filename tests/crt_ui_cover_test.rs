use bevy::reflect::structs::Struct;
use bevy::render::render_resource::ShaderType;
use bevy_retro_shaders::CrtSettings;

const WGSL: &str = include_str!("../src/shaders/crt.wgsl");

/// `(name, type)` of each field of the WGSL `CrtSettings` struct, in order.
fn wgsl_settings_fields() -> Vec<(String, String)> {
    let start = WGSL
        .find("struct CrtSettings {")
        .expect("WGSL CrtSettings struct");
    let body = &WGSL[start..];
    let body = &body[body.find('{').unwrap() + 1..body.find('}').unwrap()];
    body.lines()
        .map(|l| l.split("//").next().unwrap().trim().trim_end_matches(','))
        .filter(|l| !l.is_empty())
        .map(|l| {
            let (name, ty) = l.split_once(':').expect("`name: type` field");
            (name.trim().to_string(), ty.trim().to_string())
        })
        .collect()
}

#[test]
fn cover_ui_is_off_by_default() {
    assert_eq!(CrtSettings::default().cover_ui, 0);
}

#[test]
fn uniform_is_64_bytes() {
    assert_eq!(CrtSettings::min_size().get(), 64);
}

#[test]
fn wgsl_struct_mirrors_rust_layout() {
    let expected = [
        ("curvature", "f32"),
        ("chromatic_aberration", "f32"),
        ("vignette_strength", "f32"),
        ("scanline_strength", "f32"),
        ("noise_strength", "f32"),
        ("glitch_intensity", "f32"),
        ("glitch_seed", "f32"),
        ("glitch_flags", "f32"),
        ("_padding", "f32"),
        ("_padding2", "f32"),
        ("_padding3", "f32"),
        ("_padding4", "f32"),
        ("cover_ui", "u32"),
        ("_padding5", "f32"),
        ("_padding6", "f32"),
        ("_padding7", "f32"),
    ];
    let actual = wgsl_settings_fields();
    let actual: Vec<(&str, &str)> = actual
        .iter()
        .map(|(n, t)| (n.as_str(), t.as_str()))
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn rust_field_order_matches_wgsl() {
    let settings = CrtSettings::default();
    let rust: Vec<(String, String)> = (0..settings.field_len())
        .map(|i| {
            let name = settings.name_at(i).unwrap().to_string();
            let ty = settings
                .field_at(i)
                .unwrap()
                .reflect_type_path()
                .to_string();
            (name, ty)
        })
        .collect();
    assert_eq!(rust, wgsl_settings_fields());
}
