//! Tests of `parse_graph`: one per diagnostic, each checking the file, the
//! line and the message.

use super::*;

const OVERVIEW: &str = "---\ntitle: Test graph\nroot: a\ncategories:\n  political: \"#b03a2e\"\n  economic: \"#2E86C1\"\n---\n\nEssay.\n";

fn parse(nodes: &[(&str, &str)]) -> (Option<Graph>, Vec<Diagnostic>) {
    let mut files = vec![("overview.md", OVERVIEW)];
    files.extend_from_slice(nodes);
    parse_graph("test", &files, &[])
}

/// A graph from just these files, with no images.
fn graph(files: &[(&str, &str)]) -> (Option<Graph>, Vec<Diagnostic>) {
    parse_graph("t", files, &[])
}

/// The only diagnostic, which must be at `file:line` and contain `needle`.
#[track_caller]
fn only(diags: &[Diagnostic], level: Level, file: &str, line: usize, needle: &str) {
    assert_eq!(diags.len(), 1, "expected one diagnostic, got {diags:#?}");
    let d = &diags[0];
    assert_eq!((d.level, d.file.as_str(), d.line), (level, file, line), "{d}");
    assert!(d.text().contains(needle), "{:?} does not contain {needle:?}", d.text());
}

#[test]
fn a_valid_graph() {
    let (g, diags) = parse(&[
        ("nodes/a.md", "---\ntitle: A\ndate: 1919-06-28\ncategory: political\nposition: { y: 4 }\nsources:\n  - \"Book, 2002.\"\n---\n\nBody of A.\n"),
        ("nodes/sub/b.md", "---\ntitle: B\nkind: minor\ndate: 1923\ncolor: \"#5577AA\"\n---\n"),
    ]);
    assert_eq!(diags, vec![]);
    let g = g.unwrap();
    assert_eq!(g.bundle_version, BUNDLE_VERSION);
    assert!(g.timeline);
    assert_eq!(g.overview.title, "Test graph");
    assert_eq!(g.overview.body_md, "Essay.");
    assert_eq!(g.overview.relation, Relation::default());
    assert!(g.overview.watermark);
    assert_eq!(g.overview.categories.get("economic").unwrap(), "#2e86c1");
    let a = g.node("a").unwrap();
    assert_eq!((a.kind, a.color.as_str(), a.category.as_deref()), (Kind::Major, "#b03a2e", Some("political")));
    assert_eq!(a.position, Some(Position { x: None, y: 4 }));
    assert_eq!(a.date.as_ref().unwrap().start, -18_450);
    assert_eq!(a.body_md, "Body of A.");
    assert_eq!(a.sources, vec!["Book, 2002."]);
    assert_eq!(a.front_matter_raw, "title: A\ndate: 1919-06-28\ncategory: political\nposition: { y: 4 }\nsources:\n  - \"Book, 2002.\"\n");
    // Subfolders don't change the id, which defaults to the file name.
    let b = g.node("b").unwrap();
    assert_eq!((b.kind, b.color.as_str(), b.source_path.as_str()), (Kind::Minor, "#5577aa", "nodes/sub/b.md"));
}

#[test]
fn free_mode_and_defaults() {
    let (g, diags) = parse(&[
        ("nodes/a.md", "---\ntitle: A\nposition: [10, 4]\n---\n"),
        ("nodes/b.md", "---\ntitle: B\nid: bee\nposition: { x: -2, y: 3 }\n---\n"),
    ]);
    assert_eq!(diags, vec![]);
    let g = g.unwrap();
    assert!(!g.timeline);
    let a = g.node("a").unwrap();
    assert_eq!((a.color.as_str(), a.position), (NEUTRAL_GREY, Some(Position { x: Some(10), y: 4 })));
    assert_eq!(g.node("bee").unwrap().position, Some(Position { x: Some(-2), y: 3 }));
}

#[test]
fn unicode_titles_and_windows_line_endings() {
    let (g, diags) = parse(&[("nodes/a.md", "---\r\ntitle: Ostpolitik – Brandt’s „Wandel“\r\ndate: 1969\r\n---\r\nText\r\n")]);
    assert_eq!(diags, vec![]);
    assert_eq!(g.unwrap().nodes[0].title, "Ostpolitik – Brandt’s „Wandel“");
}

