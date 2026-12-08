//! Every shader must parse, validate, and translate to GLSL ES 3.0 (WebGL2).
//! This catches shader errors natively, without a browser.

use naga::back::glsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};

fn check_webgl2(name: &str, source: &str) {
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    for ep in &module.entry_points {
        let options = glsl::Options {
            version: glsl::Version::Embedded { version: 300, is_webgl: true },
            ..Default::default()
        };
        let pipeline = glsl::PipelineOptions {
            shader_stage: ep.stage,
            entry_point: ep.name.clone(),
            multiview: None,
        };
        let mut out = String::new();
        glsl::Writer::new(&mut out, &module, &info, &options, &pipeline, Default::default())
            .and_then(|mut w| w.write())
            .unwrap_or_else(|e| panic!("{name} ({}): {e}", ep.name));
    }
}

#[test]
fn nodes_shader_translates_to_webgl2() {
    check_webgl2("nodes.wgsl", include_str!("../src/shaders/nodes.wgsl"));
}
