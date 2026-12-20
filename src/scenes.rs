//! Deterministic headless scenes and demo seed data for Minimaldoro.
//!
//! Every scene pins `AppState::today` to [`scene_today`] (`2026-12-20`) so PNG
//! snapshots, accessibility audits, and headless integration tests remain 100%
//! deterministic regardless of the host wall clock.

use chrono::NaiveDate;
use rune::TextEdit;

use crate::backend::db::Database;
use crate::domain::date::add_days_iso;
use crate::domain::{
    AppSettings, DEFAULT_WIDGET_HEIGHT, DEFAULT_WIDGET_WIDTH, Event, EventColor, EventDraft,
    EventFilter, Recurrence, Reminder, SortOrder, ThemeMode, WidgetLayer, WidgetRecord,
    WidgetStyle,
};
use crate::state::{AboutTab, ActiveModal, AppState, EventFormState, FirstRunForm};

/// Fixed calendar date used by all deterministic headless scenes (`2026-12-20`).
pub fn scene_today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 20).expect("2026-12-20 is a valid calendar date")
}

/// Named scene entry (`(slug, setup_fn)`) registered with `AppSpec::scenes`.
pub type SceneEntry = (&'static str, fn(&mut AppState));

type DemoEventSpec = (EventDraft, bool, Option<(i32, i32)>);

/// Curated headless scene registry wired into `AppSpec::scenes` for CLI `--snap`
/// captures and automated UI tests.
pub const SCENES: &[SceneEntry] = &[
    ("default", scene_default),
    ("dark", scene_dark),
    ("first-run", scene_first_run),
    ("new-event", scene_new_event),
    ("settings", scene_settings),
    ("about", scene_about),
    ("empty", scene_empty),
    ("widget-upcoming", scene_widget_upcoming),
    ("widget-today", scene_widget_today),
    ("widget-dark", scene_widget_dark),
    ("widget-celebrated", scene_widget_celebrated),
];

/// Populates `s` with six curated, deterministic demo events and two pinned desktop
/// widgets relative to [`scene_today`].
pub fn seed_demo_events(s: &mut AppState) {
    reset_scene_base(s, ThemeMode::Light, true);

    let today = scene_today();
    let specs: [DemoEventSpec; 6] = [
        (
            EventDraft {
                title: "Minimaldoro v2.0 Launch".to_string(),
                date: add_days_iso(today, 0),
                time_hm: Some("18:00".to_string()),
                color: EventColor::Vermilion,
                reminder: Reminder::AtTimeOfEvent,
                recurrence: Recurrence::None,
                notes: String::new(),
            },
            false,
            Some((1120, 72)),
        ),
        (
            EventDraft {
                title: "Winter Solstice Hike".to_string(),
                date: add_days_iso(today, 2),
                time_hm: Some("07:30".to_string()),
                color: EventColor::Amber,
                reminder: Reminder::TwoHoursBefore,
                recurrence: Recurrence::None,
                notes: String::new(),
            },
            false,
            Some((1120, 260)),
        ),
        (
            EventDraft {
                title: "New Year's Eve".to_string(),
                date: add_days_iso(today, 11),
                time_hm: None,
                color: EventColor::Cobalt,
                reminder: Reminder::OneDayBefore,
                recurrence: Recurrence::Yearly,
                notes: String::new(),
            },
            false,
            None,
        ),
        (
            EventDraft {
                title: "Alex's Birthday".to_string(),
                date: add_days_iso(today, 26),
                time_hm: None,
                color: EventColor::Coral,
                reminder: Reminder::OneDayBefore,
                recurrence: Recurrence::Yearly,
                notes: "Pick up espresso beans & card".to_string(),
            },
            false,
            None,
        ),
        (
            EventDraft {
                title: "First Prototype Shipped".to_string(),
                date: add_days_iso(today, -9),
                time_hm: None,
                color: EventColor::Emerald,
                reminder: Reminder::None,
                recurrence: Recurrence::None,
                notes: String::new(),
            },
            false,
            None,
        ),
        (
            EventDraft {
                title: "Design System Milestone".to_string(),
                date: add_days_iso(today, -24),
                time_hm: None,
                color: EventColor::Violet,
                reminder: Reminder::None,
                recurrence: Recurrence::None,
                notes: String::new(),
            },
            true,
            None,
        ),
    ];

    for (idx, (draft, celebrated, pin_pos)) in specs.into_iter().enumerate() {
        let inserted = insert_scene_event(s, (idx + 1) as i64, &draft, celebrated);
        let event_id = inserted.id;
        s.events.push(inserted);

        if let Some((x, y)) = pin_pos {
            upsert_scene_widget(
                s,
                WidgetRecord {
                    event_id,
                    x,
                    y,
                    width: DEFAULT_WIDGET_WIDTH,
                    height: DEFAULT_WIDGET_HEIGHT,
                    layer: WidgetLayer::Floating,
                    style: WidgetStyle::Solid,
                    opacity: 0.96,
                    placement_json: None,
                },
            );
        }
    }
}

fn reset_scene_base(s: &mut AppState, theme: ThemeMode, legal_accepted: bool) {
    let settings = AppSettings {
        theme,
        terms_accepted: legal_accepted,
        privacy_accepted: legal_accepted,
        sort_order: SortOrder::Soonest,
        ..AppSettings::default()
    };

    let db = match Database::open_in_memory() {
        Ok(mut db) => {
            let _ = db.save_settings(&settings);
            Some(db)
        }
        Err(_) => None,
    };

    s.db = db;
    s.events.clear();
    s.widgets.clear();
    s.widget_windows.clear();
    s.settings = settings;
    s.today = scene_today();
    s.active_filter = EventFilter::All;
    s.search_edit = TextEdit::default();
    s.highlighted_event_id = None;
    s.modal = ActiveModal::None;
    s.toast = None;
    s.undo_stack.clear();
    s.pending_popup_menu = None;
    s.pending_widget_placements.clear();
    s.widget_preview_event_id = None;
}

fn persist_scene_settings(s: &mut AppState) {
    if let Some(db) = s.db.as_mut() {
        let _ = db.save_settings(&s.settings);
    }
}

fn insert_scene_event(
    s: &mut AppState,
    fallback_id: i64,
    draft: &EventDraft,
    celebrated: bool,
) -> Event {
    if let Some(db) = s.db.as_mut()
        && let Ok(mut event) = db.add_event(draft)
    {
        if celebrated && let Ok(updated) = db.set_celebrated(event.id, true) {
            event = updated;
        }
        return event;
    }

    let stamp = "2026-12-20 09:00:00".to_string();
    Event {
        id: fallback_id,
        title: draft.title.clone(),
        date: draft.date.clone(),
        time_hm: draft.time_hm.clone(),
        color: draft.color,
        reminder: draft.reminder,
        recurrence: draft.recurrence,
        notes: draft.notes.clone(),
        celebrated,
        notified: false,
        created_at: stamp.clone(),
        updated_at: stamp,
    }
}

fn upsert_scene_widget(s: &mut AppState, record: WidgetRecord) {
    if let Some(db) = s.db.as_mut() {
        let _ = db.upsert_widget(&record);
    }
    s.widgets.insert(record.event_id, record);
}

fn event_id_by_title(s: &AppState, title: &str) -> Option<i64> {
    s.events
        .iter()
        .find(|ev| ev.title == title)
        .map(|ev| ev.id)
        .or_else(|| s.events.first().map(|ev| ev.id))
}

fn scene_default(s: &mut AppState) {
    seed_demo_events(s);
}

fn scene_dark(s: &mut AppState) {
    seed_demo_events(s);
    s.settings.theme = ThemeMode::Dark;
    persist_scene_settings(s);
}

fn scene_first_run(s: &mut AppState) {
    reset_scene_base(s, ThemeMode::Light, false);
    s.modal = ActiveModal::FirstRun(FirstRunForm::default());
}

fn scene_new_event(s: &mut AppState) {
    seed_demo_events(s);
    let today = scene_today();
    s.modal = ActiveModal::EventForm(Box::new(EventFormState {
        editing_id: None,
        title: TextEdit::new("Tokyo Cherry Blossom Trip"),
        date: TextEdit::new(add_days_iso(today, 98)),
        time_hm: TextEdit::new("09:00"),
        notes: TextEdit::new("Reserve window seats and book hotel near Shinjuku"),
        color: EventColor::Coral,
        reminder: Reminder::OneDayBefore,
        recurrence: Recurrence::None,
        error: None,
    }));
}

fn scene_settings(s: &mut AppState) {
    seed_demo_events(s);
    s.open_settings_modal();
}

fn scene_about(s: &mut AppState) {
    seed_demo_events(s);
    s.open_about_modal(AboutTab::About);
}

fn scene_empty(s: &mut AppState) {
    reset_scene_base(s, ThemeMode::Light, true);
}

fn scene_widget_upcoming(s: &mut AppState) {
    seed_demo_events(s);
    s.settings.theme = ThemeMode::Light;
    persist_scene_settings(s);

    if let Some(event_id) = event_id_by_title(s, "Winter Solstice Hike") {
        upsert_scene_widget(
            s,
            WidgetRecord {
                event_id,
                x: 0,
                y: 0,
                width: DEFAULT_WIDGET_WIDTH,
                height: DEFAULT_WIDGET_HEIGHT,
                layer: WidgetLayer::Floating,
                style: WidgetStyle::Solid,
                opacity: 0.96,
                placement_json: None,
            },
        );
        s.widget_preview_event_id = Some(event_id);
    }
}

fn scene_widget_today(s: &mut AppState) {
    seed_demo_events(s);
    s.settings.theme = ThemeMode::Light;
    persist_scene_settings(s);

    if let Some(event_id) = event_id_by_title(s, "Minimaldoro v2.0 Launch") {
        upsert_scene_widget(
            s,
            WidgetRecord {
                event_id,
                x: 0,
                y: 0,
                width: DEFAULT_WIDGET_WIDTH,
                height: DEFAULT_WIDGET_HEIGHT,
                layer: WidgetLayer::Floating,
                style: WidgetStyle::Solid,
                opacity: 0.96,
                placement_json: None,
            },
        );
        s.widget_preview_event_id = Some(event_id);
    }
}

fn scene_widget_dark(s: &mut AppState) {
    seed_demo_events(s);
    s.settings.theme = ThemeMode::Dark;
    persist_scene_settings(s);

    if let Some(event_id) = event_id_by_title(s, "New Year's Eve") {
        upsert_scene_widget(
            s,
            WidgetRecord {
                event_id,
                x: 0,
                y: 0,
                width: DEFAULT_WIDGET_WIDTH,
                height: DEFAULT_WIDGET_HEIGHT,
                layer: WidgetLayer::Floating,
                style: WidgetStyle::Glass,
                opacity: 0.92,
                placement_json: None,
            },
        );
        s.widget_preview_event_id = Some(event_id);
    }
}

fn scene_widget_celebrated(s: &mut AppState) {
    seed_demo_events(s);
    s.settings.theme = ThemeMode::Light;
    persist_scene_settings(s);

    if let Some(event_id) = event_id_by_title(s, "Design System Milestone") {
        upsert_scene_widget(
            s,
            WidgetRecord {
                event_id,
                x: 0,
                y: 0,
                width: DEFAULT_WIDGET_WIDTH,
                height: DEFAULT_WIDGET_HEIGHT,
                layer: WidgetLayer::Floating,
                style: WidgetStyle::Solid,
                opacity: 0.96,
                placement_json: None,
            },
        );
        s.widget_preview_event_id = Some(event_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_demo_events_populates_expected_counts_and_pins() {
        let mut s = AppState::new_headless();
        seed_demo_events(&mut s);

        assert_eq!(s.today, scene_today());
        assert_eq!(s.events.len(), 6);
        assert_eq!(s.widgets.len(), 2);

        let counts = s.filter_counts();
        assert_eq!(counts.all, 6);
        assert_eq!(counts.upcoming, 4);
        assert_eq!(counts.past, 1);
        assert_eq!(counts.celebrated, 1);
    }

    #[test]
    fn all_registered_scenes_initialize_deterministically() {
        assert_eq!(SCENES.len(), 11);

        for (name, setup) in SCENES {
            let mut s = AppState::new_headless();
            setup(&mut s);
            assert_eq!(s.today, scene_today(), "scene {name} must pin scene_today");
        }
    }
}