#[test]
fn yaml_syntax_error() {
    let (g, diags) = parse(&[("nodes/a.md", "---\ntitle: A\ndate: 1919\nlabel: Cause: effect\n---\n")]);
    assert!(g.is_none());
    only(&diags, Level::Error, "nodes/a.md", 4, "has a formatting problem on line 4");
    assert!(diags[0].text().contains("double quotes"));
}

#[test]
fn missing_header_block() {
    let (_, diags) = parse(&[("nodes/a.md", "title: A\n")]);
    only(&diags, Level::Error, "nodes/a.md", 1, "has no header block");
    let (_, diags) = parse(&[("nodes/a.md", "---\ntitle: A\n")]);
    only(&diags, Level::Error, "nodes/a.md", 1, "never ends");
}

#[test]
fn missing_title() {
    let (g, diags) = parse(&[("nodes/a.md", "---\n---\nBody\n")]);
    assert!(g.is_none());
    only(&diags, Level::Error, "nodes/a.md", 1, "This node has no `title:`.");
    let (_, diags) = parse(&[("nodes/a.md", "---\nkind: minor\ntitle:\n---\n")]);
    only(&diags, Level::Error, "nodes/a.md", 3, "This node has no `title:`.");
    let (_, diags) = graph(&[("overview.md", "---\nroot: x\n---\n")]);
    assert!(diags.iter().any(|d| d.file == "overview.md" && d.line == 1 && d.message.contains("no `title:`")));
}

#[test]
fn duplicate_id() {
    let (g, diags) = parse(&[
        ("nodes/a.md", "---\ntitle: A\n---\n"),
        ("nodes/b.md", "---\ntitle: B\nid: a\n---\n"),
    ]);
    assert!(g.is_none());
    only(&diags, Level::Error, "nodes/b.md", 3, "Two nodes are both called `a`: nodes/a.md and nodes/b.md.");
    // Same file name in two subfolders.
    let (_, diags) = parse(&[("nodes/x/a.md", "---\ntitle: A\n---\n"), ("nodes/y/a.md", "---\ntitle: A\n---\n")]);
    only(&diags, Level::Error, "nodes/y/a.md", 1, "nodes/x/a.md and nodes/y/a.md");
}

#[test]
fn unparseable_date() {
    let (g, diags) = parse(&[("nodes/a.md", "---\ntitle: A\ndate: June 1919\n---\n")]);
    assert!(g.is_none());
    only(&diags, Level::Error, "nodes/a.md", 3, "`date: June 1919` isn't a date this app understands. Try `1919-06`.");
    let (_, diags) = parse(&[("nodes/a.md", "---\ntitle: A\ndate: 0\n---\n")]);
    only(&diags, Level::Error, "nodes/a.md", 3, "There is no year 0");
    let (_, diags) = parse(&[("nodes/a.md", "---\ntitle: A\ndate: whenever\n---\n")]);
    only(&diags, Level::Error, "nodes/a.md", 3, "Dates look like `1919-06-28`");
    // In a timeline graph, an unreadable date doesn't also count as a missing one.
    let (_, diags) = parse(&[
        ("nodes/a.md", "---\ntitle: A\ndate: whenever\n---\n"),
        ("nodes/b.md", "---\ntitle: B\ndate: 1919\n---\n"),
    ]);
    only(&diags, Level::Error, "nodes/a.md", 3, "isn't a date this app understands");
}

#[test]
fn invalid_kind_strength_and_color() {
    let (g, diags) = parse(&[("nodes/a.md", "---\ntitle: A\nkind: majr\n---\n")]);
    assert!(g.is_none());
    only(&diags, Level::Error, "nodes/a.md", 3, "`kind: majr` isn't allowed. Use one of: `major`, `minor`. Did you mean `major`?");
    let (_, diags) = parse(&[
        ("nodes/a.md", "---\ntitle: A\nleads_to:\n  - target: b\n    strength: huge\n---\n"),
        ("nodes/b.md", "---\ntitle: B\n---\n"),
    ]);
    only(&diags, Level::Error, "nodes/a.md", 5, "Use one of: `weak`, `moderate`, `strong`.");
    let (_, diags) = parse(&[("nodes/a.md", "---\ntitle: A\ncolor: red\n---\n")]);
    only(&diags, Level::Error, "nodes/a.md", 3, "`color: red` isn't a color this app understands.");
    let (_, diags) = parse(&[("nodes/a.md", "---\ntitle: A\ncolor: \"#abc\"\n---\n")]);
    only(&diags, Level::Error, "nodes/a.md", 3, "Use all six digits: `\"#aabbcc\"`.");
    // Unquoted: YAML reads `#…` as a comment.
    let (_, diags) = parse(&[("nodes/a.md", "---\ntitle: A\ncolor: #b03a2e\n---\n")]);
    only(&diags, Level::Error, "nodes/a.md", 3, "Put the color in double quotes: `color: \"#b03a2e\"`.");
    let (_, diags) = graph(&[("overview.md", "---\ntitle: T\ncategories:\n  war: #566573\n---\n")]);
    assert!(diags.iter().any(|d| d.is_error() && d.line == 4 && d.text().contains("`war: \"#566573\"`")), "{diags:#?}");
}

