use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::Receiver;
use std::time::Instant;

use bull_core::catalog::Catalog;
use bull_core::config::Config;
use bull_core::frecency::FrecencyStore;
use bull_core::query::{QueryIntents, classify};
use bull_win::instance::SingleInstance;
use egui::{CornerRadius, Stroke, ViewportCommand};
use global_hotkey::GlobalHotKeyEvent;
use tray_icon::TrayIconEvent;
use tray_icon::menu::MenuEvent;

use crate::actions::{ActionChord, resolve_action};
use crate::app_ops::resolve_reduced_motion;
use crate::config_watch::{ConfigHandle, default_config_path, load_and_watch};
use crate::focus::FocusZone;
use crate::fonts::install_fonts;
use crate::history::{default_history_path, load_history};
use crate::hotkey::HotkeyController;
use crate::icons::IconCache;
use crate::index::IndexManager;
use crate::results::{ResultRow, SearchStatus};
use crate::theme::Theme;
use crate::tray::TrayController;
use crate::ui::bar::{BarParams, render_bar};
use crate::ui::footer::render_footer;
use crate::ui::list::render_list;
use crate::visibility::{Visibility, VisibilityFrame};

/// Background wakeup signal sent from blocking OS event threads (hotkey, tray, 2nd instance).
#[derive(Debug, Clone)]
pub enum WakeSignal {
    ShowFromSecondInstance,
    Hotkey(GlobalHotKeyEvent),
    TrayMenu(MenuEvent),
    TrayIcon(TrayIconEvent),
}

/// Top-level `eframe` application owning all state machines and subsystems.
pub struct BullApp {
    pub(crate) config: Config,
    pub(crate) config_error: Option<String>,
    pub(crate) config_handle: ConfigHandle,
    pub(crate) theme: Theme,
    pub(crate) visibility: Visibility,
    pub(crate) focus: FocusZone,
    pub(crate) search_status: SearchStatus,
    pub(crate) query: String,
    pub(crate) intents: QueryIntents,
    pub(crate) rows: Vec<ResultRow>,
    pub(crate) catalog: Catalog,
    pub(crate) indexer: IndexManager,
    pub(crate) icons: IconCache,
    pub(crate) frecency: FrecencyStore,
    pub(crate) history_path: PathBuf,
    pub(crate) history_dirty_since: Option<Instant>,
    pub(crate) hotkey: HotkeyController,
    pub(crate) tray: TrayController,
    pub(crate) wake_rx: Receiver<WakeSignal>,
    pub(crate) hwnd: Arc<AtomicIsize>,
    pub(crate) visible_shared: Arc<AtomicBool>,
    _instance: SingleInstance,
    last_hidden_at: Option<Instant>,
    last_shown_at: Option<Instant>,
    pub(crate) request_input_focus: bool,
    select_all_on_focus: bool,
    pub(crate) last_window_height: f32,
    last_show_trigger: Option<Instant>,
    tool_style_applied: bool,
    pub(crate) action_error: Option<(String, Instant)>,
}

