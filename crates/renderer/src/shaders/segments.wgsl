// Straight segments with a width in CSS pixels and anti-aliased sides and
// ends: whiskers and time gridlines (segments.rs). `common.wgsl` is prepended.

struct Instance {
    @location(0) a: vec2<f32>,      // world units
    @location(1) b: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) params: vec4<f32>, // x: width in CSS pixels
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    // Distance across the segment from its middle, and along it from `a`, in CSS pixels.
    @location(0) local: vec2<f32>,
    @location(1) color: vec4<f32>,
    // x: half width, y: length, in CSS pixels.
    @location(2) dims: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, inst: Instance) -> VsOut {
    let a = world_to_screen(inst.a);
    let b = world_to_screen(inst.b);
    let d = b - a;
    let len = length(d);
    var dir = vec2<f32>(1.0, 0.0);
    if (len > 1e-4) {
        dir = d / len;
    }
    let normal = vec2<f32>(-dir.y, dir.x);
    let half_w = inst.params.x * 0.5;
    // One extra pixel all round for anti-aliasing.
    let corner = quad_corner(vi);
    let along = mix(-1.0, len + 1.0, corner.x);
    let across = mix(-(half_w + 1.0), half_w + 1.0, corner.y);

    var out: VsOut;
    out.pos = screen_to_clip(a + dir * along + normal * across);
    out.local = vec2<f32>(across, along);
    out.color = inst.color;
    out.dims = vec2<f32>(half_w, len);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let side = clamp(in.dims.x + 0.5 - abs(in.local.x), 0.0, 1.0);
    let ends = clamp(min(in.local.y, in.dims.y - in.local.y) + 0.5, 0.0, 1.0);
    let alpha = in.color.a * side * ends;
    return vec4<f32>(in.color.rgb * alpha, alpha); // premultiplied
}
