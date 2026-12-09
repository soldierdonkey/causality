//! Node titles. The browser measures and rasterizes glyphs with Canvas2D
//! (`TextRenderer`); this module wraps titles to two lines, packs the glyphs
//! into an atlas at 1×, 2× and 4× of the base size, and builds one textured
//! quad per glyph. See docs/features/renderer.md, Text.
//!
//! Wrapping, packing and mipmaps are plain Rust and tested natively with
//! [`StubText`]; only [`Canvas2dText`] needs a browser.

use std::collections::{BTreeSet, HashMap};

use bytemuck::{Pod, Zeroable};

/// Title font size, in world units.
pub const TITLE_SIZE: f32 = 13.0;
/// Distance between baselines, in world units.
pub const LINE_HEIGHT: f32 = 15.5;
/// Space kept between a title and the left and right sides of its box, in world units.
pub const TITLE_PAD_X: f32 = 10.0;
/// The atlas holds every glyph at these multiples of `TITLE_SIZE` pixels.
pub const LEVELS: [u32; 3] = [1, 2, 4];
/// Shown at the end of a title that doesn't fit on two lines.
pub const ELLIPSIS: char = '…';

/// Glyph ascent and descent, as fractions of the font size, reserved in
/// each atlas cell. Generous, so accents and descenders are never clipped.
const ASCENT: f32 = 1.05;
const DESCENT: f32 = 0.35;
/// Empty pixels around each glyph in the atlas, so mip levels don't bleed
/// into neighbours: 8 px covers the 3 mip levels below the base.
const GLYPH_PAD: u32 = 8;
/// Mip levels of the atlas texture, including the full-size one.
pub(crate) const MIP_LEVELS: u32 = 4;
/// Titles are measured at this font size (the 4× level) for precision.
const MEASURE_PX: f32 = TITLE_SIZE * 4.0;
/// Width of the atlas texture. 2048 is the smallest maximum WebGL2 allows.
const ATLAS_WIDTH: u32 = 2048;
/// Where the baseline of a one-line title sits below the box's center, as a
/// fraction of the font size (about half the cap height).
const BASELINE_DROP: f32 = 0.34;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Weight {
    Regular,
    Bold,
}

impl Weight {
    /// The CSS `font-weight`.
    pub fn css(self) -> u32 {
        match self {
            Weight::Regular => 400,
            Weight::Bold => 700,
        }
    }
}

/// One glyph to draw into the atlas bitmap.
#[derive(Clone, Debug, PartialEq)]
pub struct AtlasDraw {
    pub glyph: char,
    pub weight: Weight,
    /// Font size in pixels.
    pub px: f32,
    /// Pen position of the baseline, in atlas pixels.
    pub x: f32,
    pub baseline: f32,
}

/// What the renderer needs from the platform's text engine.
pub trait TextRenderer {
    /// The advance width of `text`, in pixels, at font size `px`.
    fn measure(&mut self, text: &str, weight: Weight, px: f32) -> f32;
    /// Draws every glyph white on transparent into a `width` × `height`
    /// bitmap and returns its alpha channel, row by row.
    fn draw_atlas(&mut self, width: u32, height: u32, draws: &[AtlasDraw]) -> Vec<u8>;
}

/// A stand-in for tests and native builds: every character is half the font
/// size wide, and the atlas is empty.
#[derive(Clone, Copy, Debug, Default)]
pub struct StubText;

impl TextRenderer for StubText {
    fn measure(&mut self, text: &str, _: Weight, px: f32) -> f32 {
        text.chars().count() as f32 * px * 0.5
    }

    fn draw_atlas(&mut self, width: u32, height: u32, _: &[AtlasDraw]) -> Vec<u8> {
        vec![0; (width * height) as usize]
    }
}

