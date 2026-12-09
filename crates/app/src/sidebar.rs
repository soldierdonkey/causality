//! The sidebar: the graph's thesis and essay, a legend, the filters and the
//! index of every node. It sits beside the canvas (which shrinks to make
//! room), collapses to a tab, and remembers that in localStorage.
//! `node_index.rs` orders the index and `filters.rs` holds the filter state;
//! this file draws them. See `docs/features/sidebar.md` and
//! `docs/features/filters.md`.

use cg_content_model::Graph;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{Element, HtmlElement, KeyboardEvent};

use crate::canvas::{self, Shared};
use crate::filters::{self, Filter};
use crate::markdown;
use crate::nav;
use crate::node_index::{self, Entry};
use cg_renderer::Strength;

/// The localStorage key that remembers whether the sidebar is open.
const OPEN_KEY: &str = "cg.sidebar.open";

/// The time-scale slider's range, in percent of the automatic width.
const TIME_SCALE_MIN: u32 = 3; // matches canvas::TIME_SCALE_MIN
const TIME_SCALE_MAX: u32 = 100;

/// What the sidebar shows, from the graph: plain data, so it builds natively.
#[derive(Clone)]
pub struct SidebarData {
    pub graph: Graph,
    pub title: String,
    /// The thesis as inline HTML (emphasis, links, wiki links; no `<p>`).
    pub thesis_html: Option<String>,
    /// The overview's Markdown body as HTML.
    pub essay_html: String,
    /// Each category with its color, in the order the author wrote them.
    pub legend: Vec<(String, String)>,
    /// Some node has no category, so the legend and filters list "Uncategorized".
    pub uncategorized: bool,
    pub entries: Vec<Entry>,
    /// The earliest start and latest end, in a dated graph.
    pub span: Option<(i64, i64)>,
    /// Show a link back to the landing page.
    pub home: bool,
}

/// What `graph` puts in the sidebar. `home`: there is a landing page worth linking to.
pub fn data(graph: &Graph, home: bool) -> SidebarData {
    let title_of = |id: &str| graph.node(id).map(|n| n.title.clone());
    let overview = &graph.overview;
    SidebarData {
        graph: graph.clone(),
        title: overview.title.clone(),
        thesis_html: overview.thesis.as_deref().filter(|t| !t.trim().is_empty()).map(|t| markdown::render_inline(t, &title_of)),
        essay_html: markdown::render(&overview.body_md, &title_of),
        legend: overview.categories.iter().map(|(name, color)| (name.clone(), color.clone())).collect(),
        uncategorized: graph.nodes.iter().any(|n| n.category.is_none()),
        entries: node_index::entries(graph),
        span: if graph.timeline { filters::date_span(graph) } else { None },
        home,
    }
}

/// Whether the sidebar starts open: yes, unless the reader collapsed it.
pub fn load_open() -> bool {
    storage().and_then(|s| s.get_item(OPEN_KEY).ok().flatten()).is_none_or(|v| v != "false")
}