#[test]
fn undefined_category() {
    let (g, diags) = parse(&[("nodes/a.md", "---\ntitle: A\ncategory: politcal\n---\n")]);
    assert!(g.is_none());
    only(
        &diags,
        Level::Error,
        "nodes/a.md",
        3,
        "`category: politcal` isn't defined in overview.md. The categories are: `political`, `economic`. Did you mean `political`?",
    );
    let (_, diags) = graph(&[("overview.md", "---\ntitle: T\n---\n"), ("nodes/a.md", "---\ntitle: A\ncategory: x\n---\n")]);
    only(&diags, Level::Error, "nodes/a.md", 3, "overview.md defines no categories");
}

#[test]
fn missing_root_and_missing_overview() {
    let (g, diags) = parse(&[("nodes/ab.md", "---\ntitle: AB\n---\n")]);
    assert!(g.is_none());
    only(&diags, Level::Error, "overview.md", 3, "`root: a` names a node that doesn't exist. Did you mean `ab`?");
    let (g, diags) = graph(&[("nodes/a.md", "---\ntitle: A\n---\n")]);
    assert!(g.is_none());
    only(&diags, Level::Error, "overview.md", 1, "This graph has no `overview.md`.");
}

#[test]
fn x_ignored_for_dated_nodes_in_timeline_mode() {
    let (g, diags) = parse(&[("nodes/a.md", "---\ntitle: A\ndate: 1919\nposition: { x: 3, y: 4 }\n---\n")]);
    only(&diags, Level::Warning, "nodes/a.md", 4, "x` is ignored because the date decides where this node sits");
    assert_eq!(g.unwrap().nodes[0].position, Some(Position { x: None, y: 4 }));
}

#[test]
fn undated_node_in_timeline_graph() {
    let (g, diags) = parse(&[
        ("nodes/a.md", "---\ntitle: A\ndate: 1919\n---\n"),
        ("nodes/b.md", "---\ntitle: B\n---\n"),
    ]);
    assert!(g.unwrap().timeline);
    only(&diags, Level::Warning, "nodes/b.md", 1, "It will be placed between its causes and effects.");
}

#[test]
fn unknown_fields_and_wrong_shapes() {
    let (g, diags) = parse(&[("nodes/a.md", "---\ntitle: A\ncatgory: political\n---\n")]);
    assert!(g.is_some());
    only(&diags, Level::Warning, "nodes/a.md", 3, "`catgory` isn't a field this app knows, so it is ignored. Did you mean `category`?");
    let (_, diags) = parse(&[("nodes/a.md", "---\ntitle: A\nposition: { x: 1 }\n---\n")]);
    only(&diags, Level::Error, "nodes/a.md", 3, "`position:` needs a `y:`");
    let (_, diags) = parse(&[("nodes/a.md", "---\ntitle: A\nposition: { y: 1.5 }\n---\n")]);
    only(&diags, Level::Error, "nodes/a.md", 3, "`y: 1.5` should be a whole number of grid cells.");
    let (_, diags) = parse(&[("nodes/a.md", "---\ntitle: A\nsources: One book\n---\n")]);
    only(&diags, Level::Error, "nodes/a.md", 3, "`sources:` should be a list.");
    let (_, diags) = parse(&[("nodes/a.md", "---\ntitle: A\nsources:\n  - Author: Title\n---\n")]);
    only(&diags, Level::Error, "nodes/a.md", 4, "Put the whole source in double quotes.");
    let (_, diags) = parse(&[("nodes/a.md", "---\n- a\n---\n")]);
    only(&diags, Level::Error, "nodes/a.md", 2, "should be a list of `field: value` lines");
}

