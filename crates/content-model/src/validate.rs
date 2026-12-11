//! Checks that need the whole graph, and assembly of the final `Graph`.

use std::collections::HashMap;

use crate::contrast;
use crate::diagnostic::Diagnostic;
use crate::graph::{BUNDLE_VERSION, Graph, NEUTRAL_GREY, Node, Overview};
use crate::read::{RawNode, RawOverview};
use crate::images::{self, Target};
use crate::suggest::{closest, did_you_mean, is_kebab, kebab};
use crate::wikilink;

pub(crate) const OVERVIEW_PATH: &str = "overview.md";

/// Builds the graph from its raw files. Returns `None` if any error was reported.
pub(crate) fn build(
    graph_id: &str,
    overview: Option<RawOverview>,
    raw_nodes: Vec<RawNode>,
    assets: &[&str],
    diags: &mut Vec<Diagnostic>,
) -> Option<Graph> {
    let Some(overview) = overview else {
        diags.push(
            Diagnostic::error(OVERVIEW_PATH, 1, "This graph has no `overview.md`. Every graph folder needs one.")
                .with_suggestion(Some("Create `overview.md` next to the `nodes` folder, with at least a `title:`.".into())),
        );
        return None;
    };
    if raw_nodes.is_empty() {
        diags.push(
            Diagnostic::warning(OVERVIEW_PATH, 1, "This graph has no nodes yet.")
                .with_suggestion(Some("Add `.md` files to the `nodes` folder.".into())),
        );
    }

    let nodes = unique_nodes(raw_nodes, diags);
    let edges = crate::edges::merge(&nodes, diags);
    let timeline = nodes.iter().any(|n| n.date.is_some());
    let ids: Vec<&str> = nodes.iter().map(|n| n.id.value.as_str()).collect();

    for n in &nodes {
        if !is_kebab(&n.id.value) {
            let fix = kebab(&n.id.value);
            let how = if n.id.line == 1 { "Rename the file" } else { "Change the `id:`" };
            diags.push(
                Diagnostic::warning(
                    &n.path,
                    n.id.line,
                    format!(
                        "The id `{}` isn't in kebab-case (lowercase words joined by hyphens). It still works, but links to it are harder to type.",
                        n.id.value
                    ),
                )
                .with_suggestion((!fix.is_empty()).then(|| format!("{how} to `{fix}`."))),
            );
        }
    }

    if let Some(root) = &overview.root
        && !ids.contains(&root.value.as_str()) {
            diags.push(
                Diagnostic::error(
                    OVERVIEW_PATH,
                    root.line,
                    format!("`root: {}` names a node that doesn't exist.", root.value),
                )
                .with_suggestion(did_you_mean(&root.value, ids.iter().copied())),
            );
        }

    for (name, color) in &overview.categories {
        let line = overview.category_lines.get(name).copied().unwrap_or(1);
        warn_low_contrast(OVERVIEW_PATH, line, &format!("The color of the `{name}` category"), color, diags);
    }
    check_body(OVERVIEW_PATH, &overview.body, overview.body_line, &ids, assets, diags);
    for n in &nodes {
        check_body(&n.path, &n.body, n.body_line, &ids, assets, diags);
    }

    let mut out = Vec::with_capacity(nodes.len());
    for n in nodes {
        let color = resolve_color(&n, &overview, diags);
        let mut position = n.position.as_ref().map(|p| p.value);
        if timeline {
            match (&n.date, &n.position) {
                (Some(_), Some(p)) if p.value.x.is_some() => {
                    diags.push(Diagnostic::warning(
                        &n.path,
                        p.line,
                        "`x` is ignored because the date decides where this node sits. Only `y` (the row) is used.",
                    ).with_suggestion(Some(format!("Write `position: {{ y: {} }}`.", p.value.y))));
                    position = position.map(|p| crate::graph::Position { x: None, ..p });
                }
                (None, _) if !n.date_written => diags.push(Diagnostic::warning(
                    &n.path,
                    1,
                    "This node has no `date:`, but other nodes in this graph do. It will be placed between its causes and effects.",
                )),
                _ => {}
            }
        }
        out.push(Node {
            id: n.id.value,
            title: n.title.unwrap_or_default(),
            kind: n.kind,
            date: n.date.map(|d| d.value),
            color,
            category: n.category.map(|c| c.value),
            position,
            sources: n.sources,
            body_md: n.body.trim().to_string(),
            source_path: n.path,
            front_matter_raw: n.front_matter_raw,
            source_head: n.source_head,
            source_tail: n.source_tail,
        });
    }

    if diags.iter().any(Diagnostic::is_error) {
        return None;
    }
    Some(Graph {
        bundle_version: BUNDLE_VERSION,
        id: graph_id.to_string(),
        overview: Overview {
            title: overview.title.unwrap_or_default(),
            thesis: overview.thesis,
            root: overview.root.map(|r| r.value),
            watermark: overview.watermark,
            categories: overview.categories,
            relation: overview.relation,
            body_md: overview.body.trim().to_string(),
        },
        timeline,
        nodes: out,
        edges,
    })
}

