//! Main dashboard window view for Minimaldoro.
//!
//! Renders the custom frameless titlebar, Next-Up editorial spotlight strip,
//! accessible filter tablist with live count pills, search & sort bar,
//! responsive CSS Grid of countdown cards (or contextual empty state),
//! minimal local-first footer, and layered modal / toast / popup-menu overlays.

use rune::{
    Align, Color, Cursor, Cx, El, Orientation, ScrollSpec, Tx, col, el, icon, row, text, text_input,
};
use rune_kit::{Kit, Menu};

use crate::backend::platform;
use crate::domain::date::{EventTiming, compute_timing, effective_date, format_event_date};
use crate::domain::{Event, EventFilter, ThemeMode};
use crate::state::{AboutTab, ActiveModal, AppState, FilterCounts};
use crate::ui::components::{icon_btn, primary_button, secondary_button, status_badge, toast_bar};
use crate::ui::event_card::event_card;
use crate::ui::icons;
use crate::ui::modals::render_active_modal;
use crate::ui::theme::{
    UiTheme, font_app_title, font_body, font_caption, font_card_title, font_label, font_micro,
    font_modal_title, font_mono,
};

/// Top-level Rune view function for the primary Minimaldoro window.
pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    if let Some(event_id) = s.widget_preview_event_id {
        return crate::ui::widget_view::render_widget_for_event(s, event_id, cx);
    }

    let dark = s.is_dark(cx.system_dark());
    let t = UiTheme::new(dark);
    let kit = t.kit();
    let reduced_motion = cx.system_reduced_motion();
    let insets = cx.chrome_insets();

    let counts = s.filter_counts();
    let visible = s.visible_events();
    let search_empty = s.search_edit.text.trim().is_empty();

    let titlebar = build_titlebar(s, insets.leading, insets.trailing, insets.height, &t);

    let mut workspace = col().key("main-workspace").w_full().grow(1.0).min_h(0.0);

    if search_empty && let Some(next_event) = s.next_upcoming_event() {
        workspace = workspace.child(
            col()
                .w_full()
                .px(20.0)
                .pt(14.0)
                .child(build_spotlight_strip(
                    next_event,
                    s.today,
                    counts,
                    s.widgets.len(),
                    &t,
                )),
        );
    }

    workspace = workspace
        .child(build_nav_toolbar(s, counts, &t))
        .child(build_card_viewport(s, &visible, &t, &kit, reduced_motion));

    let footer = build_footer(s, &t);

    let body = col()
        .key("main-window-root")
        .w_full()
        .h_full()
        .fill(t.canvas)
        .child(titlebar)
        .child(workspace)
        .child(footer);

    let mut layer: Vec<El> = Vec::new();

    if let Some(modal_el) = render_active_modal(s, &t, &kit) {
        layer.push(modal_el.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
    }

    if let Some(toast) = &s.toast {
        layer.push(
            row()
                .key("toast-layer")
                .pin(Some(16.0), None, Some(16.0), Some(24.0))
                .justify_center()
                .child(toast_bar(toast, &t)),
        );
    }

    if let Some(req) = &s.pending_popup_menu {
        let _ = Menu::from_popup_menu(
            "popup-menu-fallback",
            req,
            |s: &mut AppState, picked: Option<&str>, tx: &mut Tx| {
                s.pending_popup_menu = None;
                tx.resolve_popup_menu(picked);
            },
        )
        .build(&kit, &mut layer);
    }

    rune_kit::root(body, layer)
}

