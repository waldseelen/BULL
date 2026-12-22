use std::collections::BTreeMap;
pub const ACTIONS: &[(&str, &str)] = &[
    ("activate", "Enter"),
    ("new", "Shift+Enter"),
    ("elevate", "Ctrl+Shift+Enter"),
    ("reveal", "Ctrl+O"),
    ("copy", "Ctrl+Shift+C"),
    ("actions", "Ctrl+."),
    ("settings", "Ctrl+,"),
    ("down", "Down"),
    ("up", "Up"),
    ("down_alt", "Ctrl+J"),
    ("up_alt", "Ctrl+K"),
    ("first", "PageUp"),
    ("last", "PageDown"),
    ("next", "Tab"),
    ("previous", "Shift+Tab"),
    ("left", "Left"),
    ("right", "Right"),
    ("dismiss", "Esc"),
    ("dock_open", "Space"),
    ("engine1", "Ctrl+1"),
    ("engine2", "Ctrl+2"),
    ("engine3", "Ctrl+3"),
    ("engine4", "Ctrl+4"),
    ("engine5", "Ctrl+5"),
    ("engine6", "Ctrl+6"),
    ("engine7", "Ctrl+7"),
    ("engine8", "Ctrl+8"),
];
pub fn binding<'a>(map: &'a BTreeMap<String, String>, name: &str) -> &'a str {
    map.get(name)
        .map(String::as_str)
        .unwrap_or_else(|| ACTIONS.iter().find(|x| x.0 == name).map_or("", |x| x.1))
}
pub fn keyname(v: u32) -> Option<String> {
    let s = match v {
        48..=57 | 65..=90 => return char::from_u32(v).map(|c| c.to_string()),
        112..=135 => return Some(format!("F{}", v - 111)),
        96..=105 => return Some(format!("Numpad{}", v - 96)),
        8 => "Backspace",
        9 => "Tab",
        13 => "Enter",
        19 => "Pause",
        27 => "Esc",
        32 => "Space",
        33 => "PageUp",
        34 => "PageDown",
        35 => "End",
        36 => "Home",
        37 => "Left",
        38 => "Up",
        39 => "Right",
        40 => "Down",
        44 => "PrintScreen",
        45 => "Insert",
        46 => "Delete",
        186 => ";",
        187 => "=",
        188 => ",",
        189 => "-",
        190 => ".",
        191 => "/",
        192 => "Backtick",
        219 => "[",
        220 => "\\",
        221 => "]",
        222 => "'",
        _ => return None,
    };
    Some(s.to_owned())
}
pub fn describe(m: u32, k: u32) -> Option<String> {
    let mut s = String::new();
    for (flag, name) in [(2, "Ctrl+"), (1, "Alt+"), (4, "Shift+"), (8, "Win+")] {
        if m & flag != 0 {
            s.push_str(name)
        }
    }
    s.push_str(&keyname(k)?);
    Some(s)
}
pub fn chord(s: &str) -> Option<(u32, u32)> {
    let mut m = 0;
    let mut parts = s.split('+').map(|x| x.trim().to_ascii_lowercase());
    let last = parts.next_back()?;
    for part in parts {
        let flag = match part.as_str() {
            "ctrl" | "control" => 2,
            "alt" => 1,
            "shift" => 4,
            "win" | "meta" => 8,
            _ => return None,
        };
        if m & flag != 0 {
            return None;
        }
        m |= flag
    }
    let name = match last.as_str() {
        "return" => "enter",
        "escape" => "esc",
        x => x,
    };
    let k = (0..=254).find(|&v| keyname(v).is_some_and(|n| n.eq_ignore_ascii_case(name)))?;
    Some((m, k))
}
pub fn dock_step(pos: Option<usize>, dir: i32, len: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match (pos, dir) {
        (Some(0), -1) => None,
        (Some(i), _) => Some((i as i32 + dir).rem_euclid(len as i32) as usize),
        (None, -1) => Some(len - 1),
        _ => Some(0),
    }
}
pub fn restore(elapsed_ms: u128, seconds: u32) -> bool {
    elapsed_ms < u128::from(seconds) * 1000
}
