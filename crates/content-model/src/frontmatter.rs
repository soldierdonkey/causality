//! Splits a file into its `---` header block and body, and parses the header
//! YAML into a small tree with line numbers.
//!
//! This is the only module that uses the YAML crate (saphyr), so it can be
//! swapped without touching the rest of the crate.

use saphyr::{LoadableYamlNode, MarkedYaml, Scalar, YamlData};

/// A file split at its header block.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Split<'a> {
    /// The text between the two `---` lines, byte for byte (for write-back).
    pub raw: &'a str,
    /// File line of the first line of `raw`.
    pub raw_line: usize,
    /// Everything after the closing `---` line.
    pub body: &'a str,
    /// File line of the first line of `body`.
    pub body_line: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SplitError {
    /// The file doesn't start with a `---` line.
    NoHeader,
    /// The opening `---` has no closing `---`.
    Unclosed,
}

fn is_delimiter(line: &str) -> bool {
    line.trim_end() == "---"
}

/// Splits `text` at its header block. A leading byte-order mark is skipped.
pub(crate) fn split(text: &str) -> Result<Split<'_>, SplitError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.split_inclusive('\n');
    let first = lines.next().ok_or(SplitError::NoHeader)?;
    if !is_delimiter(first) {
        return Err(SplitError::NoHeader);
    }
    let raw_start = first.len();
    let mut offset = raw_start;
    for (i, line) in lines.enumerate() {
        if is_delimiter(line) {
            return Ok(Split {
                raw: &text[raw_start..offset],
                raw_line: 2,
                body: &text[offset + line.len()..],
                body_line: i + 3,
            });
        }
        offset += line.len();
    }
    Err(SplitError::Unclosed)
}

/// A YAML value with the file line it starts on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Value {
    pub line: usize,
    pub kind: ValueKind,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ValueKind {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Seq(Vec<Value>),
    Map(Vec<Entry>),
}

/// One `key: value` pair of a mapping, in document order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub key: String,
    pub key_line: usize,
    pub value: Value,
}

/// A YAML syntax error, with the file line it was found on.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct YamlError {
    pub line: usize,
    pub message: String,
}

/// Parses header YAML. `first_line` is the file line of the first line of
/// `raw`. An empty header gives an empty mapping.
pub(crate) fn parse(raw: &str, first_line: usize) -> Result<Value, YamlError> {
    let offset = first_line - 1;
    let docs = MarkedYaml::load_from_str(raw).map_err(|e| YamlError {
        line: e.marker().line() + offset,
        message: plain_yaml_error(e.info()),
    })?;
    match docs.into_iter().next() {
        None => Ok(Value { line: first_line, kind: ValueKind::Map(Vec::new()) }),
        Some(doc) => Ok(convert(&doc, offset)),
    }
}

fn convert(node: &MarkedYaml, offset: usize) -> Value {
    let line = node.span.start.line() + offset;
    let kind = match &node.data {
        YamlData::Value(s) => scalar(s),
        YamlData::Representation(s, _, _) => ValueKind::Str(s.to_string()),
        YamlData::Sequence(items) => ValueKind::Seq(items.iter().map(|v| convert(v, offset)).collect()),
        YamlData::Mapping(map) => ValueKind::Map(
            map.iter()
                .map(|(k, v)| Entry {
                    key: key_text(k),
                    key_line: k.span.start.line() + offset,
                    value: convert(v, offset),
                })
                .collect(),
        ),
        YamlData::Tagged(_, inner) => return convert(inner, offset),
        _ => ValueKind::Null,
    };
    Value { line, kind }
}

fn scalar(s: &Scalar) -> ValueKind {
    match s {
        Scalar::Null => ValueKind::Null,
        Scalar::Boolean(b) => ValueKind::Bool(*b),
        Scalar::Integer(i) => ValueKind::Int(*i),
        Scalar::FloatingPoint(f) => ValueKind::Float(f.into_inner()),
        Scalar::String(s) => ValueKind::Str(s.to_string()),
    }
}

fn key_text(k: &MarkedYaml) -> String {
    match convert(k, 0).kind {
        ValueKind::Str(s) => s,
        ValueKind::Int(i) => i.to_string(),
        ValueKind::Float(f) => f.to_string(),
        ValueKind::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

/// Rephrases the YAML parser's messages for non-programmers. Unknown ones are
/// passed through.
fn plain_yaml_error(info: &str) -> String {
    let known: [(&str, &str); 6] = [
        (
            "mapping values are not allowed",
            "a `:` appears where it isn't allowed. If a value contains a colon followed by a space, put the whole value in double quotes.",
        ),
        ("duplicated key", "the same field is written twice. Keep only one of them."),
        ("found a tab", "a tab character is used for indentation. Use spaces instead."),
        (
            "did not find expected key",
            "the indentation is uneven. Line up each field with the ones around it.",
        ),
        (
            "did not find expected '-'",
            "a list item is indented differently from the others. Line up the `-` signs.",
        ),
        (
            "expected ',' or ']'",
            "a list written in square brackets is missing its closing `]` or a comma.",
        ),
    ];
    for (needle, plain) in known {
        if info.contains(needle) {
            return plain.to_string();
        }
    }
    format!("{info}.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_header_and_body() {
        let s = split("---\ntitle: A\n---\nBody\n").unwrap();
        assert_eq!(s.raw, "title: A\n");
        assert_eq!(s.body, "Body\n");
        assert_eq!((s.raw_line, s.body_line), (2, 4));
    }

    #[test]
    fn windows_line_endings_and_bom() {
        let s = split("\u{feff}---\r\ntitle: A\r\n---\r\nBody\r\n").unwrap();
        assert_eq!(s.raw, "title: A\r\n");
        assert_eq!(s.body, "Body\r\n");
        let v = parse(s.raw, s.raw_line).unwrap();
        let ValueKind::Map(entries) = v.kind else { panic!() };
        assert_eq!(entries[0].value.kind, ValueKind::Str("A".into()));
    }

    #[test]
    fn missing_empty_and_unclosed_headers() {
        assert_eq!(split("title: A\n"), Err(SplitError::NoHeader));
        assert_eq!(split(""), Err(SplitError::NoHeader));
        assert_eq!(split("---\ntitle: A\n"), Err(SplitError::Unclosed));
        let s = split("---\n---\n").unwrap();
        assert_eq!(s.raw, "");
        assert_eq!(s.body, "");
        assert_eq!(parse(s.raw, s.raw_line).unwrap().kind, ValueKind::Map(vec![]));
        // No newline after the closing line.
        assert_eq!(split("---\ntitle: A\n---").unwrap().body, "");
    }

    #[test]
    fn values_carry_file_lines() {
        let v = parse("title: Héllo\nleads_to:\n  - target: b\n", 2).unwrap();
        let ValueKind::Map(entries) = v.kind else { panic!() };
        assert_eq!((entries[0].key.as_str(), entries[0].key_line), ("title", 2));
        assert_eq!(entries[0].value.kind, ValueKind::Str("Héllo".into()));
        let ValueKind::Seq(items) = &entries[1].value.kind else { panic!() };
        assert_eq!(items[0].line, 4);
    }

    #[test]
    fn syntax_errors_are_plain_english_with_lines() {
        let e = parse("title: a\nlabel: Cause: effect\n", 2).unwrap_err();
        assert_eq!(e.line, 3);
        assert!(e.message.contains("double quotes"), "{}", e.message);
        let e = parse("title: a\ntitle: b\n", 2).unwrap_err();
        assert!(e.message.contains("written twice"), "{}", e.message);
    }
}
