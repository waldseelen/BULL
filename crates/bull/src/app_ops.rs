use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use bull_core::config::{PanelPosition, ReducedMotion, ThemeMode};
use bull_core::engines::build_engine_url;
use bull_core::item::{InternalCommand, Item, Target};
use bull_core::query::classify;
use bull_core::rank::{SourceWeights, rank};
use egui::{Vec2, ViewportCommand};

use crate::actions::{ActionChord, ResolvedAction, resolve_action};
use crate::app::{BullApp, WakeSignal};
use crate::config_watch::ConfigReloadEvent;
use crate::focus::RowFocusAction;
use crate::history::save_history_atomic;
use crate::index::{IndexEvent, IndexManager};
use crate::input::{InputCursor, KeyCommand, KeyNavState, handle_keys};
use crate::results::{ResultRow, RowKind, SearchStatus, merge_results};
use crate::theme::Theme;
use crate::tray::{TrayAction, TrayController};
use crate::ui::list::is_text_file_row;

impl BullApp {
    pub(crate) fn compute_window_height(&self) -> f32 {
        let row_h = f32::from(u16::try_from(self.rows.len()).unwrap_or(0)) * 40.0;
        let recent_h = if self.query.trim().is_empty() && !self.rows.is_empty() {
            24.0
        } else {
            0.0
        };
        let list_pad = if self.rows.is_empty() { 0.0 } else { 10.0 };
        let footer_h = if self.rows.is_empty() { 0.0 } else { 29.0 };
        44.0 + recent_h + row_h + list_pad + footer_h + 24.0
    }

