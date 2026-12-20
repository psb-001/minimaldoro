//! Cross-platform native desktop shell integrations for Minimaldoro:
//! multi-window desktop widget hosting, display bounds clamping, system tray &
//! Dock/taskbar badge sync, native OS notifications, login-item auto-start,
//! native menu bar, keyboard shortcuts, lifecycle hooks, deep links, file
//! dialogs, local path reveals, external link gating, and native context menus.

use std::path::Path;
use std::sync::{Arc, Mutex};

use rune::{
    AppHandle, CloseResponse, Display, FileDialogOptions, Key, KeyEvent, LinuxWindowOptions,
    MacWindowOptions, MenuItem, PointerPress, PopupItem, PopupMenu, SharedWindowSpec, Shortcut,
    Taskbar, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec, Tx, WindowBackdrop, WindowOptions,
    WindowPlacement, WindowsWindowOptions,
};
use rune_notify::{Click, Identity, Notification};
use serde::Deserialize;

use crate::backend::backup::{export_to_file, import_from_file};
use crate::backend::scheduler::{DueNotification, compute_menubar_summary, urgent_and_today_count};
use crate::domain::validation::{
    DisplayRect, clamp_widget_bounds, clamp_widget_size, is_allowed_external_url,
};
use crate::domain::{
    APP_ID, APP_NAME, EventFilter, MAX_WIDGET_HEIGHT, MAX_WIDGET_WIDTH, MIN_WIDGET_HEIGHT,
    MIN_WIDGET_WIDTH, ThemeMode, URL_SCHEME, WidgetLayer, WidgetStyle,
};
use crate::state::{
    AboutTab, ActiveModal, AppState, MAIN_WINDOW_KEY, parse_widget_window_key, widget_window_key,
};

/// AppKit `NSWindowCollectionBehavior` flags for desktop widgets:
/// `CanJoinAllSpaces (1 << 0) | Stationary (1 << 4) | IgnoresCycle (1 << 6) | FullScreenAuxiliary (1 << 8)`.
const MAC_WIDGET_COLLECTION_BEHAVIOR: usize = (1 << 0) | (1 << 4) | (1 << 6) | (1 << 8);

/// macOS `kCGDesktopWindowLevel` (`i32::MIN + 25 = -2147483623`), placing widgets at desktop level.
const MAC_DESKTOP_WINDOW_LEVEL: isize = -2_147_483_623;

/// macOS `NSFloatingWindowLevel` (`3`).
const MAC_FLOATING_WINDOW_LEVEL: isize = 3;

/// macOS `NSNormalWindowLevel` (`0`).
const MAC_NORMAL_WINDOW_LEVEL: isize = 0;

/// Programmatic tray icon dimensions (32×32 RGBA, rendered at 18×18pt on macOS).
const TRAY_ICON_SIZE: u32 = 32;

/// Deserializable mirror of `src/state.rs::serialize_window_placement`'s JSON payload.
///
/// Rune's `WindowPlacement` does not derive `serde::Deserialize`, so persisted
/// placement JSON is decoded through this struct and converted back into a
/// validated `WindowPlacement`.
#[derive(Debug, Deserialize)]
struct SavedWindowPlacement {
    position: (i32, i32),
    #[serde(default)]
    content_position: Option<(i32, i32)>,
    content_size: (u32, u32),
    #[serde(default = "default_placement_scale")]
    scale: f64,
    #[serde(default)]
    display: Option<(i32, i32, u32, u32)>,
    #[serde(default)]
    work_area: Option<(i32, i32, u32, u32)>,
}

const fn default_placement_scale() -> f64 {
    1.0
}

fn macos_level_for(layer: WidgetLayer) -> isize {
    match layer {
        WidgetLayer::Floating => MAC_FLOATING_WINDOW_LEVEL,
        WidgetLayer::Normal => MAC_NORMAL_WINDOW_LEVEL,
        WidgetLayer::Desktop => MAC_DESKTOP_WINDOW_LEVEL,
    }
}

fn widget_backdrop_for(style: WidgetStyle) -> WindowBackdrop {
    if style != WidgetStyle::Glass {
        return WindowBackdrop::None;
    }

    #[cfg(target_os = "windows")]
    {
        WindowBackdrop::Acrylic
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        WindowBackdrop::Blur
    }
    #[cfg(not(any(target_os = "windows", all(unix, not(target_os = "macos")))))]
    {
        // macOS frosted glass is drawn natively in the translucent widget surface.
        WindowBackdrop::None
    }
}

fn deserialize_widget_placement(json: &str) -> Option<WindowPlacement> {
    let saved: SavedWindowPlacement = serde_json::from_str(json).ok()?;
    if saved.content_size.0 == 0 || saved.content_size.1 == 0 {
        return None;
    }

    let scale = if saved.scale.is_finite() && saved.scale > 0.0 {
        saved.scale
    } else {
        1.0
    };

    Some(WindowPlacement {
        position: saved.position,
        content_position: saved.content_position.unwrap_or(saved.position),
        content_size: saved.content_size,
        scale,
        // Compact desktop widgets never reopen maximized, minimized, or full-screen.
        maximized: false,
        minimized: false,
        full_screen: false,
        restore: None,
        display: saved.display.map(|(x, y, w, h)| ((x, y), (w, h))),
        work_area: saved.work_area.map(|(x, y, w, h)| ((x, y), (w, h))),
    })
}

fn displays_to_rects(displays: &[Display]) -> Vec<DisplayRect> {
    displays
        .iter()
        .filter_map(|display| {
            let ((x, y), (w, h)) = display.work_area();
            let width = i32::try_from(w).unwrap_or(i32::MAX);
            let height = i32::try_from(h).unwrap_or(i32::MAX);
            (width > 0 && height > 0).then_some(DisplayRect {
                x,
                y,
                width,
                height,
            })
        })
        .collect()
}

// =============================================================================
// 1. Native Cross-Platform Widget Window Management
// =============================================================================

