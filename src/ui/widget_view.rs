//! Native cross-platform desktop widget view for Minimaldoro.
//!
//! Renders each pinned event inside its own borderless, transparent OS window
//! across three responsive density tiers (`[180×110 .. 460×340]`), three visual
//! surfaces (`Solid`, `Glass`, `Minimal`), both Light and Dark appearances, and
//! all five `EventTiming` states (`Today`, `Urgent`, `Upcoming`, `Past`,
//! `Celebrated`).
//!
//! Uses Rune's native `.window_drag_only()` surface dragging, `.no_window_drag()`
//! interactive controls, bare `.window_resize(...)` edge/corner handles, and
//! native `.on_secondary_press(...)` context menus (with Linux in-window
//! `rune_kit::Menu::from_popup_menu` fallback).

use rune::{
    Color, Cursor, Cx, El, Icon, LineCap, PointerPress, ResizeEdge, Shadow, Shape, TextEdit,
    TextStyle, Tx, col, el, hairline, icon, row, text,
};
use rune_kit::Menu;

use crate::backend::platform;
use crate::domain::date::{
    EventTiming, compute_timing, effective_date, format_event_date, now_local, parse_date,
};
use crate::domain::{
    DEFAULT_WIDGET_HEIGHT, DEFAULT_WIDGET_WIDTH, Event, EventFilter, Recurrence, Reminder,
    WidgetLayer, WidgetStyle,
};
use crate::state::{AppState, MAIN_WINDOW_KEY, parse_widget_window_key};
use crate::ui::icons;
use crate::ui::theme::{
    SwatchTokens, UiTheme, font_body, font_caption, font_card_title, font_hero_numeral, font_label,
    font_micro,
};

/// Matches `MacWindowOptions::corner_radius(18.0)` in `src/backend/platform.rs`.
const WIDGET_RADIUS: f32 = 18.0;

/// Responsive layout tier derived from the current widget window dimensions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WidgetDensity {
    /// Tightest footprint (`vw < 220` or `vh < 135`), down to `180×110`.
    Compact,
    /// Default desktop card (`220..320 × 135..220`), centered around `260×168`.
    Standard,
    /// Rich editorial display (`vw >= 320` and `vh >= 220`), up to `460×340`.
    Expanded,
}

impl WidgetDensity {
    fn from_viewport(vw: f32, vh: f32) -> Self {
        if vw < 220.0 || vh < 135.0 {
            Self::Compact
        } else if vw >= 320.0 && vh >= 220.0 {
            Self::Expanded
        } else {
            Self::Standard
        }
    }

    const fn padding(self) -> f32 {
        match self {
            Self::Compact => 10.0,
            Self::Standard => 14.0,
            Self::Expanded => 18.0,
        }
    }

    const fn numeral_size(self) -> f32 {
        match self {
            Self::Compact => 30.0,
            Self::Standard => 42.0,
            Self::Expanded => 56.0,
        }
    }

    const fn quick_button_size(self) -> f32 {
        match self {
            Self::Compact => 18.0,
            Self::Standard => 22.0,
            Self::Expanded => 24.0,
        }
    }

    const fn quick_icon_size(self) -> f32 {
        match self {
            Self::Compact => 11.0,
            Self::Standard => 13.0,
            Self::Expanded => 14.0,
        }
    }

    const fn east_resize_top_clear(self) -> f32 {
        match self {
            Self::Compact => 30.0,
            Self::Standard => 38.0,
            Self::Expanded => 44.0,
        }
    }
}

/// Resolved visual tokens for a widget surface (`Solid`, `Glass`, or `Minimal`).
#[derive(Clone, Copy, Debug)]
struct SurfaceChrome {
    fill: Color,
    border: Color,
    border_width: f32,
    inset_highlight: Option<Color>,
    blur_sigma: Option<f32>,
    show_accent_bar: bool,
    button_hover_fill: Color,
    button_press_fill: Color,
    grip_color: Color,
    divider: Color,
}

/// Top-level Rune view entrypoint for every native desktop widget window.
///
/// Resolves the bound event ID from `cx.window_key()` (falling back to
/// `s.widget_preview_event_id` for headless widget scenes), never renders
/// `FirstRunModal`, and mounts the Linux in-window fallback popup menu when
/// owned by this window.
pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let event_id = cx
        .window_key()
        .and_then(parse_widget_window_key)
        .or(s.widget_preview_event_id);

    let body = match event_id {
        Some(id) => render_widget_for_event(s, id, cx),
        None => render_removed_widget(s, None, cx),
    };

    let theme = UiTheme::new(s.is_dark(cx.system_dark()));
    let kit = theme.kit();
    let mut layer: Vec<El> = Vec::new();

    if cx.popup_menu_fallback_open()
        && let Some(req) = &s.pending_popup_menu
        && req.is_open()
    {
        let _ = Menu::from_popup_menu(
            "widget-popup-fallback",
            req,
            |state: &mut AppState, picked, tx: &mut Tx| {
                state.pending_popup_menu = None;
                tx.resolve_popup_menu(picked);
            },
        )
        .build(&kit, &mut layer);
    }

    rune_kit::root(body, layer)
}

