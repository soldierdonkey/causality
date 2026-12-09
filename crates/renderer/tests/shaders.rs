//! Every shader must parse, validate, and translate to GLSL ES 3.0 (WebGL2).
//! This catches shader errors natively, without a browser. Each shader is
//! checked with `common.wgsl` prepended, as `shader()` in lib.rs does.

use naga::back::glsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};

const COMMON: &str = include_str!("../src/shaders/common.wgsl");

fn check_webgl2(name: &str, body: &str) {
    let source = format!("{COMMON}\n{body}");
    let module = naga::front::wgsl::parse_str(&source)
        .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&source)));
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

#[test]
fn segments_shader_translates_to_webgl2() {
    check_webgl2("segments.wgsl", include_str!("../src/shaders/segments.wgsl"));
}

#[test]
fn edges_shader_translates_to_webgl2() {
    check_webgl2("edges.wgsl", include_str!("../src/shaders/edges.wgsl"));
}

#[test]
fn text_shader_translates_to_webgl2() {
    check_webgl2("text.wgsl", include_str!("../src/shaders/text.wgsl"));
}