fn build_titlebar(
    s: &AppState,
    leading_inset: f32,
    trailing_inset: f32,
    chrome_height: f32,
    t: &UiTheme,
) -> El {
    let height = chrome_height.max(46.0);
    let pad_left = leading_inset.max(16.0);
    let pad_right = trailing_inset.max(16.0);

    let brand = row()
        .key("titlebar-brand")
        .gap(9.0)
        .center_y()
        .child(
            el().size(26.0, 26.0)
                .center()
                .continuous_corners()
                .radius(8.0)
                .fill(t.accent_soft)
                .border(1.0, t.accent_border)
                .a11y_hidden()
                .child(icon(&icons::LOGO_MARK, 15.0).color(t.accent).a11y_hidden()),
        )
        .child(
            text("Minimaldoro")
                .font(font_app_title())
                .color(t.text)
                .role("heading"),
        );

    let (theme_icon, theme_label) = match s.settings.theme {
        ThemeMode::Light => (&icons::SUN, "Theme: Light (click to switch)"),
        ThemeMode::Dark => (&icons::MOON, "Theme: Dark (click to switch)"),
        ThemeMode::System => (&icons::MONITOR, "Theme: System (click to switch)"),
    };

    let theme_btn = icon_btn(
        "btn-theme-cycle",
        theme_icon,
        theme_label,
        false,
        t,
        |s: &mut AppState, tx: &mut Tx| {
            let next = cycle_theme_mode(s.settings.theme);
            s.set_theme_mode(next, tx);
            platform::sync_tray_and_badge(s);
        },
    )
    .no_window_drag();

    let settings_btn = icon_btn(
        "btn-settings",
        &icons::SETTINGS,
        "Settings",
        matches!(s.modal, ActiveModal::Settings),
        t,
        |s: &mut AppState, _| s.open_settings_modal(),
    )
    .no_window_drag();

    let new_event_btn = primary_button(
        "btn-new-event",
        "New Event",
        Some(&icons::PLUS),
        t,
        |s: &mut AppState, _| s.open_new_event_modal(),
    )
    .no_window_drag();

    let controls = row()
        .key("titlebar-controls")
        .gap(8.0)
        .center_y()
        .no_window_drag()
        .child(theme_btn)
        .child(settings_btn)
        .child(new_event_btn);

    row()
        .key("main-titlebar")
        .w_full()
        .h(height)
        .pl(pad_left)
        .pr(pad_right)
        .center_y()
        .justify_between()
        .gap(12.0)
        .fill(t.chrome_bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.divider)
        .window_drag()
        .child(brand)
        .child(controls)
}

