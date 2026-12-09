//! The time ruler: a DOM strip pinned to the top of the canvas, with ticks
//! that adapt to the zoom (millennia down to months), placed with the
//! camera so they line up with the canvas. The renderer draws a faint
//! gridline under each tick. Timeline mode only. See `docs/features/app-shell.md`.

use cg_content_model::date::{MONTHS, civil_from_days, days_from_civil, format_year};
use cg_layout::Timeline;
use cg_renderer::{Camera, Gridline};
use leptos::prelude::*;

/// Ticks are at least this far apart, in CSS pixels.
const MIN_TICK_SPACING_PX: f32 = 90.0;
/// Tick steps in years, smallest first.
const YEAR_STEPS: [i64; 12] = [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000];
/// Tick steps in months, used when a year is wide enough to split.
const MONTH_STEPS: [i64; 3] = [1, 3, 6];
const DAYS_PER_YEAR: f32 = 365.2425;
/// Gridline color and widths: under every tick, and under each year in month mode.
const GRID_COLOR: [f32; 4] = [0.2, 0.2, 0.25, 0.07];
const GRID_COLOR_MAJOR: [f32; 4] = [0.2, 0.2, 0.25, 0.14];

#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    /// World x of the tick.
    pub x: f32,
    /// Screen x, in CSS pixels from the canvas's left side.
    pub screen_x: f32,
    pub label: String,
    /// The start of a year when ticks are months.
    pub major: bool,
}

/// The ticks visible with `camera` over a `viewport` (CSS pixels).
pub fn ticks(timeline: &Timeline, camera: &Camera, viewport: [f32; 2]) -> Vec<Tick> {
    let px_per_year = timeline.units_per_day as f32 * DAYS_PER_YEAR * camera.scale;
    let visible = camera.visible(viewport);
    let first_day = timeline.day_of_x(visible.min[0]).floor() as i64;
    let last_day = timeline.day_of_x(visible.max[0]).ceil() as i64;
    let (y0, _, _) = civil_from_days(first_day);
    let (y1, _, _) = civil_from_days(last_day);
    let tick = |year: i64, month: u32, label: String, major: bool| {
        let x = timeline.x_of_day(days_from_civil(year, month, 1) as f64);
        Tick { x, screen_x: camera.world_to_screen([x, 0.0], viewport)[0], label, major }
    };

    let mut out = Vec::new();
    if let Some(&months) = MONTH_STEPS.iter().find(|&&m| px_per_year * m as f32 / 12.0 >= MIN_TICK_SPACING_PX) {
        for year in y0..=y1 {
            for month in (1..=12).step_by(months as usize) {
                let label = if month == 1 { format_year(year) } else { format!("{} {}", MONTHS[month as usize - 1], format_year(year)) };
                out.push(tick(year, month as u32, label, month == 1));
            }
        }
    } else {
        let step = YEAR_STEPS
            .iter()
            .copied()
            .find(|&s| px_per_year * s as f32 >= MIN_TICK_SPACING_PX)
            .unwrap_or(*YEAR_STEPS.last().unwrap());
        // Round numbers as historians count: 1900, 2000; 100 BCE, 200 BCE.
        // Astronomical year a is 1 − a BCE.
        for year in y0..=y1 {
            let on_step = if year >= 1 { year % step == 0 } else { (1 - year) % step == 0 };
            if on_step {
                out.push(tick(year, 1, format_year(year), false));
            }
        }
    }
    out.retain(|t| t.screen_x >= -MIN_TICK_SPACING_PX && t.screen_x <= viewport[0] + MIN_TICK_SPACING_PX);
    out
}

/// A faint vertical line under each tick, stronger for the start of a year in month mode.
pub fn gridlines(ticks: &[Tick]) -> Vec<Gridline> {
    ticks
        .iter()
        .map(|t| Gridline { x: t.x, width_px: 1.0, color: if t.major { GRID_COLOR_MAJOR } else { GRID_COLOR } })
        .collect()
}

#[component]
pub fn Ruler(ticks: RwSignal<Vec<Tick>>) -> impl IntoView {
    view! {
        <div class="ruler" aria-hidden="true" class:hidden=move || ticks.with(|t| t.is_empty())>
            <For each=move || ticks.get() key=|t| (t.label.clone(), t.screen_x.to_bits()) let:t>
                <span class="tick" class:major=t.major style:left=format!("{}px", t.screen_x)>{t.label}</span>
            </For>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One world unit per day, 1900-01-01 at x = 0.
    fn timeline() -> Timeline {
        Timeline { origin_day: days_from_civil(1900, 1, 1) as f64, units_per_day: 1.0 }
    }

    fn labels(t: &[Tick]) -> Vec<&str> {
        t.iter().map(|t| t.label.as_str()).collect()
    }

    const VP: [f32; 2] = [1000.0, 600.0];

    #[test]
    fn decades_when_zoomed_out() {
        // 0.02 px per day: ~7.3 px per year → 20-year steps (146 px).
        let cam = Camera { center: [20_000.0, 0.0], scale: 0.02 };
        let t = ticks(&timeline(), &cam, VP);
        assert!(labels(&t).contains(&"1960"));
        assert!(t.iter().all(|t| t.label.parse::<i64>().unwrap() % 20 == 0));
        assert!(t.windows(2).all(|w| w[1].screen_x - w[0].screen_x >= MIN_TICK_SPACING_PX));
        // Screen x matches the camera.
        let x1960 = timeline().x_of_day(days_from_civil(1960, 1, 1) as f64);
        let tick = t.iter().find(|t| t.label == "1960").unwrap();
        assert!((tick.screen_x - cam.world_to_screen([x1960, 0.0], VP)[0]).abs() < 1e-3);
    }

    #[test]
    fn months_when_zoomed_in() {
        // 1 px per day: 30 px per month → 3-month steps (91 px).
        let cam = Camera { center: [days_from_civil(1919, 6, 1) as f32 - days_from_civil(1900, 1, 1) as f32, 0.0], scale: 1.0 };
        let t = ticks(&timeline(), &cam, VP);
        let l = labels(&t);
        assert!(l.contains(&"1919") && l.contains(&"Apr 1919") && l.contains(&"Jul 1919"), "{l:?}");
        assert!(t.iter().find(|t| t.label == "1919").unwrap().major);
        assert_eq!(gridlines(&t).len(), t.len());
    }

    #[test]
    fn bce_ticks_count_like_historians() {
        let tl = Timeline { origin_day: days_from_civil(-99, 1, 1) as f64, units_per_day: 1.0 / 365.0 };
        // ~1 px per year at scale 1 → 100-year steps.
        let cam = Camera { center: [0.0, 0.0], scale: 1.0 };
        let l: Vec<String> = ticks(&tl, &cam, VP).into_iter().map(|t| t.label).collect();
        assert!(l.contains(&"100 BCE".to_string()) && l.contains(&"200 BCE".to_string()) && l.contains(&"100".to_string()), "{l:?}");
        assert!(!l.contains(&"1 BCE".to_string()));
    }
}
