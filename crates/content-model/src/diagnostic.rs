//! Diagnostics: plain-English errors and warnings with a file and a line.

use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Fails `cg check` and `cg bundle`.
    Error,
    /// Reported, but the graph is still built.
    Warning,
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Level::Error => "error",
            Level::Warning => "warning",
        })
    }
}

/// One problem found in a graph.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub level: Level,
    /// Path relative to the graph folder, with `/` separators: `nodes/a.md`.
    pub file: String,
    /// 1-based line in `file`.
    pub line: usize,
    /// What is wrong, in plain English, for non-programmers.
    pub message: String,
    /// How to fix it, if there is a likely fix: "Did you mean `x`?".
    pub suggestion: Option<String>,
}

impl Diagnostic {
    pub fn error(file: &str, line: usize, message: impl Into<String>) -> Self {
        Diagnostic { level: Level::Error, file: file.to_string(), line, message: message.into(), suggestion: None }
    }

    pub fn warning(file: &str, line: usize, message: impl Into<String>) -> Self {
        Diagnostic { level: Level::Warning, ..Diagnostic::error(file, line, message) }
    }

    pub fn with_suggestion(mut self, suggestion: Option<String>) -> Self {
        self.suggestion = suggestion;
        self
    }

    /// The message followed by the suggestion, if any.
    pub fn text(&self) -> String {
        match &self.suggestion {
            Some(s) => format!("{} {s}", self.message),
            None => self.message.clone(),
        }
    }

    pub fn is_error(&self) -> bool {
        self.level == Level::Error
    }
}

/// `nodes/a.md:6: error: message suggestion`
impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}: {}", self.file, self.line, self.level, self.text())
    }
}
