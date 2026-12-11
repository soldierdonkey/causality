//! Reads one file's header block into a raw node or overview record, and
//! reports field-level problems: wrong types, unknown fields, invalid values.
//! Checks that need the whole graph are in `validate.rs`.

use indexmap::IndexMap;

use crate::date::HistDate;
use crate::diagnostic::Diagnostic;
use crate::frontmatter::{self, Entry, SplitError, Value, ValueKind};
use crate::graph::{Kind, Position, Relation, Strength};
use crate::suggest::did_you_mean;

pub(crate) const NODE_FIELDS: &[&str] =
    &["title", "id", "kind", "date", "category", "color", "position", "leads_to", "caused_by", "sources"];
pub(crate) const OVERVIEW_FIELDS: &[&str] = &["title", "thesis", "root", "watermark", "categories", "relation"];
const EDGE_FIELDS: &[&str] = &["target", "label", "strength"];
const POSITION_FIELDS: &[&str] = &["x", "y"];
const RELATION_FIELDS: &[&str] = &["outgoing", "incoming"];

const KINDS: &[(&str, Kind)] = &[("major", Kind::Major), ("minor", Kind::Minor)];
const STRENGTHS: &[(&str, Strength)] =
    &[("weak", Strength::Weak), ("moderate", Strength::Moderate), ("strong", Strength::Strong)];

/// A value and the file line it was written on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Located<T> {
    pub value: T,
    pub line: usize,
}

fn at<T>(value: T, line: usize) -> Located<T> {
    Located { value, line }
}

/// One `leads_to` or `caused_by` item. `target` is the other end of the edge.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RawEdge {
    pub target: String,
    pub line: usize,
    pub label: Option<String>,
    pub strength: Option<Strength>,
}

#[derive(Debug)]
pub(crate) struct RawNode {
    pub path: String,
    /// From `id:`, else the file name without `.md` (line 1).
    pub id: Located<String>,
    pub title: Option<String>,
    pub kind: Kind,
    pub date: Option<Located<HistDate>>,
    /// Whether a non-empty `date:` was written, even if it couldn't be read.
    pub date_written: bool,
    pub category: Option<Located<String>>,
    pub color: Option<Located<String>>,
    pub position: Option<Located<Position>>,
    pub leads_to: Vec<RawEdge>,
    pub caused_by: Vec<RawEdge>,
    pub sources: Vec<String>,
    /// The body as written (untrimmed), and the file line it starts on.
    pub body: String,
    pub body_line: usize,
    pub front_matter_raw: String,
    /// The file around `front_matter_raw`.
    pub source_head: String,
    pub source_tail: String,
}

#[derive(Debug)]
pub(crate) struct RawOverview {
    pub title: Option<String>,
    pub thesis: Option<String>,
    pub root: Option<Located<String>>,
    /// `watermark:`; `true` when absent.
    pub watermark: bool,
    pub categories: IndexMap<String, String>,
    /// The file line of each category's entry.
    pub category_lines: IndexMap<String, usize>,
    pub relation: Relation,
    pub body: String,
    pub body_line: usize,
}

/// Reports problems in one file.
struct Reader<'a> {
    file: &'a str,
    lines: Vec<&'a str>,
    diags: &'a mut Vec<Diagnostic>,
}

/// The header block and body of a file, or `None` if the header couldn't be
/// read (the problem has been reported).
struct Parsed<'t> {
    entries: Vec<Entry>,
    raw: &'t str,
    body: &'t str,
    body_line: usize,
}

impl<'a> Reader<'a> {
    fn new(file: &'a str, text: &'a str, diags: &'a mut Vec<Diagnostic>) -> Self {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        Reader { file, lines: text.lines().collect(), diags }
    }

    fn error(&mut self, line: usize, message: impl Into<String>) {
        self.diags.push(Diagnostic::error(self.file, line, message));
    }

    fn error_with(&mut self, line: usize, message: impl Into<String>, suggestion: Option<String>) {
        self.diags.push(Diagnostic::error(self.file, line, message).with_suggestion(suggestion));
    }

