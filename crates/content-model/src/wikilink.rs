//! Wiki links in Markdown bodies: `[[node-id]]` and `[[node-id|shown text]]`.

use std::ops::Range;

use crate::scan;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WikiLink {
    /// The node id, trimmed.
    pub id: String,
    /// The text after `|`, trimmed, if any.
    pub text: Option<String>,
    /// Byte range of the whole `[[…]]` in the body.
    pub range: Range<usize>,
    /// 1-based line in the body.
    pub line: usize,
}

/// Every wiki link outside code, in order. A link must open and close on one line.
pub fn extract(body: &str) -> Vec<WikiLink> {
    let mut links = Vec::new();
    for seg in scan::prose(body) {
        let s = &body[seg.clone()];
        let mut from = 0;
        while let Some(open) = s[from..].find("[[").map(|i| from + i) {
            let Some(close) = s[open + 2..].find("]]").map(|i| open + 2 + i) else { break };
            let inner = &s[open + 2..close];
            let (id, text) = match inner.split_once('|') {
                Some((id, text)) => (id.trim(), Some(text.trim().to_string()).filter(|t| !t.is_empty())),
                None => (inner.trim(), None),
            };
            if !id.is_empty() && !id.contains('[') {
                let range = seg.start + open..seg.start + close + 2;
                links.push(WikiLink { id: id.to_string(), text, line: scan::line_of(body, range.start), range });
            }
            from = close + 2;
        }
    }
    links
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_forms_and_code_is_skipped() {
        let body = "See [[a]] and [[ b | the B ]].\n`[[not-a-link]]`\n```\n[[nor-this]]\n```\n[[c|]] [[]] [[d";
        let links = extract(body);
        let ids: Vec<(&str, Option<&str>, usize)> =
            links.iter().map(|l| (l.id.as_str(), l.text.as_deref(), l.line)).collect();
        assert_eq!(ids, [("a", None, 1), ("b", Some("the B"), 1), ("c", None, 6)]);
        assert_eq!(&body[links[0].range.clone()], "[[a]]");
    }
}
