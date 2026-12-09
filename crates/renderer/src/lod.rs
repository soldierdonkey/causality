//! Level of detail: zoomed out, minor nodes turn into plain pills in their
//! category color, without titles, and edges touching them thin out. They
//! never disappear. The change is a smooth function of the camera scale
//! across a band around `LOD_MINOR_SCALE`, so it needs no timer and no
//! extra frames; the shaders read it from `Globals.pill`.

/// The scale at which minor nodes are halfway to pills.
pub const LOD_MINOR_SCALE: f32 = 0.4;
/// Half the width of the fade band, in scale units: titles are fully shown
/// above `LOD_MINOR_SCALE + LOD_BAND` and gone below `LOD_MINOR_SCALE - LOD_BAND`.
pub const LOD_BAND: f32 = 0.08;

/// How far minor nodes have turned into pills at `scale`: 0 (boxes with
/// titles) to 1 (pills).
pub fn pill_amount(scale: f32) -> f32 {
    let t = ((scale - (LOD_MINOR_SCALE - LOD_BAND)) / (2.0 * LOD_BAND)).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t) // 1 − smoothstep
}

/// Whether minor nodes read as pills at `scale` (their titles mostly faded).
pub fn is_pill(scale: f32) -> bool {
    pill_amount(scale) > 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fades_smoothly_across_the_band() {
        assert_eq!(pill_amount(1.0), 0.0);
        assert_eq!(pill_amount(LOD_MINOR_SCALE + LOD_BAND), 0.0);
        assert_eq!(pill_amount(LOD_MINOR_SCALE - LOD_BAND), 1.0);
        assert_eq!(pill_amount(0.2), 1.0);
        assert!((pill_amount(LOD_MINOR_SCALE) - 0.5).abs() < 1e-6);
        let mut last = 0.0;
        for i in 0..=100 {
            let a = pill_amount(1.0 - i as f32 * 0.008);
            assert!(a >= last);
            last = a;
        }
        assert!(!is_pill(0.5) && is_pill(0.3));
    }
}