#[test]
fn non_kebab_ids_and_empty_graphs_warn() {
    let (g, diags) =
        graph(&[("overview.md", "---\ntitle: T\n---\n"), ("nodes/Treaty of Versailles.md", "---\ntitle: T\n---\n")]);
    assert!(g.is_some());
    only(&diags, Level::Warning, "nodes/Treaty of Versailles.md", 1, "Rename the file to `treaty-of-versailles`.");
    let (g, diags) = graph(&[("overview.md", "---\ntitle: T\n---\n")]);
    assert!(g.is_some());
    only(&diags, Level::Warning, "overview.md", 1, "This graph has no nodes yet.");
}

#[test]
fn category_and_color_together() {
    let (g, diags) = parse(&[("nodes/a.md", "---\ntitle: A\ncategory: political\ncolor: \"#000000\"\n---\n")]);
    only(&diags, Level::Warning, "nodes/a.md", 4, "has both `category` and `color`");
    assert_eq!(g.unwrap().nodes[0].color, "#000000");
}

#[test]
fn low_contrast_colors_warn() {
    let overview = "---\ntitle: T\ncategories:\n  pale: \"#efe027\"\n  dark: \"#b03a2e\"\n---\n";
    let (g, diags) = graph(&[
        ("overview.md", overview),
        ("nodes/a.md", "---\ntitle: A\ncategory: pale\n---\n"),
        ("nodes/b.md", "---\ntitle: B\ncolor: \"#a4cfd0\"\n---\n"),
        ("nodes/c.md", "---\ntitle: C\ncolor: \"#2e86c1\"\n---\n"),
    ]);
    // Warnings don't fail the check, and the color is kept as written.
    assert_eq!(g.unwrap().nodes[1].color, "#a4cfd0");
    assert_eq!(diags.len(), 2, "{diags:#?}");
    assert_eq!((diags[0].level, diags[0].file.as_str(), diags[0].line), (Level::Warning, "nodes/b.md", 3));
    assert!(diags[0].text().contains("This node's `color`, `#a4cfd0`, is hard to see against the page background (contrast 1.6:1"), "{}", diags[0]);
    assert!(diags[0].text().contains("Use a darker color, such as"), "{}", diags[0]);
    assert_eq!((diags[1].level, diags[1].file.as_str(), diags[1].line), (Level::Warning, "overview.md", 4));
    assert!(diags[1].text().contains("The color of the `pale` category, `#efe027`"), "{}", diags[1]);
}

#[test]
fn relation_and_thesis() {
    let (g, diags) = graph(
        &[("overview.md", "---\ntitle: Battles\nthesis: >\n  One\n  two.\nrelation:\n  outgoing: Followed by\n  incoming: Preceded by\n---\n")],
    );
    assert_eq!(diags.len(), 1); // no nodes yet
    let ov = g.unwrap().overview;
    assert_eq!(ov.thesis.as_deref(), Some("One two."));
    assert_eq!(ov.relation, Relation { outgoing: "Followed by".into(), incoming: "Preceded by".into() });
}

#[test]
fn watermark_can_be_turned_off() {
    let node = ("nodes/a.md", "---\ntitle: A\n---\n");
    for (value, expected) in [("false", false), ("no", false), ("off", false), ("true", true), ("Yes", true)] {
        let overview = format!("---\ntitle: T\nwatermark: {value}\n---\n");
        let (g, diags) = graph(&[("overview.md", &overview), node]);
        assert_eq!(diags, vec![], "watermark: {value}");
        assert_eq!(g.unwrap().overview.watermark, expected, "watermark: {value}");
    }
}

#[test]
fn watermark_must_be_true_or_false() {
    let (g, diags) = graph(&[("overview.md", "---\ntitle: T\nwatermark: maybe\n---\n"), ("nodes/a.md", "---\ntitle: A\n---\n")]);
    only(&diags, Level::Error, "overview.md", 3, "`watermark: maybe` isn't `true` or `false`.");
    assert!(g.is_none());
}