/// The platform's text engine: Canvas2D in the browser, [`StubText`] elsewhere.
/// `family` is a CSS `font-family` list.
pub fn platform_text(family: &str) -> Box<dyn TextRenderer> {
    #[cfg(target_arch = "wasm32")]
    {
        match Canvas2dText::new(family) {
            Some(t) => Box::new(t),
            None => Box::new(StubText),
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = family;
        Box::new(StubText)
    }
}

/// Measures and draws with an offscreen Canvas2D, so titles use the
/// browser's own font rendering, the same as the DOM.
#[cfg(target_arch = "wasm32")]
pub struct Canvas2dText {
    canvas: web_sys::HtmlCanvasElement,
    ctx: web_sys::CanvasRenderingContext2d,
    family: String,
    font: String,
}

#[cfg(target_arch = "wasm32")]
impl Canvas2dText {
    pub fn new(family: &str) -> Option<Self> {
        use wasm_bindgen::JsCast;
        let canvas: web_sys::HtmlCanvasElement =
            web_sys::window()?.document()?.create_element("canvas").ok()?.dyn_into().ok()?;
        let options = js_sys::Object::new();
        js_sys::Reflect::set(&options, &"willReadFrequently".into(), &true.into()).ok()?;
        let ctx = canvas.get_context_with_context_options("2d", &options).ok()??.dyn_into().ok()?;
        Some(Self { canvas, ctx, family: family.to_string(), font: String::new() })
    }

    fn set_font(&mut self, weight: Weight, px: f32) {
        let font = format!("{} {px}px {}", weight.css(), self.family);
        if font != self.font {
            self.ctx.set_font(&font);
            self.font = font;
        }
    }
}

#[cfg(target_arch = "wasm32")]
impl TextRenderer for Canvas2dText {
    fn measure(&mut self, text: &str, weight: Weight, px: f32) -> f32 {
        self.set_font(weight, px);
        self.ctx.measure_text(text).map(|m| m.width() as f32).unwrap_or(0.0)
    }

    fn draw_atlas(&mut self, width: u32, height: u32, draws: &[AtlasDraw]) -> Vec<u8> {
        self.canvas.set_width(width);
        self.canvas.set_height(height);
        self.font.clear(); // resizing resets the context's state
        self.ctx.clear_rect(0.0, 0.0, width as f64, height as f64);
        self.ctx.set_fill_style_str("#fff");
        self.ctx.set_text_baseline("alphabetic");
        let mut buf = [0u8; 4];
        for d in draws {
            self.set_font(d.weight, d.px);
            let _ = self.ctx.fill_text(d.glyph.encode_utf8(&mut buf), d.x as f64, d.baseline as f64);
        }
        match self.ctx.get_image_data(0.0, 0.0, width as f64, height as f64) {
            Ok(img) => img.data().0.chunks_exact(4).map(|p| p[3]).collect(),
            Err(_) => vec![0; (width * height) as usize],
        }
    }
}

// ---------------------------------------------------------------------------
// Wrapping

/// A title wrapped into at most two lines. Offsets are in world units at
/// `TITLE_SIZE`.
#[derive(Clone, Debug, PartialEq)]
pub struct TitleLayout {
    pub lines: Vec<Line>,
    /// The title didn't fit and ends with "…".
    pub truncated: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Each glyph and its pen position from the start of the line.
    pub glyphs: Vec<(char, f32)>,
    pub width: f32,
}

/// Wraps `title` into at most two lines no wider than `max_width` (world
/// units), breaking between words where it can. If the rest doesn't fit on
/// the second line, it is cut and ends with "…".
pub fn layout_title(text: &mut dyn TextRenderer, title: &str, weight: Weight, max_width: f32) -> TitleLayout {
    let mut width = |s: &str| text.measure(s, weight, MEASURE_PX) * (TITLE_SIZE / MEASURE_PX);
    let words: Vec<&str> = title.split_whitespace().collect();
    let all = words.join(" ");
    if all.is_empty() {
        return TitleLayout { lines: Vec::new(), truncated: false };
    }
    if width(&all) <= max_width {
        return TitleLayout { lines: vec![line(&mut width, &all)], truncated: false };
    }

    // First line: as many whole words as fit; a single word too long for
    // the line is broken between characters.
    let mut first = String::new();
    let mut used = 0;
    for w in &words {
        let candidate = if first.is_empty() { w.to_string() } else { format!("{first} {w}") };
        if width(&candidate) > max_width {
            break;
        }
        first = candidate;
        used += 1;
    }
    let mut rest = words[used..].join(" ");
    if first.is_empty() {
        let cut = longest_prefix(&mut width, &rest, "", max_width).max(1);
        let split = char_boundary(&rest, cut);
        first = rest[..split].to_string();
        rest = rest[split..].to_string();
    }

    let (second, truncated) = if width(&rest) <= max_width {
        (rest, false)
    } else {
        let keep = longest_prefix(&mut width, &rest, "…", max_width);
        let kept = rest[..char_boundary(&rest, keep)].trim_end();
        (format!("{kept}{ELLIPSIS}"), true)
    };
    TitleLayout { lines: vec![line(&mut width, &first), line(&mut width, &second)], truncated }
}

/// The most characters of `s` that, followed by `suffix`, fit in `max_width`.
fn longest_prefix(width: &mut dyn FnMut(&str) -> f32, s: &str, suffix: &str, max_width: f32) -> usize {
    let n = s.chars().count();
    let (mut lo, mut hi) = (0, n);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let candidate = format!("{}{suffix}", s[..char_boundary(s, mid)].trim_end());
        if width(&candidate) <= max_width { lo = mid } else { hi = mid - 1 }
    }
    lo
}

