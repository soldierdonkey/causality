//! `window.__cgTest`, for the end-to-end tests: the canvas can't be
//! queried like DOM, so these report what is drawn and where. Compiled only
//! with the `test-hooks` cargo feature, never in the deployed build.
//! See `docs/features/testing.md`.

use cg_renderer::{Emphasis, Hit, NodeKind, lod};
use serde_json::{Value, json};
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;

use crate::canvas::{CanvasState, Shared};

/// Sets `window.__cgTest` to an object of functions, each returning plain data:
/// - `ready()`: a frame has been drawn;
/// - `frames()`: frames drawn so far;
/// - `nodes()`: `{ id, title, x, y, w, h, wx, wy, kind, emphasis, greyed, pill, truncated }`,
///   with the box in CSS pixels from the canvas's top-left, and its center in world units;
/// - `edges()`: `{ source, target, x, y, emphasis, greyed }` (greyed by a filter, or because an end is), with the curve's midpoint in CSS pixels
///   (`x` and `y` are null if the edge isn't drawn);
/// - `camera()`: `{ x, y, scale }`;
/// - `hovered()`: `{ node }` or `{ edge }` (indices), or null;
/// - `asleep()`: whether the layout simulation is asleep;
/// - `flying()`: whether the camera is flying to a new view;
/// - `pinned()`: `{ source, target }` (node ids) of the arrow a click pinned, or null.
pub fn install(state: &Shared) {
    let hooks = js_sys::Object::new();
    let add = |name: &str, f: fn(&CanvasState) -> Value| {
        let state = state.clone();
        let closure = Closure::<dyn Fn() -> JsValue>::new(move || {
            let json = f(&state.borrow()).to_string();
            js_sys::JSON::parse(&json).unwrap_or(JsValue::NULL)
        });
        let _ = js_sys::Reflect::set(&hooks, &name.into(), closure.as_ref());
        closure.forget(); // lives as long as the page
    };
    add("ready", |s| json!(s.frames > 0));
    add("frames", |s| json!(s.frames));
    add("nodes", nodes);
    add("edges", edges);
    add("camera", |s| json!({ "x": s.camera.center[0], "y": s.camera.center[1], "scale": s.camera.scale }));
    add("hovered", |s| match s.hovered {
        Some(Hit::Node(i)) => json!({ "node": i }),
        Some(Hit::Edge(i)) => json!({ "edge": i }),
        None => Value::Null,
    });
    add("asleep", |s| json!(s.layout.is_asleep()));
    add("flying", |s| json!(s.is_flying()));
    add("pinned", |s| match s.pinned_edge() {
        Some(e) => json!({ "source": s.graph.nodes[e.source].id, "target": s.graph.nodes[e.target].id }),
        None => Value::Null,
    });
    if let Some(window) = web_sys::window() {
        let _ = js_sys::Reflect::set(&window, &"__cgTest".into(), &hooks);
    }
}

fn emphasis(e: Emphasis) -> &'static str {
    match e {
        Emphasis::Normal => "normal",
        Emphasis::Hovered => "hovered",
        Emphasis::Lit => "lit",
        Emphasis::Dimmed => "dimmed",
    }
}

fn nodes(s: &CanvasState) -> Value {
    let viewport = s.viewport();
    let pill = lod::is_pill(s.camera.scale);
    s.scene
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let r = n.rect();
            let [x, y] = s.camera.world_to_screen(r.min, viewport);
            let size = r.size();
            json!({
                "id": s.graph.nodes[i].id,
                "title": n.title,
                "x": x, "y": y, "w": size[0] * s.camera.scale, "h": size[1] * s.camera.scale,
                "wx": n.center[0], "wy": n.center[1],
                "kind": if n.kind == NodeKind::Major { "major" } else { "minor" },
                "emphasis": emphasis(n.emphasis),
                "greyed": n.greyed,
                "pill": pill && n.kind == NodeKind::Minor,
                "truncated": s.renderer.as_ref().is_some_and(|r| r.title_truncated(i)),
            })
        })
        .collect()
}

fn edges(s: &CanvasState) -> Value {
    let viewport = s.viewport();
    s.scene
        .edges
        .iter()
        .zip(s.picker.paths())
        .map(|(e, path)| {
            let mid = path.as_ref().map(|p| s.camera.world_to_screen(p.midpoint(), viewport));
            json!({
                "source": s.graph.nodes[e.source].id,
                "target": s.graph.nodes[e.target].id,
                "x": mid.map(|m| m[0]), "y": mid.map(|m| m[1]),
                "emphasis": emphasis(e.emphasis),
                "greyed": e.greyed || s.scene.nodes[e.source].greyed || s.scene.nodes[e.target].greyed,
            })
        })
        .collect()
}
