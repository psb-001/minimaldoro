//! Accessible native modal dialogs for Minimaldoro.
//!
//! Renders the active [`ActiveModal`] overlay inside the main window:
//! - First-run legal consent onboarding (with draggable header and Quit escape hatch)
//! - Create / Edit countdown event form with date presets, recurrence, reminders, and WCAG AA+ swatches
//! - Native Settings dialog (appearance, desktop widget defaults, startup, reminders, JSON backup)
//! - About & Legal tabbed viewer (About, Privacy Policy, Terms & Conditions)
//! - Compact Delete confirmation dialog displaying the exact event title

use rune::{
    Color, Cursor, El, Icon, LiveRegion, Orientation, ScrollSpec, TextEdit, Tx, TxHandler, col, el,
    icon, row, spacer, text, text_input,
};
use rune_kit::{Kit, Switch};

use crate::backend::platform;
use crate::domain::date::{add_days_iso, add_years_iso};
use crate::domain::{EventColor, Recurrence, Reminder, ThemeMode, WidgetLayer, WidgetStyle};
use crate::legal::{
    APP_SUMMARY, APP_VERSION, AUTHOR_NAME, AUTHOR_URL, HOMEPAGE_URL, ISSUES_URL, LAST_UPDATED,
    LICENSE_NAME, LICENSE_URL, LegalSection, PRIVACY_SECTIONS, REPO_URL, TERMS_SECTIONS,
};
use crate::state::{AboutTab, ActiveModal, AppState, EventFormState, FirstRunForm};
use crate::ui::components::{
    chip_button, danger_button, icon_btn, primary_button, secondary_button, status_badge,
};
use crate::ui::icons;
use crate::ui::theme::{
    UiTheme, font_body, font_body_medium, font_caption, font_label, font_micro, font_modal_title,
    font_mono,
};

const MODAL_RADIUS: f32 = 18.0;
const MODAL_MAX_HEIGHT: f32 = 580.0;

const SETTINGS_REMINDERS: [(Reminder, &str); 5] = [
    (Reminder::None, "None"),
    (Reminder::AtTimeOfEvent, "At event"),
    (Reminder::OneHourBefore, "1h"),
    (Reminder::TwoHoursBefore, "2h"),
    (Reminder::OneDayBefore, "1d"),
];

const OPACITY_STEPS: [(f32, &str); 4] =
    [(0.75, "75%"), (0.85, "85%"), (0.95, "95%"), (1.00, "100%")];

/// Renders the currently active modal dialog overlay, or `None` when no modal is open.
pub fn render_active_modal(s: &AppState, t: &UiTheme, kit: &Kit) -> Option<El> {
    match &s.modal {
        ActiveModal::None => None,
        ActiveModal::FirstRun(form) => Some(render_first_run_modal(form, t)),
        ActiveModal::EventForm(form) => Some(render_event_form_modal(s, form, t)),
        ActiveModal::Settings => Some(render_settings_modal(s, t, kit)),
        ActiveModal::About(active_tab) => Some(render_about_modal(*active_tab, t)),
        ActiveModal::ConfirmDelete { event_id, title } => {
            Some(render_confirm_delete_modal(*event_id, title, t))
        }
    }
}

// ---------------------------------------------------------------------------
// 1. First-Run Onboarding & Legal Consent
// ---------------------------------------------------------------------------

