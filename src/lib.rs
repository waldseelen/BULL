mod calc;
mod keys;
mod model;
pub use calc::*;
pub use keys::*;
pub use model::*;
pub const LOGO: &[u8] = include_bytes!("../assets/logo/bull.ico");
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'İ' | 'I' | 'ı' => out.push('i'),
            'Ş' | 'ş' => out.push('s'),
            'Ğ' | 'ğ' => out.push('g'),
            'Ç' | 'ç' => out.push('c'),
            'Ö' | 'ö' => out.push('o'),
            'Ü' | 'ü' => out.push('u'),
            '\u{307}' => (),
            _ => out.extend(c.to_lowercase()),
        }
    }
    out
}
pub fn encode(s: &str) -> String {
    let mut a = String::new();
    for b in s.trim().bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            a.push(b as char)
        } else {
            a.push_str(&format!("%{b:02X}"))
        }
    }
    a
}
pub fn web(s: &str) -> Option<(String, bool)> {
    if s.is_empty() || s.contains(|c: char| c.is_whitespace() || c.is_control()) || s.contains('\\')
    {
        return None;
    }
    let low = s.to_ascii_lowercase();
    if low.starts_with("https://") || low.starts_with("http://") {
        let url = url::Url::parse(s).ok()?;
        return url.has_host().then(|| (s.to_owned(), true));
    }
    let host = s.split(['/', '?', '#']).next()?;
    let (_, t) = host.rsplit_once('.')?;
    if !(2..=24).contains(&t.len())
        || !t.bytes().all(|c| c.is_ascii_alphabetic())
        || host.split('.').any(|p| {
            p.is_empty()
                || p.len() > 63
                || p.starts_with('-')
                || p.ends_with('-')
                || !p.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
    {
        return None;
    }
    Some((format!("https://{s}"), low.starts_with("www.")))
}
pub fn shutdown(s: &str, prefix: &str) -> Option<Option<u32>> {
    let (key, arg) = s.split_once(char::is_whitespace)?;
    if prefix.is_empty() || !key.eq_ignore_ascii_case(prefix) {
        return None;
    }
    let a = arg.trim().to_ascii_lowercase();
    if matches!(a.as_str(), "a" | "abort" | "cancel" | "iptal") {
        return Some(None);
    }
    let (num, f) = a
        .strip_suffix('s')
        .map_or((a.as_str(), 60), |s| (s.trim_end(), 1));
    if !num.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let sec = num.parse::<u32>().ok()?.checked_mul(f)?;
    (sec <= 315360000).then_some(Some(sec))
}
pub fn local_root(s: &str) -> bool {
    let b = s.as_bytes();
    s.starts_with("~\\")
        || s.starts_with("~/")
        || (b.len() >= 3
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && matches!(b[2], b'/' | b'\\'))
}
pub fn expand(s: &str) -> String {
    if s.starts_with("~\\") || s.starts_with("~/") {
        format!(
            "{}{}",
            std::env::var("USERPROFILE").unwrap_or_default(),
            &s[1..]
        )
    } else {
        s.into()
    }
}
mod catalog;
pub use catalog::*;
mod rank;
pub use rank::*;
mod query;
pub use query::*;
mod layout;
pub use layout::*;
mod raster;
pub use raster::*;
mod prefs;
pub use prefs::*;