    fn warning_with(&mut self, line: usize, message: impl Into<String>, suggestion: Option<String>) {
        self.diags.push(Diagnostic::warning(self.file, line, message).with_suggestion(suggestion));
    }

    /// Splits and parses the header block, reporting problems with it.
    fn header<'t>(&mut self, text: &'t str) -> Option<Parsed<'t>> {
        let split = match frontmatter::split(text) {
            Ok(s) => s,
            Err(SplitError::NoHeader) => {
                self.error_with(
                    1,
                    "This file has no header block. It must start with a line of three dashes (`---`).",
                    Some("Put `---`, then `title: ...`, then another `---` at the top of the file.".into()),
                );
                return None;
            }
            Err(SplitError::Unclosed) => {
                self.error_with(
                    1,
                    "The header block starts with `---` on line 1 but never ends.",
                    Some("Add a line with just `---` after the last field.".into()),
                );
                return None;
            }
        };
        let value = match frontmatter::parse(split.raw, split.raw_line) {
            Ok(v) => v,
            Err(e) => {
                self.error(
                    e.line,
                    format!(
                        "The header block (between the `---` lines) has a formatting problem on line {}: {}",
                        e.line, e.message
                    ),
                );
                return None;
            }
        };
        let ValueKind::Map(entries) = value.kind else {
            self.error(
                value.line,
                "The header block should be a list of `field: value` lines, such as `title: Treaty of Versailles`.",
            );
            return None;
        };
        Some(Parsed { entries, raw: split.raw, body: split.body, body_line: split.body_line })
    }

    fn unknown_field(&mut self, entry: &Entry, known: &[&str], what: &str) {
        self.warning_with(
            entry.key_line,
            format!("`{}` isn't {what} this app knows, so it is ignored.", entry.key),
            did_you_mean(&entry.key, known.iter().copied()),
        );
    }

    /// A single piece of text. `None` if absent, empty, or not text (reported).
    fn text(&mut self, entry: &Entry) -> Option<String> {
        let key = &entry.key;
        let s = match &entry.value.kind {
            ValueKind::Str(s) => s.trim().to_string(),
            ValueKind::Int(i) => i.to_string(),
            ValueKind::Float(f) => f.to_string(),
            ValueKind::Bool(b) => b.to_string(),
            ValueKind::Null => return None,
            ValueKind::Seq(_) => {
                self.error(entry.key_line, format!("`{key}:` should be a single piece of text, not a list."));
                return None;
            }
            ValueKind::Map(_) => {
                self.error_with(
                    entry.key_line,
                    format!("`{key}:` should be a single piece of text."),
                    Some("If the text contains a colon followed by a space, put the whole value in double quotes.".into()),
                );
                return None;
            }
        };
        (!s.is_empty()).then_some(s)
    }

    /// `true` or `false` (also `yes` / `no`, `on` / `off`). `None` if absent or not one
    /// of those (reported).
    fn flag(&mut self, entry: &Entry) -> Option<bool> {
        match &entry.value.kind {
            ValueKind::Null => None,
            ValueKind::Bool(b) => Some(*b),
            ValueKind::Str(s) => match s.trim().to_lowercase().as_str() {
                "true" | "yes" | "on" => Some(true),
                "false" | "no" | "off" => Some(false),
                _ => {
                    self.flag_error(entry, s);
                    None
                }
            },
            _ => {
                self.flag_error(entry, "");
                None
            }
        }
    }

    fn flag_error(&mut self, entry: &Entry, got: &str) {
        let key = &entry.key;
        let message = if got.is_empty() {
            format!("`{key}:` should be `true` or `false`.")
        } else {
            format!("`{key}: {got}` isn't `true` or `false`.")
        };
        self.error_with(entry.key_line, message, Some(format!("Write `{key}: false` to turn it off, or leave the line out.")));
    }

    /// One of a fixed set of words, ignoring case.
    fn choice<T: Copy>(&mut self, entry: &Entry, options: &[(&str, T)]) -> Option<T> {
        let word = self.text(entry)?;
        if let Some((_, v)) = options.iter().find(|(name, _)| name.eq_ignore_ascii_case(&word)) {
            return Some(*v);
        }
        let names: Vec<&str> = options.iter().map(|(n, _)| *n).collect();
        let list = names.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ");
        self.error_with(
            entry.key_line,
            format!("`{}: {word}` isn't allowed. Use one of: {list}.", entry.key),
            did_you_mean(&word, names),
        );
        None
    }

    /// A `#rrggbb` color, lowercased. `label` names the field in messages.
    fn color(&mut self, label: &str, value: &Value, line: usize) -> Option<String> {
        let s = match &value.kind {
            ValueKind::Null => {
                // `color: #b03a2e` without quotes: YAML reads `#…` as a comment.
                let written = self.lines.get(line - 1).and_then(|l| l.split_once(':')).map(|(_, v)| v.trim());
                if let Some(rest) = written.filter(|v| v.starts_with('#')) {
                    let hex = rest.split_whitespace().next().unwrap_or(rest);
                    self.error_with(
                        line,
                        format!("`{label}: {hex}` is read as a comment, because it starts with `#`."),
                        Some(format!("Put the color in double quotes: `{label}: \"{hex}\"`.")),
                    );
                }
                return None;
            }
            ValueKind::Str(s) => s.trim().to_string(),
            _ => String::new(),
        };
        let hex = s.strip_prefix('#').unwrap_or("");
        if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(s.to_ascii_lowercase());
        }
        let suggestion = if hex.len() == 3 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            let long: String = hex.chars().flat_map(|c| [c, c]).collect();
            format!("Use all six digits: `\"#{}\"`.", long.to_ascii_lowercase())
        } else {
            "Write a `#` followed by six hex digits, in double quotes, for example `\"#b03a2e\"`.".to_string()
        };
        self.error_with(line, format!("`{label}: {s}` isn't a color this app understands."), Some(suggestion));
        None
    }

    /// A whole number of grid cells.
    fn cell(&mut self, label: &str, value: &Value) -> Option<i64> {
        match &value.kind {
            ValueKind::Int(i) => Some(*i),
            ValueKind::Str(s) if s.trim().parse::<i64>().is_ok() => s.trim().parse().ok(),
            ValueKind::Float(f) => {
                self.error(value.line, format!("`{label}: {f}` should be a whole number of grid cells."));
                None
            }
            _ => {
                self.error(value.line, format!("`{label}:` should be a whole number of grid cells."));
                None
            }
        }
    }

    fn position(&mut self, entry: &Entry) -> Option<Located<Position>> {
        let line = entry.key_line;
        let shapes = "Write it as `{ y: 4 }`, `{ x: 10, y: 4 }` or `[10, 4]`.";
        match &entry.value.kind {
            ValueKind::Null => None,
            ValueKind::Map(fields) => {
                let (mut x, mut y, mut ok) = (None, None, true);
                for f in fields {
                    match f.key.as_str() {
                        "x" => x = self.cell("x", &f.value).or_else(|| { ok = false; None }),
                        "y" => y = self.cell("y", &f.value).or_else(|| { ok = false; None }),
                        _ => self.unknown_field(f, POSITION_FIELDS, "a `position` field"),
                    }
                }
                match y {
                    Some(y) => Some(at(Position { x, y }, line)),
                    None if ok => {
                        self.error_with(line, "`position:` needs a `y:`, the row.", Some(shapes.into()));
                        None
                    }
                    None => None,
                }
            }
            ValueKind::Seq(items) if items.len() == 2 => {
                let x = self.cell("x", &items[0]);
                let y = self.cell("y", &items[1]);
                Some(at(Position { x: Some(x?), y: y? }, line))
            }
            _ => {
                self.error_with(line, "`position:` isn't written in a form this app understands.", Some(shapes.into()));
                None
            }
        }
    }

    fn date(&mut self, entry: &Entry) -> Option<Located<HistDate>> {
        let text = match &entry.value.kind {
            ValueKind::Null => return None,
            ValueKind::Str(s) => s.clone(),
            ValueKind::Int(i) => i.to_string(),
            ValueKind::Float(f) => f.to_string(),
            _ => String::new(),
        };
        match HistDate::parse(&text) {
            Ok(d) => Some(at(d, entry.key_line)),
            Err(e) => {
                let mut message = format!("`date: {}` isn't a date this app understands.", text.trim());
                if let Some(reason) = &e.reason {
                    message = format!("{message} {reason}");
                }
                let suggestion = match (&e.suggestion, &e.reason) {
                    (Some(s), _) => Some(format!("Try `{s}`.")),
                    (None, Some(_)) => None,
                    (None, None) => Some(
                        "Dates look like `1919-06-28`, `1919-06`, `1919`, `1914..1918`, `c. 1890` or `44 BCE`.".into(),
                    ),
                };
                self.error_with(entry.key_line, message, suggestion);
                None
            }
        }
    }

    fn edges(&mut self, entry: &Entry) -> Vec<RawEdge> {
        let key = entry.key.as_str();
        let items = match &entry.value.kind {
            ValueKind::Null => return Vec::new(),
            ValueKind::Seq(items) => items,
            _ => {
                self.error_with(
                    entry.key_line,
                    format!("`{key}:` should be a list, with each item on its own line starting with `- target:`."),
                    None,
                );
                return Vec::new();
            }
        };
        let mut edges = Vec::new();
        for item in items {
            match &item.kind {
                ValueKind::Map(fields) => {
                    let (mut target, mut label, mut strength) = (None, None, None);
                    for f in fields {
                        match f.key.as_str() {
                            "target" => target = self.text(f),
                            "label" => label = self.text(f),
                            "strength" => strength = self.choice(f, STRENGTHS),
                            _ => self.unknown_field(f, EDGE_FIELDS, "an edge field"),
                        }
                    }
                    match target {
                        Some(target) => edges.push(RawEdge { target, line: item.line, label, strength }),
                        None => self.error(item.line, format!("This item in `{key}` has no `target:`.")),
                    }
                }
                ValueKind::Str(s) => self.error_with(
                    item.line,
                    format!("Each item in `{key}` needs `target:` in front of the node's id."),
                    Some(format!("Write `- target: {s}`.")),
                ),
                _ => self.error(item.line, format!("Each item in `{key}` should start with `- target:`.")),
            }
        }
        edges
    }

    fn sources(&mut self, entry: &Entry) -> Vec<String> {
        let items = match &entry.value.kind {
            ValueKind::Null => return Vec::new(),
            ValueKind::Seq(items) => items,
            _ => {
                self.error_with(
                    entry.key_line,
                    "`sources:` should be a list.",
                    Some("Put each source on its own line, starting with `- `.".into()),
                );
                return Vec::new();
            }
        };
        let mut sources = Vec::new();
        for item in items {
            match &item.kind {
                ValueKind::Str(s) => sources.push(s.trim().to_string()),
                ValueKind::Int(i) => sources.push(i.to_string()),
                ValueKind::Map(_) => self.error_with(
                    item.line,
                    "This source contains a colon followed by a space, which YAML reads as a field.",
                    Some("Put the whole source in double quotes.".into()),
                ),
                _ => self.error(item.line, "Each source should be a piece of text."),
            }
        }
        sources
    }
}

