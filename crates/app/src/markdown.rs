//! Markdown → HTML for the overlay (node bodies and sources) and, later, the
//! sidebar. Pure: no DOM, so it tests natively. See `docs/features/viewer.md`.
//!
//! What the output can contain:
//! - Raw HTML in the source is escaped and shown as text, never rendered.
//! - Only `http`, `https` and `mailto` links stay links; they open in a new
//!   tab with `rel="noopener"`. Any other link is its text.
//! - Wiki links (`[[id]]`, `[[id|text]]`) are plain text until navigation
//!   arrives in M5: the given text, else the target's title, else the id.
//! - Headings move down one level, since the node title is the page's `h1`.
//! - Image paths are used as written; `cg bundle` has rewritten them.

use cg_content_model::wikilink;
use pulldown_cmark::{CowStr, Event, HeadingLevel, Options, Parser, Tag, TagEnd, TextMergeStream, html};

/// The body of a node as HTML. `title_of` gives the title of a node id, for
/// wiki links with no text of their own.
pub fn render(md: &str, title_of: &dyn Fn(&str) -> Option<String>) -> String {
    convert(md, title_of, false)
}

/// Like [`render`] for a single line of text (a source): no `<p>` around it.
pub fn render_inline(md: &str, title_of: &dyn Fn(&str) -> Option<String>) -> String {
    convert(md, title_of, true)
}

fn convert(md: &str, title_of: &dyn Fn(&str) -> Option<String>, inline: bool) -> String {
    let options = Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES;
    let mut in_code_block = false;
    // Link starts that were dropped, so their ends are too.
    let mut dropped_links: Vec<bool> = Vec::new();
    // Raw HTML becomes text before the texts are merged, so a wiki link with
    // a tag inside it is still one piece of text.
    let escaped = Parser::new_ext(md, options).map(|event| match event {
        Event::Html(s) | Event::InlineHtml(s) => Event::Text(s),
        other => other,
    });
    let events = TextMergeStream::new(escaped).flat_map(|event| {
        let out: Vec<Event> = match event {
            Event::Start(Tag::CodeBlock(kind)) => {
                in_code_block = true;
                vec![Event::Start(Tag::CodeBlock(kind))]
            }
            Event::End(TagEnd::CodeBlock) => {
                in_code_block = false;
                vec![Event::End(TagEnd::CodeBlock)]
            }
            Event::Text(text) if !in_code_block => vec![Event::Text(CowStr::from(plain_wiki_links(&text, title_of)))],
            Event::Start(Tag::Link { dest_url, title, .. }) => {
                let safe = is_web_link(&dest_url);
                dropped_links.push(!safe);
                if safe { vec![Event::Html(open_link(&dest_url, &title).into())] } else { vec![] }
            }
            Event::End(TagEnd::Link) => {
                if dropped_links.pop().unwrap_or(false) { vec![] } else { vec![Event::Html("</a>".into())] }
            }
            Event::Start(Tag::Heading { level, id, classes, attrs }) => {
                vec![Event::Start(Tag::Heading { level: lower(level), id, classes, attrs })]
            }
            Event::End(TagEnd::Heading(level)) => vec![Event::End(TagEnd::Heading(lower(level)))],
            Event::Start(Tag::Paragraph) | Event::End(TagEnd::Paragraph) if inline => vec![],
            other => vec![other],
        };
        out
    });
    let mut out = String::new();
    html::push_html(&mut out, events);
    if inline { out.trim().to_string() } else { out }
}

/// The text with each wiki link replaced by what the link shows.
fn plain_wiki_links(text: &str, title_of: &dyn Fn(&str) -> Option<String>) -> String {
    let links = wikilink::extract(text);
    if links.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for link in links {
        out.push_str(&text[from..link.range.start]);
        out.push_str(&link.text.or_else(|| title_of(&link.id)).unwrap_or(link.id));
        from = link.range.end;
    }
    out.push_str(&text[from..]);
    out
}

/// Whether a link goes to a web page or a mail address.
fn is_web_link(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    ["http://", "https://", "mailto:"].iter().any(|scheme| lower.starts_with(scheme))
}

