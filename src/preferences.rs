use super::*;
use native::*;
use state::App;

impl App {
    pub fn open_settings(&mut self) {
        self.hide(false);
        let s = self.settings.get_or_insert_with(settings::Settings::new);
        s.diagnostics = self.diagnostics.clone();
        s.sync_theme(&self.c);
        s.open(&self.c);
    }
    pub fn end_capture(&mut self) {
        if let Some(s) = &mut self.settings
            && s.recording
        {
            s.recording = false;
            win_space::remove();
            self.conflict = !bind(self.w, &self.c.hotkey);
            s.info("");
            self.tray(NIM_MODIFY);
        }
    }
    pub fn setting_key(&mut self, key: u32, m: u32) -> bool {
        let Some(s) = &self.settings else {
            return false;
        };
        if s.recording {
            if key == 27 && m == 0 {
                self.end_capture();
                return true;
            }
            if let Some(code) = describe(m, key) {
                if s.field.as_ref().is_some_and(|f| f.key == "hotkey")
                    && m == 0
                    && !(112..=135).contains(&key)
                {
                    s.info("Use a modifier or a function key.");
                    return true;
                }
                set(s.edits[0], &code);
                self.end_capture();
                self.setting_message(60, 0);
            }
            return true;
        }
        let focus = unsafe { GetFocus() };
        match (m, key) {
            (2, 38 | 40)
                if !s.on_appearance()
                    && s.field
                        .as_ref()
                        .is_some_and(|f| f.key.starts_with("Engine:") && f.key != "Engine:") =>
            {
                self.setting_message(if key == 38 { 73 } else { 74 }, 0);
            }
            (2, 70) => unsafe {
                s.clear_appearance_focus();
                SetFocus(s.filter);
                select(s.filter, 0, -1);
            },
            (2, 83) => {
                if s.on_appearance() {
                    self.setting_message(settings::APP_PREVIEW, 1)
                } else {
                    self.setting_message(60, 0)
                }
            }
            (0, 27) => {
                if s.dirty {
                    self.settings.as_mut().unwrap().pick()
                } else {
                    self.setting_message(0, 0)
                }
            }
            (0, 9) if s.on_appearance() && focus == s.nav_hwnd() => s.enter_appearance_focus(false),
            (4, 9) if s.on_appearance() && focus == s.reindex_hwnd() => {
                s.enter_appearance_focus(true)
            }
            _ if s.has_appearance_focus() && focus == s.w => {
                use settings::KeyOutcome::*;
                let outcome = s.appearance_key(key, m & 4 != 0);
                s.invalidate_appearance();
                match outcome {
                    Unhandled => return false,
                    Redraw => (),
                    Preview => self.setting_message(settings::APP_PREVIEW, 1),
                    Reset => self.setting_message(settings::APP_RESET, 0),
                    ExitNext => unsafe {
                        SetFocus(s.reindex_hwnd());
                    },
                    ExitPrev => unsafe {
                        SetFocus(s.nav_hwnd());
                    },
                }
            }
            (0, 32 | 13)
                if unsafe { GetDlgCtrlID(focus) } == 14
                    && s.field.as_ref().is_some_and(|f| f.is_bool) =>
            {
                self.setting_message(settings::BOOL_TOGGLE, 0)
            }
            (0, 13) => unsafe {
                if s.edits.contains(&focus) {
                    self.setting_message(60, 0);
                } else if GetDlgCtrlID(focus) == 14 {
                    if IsWindowVisible(s.choice) != 0 {
                        SetFocus(s.choice);
                        return true;
                    }
                    SetFocus(s.edits[0]);
                    select(s.edits[0], 0, -1);
                } else if focus == s.filter {
                    SetFocus(GetDlgItem(s.w, 14));
                } else {
                    return false;
                }
            },
            _ => return false,
        }
        true
    }

    fn save_field(&mut self, id: usize) -> bool {
        let s = self.settings.as_ref().unwrap();
        s.info("Saving…");
        match s.edit(&self.c, id).and_then(|c| self.apply(c, true)) {
            Ok(()) => {
                let s = self.settings.as_mut().unwrap();
                s.dirty = false;
                s.info("Saved ✓");
                true
            }
            Err(e) => {
                self.settings.as_ref().unwrap().info(&e);
                false
            }
        }
    }