    pub(crate) fn position_on_active_monitor(&mut self, ctx: &egui::Context) {
        let ppp = ctx.pixels_per_point().max(0.5);
        if let Ok(mon) = bull_win::display::monitor_under_cursor() {
            let mon_w = f32::from(u16::try_from(mon.width.max(320)).unwrap_or(1920)) / ppp;
            let mon_h = f32::from(u16::try_from(mon.height.max(240)).unwrap_or(1080)) / ppp;
            let mon_left = f32::from(i16::try_from(mon.left).unwrap_or(0)) / ppp;
            let mon_top = f32::from(i16::try_from(mon.top).unwrap_or(0)) / ppp;
            let panel_w = 460.0_f32.min(mon_w * 0.9);
            let total_h = self.compute_window_height();
            let x = mon_left + (mon_w - panel_w) * 0.5;
            let y = match self.config.position {
                PanelPosition::Top => mon_top + 12.0,
                PanelPosition::Center => mon_top + (mon_h * 0.22).max(12.0),
                PanelPosition::Bottom => (mon_top + mon_h - total_h - 12.0).max(mon_top + 12.0),
            };
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(x, y)));
            self.last_window_height = total_h;
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(panel_w, total_h)));
        }
    }

    pub(crate) fn resize_window_discrete(&mut self, ctx: &egui::Context, width: f32) {
        let total_h = self.compute_window_height();
        if (total_h - self.last_window_height).abs() > 0.5 {
            if self.config.position == PanelPosition::Bottom {
                self.position_on_active_monitor(ctx);
            } else {
                self.last_window_height = total_h;
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(width, total_h)));
            }
        }
    }

    pub(crate) fn handle_keyboard(&mut self, ctx: &egui::Context, now_secs: f64) {
        let selected_has_text_actions = self
            .focus
            .active_row(self.config.auto_select_first)
            .and_then(|idx| self.rows.get(idx))
            .is_some_and(is_text_file_row);
        let query_len = self.query.chars().count();
        let cursor = if query_len == 0 {
            InputCursor::Empty
        } else {
            let at_end = egui::TextEdit::load_state(ctx, egui::Id::new("bull_search_input"))
                .and_then(|s| s.cursor.char_range())
                .is_none_or(|r| r.primary.index >= query_len && r.secondary.index >= query_len);
            if at_end {
                InputCursor::AtEnd
            } else {
                InputCursor::Middle
            }
        };
        let cmd = handle_keys(
            ctx,
            &mut self.focus,
            KeyNavState {
                cursor,
                row_count: self.rows.len(),
                engine_count: self.config.resolved_engines.len(),
                auto_select_first: self.config.auto_select_first,
                selected_row_has_text_actions: selected_has_text_actions,
            },
        );
        match cmd {
            Some(KeyCommand::ActivateEngine(idx)) => self.activate_engine(idx, ctx, now_secs),
            Some(KeyCommand::FocusInput) => self.request_input_focus = true,
            Some(KeyCommand::ClearQuery) => {
                self.query.clear();
                self.catalog.set_query("");
                self.rebuild_rows();
            }
            Some(KeyCommand::Hide) => self.hide_now(ctx, now_secs),
            Some(KeyCommand::RowAction(chord)) => {
                if let Some(idx) = self.focus.active_row(self.config.auto_select_first)
                    && let Some(row) = self.rows.get(idx).cloned()
                {
                    let effective_chord = if chord == ActionChord::Primary {
                        match self.focus.row_action() {
                            RowFocusAction::Primary => ActionChord::Primary,
                            RowFocusAction::CopyContent => ActionChord::CopyContent,
                            RowFocusAction::RevealFolder => ActionChord::RevealInExplorer,
                        }
                    } else {
                        chord
                    };
                    let resolved = resolve_action(&row, effective_chord);
                    self.execute_resolved(resolved, ctx, now_secs);
                } else if (self.intents.has_primary_intent()
                    || self.intents.folded == "/t"
                    || self.intents.folded.starts_with("/t "))
                    && let Some(row) = self.rows.first().cloned()
                {
                    let resolved = resolve_action(&row, chord);
                    self.execute_resolved(resolved, ctx, now_secs);
                } else if !self.query.trim().is_empty()
                    && let Some(engine) = self.config.default_engine()
                {
                    let url = build_engine_url(engine, &self.query);
                    self.execute_resolved(ResolvedAction::OpenUrl(url), ctx, now_secs);
                }
            }
            None => {}
        }
    }

    pub(crate) fn rebuild_rows(&mut self) {
        let span = tracing::info_span!("query_to_paint");
        let _enter = span.enter();
        let now = unix_now();
        self.intents = classify(
            &self.query,
            self.config.sources.calculator.enabled,
            &self.config.shutdown_prefix,
            &|p| std::path::Path::new(p).exists(),
        );

        let trimmed = self.query.trim();
        if trimmed.is_empty() {
            self.search_status = SearchStatus::Empty;
            let recent_ids = self.frecency.top_ids(now, 6);
            let mut rows = Vec::new();
            if let Some(err) = &self.config_error {
                rows.push(ResultRow {
                    title: err.clone(),
                    subtitle: "Fix config.toml to apply changes".to_owned(),
                    action_hint: "Open",
                    is_running: false,
                    monospace: true,
                    is_danger: true,
                    kind: RowKind::ConfigError,
                });
            }
            for id in recent_ids {
                if let Some(item) = self.catalog.get(id) {
                    let running_hwnd = lookup_running_hwnd(&item);
                    let is_running = running_hwnd.is_some();
                    rows.push(ResultRow {
                        title: item.title.clone(),
                        subtitle: item.subtitle.clone(),
                        action_hint: if is_running { "Switch" } else { "Open" },
                        is_running,
                        monospace: false,
                        is_danger: false,
                        kind: RowKind::Catalog { item, running_hwnd },
                    });
                }
            }
            self.rows = rows;
            self.focus.clamp_list(self.rows.len());
            return;
        }

        let candidates = self.catalog.top_candidates(200);
        let weights = SourceWeights::from_priorities(
            self.config.sources.apps.priority,
            self.config.sources.files.priority,
        );
        let ranked = rank(
            &candidates,
            &self.intents.folded,
            now,
            &self.frecency,
            &weights,
        );

        self.rows = merge_results(
            &self.intents,
            &ranked,
            &lookup_running_hwnd,
            &self.config,
            self.config_error.as_deref(),
        );

        self.search_status = if self.catalog.is_running() {
            SearchStatus::Matching
        } else if self.rows.is_empty() {
            SearchStatus::NoMatch
        } else {
            SearchStatus::Ready {
                total: self.catalog.matched_count(),
            }
        };
        self.focus.clamp_list(self.rows.len());
    }

    pub(crate) fn execute_resolved(
        &mut self,
        action: ResolvedAction,
        ctx: &egui::Context,
        now_secs: f64,
    ) {
        let now = unix_now();
        let outcome: Result<(), String> = match action {
            ResolvedAction::SwitchWindow { item_id, hwnd } => {
                bull_win::windows::switch_to_window(hwnd)
                    .map(|()| self.record_launch(item_id, now))
                    .map_err(|e| e.to_string())
            }
            ResolvedAction::LaunchTarget {
                item_id,
                target,
                as_admin,
            } => {
                let res = bull_win::launch::open_target(&target, as_admin);
                if let Err(err) = res {
                    if let Some(id) = item_id
                        && matches!(target, Target::File(_) | Target::Folder(_))
                    {
                        self.catalog.remove(id);
                    }
                    Err(err.to_string())
                } else {
                    if let Some(id) = item_id {
                        self.record_launch(id, now);
                    }
                    Ok(())
                }
            }
            ResolvedAction::OpenUrl(url) => {
                bull_win::launch::open_url(&url).map_err(|e| e.to_string())
            }
            ResolvedAction::RevealPath(path) => {
                bull_win::launch::reveal_in_explorer(&path).map_err(|e| e.to_string())
            }
            ResolvedAction::CopyText(text) => arboard::Clipboard::new()
                .and_then(|mut cb| cb.set_text(text))
                .map_err(|e| e.to_string()),
            ResolvedAction::CopyFileContent(path) => copy_file_content(&path),
            ResolvedAction::Internal(cmd) => {
                self.run_internal_command(cmd, ctx);
                Ok(())
            }
            ResolvedAction::Shutdown(sd) => {
                bull_win::launch::run_shutdown(sd).map_err(|e| e.to_string())
            }
            ResolvedAction::OpenConfig => {
                let target = Target::File(self.config_handle.path.clone());
                bull_win::launch::open_target(&target, false).map_err(|e| e.to_string())
            }
            ResolvedAction::None => return,
        };

        match outcome {
            Ok(()) => self.hide_now(ctx, now_secs),
            Err(msg) => {
                self.action_error = Some((msg, Instant::now()));
            }
        }
    }

    pub(crate) fn activate_engine(
        &mut self,
        engine_idx: usize,
        ctx: &egui::Context,
        now_secs: f64,
    ) {
        if let Some(engine) = self.config.resolved_engines.get(engine_idx) {
            let url = build_engine_url(engine, &self.query);
            self.execute_resolved(ResolvedAction::OpenUrl(url), ctx, now_secs);
        }
    }

    pub(crate) fn run_internal_command(&mut self, cmd: InternalCommand, ctx: &egui::Context) {
        match cmd {
            InternalCommand::Settings => {
                let target = Target::File(self.config_handle.path.clone());
                let _ = bull_win::launch::open_target(&target, false);
            }
            InternalCommand::Reindex => self.trigger_reindex(ctx),
            InternalCommand::ToggleTheme => {
                if let Ok(is_light) = bull_win::system::toggle_system_theme() {
                    self.config.theme = if is_light {
                        ThemeMode::Light
                    } else {
                        ThemeMode::Dark
                    };
                    let reduced = resolve_reduced_motion(self.config.reduced_motion);
                    self.theme = Theme::from_config(self.config.theme, self.config.accent, reduced);
                    self.theme.apply_to_egui(ctx);
                }
            }
            InternalCommand::Quit => {
                self.flush_history();
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    pub(crate) fn trigger_reindex(&mut self, ctx: &egui::Context) {
        self.catalog.clear();
        let ctx_c = ctx.clone();
        let vis = Arc::clone(&self.visible_shared);
        let repaint: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            if vis.load(std::sync::atomic::Ordering::Relaxed) {
                ctx_c.request_repaint();
            }
        });
        self.indexer = IndexManager::start(&self.config, self.catalog.injector(), &repaint);
    }

    pub(crate) fn record_launch(&mut self, id: bull_core::item::ItemId, now: i64) {
        self.frecency.record(id, now);
        self.history_dirty_since = Some(Instant::now());
    }

    pub(crate) fn flush_history(&mut self) {
        if self.history_dirty_since.take().is_some() {
            self.frecency.prune(unix_now());
            let _ = save_history_atomic(&self.history_path, &self.frecency);
        }
    }

    pub(crate) fn poll_background_events(&mut self, ctx: &egui::Context, now_secs: f64) {
        let mut tray_actions = Vec::new();
        while let Ok(sig) = self.wake_rx.try_recv() {
            match sig {
                WakeSignal::ShowFromSecondInstance => self.show_now(ctx, now_secs),
                WakeSignal::Hotkey(ev) => {
                    if self.hotkey.matches_press(ev) {
                        self.toggle_visibility(ctx, now_secs);
                    }
                }
                WakeSignal::TrayMenu(ev) => {
                    if let Some(act) = self.tray.map_menu_event(&ev) {
                        tray_actions.push(act);
                    }
                }
                WakeSignal::TrayIcon(ev) => {
                    if let Some(act) = TrayController::map_icon_event(&ev) {
                        tray_actions.push(act);
                    }
                }
            }
        }

        for action in tray_actions {
            match action {
                TrayAction::Show => self.toggle_visibility(ctx, now_secs),
                TrayAction::Reindex => self.trigger_reindex(ctx),
                TrayAction::OpenConfig => {
                    let target = Target::File(self.config_handle.path.clone());
                    let _ = bull_win::launch::open_target(&target, false);
                }
                TrayAction::ToggleStartup(enabled) => {
                    self.config.launch_at_startup = enabled;
                    if let Ok(exe) = std::env::current_exe() {
                        let _ = bull_win::autostart::sync_autostart(enabled, &exe);
                    }
                }
                TrayAction::Quit => {
                    self.flush_history();
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }

        while let Ok(ev) = self.config_handle.rx.try_recv() {
            match ev {
                ConfigReloadEvent::Updated(new_cfg) => {
                    self.config = *new_cfg;
                    self.config_error = None;
                    let reduced = resolve_reduced_motion(self.config.reduced_motion);
                    self.theme = Theme::from_config(self.config.theme, self.config.accent, reduced);
                    self.theme.apply_to_egui(ctx);
                    ctx.set_zoom_factor(self.config.ui_scale);
                    self.position_on_active_monitor(ctx);
                    self.hotkey.rebind(&self.config.hotkey);
                    if let Some(ref w) = self.hotkey.warning {
                        self.tray.set_tooltip(w);
                    } else {
                        self.tray.set_tooltip("BULL — Alt+Space to search");
                    }
                    self.trigger_reindex(ctx);
                }
                ConfigReloadEvent::Error(msg) => {
                    self.config_error = Some(msg);
                    self.rebuild_rows();
                }
            }
        }

        let mut need_reindex = false;
        while let Ok(ev) = self.indexer.rx.try_recv() {
            match ev {
                IndexEvent::AppsReady => self.rebuild_rows(),
                IndexEvent::FilesReady { count, capped } => {
                    if capped {
                        self.tray
                            .set_tooltip(&format!("BULL — file index capped at {count}"));
                    }
                    self.rebuild_rows();
                }
                IndexEvent::RootReappeared => need_reindex = true,
            }
        }
        if need_reindex {
            self.trigger_reindex(ctx);
        }

        if self
            .history_dirty_since
            .is_some_and(|t| t.elapsed().as_secs() >= 2)
        {
            self.flush_history();
        }
    }
}

pub(crate) fn resolve_reduced_motion(pref: ReducedMotion) -> bool {
    match pref {
        ReducedMotion::On => true,
        ReducedMotion::Off => false,
        ReducedMotion::System => !bull_win::system::animations_enabled(),
    }
}

fn lookup_running_hwnd(item: &Item) -> Option<isize> {
    if let Target::App {
        aumid, exe_path, ..
    } = &item.target
    {
        bull_win::windows::find_running_window(aumid.as_deref(), exe_path.as_deref())
            .map(|w| w.hwnd)
    } else {
        None
    }
}

fn copy_file_content(path: &std::path::Path) -> Result<(), String> {
    const MAX_COPY_BYTES: u64 = 2 * 1024 * 1024;
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_COPY_BYTES {
        return Err("File is larger than 2 MB".to_owned());
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("Not valid UTF-8 text: {e}"))?;
    arboard::Clipboard::new()
        .and_then(|mut cb| cb.set_text(text))
        .map_err(|e| e.to_string())
}

fn unix_now() -> i64 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    i64::try_from(secs).unwrap_or(i64::MAX)
}
