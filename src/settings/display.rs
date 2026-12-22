use super::*;

impl Settings {
    pub fn sync_theme(&mut self, c: &Config) {
        unsafe {
            let st = &mut *self.state_ptr;
            let p = Palette::from_config(c);
            st.appearance.sync_from(c);
            if p.light == st.palette.light && p.accent == st.palette.accent {
                return;
            }
            st.rebuild_brushes(p);
            apply_dwm(self.w, p.light);
            InvalidateRect(self.w, null(), 1);
            for b in &self.buttons {
                InvalidateRect(*b, null(), 1);
            }
            InvalidateRect(self.nav, null(), 1);
            InvalidateRect(self.rows, null(), 1);
        }
    }

    pub fn appearance_state(&self) -> AppearanceState {
        unsafe { (*self.state_ptr).appearance.clone() }
    }

    pub fn on_appearance(&self) -> bool {
        unsafe { (*self.state_ptr).on_appearance }
    }

    pub fn has_appearance_focus(&self) -> bool {
        unsafe { (*self.state_ptr).on_appearance && (*self.state_ptr).appearance.focus.is_some() }
    }

    pub fn clear_appearance_focus(&self) {
        unsafe {
            let st = &mut *self.state_ptr;
            if st.appearance.focus.take().is_some() {
                InvalidateRect(self.w, &st.app_layout.area, 0);
            }
        }
    }

    pub fn enter_appearance_focus(&self, from_end: bool) {
        unsafe {
            let st = &mut *self.state_ptr;
            st.appearance.focus = Some(if from_end {
                appearance::AppFocus::Reset
            } else {
                appearance::AppFocus::Scale
            });
            SetFocus(self.w);
            InvalidateRect(self.w, &st.app_layout.area, 0);
        }
    }

    pub fn appearance_key(&self, key: u32, shift: bool) -> KeyOutcome {
        unsafe {
            let st = &mut *self.state_ptr;
            st.appearance.handle_key(key, shift)
        }
    }

    pub fn invalidate_appearance(&self) {
        unsafe {
            let st = &*self.state_ptr;
            InvalidateRect(self.w, &st.app_layout.area, 0);
        }
    }

    pub fn nav_hwnd(&self) -> HWND {
        self.nav
    }

    pub fn reindex_hwnd(&self) -> HWND {
        self.buttons[7]
    }

    pub(super) fn display(&mut self, field: Option<Field>) {
        self.field = field;
        self.dirty = false;
        let on_app = unsafe { (*self.state_ptr).on_appearance };
        let f = self.field.as_ref();
        let name = f.map_or("", |f| f.key.as_str());
        let is_bool = f.is_some_and(|x| x.is_bool);
        let size = f.map_or(0, |f| f.values.len());
        unsafe {
            let st = &mut *self.state_ptr;
            st.detail_bool = if !on_app && is_bool {
                Some(matches!(
                    f.and_then(|x| x.values.first()).map(String::as_str),
                    Some("true" | "on" | "1")
                ))
            } else {
                None
            };
            let show_std = if on_app { SW_HIDE } else { SW_SHOW };
            ShowWindow(self.rows, show_std);
            ShowWindow(self.head, show_std);
            ShowWindow(self.hint, show_std);
        }
        set(self.head, f.map_or("No matching settings", |f| &f.label));
        let mut h = f.map_or("", |f| &f.help).to_owned();
        if f.is_some_and(|x| x.group == "Folders & Index") {
            h.push('\n');
            h.push_str(&self.diagnostics);
        }
        set(self.hint, &h);
        set(self.status, "");
        for i in 0..5 {
            unsafe {
                let show_ctl = !on_app && i < size && !(is_bool && i == 0);
                ShowWindow(self.labels[i], if show_ctl { SW_SHOW } else { SW_HIDE });
                ShowWindow(self.edits[i], if show_ctl { SW_SHOW } else { SW_HIDE });
                if i < size {
                    set(
                        self.labels[i],
                        match size {
                            5 => ["ID", "Label", "Home URL", "Search URL", "Icon path"][i],
                            2 => ["Shortcut", "Target"][i],
                            _ => "Value",
                        },
                    );
                    set(self.edits[i], &f.unwrap().values[i]);
                }
            }
        }
        let options = f.map_or("", |x| x.help.as_str());
        unsafe {
            SendMessageW(self.choice, CB_RESETCONTENT, 0, 0);
            if !on_app && size == 1 && !is_bool && options.contains('|') {
                for (i, option) in options.split('|').map(str::trim).enumerate() {
                    SendMessageW(self.choice, CB_ADDSTRING, 0, wide(option).as_ptr() as isize);
                    if option == title(self.edits[0]) {
                        SendMessageW(self.choice, CB_SETCURSEL, i, 0);
                    }
                }
                ShowWindow(self.edits[0], SW_HIDE);
                ShowWindow(self.choice, SW_SHOW);
                set(self.hint, setting_hint(name));
            } else {
                ShowWindow(self.choice, SW_HIDE);
            }
        }
        for (i, b) in self.buttons.iter().enumerate() {
            let visible = if on_app {
                matches!(i, 7 | 8)
            } else {
                match i {
                    0 => !is_bool,
                    1 => {
                        !name.starts_with("Alias:")
                            && !(name.starts_with("Engine:")
                                && !engines().iter().any(|e| name == format!("Engine:{}", e.id)))
                    }
                    2 => {
                        size >= 2
                            && !name.ends_with(':')
                            && !engines().iter().any(|e| name == format!("Engine:{}", e.id))
                    }
                    4 | 5 => f.is_none_or(|f| f.group == "Shortcuts"),
                    6 => f.is_some_and(|f| f.group == "Web & Dock" || f.group == "Shortcuts"),
                    3 => name == "hotkey" || name.starts_with("key:"),
                    9 | 10 => f.is_some_and(|x| x.group == "Privacy"),
                    11 => name == "sources.files.roots",
                    13 | 14 => name.starts_with("Engine:") && name != "Engine:",
                    _ => true,
                }
            };
            unsafe {
                ShowWindow(*b, if visible { SW_SHOW } else { SW_HIDE });
            }
        }
        unsafe {
            InvalidateRect(self.w, null(), 1);
        }
    }
}

impl Settings {
    pub fn restore_selection(&self) {
        if let Some(f) = &self.field {
            if let Some(i) = self.list.iter().position(|x| x.key == f.key) {
                item(self.rows, i);
            }
            if let Some(i) = PAGES.iter().position(|p| *p == f.group) {
                item(self.nav, i);
            }
        }
    }
}