fn build_spotlight_strip(
    event: &Event,
    today: chrono::NaiveDate,
    counts: FilterCounts,
    pinned_count: usize,
    t: &UiTheme,
) -> El {
    let event_id = event.id;
    let sw = t.swatch(event.color);
    let timing = compute_timing(event, today, None);
    let eff_date = effective_date(event, today);
    let date_label = eff_date
        .map(|d| format_event_date(d, today, event.time_hm.as_deref()))
        .unwrap_or_else(|| event.date.clone());

    let (badge_bg, badge_border, badge_fg, card_border) = match timing {
        EventTiming::Today { .. } => (t.today_bg, t.today_border, t.today_ink, t.today_border),
        EventTiming::Urgent { .. } => (t.urgent_bg, t.urgent_border, t.urgent_ink, t.urgent_border),
        _ => (sw.soft_bg, sw.soft_border, sw.ink, t.border),
    };

    let subtitle = format!("{date_label} · {}", timing.unit_label());
    let spotlight_a11y = format!(
        "Next up {} {} — {}",
        timing.compact_badge(),
        event.title,
        subtitle
    );

    let spotlight_target = col()
        .key("hero-spotlight-card")
        .grow(1.0)
        .min_w(0.0)
        .px(8.0)
        .py(5.0)
        .gap(3.0)
        .continuous_corners()
        .radius(10.0)
        .hover_fill(t.surface_hover)
        .press_fill(t.surface_muted)
        .hover_alone()
        .focusable(true)
        .focus_ring(2.0, 2.0, t.accent)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .role("button")
        .label(spotlight_a11y)
        .on_press(move |s: &mut AppState, tx: &mut Tx| {
            s.active_filter = EventFilter::All;
            s.highlighted_event_id = Some(event_id);
            tx.scroll_into_view(format!("event-card-{event_id}"));
            s.open_edit_event_modal(event_id);
        })
        .child(
            row()
                .gap(7.0)
                .center_y()
                .child(el().size(8.0, 8.0).radius(999.0).fill(sw.dot).a11y_hidden())
                .child(text("NEXT UP").font(font_micro()).color(sw.ink))
                .child(status_badge(
                    "spotlight-countdown-badge",
                    timing.compact_badge(),
                    badge_bg,
                    badge_border,
                    badge_fg,
                )),
        )
        .child(
            text(event.title.clone())
                .font(font_card_title())
                .color(t.text)
                .w_full()
                .shrink()
                .truncate()
                .help_when_truncated(event.title.clone()),
        )
        .child(
            text(subtitle)
                .font(font_caption())
                .color(t.text_secondary)
                .w_full()
                .shrink()
                .truncate(),
        );

    let stats = row()
        .key("spotlight-stats")
        .gap(8.0)
        .center_y()
        .shrink_by(0.0)
        .child(build_stat_pill(
            "stat-upcoming",
            counts.upcoming,
            "Upcoming",
            Some(EventFilter::Upcoming),
            t,
        ))
        .child(build_stat_pill(
            "stat-pinned",
            pinned_count,
            "Pinned",
            None,
            t,
        ))
        .child(build_stat_pill(
            "stat-celebrated",
            counts.celebrated,
            "Celebrated",
            Some(EventFilter::Celebrated),
            t,
        ));

    row()
        .key("hero-spotlight-strip")
        .w_full()
        .items_stretch()
        .continuous_corners()
        .radius(16.0)
        .clip_rounded(16.0)
        .fill(t.surface_elevated)
        .linear_gradient(
            90_f32.to_radians(),
            [(0.0, sw.soft_bg), (0.38, t.surface), (1.0, t.surface)],
        )
        .border(1.0, card_border)
        .shadow(2.0, 12.0, t.shadow_card)
        .child(el().w(4.0).fill(sw.strip).a11y_hidden())
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .px(12.0)
                .py(9.0)
                .gap(12.0)
                .center_y()
                .justify_between()
                .child(spotlight_target)
                .child(stats),
        )
}

fn build_stat_pill(
    key: &'static str,
    count: usize,
    label: &'static str,
    target_filter: Option<EventFilter>,
    t: &UiTheme,
) -> El {
    let base = col()
        .key(key)
        .min_w(64.0)
        .px(10.0)
        .py(6.0)
        .gap(1.0)
        .items_center()
        .continuous_corners()
        .radius(10.0)
        .fill(t.surface_muted)
        .border(1.0, t.border)
        .child(text(count.to_string()).font(font_mono()).color(t.text))
        .child(text(label).font(font_micro()).color(t.text_muted));

    if let Some(filter) = target_filter {
        base.hover_fill(t.surface_hover)
            .hover_border(t.border_strong)
            .press_scale(0.97)
            .hover_alone()
            .focusable(true)
            .focus_ring(2.0, 2.0, t.accent)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .role("button")
            .label(format!("{count} {label} — filter list"))
            .on_press(move |s: &mut AppState, _: &mut Tx| {
                s.active_filter = filter;
            })
    } else {
        base.role("status")
            .label(format!("{count} {label} widgets"))
    }
}