impl BullApp {
    /// Initializes BULL, spawns background indexers, registers hotkey & tray, and starts hidden.
    #[must_use]
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        instance: SingleInstance,
        wake_rx: Receiver<WakeSignal>,
        hwnd_shared: Arc<AtomicIsize>,
        visible_shared: Arc<AtomicBool>,
        start_hidden: bool,
    ) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        install_fonts(&cc.egui_ctx);

        let ctx_repaint = cc.egui_ctx.clone();
        let vis_repaint = Arc::clone(&visible_shared);
        let repaint_cb: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            if vis_repaint.load(Ordering::Relaxed) {
                ctx_repaint.request_repaint();
            }
        });

        let (config, config_error, config_handle) = load_and_watch(default_config_path(), {
            let cb = Arc::clone(&repaint_cb);
            move || cb()
        });

        let reduced = resolve_reduced_motion(config.reduced_motion);
        let theme = Theme::from_config(config.theme, config.accent, reduced);
        theme.apply_to_egui(&cc.egui_ctx);
        cc.egui_ctx.set_zoom_factor(config.ui_scale);

        if let Ok(exe) = std::env::current_exe() {
            let _ = bull_win::autostart::sync_autostart(config.launch_at_startup, &exe);
        }

        let hotkey = HotkeyController::new(&config.hotkey);
        let tooltip = hotkey
            .warning
            .as_deref()
            .unwrap_or("BULL — Alt+Space to search");
        let tray = TrayController::new(config.launch_at_startup, tooltip);

        let catalog = Catalog::new(Arc::clone(&repaint_cb));
        let indexer = IndexManager::start(&config, catalog.injector(), &repaint_cb);
        let icons = IconCache::new({
            let cb = Arc::clone(&repaint_cb);
            move || cb()
        });

        let history_path = default_history_path();
        let frecency = load_history(&history_path);

        let mut app = Self {
            intents: classify(
                "",
                config.sources.calculator.enabled,
                &config.shutdown_prefix,
                &|_| false,
            ),
            config,
            config_error,
            config_handle,
            theme,
            visibility: if start_hidden {
                Visibility::Hidden
            } else {
                Visibility::Shown
            },
            focus: FocusZone::Input,
            search_status: SearchStatus::Empty,
            query: String::new(),
            rows: Vec::new(),
            catalog,
            indexer,
            icons,
            frecency,
            history_path,
            history_dirty_since: None,
            hotkey,
            tray,
            wake_rx,
            hwnd: hwnd_shared,
            visible_shared,
            _instance: instance,
            last_hidden_at: None,
            last_shown_at: (!start_hidden).then(Instant::now),
            request_input_focus: !start_hidden,
            select_all_on_focus: false,
            last_window_height: 0.0,
            last_show_trigger: None,
            tool_style_applied: false,
            action_error: None,
        };

        let raw = bull_win::foreground::find_current_thread_hwnd();
        if raw != 0 {
            app.hwnd.store(raw, Ordering::Relaxed);
            bull_win::foreground::apply_tool_window_style(raw);
            app.tool_style_applied = true;
        }
        if start_hidden {
            app.park_offscreen(&cc.egui_ctx);
        } else {
            app.position_on_active_monitor(&cc.egui_ctx);
            app.rebuild_rows();
            if raw != 0 {
                let _ = bull_win::foreground::force_foreground(raw);
            }
        }
        app
    }

    pub(crate) fn toggle_visibility(&mut self, ctx: &egui::Context, now_secs: f64) {
        let was_visible = self.visibility.is_visible();
        self.visibility.toggle(
            now_secs,
            self.theme.duration_base_ms,
            self.theme.duration_fast_ms,
        );
        if !was_visible && self.visibility.is_visible() {
            self.on_start_showing(ctx);
        } else if was_visible && !self.visibility.is_visible() {
            self.finish_hiding(ctx);
        }
    }

    pub(crate) fn show_now(&mut self, ctx: &egui::Context, now_secs: f64) {
        if self.visibility.is_visible() {
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        } else {
            self.visibility.show(now_secs, self.theme.duration_base_ms);
            self.on_start_showing(ctx);
        }
    }

    pub(crate) fn hide_now(&mut self, ctx: &egui::Context, now_secs: f64) {
        if self.visibility.is_visible() {
            self.visibility.hide(now_secs, self.theme.duration_fast_ms);
            if self.visibility.is_visible() {
                ctx.request_repaint();
            } else {
                self.finish_hiding(ctx);
            }
        }
    }

    fn on_start_showing(&mut self, ctx: &egui::Context) {
        self.visible_shared.store(true, Ordering::Relaxed);
        let now = Instant::now();
        self.last_show_trigger = Some(now);
        self.last_shown_at = Some(now);
        let keep = self
            .last_hidden_at
            .is_some_and(|t| t.elapsed().as_secs() <= 30);
        if keep && !self.query.is_empty() {
            self.select_all_on_focus = true;
        } else {
            self.query.clear();
            self.catalog.set_query("");
            self.select_all_on_focus = false;
        }
        self.focus = FocusZone::Input;
        self.request_input_focus = true;
        self.action_error = None;
        self.rebuild_rows();
        self.position_on_active_monitor(ctx);
        ctx.send_viewport_cmd(ViewportCommand::MousePassthrough(false));
        let raw = self.hwnd.load(Ordering::Relaxed);
        if raw != 0 {
            let _ = bull_win::foreground::force_foreground(raw);
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        ctx.request_repaint();
    }

    fn finish_hiding(&mut self, ctx: &egui::Context) {
        self.visible_shared.store(false, Ordering::Relaxed);
        self.last_hidden_at = Some(Instant::now());
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        self.park_offscreen(ctx);
    }

    fn park_offscreen(&mut self, ctx: &egui::Context) {
        // Park as a 1x1 click-through off-screen tool window instead of SW_HIDE:
        // Windows drops WM_PAINT on SW_HIDE after WM_ACTIVATE(WA_INACTIVE), causing
        // eframe/winit 0.30 to spin 100% of one core waiting for a redraw that never fires.
        self.last_window_height = 1.0;
        ctx.send_viewport_cmd(ViewportCommand::MousePassthrough(true));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(
            -32000.0, -32000.0,
        )));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(1.0, 1.0)));
    }

    fn render_panel(&mut self, ctx: &egui::Context, vis_frame: VisibilityFrame, now_secs: f64) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                ui.add_space((vis_frame.offset_y + 12.0).max(0.0));
                let panel_frame = egui::Frame::NONE
                    .fill(Theme::with_opacity(self.theme.surface, vis_frame.opacity))
                    .stroke(Stroke::new(
                        1.0_f32,
                        Theme::with_opacity(self.theme.border, vis_frame.opacity),
                    ))
                    .corner_radius(CornerRadius::same(self.theme.radius_panel))
                    .shadow(self.theme.panel_shadow());

                panel_frame.show(ui, |ui| {
                    let bar_out = render_bar(
                        ui,
                        &mut self.query,
                        &BarParams {
                            engines: &self.config.resolved_engines,
                            focus: self.focus,
                            has_primary_intent: self.intents.has_primary_intent(),
                            request_input_focus: self.request_input_focus,
                            select_all: self.select_all_on_focus,
                            theme: &self.theme,
                        },
                    );
                    self.request_input_focus = false;
                    self.select_all_on_focus = false;

                    if bar_out.input_clicked {
                        self.focus = FocusZone::Input;
                    }
                    if bar_out.query_changed {
                        self.catalog.set_query(&self.query);
                        self.focus = FocusZone::Input;
                        self.rebuild_rows();
                    }
                    if let Some(eng_idx) = bar_out.activated_engine {
                        self.activate_engine(eng_idx, ctx, now_secs);
                    }

                    if let Some((ref err, _)) = self.action_error {
                        ui.horizontal(|ui| {
                            ui.add_space(14.0);
                            ui.label(egui::RichText::new(err).size(11.5).color(self.theme.danger));
                        });
                    }

                    let selected = self.focus.active_row(self.config.auto_select_first);
                    let is_recent = self.query.trim().is_empty();
                    let list_out = render_list(
                        ui,
                        &self.rows,
                        selected,
                        is_recent,
                        &mut self.icons,
                        &self.theme,
                    );
                    if let Some(idx) = list_out.clicked_row
                        && let Some(row) = self.rows.get(idx).cloned()
                    {
                        let resolved = resolve_action(&row, ActionChord::Primary);
                        self.execute_resolved(resolved, ctx, now_secs);
                    }

                    if !self.rows.is_empty() {
                        let engine_label = self
                            .config
                            .default_engine()
                            .map_or("Google", |e| e.label.as_str());
                        render_footer(
                            ui,
                            selected.and_then(|idx| self.rows.get(idx)),
                            !is_recent,
                            engine_label,
                            &self.theme,
                        );
                    }
                });
            });
    }
}

