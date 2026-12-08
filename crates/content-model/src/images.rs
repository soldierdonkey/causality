//! Markdown images in bodies: `![alt](path)`. Paths are relative to the file
//! that contains them. `cg bundle` copies the files and rewrites the paths.

use std::ops::Range;

use crate::scan;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageRef {
    /// The path as written, without `<>` and title.
    pub url: String,
    /// Byte range of `url` in the body.
    pub range: Range<usize>,
    /// 1-based line in the body.
    pub line: usize,
}

/// Where an image path leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A web address (`https://…`, `data:…`): left as is.
    External,
    /// A file in the graph folder, as a graph-relative path: `images/a.jpg`.
    Local(String),
    /// A relative path that climbs out of the graph folder.
    Outside,
    /// A path starting with `/`.
    Absolute,
}

/// Every `![alt](url)` and `![alt](<url>)` outside code, in order.
pub fn extract(body: &str) -> Vec<ImageRef> {
    let mut refs = Vec::new();
    for seg in scan::prose(body) {
        let s = &body[seg.clone()];
        let mut from = 0;
        while let Some(bang) = s[from..].find("![").map(|i| from + i) {
            from = bang + 2;
            // Find the `]` that closes the alt text, allowing nested brackets.
            let mut depth = 1;
            let mut close = None;
            for (i, c) in s[bang + 2..].char_indices() {
                match c {
                    '[' => depth += 1,
                    ']' => {
                        depth -= 1;
                        if depth == 0 {
                            close = Some(bang + 2 + i);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let Some(close) = close else { continue };
            let rest = &s[close + 1..];
            let Some(inner) = rest.strip_prefix('(') else { continue };
            let lead = inner.len() - inner.trim_start().len();
            let start = close + 2 + lead;
            let (url_start, url_end) = if s[start..].starts_with('<') {
                match s[start + 1..].find('>') {
                    Some(end) => (start + 1, start + 1 + end),
                    None => continue,
                }
            } else {
                let len = s[start..].find(|c: char| c.is_whitespace() || c == ')').unwrap_or(s.len() - start);
                (start, start + len)
            };
            if url_end > url_start {
                let range = seg.start + url_start..seg.start + url_end;
                refs.push(ImageRef { url: s[url_start..url_end].to_string(), line: scan::line_of(body, range.start), range });
            }
            from = url_end;
        }
    }
    refs
}

/// Resolves `url`, written in the file at graph-relative `md_path`.
pub fn resolve(md_path: &str, url: &str) -> Target {
    let lower = url.to_ascii_lowercase();
    if url.contains("://") || lower.starts_with("data:") || url.starts_with("//") || lower.starts_with("mailto:") {
        return Target::External;
    }
    if url.starts_with('/') {
        return Target::Absolute;
    }
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let mut parts: Vec<String> = md_path.split('/').map(String::from).collect();
    parts.pop(); // the Markdown file's own name
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Target::Outside;
                }
            }
            p => parts.push(percent_decode(p)),
        }
    }
    Target::Local(parts.join("/"))
}

/// `to` (graph-relative) as a path relative to the file at `md_path`.
pub fn relative(md_path: &str, to: &str) -> String {
    let from: Vec<&str> = md_path.split('/').collect();
    let from = &from[..from.len() - 1];
    let to_parts: Vec<&str> = to.split('/').collect();
    let common = from.iter().zip(&to_parts).take_while(|(a, b)| a == b).count();
    let mut out: Vec<&str> = vec![".."; from.len() - common];
    out.extend(&to_parts[common..]);
    out.join("/")
}

/// Replaces every local image path in `body` with `new_url(graph-relative path)`.
pub fn rewrite(body: &str, md_path: &str, new_url: impl Fn(&str) -> String) -> String {
    let mut out = body.to_string();
    for r in extract(body).into_iter().rev() {
        if let Target::Local(path) = resolve(md_path, &r.url) {
            out.replace_range(r.range, &new_url(&path));
        }
    }
    out
}

/// Encodes a graph-relative path for use in a URL (spaces and the like).
pub fn percent_encode(path: &str) -> String {
    let mut out = String::new();
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() && bytes[i + 1].is_ascii_hexdigit() && bytes[i + 2].is_ascii_hexdigit()
            && let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_images_outside_code() {
        let body = "![Signing](../images/a.jpg)\nText ![x [y]](<../images/my pic.png> \"Title\") `![no](b.png)`\n![](https://e.org/c.png)";
        let refs = extract(body);
        let urls: Vec<(&str, usize)> = refs.iter().map(|r| (r.url.as_str(), r.line)).collect();
        assert_eq!(urls, [("../images/a.jpg", 1), ("../images/my pic.png", 2), ("https://e.org/c.png", 3)]);
        assert!(extract("[not](an/image.png) ![broken](").is_empty());
    }

    #[test]
    fn resolves_relative_to_the_file() {
        assert_eq!(resolve("nodes/a.md", "../images/a.jpg"), Target::Local("images/a.jpg".into()));
        assert_eq!(resolve("nodes/sub/a.md", "../../images/a.jpg"), Target::Local("images/a.jpg".into()));
        assert_eq!(resolve("overview.md", "images/my%20pic.png"), Target::Local("images/my pic.png".into()));
        assert_eq!(resolve("overview.md", "./images/a.jpg#x"), Target::Local("images/a.jpg".into()));
        assert_eq!(resolve("nodes/a.md", "../../other/a.jpg"), Target::Outside);
        assert_eq!(resolve("nodes/a.md", "/images/a.jpg"), Target::Absolute);
        assert_eq!(resolve("nodes/a.md", "https://e.org/a.jpg"), Target::External);
        assert_eq!(resolve("nodes/a.md", "data:image/png;base64,xx"), Target::External);
    }

    #[test]
    fn relative_paths_and_rewriting() {
        assert_eq!(relative("nodes/a.md", "images/a.jpg"), "../images/a.jpg");
        assert_eq!(relative("overview.md", "images/a.jpg"), "images/a.jpg");
        assert_eq!(relative("nodes/sub/a.md", "nodes/b.png"), "../b.png");
        let body = "![a](../images/a.jpg) ![b](https://e.org/b.png) ![c](<../images/c d.png>)";
        let out = rewrite(body, "nodes/x.md", |p| format!("graphs/g/{}", percent_encode(p)));
        assert_eq!(out, "![a](graphs/g/images/a.jpg) ![b](https://e.org/b.png) ![c](<graphs/g/images/c%20d.png>)");
    }
}