fn render_first_run_modal(form: &FirstRunForm, t: &UiTheme) -> El {
    let header = row()
        .key("firstrun-header")
        .w_full()
        .px(22.0)
        .py(18.0)
        .gap(14.0)
        .items_center()
        .fill(t.surface_elevated)
        .corners([MODAL_RADIUS, MODAL_RADIUS, 0.0, 0.0])
        .border_sides([0.0, 0.0, 1.0, 0.0], t.divider)
        .window_drag()
        .modal_exempt(true)
        .child(brand_mark_badge("firstrun-logo", 38.0, 20.0, t))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .gap(3.0)
                .child(
                    text("Welcome to Minimaldoro")
                        .font(font_modal_title())
                        .color(t.text)
                        .wrap()
                        .w_full(),
                )
                .child(
                    text("Native desktop countdowns — 100% local, zero telemetry.")
                        .font(font_caption())
                        .color(t.text_secondary)
                        .wrap()
                        .w_full(),
                ),
        );

    let terms_open = form.active_doc == Some(AboutTab::Terms);
    let privacy_open = form.active_doc == Some(AboutTab::Privacy);

    let policy_tabs = row()
        .key("firstrun-policy-tabs")
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .child(
            icon_chip_button(
                "firstrun-doc-terms",
                if terms_open {
                    "Hide Terms & Conditions"
                } else {
                    "Read Terms & Conditions"
                },
                &icons::FILE_TEXT,
                terms_open,
                t,
                |s, _tx| {
                    if let ActiveModal::FirstRun(f) = &mut s.modal {
                        f.active_doc = if f.active_doc == Some(AboutTab::Terms) {
                            None
                        } else {
                            Some(AboutTab::Terms)
                        };
                    }
                },
            )
            .expanded(terms_open),
        )
        .child(
            icon_chip_button(
                "firstrun-doc-privacy",
                if privacy_open {
                    "Hide Privacy Policy"
                } else {
                    "Read Privacy Policy"
                },
                &icons::SHIELD,
                privacy_open,
                t,
                |s, _tx| {
                    if let ActiveModal::FirstRun(f) = &mut s.modal {
                        f.active_doc = if f.active_doc == Some(AboutTab::Privacy) {
                            None
                        } else {
                            Some(AboutTab::Privacy)
                        };
                    }
                },
            )
            .expanded(privacy_open),
        );

    let mut policy_card = col()
        .key("firstrun-policy-card")
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .fill(t.surface_muted)
        .border(1.0, t.border)
        .continuous_corners()
        .radius(12.0)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .gap(8.0)
                .child(
                    text("REVIEW LEGAL POLICIES")
                        .font(font_micro())
                        .color(t.text_muted),
                )
                .child(
                    text(format!("Updated {LAST_UPDATED}"))
                        .font(font_caption())
                        .color(t.text_muted),
                ),
        )
        .child(policy_tabs);

    if let Some(doc) = form.active_doc {
        let (doc_title, sections) = match doc {
            AboutTab::Terms => ("Terms & Conditions", TERMS_SECTIONS),
            AboutTab::Privacy | AboutTab::About => ("Privacy Policy", PRIVACY_SECTIONS),
        };
        policy_card = policy_card.child(
            col()
                .key("firstrun-legal-scroll")
                .w_full()
                .max_h(190.0)
                .min_h(0.0)
                .shrink()
                .fill(t.surface)
                .border(1.0, t.border)
                .continuous_corners()
                .radius(10.0)
                .scroll(ScrollSpec::default())
                .child(
                    col()
                        .w_full()
                        .padding(14.0)
                        .gap(12.0)
                        .child(
                            text(doc_title)
                                .font(font_label())
                                .color(t.text)
                                .wrap()
                                .w_full(),
                        )
                        .children(sections.iter().enumerate().map(|(idx, sec)| {
                            legal_section_block(format!("firstrun-sec-{idx}"), sec, t)
                        })),
                ),
        );
    } else {
        policy_card = policy_card.child(
            text(
                "All countdowns, notes, and widget positions stay exclusively in a local SQLite \
                 database on your computer. Expand either policy above to read the full text.",
            )
            .font(font_caption())
            .color(t.text_secondary)
            .wrap()
            .w_full(),
        );
    }

    let checkboxes = col()
        .key("firstrun-checkboxes")
        .w_full()
        .gap(8.0)
        .child(consent_checkbox(
            "firstrun-accept-terms",
            "I accept the Terms & Conditions",
            "I accept the Terms and Conditions",
            form.terms_checked,
            t,
            |s, _tx| {
                if let ActiveModal::FirstRun(f) = &mut s.modal {
                    f.terms_checked = !f.terms_checked;
                    if f.terms_checked && f.privacy_checked {
                        f.error = None;
                    }
                }
            },
        ))
        .child(consent_checkbox(
            "firstrun-accept-privacy",
            "I accept the Privacy Policy",
            "I accept the Privacy Policy",
            form.privacy_checked,
            t,
            |s, _tx| {
                if let ActiveModal::FirstRun(f) = &mut s.modal {
                    f.privacy_checked = !f.privacy_checked;
                    if f.terms_checked && f.privacy_checked {
                        f.error = None;
                    }
                }
            },
        ));

    let body = col()
        .key("firstrun-body")
        .w_full()
        .min_h(0.0)
        .shrink()
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .px(22.0)
                .py(18.0)
                .gap(14.0)
                .child(policy_card)
                .child(checkboxes),
        );

    let mut panel = modal_card_shell("firstrun", "Welcome to Minimaldoro", 496.0, t)
        .modal_trap()
        .on_escape(|s: &mut AppState, _tx: &mut Tx| {
            if let ActiveModal::FirstRun(f) = &mut s.modal
                && f.active_doc.is_some()
            {
                f.active_doc = None;
            }
        })
        .child(header)
        .child(body);

    if let Some(err) = form.error.as_deref() {
        panel = panel.child(error_alert_band("firstrun-error", err, t));
    }

    let footer = modal_footer(
        "firstrun-footer",
        t,
        row()
            .w_full()
            .items_center()
            .gap(10.0)
            .child(secondary_button(
                "firstrun-quit",
                "Quit",
                None,
                t,
                |_s, tx| tx.quit(),
            ))
            .child(spacer())
            .child(primary_button(
                "firstrun-get-started",
                "Get Started",
                Some(&icons::CHECK),
                t,
                |s, tx| s.submit_first_run(tx),
            )),
    );

    modal_backdrop("firstrun", t, panel.child(footer))
}

// ---------------------------------------------------------------------------
// 2. Create / Edit Event Form Modal
// ---------------------------------------------------------------------------

