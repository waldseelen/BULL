use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};

/// RFC 3986 unreserved characters are left untouched; everything else is percent-encoded.
const QUERY_ENCODE_SET: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

/// Web search engine entry shown in the embedded search-bar dock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Engine {
    /// Unique identifier (e.g. `"youtube"`, `"github"`).
    pub id: String,
    /// Human-readable display label (e.g. `"YouTube"`).
    pub label: String,
    /// URL opened when the query is empty.
    pub home: String,
    /// Search URL template containing `{q}` exactly once.
    pub search: String,
    /// Optional local `.svg`/`.png` path for user-defined engines.
    #[serde(default)]
    pub icon: Option<String>,
}

/// Classification of a URL detected in user input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlIntent {
    /// Input started with `http://`, `https://`, or `www.`.
    Explicit(String),
    /// Input looked like a bare domain (`example.com`, `notes.md`); ranked after local files.
    Bare(String),
}

impl UrlIntent {
    /// Returns the normalized launchable URL string.
    #[must_use]
    pub fn url(&self) -> &str {
        match self {
            Self::Explicit(u) | Self::Bare(u) => u,
        }
    }
}

/// Built-in web engines matching `LOGS/components/bookmarks/bookmarkUtils.ts`.
#[must_use]
pub fn default_engines() -> Vec<Engine> {
    vec![
        Engine {
            id: "youtube".to_owned(),
            label: "YouTube".to_owned(),
            home: "https://www.youtube.com/feed/subscriptions".to_owned(),
            search: "https://www.youtube.com/results?search_query={q}".to_owned(),
            icon: None,
        },
        Engine {
            id: "youtubemusic".to_owned(),
            label: "YouTube Music".to_owned(),
            home: "https://music.youtube.com/library/playlists".to_owned(),
            search: "https://music.youtube.com/search?q={q}".to_owned(),
            icon: None,
        },
        Engine {
            id: "google".to_owned(),
            label: "Google".to_owned(),
            home: "https://www.google.com/".to_owned(),
            search: "https://www.google.com/search?q={q}".to_owned(),
            icon: None,
        },
        Engine {
            id: "gemini".to_owned(),
            label: "Gemini".to_owned(),
            home: "https://gemini.google.com/app".to_owned(),
            search: "https://gemini.google.com/app?prompt={q}".to_owned(),
            icon: None,
        },
        Engine {
            id: "claude".to_owned(),
            label: "Claude".to_owned(),
            home: "https://claude.ai/new".to_owned(),
            search: "https://claude.ai/new?q={q}".to_owned(),
            icon: None,
        },
        Engine {
            id: "chatgpt".to_owned(),
            label: "ChatGPT".to_owned(),
            home: "https://chatgpt.com/".to_owned(),
            search: "https://chatgpt.com/?q={q}".to_owned(),
            icon: None,
        },
        Engine {
            id: "perplexity".to_owned(),
            label: "Perplexity".to_owned(),
            home: "https://www.perplexity.ai/".to_owned(),
            search: "https://www.perplexity.ai/search?q={q}".to_owned(),
            icon: None,
        },
        Engine {
            id: "github".to_owned(),
            label: "GitHub".to_owned(),
            home: "https://github.com/".to_owned(),
            search: "https://github.com/search?q={q}".to_owned(),
            icon: None,
        },
    ]
}

/// Builds the target URL for an engine: `home` when `query` is blank, otherwise `search` with
/// `{q}` replaced by the UTF-8 percent-encoded trimmed query.
#[must_use]
pub fn build_engine_url(engine: &Engine, query: &str) -> String {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return engine.home.clone();
    }
    let encoded = utf8_percent_encode(trimmed, QUERY_ENCODE_SET).to_string();
    engine.search.replace("{q}", &encoded)
}

/// Detects whether `input` is an explicit URL or a bare domain (`SPEC.md` §3.5).
#[must_use]
pub fn detect_url(input: &str) -> Option<UrlIntent> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return None;
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let rest = trimmed.split_once("://").map_or("", |(_, r)| r);
        if rest.is_empty() {
            return None;
        }
        return Some(UrlIntent::Explicit(trimmed.to_owned()));
    }

    if lower.starts_with("www.") && trimmed.len() > 4 {
        let host_part = trimmed.split('/').next().unwrap_or(trimmed);
        if is_valid_domain_host(host_part) {
            return Some(UrlIntent::Explicit(format!("https://{trimmed}")));
        }
        return None;
    }

    // Bare domain: split off optional path/query and check host labels.
    let host_part = trimmed.split(['/', '?', '#']).next().unwrap_or(trimmed);
    if is_valid_domain_host(host_part) {
        return Some(UrlIntent::Bare(format!("https://{trimmed}")));
    }

    None
}

fn is_valid_domain_host(host: &str) -> bool {
    // Reject Windows drive paths like C:\... or UNC paths.
    if host.contains('\\') || host.contains(':') {
        return false;
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    let Some(tld) = labels.last() else {
        return false;
    };
    if !(2..=24).contains(&tld.len()) || !tld.bytes().all(|b| b.is_ascii_alphabetic()) {
        return false;
    }
    labels.iter().all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_engines_match_logs_urls() {
        let engines = default_engines();
        assert_eq!(engines.len(), 8);
        assert_eq!(engines[0].id, "youtube");
        assert_eq!(
            engines[0].home,
            "https://www.youtube.com/feed/subscriptions"
        );
        assert_eq!(engines[7].id, "github");
        assert_eq!(engines[7].search, "https://github.com/search?q={q}");
    }

    #[test]
    fn test_build_engine_url_empty_opens_home_and_encodes_turkish() {
        let google = &default_engines()[2];
        assert_eq!(build_engine_url(google, "   "), google.home);
        let url = build_engine_url(google, "buğra c++ & rust");
        assert!(url.starts_with("https://www.google.com/search?q="));
        assert!(url.contains("%20"));
        assert!(url.contains("%2B%2B"));
        assert!(url.contains("%26"));
        assert!(url.contains("%C4%9F"));
    }

    #[test]
    fn test_detect_url_guards_numbers_and_bare_domains() {
        assert_eq!(detect_url("3.14"), None);
        assert_eq!(detect_url("v1.2"), None);
        assert_eq!(
            detect_url("https://example.com"),
            Some(UrlIntent::Explicit("https://example.com".to_owned()))
        );
        assert_eq!(
            detect_url("www.rust-lang.org"),
            Some(UrlIntent::Explicit("https://www.rust-lang.org".to_owned()))
        );
        assert_eq!(
            detect_url("notes.md"),
            Some(UrlIntent::Bare("https://notes.md".to_owned()))
        );
    }
}
