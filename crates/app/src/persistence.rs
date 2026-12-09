//! Keeps dragged positions in the reader's browser (localStorage), makes the
//! layout download for authors, and draws the layout buttons and the upload
//! instructions. `canvas.rs` does the moving.
//! See `docs/features/persistence.md`.

use std::io::{Cursor, Write};

use cg_content_model::writeback::set_position_in_file;
use cg_content_model::{Graph, Position, SAVED_LAYOUT_VERSION, SavedLayout};
use leptos::html::Dialog;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

/// How long the downloaded file's address is kept for the browser to read it.
const REVOKE_AFTER_MS: i32 = 30_000;

/// What **Download layout** did, for the dialog that follows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Downloaded {
    pub graph_id: String,
    /// Node files in the zip. With none, nothing was downloaded.
    pub files: usize,
}

/// The localStorage key of a graph's saved layout.
fn key(graph_id: &str) -> String {
    format!("cg:layout:{graph_id}")
}

/// `None` when the browser refuses storage (private windows, blocked cookies).
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

/// The saved anchors of `graph` as (node index, position), or `None` if
/// nothing is saved for it.
pub fn load(graph: &Graph) -> Option<Vec<(usize, Position)>> {
    let json = storage()?.get_item(&key(&graph.id)).ok()??;
    Some(decode(graph, &json))
}

/// Stores `changed`, the anchors that differ from the ones the graph opened
/// with, replacing what was there.
pub fn save(graph: &Graph, changed: &[(usize, Position)]) {
    let written = storage().is_some_and(|s| s.set_item(&key(&graph.id), &encode(graph, changed)).is_ok());
    if !written {
        web_sys::console::warn_1(&"The layout couldn't be saved in this browser.".into());
    }
}

pub fn clear(graph: &Graph) {
    if let Some(s) = storage() {
        let _ = s.remove_item(&key(&graph.id));
    }
}

/// The saved-layout JSON for some nodes (docs/data-map.md).
pub fn encode(graph: &Graph, anchors: &[(usize, Position)]) -> String {
    let layout = SavedLayout::new(anchors.iter().map(|&(i, p)| (graph.nodes[i].id.clone(), p)));
    serde_json::to_string(&layout).expect("a layout is plain data")
}

/// Ids no longer in the graph are ignored, and so is anything unreadable or
/// of another version.
fn decode(graph: &Graph, json: &str) -> Vec<(usize, Position)> {
    let Ok(layout) = serde_json::from_str::<SavedLayout>(json) else { return Vec::new() };
    if layout.version != SAVED_LAYOUT_VERSION {
        return Vec::new();
    }
    layout
        .anchors
        .iter()
        .filter_map(|(id, &p)| Some((graph.nodes.iter().position(|n| &n.id == id)?, p.into())))
        .collect()
}

/// Offers `<graph-id>-layout.zip`: the node files that `changes` alters, and
/// `layout.json`. With no changes there is nothing to download.
pub fn download(graph: &Graph, changes: &[(usize, Position)]) -> Result<Downloaded, String> {
    let done = Downloaded { graph_id: graph.id.clone(), files: changes.len() };
    if !changes.is_empty() {
        let bytes = layout_zip(graph, changes, now())?;
        offer(&format!("{}-layout.zip", graph.id), &bytes).map_err(|e| format!("{e:?}"))?;
    }
    Ok(done)
}

/// The zip's bytes: each changed node file under `nodes/`, identical to the
/// original but for its position, and `layout.json` for `cg apply-layout`.
fn layout_zip(graph: &Graph, changes: &[(usize, Position)], modified: DateTime) -> Result<Vec<u8>, String> {
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(modified);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let mut add = |path: &str, text: &str| -> Result<(), String> {
        zip.start_file(path, options).map_err(|e| e.to_string())?;
        zip.write_all(text.as_bytes()).map_err(|e| e.to_string())
    };
    for &(i, position) in changes {
        let node = &graph.nodes[i];
        let text = set_position_in_file(&node.source_text(), position)
            .ok_or_else(|| format!("{} has no header block.", node.source_path))?;
        add(&node.source_path, &text)?;
    }
    add("layout.json", &encode(graph, changes))?;
    Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
}

/// The reader's local time, so unzipped files aren't dated 1980.
fn now() -> DateTime {
    if !cfg!(target_arch = "wasm32") {
        return DateTime::default();
    }
    let d = js_sys::Date::new_0();
    DateTime::from_date_and_time(
        d.get_full_year() as u16,
        d.get_month() as u8 + 1,
        d.get_date() as u8,
        d.get_hours() as u8,
        d.get_minutes() as u8,
        d.get_seconds() as u8,
    )
    .unwrap_or_default()
}

/// Has the browser save `bytes` as a file called `name`.
fn offer(name: &str, bytes: &[u8]) -> Result<(), wasm_bindgen::JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
    let options = web_sys::BlobPropertyBag::new();
    options.set_type("application/zip");
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)?;
    let link: web_sys::HtmlAnchorElement = document.create_element("a")?.unchecked_into();
    link.set_href(&url);
    link.set_download(name);
    link.click();
    let revoke = Closure::once_into_js(move || {
        let _ = web_sys::Url::revoke_object_url(&url);
    });
    window.set_timeout_with_callback_and_timeout_and_arguments_0(revoke.unchecked_ref(), REVOKE_AFTER_MS)?;
    Ok(())
}