fn render_event_form_modal(s: &AppState, form: &EventFormState, t: &UiTheme) -> El {
    let is_edit = form.editing_id.is_some();
    let heading = if is_edit { "Edit Event" } else { "New Event" };
    let subtitle = if is_edit {
        "Update target date, reminder schedule, recurrence, or color theme."
    } else {
        "Track an upcoming deadline, milestone, or recurring date."
    };
    let submit_label = if is_edit {
        "Save Changes"
    } else {
        "Create Event"
    };

    let header = modal_header("event-form", heading, Some(subtitle), t);

    // Title input
    let title_field = col()
        .key("event-form-title-group")
        .w_full()
        .gap(6.0)
        .child(field_label("Event Title", Some("Required"), None, t))
        .child(
            input_shell("event-form-title-shell", t).child(
                text_input(&form.title, font_body())
                    .key("event-form-title")
                    .label("Event title")
                    .required(true)
                    .single_line()
                    .autofocus()
                    .w_full()
                    .color(t.text)
                    .caret(t.accent, t.accent_soft)
                    .placeholder("e.g. Product Launch, Mom's Birthday", t.text_muted)
                    .on_edit_opt(edit_form_title)
                    .on_submit(|s: &mut AppState, tx: &mut Tx| s.submit_event_form(tx)),
            ),
        );

    // Date + Optional Time row
    let today_iso = add_days_iso(s.today, 0);
    let plus_1d_iso = add_days_iso(s.today, 1);
    let plus_7d_iso = add_days_iso(s.today, 7);
    let plus_30d_iso = add_days_iso(s.today, 30);
    let plus_1y_iso = add_years_iso(s.today, 1);
    let current_date = form.date.text.trim();

    let date_presets = row()
        .key("event-form-date-presets")
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .children(
            [
                ("today", "Today", today_iso),
                ("1d", "+1d", plus_1d_iso),
                ("7d", "+7d", plus_7d_iso),
                ("30d", "+30d", plus_30d_iso),
                ("1y", "+1y", plus_1y_iso),
            ]
            .into_iter()
            .map(|(slug, label, iso)| {
                let selected = current_date == iso;
                chip_button(
                    format!("event-form-preset-{slug}"),
                    label,
                    selected,
                    t,
                    move |s, _tx| {
                        if let ActiveModal::EventForm(f) = &mut s.modal {
                            f.date.replace_text(iso.clone());
                            f.error = None;
                        }
                    },
                )
            }),
        );

    let date_column = col()
        .key("event-form-date-group")
        .grow(1.15)
        .shrink()
        .gap(6.0)
        .child(field_label(
            "Target Date",
            Some("YYYY-MM-DD"),
            Some(&icons::CALENDAR),
            t,
        ))
        .child(
            input_shell("event-form-date-shell", t).child(
                text_input(&form.date, font_mono())
                    .key("event-form-date")
                    .label("Target date in YYYY-MM-DD format")
                    .required(true)
                    .single_line()
                    .w_full()
                    .color(t.text)
                    .caret(t.accent, t.accent_soft)
                    .placeholder("YYYY-MM-DD", t.text_muted)
                    .on_edit_opt(edit_form_date)
                    .on_submit(|s: &mut AppState, tx: &mut Tx| s.submit_event_form(tx)),
            ),
        );

    let time_column = col()
        .key("event-form-time-group")
        .grow(0.95)
        .shrink()
        .gap(6.0)
        .child(field_label(
            "Time",
            Some("24h HH:MM"),
            Some(&icons::CLOCK),
            t,
        ))
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(
                    input_shell("event-form-time-shell", t)
                        .grow(1.0)
                        .shrink()
                        .child(
                            text_input(&form.time_hm, font_mono())
                                .key("event-form-time")
                                .label("Optional time in 24-hour HH:MM format")
                                .single_line()
                                .w_full()
                                .color(t.text)
                                .caret(t.accent, t.accent_soft)
                                .placeholder("Optional, e.g. 09:00", t.text_muted)
                                .on_edit_opt(edit_form_time)
                                .on_submit(|s: &mut AppState, tx: &mut Tx| s.submit_event_form(tx)),
                        ),
                )
                .child(chip_button(
                    "event-form-time-clear",
                    "Clear",
                    false,
                    t,
                    |s, _tx| {
                        if let ActiveModal::EventForm(f) = &mut s.modal {
                            f.time_hm.clear();
                            f.error = None;
                        }
                    },
                )),
        );

    let date_and_time = col()
        .key("event-form-datetime-section")
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .items_start()
                .gap(12.0)
                .child(date_column)
                .child(time_column),
        )
        .child(date_presets);

    // Recurrence selector
    let recurrence_section = col()
        .key("event-form-recurrence-section")
        .w_full()
        .gap(6.0)
        .child(field_label("Repeat", None, Some(&icons::REPEAT), t))
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(6.0)
                .children(Recurrence::ALL.into_iter().map(|rec| {
                    chip_button(
                        format!("event-form-rec-{}", rec.as_str()),
                        rec.label(),
                        form.recurrence == rec,
                        t,
                        move |s, _tx| {
                            if let ActiveModal::EventForm(f) = &mut s.modal {
                                f.recurrence = rec;
                                f.error = None;
                            }
                        },
                    )
                })),
        );

    // Reminder selector
    let reminder_section = col()
        .key("event-form-reminder-section")
        .w_full()
        .gap(6.0)
        .child(field_label("Reminder", None, Some(&icons::BELL), t))
        .child(row().w_full().flex_wrap().gap(6.0).children(
            Reminder::ALL.into_iter().enumerate().map(|(idx, rem)| {
                chip_button(
                    format!("event-form-rem-{idx}"),
                    rem.short_label(),
                    form.reminder == rem,
                    t,
                    move |s, _tx| {
                        if let ActiveModal::EventForm(f) = &mut s.modal {
                            f.reminder = rem;
                            f.error = None;
                        }
                    },
                )
            }),
        ));

    // Color swatches
    let active_swatch = t.swatch(form.color);
    let color_section = col()
        .key("event-form-color-section")
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .gap(8.0)
                .child(text("Accent Color").font(font_label()).color(t.text))
                .child(
                    text(form.color.label())
                        .font(font_caption())
                        .color(active_swatch.ink),
                ),
        )
        .child(
            row()
                .key("event-form-color-group")
                .role("radiogroup")
                .label("Event accent color")
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .children(
                    EventColor::ALL
                        .into_iter()
                        .map(|color| color_swatch_button(color, form.color == color, t)),
                ),
        );

    // Notes input
    let notes_section = col()
        .key("event-form-notes-section")
        .w_full()
        .gap(6.0)
        .child(field_label(
            "Notes",
            Some("Optional"),
            Some(&icons::FILE_TEXT),
            t,
        ))
        .child(
            input_shell("event-form-notes-shell", t)
                .min_h(64.0)
                .items_start()
                .py(9.0)
                .child(
                    text_input(&form.notes, font_body())
                        .key("event-form-notes")
                        .label("Optional event notes")
                        .indent_with_tab(false)
                        .w_full()
                        .min_h(44.0)
                        .color(t.text)
                        .caret(t.accent, t.accent_soft)
                        .placeholder("Optional details or milestone notes…", t.text_muted)
                        .on_edit_opt(edit_form_notes)
                        .on_submit(|s: &mut AppState, tx: &mut Tx| s.submit_event_form(tx)),
                ),
        );

    let body = col()
        .key("event-form-body")
        .w_full()
        .min_h(0.0)
        .shrink()
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .px(22.0)
                .py(18.0)
                .gap(16.0)
                .child(title_field)
                .child(date_and_time)
                .child(recurrence_section)
                .child(reminder_section)
                .child(color_section)
                .child(notes_section),
        );

    let mut panel = modal_card_shell("event-form", heading, 524.0, t)
        .modal_tx(true, |s: &mut AppState, _tx: &mut Tx| s.close_modal())
        .on_escape(|s: &mut AppState, _tx: &mut Tx| s.close_modal())
        .child(header)
        .child(body);

    if let Some(err) = form.error.as_deref() {
        panel = panel.child(error_alert_band("event-form-error", err, t));
    }

    let footer = modal_footer(
        "event-form-footer",
        t,
        row()
            .w_full()
            .items_center()
            .justify_end()
            .gap(10.0)
            .child(secondary_button(
                "event-form-cancel",
                "Cancel",
                None,
                t,
                |s, _tx| s.close_modal(),
            ))
            .child(primary_button(
                "event-form-submit",
                submit_label,
                Some(&icons::CHECK),
                t,
                |s, tx| s.submit_event_form(tx),
            )),
    );

    modal_backdrop("event-form", t, panel.child(footer))
}