/// Opens (or reveals without stealing focus) the native desktop widget window
/// for a pinned event.
///
/// No-ops cleanly in headless mode so automated tests never spawn OS windows.
pub fn open_widget_window(s: &mut AppState, event_id: i64) {
    if s.headless {
        return;
    }

    let Some(event_title) = s.event_by_id(event_id).map(|ev| ev.title.clone()) else {
        return;
    };
    let Some(widget) = s.widget_for(event_id).cloned() else {
        return;
    };

    if let Some(existing) = s.widget_windows.get(&event_id) {
        if !existing.is_closed() {
            existing.show();
            return;
        }
        s.widget_windows.remove(&event_id);
    }

    let Some(app_handle) = s.app_handle.clone() else {
        return;
    };

    let (width, height) = clamp_widget_size(widget.width, widget.height);
    let layer = widget.layer;

    // Always set explicit widget min/max sizes inside WindowOptions so Rune's
    // 420×400 default minimum never inflates compact desktop widgets.
    let options = WindowOptions::default()
        .borderless(true)
        .transparent(true)
        .resizable(true)
        .min_size((MIN_WIDGET_WIDTH, MIN_WIDGET_HEIGHT))
        .max_size((MAX_WIDGET_WIDTH, MAX_WIDGET_HEIGHT))
        .always_on_top(layer == WidgetLayer::Floating)
        .position((widget.x, widget.y))
        .macos(|m: MacWindowOptions| {
            m.nonactivating_panel(true)
                .corner_radius(18.0)
                .shadow(true)
                .level(macos_level_for(layer))
                .collection_behavior(MAC_WIDGET_COLLECTION_BEHAVIOR)
        })
        .windows(|w: WindowsWindowOptions| {
            w.tool_window(true)
                .no_activate(true)
                .undecorated_shadow(true)
        })
        .linux(|l: LinuxWindowOptions| l.skip_taskbar(true));

    let mut spec = SharedWindowSpec::new(
        widget_window_key(event_id),
        format!("{event_title} — {APP_NAME}"),
        (width, height),
        crate::ui::widget_view::view,
    )
    .options(options)
    .min_size((MIN_WIDGET_WIDTH, MIN_WIDGET_HEIGHT))
    .window_backdrop(widget_backdrop_for(widget.style))
    .color_scheme(s.color_scheme())
    .open_inactive()
    .on_placement(on_widget_placement)
    .on_key(on_widget_key)
    .on_close(on_widget_closed);

    if let Some(placement) = widget
        .placement_json
        .as_deref()
        .and_then(deserialize_widget_placement)
    {
        spec = spec.window_placement(placement);
    }

    let handle = app_handle.open_shared_window(spec);
    s.widget_windows.insert(event_id, handle);
}

/// Closes an open desktop widget window and removes its runtime handle without
/// touching persisted pin state in SQLite.
pub fn close_widget_window(s: &mut AppState, event_id: i64) {
    if let Some(handle) = s.widget_windows.remove(&event_id) {
        handle.close();
    }
}

/// Closes and reopens a widget window so OS-level layering or backdrop changes
/// apply natively.
pub fn reopen_widget_window(s: &mut AppState, event_id: i64) {
    close_widget_window(s, event_id);
    open_widget_window(s, event_id);
}

/// Restores all persisted pinned widgets in deterministic ascending event ID order.
pub fn restore_all_widgets(s: &mut AppState) {
    let mut ids: Vec<i64> = s.widgets.keys().copied().collect();
    ids.sort_unstable();
    for id in ids {
        open_widget_window(s, id);
    }
}

/// Hides/closes all currently open widget windows while preserving their pinned
/// records in SQLite so they can be restored later.
pub fn hide_all_widget_windows(s: &mut AppState) {
    let mut ids: Vec<i64> = s.widget_windows.keys().copied().collect();
    ids.sort_unstable();
    for id in ids {
        close_widget_window(s, id);
    }
}

/// Clamps every pinned widget into the currently connected displays' usable
/// work areas, moving any open OS windows and persisting updated bounds.
pub fn clamp_widgets_to_displays(s: &mut AppState, displays: &[Display], _tx: &mut Tx) {
    let rects = displays_to_rects(displays);
    if rects.is_empty() {
        return;
    }

    let mut ids: Vec<i64> = s.widgets.keys().copied().collect();
    ids.sort_unstable();

    for event_id in ids {
        let Some((old_x, old_y, old_w, old_h)) = s
            .widgets
            .get(&event_id)
            .map(|w| (w.x, w.y, w.width, w.height))
        else {
            continue;
        };

        let (new_x, new_y, new_w, new_h) = clamp_widget_bounds(old_x, old_y, old_w, old_h, &rects);
        let pos_changed = new_x != old_x || new_y != old_y;
        let size_changed = (new_w - old_w).abs() > 0.5 || (new_h - old_h).abs() > 0.5;
        if !pos_changed && !size_changed {
            continue;
        }

        if let Some(widget) = s.widgets.get_mut(&event_id) {
            widget.x = new_x;
            widget.y = new_y;
            widget.width = new_w;
            widget.height = new_h;
            // Clear stale multi-display placement JSON so future reopens use clamped bounds.
            widget.placement_json = None;
        }
        s.pending_widget_placements.remove(&event_id);

        if let Some(handle) = s.widget_windows.get(&event_id)
            && !handle.is_closed()
        {
            if pos_changed {
                handle.set_position((new_x, new_y));
            }
            if size_changed {
                handle.resize_instant((new_w, new_h));
            }
        }

        if let Some(db) = s.db.as_mut() {
            let _ = db.update_widget_bounds(event_id, new_x, new_y, new_w, new_h, None);
        }
    }
}

/// Queries the OS display list and maps each monitor's usable work area into a
/// [`DisplayRect`].
pub fn collect_display_rects() -> Vec<DisplayRect> {
    displays_to_rects(&rune::displays())
}

fn on_widget_placement(s: &mut AppState, placement: WindowPlacement, tx: &mut Tx) -> bool {
    if let Some(event_id) = tx.window_key().and_then(parse_widget_window_key) {
        s.queue_widget_placement(event_id, placement, tx);
    }
    false
}

fn on_widget_closed(s: &mut AppState, tx: &mut Tx) {
    // Only clear the live window handle; never delete the SQLite widget pin row on OS
    // close or app shutdown so pinned widgets survive restarts and accidental closes.
    if let Some(event_id) = tx.window_key().and_then(parse_widget_window_key) {
        s.widget_windows.remove(&event_id);
    }
}

// =============================================================================
// 2. System Tray / Menu Bar & Taskbar/Dock Badge
// =============================================================================