    pub fn setting_message(&mut self, a: usize, b: isize) {
        let id = a & 65535;
        let code = (a >> 16) as u32;
        if id == 0 || matches!(id,11..=15|64..=66) || (id == 40 && code == EN_KILLFOCUS) {
            self.end_capture();
        }
        let Some(s) = self.settings.as_mut() else {
            return;
        };
        let leaving = id == 0
            || (id == 11 && code == EN_CHANGE)
            || (matches!(id, 12 | 14) && code == LBN_SELCHANGE)
            || (matches!(id, 64..=66 | 68) && code == 0);
        let autosave = leaving && s.dirty;
        if autosave && !self.save_field(60) {
            let s = self.settings.as_ref().unwrap();
            if id != 0 || !ask(s.w, "Could not save. Discard unsaved changes?") {
                s.restore_selection();
                return;
            }
        }
        let s = self.settings.as_mut().unwrap();
        match id {
            0 => {
                s.dirty = false;
                unsafe {
                    ShowWindow(s.w, SW_HIDE);
                }
                if let Ok(c) = store::load()
                    && *self.c != c
                    && let Err(e) = self.apply(c, false)
                {
                    self.flash(&e);
                }
            }
            11 if code == EN_CHANGE => s.refresh(&self.c),
            12 if code == LBN_SELCHANGE => {
                set(s.filter, "");
                s.refresh(&self.c);
            }
            14 if code == LBN_SELCHANGE => {
                s.pick();
                if autosave {
                    s.refresh(&self.c);
                }
            }
            15 if code == CBN_SELCHANGE => {
                set(s.edits[0], &title(s.choice));
                self.setting_message(60, 0);
            }
            40..=44 if code == EN_CHANGE => {
                s.dirty = s
                    .field
                    .as_ref()
                    .is_some_and(|f| f.values.iter().zip(&s.edits).any(|(a, e)| *a != title(*e)));
                if s.dirty {
                    s.info("Changes save when you leave this form");
                }
                if id == 43 && s.field.as_ref().is_some_and(|f| f.values.len() == 5) {
                    s.info(&title(s.edits[3]).replace("{q}", "example%20query"));
                }
            }
            60..=62 | 72..=74 if code == 0 => {
                if id == 62 && !ask(s.w, "Remove this shortcut or custom override?") {
                    return;
                }
                if id == 72 && !ask(s.w, "Restore this section’s preferences?") {
                    return;
                }
                if self.save_field(id) {
                    let s = self.settings.as_mut().unwrap();
                    s.refresh(&self.c);
                    s.info("Saved ✓");
                }
            }
            63 if code == 0 => {
                unbind(self.w);
                s.recording = true;
                if !isolated()
                    && s.field.as_ref().is_some_and(|f| f.key == "hotkey")
                    && !win_space::install(s.w, win_space::RECORD)
                {
                    s.info("Win+Space capture unavailable. Type it manually.");
                    return;
                }
                unsafe {
                    SetFocus(s.edits[0]);
                }
                s.info("Press a shortcut · Esc to cancel");
            }
            64..=66 if code == 0 => s.new_entry(id, ""),
            67 if code == 0 => {
                s.info("Reindex requested");
                self.reindex();
            }
            68 if code == 0 => self.config_file(),
            69 | 70 if code == 0 => {
                if ask(
                    s.w,
                    if id == 69 {
                        "Clear recent usage?"
                    } else {
                        "Reset learned rankings?"
                    },
                ) {
                    Arc::make_mut(&mut self.h).clear(id == 70);
                    self.flush();
                }
            }
            71 if code == 0 => {
                if let Some(p) = effects::browse(s.w) {
                    let current = title(s.edits[0]);
                    set(
                        s.edits[0],
                        &if current.is_empty() {
                            p
                        } else {
                            format!("{current}; {p}")
                        },
                    );
                    self.setting_message(60, 0);
                }
            }
            settings::BOOL_TOGGLE => {
                let Some(key) = s
                    .field
                    .as_ref()
                    .filter(|f| f.is_bool)
                    .map(|f| f.key.clone())
                else {
                    return;
                };
                s.info("Saving…");
                let result = s
                    .toggle_bool(&self.c, &key)
                    .and_then(|c| self.apply(c, true));
                let s = self.settings.as_mut().unwrap();
                match result {
                    Ok(()) => {
                        s.refresh(&self.c);
                        s.info("Saved ✓");
                    }
                    Err(e) => s.info(&e),
                }
            }
            settings::APP_PREVIEW if b == 0 => {
                s.sync_theme(&self.c);
                s.invalidate_appearance();
            }
            settings::APP_PREVIEW | settings::APP_RESET => {
                let st = s.appearance_state();
                s.info("Saving…");
                let result = st.apply_to(&self.c).and_then(|next| {
                    let theme_changed = next.theme != self.c.theme;
                    if *self.c == next {
                        return store::unchanged(&self.c);
                    }
                    store::unchanged(&self.c)?;
                    store::save(&next)?;
                    self.c = Arc::new(next);
                    if theme_changed {
                        self.assets();
                    }
                    if self.visible {
                        self.draw();
                    }
                    Ok(())
                });
                let s = self.settings.as_mut().unwrap();
                s.sync_theme(&self.c);
                match result {
                    Ok(()) => s.info("Saved ✓"),
                    Err(e) => {
                        s.info(&e);
                        s.invalidate_appearance();
                    }
                }
            }
            _ => (),
        }
        if autosave
            && id != 0
            && let Some(s) = &self.settings
        {
            s.info("Saved ✓");
        }
    }

    pub fn apply(&mut self, c: Config, save: bool) -> Result<(), String> {
        c.validate()?;
        if save {
            store::unchanged(&self.c)?;
        }
        let rebind = self.c.hotkey != c.hotkey;
        if rebind {
            unbind(self.w);
            if !bind(self.w, &c.hotkey) {
                self.conflict = !bind(self.w, &self.c.hotkey);
                return Err("Shortcut already in use".into());
            }
        }
        let boot = self.c.launch_at_startup != c.launch_at_startup;
        let commit = || -> Result<(), String> {
            if boot {
                store::startup(c.launch_at_startup)?;
            }
            if save {
                store::save(&c)?;
            }
            Ok(())
        };
        if let Err(e) = commit() {
            if rebind {
                unbind(self.w);
                self.conflict = !bind(self.w, &self.c.hotkey);
            }
            if boot {
                let _ = store::startup(self.c.launch_at_startup);
            }
            return Err(e);
        }
        let scan = self.c.sources != c.sources;
        let privacy = self.c.private != c.private;
        if !save {
            store::backup(&c);
            if let Some(s) = &mut self.settings {
                s.sync_theme(&c);
            }
        }
        self.c = Arc::new(c);
        if rebind {
            self.conflict = false;
        }
        self.config_error.clear();
        if privacy {
            self.flush();
        }
        if scan {
            self.reindex();
        }
        self.assets();
        self.tray(NIM_MODIFY);
        self.request();
        self.draw();
        Ok(())
    }
}