/// Renders the responsive desktop widget card for `event_id`.
///
/// If `event_id` no longer exists in `s.events`, renders a graceful
/// `"Event removed"` card with a single `"Close"` button instead of silently
/// morphing into another event.
pub fn render_widget_for_event(s: &AppState, event_id: i64, cx: &mut Cx<AppState>) -> El {
    let Some(event) = s.event_by_id(event_id) else {
        return render_removed_widget(s, Some(event_id), cx);
    };

    let (layer, style, opacity, saved_w, saved_h) = match s.widget_for(event_id) {
        Some(record) => (
            record.layer,
            record.style,
            record.opacity,
            record.width,
            record.height,
        ),
        None => (
            s.settings.default_widget_layer,
            s.settings.default_widget_style,
            s.settings.widget_opacity,
            DEFAULT_WIDGET_WIDTH,
            DEFAULT_WIDGET_HEIGHT,
        ),
    };

    let (raw_w, raw_h) = cx.window_size();
    let vw = if raw_w.is_finite() && raw_w > 0.0 {
        raw_w
    } else if saved_w.is_finite() && saved_w > 0.0 {
        saved_w
    } else {
        DEFAULT_WIDGET_WIDTH
    };
    let vh = if raw_h.is_finite() && raw_h > 0.0 {
        raw_h
    } else if saved_h.is_finite() && saved_h > 0.0 {
        saved_h
    } else {
        DEFAULT_WIDGET_HEIGHT
    };

    let density = WidgetDensity::from_viewport(vw, vh);
    let dark = s.is_dark(cx.system_dark());
    let reduced_transparency = cx.system_reduced_transparency();
    let increased_contrast = cx.system_increased_contrast();
    let hover_none = cx.hover_none();

    let theme = UiTheme::new(dark);
    let swatch = theme.swatch(event.color);
    let chrome = resolve_surface_chrome(
        &theme,
        style,
        opacity,
        reduced_transparency,
        increased_contrast,
    );

    let now = if s.headless {
        None
    } else {
        let current = now_local();
        (current.date_naive() == s.today).then_some(current)
    };
    let timing = compute_timing(event, s.today, now);
    let formatted_date = effective_date(event, s.today)
        .or_else(|| parse_date(&event.date))
        .map(|date| format_event_date(date, s.today, event.time_hm.as_deref()))
        .unwrap_or_else(|| event.date.clone());

    let celebrated = event.celebrated;
    let accent_color = semantic_accent_color(&theme, &swatch, timing);

    let pad = density.padding();
    let left_pad = if chrome.show_accent_bar {
        pad + 9.0
    } else {
        pad
    };

    let mut content = col()
        .w_full()
        .h_full()
        .pt(pad)
        .pb(pad)
        .pl(left_pad)
        .pr(pad)
        .justify_between()
        .gap(match density {
            WidgetDensity::Compact => 2.0,
            WidgetDensity::Standard => 6.0,
            WidgetDensity::Expanded => 8.0,
        })
        .child(build_header_row(
            event, density, vw, &theme, &swatch, timing,
        ))
        .child(build_hero_section(timing, density, style, &theme, &swatch));

    if density == WidgetDensity::Expanded {
        let trimmed_notes = event.notes.trim();
        if !trimmed_notes.is_empty() {
            let max_lines = if vh >= 280.0 { 3 } else { 2 };
            content = content.child(
                text(trimmed_notes)
                    .font(TextStyle::new(12.0, 400.0).lh(16.5))
                    .color(theme.text_secondary)
                    .wrap()
                    .max_lines(max_lines)
                    .w_full(),
            );
        }
    }

    content = content.child(build_footer(
        event,
        &formatted_date,
        density,
        vw,
        &theme,
        &swatch,
        &chrome,
    ));

    let mut shell = el()
        .key(format!("widget-card-{event_id}"))
        .role("region")
        .label(format!("{} countdown widget", event.title))
        .w_full()
        .h_full()
        .radius(WIDGET_RADIUS)
        .continuous_corners()
        .clip_rounded(WIDGET_RADIUS)
        .fill(chrome.fill)
        .border(chrome.border_width, chrome.border)
        .window_drag_only()
        .hover_group()
        .on_secondary_press(
            move |state: &mut AppState, press: PointerPress, tx: &mut Tx| {
                let (live_layer, live_style) = state
                    .widget_for(event_id)
                    .map(|w| (w.layer, w.style))
                    .unwrap_or((layer, style));
                let live_celebrated = state
                    .event_by_id(event_id)
                    .map(|ev| ev.celebrated)
                    .unwrap_or(celebrated);
                platform::open_widget_context_menu(
                    event_id,
                    live_layer,
                    live_style,
                    live_celebrated,
                    press,
                    tx,
                );
            },
        );

    if let Some(highlight) = chrome.inset_highlight {
        shell = shell.box_shadow(Shadow {
            x: 0.0,
            y: 1.0,
            blur: 0.0,
            spread: 0.0,
            color: highlight,
            inset: true,
        });
    }

    if let Some(sigma) = chrome.blur_sigma {
        shell = shell.backdrop_blur(sigma);
    }

    if density == WidgetDensity::Expanded {
        let glow_alpha = match (style, dark) {
            (WidgetStyle::Minimal, true) => 0.14,
            (WidgetStyle::Minimal, false) => 0.08,
            (_, true) => 0.18,
            (_, false) => 0.11,
        };
        shell = shell.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radial_gradient(
                    [0.24, 0.48],
                    [vw * 0.48, vh * 0.48],
                    [
                        (0.0, accent_color.alpha(glow_alpha)),
                        (0.55, accent_color.alpha(glow_alpha * 0.32)),
                        (1.0, accent_color.alpha(0.0)),
                    ],
                )
                .a11y_hidden(),
        );
    }

    if chrome.show_accent_bar {
        let bar_inset = match density {
            WidgetDensity::Compact => 11.0,
            WidgetDensity::Standard => 13.0,
            WidgetDensity::Expanded => 16.0,
        };
        shell = shell.child(
            el().pin(Some(7.0), Some(bar_inset), None, Some(bar_inset))
                .w(3.5)
                .radius(999.0)
                .fill(accent_color)
                .a11y_hidden(),
        );
    }

    let quick_overlay = build_quick_actions(event.id, layer, density, hover_none, &theme, &chrome)
        .pin(
            None,
            Some((pad - 4.0).max(6.0)),
            Some((pad - 4.0).max(6.0)),
            None,
        );

    shell
        .child(content)
        .child(quick_overlay)
        .child(build_resize_grip_visual(chrome.grip_color, hover_none))
        .child(build_east_resize_handle(density))
        .child(build_south_resize_handle())
        .child(build_southeast_resize_handle())
}