/// Installs the cross-platform system tray icon and native tray menu.
pub fn install_tray(
    handle: AppHandle<AppState>,
    tray_slot: Arc<Mutex<Option<Tray>>>,
    auto_start: bool,
) {
    let spec = TraySpec::new(APP_ID, APP_NAME, build_tray_icon())
        .tooltip(format!("{APP_NAME} — Desktop Countdown Timer"))
        .menu(build_tray_menu(auto_start, ThemeMode::System, 0, 0));

    let handle_for_events = handle.clone();
    match Tray::new(spec, move |event: TrayEvent| match event {
        TrayEvent::Activate { token } => {
            if let Some(tok) = token {
                handle_for_events.activate(tok);
            } else {
                handle_for_events.open();
            }
        }
        TrayEvent::HostChanged(shown) => {
            handle_for_events.update(move |s: &mut AppState, _: &mut Tx| {
                s.tray_host_available = shown;
            });
        }
        TrayEvent::Menu(id) => match id.as_str() {
            "open" => handle_for_events.open(),
            "new-event" => {
                handle_for_events.open();
                handle_for_events.update(|s: &mut AppState, _: &mut Tx| {
                    if s.settings.first_run_complete() {
                        s.open_new_event_modal();
                    }
                });
            }
            "show-widgets" => {
                handle_for_events.update(|s: &mut AppState, _: &mut Tx| {
                    restore_all_widgets(s);
                    sync_tray_and_badge(s);
                });
            }
            "hide-widgets" => {
                handle_for_events.update(|s: &mut AppState, _: &mut Tx| {
                    hide_all_widget_windows(s);
                    sync_tray_and_badge(s);
                });
            }
            "theme-system" => {
                handle_for_events.update(|s: &mut AppState, tx: &mut Tx| {
                    s.set_theme_mode(ThemeMode::System, tx);
                    sync_tray_and_badge(s);
                });
            }
            "theme-light" => {
                handle_for_events.update(|s: &mut AppState, tx: &mut Tx| {
                    s.set_theme_mode(ThemeMode::Light, tx);
                    sync_tray_and_badge(s);
                });
            }
            "theme-dark" => {
                handle_for_events.update(|s: &mut AppState, tx: &mut Tx| {
                    s.set_theme_mode(ThemeMode::Dark, tx);
                    sync_tray_and_badge(s);
                });
            }
            "auto-start" => {
                handle_for_events.update(|s: &mut AppState, tx: &mut Tx| {
                    let next = !s.settings.auto_start;
                    s.set_auto_start(next, tx);
                });
            }
            "quit" => handle_for_events.quit(),
            _ => {}
        },
        _ => {}
    }) {
        Ok(tray) => {
            let initial_host_shown = tray.host_shown();
            *tray_slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(tray);
            handle.update(move |s: &mut AppState, _: &mut Tx| {
                if let Some(shown) = initial_host_shown {
                    s.tray_host_available = shown;
                }
                sync_tray_and_badge(s);
            });
        }
        Err(err) => {
            eprintln!("minimaldoro: system tray unavailable: {err}");
            handle.update(|s: &mut AppState, _: &mut Tx| {
                s.tray_host_available = false;
            });
        }
    }
}

/// Synchronizes the system tray menu, tooltip, macOS menu bar countdown text,
/// and Dock / taskbar badge count from live [`AppState`].
pub fn sync_tray_and_badge(s: &AppState) {
    if s.headless {
        return;
    }

    let summary = compute_menubar_summary(&s.events, s.today);
    let badge_count = urgent_and_today_count(&s.events, s.today);
    let pinned_count = s.widgets.len();
    let open_widget_count = s
        .widget_windows
        .values()
        .filter(|handle| !handle.is_closed())
        .count();

    if let Some(tray) = s
        .tray_slot
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
    {
        tray.set_menu(build_tray_menu(
            s.settings.auto_start,
            s.settings.theme,
            pinned_count,
            open_widget_count,
        ));

        let tooltip = match &summary {
            Some(text) => format!("{APP_NAME} — {text}"),
            None => format!("{APP_NAME} — Desktop Countdown Timer"),
        };
        tray.set_tooltip(tooltip);

        if s.settings.menubar_countdown {
            tray.set_title(summary.as_deref().unwrap_or(""));
        } else {
            tray.set_title("");
        }
    }

    // App-wide Dock badge on macOS (persists even when the main window hides to tray).
    let app_badge = (badge_count > 0).then_some(rune::taskbar::AppBadge::Count(badge_count));
    let _ = rune::taskbar::set_badge(app_badge);

    // Per-window taskbar badge on Windows and Linux.
    if let Some(main_win) = &s.main_window
        && !main_win.is_closed()
    {
        let taskbar = if badge_count > 0 {
            let description = if badge_count == 1 {
                "1 urgent or due-today countdown".to_string()
            } else {
                format!("{badge_count} urgent or due-today countdowns")
            };
            Taskbar::new().badge(badge_count, description)
        } else {
            Taskbar::new()
        };
        main_win.set_taskbar(taskbar);
    }
}

fn build_tray_menu(
    auto_start: bool,
    theme: ThemeMode,
    pinned_count: usize,
    open_widget_count: usize,
) -> Vec<TrayItem> {
    let show_label = if pinned_count > 0 {
        format!("Show Widgets ({pinned_count})")
    } else {
        "Show Widgets".to_string()
    };
    let hide_label = if open_widget_count > 0 {
        format!("Hide Widgets ({open_widget_count})")
    } else {
        "Hide Widgets".to_string()
    };

    vec![
        TrayItem::action("open", format!("Open {APP_NAME}")),
        TrayItem::action("new-event", "New Event…"),
        TrayItem::Separator,
        TrayItem::action("show-widgets", show_label).enabled(pinned_count > 0),
        TrayItem::action("hide-widgets", hide_label).enabled(open_widget_count > 0),
        TrayItem::Separator,
        TrayItem::submenu(
            "Theme",
            [
                TrayItem::check("theme-system", "System", theme == ThemeMode::System),
                TrayItem::check("theme-light", "Light", theme == ThemeMode::Light),
                TrayItem::check("theme-dark", "Dark", theme == ThemeMode::Dark),
            ],
        ),
        TrayItem::check("auto-start", "Launch at Login", auto_start),
        TrayItem::Separator,
        TrayItem::action("quit", format!("Quit {APP_NAME}")),
    ]
}