// ---------------------------------------------------------------------------
// 3. Native Settings Dialog
// ---------------------------------------------------------------------------

fn render_settings_modal(s: &AppState, t: &UiTheme, kit: &Kit) -> El {
    let header = modal_header(
        "settings",
        "Settings",
        Some("Appearance, desktop widgets, startup behavior, and local backups."),
        t,
    );

    // Appearance
    let theme_chips = row()
        .key("settings-theme-chips")
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .children(ThemeMode::ALL.into_iter().map(|mode| {
            let ic = match mode {
                ThemeMode::System => &icons::MONITOR,
                ThemeMode::Light => &icons::SUN,
                ThemeMode::Dark => &icons::MOON,
            };
            icon_chip_button(
                format!("settings-theme-{}", mode.as_str()),
                mode.label(),
                ic,
                s.settings.theme == mode,
                t,
                move |s, tx| s.set_theme_mode(mode, tx),
            )
        }));

    let appearance_section = settings_section(
        "settings-section-appearance",
        "APPEARANCE",
        t,
        col().w_full().gap(8.0).child(theme_chips),
    );

    // Native Desktop Widgets
    let layer_chips = row()
        .key("settings-widget-layer-chips")
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .children(WidgetLayer::ALL.into_iter().map(|layer| {
            chip_button(
                format!("settings-layer-{}", layer.as_str()),
                layer.label(),
                s.settings.default_widget_layer == layer,
                t,
                move |s, tx| s.set_default_widget_layer(layer, tx),
            )
        }));

    let style_chips = row()
        .key("settings-widget-style-chips")
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .children(WidgetStyle::ALL.into_iter().map(|style| {
            chip_button(
                format!("settings-style-{}", style.as_str()),
                style.label(),
                s.settings.default_widget_style == style,
                t,
                move |s, tx| s.set_default_widget_style(style, tx),
            )
        }));

    let opacity_pct = (s.settings.widget_opacity * 100.0).round() as i32;
    let opacity_chips = row()
        .key("settings-widget-opacity-chips")
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .children(OPACITY_STEPS.into_iter().map(|(val, label)| {
            let selected = (s.settings.widget_opacity - val).abs() < 0.035;
            chip_button(
                format!("settings-opacity-{}", (val * 100.0).round() as i32),
                label,
                selected,
                t,
                move |s, tx| s.set_widget_opacity(val, tx),
            )
        }));

    let widgets_section = settings_section(
        "settings-section-widgets",
        "NATIVE DESKTOP WIDGETS",
        t,
        col()
            .w_full()
            .gap(12.0)
            .child(
                col()
                    .w_full()
                    .gap(6.0)
                    .child(field_label(
                        "Default Z-Order Layer",
                        None,
                        Some(&icons::LAYERS),
                        t,
                    ))
                    .child(layer_chips),
            )
            .child(
                col()
                    .w_full()
                    .gap(6.0)
                    .child(field_label("Default Widget Style", None, None, t))
                    .child(style_chips),
            )
            .child(
                col()
                    .w_full()
                    .gap(6.0)
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(text("Widget Opacity").font(font_label()).color(t.text))
                            .child(
                                text(format!("{opacity_pct}%"))
                                    .font(font_mono())
                                    .color(t.text_secondary),
                            ),
                    )
                    .child(opacity_chips),
            ),
    );

    // System & Startup
    let startup_section = settings_section(
        "settings-section-system",
        "SYSTEM & STARTUP",
        t,
        col()
            .w_full()
            .gap(12.0)
            .child(settings_toggle_row(
                "settings-auto-start",
                "Launch at login",
                "Automatically start Minimaldoro when you sign in.",
                s.settings.auto_start,
                t,
                kit,
                |s, tx| s.set_auto_start(!s.settings.auto_start, tx),
            ))
            .child(settings_toggle_row(
                "settings-menubar-countdown",
                "Show next countdown in menu bar",
                "Displays your nearest event beside the system tray icon (macOS menu bar).",
                s.settings.menubar_countdown,
                t,
                kit,
                |s, tx| s.set_menubar_countdown(!s.settings.menubar_countdown, tx),
            )),
    );

    // Default Reminder
    let reminder_chips =
        row()
            .key("settings-default-reminder-chips")
            .w_full()
            .flex_wrap()
            .gap(6.0)
            .children(SETTINGS_REMINDERS.into_iter().enumerate().map(
                |(idx, (reminder, label))| {
                    chip_button(
                        format!("settings-default-rem-{idx}"),
                        label,
                        s.settings.default_reminder == reminder,
                        t,
                        move |s, tx| s.set_default_reminder(reminder, tx),
                    )
                },
            ));

    let reminder_section = settings_section(
        "settings-section-reminder",
        "DEFAULT REMINDER",
        t,
        col()
            .w_full()
            .gap(6.0)
            .child(
                text("Pre-selected notification timing for newly created events.")
                    .font(font_caption())
                    .color(t.text_secondary)
                    .wrap()
                    .w_full(),
            )
            .child(reminder_chips),
    );

    // Data & Backup
    let backup_section = settings_section(
        "settings-section-data",
        "DATA & BACKUP (100% LOCAL SQLITE)",
        t,
        col()
            .w_full()
            .gap(10.0)
            .child(
                text(
                    "Your events, settings, and desktop widgets are stored locally on this device \
                     with zero cloud sync.",
                )
                .font(font_caption())
                .color(t.text_secondary)
                .wrap()
                .w_full(),
            )
            .child(
                row()
                    .w_full()
                    .flex_wrap()
                    .gap(8.0)
                    .child(secondary_button(
                        "settings-export-json",
                        "Export JSON Backup",
                        Some(&icons::DOWNLOAD),
                        t,
                        |s, tx| platform::open_export_dialog(s, tx),
                    ))
                    .child(secondary_button(
                        "settings-import-json",
                        "Import JSON Backup",
                        Some(&icons::UPLOAD),
                        t,
                        |_s, tx| platform::open_import_dialog(tx),
                    ))
                    .child(secondary_button(
                        "settings-open-data-dir",
                        "Open Data Folder",
                        Some(&icons::FOLDER),
                        t,
                        platform::reveal_data_dir,
                    )),
            ),
    );

    let body = col()
        .key("settings-body")
        .w_full()
        .min_h(0.0)
        .shrink()
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .px(22.0)
                .py(18.0)
                .gap(18.0)
                .child(appearance_section)
                .child(section_divider(t))
                .child(widgets_section)
                .child(section_divider(t))
                .child(startup_section)
                .child(section_divider(t))
                .child(reminder_section)
                .child(section_divider(t))
                .child(backup_section),
        );

    let footer = modal_footer(
        "settings-footer",
        t,
        row()
            .w_full()
            .items_center()
            .gap(10.0)
            .child(
                text("Preferences save automatically.")
                    .font(font_caption())
                    .color(t.text_muted),
            )
            .child(spacer())
            .child(primary_button(
                "settings-done",
                "Done",
                None,
                t,
                |s, _tx| s.close_modal(),
            )),
    );

    let panel = modal_card_shell("settings", "Settings", 544.0, t)
        .modal_tx(true, |s: &mut AppState, _tx: &mut Tx| s.close_modal())
        .on_escape(|s: &mut AppState, _tx: &mut Tx| s.close_modal())
        .child(header)
        .child(body)
        .child(footer);

    modal_backdrop("settings", t, panel)
}

