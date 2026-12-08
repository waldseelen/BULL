use crate::calc::{self, CalcResult};
use crate::engines::{self, UrlIntent};
use crate::normalize::fold_tr;
use crate::shutdown::{self, ShutdownIntent};

/// Parsed intents extracted from the raw search box string.
#[derive(Debug, Clone, PartialEq)]
pub struct QueryIntents {
    /// Trimmed raw query.
    pub raw: String,
    /// Turkish-folded query for `nucleo` and prefix matching.
    pub folded: String,
    /// Inline calculator result when the query is a valid expression.
    pub calc: Option<CalcResult>,
    /// Shutdown timer command when query starts with `shutdown_prefix`.
    pub shutdown: Option<ShutdownIntent>,
    /// Detected URL intent (explicit or bare domain).
    pub url: Option<UrlIntent>,
    /// Existing absolute Windows/UNC path when detected.
    pub path: Option<String>,
    /// True when the query starts with `bull` (internal commands eligible).
    pub is_bull_command: bool,
}

impl QueryIntents {
    /// True when the top synthetic intent should tint the left search glyph with `accent`.
    #[must_use]
    pub const fn has_primary_intent(&self) -> bool {
        self.shutdown.is_some()
            || self.calc.is_some()
            || self.path.is_some()
            || matches!(self.url, Some(UrlIntent::Explicit(_)))
    }
}

/// Classifies `input` into shutdown timer, calculator, path, URL, and text intents.
///
/// `path_exists` is injected so `bull-core` stays pure and testable without filesystem access.
#[must_use]
pub fn classify(
    input: &str,
    calc_enabled: bool,
    shutdown_prefix: &str,
    path_exists: &dyn Fn(&str) -> bool,
) -> QueryIntents {
    let raw = input.trim().to_owned();
    let folded = fold_tr(&raw);
    let shutdown = shutdown::parse_shutdown(&raw, shutdown_prefix);
    let calc = if calc_enabled && shutdown.is_none() {
        calc::eval(&raw)
    } else {
        None
    };
    let path = detect_existing_path(&raw, path_exists);
    let url = if path.is_some() || shutdown.is_some() {
        None
    } else {
        engines::detect_url(&raw)
    };
    let is_bull_command = folded.starts_with("bull");

    QueryIntents {
        raw,
        folded,
        calc,
        shutdown,
        url,
        path,
        is_bull_command,
    }
}

fn detect_existing_path(raw: &str, path_exists: &dyn Fn(&str) -> bool) -> Option<String> {
    if raw.len() < 3 {
        return None;
    }
    let bytes = raw.as_bytes();
    let is_drive_path = bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/');
    let is_unc_path = raw.starts_with(r"\\");

    if (is_drive_path || is_unc_path) && path_exists(raw) {
        return Some(raw.to_owned());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_intents() {
        let q = classify("12*7+7", true, "/sd", &|_| false);
        assert!(q.calc.is_some());
        assert!(q.has_primary_intent());

        let q_sd = classify("/sd 80", true, "/sd", &|_| false);
        assert!(q_sd.shutdown.is_some());
        assert!(q_sd.has_primary_intent());

        let q_path = classify(r"C:\Users\HP\Projects", true, "/sd", &|p| {
            p == r"C:\Users\HP\Projects"
        });
        assert_eq!(q_path.path.as_deref(), Some(r"C:\Users\HP\Projects"));
        assert!(q_path.url.is_none());

        let q_cmd = classify("BULL: reindex", true, "/sd", &|_| false);
        assert!(q_cmd.is_bull_command);
    }
}
