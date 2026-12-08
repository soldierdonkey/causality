// Node boxes: instanced quads shaded as SDF rounded rectangles.
// See docs/features/renderer.md. Coordinates: world units, y down.

struct Globals {
    viewport: vec2<f32>, // canvas size in CSS pixels
    center: vec2<f32>,   // camera center, world units
    scale: f32,          // CSS pixels per world unit
    _pad0: f32,
    _pad1: vec2<f32>,
};

@group(0) @binding(0) var<uniform> g: Globals;

struct Instance {
    @location(0) center: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) fill: vec4<f32>,
    @location(3) border: vec4<f32>,
    @location(4) params: vec4<f32>, // radius, border_width, -, -
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) half_size: vec2<f32>,
    @location(2) fill: vec4<f32>,
    @location(3) border: vec4<f32>,
    @location(4) params: vec2<f32>,
};

// Grow each quad by this many CSS pixels so the anti-aliased edge isn't clipped.
const AA_PAD_PX: f32 = 2.0;

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, inst: Instance) -> VsOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let half_size = inst.size * 0.5;
    let local = corners[vi] * (half_size + vec2<f32>(AA_PAD_PX / g.scale));
    let world = inst.center + local;
    // Same mapping as Camera::world_to_screen, then to clip space (y up).
    let screen = (world - g.center) * g.scale + g.viewport * 0.5;
    let clip = vec2<f32>(screen.x / g.viewport.x * 2.0 - 1.0, 1.0 - screen.y / g.viewport.y * 2.0);

    var out: VsOut;
    out.pos = vec4<f32>(clip, 0.0, 1.0);
    out.local = local;
    out.half_size = half_size;
    out.fill = inst.fill;
    out.border = inst.border;
    out.params = inst.params.xy;
    return out;
}

// Signed distance to a rounded rectangle centered at the origin.
fn sd_round_rect(p: vec2<f32>, half_size: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - half_size + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let radius = min(in.params.x, min(in.half_size.x, in.half_size.y));
    let d = sd_round_rect(in.local, in.half_size, radius);
    let aa = max(fwidth(d), 1e-4);
    let outside = smoothstep(-0.5 * aa, 0.5 * aa, d);
    let in_fill = 1.0 - smoothstep(-0.5 * aa, 0.5 * aa, d + in.params.y);
    let color = mix(in.border, in.fill, in_fill);
    let alpha = color.a * (1.0 - outside);
    return vec4<f32>(color.rgb * alpha, alpha); // premultiplied
}
