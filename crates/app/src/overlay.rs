//! The overlay: a node's Markdown in a panel that the camera "dives" into.
//! `Handle::open` and `Handle::close` run the transition frame by frame from
//! Rust (the geometry is `dive.rs`): each frame sets the camera, draws the
//! canvas, and places the panel between the node's screen rectangle and its
//! final one. Closing, or Esc halfway, runs the same function backwards.
//! The panel is a native modal `<dialog>`, so the browser traps focus and
//! makes the page behind it inert. Opening another node while it is open
//! (`Handle::open` again) is a "hop": the content cross-fades while the
//! camera flies to the node. The arrow buttons in the side margins and the
//! links inside the panel start hops through `nav.rs`.
//! See `docs/features/viewer.md` and `docs/features/navigation.md`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use cg_renderer::{Camera, OVERLAY_FLY_MS};
use leptos::html::{Article, Dialog, Div};
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{CssStyleDeclaration, HtmlElement};

use crate::canvas::{self, Shared};
use crate::dive::{self, DURATION_MS, Dive, PANEL_RADIUS_PX, PAPER, REDUCED_DURATION_MS, ScreenRect};
use crate::nav;
use crate::panel::{self, Connection, Connections, Panel};
use crate::router;

/// The longest gap between two frames that counts as time passing, in ms. A
/// slow machine still finishes in about the same time; a tab that was hidden
/// for a while doesn't skip the whole transition in one jump.
const MAX_FRAME_MS: f64 = 250.0;
/// The ruler's background opacity when no overlay is open, matching `.ruler` in `style.css`.
const RULER_ALPHA: f32 = 0.9;
/// The gap between an arrow button and its tooltip, in CSS pixels.
const ARROW_TIP_GAP_PX: f64 = 8.0;
/// What Tab can reach inside the panel.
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
    /// Another node is being opened while the overlay is open.
    hop: Option<Hop>,
}

/// The change from one node's content to another's while the overlay stays
/// open: the old content fades out, the panel's data is swapped, and the new
/// content fades in, while the camera flies to the new node.
struct Hop {
    /// 0 to 1: the content is at its faintest at 0.5, where the swap happens.
    t: f32,
    /// The data to swap in, until it has been.
    panel: Option<Panel>,
    /// Reduced motion: no camera flight, and a shorter fade.
    reduced: bool,
}

/// The tooltip of the arrow button the pointer or focus is on.
#[derive(Clone, Debug, PartialEq)]
struct ArrowTip {
    title: String,
    label: Option<String>,
    /// Where it points, in CSS pixels from the window's top-left.
    x: f64,
    y: f64,
    /// It belongs to a button in the left margin, so it opens to the right.
    left: bool,
}