/// Drops every node whose id was already used by an earlier file (in path
/// order), reporting each one.
fn unique_nodes(raw: Vec<RawNode>, diags: &mut Vec<Diagnostic>) -> Vec<RawNode> {
    let mut first: HashMap<String, String> = HashMap::new();
    let mut out = Vec::with_capacity(raw.len());
    for n in raw {
        if let Some(other) = first.get(&n.id.value) {
            diags.push(
                Diagnostic::error(
                    &n.path,
                    n.id.line,
                    format!("Two nodes are both called `{}`: {other} and {}.", n.id.value, n.path),
                )
                .with_suggestion(Some("Rename one of the files, or give one of them a different `id:`.".into())),
            );
            continue;
        }
        first.insert(n.id.value.clone(), n.path.clone());
        out.push(n);
    }
    out
}

/// `color` wins, then the category's color, then neutral grey.
fn resolve_color(n: &RawNode, overview: &RawOverview, diags: &mut Vec<Diagnostic>) -> String {
    let mut from_category = None;
    if let Some(cat) = &n.category {
        match overview.categories.get(&cat.value) {
            Some(c) => from_category = Some(c.clone()),
            None if overview.categories.is_empty() => diags.push(
                Diagnostic::error(
                    &n.path,
                    cat.line,
                    format!("`category: {}` isn't defined, because overview.md defines no categories.", cat.value),
                )
                .with_suggestion(Some("Add a `categories:` list to overview.md, or use `color:` instead.".into())),
            ),
            None => {
                let names: Vec<&str> = overview.categories.keys().map(String::as_str).collect();
                let list = names.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ");
                diags.push(
                    Diagnostic::error(
                        &n.path,
                        cat.line,
                        format!("`category: {}` isn't defined in overview.md. The categories are: {list}.", cat.value),
                    )
                    .with_suggestion(did_you_mean(&cat.value, names)),
                );
            }
        }
    }
    if let Some(color) = &n.color {
        if n.category.is_some() {
            diags.push(Diagnostic::warning(
                &n.path,
                color.line,
                "This node has both `category` and `color`. It is drawn in `color`, but still counts as its category in filters.",
            ));
        }
        warn_low_contrast(&n.path, color.line, "This node's `color`", &color.value, diags);
        return color.value.clone();
    }
    from_category.unwrap_or_else(|| NEUTRAL_GREY.to_string())
}

/// Warns, with a darker color to try, if `color` is hard to see against the
/// page background.
fn warn_low_contrast(path: &str, line: usize, what: &str, color: &str, diags: &mut Vec<Diagnostic>) {
    if let Some((message, suggestion)) = contrast::low_contrast(what, color) {
        diags.push(Diagnostic::warning(path, line, message).with_suggestion(suggestion));
    }
}

/// Checks the wiki links and images in one body. `body_line` is the file line
/// the body starts on.
fn check_body(path: &str, body: &str, body_line: usize, ids: &[&str], assets: &[&str], diags: &mut Vec<Diagnostic>) {
    for link in wikilink::extract(body) {
        if !ids.contains(&link.id.as_str()) {
            diags.push(
                Diagnostic::warning(
                    path,
                    body_line + link.line - 1,
                    format!("The link `[[{}]]` points to a node that doesn't exist.", link.id),
                )
                .with_suggestion(did_you_mean(&link.id, ids.iter().copied())),
            );
        }
    }
    let example = images::relative(path, "images/picture.jpg");
    for img in images::extract(body) {
        let line = body_line + img.line - 1;
        let url = &img.url;
        match images::resolve(path, url) {
            Target::External => {}
            Target::Local(p) if assets.contains(&p.as_str()) => {}
            Target::Local(p) => {
                let suggestion = match closest(&p, assets.iter().copied()) {
                    Some(found) => format!("Did you mean `{}`?", images::relative(path, found)),
                    None => format!(
                        "Put the image in this graph's `images` folder, and write its path relative to this file, such as `{example}`."
                    ),
                };
                diags.push(
                    Diagnostic::error(path, line, format!("The image `{url}` doesn't exist."))
                        .with_suggestion(Some(suggestion)),
                );
            }
            Target::Outside => diags.push(
                Diagnostic::error(path, line, format!("The image `{url}` is outside this graph's folder. Each graph is self-contained."))
                    .with_suggestion(Some("Copy the image into this graph's `images` folder.".into())),
            ),
            Target::Absolute => diags.push(
                Diagnostic::error(path, line, format!("The image `{url}` starts with `/`, so it won't be found once the site is published."))
                    .with_suggestion(Some(format!("Write the path relative to this file, such as `{example}`."))),
            ),
        }
    }
}