/// The byte index of the `n`th character boundary.
fn char_boundary(s: &str, n: usize) -> usize {
    s.char_indices().nth(n).map_or(s.len(), |(i, _)| i)
}

/// Pen positions come from measuring each prefix, so kerning is kept.
fn line(width: &mut dyn FnMut(&str) -> f32, s: &str) -> Line {
    let glyphs = s.char_indices().filter(|(_, c)| !c.is_whitespace()).map(|(i, c)| (c, width(&s[..i]))).collect();
    Line { glyphs, width: width(s) }
}

// ---------------------------------------------------------------------------
// Atlas

/// Where one glyph sits in the atlas, at one level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AtlasCell {
    /// Top-left corner and size, in atlas pixels.
    pub pos: [u32; 2],
    pub size: [u32; 2],
    /// Pen position of the baseline within the cell, in pixels.
    pub origin: [f32; 2],
}

/// Every glyph of every title at each level, shelf-packed into one bitmap.
pub(crate) struct Atlas {
    pub width: u32,
    pub height: u32,
    /// The levels actually packed (all of `LEVELS` unless the atlas would be too tall).
    pub levels: Vec<u32>,
    pub cells: HashMap<(char, Weight, u32), AtlasCell>,
    /// Alpha, mip level 0.
    pub pixels: Vec<u8>,
}

impl Atlas {
    /// Packs and draws `glyphs`. Drops the largest levels if the atlas
    /// would be taller than `max_height`.
    pub fn build(text: &mut dyn TextRenderer, glyphs: &BTreeSet<(char, Weight)>, max_height: u32) -> Atlas {
        let mut levels = LEVELS.to_vec();
        loop {
            let (cells, height, draws) = pack(text, glyphs, &levels);
            if height <= max_height || levels.len() == 1 {
                let height = height.min(max_height).max(8);
                let pixels = text.draw_atlas(ATLAS_WIDTH, height, &draws);
                return Atlas { width: ATLAS_WIDTH, height, levels, cells, pixels };
            }
            levels.pop();
        }
    }

    /// The packed level to draw with when one world unit covers
    /// `device_px_per_unit` device pixels: the smallest level at least as
    /// large as the text on screen, else the largest.
    pub fn level_for(&self, device_px_per_unit: f32) -> u32 {
        let wanted = device_px_per_unit * 0.9;
        self.levels.iter().copied().find(|&l| l as f32 >= wanted).unwrap_or(*self.levels.last().unwrap_or(&1))
    }
}

