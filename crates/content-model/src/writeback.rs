//! Layout write-back: sets the `position:` of a node file and leaves every
//! other byte alone, so authors keep their comments, quoting, order and line
//! endings.
//!
//! This is a line scanner, not a YAML parser: it looks for the header
//! block's top-level `position:` key and the lines that continue it. The
//! header is never reserialized.

use crate::frontmatter;
use crate::graph::Position;

/// `text`, a whole node file, with `position` written into its header block.
/// `None` if the file has no header block.
pub fn set_position_in_file(text: &str, position: Position) -> Option<String> {
    let raw = frontmatter::split(text).ok()?.raw;
    let start = raw.as_ptr() as usize - text.as_ptr() as usize;
    Some(format!("{}{}{}", &text[..start], set_position(raw, position), &text[start + raw.len()..]))
}

/// A header block (the text between the `---` lines) with its position set to
/// `position`, written `{ y: N }` or `{ x: N, y: N }`.
///
/// An existing `position:` entry is replaced, however it is written (inline,
/// or over several lines); comments on it are kept. Without one, the line is
/// inserted after `date:`, or else after `title:`, or else at the end.
pub fn set_position(header: &str, position: Position) -> String {
    let lines: Vec<&str> = header.split_inclusive('\n').collect();
    // Top-level keys start where the first field does: column 0, as a rule.
    let base = lines.iter().find(|l| !is_blank_or_comment(l)).map_or(0, |l| indent(l));
    let value = match position.x {
        Some(x) => format!("{{ x: {x}, y: {} }}", position.y),
        None => format!("{{ y: {} }}", position.y),
    };
    let find = |key: &str| lines.iter().enumerate().find_map(|(i, l)| Some((i, after_key(l, base, key)?)));

    let mut out = String::with_capacity(header.len() + 32);
    if let Some((i, rest_at)) = find("position") {
        let end = entry_end(&lines, i, base, rest_at);
        out.extend(lines[..i].iter().copied());
        let line = lines[i];
        let (content, eol) = split_eol(line);
        out.push_str(&content[..rest_at]);
        out.push(' ');
        out.push_str(&value);
        out.push_str(trailing_comment(&content[rest_at..]));
        out.push_str(eol);
        // Comment and blank lines written inside the old entry stay.
        out.extend(lines[i + 1..end].iter().copied().filter(|l| is_blank_or_comment(l)));
        out.extend(lines[end..].iter().copied());
    } else {
        let after = find("date")
            .or_else(|| find("title"))
            .map_or(lines.len(), |(i, rest_at)| entry_end(&lines, i, base, rest_at));
        let eol = lines[..after]
            .last()
            .or(lines.first())
            .map(|l| split_eol(l).1)
            .filter(|e| !e.is_empty())
            .unwrap_or("\n");
        out.extend(lines[..after].iter().copied());
        if !out.is_empty() && !out.ends_with('\n') {
            out.push_str(eol);
        }
        out.push_str(&" ".repeat(base));
        out.push_str("position: ");
        out.push_str(&value);
        out.push_str(eol);
        out.extend(lines[after..].iter().copied());
    }
    out
}

