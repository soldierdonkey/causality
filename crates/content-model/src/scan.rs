//! Finds the parts of a Markdown body outside code, where wiki links and
//! images count. Skips fenced code blocks and inline code spans; indented
//! code blocks are not detected.

use std::ops::Range;

/// Byte ranges of `text` outside fenced code blocks and inline code spans,
/// never crossing a line end.
pub(crate) fn prose(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let content = line.trim_end_matches(['\n', '\r']);
        let indent = content.len() - content.trim_start_matches(' ').len();
        let marker = content.trim_start_matches(' ');
        let run = |c: char| marker.chars().take_while(|m| *m == c).count();
        if let Some((c, n)) = fence {
            if indent <= 3 && run(c) >= n && marker.trim_start_matches(c).trim().is_empty() {
                fence = None;
            }
            continue;
        }
        if indent <= 3
            && let Some(c) = ['`', '~'].into_iter().find(|c| run(*c) >= 3) {
                fence = Some((c, run(c)));
                continue;
            }
        inline(content, start, &mut out);
    }
    out
}

/// Splits one line around inline code spans: a run of N backticks up to the
/// next run of exactly N.
fn inline(line: &str, base: usize, out: &mut Vec<Range<usize>>) {
    let bytes = line.as_bytes();
    let mut seg_start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'`' {
            i += 1;
            continue;
        }
        let n = bytes[i..].iter().take_while(|b| **b == b'`').count();
        let mut j = i + n;
        let mut close = None;
        while j < bytes.len() {
            if bytes[j] == b'`' {
                let m = bytes[j..].iter().take_while(|b| **b == b'`').count();
                if m == n {
                    close = Some(j + m);
                    break;
                }
                j += m;
            } else {
                j += 1;
            }
        }
        match close {
            Some(end) => {
                if i > seg_start {
                    out.push(base + seg_start..base + i);
                }
                seg_start = end;
                i = end;
            }
            None => i += n,
        }
    }
    if seg_start < bytes.len() {
        out.push(base + seg_start..base + bytes.len());
    }
}

/// 1-based line of byte `pos` in `text`.
pub(crate) fn line_of(text: &str, pos: usize) -> usize {
    text[..pos].bytes().filter(|b| *b == b'\n').count() + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(text: &str) -> Vec<&str> {
        prose(text).into_iter().map(|r| &text[r]).collect()
    }

    #[test]
    fn skips_fences_and_inline_code() {
        let t = "a `b` c\n```\n[[x]]\n```\nd ``e ` f`` g\n~~~~\nh\n~~~\ni\n~~~~\nj `unclosed\n";
        assert_eq!(kept(t), ["a ", " c", "d ", " g", "j `unclosed"]);
    }

    #[test]
    fn lines() {
        assert_eq!(line_of("a\nb\nc", 4), 3);
        assert_eq!(line_of("abc", 0), 1);
    }
}