fn build_nav_toolbar(s: &AppState, counts: FilterCounts, t: &UiTheme) -> El {
    let mut tabs = row()
        .key("filter-tablist")
        .role("tablist")
        .orientation(Orientation::Horizontal)
        .label("Filter events")
        .padding(3.0)
        .gap(2.0)
        .center_y()
        .continuous_corners()
        .radius(11.0)
        .fill(t.surface_muted)
        .border(1.0, t.border);

    for filter in EventFilter::ALL {
        let count = match filter {
            EventFilter::All => counts.all,
            EventFilter::Upcoming => counts.upcoming,
            EventFilter::Past => counts.past,
            EventFilter::Celebrated => counts.celebrated,
        };
        let is_active = s.active_filter == filter;

        let (tab_bg, tab_border, label_fg, badge_bg, badge_fg) = if is_active {
            (t.surface, t.border, t.text, t.accent_soft, t.today_ink)
        } else {
            (
                Color::TRANSPARENT,
                Color::TRANSPARENT,
                t.text_secondary,
                t.surface,
                t.text_muted,
            )
        };

        let mut tab = row()
            .key(format!("filter-tab-{}", filter_slug(filter)))
            .h(28.0)
            .px(10.0)
            .gap(6.0)
            .center()
            .continuous_corners()
            .radius(8.0)
            .fill(tab_bg)
            .border(1.0, tab_border)
            .hover_fill(if is_active {
                t.surface
            } else {
                t.surface_hover
            })
            .press_scale(0.98)
            .hover_alone()
            .focusable(true)
            .focus_ring(2.0, 2.0, t.accent)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .role("tab")
            .checked(is_active)
            .label(format!("{} ({count})", filter.label()))
            .on_press(move |s: &mut AppState, _: &mut Tx| {
                s.active_filter = filter;
            })
            .child(text(filter.label()).font(font_label()).color(label_fg))
            .child(
                row()
                    .h(18.0)
                    .min_w(18.0)
                    .px(5.0)
                    .center()
                    .radius(999.0)
                    .fill(badge_bg)
                    .child(text(count.to_string()).font(font_micro()).color(badge_fg)),
            );

        if is_active {
            tab = tab.shadow(1.0, 3.0, t.shadow_card);
        }

        tabs = tabs.child(tab);
    }

    let has_search = !s.search_edit.text.is_empty();
    let mut search_box = row()
        .key("search-box")
        .h(34.0)
        .grow(1.0)
        .min_w(140.0)
        .max_w(240.0)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .continuous_corners()
        .radius(10.0)
        .fill(t.surface)
        .border(
            1.0,
            if has_search {
                t.accent_border
            } else {
                t.border
            },
        )
        .hover_border(t.border_strong)
        .child(icon(&icons::SEARCH, 13.5).color(t.text_muted).a11y_hidden())
        .child(
            text_input(&s.search_edit, font_body())
                .key("search-input")
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .placeholder("Search events…", t.text_muted)
                .color(t.text)
                .caret(t.accent, t.accent_soft)
                .label("Search events")
                .on_edit(|s: &mut AppState| &mut s.search_edit),
        );

    if has_search {
        search_box = search_box.child(
            row()
                .key("btn-search-clear")
                .size(24.0, 24.0)
                .center()
                .radius(999.0)
                .fill(t.surface_muted)
                .hover_fill(t.surface_hover)
                .press_scale(0.92)
                .hover_alone()
                .focusable(true)
                .focus_ring(2.0, 2.0, t.accent)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .role("button")
                .label("Clear search")
                .help("Clear search")
                .on_press(|s: &mut AppState, _: &mut Tx| {
                    s.search_edit.clear();
                })
                .child(
                    icon(&icons::CLOSE, 11.5)
                        .color(t.text_secondary)
                        .a11y_hidden(),
                ),
        );
    }

    let sort_label = s.settings.sort_order.label();
    let sort_btn = row()
        .key("btn-sort-cycle")
        .h(34.0)
        .px(11.0)
        .gap(6.0)
        .center()
        .shrink_by(0.0)
        .continuous_corners()
        .radius(10.0)
        .fill(t.surface)
        .border(1.0, t.border)
        .shadow(1.0, 2.0, t.shadow_card)
        .hover_fill(t.surface_hover)
        .hover_border(t.border_strong)
        .press_fill(t.surface_muted)
        .press_scale(0.97)
        .hover_alone()
        .focusable(true)
        .focus_ring(2.0, 2.0, t.accent)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .role("button")
        .label(format!("Sort order: {sort_label}"))
        .help("Cycle sort order")
        .on_press(|s: &mut AppState, tx: &mut Tx| {
            let next = s.settings.sort_order.cycle();
            s.set_sort_order(next, tx);
        })
        .child(
            icon(&icons::SORT, 13.5)
                .color(t.text_secondary)
                .a11y_hidden(),
        )
        .child(text(sort_label).font(font_label()).color(t.text));

    let right_controls = row()
        .key("toolbar-search-sort")
        .grow(1.0)
        .min_w(240.0)
        .gap(8.0)
        .center_y()
        .justify_end()
        .child(search_box)
        .child(sort_btn);

    row()
        .key("nav-toolbar")
        .w_full()
        .px(20.0)
        .pt(14.0)
        .pb(10.0)
        .gap(10.0)
        .center_y()
        .justify_between()
        .flex_wrap()
        .child(tabs)
        .child(right_controls)
}

