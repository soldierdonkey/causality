// Shared by every shader: prepended to each one by `shader()` in lib.rs.
// Coordinates: world units, y down. See docs/features/renderer.md.

struct Globals {
    viewport: vec2<f32>, // canvas size in CSS pixels
    center: vec2<f32>,   // camera center, world units
    scale: f32,          // CSS pixels per world unit
    pill: f32,           // 0..1: how far minor nodes have turned into pills (level of detail)
    pixel_ratio: f32,    // device pixels per CSS pixel
    text_level: f32,     // atlas level the glyph quads were built for
};

@group(0) @binding(0) var<uniform> g: Globals;

// World point → CSS pixels from the canvas's top-left (Camera::world_to_screen).
fn world_to_screen(p: vec2<f32>) -> vec2<f32> {
    return (p - g.center) * g.scale + g.viewport * 0.5;
}

// CSS pixels → clip space (y up).
fn screen_to_clip(s: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(s.x / g.viewport.x * 2.0 - 1.0, 1.0 - s.y / g.viewport.y * 2.0, 0.0, 1.0);
}

// Two triangles covering the unit square, by vertex index.
fn quad_corner(vi: u32) -> vec2<f32> {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0),
    );
    return corners[vi];
}
