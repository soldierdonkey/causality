//! The overlay: a node's Markdown in a panel that the camera "dives" into.
//! `Handle::open` and `Handle::close` run the transition frame by frame from
//! Rust (the geometry is `dive.rs`): each frame sets the camera, draws the
//! canvas, and places the panel between the node's screen rectangle and its
//! final one. Closing, or Esc halfway, runs the same function backwards.
//! The panel is a native modal `<dialog>`, so the browser traps focus and
//! makes the page behind it inert. See `docs/features/viewer.md`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use cg_renderer::Camera;
use leptos::html::{Article, Dialog, Div};
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{CssStyleDeclaration, HtmlElement};

use crate::canvas::{self, Shared};
use crate::dive::{self, DURATION_MS, Dive, PANEL_RADIUS_PX, PAPER, REDUCED_DURATION_MS, ScreenRect};
use crate::panel::{self, Connections, Panel};

/// The longest gap between two frames that counts as time passing, in ms. A
/// slow machine still finishes in about the same time; a tab that was hidden
/// for a while doesn't skip the whole transition in one jump.
const MAX_FRAME_MS: f64 = 250.0;
/// What Tab can reach inside the panel.
/// The ruler's background opacity when no overlay is open, matching `.ruler` in `style.css`.
const RULER_ALPHA: f32 = 0.9;
const FOCUSABLE: &str = "button, a[href], [tabindex]:not([tabindex='-1'])";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Closed,
    Opening,
    Open,
    Closing,
}

impl Phase {
    fn name(self) -> &'static str {
        match self {
            Phase::Closed => "closed",
            Phase::Opening => "opening",
            Phase::Open => "open",
            Phase::Closing => "closing",
        }
    }
}

/// Where the transition is.
#[derive(Default)]
struct Run {
    phase: Phase,
    /// 0 closed … 1 open.
    p: f32,
    node: usize,
    /// The camera before opening, and the one that centers the node.
    from: Camera,
    to: Camera,
    reduced: bool,
    /// The timestamp of the last frame, while running.
    last: Option<f64>,
    /// A frame is scheduled.
    scheduled: bool,
    /// What had focus before opening.
    return_focus: Option<HtmlElement>,
}

struct Inner {
    panel: RwSignal<Option<Panel>>,
    phase: RwSignal<Phase>,
    /// The graph has a timeline, so the time ruler stays visible above the panel.
    dated: RwSignal<bool>,
    dialog: NodeRef<Dialog>,
    backdrop: NodeRef<Div>,
    frame: NodeRef<Div>,
    article: NodeRef<Article>,
    content: NodeRef<Div>,
    canvas: RefCell<Option<Shared>>,
    run: RefCell<Run>,
    /// The last press began inside the panel, so a drag that ends in the
    /// margin (selecting text) doesn't close it.
    pressed_inside: Cell<bool>,
}

/// Opens and closes the overlay. Cloning it shares it.
#[derive(Clone)]
pub struct Handle(Rc<Inner>);

impl Handle {
    /// Must be made where Leptos has an owner (in a component).
    pub fn new() -> Self {
        Handle(Rc::new(Inner {
            panel: RwSignal::new(None),
            phase: RwSignal::new(Phase::Closed),
            dated: RwSignal::new(false),
            dialog: NodeRef::new(),
            backdrop: NodeRef::new(),
            frame: NodeRef::new(),
            article: NodeRef::new(),
            content: NodeRef::new(),
            canvas: RefCell::new(None),
            run: RefCell::new(Run::default()),
            pressed_inside: Cell::new(false),
        }))
    }

    /// Gives the overlay the canvas it moves the camera of.
    pub(crate) fn attach(&self, canvas: &Shared) {
        *self.0.canvas.borrow_mut() = Some(canvas.clone());
    }

    /// Opens the overlay of `graph.nodes[node]`. Must not be called while the
    /// canvas state is borrowed.
    pub(crate) fn open(&self, node: usize) {
        let Some(canvas) = self.0.canvas.borrow().clone() else { return };
        if self.0.run.borrow().phase != Phase::Closed {
            return;
        }
        canvas::set_modal(&canvas, true);
        let (from, to, panel, dated) = {
            let s = canvas.borrow();
            let from = s.camera;
            (from, dive::dive_camera(from, s.scene.nodes[node].center), panel::build(&s.graph, node), s.graph.timeline)
        };
        self.0.dated.set(dated);
        {
            let mut run = self.0.run.borrow_mut();
            *run = Run {
                phase: Phase::Opening,
                p: 0.0,
                node,
                from,
                to,
                reduced: prefers_reduced_motion(),
                return_focus: window().document().and_then(|d| d.active_element()).and_then(|e| e.dyn_into().ok()),
                ..Run::default()
            };
        }
        self.0.panel.set(Some(panel));
        self.0.phase.set(Phase::Opening);
        // Everything starts invisible; the first frame runs once the panel's
        // content is in the page, so it can be measured.
        self.set_all("opacity", "0");
        if let Some(dialog) = self.0.dialog.get_untracked() {
            let _ = dialog.show_modal();
        }
        if let Some(article) = self.0.article.get_untracked() {
            let _ = article.focus();
        }
        self.schedule();
    }