fn build_card_viewport(
    s: &AppState,
    visible: &[&Event],
    t: &UiTheme,
    kit: &Kit,
    reduced_motion: bool,
) -> El {
    let content = if visible.is_empty() {
        build_empty_state(s, t)
    } else {
        let mut grid = col()
            .key("events-grid")
            .w_full()
            .auto_fit_columns(270.0)
            .gap(16.0);

        for event in visible {
            grid = grid.child(event_card(
                event,
                s.today,
                s.is_pinned(event.id),
                s.highlighted_event_id == Some(event.id),
                t,
                kit,
                reduced_motion,
            ));
        }
        grid
    };

    col()
        .key("events-scroll-area")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .px(20.0)
        .pt(4.0)
        .pb(20.0)
        .child(content)
}

fn build_empty_state(s: &AppState, t: &UiTheme) -> El {
    let query = s.search_edit.text.trim();
    let (emblem_icon, heading, description, action_btn) = if !query.is_empty() {
        (
            &icons::SEARCH,
            "No matching events".to_string(),
            format!(
                "No countdowns matched \"{query}\". Try another keyword or clear your search filter."
            ),
            primary_button(
                "btn-empty-clear-search",
                "Clear search",
                Some(&icons::CLOSE),
                t,
                |s: &mut AppState, _| s.search_edit.clear(),
            ),
        )
    } else {
        match s.active_filter {
            EventFilter::All => (
                &icons::CALENDAR,
                "No countdowns yet".to_string(),
                "Track launches, trips, birthdays, and milestones with calm desktop widgets and timely reminders."
                    .to_string(),
                primary_button(
                    "btn-empty-create",
                    "Create your first event",
                    Some(&icons::PLUS),
                    t,
                    |s: &mut AppState, _| s.open_new_event_modal(),
                ),
            ),
            EventFilter::Upcoming => (
                &icons::CALENDAR,
                "No upcoming events".to_string(),
                "You are all caught up. Add a new date to start a fresh countdown.".to_string(),
                primary_button(
                    "btn-empty-create-upcoming",
                    "Create your first event",
                    Some(&icons::PLUS),
                    t,
                    |s: &mut AppState, _| s.open_new_event_modal(),
                ),
            ),
            EventFilter::Past => (
                &icons::CLOCK,
                "No past events".to_string(),
                "Events whose target date has passed will appear here so you can count up or celebrate them."
                    .to_string(),
                secondary_button(
                    "btn-empty-view-all",
                    "View all events",
                    None,
                    t,
                    |s: &mut AppState, _| s.active_filter = EventFilter::All,
                ),
            ),
            EventFilter::Celebrated => (
                &icons::SPARKLE,
                "No celebrated milestones yet".to_string(),
                "Mark completed countdowns as celebrated to archive them in your milestone gallery."
                    .to_string(),
                secondary_button(
                    "btn-empty-view-all",
                    "View all events",
                    None,
                    t,
                    |s: &mut AppState, _| s.active_filter = EventFilter::All,
                ),
            ),
        }
    };

    let card = col()
        .key("empty-state-card")
        .w_full()
        .max_w(384.0)
        .padding(28.0)
        .gap(14.0)
        .items_center()
        .continuous_corners()
        .radius(18.0)
        .fill(t.surface)
        .border(1.0, t.border)
        .shadow(2.0, 12.0, t.shadow_card)
        .child(
            el().size(48.0, 48.0)
                .center()
                .continuous_corners()
                .radius(14.0)
                .fill(t.accent_soft)
                .border(1.0, t.accent_border)
                .a11y_hidden()
                .child(icon(emblem_icon, 22.0).color(t.accent).a11y_hidden()),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(
                    text(heading)
                        .font(font_modal_title())
                        .color(t.text)
                        .w_full()
                        .wrap()
                        .align(Align::Center),
                )
                .child(
                    text(description)
                        .font(font_body())
                        .color(t.text_secondary)
                        .w_full()
                        .wrap()
                        .align(Align::Center),
                ),
        )
        .child(action_btn);

    col()
        .key("empty-state")
        .w_full()
        .min_h(300.0)
        .center()
        .py(24.0)
        .child(card)
}