/// The file name without its folder and `.md`: `nodes/sub/a.md` → `a`.
fn file_stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".md").unwrap_or(name)
}

/// Reads a node file. Always returns a node (with the file name as its id), so
/// that one broken file doesn't also break every edge pointing to it.
pub(crate) fn read_node(path: &str, text: &str, diags: &mut Vec<Diagnostic>) -> RawNode {
    let mut r = Reader::new(path, text, diags);
    let mut node = RawNode {
        path: path.to_string(),
        id: at(file_stem(path).to_string(), 1),
        title: None,
        kind: Kind::Major,
        date: None,
        date_written: false,
        category: None,
        color: None,
        position: None,
        leads_to: Vec::new(),
        caused_by: Vec::new(),
        sources: Vec::new(),
        body: String::new(),
        body_line: 1,
        front_matter_raw: String::new(),
        source_head: String::new(),
        source_tail: String::new(),
    };
    let Some(parsed) = r.header(text) else { return node };
    node.body = parsed.body.to_string();
    node.body_line = parsed.body_line;
    node.front_matter_raw = parsed.raw.to_string();
    // `raw` is a slice of `text`.
    let start = parsed.raw.as_ptr() as usize - text.as_ptr() as usize;
    node.source_head = text[..start].to_string();
    node.source_tail = text[start + parsed.raw.len()..].to_string();
    let mut title_line = None;
    for e in &parsed.entries {
        match e.key.as_str() {
            "title" => {
                title_line = Some(e.key_line);
                node.title = r.text(e);
            }
            "id" => {
                if let Some(id) = r.text(e) {
                    node.id = at(id, e.key_line);
                }
            }
            "kind" => node.kind = r.choice(e, KINDS).unwrap_or_default(),
            "date" => {
                node.date_written = e.value.kind != ValueKind::Null;
                node.date = r.date(e);
            }
            "category" => node.category = r.text(e).map(|c| at(c, e.key_line)),
            "color" => node.color = r.color("color", &e.value, e.key_line).map(|c| at(c, e.key_line)),
            "position" => node.position = r.position(e),
            "leads_to" => node.leads_to = r.edges(e),
            "caused_by" => node.caused_by = r.edges(e),
            "sources" => node.sources = r.sources(e),
            _ => r.unknown_field(e, NODE_FIELDS, "a field"),
        }
    }
    if node.title.is_none() {
        r.error_with(
            title_line.unwrap_or(1),
            "This node has no `title:`.",
            Some("Add a line such as `title: Treaty of Versailles` to the header block.".into()),
        );
    }
    node
}

