use super::*;
use crate::fields::*;
use native::*;

mod appearance;
mod controls;
mod display;
mod preview;
mod theme;
pub use theme::accent_hex;
mod wnd;

pub use appearance::{AppearanceState, KeyOutcome, Layout as AppLayout};
use theme::*;
pub use wnd::{APP_PREVIEW, APP_RESET, BOOL_TOGGLE, WndState};

pub const PAGES: &[&str] = &[
    "General",
    "Behavior",
    "Search",
    "Folders & Index",
    "Shortcuts",
    "Web & Dock",
    "Keybindings",
    "Appearance",
    "Privacy",
];

pub const BTN_LABELS: &[&str] = &[
    "Save",
    "Reset",
    "Delete",
    "Record",
    "+ Alias",
    "+ Keyword",
    "+ Engine",
    "Reindex",
    "Open config",
    "Clear recent",
    "Reset learning",
    "Browse…",
    "Reset section",
    "Move up",
    "Move down",
];

const LBS_OWNERDRAWFIXED: u32 = 0x0010;
const BS_OWNERDRAW: u32 = 0x0000_000B;

const LBS: u32 =
    WS_TABSTOP | LBS_NOTIFY as u32 | LBS_NOINTEGRALHEIGHT as u32 | LBS_OWNERDRAWFIXED | WS_VSCROLL;

fn item(w: HWND, i: usize) {
    unsafe {
        SendMessageW(w, LB_SETCURSEL, i, 0);
    }
}
fn current(w: HWND) -> usize {
    unsafe { SendMessageW(w, LB_GETCURSEL, 0, 0) as usize }
}
fn push(w: HWND, s: &str) {
    unsafe {
        SendMessageW(w, LB_ADDSTRING, 0, wide(s).as_ptr() as isize);
    }
}

pub struct Settings {
    pub w: HWND,
    pub filter: HWND,
    pub choice: HWND,
    nav: HWND,
    rows: HWND,
    head: HWND,
    hint: HWND,
    status: HWND,
    labels: Vec<HWND>,
    pub edits: Vec<HWND>,
    buttons: Vec<HWND>,
    font: HFONT,
    small: HFONT,
    bold: HFONT,
    big: HFONT,
    list: Vec<Field>,
    pub field: Option<Field>,
    pub recording: bool,
    pub dirty: bool,
    pub diagnostics: String,
    state_ptr: *mut WndState,
}