fn build_footer(s: &AppState, t: &UiTheme) -> El {
    let mut left = row().gap(10.0).center_y().child(
        row()
            .gap(5.0)
            .center_y()
            .child(icon(&icons::SHIELD, 12.5).color(t.text_muted).a11y_hidden())
            .child(
                text("100% local · Offline")
                    .font(font_caption())
                    .color(t.text_muted),
            ),
    );

    let pinned_count = s.widgets.len();
    if pinned_count > 0 {
        let pinned_label = if pinned_count == 1 {
            "1 pinned widget".to_string()
        } else {
            format!("{pinned_count} pinned widgets")
        };
        left = left.child(status_badge(
            "footer-pinned-badge",
            pinned_label,
            t.accent_soft,
            t.accent_border,
            t.today_ink,
        ));
    }

    let right = row()
        .gap(4.0)
        .center_y()
        .child(footer_link(
            "footer-link-about",
            "About",
            AboutTab::About,
            t,
        ))
        .child(footer_link(
            "footer-link-privacy",
            "Privacy",
            AboutTab::Privacy,
            t,
        ))
        .child(footer_link(
            "footer-link-terms",
            "Terms",
            AboutTab::Terms,
            t,
        ));

    row()
        .key("footer-bar")
        .w_full()
        .h(36.0)
        .px(20.0)
        .center_y()
        .justify_between()
        .gap(12.0)
        .fill(t.chrome_bg)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.divider)
        .child(left)
        .child(right)
}

fn footer_link(key: &'static str, label: &'static str, tab: AboutTab, t: &UiTheme) -> El {
    row()
        .key(key)
        .h(26.0)
        .px(8.0)
        .center()
        .continuous_corners()
        .radius(6.0)
        .fill(Color::TRANSPARENT)
        .hover_fill(t.surface_hover)
        .press_scale(0.97)
        .hover_alone()
        .focusable(true)
        .focus_ring(2.0, 2.0, t.accent)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .on_press(move |s: &mut AppState, _: &mut Tx| {
            s.open_about_modal(tab);
        })
        .child(text(label).font(font_caption()).color(t.text_secondary))
}

fn cycle_theme_mode(current: ThemeMode) -> ThemeMode {
    match current {
        ThemeMode::System => ThemeMode::Light,
        ThemeMode::Light => ThemeMode::Dark,
        ThemeMode::Dark => ThemeMode::System,
    }
}

fn filter_slug(filter: EventFilter) -> &'static str {
    match filter {
        EventFilter::All => "all",
        EventFilter::Upcoming => "upcoming",
        EventFilter::Past => "past",
        EventFilter::Celebrated => "celebrated",
    }
}