type Packed = (HashMap<(char, Weight, u32), AtlasCell>, u32, Vec<AtlasDraw>);

fn pack(text: &mut dyn TextRenderer, glyphs: &BTreeSet<(char, Weight)>, levels: &[u32]) -> Packed {
    let mut cells = HashMap::new();
    let mut draws = Vec::new();
    let (mut x, mut y, mut shelf) = (0u32, 0u32, 0u32);
    for &level in levels {
        let px = TITLE_SIZE * level as f32;
        let ascent = (ASCENT * px).ceil() as u32;
        let height = ascent + (DESCENT * px).ceil() as u32 + 2 * GLYPH_PAD;
        for &(glyph, weight) in glyphs {
            let mut buf = [0u8; 4];
            let advance = text.measure(glyph.encode_utf8(&mut buf), weight, px);
            // Extra room on both sides for overhangs (italic-like shapes, wide accents).
            let overhang = (0.15 * px).ceil() as u32;
            let width = round_up(advance.ceil().max(1.0) as u32 + 2 * overhang + 2 * GLYPH_PAD, 8);
            if x + width > ATLAS_WIDTH {
                x = 0;
                y += shelf;
                shelf = 0;
            }
            let origin = [(GLYPH_PAD + overhang) as f32, (GLYPH_PAD + ascent) as f32];
            cells.insert((glyph, weight, level), AtlasCell { pos: [x, y], size: [width, height], origin });
            draws.push(AtlasDraw { glyph, weight, px, x: (x as f32) + origin[0], baseline: (y as f32) + origin[1] });
            x += width;
            shelf = shelf.max(round_up(height, 8));
        }
    }
    (cells, round_up(y + shelf, 8), draws)
}

fn round_up(v: u32, to: u32) -> u32 {
    v.div_ceil(to) * to
}

/// Box-filtered mip levels below `pixels` (alpha, `width` × `height`), down to `levels` in all.
pub(crate) fn mipmaps(pixels: &[u8], width: u32, height: u32, levels: u32) -> Vec<(u32, u32, Vec<u8>)> {
    let mut out = Vec::new();
    let (mut w, mut h, mut src) = (width, height, pixels.to_vec());
    for _ in 1..levels {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0u8; (nw * nh) as usize];
        for y in 0..nh {
            for x in 0..nw {
                let at = |dx: u32, dy: u32| {
                    let (sx, sy) = ((2 * x + dx).min(w - 1), (2 * y + dy).min(h - 1));
                    u32::from(src[(sy * w + sx) as usize])
                };
                next[(y * nw + x) as usize] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
            }
        }
        out.push((nw, nh, next.clone()));
        (w, h, src) = (nw, nh, next);
    }
    out
}

// ---------------------------------------------------------------------------
// Glyph quads

/// One glyph quad. Must match `GlyphInstance::ATTRIBUTES` and `text.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct GlyphInstance {
    /// Top-left corner and size of the quad, in world units.
    pub pos: [f32; 2],
    pub size: [f32; 2],
    /// The same rectangle in the atlas, in texture coordinates (0–1).
    pub uv_pos: [f32; 2],
    pub uv_size: [f32; 2],
    /// Non-premultiplied sRGB.
    pub color: [f32; 4],
    /// x: 1 for a minor node's title (fades out as it becomes a pill).
    pub flags: [f32; 4],
}

impl GlyphInstance {
    pub(crate) const ATTRIBUTES: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
        0 => Float32x2, // pos
        1 => Float32x2, // size
        2 => Float32x2, // uv_pos
        3 => Float32x2, // uv_size
        4 => Float32x4, // color
        5 => Float32x4, // flags
    ];

    pub(crate) fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::ATTRIBUTES,
        }
    }
}

/// A title placed in its box, ready to become glyph quads at any level.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlacedTitle {
    pub layout: TitleLayout,
    pub weight: Weight,
    pub center: [f32; 2],
    pub color: [f32; 4],
    pub minor: bool,
}