fn build_tray_icon_rgba(size: u32) -> Vec<u8> {
    // Minimaldoro warm vermilion (#FA520F) outer countdown ring with crisp inner
    // hourglass / timer pip on a transparent background.
    const VERMILION: [u8; 3] = [0xFA, 0x52, 0x0F];
    let center = (size as f32 - 1.0) * 0.5;
    let radius = size as f32 * 0.36;
    let ring_half_width = (size as f32 * 0.095).max(1.4);
    let pip_radius = (size as f32 * 0.135).max(2.0);
    let hand_half_width = (size as f32 * 0.055).max(1.0);
    let hand_len = radius * 0.58;

    let mut pixels = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt();

            // Anti-aliased outer countdown ring.
            let ring = (ring_half_width + 0.7 - (dist - radius).abs()).clamp(0.0, 1.0);
            // Center dial dot.
            let center_dot = (pip_radius + 0.6 - dist).clamp(0.0, 1.0);
            // Upright countdown hand (12 o'clock) giving a subtle timer silhouette.
            let in_hand_y = dy <= 0.0 && -dy <= hand_len;
            let hand = if in_hand_y {
                (hand_half_width + 0.6 - dx.abs()).clamp(0.0, 1.0)
            } else {
                0.0
            };

            let alpha = (ring.max(center_dot).max(hand) * 255.0).round() as u8;
            let idx = ((y * size + x) * 4) as usize;
            pixels[idx] = VERMILION[0];
            pixels[idx + 1] = VERMILION[1];
            pixels[idx + 2] = VERMILION[2];
            pixels[idx + 3] = alpha;
        }
    }
    pixels
}

fn build_tray_icon() -> TrayIcon {
    let pixels = build_tray_icon_rgba(TRAY_ICON_SIZE);
    TrayIcon::rgba(TRAY_ICON_SIZE, TRAY_ICON_SIZE, pixels)
        .point_size(18.0, 18.0)
        .template(false)
}

// =============================================================================
// 3. Native OS Notifications (`rune_notify`)
// =============================================================================

/// Registers Minimaldoro's OS notification identity and custom URL activation scheme.
pub fn register_notifications() {
    let identity = Identity::new(APP_ID, APP_NAME).activation(URL_SCHEME);
    if let Err(err) = rune_notify::register(&identity) {
        eprintln!("minimaldoro: notification registration skipped: {err}");
    }
}

/// Installs the global OS notification click handler, opening the main window,
/// resetting the active filter to `All`, and highlighting the target event.
pub fn install_notification_click_handler(handle: AppHandle<AppState>) {
    rune_notify::on_click(move |click: Click| {
        let event_id = click
            .get("event_id")
            .and_then(|raw| raw.parse::<i64>().ok());
        let token = click.activation_token().map(str::to_owned);

        if let Some(tok) = token {
            handle.activate(tok);
        } else {
            handle.open();
        }

        handle.update(move |s: &mut AppState, tx: &mut Tx| {
            s.active_filter = EventFilter::All;
            s.close_modal();
            if let Some(id) = event_id
                && s.event_by_id(id).is_some()
            {
                s.highlighted_event_id = Some(id);
            }
            tx.focus_window(MAIN_WINDOW_KEY);
        });
    });
}

/// Dispatches due reminder notifications on a background task thread so native
/// notification IPC never blocks the UI thread.
pub fn dispatch_due_notifications(
    notifications: Vec<DueNotification>,
    app_handle: Option<AppHandle<AppState>>,
) {
    if notifications.is_empty() {
        return;
    }

    let _keep_handle = app_handle;
    if let Err(err) = rune::task::spawn("minimaldoro notifications", move || {
        for due in notifications {
            let body = format_notification_body(&due.subtitle, &due.body);
            let note = Notification::new(format!("event-{}", due.event_id), due.title)
                .body(body)
                .info("event_id", due.event_id.to_string())
                .sound(true);
            let _ = rune_notify::post(&note);
        }
    }) {
        eprintln!("minimaldoro: failed to spawn notification dispatch task: {err}");
    }
}

fn format_notification_body(subtitle: &str, body: &str) -> String {
    let subtitle = subtitle.trim();
    let body = body.trim();
    match (subtitle.is_empty(), body.is_empty()) {
        (true, _) => body.to_string(),
        (false, true) => subtitle.to_string(),
        (false, false) => format!("{subtitle} — {body}"),
    }
}

// =============================================================================
// 4. Auto-Start on Login (`rune::login_item`)
// =============================================================================

/// Synchronizes OS login-item registration off the UI thread.
///
/// Unbundled dev builds may legitimately fail login-item registration on macOS;
/// errors are logged to stderr without blocking or crashing the UI.
pub fn sync_login_item_async(enabled: bool) {
    if let Err(err) = rune::task::spawn("minimaldoro login-item", move || {
        if let Err(login_err) = rune::login_item::set_enabled(enabled) {
            eprintln!("minimaldoro: login-item update skipped ({enabled}): {login_err}");
        }
    }) {
        eprintln!("minimaldoro: failed to spawn login-item task: {err}");
    }
}

// =============================================================================
// 5. Native Menu Bar, Keyboard Shortcuts, Lifecycle, Deep Links & Dialogs
// =============================================================================

fn with_shortcut(item: MenuItem<AppState>, accel: &str) -> MenuItem<AppState> {
    match accel.parse::<Shortcut>() {
        Ok(shortcut) => item.key_equivalent(shortcut),
        Err(_) => item,
    }
}

fn request_main_close(s: &AppState, tx: &mut Tx) {
    if !s.settings.first_run_complete() || !s.tray_host_available {
        tx.quit();
    } else {
        tx.close_window();
    }
}