/// The layout buttons, top right, shown only while this graph has a saved
/// layout.
#[component]
pub fn Toolbar(
    saved: RwSignal<bool>,
    on_reset: impl Fn() + Copy + Send + Sync + 'static,
    on_download: impl Fn() + Copy + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <Show when=move || saved.get()>
            <div class="layout-toolbar" role="toolbar" aria-label="Layout">
                <button type="button" on:click=move |_| on_reset()>"Reset layout"</button>
                <button type="button" on:click=move |_| on_download()>"Download layout"</button>
            </div>
        </Show>
    }
}

/// The dialog after **Download layout**: how to put the files on GitHub, or
/// why there are none. Closing it (button or Esc) clears `result`.
#[component]
pub fn UploadDialog(result: RwSignal<Option<Result<Downloaded, String>>>) -> impl IntoView {
    let dialog = NodeRef::<Dialog>::new();
    Effect::new(move |_| {
        if let Some(d) = dialog.get()
            && !d.open()
        {
            let _ = d.show_modal();
        }
    });
    move || {
        result.get().map(|r| {
            let (title, body) = match r {
                Ok(Downloaded { graph_id, files: 0 }) => (
                    "Nothing to download",
                    view! { <p>"The files of " <code>{graph_id}</code> " already say this layout."</p> }.into_any(),
                ),
                Ok(done) => ("Layout downloaded", instructions(done).into_any()),
                Err(e) => ("The layout couldn't be downloaded", view! { <p>{e}</p> }.into_any()),
            };
            view! {
                <dialog node_ref=dialog class="upload-dialog" aria-labelledby="upload-title"
                    on:close=move |_| result.set(None)>
                    <h2 id="upload-title">{title}</h2>
                    {body}
                    <form method="dialog"><button>"Close"</button></form>
                </dialog>
            }
        })
    }
}

fn instructions(done: Downloaded) -> impl IntoView {
    let Downloaded { graph_id, files } = done;
    let count = if files == 1 { "1 node file".to_string() } else { format!("{files} node files") };
    view! {
        <p>
            <code>{format!("{graph_id}-layout.zip")}</code>
            {format!(" holds {count} with their new positions. Unzip it, then to publish:")}
        </p>
        <ol>
            <li>"On GitHub, open " <code>{format!("content/{graph_id}/nodes/")}</code> "."</li>
            <li>"Choose " <b>"Add file"</b> " → " <b>"Upload files"</b> "."</li>
            <li>"Drag in everything inside the unzipped " <code>"nodes"</code> " folder, keeping any subfolders."</li>
            <li>"Commit the changes. The site updates in a few minutes."</li>
        </ol>
        <p>
            "With a local copy, run "
            <code>{format!("cg apply-layout layout.json content/{graph_id}")}</code>
            " instead."
        </p>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads a zip back as (name, text) pairs.
    fn unzip(bytes: Vec<u8>) -> Vec<(String, String)> {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        (0..zip.len())
            .map(|i| {
                let mut file = zip.by_index(i).unwrap();
                let mut text = String::new();
                std::io::Read::read_to_string(&mut file, &mut text).unwrap();
                (file.name().to_string(), text)
            })
            .collect()
    }

    #[test]
    fn the_zip_holds_changed_files_and_layout_json() {
        let files = [
            ("overview.md", "---\ntitle: T\n---\n"),
            ("nodes/a.md", "\u{feff}---\r\ntitle: A # keep\r\n---\r\n\r\nBody ![x](../x.png)  \r\n\r\n"),
            ("nodes/sub/ü.md", "---\ntitle: U\nposition: [1, 2]\n---\n"),
            ("nodes/untouched.md", "---\ntitle: C\n---\n"),
        ];
        let g = cg_content_model::parse_graph("g", &files, &["x.png"]).0.unwrap();
        let at = |id: &str| g.nodes.iter().position(|n| n.id == id).unwrap();
        let changes = [(at("a"), Position { x: Some(4), y: 5 }), (at("ü"), Position { x: Some(6), y: 7 })];
        let out = unzip(layout_zip(&g, &changes, DateTime::default()).unwrap());
        assert_eq!(
            out,
            [
                (
                    "nodes/a.md".to_string(),
                    "\u{feff}---\r\ntitle: A # keep\r\nposition: { x: 4, y: 5 }\r\n---\r\n\r\nBody ![x](../x.png)  \r\n\r\n".to_string()
                ),
                ("nodes/sub/ü.md".to_string(), "---\ntitle: U\nposition: { x: 6, y: 7 }\n---\n".to_string()),
                ("layout.json".to_string(), r#"{"version":1,"anchors":{"a":{"x":4,"y":5},"ü":{"x":6,"y":7}}}"#.to_string()),
            ]
        );
    }

    fn graph() -> Graph {
        let files = [
            ("overview.md", "---\ntitle: T\n---\n"),
            ("nodes/a.md", "---\ntitle: A\n---\n"),
            ("nodes/b.md", "---\ntitle: B\n---\n"),
        ];
        cg_content_model::parse_graph("g", &files, &[]).0.unwrap()
    }

    #[test]
    fn round_trip_by_node_id() {
        let g = graph();
        let anchors = [(0, Position { x: Some(2), y: 3 }), (1, Position { x: None, y: -4 })];
        assert_eq!(decode(&g, &encode(&g, &anchors)), anchors);
        assert_eq!(key("g"), "cg:layout:g");
    }

    #[test]
    fn stale_and_broken_values_are_ignored() {
        let g = graph();
        let json = r#"{"version":1,"anchors":{"gone":{"y":1},"b":{"y":2}}}"#;
        assert_eq!(decode(&g, json), [(1, Position { x: None, y: 2 })]);
        assert!(decode(&g, r#"{"version":2,"anchors":{"b":{"y":2}}}"#).is_empty());
        assert!(decode(&g, "not json").is_empty());
    }
}