pub(crate) fn read_overview(path: &str, text: &str, diags: &mut Vec<Diagnostic>) -> RawOverview {
    let mut r = Reader::new(path, text, diags);
    let mut ov = RawOverview {
        title: None,
        thesis: None,
        root: None,
        watermark: true,
        categories: IndexMap::new(),
        category_lines: IndexMap::new(),
        relation: Relation::default(),
        body: String::new(),
        body_line: 1,
    };
    let Some(parsed) = r.header(text) else { return ov };
    ov.body = parsed.body.to_string();
    ov.body_line = parsed.body_line;
    let mut title_line = None;
    for e in &parsed.entries {
        match e.key.as_str() {
            "title" => {
                title_line = Some(e.key_line);
                ov.title = r.text(e);
            }
            "thesis" => ov.thesis = r.text(e),
            "root" => ov.root = r.text(e).map(|id| at(id, e.key_line)),
            "watermark" => {
                if let Some(on) = r.flag(e) {
                    ov.watermark = on;
                }
            }
            "categories" => match &e.value.kind {
                ValueKind::Null => {}
                ValueKind::Map(cats) => {
                    for c in cats {
                        if let Some(color) = r.color(&c.key, &c.value, c.key_line) {
                            ov.categories.insert(c.key.clone(), color);
                            ov.category_lines.insert(c.key.clone(), c.key_line);
                        }
                    }
                }
                _ => r.error_with(
                    e.key_line,
                    "`categories:` should be a list of `name: \"#rrggbb\"` lines.",
                    Some("For example, on the next line: `  political: \"#b03a2e\"`.".into()),
                ),
            },
            "relation" => match &e.value.kind {
                ValueKind::Null => {}
                ValueKind::Map(fields) => {
                    for f in fields {
                        match f.key.as_str() {
                            "outgoing" => {
                                if let Some(t) = r.text(f) {
                                    ov.relation.outgoing = t;
                                }
                            }
                            "incoming" => {
                                if let Some(t) = r.text(f) {
                                    ov.relation.incoming = t;
                                }
                            }
                            _ => r.unknown_field(f, RELATION_FIELDS, "a `relation` field"),
                        }
                    }
                }
                _ => r.error(e.key_line, "`relation:` should have `outgoing:` and `incoming:` lines under it."),
            },
            _ => r.unknown_field(e, OVERVIEW_FIELDS, "an overview field"),
        }
    }
    if ov.title.is_none() {
        r.error_with(
            title_line.unwrap_or(1),
            "overview.md has no `title:`.",
            Some("Add a line such as `title: What caused World War II?` to the header block.".into()),
        );
    }
    ov
}