    /// Starts closing, from wherever the opening has got to.
    pub fn close(&self) {
        {
            let mut run = self.0.run.borrow_mut();
            if !matches!(run.phase, Phase::Opening | Phase::Open) {
                return;
            }
            run.phase = Phase::Closing;
        }
        self.0.phase.set(Phase::Closing);
        self.schedule();
    }

    fn schedule(&self) {
        if std::mem::replace(&mut self.0.run.borrow_mut().scheduled, true) {
            return;
        }
        let handle = self.clone();
        let frame = Closure::once_into_js(move |timestamp: f64| handle.tick(timestamp));
        let _ = window().request_animation_frame(frame.unchecked_ref());
    }

    /// One frame of the transition.
    fn tick(&self, timestamp: f64) {
        let Some(canvas) = self.0.canvas.borrow().clone() else { return };
        let phase = {
            let mut run = self.0.run.borrow_mut();
            run.scheduled = false;
            let elapsed = run.last.map_or(0.0, |last| (timestamp - last).clamp(0.0, MAX_FRAME_MS));
            run.last = Some(timestamp);
            let duration = if run.reduced { REDUCED_DURATION_MS } else { DURATION_MS };
            let step = (elapsed / duration) as f32;
            match run.phase {
                Phase::Opening => run.p = (run.p + step).min(1.0),
                Phase::Closing => run.p = (run.p - step).max(0.0),
                Phase::Open | Phase::Closed => {
                    run.last = None;
                    return;
                }
            }
            run.phase
        };
        self.apply(&canvas, timestamp);
        let p = self.0.run.borrow().p;
        match phase {
            Phase::Opening if p >= 1.0 => self.finish_open(),
            Phase::Closing if p <= 0.0 => self.finish_close(&canvas),
            _ => self.schedule(),
        }
    }

    /// Sets the camera and the panel for the current progress, and draws the canvas.
    fn apply(&self, canvas: &Shared, timestamp: f64) {
        let (p, node, from, to, reduced) = {
            let run = self.0.run.borrow();
            (run.p, run.node, run.from, run.to, run.reduced)
        };
        let Some(panel) = self.measure() else { return };
        let (viewport, node_rect) = {
            let s = canvas.borrow();
            (s.viewport(), s.scene.nodes[node].rect())
        };
        let pose = dive::pose(&Dive { from, to, viewport, node: node_rect, panel, reduced }, p);
        canvas.borrow_mut().camera = pose.camera;
        canvas::draw_now(canvas, timestamp);

        let color = self.0.panel.with_untracked(|p| p.as_ref().and_then(|p| dive::parse_hex(&p.color)));
        let fill = dive::mix(color.unwrap_or(PAPER), PAPER, pose.fill);
        let t = pose.panel;
        if let Some(article) = self.0.article.get_untracked() {
            let style = css(&article);
            set(&style, "transform-origin", "0 0");
            set(&style, "transform", &format!("translate({}px, {}px) scale({}, {})", t.dx, t.dy, t.sx, t.sy));
            // Scaling would squash the corners; this keeps them round on screen.
            let radius = |s: f32| PANEL_RADIUS_PX / s.max(0.01);
            set(&style, "border-radius", &format!("{}px / {}px", radius(t.sx), radius(t.sy)));
            set(&style, "background-color", &fill);
            set(&style, "opacity", &pose.panel_opacity.to_string());
        }
        if let Some(content) = self.0.content.get_untracked() {
            set(&css(&content), "opacity", &pose.content_opacity.to_string());
        }
        if let Some(backdrop) = self.0.backdrop.get_untracked() {
            set(&css(&backdrop), "opacity", &pose.backdrop_opacity.to_string());
        }
        // The ruler stays above the panel; the map shows through it less as the backdrop fades in.
        if let Some(ruler) = ruler() {
            let alpha = RULER_ALPHA + (1.0 - RULER_ALPHA) * pose.backdrop_opacity;
            set(&css(&ruler), "background-color", &format!("rgba(247, 245, 240, {alpha})"));
        }
    }