/// Builds Minimaldoro's native application menu bar items (`File`, `Edit`,
/// `View`, `Widgets`, `Help`, plus the macOS app menu `About Minimaldoro`).
pub fn native_menu_items() -> Vec<MenuItem<AppState>> {
    vec![
        MenuItem::about("About Minimaldoro", |s: &mut AppState, _: &mut Tx| {
            s.open_about_modal(AboutTab::About);
        })
        .id("app-about"),
        // File
        with_shortcut(
            MenuItem::new("New Event", |s: &mut AppState, _: &mut Tx| {
                if s.settings.first_run_complete() {
                    s.open_new_event_modal();
                }
            })
            .id("file-new-event")
            .menu("File"),
            "mod+n",
        ),
        MenuItem::separator().menu("File"),
        MenuItem::new("Export Backup…", |s: &mut AppState, tx: &mut Tx| {
            open_export_dialog(s, tx);
        })
        .id("file-export")
        .menu("File"),
        MenuItem::new("Import Backup…", |_: &mut AppState, tx: &mut Tx| {
            open_import_dialog(tx);
        })
        .id("file-import")
        .menu("File"),
        MenuItem::separator().menu("File"),
        with_shortcut(
            MenuItem::new("Close Window", |s: &mut AppState, tx: &mut Tx| {
                request_main_close(s, tx);
            })
            .id("file-close")
            .menu("File"),
            "mod+w",
        ),
        with_shortcut(
            MenuItem::new("Quit Minimaldoro", |_: &mut AppState, tx: &mut Tx| {
                tx.quit();
            })
            .id("file-quit")
            .menu("File"),
            "mod+q",
        ),
        // Edit
        with_shortcut(
            MenuItem::new("Undo Delete", |s: &mut AppState, tx: &mut Tx| {
                s.undo_last_delete(tx);
            })
            .id("edit-undo-delete")
            .menu("Edit")
            .keys_first(),
            "mod+z",
        ),
        // View
        with_shortcut(
            MenuItem::new("All Events", |s: &mut AppState, _: &mut Tx| {
                if s.settings.first_run_complete() {
                    s.active_filter = EventFilter::All;
                }
            })
            .id("view-all")
            .menu("View"),
            "mod+1",
        ),
        with_shortcut(
            MenuItem::new("Upcoming", |s: &mut AppState, _: &mut Tx| {
                if s.settings.first_run_complete() {
                    s.active_filter = EventFilter::Upcoming;
                }
            })
            .id("view-upcoming")
            .menu("View"),
            "mod+2",
        ),
        with_shortcut(
            MenuItem::new("Past", |s: &mut AppState, _: &mut Tx| {
                if s.settings.first_run_complete() {
                    s.active_filter = EventFilter::Past;
                }
            })
            .id("view-past")
            .menu("View"),
            "mod+3",
        ),
        with_shortcut(
            MenuItem::new("Celebrated", |s: &mut AppState, _: &mut Tx| {
                if s.settings.first_run_complete() {
                    s.active_filter = EventFilter::Celebrated;
                }
            })
            .id("view-celebrated")
            .menu("View"),
            "mod+4",
        ),
        MenuItem::separator().menu("View"),
        MenuItem::submenu(
            "Theme",
            [
                MenuItem::new("System", |s: &mut AppState, tx: &mut Tx| {
                    s.set_theme_mode(ThemeMode::System, tx);
                    sync_tray_and_badge(s);
                })
                .id("view-theme-system"),
                MenuItem::new("Light", |s: &mut AppState, tx: &mut Tx| {
                    s.set_theme_mode(ThemeMode::Light, tx);
                    sync_tray_and_badge(s);
                })
                .id("view-theme-light"),
                MenuItem::new("Dark", |s: &mut AppState, tx: &mut Tx| {
                    s.set_theme_mode(ThemeMode::Dark, tx);
                    sync_tray_and_badge(s);
                })
                .id("view-theme-dark"),
            ],
        )
        .id("view-theme")
        .menu("View"),
        MenuItem::separator().menu("View"),
        with_shortcut(
            MenuItem::new("Settings…", |s: &mut AppState, _: &mut Tx| {
                if s.settings.first_run_complete() {
                    s.open_settings_modal();
                }
            })
            .id("view-settings")
            .menu("View"),
            "mod+,",
        ),
        // Widgets
        MenuItem::new("Restore All Widgets", |s: &mut AppState, _: &mut Tx| {
            restore_all_widgets(s);
            sync_tray_and_badge(s);
        })
        .id("widgets-restore-all")
        .menu("Widgets"),
        MenuItem::new("Hide All Widgets", |s: &mut AppState, _: &mut Tx| {
            hide_all_widget_windows(s);
            sync_tray_and_badge(s);
        })
        .id("widgets-hide-all")
        .menu("Widgets"),
        // Help
        MenuItem::new("About Minimaldoro", |s: &mut AppState, _: &mut Tx| {
            s.open_about_modal(AboutTab::About);
        })
        .id("help-about")
        .menu("Help"),
    ]
}

/// Main window keyboard shortcut handler.
///
/// Respects focused text inputs for non-command keys and avoids stealing text
/// undo (`mod+z`) while a text field has focus.
pub fn on_main_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let plain_cmd = !ev.mods.shift && !ev.mods.alt;

    match ev.key {
        Key::Escape => {
            if !matches!(s.modal, ActiveModal::None) {
                if let ActiveModal::FirstRun(form) = &mut s.modal
                    && !s.settings.first_run_complete()
                {
                    // Dismiss an inline legal document preview if open, but never bypass onboarding.
                    if form.active_doc.is_some() {
                        form.active_doc = None;
                    }
                    return true;
                }
                s.close_modal();
                return true;
            }
            if !s.search_edit.text.is_empty() {
                s.search_edit.clear();
                return true;
            }
            false
        }
        Key::Command('n') if plain_cmd => {
            if s.settings.first_run_complete() {
                s.open_new_event_modal();
            }
            true
        }
        Key::Command('z') if plain_cmd => {
            if tx.text_focused() {
                return false;
            }
            s.undo_last_delete(tx);
            true
        }
        Key::Command(',') if plain_cmd => {
            if s.settings.first_run_complete() {
                s.open_settings_modal();
            }
            true
        }
        Key::Command('1') if plain_cmd => {
            if s.settings.first_run_complete() {
                s.active_filter = EventFilter::All;
            }
            true
        }
        Key::Command('2') if plain_cmd => {
            if s.settings.first_run_complete() {
                s.active_filter = EventFilter::Upcoming;
            }
            true
        }
        Key::Command('3') if plain_cmd => {
            if s.settings.first_run_complete() {
                s.active_filter = EventFilter::Past;
            }
            true
        }
        Key::Command('4') if plain_cmd => {
            if s.settings.first_run_complete() {
                s.active_filter = EventFilter::Celebrated;
            }
            true
        }
        Key::Command('w') if plain_cmd => {
            request_main_close(s, tx);
            true
        }
        Key::Command('q') if plain_cmd => {
            tx.quit();
            true
        }
        Key::Command('f') if plain_cmd => {
            if s.settings.first_run_complete() && matches!(s.modal, ActiveModal::None) {
                tx.focus("search-input", true);
            }
            true
        }
        _ => {
            if tx.text_focused() {
                return false;
            }
            false
        }
    }
}

/// Pinned desktop widget window keyboard handler.
pub fn on_widget_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match ev.key {
        Key::Escape => false,
        Key::Command('w') if !ev.mods.shift && !ev.mods.alt => {
            if let Some(event_id) = tx.window_key().and_then(parse_widget_window_key) {
                s.unpin_widget(event_id, tx);
                return true;
            }
            false
        }
        _ => false,
    }
}

