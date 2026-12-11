#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod panic_hook;
mod tray;

use std::path::PathBuf;

use anyhow::Context as _;
use app_infra::{AsyncRuntime, ConfigStore, Database, init_logging};
use app_ui::{EmbeddedAssets, WorkspaceView, apply_theme, init_i18n};
use gpui::{AppContext as _, Bounds, WindowBounds, WindowOptions, px, size};

use crate::tray::{SystemTray, TrayAction};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

const APP_ID: &str = "mind-flow";

fn data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_ID)
}

fn run() -> anyhow::Result<()> {
    let base_data = data_dir();
    let log_dir = base_data.join("logs");

    let _log_guard = init_logging(&log_dir).context("failed to initialize logging")?;
    panic_hook::install_panic_hook(log_dir);

    let config_store = ConfigStore::new(ConfigStore::default_config_path(APP_ID));
    let config = match config_store.load() {
        Ok(cfg) => cfg,
        Err(err) => {
            tracing::warn!(%err, "failed to load config; using defaults");
            app_core::AppConfig::default()
        }
    };

    init_i18n(&config.locale);

    let db = Database::open(&base_data.join("app.db")).context("failed to open sqlite database")?;
    let runtime = AsyncRuntime::new().context("failed to start async runtime")?;

    let initial_theme = config.theme;
    let initial_window = config.window.clamped();

    gpui::application()
        .with_assets(EmbeddedAssets)
        .run(move |cx| {
            gpui::init(cx);
            app_ui::init_keys(cx);
            apply_theme(initial_theme, cx);

            let bounds = Bounds::centered(
                None,
                size(px(initial_window.width), px(initial_window.height)),
                cx,
            );
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..gpui::component::TitleBar::window_options()
            };

            let opened = gpui::open_window(options, cx, move |window, cx| {
                cx.new(|cx| WorkspaceView::new(config, config_store, db, runtime, window, cx))
            });

            cx.spawn(async move |cx| {
                let view = match opened.await {
                    Ok((_, view)) => view,
                    Err(err) => {
                        tracing::error!(?err, "failed to open main window");
                        return;
                    }
                };
                let (tray, tray_rx) = match SystemTray::new() {
                    Ok(pair) => pair,
                    Err(err) => {
                        tracing::warn!(%err, "failed to initialize system tray");
                        return;
                    }
                };
                let _tray = tray;
                while let Ok(action) = tray_rx.recv().await {
                    match action {
                        TrayAction::ShowWindow => {
                            let () = cx.update(|cx| cx.activate(true));
                        }
                        TrayAction::ToggleTheme => {
                            let () = view.update(cx, WorkspaceView::toggle_theme);
                        }
                        TrayAction::Quit => {
                            // Unsaved changes: bring the window forward with its warning instead.
                            let ok = cx.update(|cx| view.update(cx, WorkspaceView::confirm_quit));
                            if ok {
                                let () = cx.update(|cx| cx.quit());
                                break;
                            }
                            let () = cx.update(|cx| cx.activate(true));
                        }
                    }
                }
            })
            .detach();
        });

    Ok(())
}

fn main() {
    if let Err(err) = run() {
        tracing::error!(?err, "fatal startup error");
        std::process::exit(1);
    }
}
