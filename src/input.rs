use super::*;
use native::*;
use state::{App, Focus};
impl App {
    pub fn key(&mut self, key: u32, m: u32) -> bool {
        if key == 18 {
            self.alt = true;
            self.draw();
            return true;
        }
        let Some(&(_, name)) = self.shortcuts.iter().find(|x| x.0 == (m, key)) else {
            return false;
        };
        if name == "dock_open" && !matches!(self.focus, Focus::Dock(_)) {
            return false;
        }
        if matches!(name, "first" | "last") && !matches!(self.focus, Focus::Row(_)) {
            return false;
        }
        if matches!(name, "left" | "right")
            && self.focus == Focus::Input
            && !self.q.is_empty()
            && (self.changed.elapsed().as_millis() < 200
                || selected(self.edit)
                    != (self.q.encode_utf16().count(), self.q.encode_utf16().count()))
        {
            return false;
        }
        self.key_action(name);
        true
    }
    fn complete(&mut self, dir: i32) {
        if let Some((raw, list, i)) = &self.cycle {
            let next = (*i as i32 + dir).rem_euclid(list.len() as i32) as usize;
            self.preview(raw.clone(), list.clone(), next);
            return;
        }
        let list = self.results.completions.clone();
        if list.is_empty() {
            return;
        }
        let index = if dir > 0 { 0 } else { list.len() - 1 };
        self.preview(self.q.clone(), list, index)
    }
    fn preview(&mut self, raw: String, list: Vec<String>, i: usize) {
        let p = &list[i];
        let name = p.rsplit('\\').next().unwrap_or(p);
        let parent = raw
            .rsplit_once(['\\', '/'])
            .map_or(String::from("cd "), |(p, _)| format!("{p}\\"));
        let s = format!("{parent}{name}{}", if list.len() == 1 { "\\" } else { "" });
        self.set_query(&s);
        self.cycle = Some((raw, list, i))
    }
    pub fn engine(&mut self, i: usize) {
        if let Some(e) = self.dock.get(i) {
            let url = search_url(e, &self.q);
            self.last = i;
            match effects::launch(self.w, &url, "open") {
                Ok(()) => self.hide(false),
                Err(e) => self.flash(&e),
            }
        }
    }
    pub fn key_action(&mut self, name: &str) {
        let pending = !self.fresh && self.visible && !matches!(self.focus, Focus::Dock(_));
        if pending
            && matches!(self.focus, Focus::Row(_))
            && matches!(
                name,
                "activate" | "new" | "copy" | "elevate" | "reveal" | "actions"
            )
        {
            return;
        }
        if pending
            && (matches!(
                name,
                "activate"
                    | "down"
                    | "up"
                    | "down_alt"
                    | "up_alt"
                    | "new"
                    | "copy"
                    | "elevate"
                    | "reveal"
                    | "actions"
            ) || self.q.starts_with("cd ") && matches!(name, "next" | "previous"))
        {
            if self.deferred.len() < 16 {
                self.deferred.push_back(name.to_owned())
            }
            return;
        }
        let len = self.results.rows.len();
        let row = if let Focus::Row(i) = self.focus {
            Some(i)
        } else {
            None
        };
        let dock = if let Focus::Dock(i) = self.focus {
            Some(i)
        } else {
            None
        };
        match name {
            "dismiss" => {
                if dock.is_some() {
                    self.focus = Focus::Input
                } else if let Some((raw, _, _)) = self.cycle.take() {
                    self.set_query(&raw)
                } else if self.q.is_empty() {
                    self.hide(true)
                } else {
                    self.set_query("")
                }
            }
            "settings" => self.open_settings(),
            "next" | "previous" | "left" | "right" => {
                let dir = if matches!(name, "next" | "right") {
                    1
                } else {
                    -1
                };
                if self.q.starts_with("cd ") && matches!(name, "next" | "previous") {
                    self.complete(dir);
                    return;
                }
                if let Some(r) = row.and_then(|i| self.results.rows.get(i))
                    && matches!(name, "left" | "right")
                    && matches!(r.kind, Kind::File | Kind::Path)
                    && effects::is_text(&r.target)
                {
                    self.inline = (self.inline as i32 + dir).rem_euclid(3) as usize
                } else {
                    let next = if name == "next" && dock.is_none() && self.c.web.remember {
                        Some(self.last)
                    } else {
                        dock_step(dock, dir, self.dock.len())
                    };
                    self.focus = next.map_or(Focus::Input, Focus::Dock)
                }
            }
            "up" | "up_alt" | "down" | "down_alt" | "first" | "last" => {
                if len == 0 {
                    return;
                }
                self.inline = 0;
                self.focus = match name {
                    "first" => Focus::Row(0),
                    "last" => Focus::Row(len - 1),
                    "up" | "up_alt" => match row {
                        Some(0) if !self.c.auto_select_first => Focus::Input,
                        Some(i) => Focus::Row((i + len - 1) % len),
                        None => Focus::Row(len - 1),
                    },
                    _ => Focus::Row(row.map_or(0, |i| (i + 1) % len)),
                }
            }
            s if s.starts_with("engine") => self.engine(s[6..].parse::<usize>().unwrap() - 1),
            "activate" | "dock_open" if dock.is_some() => self.engine(dock.unwrap()),
            _ => {
                if name == "activate"
                    && row.is_none()
                    && let Some((_, list, i)) = &self.cycle
                {
                    let path = list[*i].clone();
                    self.perform(Row::new(Kind::Folder, &path, &path), 0, name);
                    return;
                }
                if !self.fresh {
                    return;
                }
                let idx = row.or_else(|| {
                    self.results.primary.then(|| {
                        self.results
                            .rows
                            .iter()
                            .position(|r| r.kind != Kind::Error)
                            .unwrap_or(0)
                    })
                });
                if let Some(i) = idx
                    && let Some(r) = self.results.rows.get(i).cloned()
                {
                    let run = self.running.get(i).copied().unwrap_or(0);
                    if name == "actions" {
                        self.quick(r, run);
                        return;
                    }
                    let act = if name == "activate" {
                        ["activate", "content", "reveal"][self.inline]
                    } else {
                        name
                    };
                    self.perform(r, run, act)
                } else if name == "activate" && !self.q.trim().is_empty() && !self.results.scoped {
                    self.perform(fallback(&self.q, &self.c), 0, "activate")
                }
            }
        }
        self.draw()
    }
    fn quick(&mut self, r: Row, run: usize) {
        if matches!(
            r.kind,
            Kind::Shutdown | Kind::Error | Kind::Calc | Kind::Command
        ) {
            return;
        }
        let mut list = vec![("Open", "activate"), ("Copy path or URL", "copy")];
        if matches!(r.kind, Kind::File | Kind::Folder | Kind::App | Kind::Path) {
            list.push(("Open containing folder", "reveal"));
            list.push(("Open in terminal", "terminal"));
            if r.kind == Kind::File {
                list.push(("Open with…", "openas"))
            }
            if effects::is_text(&r.target) {
                list.push(("Copy content", "content"))
            }
        }
        if !r.target.contains('\n') {
            list.push((
                if self.c.pins.contains(&r.target) {
                    "Unpin"
                } else {
                    "Pin"
                },
                "pin",
            ));
            list.push(("Create alias…", "alias"))
        }
        let i = pop(
            self.w,
            &list.iter().map(|x| x.0.to_owned()).collect::<Vec<_>>(),
            usize::MAX,
        );
        if i == 0 {
            return;
        }
        match list[i - 1].1 {
            "pin" => {
                let mut n = (*self.c).clone();
                if let Some(i) = n.pins.iter().position(|p| p == &r.target) {
                    n.pins.remove(i);
                } else {
                    n.pins.push(r.target)
                }
                if let Err(e) = self.apply(n, true) {
                    self.flash(&e)
                }
            }
            "alias" => {
                self.open_settings();
                self.settings.as_mut().unwrap().new_entry(64, &r.target)
            }
            act => self.perform(r, run, act),
        }
    }
    pub fn perform(&mut self, r: Row, run: usize, act: &str) {
        let result = match r.kind {
            Kind::Error => {
                if r.target == "config" {
                    self.config_file();
                    return;
                } else {
                    Err("Target not found".to_owned())
                }
            }
            Kind::Shutdown => {
                if act != "activate" {
                    return;
                }
                effects::power(self.w, &r.target, &self.c)
            }
            Kind::Command => match r.target.as_str() {
                "settings" => {
                    self.open_settings();
                    return;
                }
                "reindex" => {
                    self.reindex();
                    Ok(())
                }
                "quit" => {
                    unsafe { PostQuitMessage(0) }
                    return;
                }
                "theme" => store::unchanged(&self.c)
                    .and_then(|_| store::toggle())
                    .and_then(|light| {
                        let mut c = (*self.c).clone();
                        if c.theme != "system" {
                            c.theme = if light { "light" } else { "dark" }.into()
                        }
                        self.apply(c, true)
                    }),
                _ => return,
            },
            Kind::Calc => effects::clipboard(self.w, &r.target),
            _ => effects::execute(self.w, &r, act, run, &self.c),
        };
        if let Err(e) = result {
            if matches!(r.kind, Kind::File | Kind::Folder)
                && !std::path::Path::new(&r.target).exists()
            {
                self.workers
                    .db
                    .write()
                    .unwrap()
                    .files
                    .retain(|f| f.path != r.target);
                self.request()
            }
            self.flash(&e);
            return;
        }
        if matches!(r.kind, Kind::File | Kind::Folder | Kind::App)
            && matches!(act, "activate" | "new" | "elevate")
        {
            Arc::make_mut(&mut self.h).record(&r.id(), &self.q, now(), &self.c);
            unsafe {
                SetTimer(self.w, 4, 1200, None);
            }
        }
        self.hide(false)
    }
    pub fn config_file(&self) {
        if let Err(e) = effects::launch(
            self.w,
            &store::file("config.toml").to_string_lossy(),
            "open",
        ) {
            error(self.w, &e)
        }
    }
}
