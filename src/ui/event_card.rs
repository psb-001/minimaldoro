//! Elevated countdown event card for Minimaldoro's main grid.
//!
//! Renders an editorial surface with a top 3 pt swatch accent strip, tactile
//! `RollingText` odometer day counters, crisp Light/Dark WCAG AA+ swatches,
//! native OS context menu triggers (right-click & overflow `...`), desktop
//! widget pinning, and click-to-edit / quick-celebrate actions.

use chrono::NaiveDate;
use rune::{Color, Cursor, El, HasPopup, PointerPress, Tx, col, el, hairline, icon, row, text};
use rune_kit::{Kit, RollingText};

use crate::domain::date::{EventTiming, compute_timing, effective_date, format_event_date};
use crate::domain::{Event, Recurrence, Reminder};
use crate::state::AppState;
use crate::ui::components::{icon_btn, status_badge};
use crate::ui::icons;
use crate::ui::theme::{
    UiTheme, font_body_medium, font_caption, font_card_numeral, font_card_title, font_hero_numeral,
    font_label, font_micro,
};

/// Builds an elevated Minimaldoro countdown card for `event` evaluated against `today`.
pub fn event_card(
    event: &Event,
    today: NaiveDate,
    is_pinned: bool,
    is_highlighted: bool,
    t: &UiTheme,
    kit: &Kit,
    reduced_motion: bool,
) -> El {
    let event_id = event.id;
    let celebrated = event.celebrated;
    let sw = t.swatch(event.color);
    let eff_date = effective_date(event, today);
    let timing = compute_timing(event, today, None);
    let date_label = eff_date
        .map(|d| format_event_date(d, today, event.time_hm.as_deref()))
        .unwrap_or_else(|| event.date.clone());

    let strip_color = if celebrated {
        t.celebrated_ink
    } else {
        sw.strip
    };

    let (border_w, border_color, hover_border_color) = if is_highlighted {
        (1.5, t.accent, t.accent)
    } else if celebrated {
        (1.0, t.celebrated_border, t.celebrated_ink.alpha(0.55))
    } else if timing.is_today() {
        (1.0, t.today_border, t.today_ink.alpha(0.55))
    } else if timing.is_urgent() {
        (1.0, t.urgent_border, t.urgent_ink.alpha(0.55))
    } else {
        (1.0, t.border, t.border_strong)
    };

    let card_shadow = if is_highlighted {
        (4.0, 18.0, t.accent.alpha(if t.dark { 0.28 } else { 0.18 }))
    } else {
        (2.0, 10.0, t.shadow_card)
    };

    let a11y_summary = format!(
        "{}, {}, {}",
        event.title,
        timing.compact_badge(),
        date_label
    );

    let header = build_header(event, event_id, is_pinned, celebrated, sw.dot, t);
    let hero = build_hero(event, event_id, &timing, sw.ink, t, kit, reduced_motion);
    let footer = build_footer(event, event_id, celebrated, &date_label, t);

    let mut body = col()
        .w_full()
        .px(16.0)
        .pt(14.0)
        .pb(13.0)
        .gap(11.0)
        .child(header)
        .child(hero);

    if let Some(notes_line) = single_line_notes(&event.notes) {
        body = body.child(
            text(notes_line.clone())
                .font(font_caption())
                .color(t.text_muted)
                .w_full()
                .shrink()
                .truncate()
                .help_when_truncated(notes_line),
        );
    }

    body = body.child(hairline(t.divider).w_full()).child(footer);

    col()
        .key(format!("event-card-{event_id}"))
        .w_full()
        .continuous_corners()
        .radius(16.0)
        .clip_rounded(16.0)
        .fill(t.surface)
        .border(border_w, border_color)
        .shadow(card_shadow.0, card_shadow.1, card_shadow.2)
        .hover_fill(t.surface_elevated)
        .hover_border(hover_border_color)
        .focusable(true)
        .focus_ring(2.0, 2.0, t.accent)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .role("button")
        .label(a11y_summary)
        .on_press(move |s: &mut AppState, _tx: &mut Tx| {
            s.open_edit_event_modal(event_id);
        })
        .on_secondary_press(move |_s: &mut AppState, press: PointerPress, tx: &mut Tx| {
            crate::backend::platform::open_event_context_menu(
                event_id, is_pinned, celebrated, press, tx,
            );
        })
        .child(el().w_full().h(3.0).fill(strip_color).a11y_hidden())
        .child(body)
}