impl Settings {
    pub fn new() -> Self {
        unsafe {
            let name = class("Bull.Settings.2");
            let (area, scale) = bounds(GetDesktopWindow());
            let style = WS_CLIPCHILDREN | WS_OVERLAPPED | WS_CAPTION | WS_MINIMIZEBOX | WS_SYSMENU;
            let (cw, ch) = (960, 602);
            let k = scale
                .min((area.bottom - area.top - 72) as f32 / ch as f32)
                .min((area.right - area.left - 48) as f32 / cw as f32);
            let u = |v: i32| (v as f32 * k) as i32;
            let mut wr = RECT {
                left: 0,
                top: 0,
                right: u(cw),
                bottom: u(ch),
            };
            AdjustWindowRectEx(&mut wr, style, 0, WS_EX_CONTROLPARENT);
            let (ww, wh) = (wr.right - wr.left, wr.bottom - wr.top);
            let w = CreateWindowExW(
                WS_EX_CONTROLPARENT,
                name.as_ptr(),
                wide("BULL Settings").as_ptr(),
                style,
                (area.left + area.right - ww) / 2,
                (area.top + area.bottom - wh) / 2,
                ww,
                wh,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            let font = make_font(u(14), 400);
            let small = make_font(u(12), 400);
            let bold = make_font(u(14), 600);
            let big = make_font(u(20), 600);
            let palette = Palette::from_config(&Config::default());
            apply_dwm(w, palette.light);

            let add = |cls: &str, s: &str, id, style, pos: [i32; 4]| {
                let x = child(w, cls, s, id, style, pos.map(u));
                let f = match id {
                    10 | 13 => big,
                    16 | 17 => small,
                    _ => font,
                };
                SendMessageW(x, WM_SETFONT, f as usize, 1);
                x
            };
            add("STATIC", "BULL", 10, 0, [22, 16, 150, 32]);
            let filter = add(
                "EDIT",
                "",
                11,
                WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                [212, 18, 274, 30],
            );
            SendMessageW(
                filter,
                0x1501,
                1,
                wide("Search settings  (Ctrl+F)").as_ptr() as isize,
            );
            let nav = add("LISTBOX", "", 12, LBS, [0, 60, 196, 360]);
            SendMessageW(nav, LB_SETITEMHEIGHT, 0, u(36) as isize);
            for p in PAGES {
                push(nav, p);
            }
            item(nav, 0);
            let rows = add("LISTBOX", "", 14, LBS, [218, 66, 262, 382]);
            SendMessageW(rows, LB_SETITEMHEIGHT, 0, u(46) as isize);
            let head = add("STATIC", "General", 13, 0, [522, 78, 380, 32]);
            let choice = add(
                "COMBOBOX",
                "",
                15,
                WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
                [522, 126, 368, 260],
            );
            let mut labels = vec![];
            let mut edits = vec![];
            for i in 0..5 {
                let y = 118 + i * 54;
                labels.push(add("STATIC", "", 30 + i as usize, 0, [522, y, 368, 20]));
                edits.push(add(
                    "EDIT",
                    "",
                    40 + i as usize,
                    WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32,
                    [522, y + 21, 368, 28],
                ));
            }
            let hint = add("STATIC", "", 16, 0, [522, 392, 368, 52]);
            let mut buttons = vec![];
            for (i, &(text, x, y, width)) in [
                ("Save", 506, 468, 80),
                ("Reset", 594, 468, 80),
                ("Delete", 682, 468, 80),
                ("Record", 770, 468, 120),
                ("+ Alias", 212, 468, 84),
                ("+ Keyword", 302, 468, 96),
                ("+ Engine", 404, 468, 84),
                ("Reindex", 16, 468, 164),
                ("Open config", 16, 510, 164),
                ("Clear recent", 506, 510, 134),
                ("Reset learning", 648, 510, 140),
                ("Browse…", 770, 468, 120),
                ("Reset section", 212, 510, 148),
                ("Move up", 506, 510, 116),
                ("Move down", 630, 510, 116),
            ]
            .iter()
            .enumerate()
            {
                buttons.push(add(
                    "BUTTON",
                    text,
                    60 + i,
                    WS_TABSTOP | BS_OWNERDRAW,
                    [x, y, width, 34],
                ));
            }
            let status = add("STATIC", "", 17, 0, [212, 570, 696, 22]);
            let st = Box::new(WndState {
                old_proc: 0,
                k,
                palette,
                bg_brush: CreateSolidBrush(palette.bg),
                sidebar_brush: CreateSolidBrush(palette.sidebar),
                card_brush: CreateSolidBrush(palette.card),
                input_brush: CreateSolidBrush(palette.input_bg),
                font,
                small,
                bold,
                list: vec![],
                appearance: AppearanceState::default(),
                on_appearance: false,
                detail_bool: None,
                detail_switch: RECT {
                    left: u(522),
                    top: u(126),
                    right: u(568),
                    bottom: u(152),
                },
                detail_card: RECT {
                    left: u(502),
                    top: u(60),
                    right: u(914),
                    bottom: u(456),
                },
                app_layout: AppLayout {
                    area: RECT {
                        left: u(212),
                        top: u(56),
                        right: u(860),
                        bottom: u(566),
                    },
                    k,
                },
                sidebar_w: u(196),
            });
            let state_ptr = Box::into_raw(st);
            SetWindowLongPtrW(w, GWLP_USERDATA, state_ptr as isize);
            let old = SetWindowLongPtrW(
                w,
                GWLP_WNDPROC,
                wnd::settings_proc as *const () as usize as isize,
            );
            (*state_ptr).old_proc = old;
            Self {
                w,
                nav,
                rows,
                head,
                hint,
                status,
                labels,
                edits,
                buttons,
                filter,
                choice,
                font,
                small,
                bold,
                big,
                list: vec![],
                field: None,
                recording: false,
                dirty: false,
                diagnostics: String::new(),
                state_ptr,
            }
        }
    }

    pub fn open(&mut self, c: &Config) {
        unsafe {
            ShowWindow(self.w, SW_RESTORE);
            SetForegroundWindow(self.w);
            if !self.dirty {
                self.refresh(c);
            }
            SetFocus(if self.on_appearance() {
                self.nav
            } else {
                self.rows
            });
        }
    }

    pub fn refresh(&mut self, c: &Config) {
        let page = *PAGES.get(current(self.nav)).unwrap_or(&"General");
        let query = fold(&title(self.filter));
        let old = self.field.as_ref().map(|f| f.key.clone());
        self.list = fields(c)
            .into_iter()
            .filter(|f| {
                if query.is_empty() {
                    f.group == page
                } else {
                    fold(&format!("{} {} {}", f.group, f.label, f.key)).contains(&query)
                }
            })
            .collect();
        unsafe {
            let st = &mut *self.state_ptr;
            st.list = self.list.clone();
            st.on_appearance = query.is_empty() && page == "Appearance";
            if !st.on_appearance {
                st.appearance.focus = None;
            }
            st.appearance.sync_from(c);
            let p = Palette::from_config(c);
            if p.light != st.palette.light || p.accent != st.palette.accent {
                st.rebuild_brushes(p);
                apply_dwm(self.w, p.light);
            }
            SendMessageW(self.rows, LB_RESETCONTENT, 0, 0);
            for f in &self.list {
                push(self.rows, &f.label);
            }
        }
        item(
            self.rows,
            self.list
                .iter()
                .position(|f| Some(&f.key) == old.as_ref())
                .unwrap_or(0),
        );
        self.pick();
    }

    pub fn pick(&mut self) {
        let f = self.list.get(current(self.rows)).cloned();
        self.display(f);
    }

    pub fn new_entry(&mut self, id: usize, target: &str) {
        unsafe {
            (*self.state_ptr).on_appearance = false;
        }
        self.display(Some(match id {
            64 => shortcut("Alias", "", target),
            65 => shortcut("Keyword", "", ""),
            _ => engine(&Engine::default()),
        }));
        unsafe {
            SetFocus(self.edits[0]);
        }
    }

    pub fn info(&self, s: &str) {
        set(self.status, s);
    }
}

impl Drop for Settings {
    fn drop(&mut self) {
        unsafe {
            if !self.state_ptr.is_null() {
                let st = Box::from_raw(self.state_ptr);
                if st.old_proc != 0 {
                    SetWindowLongPtrW(self.w, GWLP_WNDPROC, st.old_proc);
                }
                SetWindowLongPtrW(self.w, GWLP_USERDATA, 0);
                for b in [st.bg_brush, st.sidebar_brush, st.card_brush, st.input_brush] {
                    if !b.is_null() {
                        DeleteObject(b);
                    }
                }
            }
            DestroyWindow(self.w);
            for f in [self.font, self.small, self.bold, self.big] {
                DeleteObject(f);
            }
        }
    }
}
