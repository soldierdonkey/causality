//! WCAG 2.2 contrast of colors against the page background, for the warning
//! about category colors that are hard to see (docs/features/content-model.md).

/// The page and canvas background. Matches `BACKGROUND` in the app's
/// `scene.rs`, which has a test that the two agree.
pub const PAGE_BACKGROUND: &str = "#f7f5f0";

/// The lowest contrast WCAG 2.2 AA allows for non-text UI colors.
pub const MIN_UI_CONTRAST: f64 = 3.0;

/// Splits `#rrggbb` into 0–255 components.
fn parse(hex: &str) -> Option<[u8; 3]> {
    let h = hex.strip_prefix('#')?;
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([c(0)?, c(2)?, c(4)?])
}

/// WCAG relative luminance of a color.
fn luminance(rgb: [u8; 3]) -> f64 {
    let lin = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

/// WCAG contrast ratio (1 to 21) of two `#rrggbb` colors, or `None` if either
/// isn't one.
pub fn ratio(a: &str, b: &str) -> Option<f64> {
    let (la, lb) = (luminance(parse(a)?), luminance(parse(b)?));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    Some((hi + 0.05) / (lo + 0.05))
}

/// The same hue, darkened in small steps until it has [`MIN_UI_CONTRAST`]
/// against [`PAGE_BACKGROUND`]. `None` if `hex` isn't a color.
pub fn darkened_to_pass(hex: &str) -> Option<String> {
    let rgb = parse(hex)?;
    for step in 0..=100u32 {
        let keep = 1.0 - f64::from(step) / 100.0;
        let c = rgb.map(|v| (f64::from(v) * keep).round() as u8);
        let out = format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
        if ratio(&out, PAGE_BACKGROUND)? >= MIN_UI_CONTRAST {
            return Some(out);
        }
    }
    None
}

/// A warning message and suggestion for a color that is hard to see against
/// the page, or `None` if it passes. `what` names it ("The color of the
/// `political` category").
pub fn low_contrast(what: &str, hex: &str) -> Option<(String, Option<String>)> {
    let r = ratio(hex, PAGE_BACKGROUND)?;
    if r >= MIN_UI_CONTRAST {
        return None;
    }
    let message = format!(
        "{what}, `{hex}`, is hard to see against the page background (contrast {r:.1}:1; at least {MIN_UI_CONTRAST:.0}:1 is needed). It is still drawn as written."
    );
    let suggestion = darkened_to_pass(hex).map(|d| format!("Use a darker color, such as `\"{d}\"`."));
    Some((message, suggestion))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ratio_matches_wcag() {
        assert!((ratio("#000000", "#ffffff").unwrap() - 21.0).abs() < 1e-9);
        assert!((ratio("#ffffff", "#ffffff").unwrap() - 1.0).abs() < 1e-9);
        assert_eq!(ratio("red", "#ffffff"), None);
    }

    #[test]
    fn the_suggestion_passes() {
        for c in ["#a4cfd0", "#efe027", "#8a9099"] {
            let d = darkened_to_pass(c).unwrap();
            assert!(ratio(&d, PAGE_BACKGROUND).unwrap() >= MIN_UI_CONTRAST, "{c} -> {d}");
        }
    }

    #[test]
    fn the_neutral_grey_passes() {
        assert!(low_contrast("x", crate::NEUTRAL_GREY).is_none());
    }

    #[test]
    fn only_low_contrast_warns() {
        assert!(low_contrast("x", "#b03a2e").is_none());
        assert!(low_contrast("x", "#efe027").is_some());
    }
}
