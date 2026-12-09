//! `HistDate`: a historical date as authors write it (docs/data-map.md#dates).
//!
//! Day numbers count days since 1970-01-01 on the proleptic Gregorian
//! calendar. Years are stored as astronomical years (1 BCE = 0, 44 BCE = −43),
//! but authors write the years historians use: `-44` and `44 BCE` both mean
//! 44 BCE, and there is no year 0.

use serde::{Deserialize, Serialize};

/// How finely a date is known. Declared from finest to coarsest, so `max`
/// gives the coarser of two precisions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Precision {
    Day,
    Month,
    Year,
}

/// A parsed `date:` value. `start` and `end` are inclusive day numbers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistDate {
    /// What the author wrote, trimmed.
    pub text: String,
    pub start: i64,
    pub end: i64,
    /// For a range, the coarser of its two ends.
    pub precision: Precision,
    pub approximate: bool,
}

/// Why a date could not be parsed. The caller turns it into a diagnostic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DateError {
    /// An extra sentence that explains the problem, if there is one.
    pub reason: Option<String>,
    /// A corrected date to suggest, written as the author should write it.
    pub suggestion: Option<String>,
}

impl DateError {
    fn plain() -> Self {
        DateError { reason: None, suggestion: None }
    }
    fn reason(reason: impl Into<String>) -> Self {
        DateError { reason: Some(reason.into()), suggestion: None }
    }
    fn suggest(suggestion: impl Into<String>) -> Self {
        DateError { reason: None, suggestion: Some(suggestion.into()) }
    }
}

/// Short English month names, as `display()` writes them.
pub const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

impl HistDate {
    /// Parses every form in docs/data-map.md#dates.
    pub fn parse(text: &str) -> Result<HistDate, DateError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(DateError::plain());
        }
        let (first, second) = match text.split_once("..") {
            Some((a, b)) => (a, Some(b)),
            None => (text, None),
        };
        let (approx_a, a) = parse_end(first).map_err(|e| with_fallback(e, text))?;
        let (start, end, precision, approximate) = match second {
            None => (a.start, a.end, a.precision, approx_a),
            Some(second) => {
                let (approx_b, b) = parse_end(second).map_err(|e| with_fallback(e, text))?;
                if b.end < a.start {
                    return Err(DateError::reason(
                        "The range ends before it starts. Put the earlier date first.",
                    ));
                }
                (a.start, b.end, a.precision.max(b.precision), approx_a || approx_b)
            }
        };
        Ok(HistDate { text: text.to_string(), start, end, precision, approximate })
    }

    /// The point the layout centers a node on: the middle of the days the
    /// date covers, as a fractional day number. A single day gives `start + 0.5`.
    pub fn midpoint(&self) -> f64 {
        (self.start + self.end + 1) as f64 / 2.0
    }

    /// Whether the date covers more than one unit of its precision
    /// (`1914..1918`, `1942-08..1943-02`), as opposed to one year, month or day.
    pub fn is_range(&self) -> bool {
        format_day(self.start, self.precision) != format_day(self.end, self.precision)
    }

    /// Readable form for the overlay: "28 Jun 1919", "c. 1890",
    /// "Aug 1942 – Feb 1943", "44 BCE". Both ends of a range are shown at
    /// `precision`.
    pub fn display(&self) -> String {
        let start = format_day(self.start, self.precision);
        let end = format_day(self.end, self.precision);
        let prefix = if self.approximate { "c. " } else { "" };
        if start == end { format!("{prefix}{start}") } else { format!("{prefix}{start} – {end}") }
    }
}

/// One end of a date: a single year, month or day.
struct Point {
    start: i64,
    end: i64,
    precision: Precision,
}

/// Parses one end, with an optional `c.` prefix. Returns whether it was approximate.
fn parse_end(s: &str) -> Result<(bool, Point), DateError> {
    let s = s.trim();
    let lower = s.to_ascii_lowercase();
    for prefix in ["circa ", "ca.", "c."] {
        if lower.starts_with(prefix) {
            return Ok((true, parse_point(s[prefix.len()..].trim())?));
        }
    }
    Ok((false, parse_point(s)?))
}