/// Main window close-request policy.
///
/// - If first-run legal consent is incomplete, quits cleanly so the user is never trapped.
/// - If no system tray host is available (e.g. Linux GNOME without AppIndicator), quits cleanly
///   so closing the main window never strands a headless background process.
/// - Otherwise hides the main window to the system tray (`CloseResponse::Close` with
///   `App::keep_running()`).
pub fn on_main_close_request(s: &mut AppState, tx: &mut Tx) -> CloseResponse {
    if !s.settings.first_run_complete() {
        tx.quit();
        return CloseResponse::Close;
    }
    if !s.tray_host_available {
        tx.quit();
        return CloseResponse::Close;
    }
    CloseResponse::Close
}

/// Records the main window's latest OS placement without forcing a view redraw.
pub fn on_main_placement(s: &mut AppState, placement: WindowPlacement, _tx: &mut Tx) -> bool {
    s.main_placement = Some(placement);
    false
}

/// Handles incoming `minimaldoro://` URLs from macOS open-URL events, Windows/Linux
/// single-instance forwarding, and Windows notification protocol activations.
pub fn on_open_url(s: &mut AppState, url: &str, tx: &mut Tx) {
    if let Some(click) = rune_notify::click_from_url_with_scheme(url, URL_SCHEME)
        && let Some(event_id) = click
            .get("event_id")
            .and_then(|raw| raw.parse::<i64>().ok())
    {
        focus_event_in_main(s, event_id, tx);
        return;
    }

    handle_deep_link(s, url, tx);
}

/// Routes a `minimaldoro://` deep link into live application state:
/// - `minimaldoro://event/<id>`
/// - `minimaldoro://new`
/// - `minimaldoro://widget/<id>`
/// - `minimaldoro://settings`
pub fn handle_deep_link(s: &mut AppState, url: &str, tx: &mut Tx) {
    let trimmed = url.trim();
    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return;
    };
    if !scheme.eq_ignore_ascii_case(URL_SCHEME) {
        return;
    }

    let path = rest
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_matches('/');
    if path.is_empty() {
        return;
    }

    let segments: Vec<&str> = path.split('/').filter(|seg| !seg.is_empty()).collect();
    match segments.as_slice() {
        [route, raw_id] if route.eq_ignore_ascii_case("event") => {
            if let Ok(event_id) = raw_id.parse::<i64>() {
                focus_event_in_main(s, event_id, tx);
            }
        }
        [route] if route.eq_ignore_ascii_case("new") => {
            open_main_window(s, tx);
            if s.settings.first_run_complete() {
                s.open_new_event_modal();
            }
        }
        [route, raw_id] if route.eq_ignore_ascii_case("widget") => {
            if let Ok(event_id) = raw_id.parse::<i64>() {
                if s.event_by_id(event_id).is_some() {
                    s.pin_widget(event_id, tx);
                } else {
                    s.show_toast("Event not found", true, false, tx);
                }
            }
        }
        [route] if route.eq_ignore_ascii_case("settings") => {
            open_main_window(s, tx);
            if s.settings.first_run_complete() {
                s.open_settings_modal();
            }
        }
        _ => {}
    }
}

fn open_main_window(s: &AppState, tx: &mut Tx) {
    if let Some(app) = &s.app_handle {
        app.open();
    }
    tx.focus_window(MAIN_WINDOW_KEY);
}

fn focus_event_in_main(s: &mut AppState, event_id: i64, tx: &mut Tx) {
    open_main_window(s, tx);
    s.active_filter = EventFilter::All;
    s.close_modal();
    if s.event_by_id(event_id).is_some() {
        s.highlighted_event_id = Some(event_id);
    } else {
        s.show_toast("Event not found", true, false, tx);
    }
}

/// Opens a native Save dialog and exports all events and settings to a JSON backup.
pub fn open_export_dialog(s: &AppState, tx: &mut Tx) {
    let default_name = format!("minimaldoro-backup-{}.json", s.today.format("%Y-%m-%d"));
    let options = FileDialogOptions {
        title: "Export Minimaldoro Backup".to_string(),
        file_name: Some(default_name),
        ..FileDialogOptions::default()
    }
    .filter("JSON Backup", &["json"])
    .confirm_label("Export");

    tx.save_file(
        options,
        |s: &mut AppState, result, tx: &mut Tx| match result {
            Ok(Some(path)) => match export_to_file(&path, &s.events, Some(&s.settings)) {
                Ok(()) => {
                    let count = s.events.len();
                    let noun = if count == 1 { "event" } else { "events" };
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("backup.json");
                    s.show_toast(
                        format!("Exported {count} {noun} to {name}"),
                        false,
                        false,
                        tx,
                    );
                }
                Err(err) => s.show_toast(format!("Export failed: {err}"), true, false, tx),
            },
            Ok(None) => {}
            Err(err) => s.show_toast(format!("Export dialog unavailable: {err}"), true, false, tx),
        },
    );
}

/// Opens a native Open dialog, imports events from a JSON backup into SQLite,
/// and reloads live application state.
pub fn open_import_dialog(tx: &mut Tx) {
    let options = FileDialogOptions {
        title: "Import Minimaldoro Backup".to_string(),
        ..FileDialogOptions::default()
    }
    .filter("JSON Backup", &["json"])
    .confirm_label("Import");

    tx.open_file(
        options,
        |s: &mut AppState, result, tx: &mut Tx| match result {
            Ok(Some(path)) => {
                let outcome = match s.db.as_mut() {
                    Some(db) => import_from_file(&path, db, false),
                    None => Err("Local database is unavailable.".to_string()),
                };
                match outcome {
                    Ok(summary) => {
                        s.reload_from_db(tx);
                        let noun = if summary.imported == 1 {
                            "event"
                        } else {
                            "events"
                        };
                        let mut message = format!("Imported {} {noun}", summary.imported);
                        if summary.skipped_duplicates > 0 {
                            let dup_noun = if summary.skipped_duplicates == 1 {
                                "duplicate"
                            } else {
                                "duplicates"
                            };
                            message.push_str(&format!(
                                " · {} {dup_noun} skipped",
                                summary.skipped_duplicates
                            ));
                        }
                        if summary.invalid_entries > 0 {
                            message.push_str(&format!(
                                " · {} invalid skipped",
                                summary.invalid_entries
                            ));
                        }
                        s.show_toast(message, false, false, tx);
                    }
                    Err(err) => s.show_toast(format!("Import failed: {err}"), true, false, tx),
                }
            }
            Ok(None) => {}
            Err(err) => s.show_toast(format!("Import dialog unavailable: {err}"), true, false, tx),
        },
    );
}

