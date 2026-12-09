// Node boxes: instanced quads shaded as SDF rounded rectangles, with a
// border, an optional glow, and the morph into a pill for zoomed-out minor
// nodes. See docs/features/renderer.md. Coordinates: world units, y down.

struct Globals {
    viewport: vec2<f32>, // canvas size in CSS pixels
    center: vec2<f32>,   // camera center, world units
    scale: f32,          // CSS pixels per world unit
    pill: f32,           // 0..1: how far minor nodes have turned into pills (level of detail)
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> g: Globals;

struct Instance {
    @location(0) center: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) fill: vec4<f32>,
    @location(3) border: vec4<f32>,
    @location(4) glow: vec4<f32>,
    @location(5) pill: vec4<f32>,
    @location(6) shape: vec4<f32>, // radius, border_width, glow_px, minor
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) half_size: vec2<f32>,
    @location(2) fill: vec4<f32>,
    @location(3) border: vec4<f32>,
    @location(4) glow: vec4<f32>,
    @location(5) shape: vec4<f32>,
};

// Grow each quad by this many CSS pixels (plus the glow) so the anti-aliased
// edge isn't clipped.
const AA_PAD_PX: f32 = 2.0;

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, inst: Instance) -> VsOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let half_size = inst.size * 0.5;
    let pad = (AA_PAD_PX + inst.shape.z) / g.scale;
    let local = corners[vi] * (half_size + vec2<f32>(pad));
    let world = inst.center + local;
    // Same mapping as Camera::world_to_screen, then to clip space (y up).
    let screen = (world - g.center) * g.scale + g.viewport * 0.5;
    let clip = vec2<f32>(screen.x / g.viewport.x * 2.0 - 1.0, 1.0 - screen.y / g.viewport.y * 2.0);

    // A minor node fades toward a plain pill in its category color.
    let t = g.pill * inst.shape.w;
    var out: VsOut;
    out.pos = vec4<f32>(clip, 0.0, 1.0);
    out.local = local;
    out.half_size = half_size;
    out.fill = mix(inst.fill, inst.pill, t);
    out.border = mix(inst.border, inst.pill, t);
    out.glow = inst.glow;
    out.shape = vec4<f32>(mix(inst.shape.x, min(half_size.x, half_size.y), t), inst.shape.yzw);
    return out;
}

// Signed distance to a rounded rectangle centered at the origin.
fn sd_round_rect(p: vec2<f32>, half_size: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - half_size + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let radius = min(in.shape.x, min(in.half_size.x, in.half_size.y));
    let d = sd_round_rect(in.local, in.half_size, radius);
    let aa = max(fwidth(d), 1e-4);
    let inside = 1.0 - smoothstep(-0.5 * aa, 0.5 * aa, d);
    let in_fill = 1.0 - smoothstep(-0.5 * aa, 0.5 * aa, d + in.shape.y);
    let color = mix(in.border, in.fill, in_fill);
    let alpha = color.a * inside;

    // Glow: fades out over shape.z CSS pixels outside the box.
    let glow_world = in.shape.z / g.scale;
    var glow_alpha = 0.0;
    if (glow_world > 0.0) {
        let k = clamp(1.0 - max(d, 0.0) / glow_world, 0.0, 1.0);
        glow_alpha = in.glow.a * k * k * (1.0 - inside);
    }
    // Premultiplied: the box over its glow.
    let rgb = color.rgb * alpha + in.glow.rgb * glow_alpha * (1.0 - alpha);
    return vec4<f32>(rgb, alpha + glow_alpha * (1.0 - alpha));
}