    /// The panel's final rectangle on screen, ignoring any transform on it.
    fn measure(&self) -> Option<ScreenRect> {
        let frame = self.0.frame.get_untracked()?;
        let article = self.0.article.get_untracked()?;
        let origin = frame.get_bounding_client_rect();
        Some(ScreenRect {
            x: origin.x() as f32 + article.offset_left() as f32,
            y: origin.y() as f32 + article.offset_top() as f32,
            w: article.offset_width() as f32,
            h: article.offset_height() as f32,
        })
    }

    fn finish_open(&self) {
        {
            let mut run = self.0.run.borrow_mut();
            run.phase = Phase::Open;
            run.last = None;
        }
        self.clear_styles();
        self.0.phase.set(Phase::Open);
        if let Some(article) = self.0.article.get_untracked() {
            let _ = article.focus();
        }
    }

    fn finish_close(&self, canvas: &Shared) {
        let focus = {
            let mut run = self.0.run.borrow_mut();
            run.phase = Phase::Closed;
            run.last = None;
            run.p = 0.0;
            run.return_focus.take()
        };
        self.clear_styles();
        if let Some(ruler) = ruler() {
            let _ = css(&ruler).remove_property("background-color");
        }
        self.0.phase.set(Phase::Closed);
        if let Some(dialog) = self.0.dialog.get_untracked()
            && dialog.open()
        {
            dialog.close();
        }
        canvas::set_modal(canvas, false);
        if let Some(element) = focus.filter(|e| e.is_connected()) {
            let _ = element.focus();
        }
    }

    /// The browser closed the dialog itself: go back to the map now.
    fn closed_by_browser(&self) {
        let Some(canvas) = self.0.canvas.borrow().clone() else { return };
        // The `close` event of our own `dialog.close()` arrives after the
        // fact, and may find the overlay already open again.
        if self.0.dialog.get_untracked().is_none_or(|d| d.open()) {
            return;
        }
        let from = {
            let mut run = self.0.run.borrow_mut();
            if run.phase == Phase::Closed {
                return;
            }
            run.p = 0.0;
            run.from
        };
        canvas.borrow_mut().camera = from;
        self.finish_close(&canvas);
    }

    /// Removes the per-frame styles, so the stylesheet decides again.
    fn clear_styles(&self) {
        let remove = |style: CssStyleDeclaration, props: &[&str]| {
            for prop in props {
                let _ = style.remove_property(prop);
            }
        };
        if let Some(article) = self.0.article.get_untracked() {
            remove(css(&article), &["transform", "transform-origin", "border-radius", "background-color", "opacity"]);
        }
        if let Some(content) = self.0.content.get_untracked() {
            remove(css(&content), &["opacity"]);
        }
        if let Some(backdrop) = self.0.backdrop.get_untracked() {
            remove(css(&backdrop), &["opacity"]);
        }
    }

    fn set_all(&self, prop: &str, value: &str) {
        if let Some(article) = self.0.article.get_untracked() {
            set(&css(&article), prop, value);
        }
        if let Some(content) = self.0.content.get_untracked() {
            set(&css(&content), prop, value);
        }
        if let Some(backdrop) = self.0.backdrop.get_untracked() {
            set(&css(&backdrop), prop, value);
        }
    }

    /// A press or click outside the panel, on the margin, closes it.
    fn press(&self, e: &web_sys::MouseEvent) {
        self.0.pressed_inside.set(self.inside_panel(e));
    }

    fn margin_click(&self, e: &web_sys::MouseEvent) {
        if !self.0.pressed_inside.get() && !self.inside_panel(e) {
            self.close();
        }
    }

    /// Keeps Tab and Shift+Tab inside the dialog: the browser would let focus
    /// leave a modal dialog for its own controls.
    fn keep_focus_inside(&self, e: &web_sys::KeyboardEvent) {
        if e.key() != "Tab" {
            return;
        }
        let (Some(dialog), Some(article)) = (self.0.dialog.get_untracked(), self.0.article.get_untracked()) else {
            return;
        };
        let Ok(found) = dialog.query_selector_all(FOCUSABLE) else { return };
        let item = |i: u32| found.get(i).and_then(|n| n.dyn_into::<HtmlElement>().ok());
        let (Some(first), Some(last)) = (item(0), found.length().checked_sub(1).and_then(item)) else {
            e.prevent_default();
            let _ = article.focus();
            return;
        };
        let active = window().document().and_then(|d| d.active_element());
        let is = |element: &HtmlElement| active.as_ref().is_some_and(|a| a.is_same_node(Some(element)));
        if e.shift_key() && (is(&first) || is(&article)) {
            e.prevent_default();
            let _ = last.focus();
        } else if !e.shift_key() && is(&last) {
            e.prevent_default();
            let _ = first.focus();
        }
    }