// ---------------------------------------------------------------------------
// 4. About & Legal Modal
// ---------------------------------------------------------------------------

fn render_about_modal(active_tab: AboutTab, t: &UiTheme) -> El {
    let header = row()
        .key("about-header")
        .w_full()
        .px(22.0)
        .py(16.0)
        .gap(12.0)
        .items_center()
        .fill(t.surface_elevated)
        .corners([MODAL_RADIUS, MODAL_RADIUS, 0.0, 0.0])
        .child(brand_mark_badge("about-logo", 34.0, 18.0, t))
        .child(
            row()
                .grow(1.0)
                .shrink()
                .items_center()
                .gap(10.0)
                .child(text("Minimaldoro").font(font_modal_title()).color(t.text))
                .child(status_badge(
                    "about-version-pill",
                    format!("v{APP_VERSION}"),
                    t.accent_soft,
                    t.accent_border,
                    t.today_ink,
                )),
        )
        .child(icon_btn(
            "about-close",
            &icons::CLOSE,
            "Close About dialog",
            false,
            t,
            |s, _tx| s.close_modal(),
        ));

    let tabs = row()
        .key("about-tablist")
        .role("tablist")
        .orientation(Orientation::Horizontal)
        .label("About and legal sections")
        .w_full()
        .px(22.0)
        .gap(6.0)
        .fill(t.surface_elevated)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.divider)
        .child(about_tab_button(
            "about-tab-about",
            "About",
            &icons::INFO,
            AboutTab::About,
            active_tab == AboutTab::About,
            t,
        ))
        .child(about_tab_button(
            "about-tab-privacy",
            "Privacy Policy",
            &icons::SHIELD,
            AboutTab::Privacy,
            active_tab == AboutTab::Privacy,
            t,
        ))
        .child(about_tab_button(
            "about-tab-terms",
            "Terms & Conditions",
            &icons::FILE_TEXT,
            AboutTab::Terms,
            active_tab == AboutTab::Terms,
            t,
        ));

    let active_tab_key = match active_tab {
        AboutTab::About => "about-tab-about",
        AboutTab::Privacy => "about-tab-privacy",
        AboutTab::Terms => "about-tab-terms",
    };

    let tab_content = match active_tab {
        AboutTab::About => render_about_overview_tab(t),
        AboutTab::Privacy => render_legal_tab("Privacy Policy", PRIVACY_SECTIONS, t),
        AboutTab::Terms => render_legal_tab("Terms & Conditions", TERMS_SECTIONS, t),
    };

    let body = col()
        .key("about-body")
        .role("tabpanel")
        .labelled_by(active_tab_key)
        .w_full()
        .min_h(0.0)
        .shrink()
        .scroll(ScrollSpec::default())
        .child(tab_content);

    let footer = modal_footer(
        "about-footer",
        t,
        row()
            .w_full()
            .items_center()
            .gap(10.0)
            .child(
                text(format!("Minimaldoro v{APP_VERSION} · {LICENSE_NAME}"))
                    .font(font_caption())
                    .color(t.text_muted),
            )
            .child(spacer())
            .child(secondary_button(
                "about-done",
                "Close",
                None,
                t,
                |s, _tx| s.close_modal(),
            )),
    );

    let panel = modal_card_shell("about", "About Minimaldoro", 544.0, t)
        .modal_tx(true, |s: &mut AppState, _tx: &mut Tx| s.close_modal())
        .on_escape(|s: &mut AppState, _tx: &mut Tx| s.close_modal())
        .child(header)
        .child(tabs)
        .child(body)
        .child(footer);

    modal_backdrop("about", t, panel)
}