/// Reveals the local SQLite database file (or opens the Minimaldoro data
/// directory) in the OS file manager without blocking the UI thread.
pub fn reveal_data_dir(s: &mut AppState, tx: &mut Tx) {
    let db_path =
        s.db.as_ref()
            .and_then(|db| db.path())
            .map(Path::to_path_buf);
    if let Some(path) = db_path {
        if let Err(err) = tx.reveal_path(&path) {
            s.show_toast(
                format!("Could not reveal data folder: {err}"),
                true,
                false,
                tx,
            );
        }
        return;
    }

    let data_dir =
        s.db.as_ref()
            .and_then(|db| db.data_dir())
            .or_else(|| rune::dirs::AppDirs::new(APP_ID).map(|dirs| dirs.data().to_path_buf()));

    let Some(dir) = data_dir else {
        s.show_toast("Could not locate Minimaldoro data folder", true, false, tx);
        return;
    };

    if let Err(err) = tx.open_path(&dir) {
        s.show_toast(
            format!("Could not open data folder: {err}"),
            true,
            false,
            tx,
        );
    }
}

/// Validates an external URL against the strict trusted `https://` origin
/// allowlist before delegating to the system handler.
pub fn open_external_url(s: &mut AppState, url: &str, tx: &mut Tx) {
    let trimmed = url.trim();
    if !is_allowed_external_url(trimmed) {
        s.show_toast("Blocked unsupported external link", true, false, tx);
        return;
    }

    if let Err(err) = tx.open_url(trimmed) {
        s.show_toast(format!("Could not open link: {err}"), true, false, tx);
    }
}

/// Opens the native right-click context menu for an event card in the main window.
pub fn open_event_context_menu(
    event_id: i64,
    is_pinned: bool,
    is_celebrated: bool,
    press: PointerPress,
    tx: &mut Tx,
) {
    let pin_label = if is_pinned {
        "Unpin Desktop Widget"
    } else {
        "Pin Desktop Widget"
    };
    let celebrate_label = if is_celebrated {
        "Restore Active"
    } else {
        "Mark Celebrated"
    };

    let menu = PopupMenu::new()
        .item(PopupItem::new("edit", "Edit Event"))
        .item(PopupItem::new("toggle-pin", pin_label))
        .item(PopupItem::new("toggle-celebrated", celebrate_label))
        .item(PopupItem::new("duplicate", "Duplicate"))
        .separator()
        .item(PopupItem::new("delete", "Delete").destructive(true));

    tx.popup_menu(
        menu,
        press,
        move |s: &mut AppState, picked, tx: &mut Tx| match picked {
            Some("edit") => s.open_edit_event_modal(event_id),
            Some("toggle-pin") => s.toggle_pin_widget(event_id, tx),
            Some("toggle-celebrated") => s.toggle_celebrated(event_id, tx),
            Some("duplicate") => s.duplicate_event(event_id, tx),
            Some("delete") => s.open_delete_confirm(event_id),
            _ => {}
        },
    );
}

/// Opens the native right-click context menu for a pinned desktop widget window.
pub fn open_widget_context_menu(
    event_id: i64,
    layer: WidgetLayer,
    style: WidgetStyle,
    is_celebrated: bool,
    press: PointerPress,
    tx: &mut Tx,
) {
    let layer_submenu = PopupMenu::new()
        .item(
            PopupItem::new("layer-floating", "Always on Top")
                .checked(layer == WidgetLayer::Floating),
        )
        .item(PopupItem::new("layer-normal", "Normal").checked(layer == WidgetLayer::Normal))
        .item(
            PopupItem::new("layer-desktop", "Pinned to Desktop")
                .checked(layer == WidgetLayer::Desktop),
        );

    let style_submenu = PopupMenu::new()
        .item(PopupItem::new("style-solid", "Solid").checked(style == WidgetStyle::Solid))
        .item(PopupItem::new("style-glass", "Frosted Glass").checked(style == WidgetStyle::Glass))
        .item(PopupItem::new("style-minimal", "Minimal").checked(style == WidgetStyle::Minimal));

    let celebrate_label = if is_celebrated {
        "Restore Active"
    } else {
        "Mark Celebrated"
    };

    let menu = PopupMenu::new()
        .item(PopupItem::new("open-main", format!("Open in {APP_NAME}")))
        .separator()
        .submenu("Layer", layer_submenu)
        .submenu("Style", style_submenu)
        .separator()
        .item(PopupItem::new("toggle-celebrated", celebrate_label))
        .separator()
        .item(PopupItem::new("unpin", "Unpin Widget").destructive(true));

    tx.popup_menu(
        menu,
        press,
        move |s: &mut AppState, picked, tx: &mut Tx| match picked {
            Some("open-main") => focus_event_in_main(s, event_id, tx),
            Some("layer-floating") => s.set_widget_layer(event_id, WidgetLayer::Floating, tx),
            Some("layer-normal") => s.set_widget_layer(event_id, WidgetLayer::Normal, tx),
            Some("layer-desktop") => s.set_widget_layer(event_id, WidgetLayer::Desktop, tx),
            Some("style-solid") => s.set_widget_style(event_id, WidgetStyle::Solid, tx),
            Some("style-glass") => s.set_widget_style(event_id, WidgetStyle::Glass, tx),
            Some("style-minimal") => s.set_widget_style(event_id, WidgetStyle::Minimal, tx),
            Some("toggle-celebrated") => s.toggle_celebrated(event_id, tx),
            Some("unpin") => s.unpin_widget(event_id, tx),
            _ => {}
        },
    );
}

#[cfg(test)]
mod tests {
    use rune::Mods;

    use super::*;
    use crate::domain::{EventColor, EventDraft, Recurrence, Reminder, WidgetRecord};
    use crate::state::FirstRunForm;

    fn add_sample_event(s: &mut AppState, title: &str) -> i64 {
        let draft = EventDraft {
            title: title.to_string(),
            date: "2027-06-15".to_string(),
            time_hm: None,
            color: EventColor::default(),
            reminder: Reminder::None,
            recurrence: Recurrence::None,
            notes: String::new(),
        };
        let ev =
            s.db.as_mut()
                .expect("in-memory db")
                .add_event(&draft)
                .expect("add event");
        let id = ev.id;
        s.events.push(ev);
        id
    }

