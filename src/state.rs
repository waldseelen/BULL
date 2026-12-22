use super::*;
use native::*;
use std::collections::HashSet;
use worker::Reply;
#[derive(Clone, Copy, PartialEq)]
pub enum Focus {
    Input,
    Row(usize),
    Dock(usize),
}
#[derive(Clone, Copy, Debug)]
pub struct DragState {
    pub start_sx: i32,
    pub start_sy: i32,
    pub start_wx: i32,
    pub start_anchor_y: i32,
    pub current_wx: i32,
    pub current_anchor_y: i32,
    pub moved: bool,
}
pub struct App {
    pub w: HWND,
    pub edit: HWND,
    pub settings: Option<settings::Settings>,
    pub access: access::Access,
    pub canvas: graphics::Canvas,
    pub workers: worker::Workers,
    pub c: Arc<Config>,
    pub h: Arc<History>,
    pub dock: Vec<Engine>,
    pub last: usize,
    pub focus: Focus,
    pub inline: usize,
    pub prior: HWND,
    pub visible: bool,
    pub shown: Instant,
    pub hidden: Option<Instant>,
    pub changed: Instant,
    pub id: u64,
    pub fresh: bool,
    pub results: Results,
    pub running: Vec<usize>,
    pub q: String,
    pub cycle: Option<(String, Vec<String>, usize)>,
    pub config_error: String,
    pub notice: String,
    pub diagnostics: String,
    pub conflict: bool,
    pub cap: bool,
    pub light: bool,
    pub glass: glass::Backdrop,
    pub alt: bool,
    pub scale: f32,
    pub placement: Placement,
    pub drag: Option<DragState>,
    pub pending: HashSet<String>,
    pub apps: usize,
    pub deferred: std::collections::VecDeque<String>,
    pub shortcuts: Vec<((u32, u32), &'static str)>,
}
impl App {
    pub fn new(w: HWND) -> windows::core::Result<Self> {
        let mut config_error = String::new();
        let c = Arc::new(store::load().unwrap_or_else(|e| {
            config_error = e;
            std::fs::read_to_string(store::file("last-good.toml"))
                .ok()
                .and_then(|s| Config::parse(&s).ok())
                .unwrap_or_default()
        }));
        let mut h: History = std::fs::read_to_string(store::file("usage.toml"))
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default();
        h.prune(now(), &c);
        if config_error.is_empty() {
            store::backup(&c)
        }
        child(w, "STATIC", "Search", 100, 0, [0, 0, 1, 1]);
        let edit = child(w, "EDIT", "", 101, ES_AUTOHSCROLL as u32, [0, 0, 1, 1]);
        let workers = worker::Workers::new(w);
        let _ = workers.refresh.send(worker::Signal::Refresh(c.clone()));
        let mut a = Self {
            w,
            edit,
            settings: None,
            access: access::Access::new(w),
            canvas: graphics::Canvas::new()?,
            workers,
            c,
            h: Arc::new(h),
            dock: vec![],
            last: 0,
            focus: Focus::Input,
            inline: 0,
            prior: null_mut(),
            visible: false,
            shown: Instant::now(),
            hidden: None,
            changed: Instant::now(),
            id: 0,
            fresh: false,
            results: Results::default(),
            running: vec![],
            q: String::new(),
            cycle: None,
            config_error,
            notice: String::new(),
            diagnostics: "Indexing…".into(),
            conflict: false,
            cap: false,
            light: false,
            glass: glass::Backdrop::default(),
            alt: false,
            scale: 1.,
            placement: Placement::default(),
            drag: None,
            pending: HashSet::new(),
            apps: 0,
            deferred: Default::default(),
            shortcuts: vec![],
        };
        a.conflict = !bind(w, &a.c.hotkey);
        a.tray(NIM_ADD);
        if let Err(e) = store::startup(a.c.launch_at_startup) {
            a.config_error = e
        }
        a.assets();
        Ok(a)
    }
    pub fn assets(&mut self) {
        self.shortcuts = ACTIONS
            .iter()
            .filter_map(|(key, _)| chord(binding(&self.c.bindings, key)).map(|v| (v, *key)))
            .collect();
        let last = self.dock.get(self.last).map(|e| e.id.clone());
        self.dock = self.c.dock();
        self.access.engines(self.w, &self.dock, &self.c);
        self.last = self
            .dock
            .iter()
            .position(|e| Some(&e.id) == last.as_ref())
            .unwrap_or(0);
        self.light = self.c.theme == "light"
            || self.c.theme == "system" && store::setting("AppsUseLightTheme");
        self.canvas.images.clear();
        for (id, path) in self
            .dock
            .iter()
            .map(|e| (e.id.as_str(), e.icon.as_str()))
            .chain([("bull", "")])
        {
            if let Some(icon) = graphics::svg(id, path, self.light) {
                self.canvas.images.insert(id.into(), icon);
            }
        }
    }
    pub fn tray(&self, action: u32) {
        let tip = if self.conflict {
            format!("BULL — {} conflict. Use tray Settings.", self.c.hotkey)
        } else if self.cap {
            "BULL — File index limit reached".into()
        } else {
            format!("BULL — {} to search", self.c.hotkey)
        };
        tray(self.w, action, &tip)
    }
    pub fn flash(&mut self, msg: &str) {
        self.notice = msg.to_owned();
        unsafe {
            SetTimer(self.w, 3, 3000, None);
        }
        self.draw()
    }
    pub fn show(&mut self) {
        unsafe {
            KillTimer(self.w, 2);
        }
        let reopening = !self.visible;
        if reopening {
            self.prior = unsafe { GetForegroundWindow() };
            if !self
                .hidden
                .is_some_and(|h| restore(h.elapsed().as_millis(), self.c.retain_seconds as u32))
            {
                set(self.edit, "");
                self.q.clear();
                self.results = Results::default();
                self.running.clear()
            }
            self.visible = true;
            self.shown = Instant::now();
            self.notice.clear();
            self.cycle = None;
            self.focus = Focus::Input;
            self.inline = 0;
            self.alt = false;
            self.draw();
        }
        unsafe {
            ShowWindow(self.w, SW_SHOW);
            SetForegroundWindow(self.w);
            SetFocus(self.edit);
        }
        if reopening {
            select(self.edit, 0, -1);
        }
        self.request();
        self.draw()
    }
    pub fn hide(&mut self, back: bool) {
        if !self.visible {
            return;
        }
        self.drag = None;
        self.visible = false;
        self.deferred.clear();
        self.hidden = Some(Instant::now());
        if private(&self.q, &self.c)
            || self
                .results
                .rows
                .iter()
                .any(|r| private(&r.target, &self.c))
        {
            self.hidden = None;
            set(self.edit, "");
            self.q.clear()
        }
        unsafe {
            KillTimer(self.w, 2);
            KillTimer(self.w, 3);
            self.glass.hide();
            ShowWindow(self.w, SW_HIDE);
            if back && IsWindow(self.prior) != 0 {
                SetForegroundWindow(self.prior);
            }
        }
    }
    pub fn set_query(&mut self, q: &str) {
        set(self.edit, q);
        select(self.edit, q.encode_utf16().count(), -1);
        self.input()
    }
    pub fn input(&mut self) {
        let s = title(self.edit);
        if s != self.q {
            self.q = s;
            self.deferred.clear();
            self.cycle = None;
            self.changed = Instant::now();
            self.focus = Focus::Input;
            self.inline = 0;
            self.notice.clear();
            self.request();
            unsafe {
                SetTimer(self.w, 5, 16, None);
            }
        }
    }
    pub fn request(&mut self) {
        if !self.visible {
            return;
        }
        self.id += 1;
        self.fresh = false;
        let _ =
            self.workers
                .requests
                .send((self.id, self.q.clone(), self.c.clone(), self.h.clone()));
    }
    pub fn responses(&mut self) {
        let mut repaint = false;
        while let Ok(e) = self.workers.events.try_recv() {
            match e {
                Reply::Apps(n) => {
                    self.apps = n;
                    self.request()
                }
                Reply::Index(msg, cap) => {
                    self.cap = cap;
                    self.diagnostics = format!("{} apps · {msg}", self.apps);
                    if let Some(s) = self.settings.as_mut() {
                        s.diagnostics = self.diagnostics.clone()
                    }
                    self.tray(NIM_MODIFY);
                    self.request()
                }
                Reply::Config => {
                    match store::load() {
                        Ok(c) => {
                            if *self.c != c {
                                if self.settings.as_ref().is_some_and(|s| s.dirty) {
                                    self.config_error =
                                        "Config changed externally. Cancel the edit and reload."
                                            .into()
                                } else if let Err(e) = self.apply(c, false) {
                                    self.config_error = e
                                }
                            } else {
                                self.config_error.clear()
                            }
                        }
                        Err(e) => self.config_error = e,
                    }
                    self.request()
                }
                Reply::Failed(msg) => self.flash(&msg),
                Reply::Icon(k, v) => {
                    self.pending.remove(&k);
                    if !v.is_empty() {
                        if self.canvas.images.len() > 180 {
                            self.canvas
                                .images
                                .retain(|k, _| k == "bull" || self.dock.iter().any(|e| e.id == *k))
                        }
                        self.canvas.images.insert(k, v);
                        repaint = true;
                    }
                }
                Reply::Results(id, mut r, mut running) => {
                    if id != self.id || !self.visible {
                        continue;
                    }
                    let old = if let Focus::Row(i) = self.focus {
                        self.results.rows.get(i).map(Row::id)
                    } else {
                        None
                    };
                    if !self.config_error.is_empty() && route(&self.q, &self.c).is_none() {
                        r.rows.insert(
                            0,
                            Row::new(Kind::Error, "Configuration error", "config")
                                .info(&self.config_error),
                        );
                        running.insert(0, 0)
                    }
                    if !matches!(self.focus, Focus::Dock(_)) {
                        let old_selected = old.is_some();
                        let pick = old
                            .and_then(|id| r.rows.iter().position(|a| a.id() == id))
                            .or_else(|| {
                                self.c
                                    .auto_select_first
                                    .then_some(0)
                                    .filter(|_| !r.rows.is_empty())
                            });
                        if old_selected && pick.is_none() {
                            self.deferred.clear()
                        }
                        self.focus = pick.map_or(Focus::Input, Focus::Row)
                    }
                    for row in &r.rows {
                        if matches!(row.kind, Kind::App | Kind::File | Kind::Folder)
                            && !self.canvas.images.contains_key(&row.target)
                            && self.pending.insert(row.target.clone())
                        {
                            let _ = self.workers.icons.send(row.target.clone());
                        }
                    }
                    self.access.rows(&r, &running);
                    self.results = r;
                    self.running = running;
                    self.fresh = true;
                    repaint = true;
                    unsafe {
                        KillTimer(self.w, 5);
                    }
                    while self.fresh
                        && self.visible
                        && let Some(action) = self.deferred.pop_front()
                    {
                        self.key_action(&action)
                    }
                }
            }
        }
        if repaint {
            self.draw()
        }
    }
    pub fn flush(&mut self) {
        Arc::make_mut(&mut self.h).prune(now(), &self.c);
        if let Ok(s) = toml::to_string(&*self.h)
            && store::atomic(&store::file("usage.toml"), &s).is_err()
        {
            store::log("History save failed")
        }
    }
    pub fn reindex(&self) {
        let _ = self
            .workers
            .refresh
            .send(worker::Signal::Refresh(self.c.clone()));
    }
}
