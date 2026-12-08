use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

/// Owns the global hotkey manager and active registration.
pub struct HotkeyController {
    manager: Option<GlobalHotKeyManager>,
    active: Option<HotKey>,
    active_spec: String,
    /// Non-empty when `RegisterHotKey` failed (e.g. `PowerToys` Run owns `Alt+Space`).
    pub warning: Option<String>,
}

impl HotkeyController {
    /// Creates the hotkey manager and attempts to register `spec` without failing fatally.
    #[must_use]
    pub fn new(spec: &str) -> Self {
        let manager = GlobalHotKeyManager::new().ok();
        let mut ctrl = Self {
            manager,
            active: None,
            active_spec: String::new(),
            warning: None,
        };
        ctrl.rebind(spec);
        ctrl
    }

    /// Unregisters the previous hotkey (if any) and binds `spec`.
    pub fn rebind(&mut self, spec: &str) {
        if self.active_spec == spec && self.active.is_some() {
            return;
        }
        if let (Some(mgr), Some(prev)) = (&self.manager, self.active.take()) {
            let _ = mgr.unregister(prev);
        }
        spec.clone_into(&mut self.active_spec);
        self.warning = None;

        let Some(mgr) = &self.manager else {
            self.warning = Some(format!(
                "Hotkey {spec} could not initialize manager. Use tray menu to open BULL."
            ));
            return;
        };

        let Some(hotkey) = parse_hotkey(spec) else {
            self.warning = Some(format!(
                "Invalid hotkey '{spec}' in config.toml. Using tray menu."
            ));
            return;
        };

        match mgr.register(hotkey) {
            Ok(()) => {
                self.active = Some(hotkey);
            }
            Err(err) => {
                tracing::warn!("hotkey {spec} registration failed: {err}");
                self.warning = Some(format!(
                    "Hotkey {spec} is in use. Change it in config.toml."
                ));
            }
        }
    }

    /// Returns `true` if `ev` is a press of the currently registered hotkey.
    #[must_use]
    pub fn matches_press(&self, ev: GlobalHotKeyEvent) -> bool {
        ev.state == HotKeyState::Pressed && self.active.is_some_and(|hk| hk.id() == ev.id)
    }
}

/// Parses strings like `"Alt+Space"`, `"Ctrl+Shift+K"`, `"Super+Space"`.
#[must_use]
pub fn parse_hotkey(spec: &str) -> Option<HotKey> {
    let mut mods = Modifiers::empty();
    let mut code: Option<Code> = None;

    for raw_part in spec.split('+') {
        let part = raw_part.trim().to_ascii_lowercase();
        match part.as_str() {
            "alt" => mods |= Modifiers::ALT,
            "ctrl" | "control" => mods |= Modifiers::CONTROL,
            "shift" => mods |= Modifiers::SHIFT,
            "win" | "super" | "meta" => mods |= Modifiers::SUPER,
            "space" => code = Some(Code::Space),
            "tab" => code = Some(Code::Tab),
            "enter" | "return" => code = Some(Code::Enter),
            "slash" | "/" => code = Some(Code::Slash),
            "semicolon" | ";" => code = Some(Code::Semicolon),
            s if s.len() == 1 => {
                code = single_char_code(s.as_bytes()[0]);
            }
            _ => return None,
        }
    }

    code.map(|c| {
        let m = if mods.is_empty() { None } else { Some(mods) };
        HotKey::new(m, c)
    })
}

const fn single_char_code(b: u8) -> Option<Code> {
    match b {
        b'a' => Some(Code::KeyA),
        b'b' => Some(Code::KeyB),
        b'c' => Some(Code::KeyC),
        b'd' => Some(Code::KeyD),
        b'e' => Some(Code::KeyE),
        b'f' => Some(Code::KeyF),
        b'g' => Some(Code::KeyG),
        b'h' => Some(Code::KeyH),
        b'i' => Some(Code::KeyI),
        b'j' => Some(Code::KeyJ),
        b'k' => Some(Code::KeyK),
        b'l' => Some(Code::KeyL),
        b'm' => Some(Code::KeyM),
        b'n' => Some(Code::KeyN),
        b'o' => Some(Code::KeyO),
        b'p' => Some(Code::KeyP),
        b'q' => Some(Code::KeyQ),
        b'r' => Some(Code::KeyR),
        b's' => Some(Code::KeyS),
        b't' => Some(Code::KeyT),
        b'u' => Some(Code::KeyU),
        b'v' => Some(Code::KeyV),
        b'w' => Some(Code::KeyW),
        b'x' => Some(Code::KeyX),
        b'y' => Some(Code::KeyY),
        b'z' => Some(Code::KeyZ),
        b'0' => Some(Code::Digit0),
        b'1' => Some(Code::Digit1),
        b'2' => Some(Code::Digit2),
        b'3' => Some(Code::Digit3),
        b'4' => Some(Code::Digit4),
        b'5' => Some(Code::Digit5),
        b'6' => Some(Code::Digit6),
        b'7' => Some(Code::Digit7),
        b'8' => Some(Code::Digit8),
        b'9' => Some(Code::Digit9),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_hotkey_variants() {
        assert!(parse_hotkey("Alt+Space").is_some());
        assert!(parse_hotkey("Ctrl+K").is_some());
        assert!(parse_hotkey("Ctrl+Shift+P").is_some());
        assert!(parse_hotkey("UnknownKey").is_none());
    }
}