/// A line without its line ending, and the ending.
fn split_eol(line: &str) -> (&str, &str) {
    let content = line.trim_end_matches(['\n', '\r']);
    (content, &line[content.len()..])
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn is_blank_or_comment(line: &str) -> bool {
    let t = line.trim();
    t.is_empty() || t.starts_with('#')
}

/// If `line` is the top-level field `key` (plain or quoted), the byte offset
/// just after its colon.
fn after_key(line: &str, base: usize, key: &str) -> Option<usize> {
    let (content, _) = split_eol(line);
    if indent(content) != base {
        return None;
    }
    let rest = &content[base..];
    let after = [format!("\"{key}\""), format!("'{key}'"), key.to_string()]
        .iter()
        .find_map(|k| rest.strip_prefix(k.as_str()))?;
    let value = after.trim_start_matches([' ', '\t']).strip_prefix(':')?;
    (value.is_empty() || value.starts_with([' ', '\t'])).then(|| content.len() - value.len())
}

/// The index after the last line of the entry that starts at `lines[start]`,
/// whose value begins at byte `rest_at`. Blank lines and top-level comments
/// after it aren't part of it.
fn entry_end(lines: &[&str], start: usize, base: usize, rest_at: usize) -> usize {
    let first = &split_eol(lines[start]).0[rest_at..];
    let inline = first[..first.len() - trailing_comment(first).len()].trim();
    // A `[` or `{` value that is still open carries the entry onto the next
    // lines. Brackets inside plain text don't.
    let mut open = if inline.starts_with(['[', '{']) { bracket_depth(inline) } else { 0 };
    let mut end = start + 1;
    for (i, line) in lines.iter().enumerate().skip(start + 1) {
        let continues = if open > 0 {
            open += bracket_depth(split_eol(line).0);
            true
        } else if line.trim().is_empty() {
            false
        } else if indent(line) > base {
            true
        } else {
            // A list written under its key may start in the same column.
            let item = line[indent(line)..].trim_end();
            inline.is_empty() && indent(line) == base && (item == "-" || item.starts_with("- "))
        };
        if continues {
            end = i + 1;
        } else if !is_blank_or_comment(line) {
            break;
        }
    }
    end
}

/// The comment at the end of `s`, with the space before it, or "". A `#`
/// inside quotes, or joined to the text before it, is not a comment.
fn trailing_comment(s: &str) -> &str {
    match scan(s).1 {
        Some(hash) => &s[s[..hash].trim_end_matches([' ', '\t']).len()..],
        None => "",
    }
}

/// How many more brackets `s` opens than closes, outside quotes and comments.
fn bracket_depth(s: &str) -> i32 {
    scan(s).0
}

/// The bracket depth of `s`, and where its comment starts.
fn scan(s: &str) -> (i32, Option<usize>) {
    let mut depth = 0;
    let mut quote = None;
    let mut previous = ' ';
    for (i, c) in s.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None => match c {
                // A quote opens a string only where a value can start.
                '"' | '\'' if matches!(previous, ' ' | '\t' | '[' | '{' | ',' | ':') => quote = Some(c),
                '#' if matches!(previous, ' ' | '\t') => return (depth, Some(i)),
                '[' | '{' => depth += 1,
                ']' | '}' => depth -= 1,
                _ => {}
            },
        }
        previous = c;
    }
    (depth, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    const Y: Position = Position { x: None, y: 7 };
    const XY: Position = Position { x: Some(-3), y: 7 };

    #[track_caller]
    fn check(before: &str, position: Position, after: &str) {
        let out = set_position(before, position);
        assert_eq!(out, after);
        // Writing the same position again changes nothing.
        assert_eq!(set_position(&out, position), after);
    }

    #[test]
    fn replaces_inline_forms() {
        check("title: A\nposition: { y: 4 }\nkind: minor\n", Y, "title: A\nposition: { y: 7 }\nkind: minor\n");
        check("position: [10, 4]\ntitle: A\n", XY, "position: { x: -3, y: 7 }\ntitle: A\n");
        check("title: A\nposition:\n", Y, "title: A\nposition: { y: 7 }\n");
        check("title: A\n\"position\" :   {y: 1}\n", Y, "title: A\n\"position\" : { y: 7 }\n");
    }

    #[test]
    fn replaces_entries_over_several_lines() {
        let after = "title: A\nposition: { x: -3, y: 7 }\nleads_to:\n  - target: b\n";
        for old in [
            "position:\n  x: 1\n  y: 4\n",
            "position:\n  - 1\n  - 4\n",
            "position:\n- 1\n- 4\n",
            "position: {\n  x: 1,\n  y: 4\n}\n",
            "position: [1,\n  4]\n",
        ] {
            check(&format!("title: A\n{old}leads_to:\n  - target: b\n"), XY, after);
        }
    }

    #[test]
    fn keeps_comments_and_blank_lines() {
        check("position: { y: 4 }   # keep me here\n", Y, "position: { y: 7 }   # keep me here\n");
        check(
            "title: A # the title\nposition: # where\n  # inside\n  y: 4\n\n# the edges\nleads_to: []\n",
            Y,
            "title: A # the title\nposition: { y: 7 } # where\n  # inside\n\n# the edges\nleads_to: []\n",
        );
        // A `#` in quotes is not a comment.
        check("position: [\"1 #\", 4]\n", Y, "position: { y: 7 }\n");
    }

    #[test]
    fn inserts_after_date_or_title() {
        check("title: A\ndate: 1919\nkind: minor\n", Y, "title: A\ndate: 1919\nposition: { y: 7 }\nkind: minor\n");
        check("kind: minor\ntitle: A\nsources: []\n", XY, "kind: minor\ntitle: A\nposition: { x: -3, y: 7 }\nsources: []\n");
        check(
            "title: >\n  A long\n  # title\n\n  indeed\nkind: minor\n",
            Y,
            "title: >\n  A long\n  # title\n\n  indeed\nposition: { y: 7 }\nkind: minor\n",
        );
        check("title: A\n# about the next field\nkind: minor\n", Y, "title: A\nposition: { y: 7 }\n# about the next field\nkind: minor\n");
        check("kind: minor\n", Y, "kind: minor\nposition: { y: 7 }\n");
        // An unmatched bracket in plain text opens nothing.
        check("title: Why [sic\nkind: minor\n", Y, "title: Why [sic\nposition: { y: 7 }\nkind: minor\n");
    }

    #[test]
    fn only_a_top_level_key_is_touched() {
        let before = "title: A\nnote: |\n  position: { y: 1 }\npositions: 3\n";
        check(before, Y, "title: A\nposition: { y: 7 }\nnote: |\n  position: { y: 1 }\npositions: 3\n");
        // A header whose fields are all indented.
        check("  title: A\n  position: [1, 2]\n", Y, "  title: A\n  position: { y: 7 }\n");
        check("  title: A\n", Y, "  title: A\n  position: { y: 7 }\n");
    }

    #[test]
    fn keeps_windows_line_endings_and_the_byte_order_mark() {
        check("title: A\r\nposition:\r\n  y: 1\r\nkind: minor\r\n", Y, "title: A\r\nposition: { y: 7 }\r\nkind: minor\r\n");
        check("title: A\r\n", Y, "title: A\r\nposition: { y: 7 }\r\n");
        let file = "\u{feff}---\r\ntitle: Ümlaut\r\n---\r\n\r\nposition: not this one\r\n";
        assert_eq!(
            set_position_in_file(file, Y).unwrap(),
            "\u{feff}---\r\ntitle: Ümlaut\r\nposition: { y: 7 }\r\n---\r\n\r\nposition: not this one\r\n"
        );
        assert_eq!(set_position_in_file("no header", Y), None);
    }
}