impl eframe::App for BullApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now_secs = ctx.input(|i| i.time);
        self.poll_background_events(ctx, now_secs);

        if !self.tool_style_applied {
            let raw = bull_win::foreground::find_current_thread_hwnd();
            if raw != 0 {
                self.hwnd.store(raw, Ordering::Relaxed);
                bull_win::foreground::apply_tool_window_style(raw);
                self.tool_style_applied = true;
            }
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        }

        let vis_frame = self.visibility.advance(
            now_secs,
            self.theme.duration_base_ms,
            self.theme.duration_fast_ms,
        );
        if vis_frame.just_finished_hiding {
            self.finish_hiding(ctx);
            return;
        }
        if !self.visibility.is_visible() {
            return;
        }

        let grace = self
            .last_shown_at
            .is_some_and(|t| t.elapsed().as_millis() < 350);
        let focused = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        if !focused && !grace && matches!(self.visibility, Visibility::Shown) {
            self.hide_now(ctx, now_secs);
            return;
        }

        if let Some(t0) = self.last_show_trigger.take() {
            tracing::info!(show_latency_ms = t0.elapsed().as_millis(), "show_latency");
        }

        if self.catalog.tick(10) {
            self.rebuild_rows();
        }
        self.icons.poll(ctx);
        self.handle_keyboard(ctx, now_secs);

        if self
            .action_error
            .as_ref()
            .is_some_and(|(_, since)| since.elapsed().as_secs() >= 3)
        {
            self.action_error = None;
        }

        let width = ctx.screen_rect().width().max(320.0);
        self.resize_window_discrete(ctx, width);
        self.render_panel(ctx, vis_frame, now_secs);

        if vis_frame.animating || self.catalog.is_running() {
            ctx.request_repaint();
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.flush_history();
    }
}
