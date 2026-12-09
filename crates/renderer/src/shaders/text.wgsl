// Node titles: one quad per glyph, sampling the alpha atlas built with
// Canvas2D (text.rs). `common.wgsl` is prepended.

@group(1) @binding(0) var atlas: texture_2d<f32>;
@group(1) @binding(1) var atlas_sampler: sampler;

struct Instance {
    @location(0) pos: vec2<f32>,     // top-left, world units
    @location(1) size: vec2<f32>,
    @location(2) uv_pos: vec2<f32>,
    @location(3) uv_size: vec2<f32>,
    @location(4) color: vec4<f32>,
    @location(5) flags: vec4<f32>,   // x: minor node's title
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, inst: Instance) -> VsOut {
    let corner = quad_corner(vi);
    var screen = world_to_screen(inst.pos + corner * inst.size);
    // When one atlas pixel lands on one device pixel, snap the glyph to the
    // device pixel grid so it is drawn exactly as Canvas2D rasterized it.
    let device_per_atlas = g.scale * g.pixel_ratio / g.text_level;
    if (abs(device_per_atlas - 1.0) < 0.01) {
        let origin = world_to_screen(inst.pos) * g.pixel_ratio;
        screen += (round(origin) - origin) / g.pixel_ratio;
    }
    var out: VsOut;
    out.pos = screen_to_clip(screen);
    out.uv = inst.uv_pos + corner * inst.uv_size;
    // A minor node's title fades out as the node becomes a pill.
    out.color = vec4<f32>(inst.color.rgb, inst.color.a * (1.0 - g.pill * inst.flags.x));
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let coverage = textureSample(atlas, atlas_sampler, in.uv).r;
    let alpha = coverage * in.color.a;
    return vec4<f32>(in.color.rgb * alpha, alpha); // premultiplied
}
