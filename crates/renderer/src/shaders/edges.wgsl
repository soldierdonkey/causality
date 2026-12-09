// Edges: triangle strips along each curve, widened here in CSS pixels, with
// dashes for weak edges, and arrowhead triangles (edges.rs).
// `common.wgsl` is prepended.

struct Vertex {
    @location(0) pos: vec2<f32>,    // world units
    @location(1) offset: vec2<f32>, // strip: unit normal; arrowhead: CSS px from the tip
    @location(2) color: vec4<f32>,
    @location(3) line: vec4<f32>,   // strip: side, half width px, arc, arc left; arrowhead: barycentric
    @location(4) style: vec4<f32>,  // dashed, touches a minor node, arrowhead, arrowhead length px
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    // Strip: across (px from the middle), half width px, arc, arc left.
    // Arrowhead: barycentric coordinates.
    @location(1) line: vec4<f32>,
    @location(2) style: vec4<f32>,
};

// Edges touching a minor node thin to this fraction as it becomes a pill.
const LOD_THIN: f32 = 0.6;
// Dash pattern for weak edges, in CSS pixels: on, then off.
const DASH_ON: f32 = 6.0;
const DASH_PERIOD: f32 = 10.0;

@vertex
fn vs_main(v: Vertex) -> VsOut {
    let thin = mix(1.0, LOD_THIN, g.pill * v.style.y);
    var out: VsOut;
    out.color = v.color;
    out.style = v.style;
    if (v.style.z > 0.5) {
        out.pos = screen_to_clip(world_to_screen(v.pos) + v.offset * thin);
        out.line = v.line;
    } else {
        let half_w = v.line.y * thin;
        let across = v.line.x * (half_w + 1.0); // one extra pixel for anti-aliasing
        out.pos = screen_to_clip(world_to_screen(v.pos) + v.offset * across);
        out.line = vec4<f32>(across, half_w, v.line.z, v.line.w);
    }
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var coverage = 0.0;
    if (in.style.z > 0.5) {
        // Distance to the nearest side of the triangle, in pixels.
        let b = in.line.xyz;
        let d = b / max(fwidth(b), vec3<f32>(1e-5));
        coverage = clamp(min(d.x, min(d.y, d.z)) + 0.5, 0.0, 1.0);
    } else {
        // Stop under the arrowhead, so the line doesn't show through it.
        if (in.line.w * g.scale < in.style.w * 0.7) {
            discard;
        }
        coverage = clamp(in.line.y + 0.5 - abs(in.line.x), 0.0, 1.0);
        if (in.style.x > 0.5) {
            let m = (in.line.z * g.scale) % DASH_PERIOD;
            coverage *= clamp(min(m, DASH_ON - m) + 0.5, 0.0, 1.0);
        }
    }
    let alpha = in.color.a * coverage;
    return vec4<f32>(in.color.rgb * alpha, alpha); // premultiplied
}