fn render_about_overview_tab(t: &UiTheme) -> El {
    let stack_pills = row()
        .key("about-stack-pills")
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .child(status_badge(
            "about-pill-rust",
            "Native Rust",
            t.accent_soft,
            t.accent_border,
            t.today_ink,
        ))
        .child(status_badge(
            "about-pill-rune",
            "Rune GPU UI",
            t.surface_muted,
            t.border,
            t.text_secondary,
        ))
        .child(status_badge(
            "about-pill-sqlite",
            "Local SQLite",
            t.celebrated_bg,
            t.celebrated_border,
            t.celebrated_ink,
        ))
        .child(status_badge(
            "about-pill-offline",
            "Zero Telemetry",
            t.surface_muted,
            t.border,
            t.text_secondary,
        ));

    let platform_card = col()
        .key("about-platform-card")
        .w_full()
        .padding(14.0)
        .gap(6.0)
        .fill(t.surface_muted)
        .border(1.0, t.border)
        .continuous_corners()
        .radius(12.0)
        .child(
            text("Windows · Linux · macOS")
                .font(font_label())
                .color(t.text),
        )
        .child(
            text(
                "Built natively for desktop with Metal, DirectX 12, and Vulkan rendering, \
                 independent pinned desktop widgets, OS reminders, and offline-first privacy.",
            )
            .font(font_caption())
            .color(t.text_secondary)
            .wrap()
            .w_full(),
        )
        .child(
            row()
                .w_full()
                .pt(4.0)
                .flex_wrap()
                .gap(8.0)
                .items_center()
                .child(
                    text(format!("Created by {AUTHOR_NAME} · {LICENSE_NAME}"))
                        .font(font_caption())
                        .color(t.text_muted),
                ),
        );

    let links = row()
        .key("about-links")
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .child(secondary_button(
            "about-link-github",
            "GitHub Repository",
            Some(&icons::EXTERNAL_LINK),
            t,
            |s, tx| platform::open_external_url(s, REPO_URL, tx),
        ))
        .child(secondary_button(
            "about-link-website",
            "Website",
            Some(&icons::EXTERNAL_LINK),
            t,
            |s, tx| platform::open_external_url(s, HOMEPAGE_URL, tx),
        ))
        .child(secondary_button(
            "about-link-issues",
            "Report an Issue",
            Some(&icons::EXTERNAL_LINK),
            t,
            |s, tx| platform::open_external_url(s, ISSUES_URL, tx),
        ))
        .child(secondary_button(
            "about-link-author",
            AUTHOR_NAME,
            Some(&icons::EXTERNAL_LINK),
            t,
            |s, tx| platform::open_external_url(s, AUTHOR_URL, tx),
        ))
        .child(secondary_button(
            "about-link-license",
            LICENSE_NAME,
            Some(&icons::EXTERNAL_LINK),
            t,
            |s, tx| platform::open_external_url(s, LICENSE_URL, tx),
        ));

    col()
        .key("about-overview-content")
        .w_full()
        .px(22.0)
        .py(18.0)
        .gap(16.0)
        .child(
            text(APP_SUMMARY)
                .font(font_body())
                .color(t.text_secondary)
                .wrap()
                .w_full(),
        )
        .child(stack_pills)
        .child(platform_card)
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(text("PROJECT LINKS").font(font_micro()).color(t.text_muted))
                .child(links),
        )
}

fn render_legal_tab(title: &str, sections: &[LegalSection], t: &UiTheme) -> El {
    col()
        .key(format!("about-legal-{title}"))
        .w_full()
        .px(22.0)
        .py(18.0)
        .gap(14.0)
        .child(
            col()
                .w_full()
                .gap(3.0)
                .child(text(title).font(font_body_medium()).color(t.text))
                .child(
                    text(format!("Last updated: {LAST_UPDATED}"))
                        .font(font_caption())
                        .color(t.text_muted),
                ),
        )
        .children(
            sections
                .iter()
                .enumerate()
                .map(|(idx, sec)| legal_section_block(format!("about-legal-sec-{idx}"), sec, t)),
        )
}

// ---------------------------------------------------------------------------
// 5. Confirm Delete Modal
// ---------------------------------------------------------------------------

fn render_confirm_delete_modal(event_id: i64, title: &str, t: &UiTheme) -> El {
    let dialog_title = format!("Delete \"{title}\"?");

    let danger_badge = el()
        .key("confirm-delete-icon")
        .size(38.0, 38.0)
        .center()
        .fill(t.danger_soft)
        .border(1.0, t.danger_border)
        .continuous_corners()
        .radius(11.0)
        .child(icon(&icons::TRASH, 18.0).color(t.danger));

    let body = col()
        .key("confirm-delete-body")
        .w_full()
        .min_h(0.0)
        .shrink()
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .padding(22.0)
                .gap(12.0)
                .child(danger_badge)
                .child(
                    text(dialog_title.clone())
                        .font(font_modal_title())
                        .color(t.text)
                        .wrap()
                        .w_full(),
                )
                .child(
                    text(
                        "Any pinned desktop widget for this event will also close. You can still \
                         undo immediately afterward.",
                    )
                    .font(font_body())
                    .color(t.text_secondary)
                    .wrap()
                    .w_full(),
                ),
        );

    let footer = modal_footer(
        "confirm-delete-footer",
        t,
        row()
            .w_full()
            .items_center()
            .justify_end()
            .gap(10.0)
            .child(secondary_button(
                "confirm-delete-cancel",
                "Cancel",
                None,
                t,
                |s, _tx| s.close_modal(),
            ))
            .child(danger_button(
                "confirm-delete-confirm",
                "Delete Event",
                Some(&icons::TRASH),
                t,
                |s, tx| s.confirm_delete_event(tx),
            )),
    );

    let key = format!("confirm-delete-{event_id}");
    let panel = modal_card_shell(&key, dialog_title, 424.0, t)
        .modal_tx(true, |s: &mut AppState, _tx: &mut Tx| s.close_modal())
        .on_escape(|s: &mut AppState, _tx: &mut Tx| s.close_modal())
        .child(body)
        .child(footer);

    modal_backdrop(&key, t, panel)
}

