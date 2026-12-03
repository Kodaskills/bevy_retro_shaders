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
}