    #[test]
    fn macos_window_levels_match_appkit_constants() {
        assert_eq!(macos_level_for(WidgetLayer::Floating), 3);
        assert_eq!(macos_level_for(WidgetLayer::Normal), 0);
        assert_eq!(macos_level_for(WidgetLayer::Desktop), -2_147_483_623);
    }

    #[test]
    fn widget_placement_deserializes_state_json_and_clears_fullscreen_flags() {
        let json = serde_json::json!({
            "position": [120, 240],
            "content_position": [120, 240],
            "content_size": [520, 320],
            "scale": 2.0,
            "maximized": true,
            "minimized": true,
            "full_screen": true,
            "display": [0, 0, 2880, 1800],
            "work_area": [0, 50, 2880, 1750]
        })
        .to_string();

        let placement = deserialize_widget_placement(&json).expect("valid placement");
        assert_eq!(placement.position, (120, 240));
        assert_eq!(placement.content_position, (120, 240));
        assert_eq!(placement.content_size, (520, 320));
        assert_eq!(placement.scale, 2.0);
        assert!(!placement.maximized);
        assert!(!placement.minimized);
        assert!(!placement.full_screen);
        assert_eq!(placement.display, Some(((0, 0), (2880, 1800))));
        assert_eq!(placement.work_area, Some(((0, 50), (2880, 1750))));
        assert!(
            deserialize_widget_placement(r#"{"position":[0,0],"content_size":[0,100]}"#).is_none()
        );
    }

    #[test]
    fn tray_icon_buffer_has_exact_rgba_size_and_non_empty_pixels() {
        let rgba = build_tray_icon_rgba(TRAY_ICON_SIZE);
        assert_eq!(rgba.len(), (TRAY_ICON_SIZE * TRAY_ICON_SIZE * 4) as usize);
        assert!(
            rgba.as_chunks::<4>()
                .0
                .iter()
                .any(|px| px[3] > 200 && px[0] == 0xFA)
        );
    }

    #[test]
    fn deep_links_route_events_new_widgets_and_settings() {
        let mut s = AppState::new_headless();
        let mut tx = Tx::default();
        let id = add_sample_event(&mut s, "Launch Day");

        handle_deep_link(&mut s, &format!("minimaldoro://event/{id}"), &mut tx);
        assert_eq!(s.active_filter, EventFilter::All);
        assert_eq!(s.highlighted_event_id, Some(id));

        handle_deep_link(&mut s, "MINIMALDORO://new/", &mut tx);
        assert!(matches!(s.modal, ActiveModal::EventForm(_)));

        handle_deep_link(&mut s, "minimaldoro://settings?tab=general", &mut tx);
        assert!(matches!(s.modal, ActiveModal::Settings));

        handle_deep_link(&mut s, &format!("minimaldoro://widget/{id}"), &mut tx);
        assert!(s.is_pinned(id));

        // Unknown / foreign schemes are ignored cleanly.
        handle_deep_link(&mut s, "https://example.com/event/1", &mut tx);
        assert!(matches!(s.modal, ActiveModal::Settings));
    }

    #[test]
    fn main_key_shortcuts_respect_first_run_and_clear_search() {
        let mut s = AppState::new_headless();
        let mut tx = Tx::default();

        s.search_edit = rune::TextEdit::new("conference");
        let esc = KeyEvent {
            key: Key::Escape,
            mods: Mods::NONE,
        };
        assert!(on_main_key(&mut s, &esc, &mut tx));
        assert!(s.search_edit.text.is_empty());

        let cmd_2 = KeyEvent {
            key: Key::Command('2'),
            mods: Mods::NONE,
        };
        assert!(on_main_key(&mut s, &cmd_2, &mut tx));
        assert_eq!(s.active_filter, EventFilter::Upcoming);

        // Incomplete first-run modal cannot be escaped away.
        s.settings.terms_accepted = false;
        s.modal = ActiveModal::FirstRun(FirstRunForm::default());
        assert!(on_main_key(&mut s, &esc, &mut tx));
        assert!(matches!(s.modal, ActiveModal::FirstRun(_)));
    }

    #[test]
    fn main_close_request_returns_close_without_trapping() {
        let mut s = AppState::new_headless();
        let mut tx = Tx::default();

        s.tray_host_available = true;
        assert_eq!(on_main_close_request(&mut s, &mut tx), CloseResponse::Close);

        s.tray_host_available = false;
        assert_eq!(on_main_close_request(&mut s, &mut tx), CloseResponse::Close);
    }

    #[test]
    fn clamp_widgets_to_displays_brings_orphaned_widget_back_on_screen() {
        let mut s = AppState::new_headless();
        let mut tx = Tx::default();
        let id = add_sample_event(&mut s, "Offscreen");
        let widget = WidgetRecord {
            event_id: id,
            x: 5000,
            y: 3000,
            width: 260.0,
            height: 150.0,
            layer: WidgetLayer::Floating,
            style: WidgetStyle::Solid,
            opacity: 0.95,
            placement_json: Some("{}".to_string()),
        };
        s.db.as_mut().unwrap().upsert_widget(&widget).unwrap();
        s.widgets.insert(id, widget);

        let displays = vec![Display {
            id: None,
            name: Some("Primary".to_string()),
            position: (0, 0),
            size: (1920, 1080),
            scale: 1.0,
            primary: true,
        }];
        clamp_widgets_to_displays(&mut s, &displays, &mut tx);

        let updated = s.widget_for(id).expect("widget remains pinned");
        assert!(updated.x >= 0 && updated.x <= 1920);
        assert!(updated.y >= 0 && updated.y <= 1080);
        assert!(updated.placement_json.is_none());
    }

    #[test]
    fn native_menu_items_include_required_top_level_menus() {
        let items = native_menu_items();
        assert!(items.iter().any(|item| item.is_about()));
        assert!(items.iter().any(|item| item.item_id() == "file-new-event"));
        assert!(
            items
                .iter()
                .any(|item| item.item_id() == "edit-undo-delete")
        );
        assert!(items.iter().any(|item| item.item_id() == "view-settings"));
        assert!(
            items
                .iter()
                .any(|item| item.item_id() == "widgets-restore-all")
        );
        assert!(items.iter().any(|item| item.item_id() == "help-about"));
    }

    #[test]
    fn external_url_blocks_unsafe_schemes() {
        let mut s = AppState::new_headless();
        let mut tx = Tx::default();

        open_external_url(&mut s, "javascript:alert(1)", &mut tx);
        let toast = s.toast.as_ref().expect("blocked toast");
        assert!(toast.is_error);
    }
}