/// Renders a clean fallback widget card when the bound event was deleted or
/// cannot be resolved, offering a single Close action without morphing into
/// another event.
fn render_removed_widget(s: &AppState, event_id: Option<i64>, cx: &mut Cx<AppState>) -> El {
    let dark = s.is_dark(cx.system_dark());
    let reduced_transparency = cx.system_reduced_transparency();
    let increased_contrast = cx.system_increased_contrast();
    let theme = UiTheme::new(dark);
    let chrome = resolve_surface_chrome(
        &theme,
        s.settings.default_widget_style,
        s.settings.widget_opacity,
        reduced_transparency,
        increased_contrast,
    );

    let (raw_w, raw_h) = cx.window_size();
    let vw = if raw_w.is_finite() && raw_w > 0.0 {
        raw_w
    } else {
        DEFAULT_WIDGET_WIDTH
    };
    let vh = if raw_h.is_finite() && raw_h > 0.0 {
        raw_h
    } else {
        DEFAULT_WIDGET_HEIGHT
    };
    let density = WidgetDensity::from_viewport(vw, vh);
    let pad = density.padding();

    let mut body = col()
        .w_full()
        .h_full()
        .padding(pad)
        .center()
        .gap(if density == WidgetDensity::Compact {
            6.0
        } else {
            10.0
        })
        .child(
            text("Event removed")
                .font(if density == WidgetDensity::Compact {
                    font_label()
                } else {
                    font_card_title()
                })
                .color(theme.text)
                .truncate(),
        );

    if density != WidgetDensity::Compact {
        body = body.child(
            text("This countdown is no longer available.")
                .font(font_caption())
                .color(theme.text_secondary)
                .wrap()
                .max_lines(2),
        );
    }

    let close_btn = row()
        .key("widget-removed-close-btn")
        .role("button")
        .label("Close removed widget")
        .help("Close this widget")
        .no_window_drag()
        .w_fit()
        .h(if density == WidgetDensity::Compact {
            24.0
        } else {
            28.0
        })
        .px(12.0)
        .gap(5.0)
        .center()
        .radius(8.0)
        .fill(theme.surface_elevated)
        .border(1.0, theme.border_strong)
        .hover_fill(theme.surface_hover)
        .press_fill(theme.border)
        .press_scale(0.96)
        .cursor(Cursor::Pointer)
        .child(icon(&icons::CLOSE, 12.0).color(theme.text))
        .child(text("Close").font(font_label()).color(theme.text))
        .on_press(move |state: &mut AppState, tx: &mut Tx| {
            if let Some(id) = event_id {
                let had_handle = state.widget_windows.contains_key(&id);
                state.unpin_widget(id, tx);
                if !had_handle && !state.headless {
                    tx.close_window();
                }
            } else {
                tx.close_window();
            }
        });

    body = body.child(close_btn);

    let mut shell = el()
        .key("widget-card-removed")
        .role("region")
        .label("Removed event widget")
        .w_full()
        .h_full()
        .radius(WIDGET_RADIUS)
        .continuous_corners()
        .clip_rounded(WIDGET_RADIUS)
        .fill(chrome.fill)
        .border(chrome.border_width, chrome.border)
        .window_drag_only();

    if let Some(sigma) = chrome.blur_sigma {
        shell = shell.backdrop_blur(sigma);
    }

    shell.child(body)
}