// ---------------------------------------------------------------------------
// Shared Modal Primitives & Accessible Controls
// ---------------------------------------------------------------------------

fn modal_backdrop(key: &str, t: &UiTheme, panel: El) -> El {
    col()
        .key(format!("{key}-overlay"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .padding(20.0)
        .fill(t.scrim)
        .no_window_drag()
        .child(panel)
}

fn modal_card_shell(key: &str, a11y_label: impl Into<String>, max_width: f32, t: &UiTheme) -> El {
    col()
        .key(format!("{key}-dialog"))
        .role("dialog")
        .label(a11y_label)
        .w_full()
        .max_w(max_width)
        .max_h(MODAL_MAX_HEIGHT)
        .min_h(0.0)
        .shrink()
        .fill(t.surface)
        .border(1.0, t.border)
        .continuous_corners()
        .radius(MODAL_RADIUS)
        .shadow(18.0, 48.0, t.shadow_modal)
        .hit()
}

fn modal_header(key: &str, title: &str, subtitle: Option<&str>, t: &UiTheme) -> El {
    let mut heading_col = col().grow(1.0).shrink().gap(3.0).child(
        text(title)
            .font(font_modal_title())
            .color(t.text)
            .wrap()
            .w_full(),
    );

    if let Some(sub) = subtitle {
        heading_col = heading_col.child(
            text(sub)
                .font(font_caption())
                .color(t.text_secondary)
                .wrap()
                .w_full(),
        );
    }

    row()
        .key(format!("{key}-header"))
        .w_full()
        .px(22.0)
        .py(16.0)
        .gap(12.0)
        .items_start()
        .fill(t.surface_elevated)
        .corners([MODAL_RADIUS, MODAL_RADIUS, 0.0, 0.0])
        .border_sides([0.0, 0.0, 1.0, 0.0], t.divider)
        .child(heading_col)
        .child(icon_btn(
            format!("{key}-close"),
            &icons::CLOSE,
            format!("Close {title}"),
            false,
            t,
            |s, _tx| s.close_modal(),
        ))
}

fn modal_footer(key: &str, t: &UiTheme, content: El) -> El {
    row()
        .key(key)
        .w_full()
        .px(22.0)
        .py(14.0)
        .items_center()
        .fill(t.surface_elevated)
        .corners([0.0, 0.0, MODAL_RADIUS, MODAL_RADIUS])
        .border_sides([1.0, 0.0, 0.0, 0.0], t.divider)
        .child(content)
}

fn brand_mark_badge(key: &str, box_size: f32, glyph_size: f32, t: &UiTheme) -> El {
    el().key(key)
        .size(box_size, box_size)
        .center()
        .fill(t.accent_soft)
        .border(1.0, t.accent_border)
        .continuous_corners()
        .radius(10.0)
        .child(icon(&icons::LOGO_MARK, glyph_size).color(t.accent))
}

fn error_alert_band(key: &str, message: &str, t: &UiTheme) -> El {
    row()
        .key(key)
        .role("alert")
        .live_region(LiveRegion::Assertive)
        .w_full()
        .px(22.0)
        .py(10.0)
        .gap(8.0)
        .items_center()
        .fill(t.danger_soft)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.danger_border)
        .child(icon(&icons::INFO, 15.0).color(t.danger))
        .child(
            text(message)
                .font(font_caption())
                .color(t.danger)
                .wrap()
                .grow(1.0)
                .shrink(),
        )
}

fn field_label(title: &str, hint: Option<&str>, ic: Option<&'static Icon>, t: &UiTheme) -> El {
    let mut left = row().items_center().gap(6.0);
    if let Some(glyph) = ic {
        left = left.child(icon(glyph, 13.0).color(t.text_muted));
    }
    left = left.child(text(title).font(font_label()).color(t.text));

    let mut line = row()
        .w_full()
        .items_center()
        .justify_between()
        .gap(8.0)
        .child(left);
    if let Some(h) = hint {
        line = line.child(text(h).font(font_caption()).color(t.text_muted));
    }
    line
}

fn input_shell(key: &str, t: &UiTheme) -> El {
    row()
        .key(key)
        .role("textbox")
        .w_full()
        .min_h(38.0)
        .px(12.0)
        .py(7.0)
        .items_center()
        .fill(t.surface_muted)
        .border(1.0, t.border)
        .hover_border(t.border_strong)
        .continuous_corners()
        .radius(10.0)
        .focus_within_ring(2.0, 0.0, t.accent)
}

fn consent_checkbox(
    key: &str,
    visible_label: &str,
    a11y_label: &str,
    checked: bool,
    t: &UiTheme,
    on_toggle: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let box_fill = if checked { t.accent } else { t.surface };
    let box_border = if checked { t.accent } else { t.border_strong };
    let check_glyph = if checked {
        icon(&icons::CHECK, 12.0).color(Color::WHITE)
    } else {
        el().size(12.0, 12.0)
    };

    let indicator = el()
        .size(18.0, 18.0)
        .center()
        .fill(box_fill)
        .border(1.5, box_border)
        .continuous_corners()
        .radius(5.0)
        .a11y_hidden()
        .child(check_glyph);

    row()
        .key(key)
        .role("checkbox")
        .label(a11y_label)
        .checked(checked)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 1.5, t.accent)
        .cursor(Cursor::Pointer)
        .w_full()
        .px(12.0)
        .py(10.0)
        .gap(10.0)
        .items_center()
        .fill(if checked {
            t.accent_soft
        } else {
            t.surface_elevated
        })
        .border(1.0, if checked { t.accent_border } else { t.border })
        .hover_fill(if checked {
            t.accent_soft
        } else {
            t.surface_hover
        })
        .continuous_corners()
        .radius(10.0)
        .on_press(TxHandler::new(on_toggle))
        .child(indicator)
        .child(
            text(visible_label)
                .font(font_body_medium())
                .color(t.text)
                .wrap()
                .grow(1.0)
                .shrink(),
        )
}