struct Inner {
    panel: RwSignal<Option<Panel>>,
    phase: RwSignal<Phase>,
    /// The graph has a timeline, so the time ruler stays visible above the panel.
    dated: RwSignal<bool>,
    /// The tooltip of the arrow button the pointer or focus is on.
    arrow_tip: RwSignal<Option<ArrowTip>>,
    dialog: NodeRef<Dialog>,
    backdrop: NodeRef<Div>,
    frame: NodeRef<Div>,
    article: NodeRef<Article>,
    content: NodeRef<Div>,
    /// The arrow buttons in the side margins.
    arrows: NodeRef<Div>,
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
            arrow_tip: RwSignal::new(None),
            dialog: NodeRef::new(),
            backdrop: NodeRef::new(),
            frame: NodeRef::new(),
            article: NodeRef::new(),
            content: NodeRef::new(),
            arrows: NodeRef::new(),
            canvas: RefCell::new(None),
            run: RefCell::new(Run::default()),
            pressed_inside: Cell::new(false),
        }))
    }

    /// Gives the overlay the canvas it moves the camera of.
    pub(crate) fn attach(&self, canvas: &Shared) {
        *self.0.canvas.borrow_mut() = Some(canvas.clone());
    }

    /// Opens the overlay of `graph.nodes[node]`: the camera dives into the
    /// node. If the overlay is already open, hops to that node instead. Does
    /// nothing while it is opening or closing. Must not be called while the
    /// canvas state is borrowed.
    pub(crate) fn open(&self, node: usize) {
        let Some(canvas) = self.0.canvas.borrow().clone() else { return };
        let phase = self.0.run.borrow().phase;
        match phase {
            Phase::Closed => {}
            Phase::Open => return self.hop(&canvas, node),
            Phase::Opening | Phase::Closing => return,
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
                reduced: canvas::prefers_reduced_motion(),
                return_focus: focus_origin(),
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

    /// Switches the open overlay to another node: the content cross-fades
    /// while the camera flies to it, and closing from then on zooms out from
    /// that node. Does nothing if it is the node already shown.
    fn hop(&self, canvas: &Shared, node: usize) {
        let (panel, center) = {
            let s = canvas.borrow();
            (panel::build(&s.graph, node), s.scene.nodes[node].center)
        };
        let to = {
            let mut run = self.0.run.borrow_mut();
            if run.node == node {
                return;
            }
            run.node = node;
            run.to.center = center;
            run.from.center = center;
            let reduced = canvas::prefers_reduced_motion();
            run.hop = Some(match run.hop.take() {
                // Still showing the old node: only the destination changes.
                Some(hop) if hop.t < 0.5 => Hop { panel: Some(panel), ..hop },
                // The previous node is fading back in: fade it out again from where it is.
                Some(hop) => Hop { t: 1.0 - hop.t, panel: Some(panel), reduced },
                None => Hop { t: 0.0, panel: Some(panel), reduced },
            });
            run.to
        };
        canvas::fly_to(canvas, to, Some(OVERLAY_FLY_MS));
        self.schedule();
    }

    /// Runs a hop forward by `elapsed` ms. Returns whether it is still running.
    fn advance_hop(&self, elapsed: f64) -> bool {
        let (opacity, swap, done) = {
            let mut run = self.0.run.borrow_mut();
            let Some(hop) = &mut run.hop else { return false };
            let duration = if hop.reduced { REDUCED_DURATION_MS } else { OVERLAY_FLY_MS };
            hop.t = (hop.t + (elapsed / duration) as f32).min(1.0);
            let swap = if hop.t >= 0.5 { hop.panel.take() } else { None };
            let (opacity, done) = (dive::hop_opacity(hop.t), hop.t >= 1.0);
            if done {
                run.hop = None;
                run.last = None;
            }
            (opacity, swap, done)
        };
        if let Some(panel) = swap {
            self.show(panel);
        }
        if done {
            self.clear_faded();
        } else {
            self.set_faded(&opacity.to_string());
        }
        !done
    }

    /// Replaces the panel's data: a new node's content, scrolled to the top,
    /// with focus on the panel (the control that was used is gone).
    fn show(&self, panel: Panel) {
        self.0.arrow_tip.set(None);
        self.0.panel.set(Some(panel));
        if let Some(content) = self.0.content.get_untracked() {
            content.set_scroll_top(0);
        }
        if let Some(article) = self.0.article.get_untracked() {
            let _ = article.focus();
        }
    }

    /// Starts closing, from wherever the opening has got to.
    pub fn close(&self) {
        let pending = {
            let mut run = self.0.run.borrow_mut();
            if !matches!(run.phase, Phase::Opening | Phase::Open) {
                return;
            }
            run.phase = Phase::Closing;
            // A hop that hasn't swapped yet: the transition runs on the node it was heading to.
            run.hop.take().and_then(|hop| hop.panel)
        };
        if let Some(panel) = pending {
            self.show(panel);
        }
        if let Some(canvas) = self.0.canvas.borrow().clone() {
            canvas::cancel_fly(&canvas); // the transition sets the camera itself
        }
        self.0.arrow_tip.set(None);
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

    /// One frame of the transition, or of a hop while the overlay is open.
    fn tick(&self, timestamp: f64) {
        let Some(canvas) = self.0.canvas.borrow().clone() else { return };
        let (phase, elapsed) = {
            let mut run = self.0.run.borrow_mut();
            run.scheduled = false;
            let elapsed = run.last.map_or(0.0, |last| (timestamp - last).clamp(0.0, MAX_FRAME_MS));
            run.last = Some(timestamp);
            let duration = if run.reduced { REDUCED_DURATION_MS } else { DURATION_MS };
            let step = (elapsed / duration) as f32;
            match run.phase {
                Phase::Opening => run.p = (run.p + step).min(1.0),
                Phase::Closing => run.p = (run.p - step).max(0.0),
                Phase::Open if run.hop.is_some() => {}
                Phase::Open | Phase::Closed => {
                    run.last = None;
                    return;
                }
            }
            (run.phase, elapsed)
        };
        if phase == Phase::Open {
            // The camera is flown by the canvas's own frames.
            if self.advance_hop(elapsed) {
                self.schedule();
            }
            return;
        }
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
        self.set_faded(&pose.content_opacity.to_string());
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
        // In the canvas's own coordinates, like the node's rectangle: the
        // canvas starts where the sidebar ends.
        let [left, top] = self.0.canvas.borrow().as_ref().map_or([0.0, 0.0], |c| c.borrow().origin());
        Some(ScreenRect {
            x: origin.x() as f32 + article.offset_left() as f32 - left,
            y: origin.y() as f32 + article.offset_top() as f32 - top,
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
        // The address may have changed while it was opening.
        if let Some(canvas) = self.0.canvas.borrow().clone() {
            router::reconcile(&canvas);
        }
    }

    fn finish_close(&self, canvas: &Shared) {
        let (focus, node) = {
            let mut run = self.0.run.borrow_mut();
            run.phase = Phase::Closed;
            run.last = None;
            run.p = 0.0;
            run.hop = None;
            (run.return_focus.take(), run.node)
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
        // Focus goes back to the index entry the reader came from (the entry
        // of the node they ended on), else to the canvas area.
        let element = focus.filter(|e| e.is_connected()).map(|element| {
            if element.matches(".index-entry").unwrap_or(false) { index_entry(node).unwrap_or(element) } else { element }
        });
        if let Some(element) = element {
            let _ = element.focus();
        }
        // The address may have changed while it was closing.
        router::reconcile(canvas);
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
        canvas::cancel_fly(&canvas);
        canvas.borrow_mut().camera = from;
        router::closed_by_browser(&canvas);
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
        self.clear_faded();
        if let Some(backdrop) = self.0.backdrop.get_untracked() {
            remove(css(&backdrop), &["opacity"]);
        }
    }

    fn set_all(&self, prop: &str, value: &str) {
        if let Some(article) = self.0.article.get_untracked() {
            set(&css(&article), prop, value);
        }
        self.set_faded(value);
        if let Some(backdrop) = self.0.backdrop.get_untracked() {
            set(&css(&backdrop), prop, value);
        }
    }

    /// Sets the opacity of what fades with the content: the panel's text and
    /// the arrow buttons in the margins.
    fn set_faded(&self, opacity: &str) {
        for element in self.faded() {
            set(&css(&element), "opacity", opacity);
        }
    }

    fn clear_faded(&self) {
        for element in self.faded() {
            let _ = css(&element).remove_property("opacity");
        }
    }

    fn faded(&self) -> Vec<HtmlElement> {
        let content = self.0.content.get_untracked().map(|e| (*e).clone().unchecked_into::<HtmlElement>());
        let arrows = self.0.arrows.get_untracked().map(|e| (*e).clone().unchecked_into::<HtmlElement>());
        content.into_iter().chain(arrows).collect()
    }

    /// A press or click outside the panel, on the margin, closes it.
    fn press(&self, e: &web_sys::MouseEvent) {
        self.0.pressed_inside.set(self.inside_panel(e));
    }

    /// A click anywhere in the dialog: on a wiki link it navigates; on empty
    /// margin it closes.
    fn click(&self, e: &web_sys::MouseEvent) {
        if let Some(id) = wiki_link_target(e) {
            e.prevent_default(); // the link's `href` is only a placeholder
            if let Some(canvas) = self.0.canvas.borrow().clone() {
                nav::open_node_by_id(&canvas, &id);
            }
        } else if !self.0.pressed_inside.get() && !self.inside_panel(e) {
            self.leave();
        }
    }

    /// Closes the overlay on the reader's request (Esc, ✕, a click on the margin).
    fn leave(&self) {
        match self.0.canvas.borrow().clone() {
            Some(canvas) => nav::close(&canvas),
            None => self.close(),
        }
    }

    /// Opens a connected node, from a footer item or an arrow button.
    fn go(&self, node: usize) {
        if let Some(canvas) = self.0.canvas.borrow().clone() {
            nav::open_node(&canvas, node);
        }
    }

    /// Shows the tooltip of the arrow button that the pointer or focus is on.
    fn show_arrow_tip(&self, e: &web_sys::Event, item: &Connection, left: bool) {
        let Some(button) = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) else { return };
        let rect = button.get_bounding_client_rect();
        self.0.arrow_tip.set(Some(ArrowTip {
            title: item.title.clone(),
            label: item.label.clone(),
            x: if left { rect.right() + ARROW_TIP_GAP_PX } else { rect.left() - ARROW_TIP_GAP_PX },
            y: rect.top() + rect.height() / 2.0,
            left,
        }));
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
        let Some(target) = e.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok()) else { return false };
        // The arrow buttons are in the margin but aren't empty margin.
        let in_arrows = self.0.arrows.get_untracked().is_some_and(|arrows| arrows.contains(Some(&target)));
        in_arrows || self.0.article.get_untracked().is_some_and(|article| article.contains(Some(&target)))
    }
}

/// The element's inline style. (Leptos's `ElementExt::style` is also in scope, so
/// `.style()` is ambiguous.)
fn css(element: &HtmlElement) -> CssStyleDeclaration {
    HtmlElement::style(element)
}

/// Where focus goes back to when the overlay closes: the sidebar's index
/// entry that was focused when a node opened, if that is where it was opened
/// from; otherwise the canvas area.
fn focus_origin() -> Option<HtmlElement> {
    let document = window().document()?;
    let entry = document.active_element().filter(|e| e.matches(".index-entry").unwrap_or(false));
    entry.or(document.query_selector(".canvas-area").ok()?)?.dyn_into().ok()
}

/// The index entry of a node, if the sidebar has one.
fn index_entry(node: usize) -> Option<HtmlElement> {
    window().document()?.query_selector(&format!(".index-entry[data-node=\"{node}\"]")).ok()??.dyn_into().ok()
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

/// The node id of the wiki link a click landed on, if it did.
fn wiki_link_target(e: &web_sys::MouseEvent) -> Option<String> {
    let target = e.target()?.dyn_into::<web_sys::Element>().ok()?;
    target.closest("a.wiki-link").ok()??.get_attribute("data-node")
}

/// The overlay's markup. It stays in the page, closed, until a node opens.
#[component]
pub fn Overlay(handle: Handle) -> impl IntoView {
    let inner = &handle.0;
    let (panel, phase, dated, arrow_tip) = (inner.panel, inner.phase, inner.dated, inner.arrow_tip);
    let (dialog, backdrop, frame, article, content, arrows) =
        (inner.dialog, inner.backdrop, inner.frame, inner.article, inner.content, inner.arrows);
    let (h_cancel, h_close, h_press, h_click, h_button, h_key) =
        (handle.clone(), handle.clone(), handle.clone(), handle.clone(), handle.clone(), handle.clone());
    // The reactive blocks must be `Send`, which an `Rc` isn't: keep the handle where Leptos can copy a key to it.
    let local = StoredValue::new_local(handle.clone());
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
                h_cancel.leave();
            }
            on:close=move |_| h_close.closed_by_browser()
            on:pointerdown=move |e| h_press.press(&e)
            on:click=move |e| h_click.click(&e)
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
                    <button class="overlay-close" aria-label="Close" on:click=move |_| h_button.leave()>
                        "✕"
                    </button>
                    <div class="overlay-content" node_ref=content>
                        {move || panel.get().map(|p| panel_view(p, &local.get_value()))}
                    </div>
                </article>
            </div>
            <div class="overlay-arrows" node_ref=arrows>
                {move || panel.get().map(|p| arrows_view(&p, &local.get_value()))}
            </div>
            {move || arrow_tip.get().map(|t| view! {
                <div
                    class="overlay-arrow-tip"
                    role="tooltip"
                    data-side=if t.left { "left" } else { "right" }
                    style:left=format!("{}px", t.x)
                    style:top=format!("{}px", t.y)
                >
                    <strong>{t.title}</strong>
                    {t.label.map(|l| view! { <span>{l}</span> })}
                </div>
            })}
        </dialog>
    }
}

fn panel_view(p: Panel, handle: &Handle) -> impl IntoView + use<> {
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
        <footer class="overlay-links">
            {connections_view(caused_by, handle)}
            {connections_view(led_to, handle)}
        </footer>
    }
}

/// A footer list: the graph's heading for it, then each node, as a button that
/// opens it, with the edge's label.
fn connections_view(c: Connections, handle: &Handle) -> Option<impl IntoView + use<>> {
    let handle = handle.clone();
    (!c.items.is_empty()).then(|| {
        view! {
            <section class="overlay-connections">
                <h2>{c.heading}</h2>
                <ul>
                    {c.items
                        .into_iter()
                        .map(|i| {
                            let (handle, node) = (handle.clone(), i.node);
                            view! {
                            <li>
                                <button class="overlay-connection-link" type="button" on:click=move |_| handle.go(node)>
                                    {i.title}
                                </button>
                                {i.label.map(|l| view! {
                                    " "
                                    <span class="overlay-connection-label">{format!("– {l}")}</span>
                                })}
                            </li>
                            }
                        })
                        .collect_view()}
                </ul>
            </section>
        }
    })
}

/// The arrow buttons for the side margins: causes on the left, effects on the right.
fn arrows_view(p: &Panel, handle: &Handle) -> impl IntoView + use<> {
    view! {
        {arrow_column(&p.caused_by, true, handle)}
        {arrow_column(&p.led_to, false, handle)}
    }
}

/// One margin's column of arrow buttons, one per connection, in the order of the footer list.
fn arrow_column(c: &Connections, left: bool, handle: &Handle) -> Option<impl IntoView + use<>> {
    (!c.items.is_empty()).then(|| {
        let name = c.heading.trim_matches(|ch: char| ch == '←' || ch == '→' || ch.is_whitespace()).to_string();
        let buttons = c.items.iter().cloned().map(|item| arrow_button(item, left, handle)).collect_view();
        view! {
            <nav class="overlay-arrow-column" data-side=if left { "causes" } else { "effects" } aria-label=name>
                {buttons}
            </nav>
        }
    })
}

/// An arrow and the connected node's title (cut to two lines); its tooltip,
/// on hover or focus, has the whole title and the edge's label.
fn arrow_button(item: Connection, left: bool, handle: &Handle) -> impl IntoView + use<> {
    let node = item.node;
    let label = match &item.label {
        Some(l) => format!("{} – {l}", item.title),
        None => item.title.clone(),
    };
    let (go, show, show_again, hide, hide_again) =
        (handle.clone(), handle.clone(), handle.clone(), handle.clone(), handle.clone());
    let (tip_a, tip_b) = (item.clone(), item.clone());
    let title = item.title;
    view! {
        <button
            class="overlay-arrow"
            type="button"
            aria-label=label
            on:click=move |_| go.go(node)
            on:mouseenter=move |e: web_sys::MouseEvent| show.show_arrow_tip(&e, &tip_a, left)
            on:focus=move |e: web_sys::FocusEvent| show_again.show_arrow_tip(&e, &tip_b, left)
            on:mouseleave=move |_| hide.0.arrow_tip.set(None)
            on:blur=move |_| hide_again.0.arrow_tip.set(None)
        >
            <span class="overlay-arrow-glyph" aria-hidden="true">{if left { "←" } else { "→" }}</span>
            <span class="overlay-arrow-title">{title}</span>
        </button>
    }
}
