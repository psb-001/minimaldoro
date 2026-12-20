#![forbid(unsafe_code)]

//! Minimaldoro — native cross-platform desktop countdown timer and desktop
//! widget manager built with Rune and SQLite.

pub mod backend;
pub mod domain;
pub mod legal;
pub mod scenes;
pub mod state;
pub mod ui;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use rune::{
    App, AppSpec, ClockChangeKind, ColorScheme, Display, DisplayEvent, PopupMenuRequest, Titlebar,
    Tray, Tx, WindowHandle, WindowOptions,
};

use crate::backend::db::Database;
use crate::backend::platform;
use crate::state::AppState;

const MAIN_WINDOW_DEFAULT_SIZE: (f32, f32) = (780.0, 680.0);
const MAIN_WINDOW_MIN_SIZE: (f32, f32) = (520.0, 560.0);
const TITLEBAR_HEIGHT: f32 = 46.0;

fn base_app_spec() -> AppSpec<AppState> {
    AppSpec::<AppState> {
        min_size: Some(MAIN_WINDOW_MIN_SIZE),
        scenes: scenes::SCENES,
        poll: Some(|s: &mut AppState, now: f64, tx: &mut Tx| s.poll(now, tx)),
        on_key: Some(platform::on_main_key),
        ..AppSpec::new(
            domain::APP_NAME,
            MAIN_WINDOW_DEFAULT_SIZE,
            AppState::new_headless,
            ui::main_view::view,
        )
    }
}

fn configure_app(spec: AppSpec<AppState>, initial_scheme: ColorScheme) -> App<AppState> {
    let base = App::new(spec)
        .titlebar(Titlebar::new(TITLEBAR_HEIGHT))
        .color_scheme(initial_scheme)
        .keep_running()
        .release_gpu_when_closed()
        .on_placement(platform::on_main_placement)
        .on_close_request(platform::on_main_close_request)
        .on_quit(|s: &mut AppState, _tx: &mut Tx| s.on_shutdown())
        .on_open_url(platform::on_open_url)
        .on_reopen(|s: &mut AppState, _has_visible: bool, tx: &mut Tx| {
            if let Some(window) = &s.main_window {
                window.open();
            } else if let Some(app) = &s.app_handle {
                app.open();
            }
            let _ = s.run_scheduler_pass(tx);
            true
        })
        .on_clock_change(|s: &mut AppState, _kind: ClockChangeKind, tx: &mut Tx| {
            let _ = s.run_scheduler_pass(tx);
        })
        .on_popup_menu(|s: &mut AppState, req: PopupMenuRequest, _tx: &mut Tx| {
            s.pending_popup_menu = Some(req);
        });

    let app = platform::native_menu_items()
        .into_iter()
        .fold(base, App::menu_item);

    let displays_handle = app.handle();
    app.on_displays(move |_event: &DisplayEvent, displays: &[Display]| {
        let snapshot = displays.to_vec();
        displays_handle.update(move |s: &mut AppState, tx: &mut Tx| {
            platform::clamp_widgets_to_displays(s, &snapshot, tx);
        });
    })
}

/// Builds a fully configured headless-safe [`rune::App`] for integration tests
/// and deterministic CLI scene captures.
pub fn build_headless_app() -> App<AppState> {
    configure_app(base_app_spec(), ColorScheme::System)
}

/// Primary desktop and headless CLI entrypoint invoked by `src/main.rs`.
pub fn run_app() {
    rune::handoff::Handoff::new().init();
    rune::prewarm_gpu();

    let headless = rune::is_headless();
    rune::set_app_id(domain::APP_ID);
    rune::url_schemes([domain::URL_SCHEME]);

    if !headless {
        if !rune::single_instance(domain::APP_ID) {
            return;
        }
        platform::register_notifications();
    }

    let hidden_arg = std::env::args().any(|arg| arg == "--hidden");
    let tray_slot: Arc<Mutex<Option<Tray>>> = Arc::new(Mutex::new(None));

    let initial_state = if headless {
        AppState::new_headless()
    } else {
        match Database::open_default() {
            Ok(db) => AppState::new_live(db, Arc::clone(&tray_slot)),
            Err(err) => {
                eprintln!(
                    "minimaldoro: failed to open default database ({err}); falling back to in-memory storage"
                );
                match Database::open_in_memory() {
                    Ok(db) => AppState::new_live(db, Arc::clone(&tray_slot)),
                    Err(_) => AppState::new_headless(),
                }
            }
        }
    };

    let initial_scheme = initial_state.color_scheme();
    let initial_auto_start = initial_state.settings.auto_start;
    let start_hidden = !headless && hidden_arg && initial_state.settings.first_run_complete();

    let mut app = configure_app(base_app_spec(), initial_scheme);
    if start_hidden {
        app = app.window_options(WindowOptions::default().visible(false));
    }

    let app_handle = app.handle();
    if !headless {
        platform::install_notification_click_handler(app_handle.clone());
    }

    let init_handle = app_handle.clone();
    let win_handle = app_handle.clone();
    let ready_handle = app_handle.clone();
    let ready_tray = Arc::clone(&tray_slot);
    let ready_ran = Arc::new(AtomicBool::new(false));

    app.init(move || {
        let mut state = initial_state;
        state.app_handle = Some(init_handle);
        state
    })
    .on_window(move |window: &WindowHandle| {
        let win = window.clone();
        win_handle.update(move |s: &mut AppState, _tx: &mut Tx| {
            s.main_window = Some(win);
        });
    })
    .on_ready(move |_: &WindowHandle| {
        rune::handoff::signal_ready();
        if !headless && !ready_ran.swap(true, Ordering::AcqRel) {
            platform::install_tray(
                ready_handle.clone(),
                Arc::clone(&ready_tray),
                initial_auto_start,
            );
            ready_handle.update(|s: &mut AppState, tx: &mut Tx| {
                platform::restore_all_widgets(s);
                let _ = s.run_scheduler_pass(tx);
                platform::sync_tray_and_badge(s);
            });
        }
    })
    .run();

    drop(tray_slot.lock().unwrap_or_else(|e| e.into_inner()).take());
}