fn build_header(
    event: &Event,
    event_id: i64,
    is_pinned: bool,
    celebrated: bool,
    dot_color: Color,
    t: &UiTheme,
) -> El {
    let pin_btn = icon_btn(
        format!("event-pin-{event_id}"),
        if is_pinned {
            &icons::PIN_FILLED
        } else {
            &icons::PIN
        },
        if is_pinned {
            "Unpin desktop widget"
        } else {
            "Pin to desktop"
        },
        is_pinned,
        t,
        move |s: &mut AppState, tx: &mut Tx| s.toggle_pin_widget(event_id, tx),
    );

    let more_btn = row()
        .key(format!("event-more-{event_id}"))
        .size(30.0, 30.0)
        .center()
        .continuous_corners()
        .radius(8.0)
        .fill(Color::TRANSPARENT)
        .border(1.0, Color::TRANSPARENT)
        .hover_fill(t.surface_hover)
        .hover_border(t.border)
        .press_scale(0.94)
        .hover_alone()
        .focusable(true)
        .focus_ring(2.0, 2.0, t.accent)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .role("button")
        .label(format!("More actions for {}", event.title))
        .help("More actions")
        .has_popup(HasPopup::Menu)
        .on_press(move |_s: &mut AppState, tx: &mut Tx| {
            let press = tx
                .press_point()
                .map(|p| p.window())
                .unwrap_or(PointerPress { x: 0.0, y: 0.0 });
            crate::backend::platform::open_event_context_menu(
                event_id, is_pinned, celebrated, press, tx,
            );
        })
        .child(
            icon(&icons::MORE, 15.0)
                .color(t.text_secondary)
                .a11y_hidden(),
        );

    row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(
            el().size(8.0, 8.0)
                .radius(999.0)
                .fill(if celebrated {
                    t.celebrated_ink
                } else {
                    dot_color
                })
                .a11y_hidden(),
        )
        .child(
            text(event.title.clone())
                .font(font_card_title())
                .color(if celebrated { t.text_secondary } else { t.text })
                .grow(1.0)
                .shrink()
                .truncate()
                .help_when_truncated(event.title.clone()),
        )
        .child(row().center_y().gap(4.0).child(pin_btn).child(more_btn))
}

fn build_hero(
    event: &Event,
    event_id: i64,
    timing: &EventTiming,
    swatch_ink: Color,
    t: &UiTheme,
    kit: &Kit,
    reduced_motion: bool,
) -> El {
    match timing {
        EventTiming::Today { .. } => row()
            .w_full()
            .min_h(46.0)
            .center_y()
            .justify_between()
            .gap(10.0)
            .child(
                text("Today")
                    .font(font_hero_numeral(38.0))
                    .color(t.today_ink),
            )
            .child(status_badge(
                format!("event-status-{event_id}"),
                timing.unit_label(),
                t.today_bg,
                t.today_border,
                t.today_ink,
            )),

        EventTiming::Urgent { days } => row()
            .w_full()
            .min_h(46.0)
            .center_y()
            .justify_between()
            .gap(10.0)
            .child(
                row()
                    .items_end()
                    .gap(8.0)
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .child(
                        RollingText::new(format!("event-num-{event_id}"), days.to_string())
                            .font(font_card_numeral())
                            .color(t.urgent_ink)
                            .duration(0.36)
                            .reduced_motion(reduced_motion)
                            .build(kit),
                    )
                    .child(
                        text(timing.unit_label())
                            .font(font_body_medium())
                            .color(t.text_secondary)
                            .pb(6.0)
                            .shrink()
                            .truncate(),
                    ),
            )
            .child(status_badge(
                format!("event-status-{event_id}"),
                "Urgent",
                t.urgent_bg,
                t.urgent_border,
                t.urgent_ink,
            )),

        EventTiming::Upcoming { days } => row()
            .w_full()
            .min_h(46.0)
            .items_end()
            .gap(8.0)
            .child(
                RollingText::new(format!("event-num-{event_id}"), days.to_string())
                    .font(font_card_numeral())
                    .color(swatch_ink)
                    .duration(0.36)
                    .reduced_motion(reduced_motion)
                    .build(kit),
            )
            .child(
                text(timing.unit_label())
                    .font(font_body_medium())
                    .color(t.text_secondary)
                    .pb(6.0)
                    .shrink()
                    .truncate(),
            ),

        EventTiming::Past { days_ago } => row()
            .w_full()
            .min_h(46.0)
            .center_y()
            .justify_between()
            .gap(10.0)
            .child(
                row()
                    .items_end()
                    .gap(8.0)
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .child(
                        RollingText::new(format!("event-num-{event_id}"), days_ago.to_string())
                            .font(font_card_numeral())
                            .color(t.text_secondary)
                            .duration(0.36)
                            .reduced_motion(reduced_motion)
                            .build(kit),
                    )
                    .child(
                        text(timing.unit_label())
                            .font(font_body_medium())
                            .color(t.text_muted)
                            .pb(6.0)
                            .shrink()
                            .truncate(),
                    ),
            )
            .child(status_badge(
                format!("event-status-{event_id}"),
                "Past",
                t.surface_muted,
                t.border,
                t.text_muted,
            )),

        EventTiming::Celebrated => {
            let pill = row()
                .key(format!("event-status-{event_id}"))
                .h(30.0)
                .px(11.0)
                .gap(6.0)
                .center()
                .continuous_corners()
                .radius(999.0)
                .fill(t.celebrated_bg)
                .border(1.0, t.celebrated_border)
                .child(
                    icon(&icons::CHECK, 14.0)
                        .color(t.celebrated_ink)
                        .a11y_hidden(),
                )
                .child(
                    text("Celebrated")
                        .font(font_label())
                        .color(t.celebrated_ink),
                );

            let restore_btn = row()
                .key(format!("event-restore-{event_id}"))
                .h(28.0)
                .px(10.0)
                .gap(5.0)
                .center()
                .continuous_corners()
                .radius(8.0)
                .fill(t.surface_muted)
                .border(1.0, t.border)
                .hover_fill(t.surface_hover)
                .hover_border(t.border_strong)
                .press_scale(0.95)
                .hover_alone()
                .focusable(true)
                .focus_ring(2.0, 2.0, t.accent)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .role("button")
                .label(format!("Restore {}", event.title))
                .help("Restore active countdown")
                .on_press(move |s: &mut AppState, tx: &mut Tx| {
                    s.toggle_celebrated(event_id, tx);
                })
                .child(
                    icon(&icons::UNDO, 12.0)
                        .color(t.text_secondary)
                        .a11y_hidden(),
                )
                .child(text("Restore").font(font_caption()).color(t.text_secondary));

            row()
                .w_full()
                .min_h(46.0)
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(pill)
                .child(restore_btn)
        }
    }
}