#[test]
fn bundle_serialization_shape() {
    let (g, _) = parse(&[("nodes/a.md", "---\ntitle: A\ndate: 1919-06-28\nposition: { y: 4 }\n---\n")]);
    let text = serde_json::to_string(&g.unwrap()).unwrap();
    // Categories keep the author's order (serde_json::Value would sort them).
    assert!(text.find("\"political\"").unwrap() < text.find("\"economic\"").unwrap());
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["bundle_version"], 2);
    assert_eq!(json["nodes"][0]["source_head"], "---\n");
    assert_eq!(json["nodes"][0]["source_tail"], "---\n");
    assert_eq!(json["nodes"][0]["date"]["precision"], "day");
    assert_eq!(json["nodes"][0]["date"]["start"], -18_450);
    assert_eq!(json["nodes"][0]["position"], serde_json::json!({ "x": null, "y": 4 }));
    assert_eq!(json["nodes"][0]["kind"], "major");
    let back: Graph = serde_json::from_value(json).unwrap();
    assert_eq!(back.nodes[0].id, "a");
}

fn edge<'g>(g: &'g Graph, source: &str, target: &str) -> &'g Edge {
    g.edges.iter().find(|e| e.source == source && e.target == target).unwrap_or_else(|| panic!("no edge {source}→{target}"))
}

#[test]
fn leads_to_and_caused_by_merge_into_one_edge() {
    let (g, diags) = parse(&[
        ("nodes/a.md", "---\ntitle: A\nleads_to:\n  - target: b\n    label: Reparations\n---\n"),
        ("nodes/b.md", "---\ntitle: B\ncaused_by:\n  - target: a\n    strength: strong\n  - target: c\n---\n"),
        ("nodes/c.md", "---\ntitle: C\n---\n"),
    ]);
    assert_eq!(diags, vec![]);
    let g = g.unwrap();
    assert_eq!(g.edges.len(), 2);
    let ab = edge(&g, "a", "b");
    assert_eq!((ab.label.as_deref(), ab.strength), (Some("Reparations"), Strength::Strong));
    assert_eq!(edge(&g, "c", "b").strength, Strength::Moderate);
}

#[test]
fn conflicting_labels_and_strengths_warn_and_leads_to_wins() {
    let (g, diags) = parse(&[
        // a.md sorts before z.md, which has the leads_to: file order must not matter.
        ("nodes/a.md", "---\ntitle: A\ncaused_by:\n  - target: z\n    label: Second\n    strength: weak\n---\n"),
        ("nodes/z.md", "---\ntitle: Z\nleads_to:\n  - target: a\n    label: First\n    strength: strong\n---\n"),
    ]);
    let g = g.unwrap();
    let e = edge(&g, "z", "a");
    assert_eq!((e.label.as_deref(), e.strength), (Some("First"), Strength::Strong));
    assert_eq!(diags.len(), 2, "{diags:#?}");
    assert!(diags.iter().all(|d| d.level == Level::Warning && d.file == "nodes/a.md" && d.line == 4));
    assert!(diags[0].text().contains("also written in nodes/z.md (as `leads_to`), with a different label: `First` there, `Second` here. The `leads_to` label, `First`, is used."), "{}", diags[0]);
    assert!(diags[1].text().contains("different strength: `strong` there, `weak` here"), "{}", diags[1]);
}

#[test]
fn edge_target_does_not_exist() {
    let (g, diags) = parse(&[
        ("nodes/a.md", "---\ntitle: A\nleads_to:\n  - target: weimar-hyperinflaton\n---\n"),
        ("nodes/weimar-hyperinflation.md", "---\ntitle: W\n---\n"),
    ]);
    assert!(g.is_none());
    only(
        &diags,
        Level::Error,
        "nodes/a.md",
        4,
        "`leads_to` points to `weimar-hyperinflaton`, which doesn't exist. Did you mean `weimar-hyperinflation`?",
    );
    let (_, diags) = parse(&[("nodes/a.md", "---\ntitle: A\ncaused_by:\n  - target: nowhere\n---\n")]);
    only(&diags, Level::Error, "nodes/a.md", 4, "`caused_by` points to `nowhere`, which doesn't exist.");
}

#[test]
fn cycles_and_both_directions_are_allowed() {
    let (g, diags) = parse(&[
        ("nodes/a.md", "---\ntitle: A\nleads_to:\n  - target: b\n---\n"),
        ("nodes/b.md", "---\ntitle: B\nleads_to:\n  - target: a\n  - target: c\n---\n"),
        ("nodes/c.md", "---\ntitle: C\nleads_to:\n  - target: a\n---\n"),
    ]);
    assert_eq!(diags, vec![]);
    let pairs: Vec<(&str, &str)> = g.as_ref().unwrap().edges.iter().map(|e| (e.source.as_str(), e.target.as_str())).collect();
    assert_eq!(pairs, [("a", "b"), ("b", "a"), ("b", "c"), ("c", "a")]);
}