fn save_open(open: bool) {
    if let Some(s) = storage() {
        let _ = s.set_item(OPEN_KEY, if open { "true" } else { "false" });
    }
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

/// A function that edits the filter and tells the canvas.
trait Change: Fn(&dyn Fn(&mut Filter)) + Copy + Send + Sync + 'static {}
impl<T: Fn(&dyn Fn(&mut Filter)) + Copy + Send + Sync + 'static> Change for T {}

/// What the sidebar asks the canvas to do.
#[derive(Clone, Copy)]
pub(crate) struct Actions {
    pub state: StoredValue<Option<Shared>, LocalStorage>,
}

impl Actions {
    fn with(&self, f: impl FnOnce(&Shared)) {
        if let Some(state) = self.state.get_value() {
            f(&state);
        }
    }

    fn filter_changed(&self, filter: &Filter) {
        self.with(|s| canvas::set_filter(s, filter.clone()));
    }

    fn open(&self, node: usize) {
        self.with(|s| nav::open_node(s, node));
    }

    fn open_id(&self, id: &str) {
        self.with(|s| nav::open_node_by_id(s, id));
    }

    fn time_scale(&self, factor: f64) {
        self.with(|s| canvas::set_time_scale(s, factor));
    }

    fn highlight(&self, node: Option<usize>, reveal: bool) {
        self.with(|s| canvas::highlight(s, node, reveal));
    }
}

#[component]
pub(crate) fn Sidebar(
    data: SidebarData,
    open: RwSignal<bool>,
    filter: RwSignal<Filter>,
    time_scale: RwSignal<f64>,
    actions: Actions,
) -> impl IntoView {
    let SidebarData { graph, title, thesis_html, essay_html, legend, uncategorized, entries, span, home } = data;
    let has_essay = !essay_html.trim().is_empty();
    let toggle = move |to: bool| {
        open.set(to);
        save_open(to);
        focus_soon(if to { ".sidebar-collapse" } else { ".sidebar-tab" });
    };
    let change = move |edit: &dyn Fn(&mut Filter)| {
        filter.update(|f| edit(f));
        actions.filter_changed(&filter.get_untracked());
    };
    // A wiki link in the thesis or the essay opens its node.
    let on_wiki_click = move |e: web_sys::MouseEvent| {
        if let Some(id) = wiki_link_target(&e) {
            e.prevent_default(); // the link's `href` is only a placeholder
            actions.open_id(&id);
        }
    };

    let time_view = span.map(|_| time_scale_view(time_scale, actions));
    let legend_view = legend_view(&legend, uncategorized, filter, change);
    let filters_view = filters_view(&legend, uncategorized, span, filter, change);
    let index_view = index_view(graph, entries, filter, actions);
    view! {
        <aside
            class="sidebar"
            id="sidebar"
            aria-label="Overview"
            hidden=move || (!open.get()).then_some("")
        >
            <header class="sidebar-header">
                <button
                    class="sidebar-collapse"
                    type="button"
                    aria-label="Collapse the sidebar"
                    aria-expanded="true"
                    aria-controls="sidebar"
                    on:click=move |_| toggle(false)
                >
                    "‹"
                </button>
                {home.then(|| view! { <a class="sidebar-home" href="#/">"All graphs"</a> })}
                <h1 class="sidebar-title">{title}</h1>
                {thesis_html.map(|t| view! { <p class="sidebar-thesis" inner_html=t on:click=on_wiki_click></p> })}
            </header>
            {has_essay.then(|| view! {
                <details class="sidebar-section sidebar-essay-section" open=true>
                    <summary>"Essay"</summary>
                    <div class="sidebar-essay" inner_html=essay_html on:click=on_wiki_click></div>
                </details>
            })}
            {legend_view}
            {time_view}
            {filters_view}
            {index_view}
        </aside>
        <button
            class="sidebar-tab"
            type="button"
            aria-expanded="false"
            aria-controls="sidebar"
            hidden=move || open.get().then_some("")
            on:click=move |_| toggle(true)
        >
            "Overview ›"
        </button>
    }
}

/// A slider that compacts the timeline's horizontal scale, so more of the
/// graph fits on screen at once (dated graphs only).
fn time_scale_view(time_scale: RwSignal<f64>, actions: Actions) -> impl IntoView + use<> {
    let percent = move || (time_scale.get() * 100.0).round() as u32;
    view! {
        <section class="sidebar-section sidebar-time" aria-labelledby="time-heading">
            <h2 id="time-heading">"Time scale"</h2>
            <label class="time-scale">
                <span class="time-scale-label">"Compact time: " <output>{move || format!("{}%", percent())}</output></span>
                <input
                    type="range"
                    name="time-scale"
                    aria-label="Time scale, as a percentage of the full width"
                    min=TIME_SCALE_MIN.to_string()
                    max=TIME_SCALE_MAX.to_string()
                    step="1"
                    prop:value=move || percent().to_string()
                    on:input=move |e| {
                        if let Ok(v) = event_target_value(&e).parse::<u32>() {
                            actions.time_scale(f64::from(v) / 100.0);
                        }
                    }
                />
            </label>
            <button
                class="filter-reset"
                type="button"
                hidden=move || (percent() == TIME_SCALE_MAX).then_some("")
                on:click=move |_| {
                    actions.time_scale(1.0);
                }
            >
                "Full width"
            </button>
        </section>
    }
}

/// The category swatches (a click switches the category's filter) and the
/// styles of major, minor and root nodes.
fn legend_view<C: Change>(
    legend: &[(String, String)],
    uncategorized: bool,
    filter: RwSignal<Filter>,
    change: C,
) -> impl IntoView + use<C> {
    let mut items: Vec<(Option<String>, String, String)> =
        legend.iter().map(|(name, color)| (Some(name.clone()), name.clone(), color.clone())).collect();
    if uncategorized {
        items.push((None, "Uncategorized".into(), cg_content_model::NEUTRAL_GREY.into()));
    }
    let categories = items
        .into_iter()
        .map(|(key, label, color)| {
            let key_on = key.clone();
            let on = move || filter.with(|f| f.category_on(key_on.as_deref()));
            let on_aria = on.clone();
            view! {
                <li>
                    <button
                        class="legend-item"
                        class:off=move || !on()
                        type="button"
                        aria-pressed=move || on_aria().to_string()
                        on:click=move |_| change(&|f: &mut Filter| f.toggle_category(key.as_deref()))
                    >
                        <span class="legend-swatch" style:background=color></span>
                        {label}
                    </button>
                </li>
            }
        })
        .collect_view();
    view! {
        <section class="sidebar-section sidebar-legend" aria-labelledby="legend-heading">
            <h2 id="legend-heading">"Legend"</h2>
            <ul class="legend-categories">{categories}</ul>
            <ul class="legend-kinds">
                <li><span class="legend-key legend-key-major" aria-hidden="true"></span>"Major event"</li>
                <li><span class="legend-key legend-key-minor" aria-hidden="true"></span>"Minor event"</li>
                <li><span class="legend-key legend-key-root" aria-hidden="true"></span>"Root"</li>
            </ul>
        </section>
    }
}

/// The filter controls, and the button that puts them all back.
fn filters_view<C: Change>(
    legend: &[(String, String)],
    uncategorized: bool,
    span: Option<(i64, i64)>,
    filter: RwSignal<Filter>,
    change: C,
) -> impl IntoView + use<C> {
    let mut names: Vec<(Option<String>, String)> = legend.iter().map(|(n, _)| (Some(n.clone()), n.clone())).collect();
    if uncategorized {
        names.push((None, "Uncategorized".into()));
    }
    let categories = (!names.is_empty()).then(|| {
        let boxes = names
            .into_iter()
            .map(|(key, label)| {
                let key_on = key.clone();
                view! {
                    <label class="filter-option">
                        <input
                            type="checkbox"
                            name="category"
                            prop:checked=move || filter.with(|f| f.category_on(key_on.as_deref()))
                            on:change=move |_| change(&|f: &mut Filter| f.toggle_category(key.as_deref()))
                        />
                        {label}
                    </label>
                }
            })
            .collect_view();
        view! { <fieldset class="filter-group"><legend>"Category"</legend>{boxes}</fieldset> }
    });
    let kinds = view! {
        <fieldset class="filter-group">
            <legend>"Kind"</legend>
            <label class="filter-option">
                <input
                    type="checkbox"
                    name="kind"
                    value="major"
                    prop:checked=move || filter.with(|f| f.major)
                    on:change=move |_| change(&|f: &mut Filter| f.major = !f.major)
                />
                "Major"
            </label>
            <label class="filter-option">
                <input
                    type="checkbox"
                    name="kind"
                    value="minor"
                    prop:checked=move || filter.with(|f| f.minor)
                    on:change=move |_| change(&|f: &mut Filter| f.minor = !f.minor)
                />
                "Minor"
            </label>
        </fieldset>
    };
    let dates = span.map(|span| date_range_view(span, filter, change));
    let strengths = [
        (Strength::Weak, "Show every arrow"),
        (Strength::Moderate, "Moderate and stronger"),
        (Strength::Strong, "Strong only"),
    ]
    .map(|(strength, label)| {
        view! {
            <label class="filter-option">
                <input
                    type="radio"
                    name="min-strength"
                    prop:checked=move || filter.with(|f| f.min_strength == strength)
                    on:change=move |_| change(&|f: &mut Filter| f.min_strength = strength)
                />
                {label}
            </label>
        }
    });
    view! {
        <details class="sidebar-section sidebar-filters" open=true>
            <summary>"Filters"</summary>
            {categories}
            {kinds}
            {dates}
            <fieldset class="filter-group">
                <legend>"Arrows"</legend>
                {strengths}
            </fieldset>
            <button
                class="filter-reset"
                type="button"
                hidden=move || filter.with(|f| f.is_default()).then_some("")
                on:click=move |_| change(&|f: &mut Filter| *f = Filter::default())
            >
                "Reset filters"
            </button>
        </details>
    }
}

/// Two handles on one track, from the graph's earliest start to its latest end.
fn date_range_view<C: Change>(span: (i64, i64), filter: RwSignal<Filter>, change: C) -> impl IntoView + use<C> {
    let range = move || filter.with(|f| f.range.unwrap_or(span));
    let label = move || {
        let (lo, hi) = range();
        format!("{} – {}", filters::month_label(lo), filters::month_label(hi))
    };
    let (min, max) = (span.0.to_string(), span.1.to_string());
    let (min_hi, max_hi) = (min.clone(), max.clone());
    let middle = (span.0 + span.1) / 2;
    // When both handles are at one end, the one that can still move must be on top.
    let lo_on_top = move || range().0 > middle;
    view! {
        <fieldset class="filter-group filter-dates">
            <legend>"Date range"</legend>
            <output class="filter-range-label" aria-live="polite">{label}</output>
            <div class="range">
                <input
                    class="range-lo"
                    class:top=lo_on_top
                    type="range"
                    aria-label="Earliest date"
                    min=min
                    max=max
                    step="1"
                    prop:value=move || range().0.to_string()
                    on:input=move |e| {
                        if let Ok(v) = event_target_value(&e).parse::<i64>() {
                            change(&|f: &mut Filter| {
                                let hi = f.range.map_or(span.1, |r| r.1);
                                f.set_range(v.min(hi), hi, span);
                            });
                        }
                    }
                />
                <input
                    class="range-hi"
                    type="range"
                    aria-label="Latest date"
                    min=min_hi
                    max=max_hi
                    step="1"
                    prop:value=move || range().1.to_string()
                    on:input=move |e| {
                        if let Ok(v) = event_target_value(&e).parse::<i64>() {
                            change(&|f: &mut Filter| {
                                let lo = f.range.map_or(span.0, |r| r.0);
                                f.set_range(lo, v.max(lo), span);
                            });
                        }
                    }
                />
            </div>
        </fieldset>
    }
}

/// The searchable list of every node. It is the accessible version of the
/// graph: real buttons, one tab stop, arrow keys between them.
fn index_view(graph: Graph, entries: Vec<Entry>, filter: RwSignal<Filter>, actions: Actions) -> impl IntoView + use<> {
    let query = RwSignal::new(String::new());
    let total = entries.len();
    let graph = StoredValue::new(graph);
    // The node whose entry is the list's tab stop: the last one focused.
    let cursor = RwSignal::new(entries.first().map(|e| e.node));
    let titles = StoredValue::new(entries.iter().map(|e| (e.node, e.title.clone())).collect::<Vec<_>>());
    let visible = move |node: usize| {
        titles.with_value(|t| t.iter().find(|(n, _)| *n == node).is_some_and(|(_, title)| query.with(|q| node_index::matches_search(title, q))))
    };
    let first_visible = move || titles.with_value(|t| t.iter().map(|(n, _)| *n).find(|&n| visible(n)));
    let tab_stop = move |node: usize| {
        let current = cursor.get().filter(|&c| visible(c)).or_else(first_visible);
        current == Some(node)
    };
    let matches = move || titles.with_value(|t| t.iter().filter(|(n, _)| visible(*n)).count());

    let items = entries
        .into_iter()
        .map(|e| {
            let node = e.node;
            let Entry { title, date, category, color, minor, .. } = e;
            let label = [Some(title.clone()), date.clone(), category].into_iter().flatten().collect::<Vec<_>>().join(", ");
            view! {
                <li class="index-item" hidden=move || (!visible(node)).then_some("")>
                    <button
                        class="index-entry"
                        class:minor=minor
                        class:greyed=move || filter.with(|f| graph.with_value(|g| !f.matches(&g.nodes[node])))
                        type="button"
                        data-node=node.to_string()
                        aria-label=label
                        tabindex=move || if tab_stop(node) { "0" } else { "-1" }
                        on:focus=move |e: web_sys::FocusEvent| {
                            cursor.set(Some(node));
                            // Only the keyboard pans: a click is about to open the node anyway.
                            let from_keyboard = e
                                .target()
                                .and_then(|t| t.dyn_into::<Element>().ok())
                                .is_some_and(|t| t.matches(":focus-visible").unwrap_or(false));
                            actions.highlight(Some(node), from_keyboard);
                        }
                        on:blur=move |_| actions.highlight(None, false)
                        on:click=move |_| actions.open(node)
                    >
                        <span class="index-dot" style:background=color aria-hidden="true"></span>
                        <span class="index-title">{title}</span>
                        {date.map(|d| view! { <span class="index-date">{d}</span> })}
                    </button>
                </li>
            }
        })
        .collect_view();

    let on_list_key = move |e: KeyboardEvent| step_focus(&e);
    let on_search_key = move |e: KeyboardEvent| match e.key().as_str() {
        "ArrowDown" => {
            e.prevent_default();
            focus_soon_now(".index-item:not([hidden]) .index-entry");
        }
        "Escape" if !query.with(|q| q.is_empty()) => {
            e.prevent_default();
            query.set(String::new());
        }
        _ => {}
    };
    view! {
        <details class="sidebar-section sidebar-index" open=true>
            <summary>"Index " <span class="index-count">{format!("({total})")}</span></summary>
            <input
                class="index-search"
                type="search"
                placeholder="Search by title"
                aria-label="Search the index by title"
                autocomplete="off"
                prop:value=move || query.get()
                on:input=move |e| query.set(event_target_value(&e))
                on:keydown=on_search_key
            />
            <p class="index-status" role="status">
                {move || {
                    let n = matches();
                    if query.with(|q| q.trim().is_empty()) {
                        String::new()
                    } else if n == 0 {
                        "No events match.".to_string()
                    } else {
                        format!("{n} of {total} events")
                    }
                }}
            </p>
            <ul class="index-list" on:keydown=on_list_key>{items}</ul>
        </details>
    }
}

/// Arrow Up and Down, Home and End move between the visible entries.
fn step_focus(e: &KeyboardEvent) {
    let key = e.key();
    if !matches!(key.as_str(), "ArrowDown" | "ArrowUp" | "Home" | "End") {
        return;
    }
    let Some(current) = e.target().and_then(|t| t.dyn_into::<Element>().ok()).and_then(|t| t.closest(".index-entry").ok().flatten())
    else {
        return;
    };
    let Some(list) = current.closest(".index-list").ok().flatten() else { return };
    let Ok(found) = list.query_selector_all(".index-item:not([hidden]) .index-entry") else { return };
    let at = (0..found.length()).find(|&i| found.get(i).is_some_and(|n| n.is_same_node(Some(&current)))).unwrap_or(0);
    let last = found.length().saturating_sub(1);
    let to = match key.as_str() {
        "ArrowDown" => (at + 1).min(last),
        "ArrowUp" => at.saturating_sub(1),
        "Home" => 0,
        _ => last,
    };
    e.prevent_default();
    if let Some(target) = found.get(to).and_then(|n| n.dyn_into::<HtmlElement>().ok()) {
        let _ = target.focus();
    }
}

/// Focuses the first element matching `selector`, now.
fn focus_soon_now(selector: &str) {
    if let Some(element) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.query_selector(selector).ok().flatten())
        .and_then(|e| e.dyn_into::<HtmlElement>().ok())
    {
        let _ = element.focus();
    }
}