    fn inside_panel(&self, e: &web_sys::MouseEvent) -> bool {
        let target = e.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok());
        match (self.0.article.get_untracked(), target) {
            (Some(article), Some(target)) => article.contains(Some(&target)),
            _ => false,
        }
    }
}

/// The element's inline style. (Leptos's `ElementExt::style` is also in scope, so
/// `.style()` is ambiguous.)
fn css(element: &HtmlElement) -> CssStyleDeclaration {
    HtmlElement::style(element)
}

/// The time ruler, if the page has one.
fn ruler() -> Option<HtmlElement> {
    window().document()?.query_selector(".ruler").ok()??.dyn_into().ok()
}

fn set(style: &CssStyleDeclaration, prop: &str, value: &str) {
    let _ = style.set_property(prop, value);
}

fn window() -> web_sys::Window {
    web_sys::window().expect("no window")
}

fn prefers_reduced_motion() -> bool {
    window()
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()
        .flatten()
        .is_some_and(|query| query.matches())
}

/// The overlay's markup. It stays in the page, closed, until a node opens.
#[component]
pub fn Overlay(handle: Handle) -> impl IntoView {
    let inner = &handle.0;
    let (panel, phase, dated) = (inner.panel, inner.phase, inner.dated);
    let (dialog, backdrop, frame, article, content) =
        (inner.dialog, inner.backdrop, inner.frame, inner.article, inner.content);
    let (h_cancel, h_close, h_press, h_click, h_button, h_key) =
        (handle.clone(), handle.clone(), handle.clone(), handle.clone(), handle.clone(), handle.clone());
    let accent = move || panel.with(|p| p.as_ref().map(|p| p.color.clone()).unwrap_or_default());
    view! {
        <dialog
            node_ref=dialog
            class="overlay"
            data-phase=move || phase.get().name()
            data-dated=move || dated.get().then_some("")
            aria-labelledby="overlay-title"
            on:cancel=move |e: web_sys::Event| {
                // Esc: run the closing transition instead of closing at once.
                e.prevent_default();
                h_cancel.close();
            }
            on:close=move |_| h_close.closed_by_browser()
            on:pointerdown=move |e| h_press.press(&e)
            on:click=move |e| h_click.margin_click(&e)
            on:keydown=move |e| h_key.keep_focus_inside(&e)
        >
            <div class="overlay-backdrop" node_ref=backdrop></div>
            <div class="overlay-frame" node_ref=frame>
                <article
                    class="overlay-panel"
                    class:short=move || panel.with(|p| p.as_ref().is_some_and(|p| p.short))
                    node_ref=article
                    tabindex="-1"
                >
                    <div class="overlay-accent" style:background=accent></div>
                    <button class="overlay-close" aria-label="Close" on:click=move |_| h_button.close()>
                        "✕"
                    </button>
                    <div class="overlay-content" node_ref=content>{move || panel.get().map(panel_view)}</div>
                </article>
            </div>
        </dialog>
    }
}

fn panel_view(p: Panel) -> impl IntoView {
    let Panel { title, date, category, color, minor, body_html, sources, caused_by, led_to, .. } = p;
    let has_body = !body_html.trim().is_empty();
    let sources_view = (!sources.is_empty()).then(|| {
        view! {
            <section class="overlay-sources">
                <h2>"Sources"</h2>
                <ul>{sources.into_iter().map(|s| view! { <li inner_html=s></li> }).collect_view()}</ul>
            </section>
        }
    });
    view! {
        <header class="overlay-header">
            <h1 id="overlay-title">{title}</h1>
            <p class="overlay-meta">
                {date.map(|d| view! { <span class="overlay-date">{d}</span> })}
                {category.map(|c| view! {
                    <span class="overlay-chip">
                        <span class="overlay-dot" style:background=color></span>
                        {c}
                    </span>
                })}
                {minor.then(|| view! { <span class="overlay-tag">"Minor"</span> })}
            </p>
        </header>
        {has_body.then(|| view! { <div class="overlay-body" inner_html=body_html></div> })}
        {sources_view}
        <footer class="overlay-links">{connections_view(caused_by)}{connections_view(led_to)}</footer>
    }
}

/// A footer list: the graph's heading for it, then each node with the edge's label.
fn connections_view(c: Connections) -> Option<impl IntoView + use<>> {
    (!c.items.is_empty()).then(|| {
        view! {
            <section class="overlay-connections">
                <h2>{c.heading}</h2>
                <ul>
                    {c.items
                        .into_iter()
                        .map(|i| view! {
                            <li>
                                <span class="overlay-connection-title">{i.title}</span>
                                {i.label.map(|l| view! {
                                    " "
                                    <span class="overlay-connection-label">{format!("– {l}")}</span>
                                })}
                            </li>
                        })
                        .collect_view()}
                </ul>
            </section>
        }
    })
}
