#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod app;
mod app_ops;
mod config_watch;
mod focus;
mod fonts;
mod history;
mod hotkey;
mod icons;
mod index;
mod input;
mod results;
mod theme;
mod tray;
mod ui;
mod visibility;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc;
use std::thread;

use anyhow::Context as _;
use global_hotkey::GlobalHotKeyEvent;
use tray_icon::TrayIconEvent;
use tray_icon::menu::MenuEvent;

use crate::app::{BullApp, WakeSignal};

fn main() -> anyhow::Result<()> {
    let _log_guard = init_logging();
    install_panic_hook();

    // Single-instance check: if another BULL process is running, signal it and exit 0.
    let Some(instance) = bull_win::instance::acquire_or_signal()
        .context("failed to acquire BULL single-instance mutex")?
    else {
        return Ok(());
    };

    let start_hidden = std::env::args().any(|a| a == "--hidden");
    let (wake_tx, wake_rx) = mpsc::channel::<WakeSignal>();

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("BULL")
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_resizable(false)
            .with_taskbar(false)
            .with_inner_size([460.0, 68.0]),
        ..Default::default()
    };

    eframe::run_native(
        "BULL",
        native_options,
        Box::new(move |cc| {
            let hwnd_shared = Arc::new(AtomicIsize::new(0));
            let visible_shared = Arc::new(AtomicBool::new(!start_hidden));
            let wake_window = |h: &Arc<AtomicIsize>, v: &Arc<AtomicBool>, ctx: &egui::Context| {
                v.store(true, Ordering::Relaxed);
                let raw = h.load(Ordering::Relaxed);
                if raw != 0 {
                    // Unhide at Win32 level so WM_PAINT is delivered even if SW_HIDE was active.
                    let _ = bull_win::foreground::force_foreground(raw);
                }
                ctx.request_repaint();
            };

            let ctx_inst = cc.egui_ctx.clone();
            let tx_inst = wake_tx.clone();
            let h_inst = Arc::clone(&hwnd_shared);
            let v_inst = Arc::clone(&visible_shared);
            instance.spawn_show_listener(move || {
                let _ = tx_inst.send(WakeSignal::ShowFromSecondInstance);
                wake_window(&h_inst, &v_inst, &ctx_inst);
            });

            // Zero-CPU blocking wake listeners for global hotkey & tray events.
            let ctx_hk = cc.egui_ctx.clone();
            let tx_hk = wake_tx.clone();
            let h_hk = Arc::clone(&hwnd_shared);
            let v_hk = Arc::clone(&visible_shared);
            let _ = thread::Builder::new()
                .name("bull-hotkey-wake".to_owned())
                .spawn(move || {
                    let rx = GlobalHotKeyEvent::receiver();
                    while let Ok(ev) = rx.recv() {
                        if ev.state == global_hotkey::HotKeyState::Pressed {
                            let _ = tx_hk.send(WakeSignal::Hotkey(ev));
                            wake_window(&h_hk, &v_hk, &ctx_hk);
                        }
                    }
                });

            let ctx_tray = cc.egui_ctx.clone();
            let tx_tray = wake_tx.clone();
            let h_tray = Arc::clone(&hwnd_shared);
            let v_tray = Arc::clone(&visible_shared);
            let _ = thread::Builder::new()
                .name("bull-tray-menu-wake".to_owned())
                .spawn(move || {
                    let rx = MenuEvent::receiver();
                    while let Ok(ev) = rx.recv() {
                        let _ = tx_tray.send(WakeSignal::TrayMenu(ev));
                        wake_window(&h_tray, &v_tray, &ctx_tray);
                    }
                });

            let ctx_icon = cc.egui_ctx.clone();
            let h_icon = Arc::clone(&hwnd_shared);
            let v_icon = Arc::clone(&visible_shared);
            let _ = thread::Builder::new()
                .name("bull-tray-icon-wake".to_owned())
                .spawn(move || {
                    let rx = TrayIconEvent::receiver();
                    while let Ok(ev) = rx.recv() {
                        if matches!(ev, TrayIconEvent::Click { .. }) {
                            let _ = wake_tx.send(WakeSignal::TrayIcon(ev));
                            wake_window(&h_icon, &v_icon, &ctx_icon);
                        }
                    }
                });

            Ok(Box::new(BullApp::new(
                cc,
                instance,
                wake_rx,
                hwnd_shared,
                visible_shared,
                start_hidden,
            )))
        }),
    )
    .map_err(|err| anyhow::anyhow!("eframe exited with error: {err}"))
}

fn init_logging() -> tracing_appender::non_blocking::WorkerGuard {
    let base = std::env::var_os("LOCALAPPDATA").map_or_else(|| PathBuf::from("."), PathBuf::from);
    let log_dir = base.join("BULL").join("logs");
    let _ = std::fs::create_dir_all(&log_dir);

    let file_appender = tracing_appender::rolling::daily(&log_dir, "bull.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));

    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(non_blocking)
        .with_ansi(false)
        .try_init();

    guard
}

fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("BULL panic: {info}");
        prev(info);
    }));
}