fn parse_point(s: &str) -> Result<Point, DateError> {
    // Era suffix: "44 BCE", "44 BC", "44 B.C.", "1066 CE", "1066 AD".
    let (body, bce) = split_era(s);
    let body = body.trim();
    let (negative, digits) = match body.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, body),
    };
    if negative && bce {
        return Err(DateError::reason(
            "Use either a minus sign or BCE, not both: `-44` and `44 BCE` both mean 44 BCE.",
        ));
    }
    let mut parts = digits.split('-');
    let year_text = parts.next().unwrap_or("");
    let month_text = parts.next();
    let day_text = parts.next();
    if parts.next().is_some() {
        return Err(DateError::plain());
    }
    let year = parse_number(year_text, 0..=9_999_999).ok_or_else(DateError::plain)?;
    if year == 0 {
        return Err(DateError::reason(
            "There is no year 0: 1 BCE is followed directly by 1 CE.",
        ));
    }
    // Astronomical year: 1 BCE = 0, 44 BCE = −43.
    let astro = if negative || bce { 1 - year } else { year };
    let Some(month_text) = month_text else {
        let start = days_from_civil(astro, 1, 1);
        let end = days_from_civil(astro, 12, 31);
        return Ok(Point { start, end, precision: Precision::Year });
    };
    let Some(month) = parse_number(month_text, 1..=12) else {
        if month_text.len() == 4 && month_text.bytes().all(|b| b.is_ascii_digit()) {
            // "1914-1918": a range written with a hyphen.
            return Err(DateError::suggest(format!("{}..{month_text}", &body[..body.len() - 5])));
        }
        return Err(DateError::reason(format!("Month {month_text} doesn't exist; months go from 01 to 12.")));
    };
    let month = month as u32;
    let Some(day_text) = day_text else {
        let start = days_from_civil(astro, month, 1);
        let end = start + i64::from(days_in_month(astro, month)) - 1;
        return Ok(Point { start, end, precision: Precision::Month });
    };
    let last = days_in_month(astro, month);
    let Some(day) = parse_number(day_text, 1..=i64::from(last)) else {
        return Err(DateError::reason(format!(
            "Day {day_text} doesn't exist in {}, which has {last} days.",
            MONTHS[month as usize - 1]
        )));
    };
    let day = days_from_civil(astro, month, day as u32);
    Ok(Point { start: day, end: day, precision: Precision::Day })
}

/// Splits a trailing era marker. Returns the rest and whether it was BCE.
fn split_era(s: &str) -> (&str, bool) {
    let trimmed = s.trim_end();
    let Some(space) = trimmed.rfind(' ') else { return (s, false) };
    let era: String = trimmed[space + 1..].chars().filter(|c| *c != '.').collect();
    match era.to_ascii_uppercase().as_str() {
        "BCE" | "BC" => (&trimmed[..space], true),
        "CE" | "AD" => (&trimmed[..space], false),
        _ => (s, false),
    }
}

fn parse_number(s: &str, range: std::ops::RangeInclusive<i64>) -> Option<i64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<i64>().ok().filter(|n| range.contains(n))
}

/// When an end fails without a specific reason, look at the whole text for a
/// form the author probably meant.
fn with_fallback(err: DateError, whole: &str) -> DateError {
    if err.reason.is_some() || err.suggestion.is_some() {
        return err;
    }
    match suggest(whole) {
        Some(s) => DateError::suggest(s),
        None => err,
    }
}

/// Guesses the intended date for common forms this app doesn't read:
/// month names, slashes, decades, and ranges written with a dash or "to".
fn suggest(text: &str) -> Option<String> {
    let t = text.trim();
    // Ranges: "1914–1918", "1914 - 1918", "1914 to 1918".
    for sep in ["–", "—", " - ", " to "] {
        if let Some((a, b)) = t.split_once(sep) {
            let a = suggest_point(a.trim())?;
            let b = suggest_point(b.trim())?;
            return Some(format!("{a}..{b}"));
        }
    }
    if let Some(rest) = t.strip_prefix('~') {
        return Some(format!("c. {}", suggest_point(rest.trim())?));
    }
    // Decades: "1920s".
    if let Some(decade) = t.strip_suffix('s').and_then(|d| parse_number(d, 1..=9_999_999))
        && decade % 10 == 0 {
            return Some(format!("{decade}..{}", decade + 9));
        }
    let point = suggest_point(t)?;
    (point != t).then_some(point)
}

