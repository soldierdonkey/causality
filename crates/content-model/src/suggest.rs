//! "Did you mean …?" suggestions for misspelled ids, fields and values.

/// The candidate closest to `word`, if it is close enough to be a likely typo.
pub fn closest<'a>(word: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let word_l = word.to_lowercase();
    let limit = (word.chars().count() / 3).clamp(1, 4);
    let mut best: Option<(usize, &str)> = None;
    for c in candidates {
        if c == word {
            continue;
        }
        let d = distance(&word_l, &c.to_lowercase());
        if d <= limit && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, c));
        }
    }
    best.map(|(_, c)| c)
}

/// "Did you mean `x`?" for the closest candidate.
pub fn did_you_mean<'a>(word: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<String> {
    closest(word, candidates).map(|c| format!("Did you mean `{c}`?"))
}

/// Levenshtein distance, counted in characters.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(ca != *cb);
            cur.push(sub.min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Whether `s` is kebab-case: lowercase letters and digits joined by single hyphens.
pub fn is_kebab(s: &str) -> bool {
    !s.is_empty()
        && s.split('-').all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

/// The kebab-case form of `s`: `Treaty of Versailles` → `treaty-of-versailles`.
pub fn kebab(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_close_matches_only() {
        let ids = ["weimar-hyperinflation", "treaty-of-versailles"];
        assert_eq!(closest("weimar-hyperinflaton", ids), Some("weimar-hyperinflation"));
        assert_eq!(closest("Treaty-Of-Versailles", ids), Some("treaty-of-versailles"));
        assert_eq!(closest("great-depression", ids), None);
        assert_eq!(closest("lead_to", ["leads_to", "caused_by"]), Some("leads_to"));
        assert_eq!(distance("kitten", "sitting"), 3);
    }

    #[test]
    fn kebab_case() {
        assert!(is_kebab("treaty-of-versailles"));
        assert!(is_kebab("ww2"));
        assert!(!is_kebab("Treaty of Versailles"));
        assert!(!is_kebab("a--b"));
        assert!(!is_kebab("-a"));
        assert_eq!(kebab("Treaty of Versailles (1919)"), "treaty-of-versailles-1919");
    }
}