fn build_footer(
    event: &Event,
    event_id: i64,
    celebrated: bool,
    date_label: &str,
    t: &UiTheme,
) -> El {
    let mut meta = row()
        .center_y()
        .flex_wrap()
        .gap(6.0)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .child(
            row()
                .center_y()
                .gap(5.0)
                .shrink_by(0.0)
                .child(
                    icon(&icons::CALENDAR, 12.5)
                        .color(t.text_muted)
                        .a11y_hidden(),
                )
                .child(
                    text(date_label.to_owned())
                        .font(font_caption())
                        .color(t.text_secondary),
                ),
        );

    if event.recurrence != Recurrence::None {
        meta = meta.child(
            row()
                .key(format!("event-rec-{event_id}"))
                .h(20.0)
                .px(6.5)
                .gap(3.5)
                .center()
                .continuous_corners()
                .radius(999.0)
                .fill(t.surface_muted)
                .border(1.0, t.border)
                .child(icon(&icons::REPEAT, 10.5).color(t.text_muted).a11y_hidden())
                .child(
                    text(event.recurrence.label())
                        .font(font_micro())
                        .color(t.text_secondary),
                ),
        );
    }

    if event.reminder != Reminder::None && !celebrated {
        meta = meta.child(
            row()
                .key(format!("event-rem-{event_id}"))
                .h(20.0)
                .px(6.5)
                .gap(3.5)
                .center()
                .continuous_corners()
                .radius(999.0)
                .fill(t.surface_muted)
                .border(1.0, t.border)
                .child(icon(&icons::BELL, 10.5).color(t.text_muted).a11y_hidden())
                .child(
                    text(event.reminder.short_label())
                        .font(font_micro())
                        .color(t.text_secondary),
                ),
        );
    }

    let mut footer = row()
        .w_full()
        .center_y()
        .justify_between()
        .gap(8.0)
        .child(meta);

    if !celebrated {
        let celebrate_btn = row()
            .key(format!("event-celebrate-{event_id}"))
            .size(26.0, 26.0)
            .center()
            .continuous_corners()
            .radius(7.0)
            .fill(Color::TRANSPARENT)
            .border(1.0, Color::TRANSPARENT)
            .hover_fill(t.celebrated_bg)
            .hover_border(t.celebrated_border)
            .press_scale(0.94)
            .hover_alone()
            .focusable(true)
            .focus_ring(2.0, 2.0, t.celebrated_ink)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .role("button")
            .label(format!("Mark {} as celebrated", event.title))
            .help("Mark as celebrated")
            .on_press(move |s: &mut AppState, tx: &mut Tx| {
                s.toggle_celebrated(event_id, tx);
            })
            .child(icon(&icons::CHECK, 13.0).color(t.text_muted).a11y_hidden());

        footer = footer.child(celebrate_btn);
    }

    footer
}

/// Collapses multi-line or padded notes into a clean single-line preview.
fn single_line_notes(raw: &str) -> Option<String> {
    let mut out = String::new();
    for word in raw.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    (!out.is_empty()).then_some(out)
}