/// Suggests one point: accepts the app's own forms and rewrites month names
/// and slashes.
fn suggest_point(t: &str) -> Option<String> {
    if parse_end(t).is_ok() {
        return Some(t.to_string());
    }
    let words: Vec<&str> = t
        .split(|c: char| c.is_whitespace() || c == ',' || c == '/' || c == '.')
        .filter(|w| !w.is_empty())
        .collect();
    let mut year = None;
    let mut month = None;
    let mut numbers = Vec::new();
    for w in &words {
        if let Some(m) = month_from_name(w) {
            month = Some(m);
        } else if let Ok(n) = w.parse::<i64>() {
            if w.len() >= 3 { year = Some(n) } else { numbers.push(n) }
        } else {
            return None;
        }
    }
    let year = year?;
    match (month, numbers.as_slice()) {
        (Some(m), []) => Some(format!("{year}-{m:02}")),
        (Some(m), [d]) if (1..=31).contains(d) => Some(format!("{year}-{m:02}-{d:02}")),
        // Slashes: only unambiguous orders. "1919/06/28" or "28/06/1919" (day > 12).
        (None, [a, b]) if t.starts_with(&year.to_string()) && (1..=12).contains(a) => {
            Some(format!("{year}-{a:02}-{b:02}"))
        }
        (None, [a, b]) if *a > 12 && (1..=12).contains(b) => Some(format!("{year}-{b:02}-{a:02}")),
        (None, [a]) if (1..=12).contains(a) => Some(format!("{year}-{a:02}")),
        _ => None,
    }
}

fn month_from_name(word: &str) -> Option<u32> {
    let w = word.to_ascii_lowercase();
    if w.len() < 3 {
        return None;
    }
    const NAMES: [&str; 12] = [
        "january", "february", "march", "april", "may", "june", "july", "august", "september",
        "october", "november", "december",
    ];
    NAMES.iter().position(|n| n.starts_with(&w)).map(|i| i as u32 + 1)
}