fn open_link(url: &str, title: &str) -> String {
    let title = if title.is_empty() { String::new() } else { format!(" title=\"{}\"", escape(title)) };
    format!("<a href=\"{}\"{title} target=\"_blank\" rel=\"noopener\">", escape(url.trim()))
}

fn lower(level: HeadingLevel) -> HeadingLevel {
    match level {
        HeadingLevel::H1 => HeadingLevel::H2,
        HeadingLevel::H2 => HeadingLevel::H3,
        HeadingLevel::H3 => HeadingLevel::H4,
        HeadingLevel::H4 | HeadingLevel::H5 | HeadingLevel::H6 => HeadingLevel::H6,
    }
}

/// Escapes text for HTML content and double-quoted attributes.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(id: &str) -> Option<String> {
        (id == "a").then(|| "The A event".to_string())
    }

    fn md(s: &str) -> String {
        render(s, &titles)
    }

    #[test]
    fn plain_markdown() {
        assert_eq!(md("Some *text* and **more**."), "<p>Some <em>text</em> and <strong>more</strong>.</p>\n");
        assert_eq!(render_inline("A source, 2026.", &titles), "A source, 2026.");
    }

    #[test]
    fn raw_html_is_escaped() {
        let out = md("Hi <script>alert(1)</script> there <b>bold</b>\n\n<div onclick=\"x()\">block</div>");
        assert!(!out.contains("<script"), "{out}");
        assert!(!out.contains("<b>"), "{out}");
        assert!(!out.contains("<div"), "{out}");
        assert!(out.contains("&lt;script&gt;"), "{out}");
        assert!(out.contains("&lt;div onclick=\"x()\"&gt;"), "{out}");
    }

    #[test]
    fn web_links_open_in_a_new_tab() {
        assert_eq!(
            render_inline("[A source](https://example.org/a?b=1&c=2)", &titles),
            "<a href=\"https://example.org/a?b=1&amp;c=2\" target=\"_blank\" rel=\"noopener\">A source</a>"
        );
        assert!(md("[mail](mailto:a@example.org)").contains("href=\"mailto:a@example.org\""));
        assert!(md("[HTTP](HTTP://example.org)").contains("target=\"_blank\""));
        assert!(md("[t](https://example.org \"A \\\"title\\\"\")").contains("title=\"A &quot;title&quot;\""));
    }

    #[test]
    fn other_links_are_plain_text() {
        for url in ["javascript:alert(1)", "ftp://example.org", "data:text/html,x", "other-node", "#top", "//example.org"] {
            let out = md(&format!("See [the *text*]({url}) here."));
            assert_eq!(out, "<p>See the <em>text</em> here.</p>\n", "{url}");
        }
    }

    #[test]
    fn wiki_links_are_plain_text() {
        assert_eq!(md("See [[a]] and [[a|this]] and [[nope]]."), "<p>See The A event and this and nope.</p>\n");
        // Not inside code.
        assert_eq!(md("`[[a]]`"), "<p><code>[[a]]</code></p>\n");
        assert!(md("```\n[[a]]\n```").contains("[[a]]"));
        // The text of a wiki link is escaped like any other.
        assert_eq!(md("[[a|<i>x</i>]]"), "<p>&lt;i&gt;x&lt;/i&gt;</p>\n");
    }

    #[test]
    fn images_keep_their_paths() {
        let out = md("![A test pattern](graphs/g/images/a%20b.png)");
        assert!(out.contains("<img src=\"graphs/g/images/a%20b.png\" alt=\"A test pattern\" />"), "{out}");
    }

    #[test]
    fn headings_move_down_a_level() {
        assert_eq!(md("# One\n\n###### Six"), "<h2>One</h2>\n<h6>Six</h6>\n");
    }

    #[test]
    fn escape_covers_attribute_characters() {
        assert_eq!(escape("<a href=\"x\">'&"), "&lt;a href=&quot;x&quot;&gt;&#39;&amp;");
    }
}