fn color_swatch_button(color: EventColor, selected: bool, t: &UiTheme) -> El {
    let swatch = t.swatch(color);
    let check_ink = if swatch.dot.luminance() > 0.36 {
        Color::srgb(0x18181B)
    } else {
        Color::WHITE
    };

    let mut dot = el()
        .key(format!("event-color-{}", color.label()))
        .role("radio")
        .label(color.label())
        .checked(selected)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 2.5, t.accent)
        .cursor(Cursor::Pointer)
        .size(30.0, 30.0)
        .center()
        .fill(swatch.dot)
        .radius(15.0)
        .border(
            if selected { 2.0 } else { 1.0 },
            if selected { t.text } else { t.border_strong },
        )
        .hover_border(t.text)
        .on_press(move |s: &mut AppState, _tx: &mut Tx| {
            if let ActiveModal::EventForm(f) = &mut s.modal {
                f.color = color;
            }
        });

    if selected {
        dot = dot.child(icon(&icons::CHECK, 14.0).color(check_ink).a11y_hidden());
    }

    dot
}

fn icon_chip_button(
    key: impl Into<String>,
    label: impl Into<String>,
    ic: &'static Icon,
    selected: bool,
    t: &UiTheme,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let label_str = label.into();
    let (bg, border, fg) = if selected {
        (t.accent_soft, t.accent_border, t.today_ink)
    } else {
        (t.surface_muted, t.border, t.text_secondary)
    };

    row()
        .key(key.into())
        .role("button")
        .label(label_str.clone())
        .checked(selected)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 1.5, t.accent)
        .cursor(Cursor::Pointer)
        .px(11.0)
        .py(6.0)
        .gap(6.0)
        .items_center()
        .fill(bg)
        .border(1.0, border)
        .hover_fill(if selected {
            t.accent_soft
        } else {
            t.surface_hover
        })
        .hover_border(if selected { t.accent } else { t.border_strong })
        .continuous_corners()
        .radius(8.0)
        .on_press(TxHandler::new(on_press))
        .child(icon(ic, 14.0).color(fg).a11y_hidden())
        .child(text(label_str).font(font_caption()).color(fg))
}

fn settings_section(key: &str, heading: &str, t: &UiTheme, content: El) -> El {
    col()
        .key(key)
        .w_full()
        .gap(10.0)
        .child(text(heading).font(font_micro()).color(t.text_muted))
        .child(content)
}

fn settings_toggle_row(
    key: &str,
    title: &str,
    subtitle: &str,
    checked: bool,
    t: &UiTheme,
    kit: &Kit,
    on_toggle: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let switch = Switch::new(checked)
        .key(key)
        .label(title)
        .hide_label()
        .track_on_color(t.accent)
        .on_toggle_tx(on_toggle)
        .build(kit);

    row()
        .key(format!("{key}-row"))
        .w_full()
        .items_center()
        .justify_between()
        .gap(14.0)
        .child(
            col()
                .grow(1.0)
                .shrink()
                .gap(2.0)
                .child(
                    text(title)
                        .font(font_body_medium())
                        .color(t.text)
                        .wrap()
                        .w_full(),
                )
                .child(
                    text(subtitle)
                        .font(font_caption())
                        .color(t.text_secondary)
                        .wrap()
                        .w_full(),
                ),
        )
        .child(switch)
}

fn about_tab_button(
    key: &str,
    label: &str,
    ic: &'static Icon,
    tab: AboutTab,
    active: bool,
    t: &UiTheme,
) -> El {
    let ink = if active {
        t.today_ink
    } else {
        t.text_secondary
    };
    let underline = if active { t.accent } else { Color::TRANSPARENT };

    row()
        .key(key)
        .role("tab")
        .label(label)
        .checked(active)
        .controls("about-body")
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 1.0, t.accent)
        .cursor(Cursor::Pointer)
        .px(10.0)
        .py(10.0)
        .gap(6.0)
        .items_center()
        .border_sides([0.0, 0.0, 2.0, 0.0], underline)
        .hover_fill(t.surface_hover)
        .on_press(move |s: &mut AppState, _tx: &mut Tx| {
            s.modal = ActiveModal::About(tab);
        })
        .child(icon(ic, 14.0).color(ink).a11y_hidden())
        .child(text(label).font(font_label()).color(ink))
}

fn legal_section_block(key: String, section: &LegalSection, t: &UiTheme) -> El {
    col()
        .key(key)
        .w_full()
        .gap(4.0)
        .child(
            text(section.heading)
                .font(font_label())
                .color(t.text)
                .wrap()
                .w_full(),
        )
        .child(
            text(section.body)
                .font(font_caption())
                .color(t.text_secondary)
                .wrap()
                .w_full(),
        )
}

fn section_divider(t: &UiTheme) -> El {
    el().w_full().h(1.0).fill(t.divider).a11y_hidden()
}

// ---------------------------------------------------------------------------
// TextEdit Accessors for EventFormState
// ---------------------------------------------------------------------------

fn edit_form_title(s: &mut AppState) -> Option<&mut TextEdit> {
    match &mut s.modal {
        ActiveModal::EventForm(form) => Some(&mut form.title),
        _ => None,
    }
}

fn edit_form_date(s: &mut AppState) -> Option<&mut TextEdit> {
    match &mut s.modal {
        ActiveModal::EventForm(form) => Some(&mut form.date),
        _ => None,
    }
}

fn edit_form_time(s: &mut AppState) -> Option<&mut TextEdit> {
    match &mut s.modal {
        ActiveModal::EventForm(form) => Some(&mut form.time_hm),
        _ => None,
    }
}

fn edit_form_notes(s: &mut AppState) -> Option<&mut TextEdit> {
    match &mut s.modal {
        ActiveModal::EventForm(form) => Some(&mut form.notes),
        _ => None,
    }
}