/// Glyph quads for every title at `level`, sized so one atlas pixel covers
/// `1 / level` of a CSS pixel at scale 1.
pub(crate) fn glyph_instances(titles: &[PlacedTitle], atlas: &Atlas, level: u32) -> Vec<GlyphInstance> {
    let px_per_unit = level as f32; // the level's font size is TITLE_SIZE × level px
    let (aw, ah) = (atlas.width as f32, atlas.height as f32);
    let mut out = Vec::new();
    for t in titles {
        let n = t.layout.lines.len() as f32;
        // Baseline of the first line, so the block of lines is centered in the box.
        let first_baseline = t.center[1] - (n - 1.0) * LINE_HEIGHT * 0.5 + BASELINE_DROP * TITLE_SIZE;
        for (i, line) in t.layout.lines.iter().enumerate() {
            let x0 = t.center[0] - line.width * 0.5;
            let baseline = first_baseline + i as f32 * LINE_HEIGHT;
            for &(c, pen) in &line.glyphs {
                let Some(cell) = atlas.cells.get(&(c, t.weight, level)) else { continue };
                out.push(GlyphInstance {
                    pos: [x0 + pen - cell.origin[0] / px_per_unit, baseline - cell.origin[1] / px_per_unit],
                    size: [cell.size[0] as f32 / px_per_unit, cell.size[1] as f32 / px_per_unit],
                    uv_pos: [cell.pos[0] as f32 / aw, cell.pos[1] as f32 / ah],
                    uv_size: [cell.size[0] as f32 / aw, cell.size[1] as f32 / ah],
                    color: t.color,
                    flags: [if t.minor { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0],
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 13 world units per character at TITLE_SIZE 13 would be too wide; the
    /// stub gives half the size per character: 6.5 units.
    fn wrap(title: &str, max: f32) -> TitleLayout {
        layout_title(&mut StubText, title, Weight::Regular, max)
    }

    fn text(l: &Line) -> String {
        l.glyphs.iter().map(|(c, _)| c).collect()
    }

    #[test]
    fn short_title_is_one_line() {
        let l = wrap("Treaty of Versailles", 140.0);
        assert_eq!(l.lines.len(), 1);
        assert!(!l.truncated);
        assert_eq!(text(&l.lines[0]), "TreatyofVersailles"); // spaces have no quad
        assert!((l.lines[0].width - 20.0 * 6.5).abs() < 1e-3);
        // Pen positions are prefix widths.
        assert_eq!(l.lines[0].glyphs[1], ('r', 6.5));
        assert_eq!(l.lines[0].glyphs[6], ('o', 7.0 * 6.5));
    }

    #[test]
    fn wraps_between_words() {
        // 21 characters fit in 140 units.
        let l = wrap("The Great Depression begins in America", 140.0);
        assert_eq!(l.lines.len(), 2);
        assert!(!l.truncated);
        assert_eq!(text(&l.lines[0]), "TheGreatDepression");
        assert_eq!(text(&l.lines[1]), "beginsinAmerica");
        assert!(l.lines.iter().all(|line| line.width <= 140.0));
    }

    #[test]
    fn long_title_ends_with_an_ellipsis() {
        let l = wrap("A very long title that cannot possibly fit on two lines of a node box", 140.0);
        assert_eq!(l.lines.len(), 2);
        assert!(l.truncated);
        let second = text(&l.lines[1]);
        assert!(second.ends_with('…'), "{second}");
        assert!(l.lines[1].width <= 140.0);
    }

    #[test]
    fn one_huge_word_is_broken() {
        let l = wrap(&"x".repeat(60), 140.0);
        assert_eq!(l.lines[0].glyphs.len(), 21);
        assert!(l.truncated);
        assert_eq!(wrap("", 140.0).lines.len(), 0);
        assert_eq!(wrap("   ", 140.0).lines.len(), 0);
    }

    #[test]
    fn non_ascii_titles_wrap_on_char_boundaries() {
        let l = wrap("Ostpolitik – „Wandel durch Annäherung“, Brandt’s 1970 treaties and more", 140.0);
        assert_eq!(l.lines.len(), 2);
        assert!(l.lines.iter().all(|line| line.width <= 140.0));
    }

    #[test]
    fn atlas_packs_every_glyph_at_every_level() {
        let glyphs: BTreeSet<_> = "abc…".chars().flat_map(|c| [(c, Weight::Regular), (c, Weight::Bold)]).collect();
        let atlas = Atlas::build(&mut StubText, &glyphs, 2048);
        assert_eq!(atlas.levels, LEVELS);
        assert_eq!(atlas.cells.len(), glyphs.len() * LEVELS.len());
        assert_eq!(atlas.pixels.len(), (atlas.width * atlas.height) as usize);
        assert_eq!(atlas.height % 8, 0);
        // No two cells overlap.
        let cells: Vec<_> = atlas.cells.values().collect();
        for (i, a) in cells.iter().enumerate() {
            assert!(a.pos[0] + a.size[0] <= atlas.width && a.pos[1] + a.size[1] <= atlas.height);
            for b in &cells[i + 1..] {
                let apart = a.pos[0] + a.size[0] <= b.pos[0]
                    || b.pos[0] + b.size[0] <= a.pos[0]
                    || a.pos[1] + a.size[1] <= b.pos[1]
                    || b.pos[1] + b.size[1] <= a.pos[1];
                assert!(apart, "{a:?} {b:?}");
            }
        }
        assert_eq!(atlas.level_for(0.5), 1);
        assert_eq!(atlas.level_for(1.0), 1);
        assert_eq!(atlas.level_for(2.0), 2);
        assert_eq!(atlas.level_for(3.0), 4);
        assert_eq!(atlas.level_for(8.0), 4);
    }

    #[test]
    fn atlas_drops_large_levels_when_too_tall() {
        let glyphs: BTreeSet<_> = ('a'..='z').map(|c| (c, Weight::Regular)).collect();
        // Level 1 alone is one 40 px shelf; adding level 2 makes it 56 px.
        let atlas = Atlas::build(&mut StubText, &glyphs, 48);
        assert_eq!(atlas.levels, vec![1]);
        assert_eq!(atlas.height, 40);
        assert_eq!(atlas.level_for(4.0), 1);
    }

    #[test]
    fn mipmaps_average() {
        let px = [0u8, 255, 255, 0, 100, 100, 100, 100];
        let mips = mipmaps(&px, 4, 2, 3);
        // (0 + 255 + 100 + 100) / 4, rounded.
        assert_eq!(mips[0], (2, 1, vec![114, 114]));
        assert_eq!(mips[1], (1, 1, vec![114]));
        let mips = mipmaps(&[0, 255, 0, 255], 2, 2, 2);
        assert_eq!(mips[0], (1, 1, vec![128]));
    }

    #[test]
    fn glyph_quads_sit_in_the_box() {
        let glyphs: BTreeSet<_> = "ab".chars().map(|c| (c, Weight::Bold)).collect();
        let atlas = Atlas::build(&mut StubText, &glyphs, 2048);
        let layout = layout_title(&mut StubText, "ab", Weight::Bold, 140.0);
        let title = PlacedTitle { layout, weight: Weight::Bold, center: [100.0, 50.0], color: [1.0; 4], minor: false };
        for level in LEVELS {
            let quads = glyph_instances(std::slice::from_ref(&title), &atlas, level);
            assert_eq!(quads.len(), 2);
            // "ab" is 13 units wide, centered on x = 100: the pen starts at 93.5.
            let cell = atlas.cells[&('a', Weight::Bold, level)];
            assert!((quads[0].pos[0] + cell.origin[0] / level as f32 - 93.5).abs() < 1e-3);
            assert!(quads[0].pos[1] < 50.0 && quads[0].pos[1] + quads[0].size[1] > 50.0);
            assert!(quads[1].pos[0] > quads[0].pos[0]);
        }
    }
}