/// Focuses the element after the page has shown or hidden what it is in.
fn focus_soon(selector: &'static str) {
    let Some(window) = web_sys::window() else { return };
    let focus = Closure::once_into_js(move || focus_soon_now(selector));
    let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(focus.unchecked_ref(), 0);
}

/// The node id of the wiki link a click landed on, if it did.
fn wiki_link_target(e: &web_sys::MouseEvent) -> Option<String> {
    let target = e.target()?.dyn_into::<Element>().ok()?;
    target.closest("a.wiki-link").ok()??.get_attribute("data-node")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph() -> Graph {
        let files = [
            (
                "overview.md",
                "---\ntitle: The title\nthesis: >\n  An *argument* about [[a]].\ncategories:\n  political: \"#b03a2e\"\n  economic: \"#2e86c1\"\n---\n\nSee [[a]].\n",
            ),
            ("nodes/a.md", "---\ntitle: A\ndate: 1900\ncategory: political\n---\n"),
            ("nodes/b.md", "---\ntitle: B\ndate: 1910..1920\n---\n"),
        ];
        let (graph, diags) = cg_content_model::parse_graph("t", &files, &[]);
        graph.unwrap_or_else(|| panic!("{diags:?}"))
    }

    #[test]
    fn the_sidebar_shows_the_overview() {
        let d = data(&graph(), true);
        assert_eq!(d.title, "The title");
        let thesis = d.thesis_html.as_deref().unwrap();
        assert!(thesis.starts_with("An <em>argument</em> about <a class=\"wiki-link\""), "{thesis}");
        assert!(!thesis.contains("<p>"), "{thesis}");
        assert!(d.essay_html.contains("class=\"wiki-link\"") && d.essay_html.contains("data-node=\"a\""), "{}", d.essay_html);
        assert_eq!(d.legend.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["political", "economic"]);
        // `b` has no category.
        assert!(d.uncategorized);
        assert_eq!(d.entries.len(), 2);
        let span = d.span.unwrap();
        assert!(span.0 < span.1);
        assert!(d.home);
    }

    #[test]
    fn a_free_graph_has_no_date_span() {
        let files = [("overview.md", "---\ntitle: T\n---\n"), ("nodes/a.md", "---\ntitle: A\n---\n")];
        let g = cg_content_model::parse_graph("t", &files, &[]).0.unwrap();
        let d = data(&g, false);
        assert_eq!(d.span, None);
        assert_eq!(d.thesis_html, None);
        assert!(!d.home);
    }
}