fn resolve_surface_chrome(
    theme: &UiTheme,
    style: WidgetStyle,
    opacity: f32,
    reduced_transparency: bool,
    increased_contrast: bool,
) -> SurfaceChrome {
    let clamped = if opacity.is_finite() {
        opacity.clamp(0.55, 1.0)
    } else {
        0.95
    };

    let button_hover_fill = if theme.dark {
        Color::WHITE.alpha(0.12)
    } else {
        Color::srgb(0x18181B).alpha(0.08)
    };
    let button_press_fill = if theme.dark {
        Color::WHITE.alpha(0.20)
    } else {
        Color::srgb(0x18181B).alpha(0.14)
    };
    let grip_color = if theme.dark {
        Color::WHITE.alpha(0.75)
    } else {
        Color::srgb(0x18181B).alpha(0.65)
    };

    match style {
        WidgetStyle::Solid => SurfaceChrome {
            fill: theme.widget_surface(WidgetStyle::Solid, clamped),
            border: if increased_contrast {
                theme.border_strong
            } else {
                theme.border
            },
            border_width: 1.0,
            inset_highlight: Some(if theme.dark {
                Color::WHITE.alpha(0.05)
            } else {
                Color::WHITE.alpha(0.70)
            }),
            blur_sigma: None,
            show_accent_bar: true,
            button_hover_fill,
            button_press_fill,
            grip_color,
            divider: theme.divider,
        },
        WidgetStyle::Glass => {
            let fill = if reduced_transparency {
                theme.surface.alpha(clamped.max(0.94))
            } else {
                theme.widget_surface(WidgetStyle::Glass, clamped)
            };
            let border = if increased_contrast {
                theme.border_strong
            } else if theme.dark {
                Color::WHITE.alpha(0.18)
            } else {
                Color::WHITE.alpha(0.65)
            };
            let inset_highlight = if reduced_transparency {
                None
            } else if theme.dark {
                Some(Color::WHITE.alpha(0.10))
            } else {
                Some(Color::WHITE.alpha(0.55))
            };
            let divider = if theme.dark {
                Color::WHITE.alpha(0.11)
            } else {
                Color::srgb(0x18181B).alpha(0.09)
            };
            SurfaceChrome {
                fill,
                border,
                border_width: 1.0,
                inset_highlight,
                blur_sigma: (!reduced_transparency).then_some(14.0),
                show_accent_bar: false,
                button_hover_fill,
                button_press_fill,
                grip_color,
                divider,
            }
        }
        WidgetStyle::Minimal => {
            let fill = if reduced_transparency {
                if theme.dark {
                    Color::srgb(0x141419).alpha(0.88)
                } else {
                    Color::srgb(0xFFFFFF).alpha(0.90)
                }
            } else {
                theme.widget_surface(WidgetStyle::Minimal, clamped)
            };
            let border = if increased_contrast {
                theme.border_strong
            } else if theme.dark {
                Color::WHITE.alpha(0.12)
            } else {
                Color::srgb(0x18181B).alpha(0.10)
            };
            let divider = if theme.dark {
                Color::WHITE.alpha(0.10)
            } else {
                Color::srgb(0x18181B).alpha(0.08)
            };
            SurfaceChrome {
                fill,
                border,
                border_width: 1.0,
                inset_highlight: None,
                blur_sigma: None,
                show_accent_bar: false,
                button_hover_fill,
                button_press_fill,
                grip_color,
                divider,
            }
        }
    }
}

fn semantic_accent_color(theme: &UiTheme, swatch: &SwatchTokens, timing: EventTiming) -> Color {
    match timing {
        EventTiming::Today { .. } => theme.today_ink,
        EventTiming::Urgent { .. } => theme.urgent_ink,
        EventTiming::Celebrated => theme.celebrated_ink,
        EventTiming::Upcoming { .. } => swatch.strip,
        EventTiming::Past { .. } => swatch.dot,
    }
}

