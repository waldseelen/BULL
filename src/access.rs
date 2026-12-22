use super::*;
use native::child;
use windows_sys::Win32::UI::{
    Controls::*,
    Shell::{DefSubclassProc, SetWindowSubclass},
};
// Transparent native controls supply Windows accessibility roles. The parent owns hit testing and pixels.
unsafe extern "system" fn transparent(
    w: HWND,
    msg: u32,
    a: usize,
    b: isize,
    _id: usize,
    _data: usize,
) -> isize {
    if msg == WM_NCHITTEST {
        return HTTRANSPARENT as isize;
    }
    unsafe { DefSubclassProc(w, msg, a, b) }
}
pub struct Access {
    list: HWND,
    buttons: Vec<HWND>,
    tip: HWND,
    labels: Vec<Vec<u16>>,
    prev: Vec<String>,
    geometry: (i32, i32, i32, i32, usize),
}
#[derive(Clone, Copy)]
pub struct AccessLayout {
    pub scale: f32,
    pub rows_y: f32,
    pub rows_h: f32,
    pub dock_y: f32,
    pub first: usize,
    pub selected: Option<usize>,
}

impl Access {
    pub fn new(w: HWND) -> Self {
        unsafe {
            let list = child(
                w,
                "LISTBOX",
                "Results",
                102,
                LBS_NOINTEGRALHEIGHT as u32,
                [0, 0, 1, 1],
            );
            SetWindowSubclass(list, Some(transparent), 1, 0);
            let tip = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                wide("tooltips_class32").as_ptr(),
                null(),
                WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX | TTS_NOANIMATE,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                w,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            Self {
                list,
                buttons: vec![],
                tip,
                labels: vec![],
                prev: vec![],
                geometry: (0, 0, 0, 0, 0),
            }
        }
    }
    pub fn rows(&mut self, r: &Results, running: &[usize]) {
        let labels = r
            .rows
            .iter()
            .enumerate()
            .map(|(i, row)| {
                format!(
                    "{}, {}{}{}",
                    row.title,
                    row.kind.label(),
                    if running.get(i).is_some_and(|x| *x != 0) {
                        ", running"
                    } else {
                        ""
                    },
                    if matches!(row.kind, Kind::File | Kind::Path) && effects::is_text(&row.target)
                    {
                        ", Left or Right for Copy text and Show folder"
                    } else {
                        ""
                    }
                )
            })
            .collect::<Vec<_>>();
        if labels == self.prev {
            return;
        }
        unsafe {
            SendMessageW(self.list, LB_RESETCONTENT, 0, 0);
            for s in &labels {
                SendMessageW(self.list, LB_ADDSTRING, 0, wide(s).as_ptr() as isize);
            }
        }
        self.prev = labels
    }
    pub fn engines(&mut self, w: HWND, dock: &[Engine], c: &Config) {
        unsafe {
            for i in 0..self.buttons.len() {
                let mut spec = TTTOOLINFOW {
                    cbSize: size_of::<TTTOOLINFOW>() as u32,
                    hwnd: w,
                    uId: i + 1,
                    ..Default::default()
                };
                SendMessageW(
                    self.tip,
                    TTM_DELTOOLW,
                    0,
                    (&mut spec as *mut TTTOOLINFOW) as isize,
                );
                DestroyWindow(self.buttons[i]);
            }
            self.buttons.clear();
            self.labels.clear();
            self.geometry = (0, 0, 0, 0, 0);
            for (i, e) in dock.iter().enumerate() {
                let key = binding(&c.bindings, &format!("engine{}", i + 1));
                let label = if key.is_empty() {
                    e.label.clone()
                } else {
                    format!("{} ({key})", e.label)
                };
                self.labels.push(wide(&label));
                let b = child(w, "BUTTON", &label, 200 + i, 0, [0, 0, 1, 1]);
                SetWindowSubclass(b, Some(transparent), 1, 0);
                self.buttons.push(b);
                let mut spec = TTTOOLINFOW {
                    cbSize: size_of::<TTTOOLINFOW>() as u32,
                    hwnd: w,
                    uFlags: TTF_SUBCLASS,
                    uId: i + 1,
                    lpszText: self.labels[i].as_mut_ptr(),
                    ..Default::default()
                };
                SendMessageW(
                    self.tip,
                    TTM_ADDTOOLW,
                    0,
                    (&mut spec as *mut TTTOOLINFOW) as isize,
                );
            }
        }
    }
    pub fn layout(&mut self, w: HWND, l: AccessLayout) {
        let AccessLayout {
            scale,
            rows_y,
            rows_h,
            dock_y,
            first,
            selected,
        } = l;
        unsafe {
            SendMessageW(self.list, LB_SETCURSEL, selected.unwrap_or(usize::MAX), 0);
            let px = |n: f32| (n * scale).round() as i32;
            let geometry = (px(WIDTH), px(rows_y), px(rows_h), px(dock_y), first);
            if geometry == self.geometry {
                return;
            }
            self.geometry = geometry;
            let count = self.buttons.len().min(10);
            let left = dock_left(count);
            MoveWindow(self.list, 0, px(rows_y), px(WIDTH), px(rows_h.max(0.)), 0);
            for (i, b) in self.buttons.iter().enumerate() {
                let active = (first..first + count).contains(&i);
                let mut spec = TTTOOLINFOW {
                    cbSize: size_of::<TTTOOLINFOW>() as u32,
                    hwnd: w,
                    uId: i + 1,
                    ..Default::default()
                };
                if active {
                    let x = px(left + (i - first) as f32 * DOCK_SLOT);
                    let y = px(dock_y + 3.);
                    spec.rect = RECT {
                        left: x,
                        top: y,
                        right: x + px(DOCK_SLOT),
                        bottom: y + px(60.),
                    };
                    MoveWindow(*b, x, y, px(DOCK_SLOT), px(60.), 0);
                }
                ShowWindow(*b, if active { SW_SHOWNA } else { SW_HIDE });
                SendMessageW(
                    self.tip,
                    TTM_NEWTOOLRECTW,
                    0,
                    (&mut spec as *mut TTTOOLINFOW) as isize,
                );
            }
        }
    }
}