#[test]
fn duplicate_and_self_edges_warn() {
    let (g, diags) = parse(&[
        ("nodes/a.md", "---\ntitle: A\nleads_to:\n  - target: b\n    label: One\n  - target: b\n    label: Two\n  - target: a\n---\n"),
        ("nodes/b.md", "---\ntitle: B\n---\n"),
    ]);
    let g = g.unwrap();
    assert_eq!(g.edges.len(), 1);
    assert_eq!(g.edges[0].label.as_deref(), Some("One"));
    assert_eq!(diags.len(), 2, "{diags:#?}");
    assert_eq!((diags[0].line, diags[1].line), (6, 8));
    assert!(diags[0].message.contains("lists `b` more than once"));
    assert!(diags[1].message.contains("points to this node itself"));
}

#[test]
fn edge_items_need_a_target() {
    let (_, diags) = parse(&[("nodes/a.md", "---\ntitle: A\nleads_to:\n  - b\n---\n"), ("nodes/b.md", "---\ntitle: B\n---\n")]);
    only(&diags, Level::Error, "nodes/a.md", 4, "Write `- target: b`.");
    let (_, diags) = parse(&[("nodes/a.md", "---\ntitle: A\nleads_to:\n  - label: x\n---\n")]);
    only(&diags, Level::Error, "nodes/a.md", 4, "This item in `leads_to` has no `target:`.");
}

#[test]
fn wiki_link_to_unknown_node() {
    let (g, diags) = parse(&[
        ("nodes/a.md", "---\ntitle: A\n---\n\nSee [[b]] and [[weimar-hyperinflaton|the crisis]].\n`[[in-code]]`\n"),
        ("nodes/b.md", "---\ntitle: B\n---\n"),
        ("nodes/weimar-hyperinflation.md", "---\ntitle: W\n---\n"),
    ]);
    assert!(g.is_some());
    only(
        &diags,
        Level::Warning,
        "nodes/a.md",
        5,
        "The link `[[weimar-hyperinflaton]]` points to a node that doesn't exist. Did you mean `weimar-hyperinflation`?",
    );
    // The overview's essay is checked too.
    let (_, diags) = parse_graph("t", &[("overview.md", "---\ntitle: T\n---\nSee [[nobody]].\n")], &[]);
    assert!(diags.iter().any(|d| d.file == "overview.md" && d.line == 4 && d.message.contains("[[nobody]]")), "{diags:#?}");
}

#[test]
fn images_must_exist_inside_the_graph() {
    let files = [
        ("overview.md", "---\ntitle: T\n---\n![ok](images/a.png) ![web](https://e.org/x.png)\n"),
        ("nodes/a.md", "---\ntitle: A\n---\n![ok](../images/a.png)\n![typo](../images/b.jpeg)\n![out](../../x.png)\n![abs](/images/a.png)\n![none](../images/zzz-nothing-like-it.gif)\n"),
    ];
    let (g, diags) = parse_graph("t", &files, &["images/a.png", "images/b.jpg"]);
    assert!(g.is_none());
    let got: Vec<(usize, String)> = diags.iter().map(|d| (d.line, d.text())).collect();
    assert_eq!(got.len(), 4, "{got:#?}");
    assert!(diags.iter().all(|d| d.is_error() && d.file == "nodes/a.md"));
    assert_eq!(got[0].0, 5);
    assert!(got[0].1.contains("The image `../images/b.jpeg` doesn't exist. Did you mean `../images/b.jpg`?"), "{}", got[0].1);
    assert_eq!(got[1].0, 6);
    assert!(got[1].1.contains("outside this graph's folder"));
    assert_eq!(got[2].0, 7);
    assert!(got[2].1.contains("starts with `/`") && got[2].1.contains("`../images/picture.jpg`"));
    assert_eq!(got[3].0, 8);
    assert!(got[3].1.contains("Put the image in this graph's `images` folder"));
}

#[test]
fn markdown_outside_nodes_warns() {
    let (g, diags) = parse(&[
        ("nodes/a.md", "---\ntitle: A\n---\n"),
        ("b.md", "---\ntitle: B\n---\n"),
        ("README.md", "Notes for the author.\n"),
    ]);
    assert!(g.is_some());
    only(&diags, Level::Warning, "b.md", 1, "isn't in the `nodes` folder");
}