fn build_header_row(
    event: &Event,
    density: WidgetDensity,
    vw: f32,
    theme: &UiTheme,
    swatch: &SwatchTokens,
    timing: EventTiming,
) -> El {
    let dot_size = match density {
        WidgetDensity::Compact => 6.0,
        WidgetDensity::Standard => 7.0,
        WidgetDensity::Expanded => 8.0,
    };
    let dot_color = match timing {
        EventTiming::Celebrated => theme.celebrated_ink,
        EventTiming::Today { .. } => theme.today_ink,
        EventTiming::Urgent { .. } => theme.urgent_ink,
        _ => swatch.dot,
    };

    let title_font = match density {
        WidgetDensity::Compact => font_label(),
        WidgetDensity::Standard => {
            if vw < 245.0 {
                TextStyle::new(13.5, 600.0).lh(18.5).tracking(-0.1)
            } else {
                font_card_title()
            }
        }
        WidgetDensity::Expanded => TextStyle::new(15.5, 650.0).lh(21.0).tracking(-0.15),
    };

    row()
        .w_full()
        .min_w(0.0)
        .items_center()
        .gap(if density == WidgetDensity::Compact {
            5.0
        } else {
            7.0
        })
        .child(
            el().size(dot_size, dot_size)
                .radius(dot_size * 0.5)
                .fill(dot_color)
                .shrink_by(0.0)
                .a11y_hidden(),
        )
        .child(
            text(&event.title)
                .font(title_font)
                .color(theme.text)
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
}

fn build_quick_actions(
    event_id: i64,
    layer: WidgetLayer,
    density: WidgetDensity,
    hover_none: bool,
    theme: &UiTheme,
    chrome: &SurfaceChrome,
) -> El {
    let btn_size = density.quick_button_size();
    let icon_size = density.quick_icon_size();
    let rest_opacity = if hover_none { 1.0 } else { 0.0 };

    let layer_tooltip = format!("Layer: {} — click to cycle", layer.label());
    let layer_btn = quick_icon_button(
        format!("widget-layer-btn-{event_id}"),
        &icons::LAYERS,
        icon_size,
        btn_size,
        theme.text_secondary,
        chrome,
        &layer_tooltip,
        &layer_tooltip,
    )
    .on_press(move |state: &mut AppState, tx: &mut Tx| {
        state.cycle_widget_layer(event_id, tx);
    });

    let open_main_btn = quick_icon_button(
        format!("widget-open-main-btn-{event_id}"),
        &icons::EXTERNAL_LINK,
        icon_size,
        btn_size,
        theme.text_secondary,
        chrome,
        "Open in Minimaldoro",
        "Open in Minimaldoro",
    )
    .on_press(move |state: &mut AppState, tx: &mut Tx| {
        focus_event_in_main_window(state, event_id, tx);
    });

    let close_btn = quick_icon_button(
        format!("widget-close-btn-{event_id}"),
        &icons::CLOSE,
        icon_size,
        btn_size,
        theme.text_secondary,
        chrome,
        "Unpin widget",
        "Unpin widget",
    )
    .on_press(move |state: &mut AppState, tx: &mut Tx| {
        let had_handle = state.widget_windows.contains_key(&event_id);
        state.unpin_widget(event_id, tx);
        if !had_handle && !state.headless {
            tx.close_window();
        }
    });

    row()
        .key(format!("widget-quick-actions-{event_id}"))
        .items_center()
        .px(3.0)
        .py(2.0)
        .gap(if density == WidgetDensity::Expanded {
            3.0
        } else {
            2.0
        })
        .radius(9.0)
        .continuous_corners()
        .fill(theme.surface_elevated.alpha(0.95))
        .border(1.0, theme.border)
        .shadow(2.0, 8.0, theme.shadow_card)
        .no_window_drag()
        .group_opacity(rest_opacity, 1.0)
        .child(layer_btn)
        .child(open_main_btn)
        .child(close_btn)
}

#[allow(clippy::too_many_arguments)]
fn quick_icon_button(
    key: String,
    glyph: &'static Icon,
    icon_size: f32,
    btn_size: f32,
    ink: Color,
    chrome: &SurfaceChrome,
    a11y_label: &str,
    tooltip: &str,
) -> El {
    el().key(key)
        .role("button")
        .label(a11y_label)
        .help(tooltip)
        .no_window_drag()
        .size(btn_size, btn_size)
        .center()
        .radius(6.0)
        .fill(Color::TRANSPARENT)
        .hover_fill(chrome.button_hover_fill)
        .press_fill(chrome.button_press_fill)
        .press_scale(0.92)
        .cursor(Cursor::Pointer)
        .child(icon(glyph, icon_size).color(ink))
}

fn build_hero_section(
    timing: EventTiming,
    density: WidgetDensity,
    style: WidgetStyle,
    theme: &UiTheme,
    swatch: &SwatchTokens,
) -> El {
    let numeral_size = density.numeral_size();
    let unit_font = match density {
        WidgetDensity::Compact => font_caption(),
        WidgetDensity::Standard => font_label(),
        WidgetDensity::Expanded => font_body(),
    };
    let minimal_bold_unit = if style == WidgetStyle::Minimal {
        match density {
            WidgetDensity::Compact => TextStyle::new(11.5, 600.0).lh(15.5),
            WidgetDensity::Standard => TextStyle::new(13.0, 650.0).lh(17.5),
            WidgetDensity::Expanded => TextStyle::new(14.0, 600.0).lh(19.5),
        }
    } else {
        unit_font
    };

    match timing {
        EventTiming::Today {
            hours_left,
            minutes_left,
        } => {
            let has_countdown = hours_left.is_some() || minutes_left.is_some();
            let countdown_text = timing.unit_label();
            let headline_size = match density {
                WidgetDensity::Compact => {
                    if has_countdown {
                        22.0
                    } else {
                        26.0
                    }
                }
                WidgetDensity::Standard => 32.0,
                WidgetDensity::Expanded => 44.0,
            };
            let sparkle_size = match density {
                WidgetDensity::Compact => 14.0,
                WidgetDensity::Standard => 18.0,
                WidgetDensity::Expanded => 22.0,
            };

            let headline = row()
                .items_center()
                .gap(if density == WidgetDensity::Compact {
                    5.0
                } else {
                    7.0
                })
                .child(icon(&icons::SPARKLE, sparkle_size).color(theme.today_ink))
                .child(
                    text("Today")
                        .font(font_hero_numeral(headline_size))
                        .color(theme.today_ink),
                );

            match density {
                WidgetDensity::Compact => {
                    let mut line = row().w_full().items_center().gap(6.0).child(headline);
                    if has_countdown {
                        line = line.child(
                            text(countdown_text)
                                .font(font_caption())
                                .color(theme.today_ink)
                                .truncate(),
                        );
                    }
                    line
                }
                WidgetDensity::Standard | WidgetDensity::Expanded => {
                    let badge = status_pill_with_icon(
                        Some(&icons::CLOCK),
                        &countdown_text,
                        theme.today_bg,
                        theme.today_border,
                        theme.today_ink,
                        density,
                    );
                    col()
                        .w_full()
                        .items_start()
                        .gap(if density == WidgetDensity::Expanded {
                            6.0
                        } else {
                            4.0
                        })
                        .child(headline)
                        .child(badge)
                }
            }
        }
        EventTiming::Urgent { days } => {
            let unit = if days == 1 { "day left" } else { "days left" };
            let pill_label = if days == 1 { "Tomorrow" } else { "Soon" };

            let figure = row()
                .min_w(0.0)
                .shrink()
                .items_baseline()
                .gap(if density == WidgetDensity::Compact {
                    5.0
                } else {
                    8.0
                })
                .child(
                    text(days.to_string())
                        .font(font_hero_numeral(numeral_size))
                        .color(theme.urgent_ink),
                )
                .child(
                    text(unit)
                        .font(minimal_bold_unit)
                        .color(theme.urgent_ink)
                        .truncate(),
                );

            let mut line = row()
                .w_full()
                .items_center()
                .justify_between()
                .gap(8.0)
                .child(figure);

            if density != WidgetDensity::Compact {
                line = line.child(status_pill_with_icon(
                    None,
                    pill_label,
                    theme.urgent_bg,
                    theme.urgent_border,
                    theme.urgent_ink,
                    density,
                ));
            }
            line
        }
        EventTiming::Upcoming { days } => {
            let unit = if days == 1 { "day left" } else { "days left" };
            let unit_color = if style == WidgetStyle::Minimal {
                swatch.ink
            } else {
                theme.text_secondary
            };

            let figure = row()
                .min_w(0.0)
                .shrink()
                .items_baseline()
                .gap(if density == WidgetDensity::Compact {
                    5.0
                } else {
                    8.0
                })
                .child(
                    text(days.to_string())
                        .font(font_hero_numeral(numeral_size))
                        .color(swatch.ink),
                )
                .child(
                    text(unit)
                        .font(minimal_bold_unit)
                        .color(unit_color)
                        .truncate(),
                );

            let mut line = row()
                .w_full()
                .items_center()
                .justify_between()
                .gap(8.0)
                .child(figure);

            if density == WidgetDensity::Expanded {
                line = line.child(status_pill_with_icon(
                    None,
                    "Upcoming",
                    swatch.soft_bg,
                    swatch.soft_border,
                    swatch.ink,
                    density,
                ));
            }
            line
        }
        EventTiming::Past { days_ago } => {
            let unit = if days_ago == 1 { "day ago" } else { "days ago" };

            let figure = row()
                .min_w(0.0)
                .shrink()
                .items_baseline()
                .gap(if density == WidgetDensity::Compact {
                    5.0
                } else {
                    8.0
                })
                .child(
                    text(days_ago.to_string())
                        .font(font_hero_numeral(numeral_size))
                        .color(theme.text_secondary),
                )
                .child(
                    text(unit)
                        .font(minimal_bold_unit)
                        .color(theme.text_muted)
                        .truncate(),
                );

            let mut line = row()
                .w_full()
                .items_center()
                .justify_between()
                .gap(8.0)
                .child(figure);

            if density != WidgetDensity::Compact {
                line = line.child(status_pill_with_icon(
                    None,
                    "Past",
                    theme.surface_muted,
                    theme.border,
                    theme.text_secondary,
                    density,
                ));
            }
            line
        }
        EventTiming::Celebrated => {
            let (badge_dim, check_dim, title_size) = match density {
                WidgetDensity::Compact => (20.0, 11.5, 18.0),
                WidgetDensity::Standard => (26.0, 14.0, 22.0),
                WidgetDensity::Expanded => (34.0, 18.0, 28.0),
            };

            let check_badge = el()
                .size(badge_dim, badge_dim)
                .radius(badge_dim * 0.5)
                .center()
                .fill(theme.celebrated_bg)
                .border(1.0, theme.celebrated_border)
                .child(icon(&icons::CHECK, check_dim).color(theme.celebrated_ink));

            row()
                .w_full()
                .items_center()
                .gap(if density == WidgetDensity::Compact {
                    6.0
                } else {
                    10.0
                })
                .child(check_badge)
                .child(
                    text("Celebrated")
                        .font(font_hero_numeral(title_size))
                        .color(theme.celebrated_ink)
                        .truncate(),
                )
        }
    }
}

fn status_pill_with_icon(
    glyph: Option<&'static Icon>,
    label: &str,
    bg: Color,
    border: Color,
    ink: Color,
    density: WidgetDensity,
) -> El {
    let mut pill = row()
        .w_fit()
        .items_center()
        .gap(4.0)
        .px(if density == WidgetDensity::Expanded {
            8.0
        } else {
            6.5
        })
        .py(if density == WidgetDensity::Expanded {
            3.0
        } else {
            2.0
        })
        .radius(999.0)
        .fill(bg)
        .border(1.0, border);

    if let Some(ic) = glyph {
        pill = pill.child(icon(ic, 11.0).color(ink));
    }

    pill.child(text(label).font(font_micro()).color(ink))
}

fn build_footer(
    event: &Event,
    formatted_date: &str,
    density: WidgetDensity,
    vw: f32,
    theme: &UiTheme,
    swatch: &SwatchTokens,
    chrome: &SurfaceChrome,
) -> El {
    let has_recurrence = event.recurrence != Recurrence::None;
    let has_reminder = event.reminder != Reminder::None;

    let date_item = row()
        .grow(1.0)
        .min_w(0.0)
        .items_center()
        .gap(if density == WidgetDensity::Compact {
            4.0
        } else {
            5.0
        })
        .child(
            icon(
                &icons::CALENDAR,
                if density == WidgetDensity::Expanded {
                    12.0
                } else {
                    11.0
                },
            )
            .color(theme.text_muted),
        )
        .child(
            text(formatted_date)
                .font(font_caption())
                .color(theme.text_secondary)
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        );

    let mut meta_indicators = row().items_center().gap(6.0);
    let mut has_meta = false;

    match density {
        WidgetDensity::Compact => {
            if vw >= 195.0 {
                if has_recurrence {
                    has_meta = true;
                    meta_indicators = meta_indicators.child(
                        el().help(format!("Repeats {}", event.recurrence.label()))
                            .child(icon(&icons::REPEAT, 10.5).color(swatch.ink)),
                    );
                }
                if has_reminder {
                    has_meta = true;
                    meta_indicators = meta_indicators.child(
                        el().help(format!("Reminder: {}", event.reminder.as_str()))
                            .child(icon(&icons::BELL, 10.5).color(theme.text_muted)),
                    );
                }
            }
        }
        WidgetDensity::Standard => {
            if has_recurrence {
                has_meta = true;
                let mut rec = row()
                    .items_center()
                    .gap(3.0)
                    .help(format!("Repeats {}", event.recurrence.label()))
                    .child(icon(&icons::REPEAT, 11.0).color(swatch.ink));
                if vw >= 270.0 {
                    rec = rec.child(
                        text(event.recurrence.label())
                            .font(font_micro())
                            .color(theme.text_muted),
                    );
                }
                meta_indicators = meta_indicators.child(rec);
            }
            if has_reminder {
                has_meta = true;
                meta_indicators = meta_indicators.child(
                    el().help(format!("Reminder: {}", event.reminder.as_str()))
                        .child(icon(&icons::BELL, 11.0).color(theme.text_muted)),
                );
            }
        }
        WidgetDensity::Expanded => {
            if has_recurrence {
                has_meta = true;
                meta_indicators = meta_indicators.child(
                    row()
                        .items_center()
                        .gap(4.0)
                        .help(format!("Repeats {}", event.recurrence.label()))
                        .child(icon(&icons::REPEAT, 11.5).color(swatch.ink))
                        .child(
                            text(event.recurrence.label())
                                .font(font_caption())
                                .color(theme.text_secondary),
                        ),
                );
            }
            if has_reminder {
                has_meta = true;
                meta_indicators = meta_indicators.child(
                    row()
                        .items_center()
                        .gap(4.0)
                        .help(format!("Reminder: {}", event.reminder.as_str()))
                        .child(icon(&icons::BELL, 11.5).color(theme.text_muted))
                        .child(
                            text(event.reminder.short_label())
                                .font(font_caption())
                                .color(theme.text_secondary),
                        ),
                );
            }
        }
    }

    // Reserve right clearance so footer indicators never collide with the
    // 16×16 bottom-right native resize handle and grip.
    let mut footer_row = row()
        .w_full()
        .items_center()
        .justify_between()
        .gap(8.0)
        .pr(12.0)
        .child(date_item);

    if has_meta {
        footer_row = footer_row.child(meta_indicators);
    }

    if density == WidgetDensity::Expanded {
        col()
            .w_full()
            .gap(8.0)
            .child(hairline(chrome.divider).w_full())
            .child(footer_row)
    } else {
        footer_row
    }
}

/// Subtle diagonal grip indicator drawn beneath the bottom-right native resize
/// hit target (`ResizeEdge::SouthEast`).
fn build_resize_grip_visual(color: Color, hover_none: bool) -> El {
    let grip = Shape::new()
        .segment([3.5, 10.5], [10.5, 3.5], 1.25, LineCap::Round, color)
        .segment([7.2, 10.5], [10.5, 7.2], 1.25, LineCap::Round, color);

    let rest = if hover_none { 0.45 } else { 0.22 };
    el().key("widget-resize-grip-visual")
        .pin(None, None, Some(4.0), Some(4.0))
        .size(12.0, 12.0)
        .shape(grip)
        .group_opacity(rest, 0.78)
        .a11y_hidden()
}

/// Native right-edge resize strip (`ResizeEdge::East`).
///
/// Kept intentionally bare (no `.no_window_drag()`, no press handlers) so
/// Rune's `bare_resize_edge` dispatches OS-native resizing on Windows & Linux.
fn build_east_resize_handle(density: WidgetDensity) -> El {
    el().key("widget-resize-east")
        .pin(
            None,
            Some(density.east_resize_top_clear()),
            Some(0.0),
            Some(16.0),
        )
        .w(6.0)
        .window_resize(ResizeEdge::East)
        .cursor(Cursor::ResizeEw)
        .a11y_hidden()
}

/// Native bottom-edge resize strip (`ResizeEdge::South`).
fn build_south_resize_handle() -> El {
    el().key("widget-resize-south")
        .pin(Some(14.0), None, Some(16.0), Some(0.0))
        .h(6.0)
        .window_resize(ResizeEdge::South)
        .cursor(Cursor::ResizeNs)
        .a11y_hidden()
}

/// Native bottom-right corner resize hit target (`ResizeEdge::SouthEast`).
fn build_southeast_resize_handle() -> El {
    el().key("widget-resize-southeast")
        .pin(None, None, Some(0.0), Some(0.0))
        .size(16.0, 16.0)
        .window_resize(ResizeEdge::SouthEast)
        .cursor(Cursor::ResizeNwse)
        .a11y_hidden()
}

/// Reveals and focuses the main Minimaldoro window with `event_id` highlighted.
fn focus_event_in_main_window(s: &mut AppState, event_id: i64, tx: &mut Tx) {
    s.active_filter = EventFilter::All;
    if !s.search_edit.text.is_empty() {
        s.search_edit = TextEdit::default();
    }
    s.close_modal();
    if s.event_by_id(event_id).is_some() {
        s.highlighted_event_id = Some(event_id);
    }
    if let Some(main_win) = &s.main_window {
        main_win.open();
    } else if let Some(app) = &s.app_handle {
        app.open();
    }
    tx.focus_window(MAIN_WINDOW_KEY);
}