fn is_leap(year: i64) -> bool {
    year.rem_euclid(4) == 0 && (year.rem_euclid(100) != 0 || year.rem_euclid(400) == 0)
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Day number of a proleptic Gregorian date (astronomical year). From Howard
/// Hinnant's `days_from_civil`.
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = i64::from((month + 9) % 12);
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Inverse of [`days_from_civil`]: (astronomical year, month, day).
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// An astronomical year as historians write it: `1914`, `44 BCE` (for −43).
pub fn format_year(astro: i64) -> String {
    if astro <= 0 { format!("{} BCE", 1 - astro) } else { astro.to_string() }
}

fn format_day(days: i64, precision: Precision) -> String {
    let (y, m, d) = civil_from_days(days);
    let month = MONTHS[m as usize - 1];
    match precision {
        Precision::Year => format_year(y),
        Precision::Month => format!("{month} {}", format_year(y)),
        Precision::Day => format!("{d} {month} {}", format_year(y)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> HistDate {
        HistDate::parse(s).unwrap_or_else(|e| panic!("{s:?} failed: {e:?}"))
    }

    fn day(y: i64, m: u32, d: u32) -> i64 {
        days_from_civil(y, m, d)
    }

    #[test]
    fn day_numbers_match_the_bundle_example() {
        assert_eq!(day(1970, 1, 1), 0);
        assert_eq!(day(1919, 6, 28), -18_450);
        assert_eq!(day(2000, 3, 1), 11_017);
        for n in [-800_000, -18_450, -1, 0, 1, 11_017, 50_000] {
            let (y, m, d) = civil_from_days(n);
            assert_eq!(day(y, m, d), n);
        }
    }

    #[test]
    fn day_month_and_year_precision() {
        let d = p("1919-06-28");
        assert_eq!((d.start, d.end, d.precision, d.approximate), (-18_450, -18_450, Precision::Day, false));
        let m = p("1929-10");
        assert_eq!((m.start, m.end, m.precision), (day(1929, 10, 1), day(1929, 10, 31), Precision::Month));
        let y = p("1933");
        assert_eq!((y.start, y.end, y.precision), (day(1933, 1, 1), day(1933, 12, 31), Precision::Year));
        assert_eq!(p("1900-02").end, day(1900, 2, 28));
        assert_eq!(p("2000-02").end, day(2000, 2, 29));
        assert_eq!(p("1919-6-8").start, day(1919, 6, 8));
    }

    #[test]
    fn bce_has_no_year_zero() {
        // 44 BCE is astronomical year −43.
        let a = p("-44");
        let b = p("44 BCE");
        assert_eq!(a.start, day(-43, 1, 1));
        assert_eq!((a.start, a.end), (b.start, b.end));
        assert_eq!(p("44 BC").start, a.start);
        assert_eq!(p("44 B.C.").start, a.start);
        assert_eq!(p("-44-03-15").start, day(-43, 3, 15));
        assert_eq!(p("-1").start, day(0, 1, 1));
        // 1 BCE is immediately followed by 1 CE.
        assert_eq!(p("-1").end + 1, p("1").start);
        assert_eq!(p("1066 AD").start, p("1066").start);
        let zero = HistDate::parse("0").unwrap_err();
        assert!(zero.reason.unwrap().contains("no year 0"));
        assert!(HistDate::parse("0 BCE").is_err());
        assert!(HistDate::parse("-44 BCE").unwrap_err().reason.unwrap().contains("not both"));
        // Leap years use astronomical numbering: 1 BCE (year 0) is a leap year.
        assert_eq!(p("-1-02").end, day(0, 2, 29));
    }

    #[test]
    fn ranges_with_mixed_precision() {
        let r = p("1914..1918");
        assert_eq!((r.start, r.end, r.precision), (day(1914, 1, 1), day(1918, 12, 31), Precision::Year));
        let r = p("1942-08-23..1943-02-02");
        assert_eq!((r.start, r.end, r.precision), (day(1942, 8, 23), day(1943, 2, 2), Precision::Day));
        let r = p("1914-07-28..1918");
        assert_eq!((r.start, r.end, r.precision), (day(1914, 7, 28), day(1918, 12, 31), Precision::Year));
        let r = p("-44..14");
        assert_eq!((r.start, r.end), (day(-43, 1, 1), day(14, 12, 31)));
        assert_eq!(p("1914 .. 1918"), HistDate { text: "1914 .. 1918".into(), ..p("1914..1918") });
        let back = HistDate::parse("1918..1914").unwrap_err();
        assert!(back.reason.unwrap().contains("ends before it starts"));
    }

    #[test]
    fn approximate_dates() {
        let a = p("c. 1890");
        assert!(a.approximate);
        assert_eq!(a.start, day(1890, 1, 1));
        assert!(p("c.1890").approximate);
        assert!(p("ca. 1890").approximate);
        assert!(p("circa 1890").approximate);
        let r = p("c. 1890..1900");
        assert!(r.approximate);
        assert_eq!(r.end, day(1900, 12, 31));
        assert!(p("1890..c. 1900").approximate);
        assert!(!p("1890").approximate);
    }

    #[test]
    fn display_forms() {
        assert_eq!(p("1919-06-28").display(), "28 Jun 1919");
        assert_eq!(p("1929-10").display(), "Oct 1929");
        assert_eq!(p("1933").display(), "1933");
        assert_eq!(p("c. 1890").display(), "c. 1890");
        assert_eq!(p("1942-08..1943-02").display(), "Aug 1942 – Feb 1943");
        assert_eq!(p("1914..1918").display(), "1914 – 1918");
        assert_eq!(p("1914-07-28..1918").display(), "1914 – 1918");
        assert_eq!(p("-44").display(), "44 BCE");
        assert_eq!(p("-44-03-15").display(), "15 Mar 44 BCE");
        assert_eq!(p("c. 500 BCE..-400").display(), "c. 500 BCE – 400 BCE");
        assert_eq!(p("1914..1914").display(), "1914");
    }

    #[test]
    fn midpoint_and_range() {
        let d = p("1919-06-28");
        assert_eq!(d.midpoint(), -18_450.0 + 0.5);
        assert!(!d.is_range());
        let y = p("1933");
        assert_eq!(y.midpoint(), (y.start + y.end + 1) as f64 / 2.0);
        assert!(!y.is_range());
        assert!(p("1914..1918").is_range());
        assert!(p("1914-03..1914-11").is_range());
    }

    #[test]
    fn invalid_input_gets_a_suggestion() {
        let s = |t: &str| HistDate::parse(t).unwrap_err().suggestion;
        assert_eq!(s("June 1919").as_deref(), Some("1919-06"));
        assert_eq!(s("28 June 1919").as_deref(), Some("1919-06-28"));
        assert_eq!(s("June 28, 1919").as_deref(), Some("1919-06-28"));
        assert_eq!(s("1919/06/28").as_deref(), Some("1919-06-28"));
        assert_eq!(s("28/06/1919").as_deref(), Some("1919-06-28"));
        assert_eq!(s("1914-1918").as_deref(), Some("1914..1918"));
        assert_eq!(s("1914–1918").as_deref(), Some("1914..1918"));
        assert_eq!(s("1914 to 1918").as_deref(), Some("1914..1918"));
        assert_eq!(s("1920s").as_deref(), Some("1920..1929"));
        assert_eq!(s("~1890").as_deref(), Some("c. 1890"));
        assert_eq!(s("soon"), None);
        assert!(HistDate::parse("").is_err());
        assert!(HistDate::parse("1919-13").unwrap_err().reason.unwrap().contains("Month 13"));
        assert!(HistDate::parse("1919-02-30").unwrap_err().reason.unwrap().contains("28 days"));
        assert!(HistDate::parse("1919.5").is_err());
    }
}
