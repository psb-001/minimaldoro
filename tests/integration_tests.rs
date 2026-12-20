#![forbid(unsafe_code)]

//! End-to-end backend and headless Rune UI integration test suite for Minimaldoro.
//!
//! Exercises the real SQLite database, WAL-safe legacy Electron migration, JSON
//! backup/import round-trips, reminder & wake scheduler, and deterministic
//! headless Rune UI across both the main dashboard window and multi-density
//! native desktop widgets.

use std::cmp::Reverse;
use std::fs;

use chrono::{DateTime, Duration, Local, NaiveDate, TimeZone};
use minimaldoro::backend::backup::{self, ImportSummary};
use minimaldoro::backend::db::{Database, migrate_legacy_db_file};
use minimaldoro::backend::scheduler::{
    REMINDER_GRACE_HOURS, evaluate_due_reminders, next_wake_unix_ms,
};
use minimaldoro::domain::date::{add_days_iso, next_local_midnight, reminder_trigger_time};
use minimaldoro::domain::{
    AppSettings, DEFAULT_WIDGET_HEIGHT, DEFAULT_WIDGET_WIDTH, Event, EventColor, EventDraft,
    EventFilter, Recurrence, Reminder, SortOrder, ThemeMode, WidgetLayer, WidgetRecord,
    WidgetStyle,
};
use minimaldoro::scenes::{SCENES, scene_today, seed_demo_events};
use minimaldoro::state::{AboutTab, ActiveModal, AppState, FirstRunForm, widget_window_key};
use minimaldoro::ui::widget_view;
use rune::rune_json::Value;
use rune::{Env, Key, KeyEvent, Runtime};
use rusqlite::{Connection, params};
use tempfile::tempdir;

const DT: f64 = 1.0 / 60.0;
const MAIN_SIZE: (f32, f32) = (780.0, 680.0);
const WIDGET_COMPACT_SIZE: (f32, f32) = (190.0, 120.0);
const WIDGET_STANDARD_SIZE: (f32, f32) = (260.0, 168.0);
const WIDGET_EXPANDED_SIZE: (f32, f32) = (380.0, 260.0);

fn build_main_runtime(dark: bool) -> Runtime<AppState> {
    let mut rt = minimaldoro::build_headless_app().headless_runtime(MAIN_SIZE, Env::new(dark, 2.0));
    rt.frame(0.0);
    rt.settle_all();
    rt.frame(DT);
    rt
}

fn find_scene(name: &str) -> fn(&mut AppState) {
    SCENES
        .iter()
        .find_map(|(scene_name, setup)| (*scene_name == name).then_some(*setup))
        .unwrap_or_else(|| panic!("scene '{name}' must exist in minimaldoro::scenes::SCENES"))
}

fn apply_scene(rt: &mut Runtime<AppState>, name: &str) {
    let setup = find_scene(name);
    rt.update(|s, _| setup(s));
    rt.frame(0.0);
    rt.settle_all();
    rt.frame(DT);
}

fn send_key(rt: &mut Runtime<AppState>, key: Key) {
    rt.key(KeyEvent::from(key));
    rt.frame(DT);
}

fn type_text(rt: &mut Runtime<AppState>, text: &str) {
    for ch in text.chars() {
        rt.key(KeyEvent::from(Key::Text(ch.to_string())));
        rt.frame(DT);
    }
}

fn find_node<'a>(node: &'a Value, pred: &impl Fn(&Value) -> bool) -> Option<&'a Value> {
    if pred(node) {
        return Some(node);
    }
    node.get("children")?
        .as_array()?
        .iter()
        .find_map(|child| find_node(child, pred))
}

fn by_key<'a>(tree: &'a Value, key: &str) -> Option<&'a Value> {
    find_node(tree, &|n| n.get("key").and_then(Value::as_str) == Some(key))
}

fn has_state(node: &Value, state: &str) -> bool {
    node.get("states")
        .and_then(Value::as_array)
        .is_some_and(|states| states.iter().any(|s| s.as_str() == Some(state)))
}

fn count_nodes(node: &Value) -> usize {
    let child_count = node
        .get("children")
        .and_then(Value::as_array)
        .map_or(0, |children| children.iter().map(count_nodes).sum());
    1 + child_count
}

fn tree_contains_text(node: &Value, needle: &str) -> bool {
    let matches_here = ["name", "value", "description"].into_iter().any(|field| {
        node.get(field)
            .and_then(Value::as_str)
            .is_some_and(|text| text.contains(needle))
    });
    if matches_here {
        return true;
    }
    node.get("children")
        .and_then(Value::as_array)
        .is_some_and(|children| {
            children
                .iter()
                .any(|child| tree_contains_text(child, needle))
        })
}

fn assert_no_first_run_modal(tree: &Value, context: &str) {
    assert!(
        by_key(tree, "firstrun-dialog").is_none(),
        "{context}: firstrun-dialog must never render"
    );
    assert!(
        by_key(tree, "firstrun-overlay").is_none(),
        "{context}: firstrun-overlay must never render"
    );
    assert!(
        by_key(tree, "firstrun-get-started").is_none(),
        "{context}: firstrun-get-started must never render"
    );
}

fn build_widget_runtime(
    event: Event,
    widget: Option<WidgetRecord>,
    settings: AppSettings,
    today: NaiveDate,
    size: (f32, f32),
    dark: bool,
) -> Runtime<AppState> {
    let event_id = event.id;
    let mut state = AppState::new_headless();
    state.today = today;
    state.settings = settings;
    state.events.push(event);
    if let Some(record) = widget {
        state.widgets.insert(event_id, record);
    }

    let mut rt = Runtime::new(state, widget_view::view, size, Env::new(dark, 2.0));
    rt.set_window_key(Some(&widget_window_key(event_id)));
    rt.frame(0.0);
    rt.settle_all();
    rt.frame(DT);
    rt
}

fn local_dt(y: i32, m: u32, d: u32, hh: u32, mm: u32, ss: u32) -> DateTime<Local> {
    Local
        .with_ymd_and_hms(y, m, d, hh, mm, ss)
        .earliest()
        .expect("valid unambiguous local datetime")
}

// ---------------------------------------------------------------------------
// 1. All 11 Scenes Render Cleanly Without Duplicate Keys (Light & Dark)
// ---------------------------------------------------------------------------

#[test]
fn all_11_scenes_render_cleanly_without_duplicate_keys() {
    assert_eq!(SCENES.len(), 11, "expected exactly 11 registered scenes");

    for dark in [false, true] {
        for &(name, setup) in SCENES {
            let is_widget = name.starts_with("widget-");
            let size = if is_widget {
                WIDGET_STANDARD_SIZE
            } else {
                MAIN_SIZE
            };

            let mut rt =
                minimaldoro::build_headless_app().headless_runtime(size, Env::new(dark, 2.0));
            rt.update(|s, _| setup(s));
            rt.frame(0.0);
            rt.settle_all();
            rt.frame(DT);

            let dupes = rt.duplicate_keys();
            assert!(
                dupes.is_empty(),
                "scene '{name}' (dark={dark}) rendered duplicate keys: {dupes:?}"
            );

            let tree = rt.accessibility_json();
            let node_count = count_nodes(&tree);
            assert!(
                node_count > 1,
                "scene '{name}' (dark={dark}) produced an empty accessibility tree"
            );

            if is_widget {
                assert_no_first_run_modal(&tree, &format!("widget scene '{name}' (dark={dark})"));
                let preview_id = rt
                    .state
                    .widget_preview_event_id
                    .unwrap_or_else(|| panic!("widget scene '{name}' must bind an event"));
                assert!(
                    by_key(&tree, &format!("widget-card-{preview_id}")).is_some(),
                    "widget scene '{name}' (dark={dark}) did not render widget-card-{preview_id}"
                );
            } else if name == "first-run" {
                assert!(
                    by_key(&tree, "firstrun-dialog").is_some(),
                    "first-run scene (dark={dark}) must render firstrun-dialog"
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 2. First-Run Onboarding Blocks Until Both Legal Consents Checked
// ---------------------------------------------------------------------------

#[test]
fn first_run_onboarding_blocks_until_both_consents_checked() {
    let mut rt = build_main_runtime(false);
    apply_scene(&mut rt, "first-run");

    assert!(!rt.state.settings.first_run_complete());
    assert!(matches!(rt.state.modal, ActiveModal::FirstRun(_)));

    let initial_tree = rt.accessibility_json();
    assert!(by_key(&initial_tree, "firstrun-dialog").is_some());
    assert!(by_key(&initial_tree, "firstrun-error").is_none());

    // Clicking "Get Started" with neither consent checked keeps modal open and shows error alert.
    rt.click("firstrun-get-started");
    assert!(
        matches!(rt.state.modal, ActiveModal::FirstRun(_)),
        "first-run modal must stay open when no consents are checked"
    );
    assert!(!rt.state.settings.first_run_complete());

    let unchecked_tree = rt.accessibility_json();
    let err_node = by_key(&unchecked_tree, "firstrun-error")
        .expect("clicking Get Started unchecked must render firstrun-error alert");
    assert_eq!(err_node.get("role").and_then(Value::as_str), Some("alert"));
    assert!(has_state(err_node, "live-assertive"));
    assert!(tree_contains_text(err_node, "Terms & Conditions"));
    assert!(tree_contains_text(err_node, "Privacy Policy"));

    // Checking only Terms & Conditions still blocks onboarding.
    rt.click("firstrun-accept-terms");
    let one_checked_tree = rt.accessibility_json();
    let terms_cb = by_key(&one_checked_tree, "firstrun-accept-terms").expect("terms checkbox");
    let privacy_cb =
        by_key(&one_checked_tree, "firstrun-accept-privacy").expect("privacy checkbox");
    assert!(has_state(terms_cb, "checked"));
    assert!(has_state(privacy_cb, "unchecked"));

    rt.click("firstrun-get-started");
    assert!(
        matches!(rt.state.modal, ActiveModal::FirstRun(_)),
        "first-run modal must stay open when Privacy Policy is still unchecked"
    );
    assert!(!rt.state.settings.first_run_complete());
    assert!(by_key(&rt.accessibility_json(), "firstrun-error").is_some());

    // Checking Privacy Policy satisfies both consents and clears the inline error.
    rt.click("firstrun-accept-privacy");
    let both_checked_tree = rt.accessibility_json();
    assert!(has_state(
        by_key(&both_checked_tree, "firstrun-accept-privacy").expect("privacy checkbox"),
        "checked"
    ));
    assert!(
        by_key(&both_checked_tree, "firstrun-error").is_none(),
        "checking both consents should clear validation error"
    );

    // Submitting with both consents accepted completes onboarding and persists to SQLite.
    rt.click("firstrun-get-started");
    assert!(rt.state.settings.first_run_complete());
    assert!(rt.state.settings.terms_accepted);
    assert!(rt.state.settings.privacy_accepted);
    assert!(matches!(rt.state.modal, ActiveModal::None));
    assert!(by_key(&rt.accessibility_json(), "firstrun-dialog").is_none());

    let persisted = rt
        .state
        .db
        .as_ref()
        .expect("headless runtime must have in-memory SQLite DB")
        .load_settings()
        .expect("load_settings should succeed");
    assert!(persisted.first_run_complete());
    assert!(rt.duplicate_keys().is_empty());
}

// ---------------------------------------------------------------------------
// 3. Create, Edit, Pin (+ Multi-Density Widget), Celebrate, Delete & Undo
// ---------------------------------------------------------------------------

#[test]
fn create_edit_celebrate_pin_delete_and_undo_event_flow() {
    let mut rt = build_main_runtime(false);
    let today = scene_today();
    rt.update(|s, _| {
        s.today = today;
    });
    rt.frame(DT);

    // 1. Open New Event modal and verify empty title shows validation error without closing modal.
    rt.click("btn-new-event");
    assert!(matches!(rt.state.modal, ActiveModal::EventForm(_)));
    assert!(by_key(&rt.accessibility_json(), "event-form-dialog").is_some());

    rt.click("event-form-submit");
    assert!(
        matches!(rt.state.modal, ActiveModal::EventForm(_)),
        "empty title submission must keep EventForm modal open"
    );
    let err_tree = rt.accessibility_json();
    let form_err =
        by_key(&err_tree, "event-form-error").expect("validation alert should be visible");
    assert_eq!(form_err.get("role").and_then(Value::as_str), Some("alert"));
    assert!(rt.state.events.is_empty());

    // 2. Fill valid title, pick +30d date preset, add notes, and create event.
    rt.click("event-form-title");
    type_text(&mut rt, "Orbital Launch");
    rt.click("event-form-preset-30d");
    rt.update(|s, _| {
        if let ActiveModal::EventForm(form) = &mut s.modal {
            form.notes
                .replace_text("Telemetry check before liftoff".to_string());
        }
    });
    rt.frame(DT);
    rt.click("event-form-submit");

    assert!(matches!(rt.state.modal, ActiveModal::None));
    assert_eq!(rt.state.events.len(), 1);
    let event_id = rt.state.events[0].id;
    assert_eq!(rt.state.events[0].title, "Orbital Launch");
    assert_eq!(rt.state.events[0].date, add_days_iso(today, 30));

    // Confirm event persisted in SQLite and displayed in the card grid.
    let stored = rt
        .state
        .db
        .as_ref()
        .expect("db")
        .get_event(event_id)
        .expect("get_event")
        .expect("created event must be persisted in SQLite");
    assert_eq!(stored.title, "Orbital Launch");
    assert_eq!(stored.date, add_days_iso(today, 30));
    assert_eq!(stored.notes, "Telemetry check before liftoff");

    let created_tree = rt.accessibility_json();
    assert!(by_key(&created_tree, "events-grid").is_some());
    assert!(by_key(&created_tree, &format!("event-card-{event_id}")).is_some());

    // 3. Click event card to edit title & date (+7d), save, and verify persistence.
    rt.click(&format!("event-card-{event_id}"));
    match &rt.state.modal {
        ActiveModal::EventForm(form) => assert_eq!(form.editing_id, Some(event_id)),
        other => panic!("expected EventForm edit modal, got {other:?}"),
    }
    rt.update(|s, _| {
        if let ActiveModal::EventForm(form) = &mut s.modal {
            form.title.replace_text("Orbital Launch v2".to_string());
        }
    });
    rt.frame(DT);
    rt.click("event-form-preset-7d");
    rt.click("event-form-submit");

    assert!(matches!(rt.state.modal, ActiveModal::None));
    let edited = rt.state.event_by_id(event_id).expect("edited event");
    assert_eq!(edited.title, "Orbital Launch v2");
    assert_eq!(edited.date, add_days_iso(today, 7));

    let edited_db = rt
        .state
        .db
        .as_ref()
        .expect("db")
        .get_event(event_id)
        .expect("get_event")
        .expect("edited event in db");
    assert_eq!(edited_db.title, "Orbital Launch v2");
    assert_eq!(edited_db.date, add_days_iso(today, 7));

    // 4. Pin desktop widget and render widget_view across Compact, Standard, and Expanded sizes.
    rt.click(&format!("event-pin-{event_id}"));
    assert!(rt.state.is_pinned(event_id));
    let pinned_record = rt
        .state
        .db
        .as_ref()
        .expect("db")
        .get_widget(event_id)
        .expect("get_widget")
        .expect("pinned widget must be persisted in SQLite");

    let event_snapshot = rt.state.event_by_id(event_id).cloned().expect("event");
    let settings_snapshot = rt.state.settings.clone();
    for (tier, size) in [
        ("compact", WIDGET_COMPACT_SIZE),
        ("standard", WIDGET_STANDARD_SIZE),
        ("expanded", WIDGET_EXPANDED_SIZE),
    ] {
        let widget_rt = build_widget_runtime(
            event_snapshot.clone(),
            Some(pinned_record.clone()),
            settings_snapshot.clone(),
            today,
            size,
            false,
        );
        assert!(
            widget_rt.duplicate_keys().is_empty(),
            "{tier} widget ({size:?}) rendered duplicate keys: {:?}",
            widget_rt.duplicate_keys()
        );
        let wtree = widget_rt.accessibility_json();
        assert_no_first_run_modal(&wtree, &format!("{tier} widget"));
        assert!(
            by_key(&wtree, &format!("widget-card-{event_id}")).is_some(),
            "{tier} widget missing widget-card-{event_id}"
        );
        assert!(
            tree_contains_text(&wtree, "Orbital Launch v2"),
            "{tier} widget missing event title"
        );
        assert!(
            tree_contains_text(&wtree, "7") && tree_contains_text(&wtree, "days left"),
            "{tier} widget missing live '7 days left' countdown"
        );
        if tier == "expanded" {
            assert!(
                tree_contains_text(&wtree, "Telemetry check before liftoff"),
                "expanded widget should render event notes"
            );
        }
    }

    // 5. Toggle Celebrate and Restore Active in both directions.
    rt.click(&format!("event-celebrate-{event_id}"));
    assert!(rt.state.event_by_id(event_id).expect("event").celebrated);
    assert!(
        rt.state
            .db
            .as_ref()
            .expect("db")
            .get_event(event_id)
            .expect("get_event")
            .expect("event")
            .celebrated
    );
    let celebrated_tree = rt.accessibility_json();
    assert!(by_key(&celebrated_tree, &format!("event-restore-{event_id}")).is_some());
    assert!(by_key(&celebrated_tree, &format!("event-celebrate-{event_id}")).is_none());

    rt.click(&format!("event-restore-{event_id}"));
    assert!(!rt.state.event_by_id(event_id).expect("event").celebrated);
    assert!(
        !rt.state
            .db
            .as_ref()
            .expect("db")
            .get_event(event_id)
            .expect("get_event")
            .expect("event")
            .celebrated
    );
    let restored_active_tree = rt.accessibility_json();
    assert!(
        by_key(
            &restored_active_tree,
            &format!("event-celebrate-{event_id}")
        )
        .is_some()
    );
    assert!(by_key(&restored_active_tree, &format!("event-restore-{event_id}")).is_none());

    // 6. Open Delete Confirm modal, confirm deletion, verify removal & Undo toast.
    rt.update(|s, _| s.open_delete_confirm(event_id));
    rt.frame(DT);
    assert!(matches!(
        rt.state.modal,
        ActiveModal::ConfirmDelete { event_id: id, .. } if id == event_id
    ));
    assert!(
        by_key(
            &rt.accessibility_json(),
            &format!("confirm-delete-{event_id}-dialog")
        )
        .is_some()
    );

    rt.click("confirm-delete-confirm");
    assert!(matches!(rt.state.modal, ActiveModal::None));
    assert!(rt.state.events.is_empty());
    assert!(!rt.state.is_pinned(event_id));
    assert!(
        rt.state
            .db
            .as_ref()
            .expect("db")
            .list_events()
            .expect("list_events")
            .is_empty()
    );
    assert!(
        rt.state
            .db
            .as_ref()
            .expect("db")
            .get_widget(event_id)
            .expect("get_widget")
            .is_none()
    );
    assert!(rt.state.toast.as_ref().is_some_and(|t| t.can_undo));
    let deleted_tree = rt.accessibility_json();
    assert!(by_key(&deleted_tree, "toast-bar").is_some());
    assert!(by_key(&deleted_tree, "toast-undo-btn").is_some());

    // 7a. Click Undo toast button and verify both event & pinned widget restore cleanly.
    rt.click("toast-undo-btn");
    assert_eq!(rt.state.events.len(), 1);
    assert!(rt.state.event_by_id(event_id).is_some());
    assert!(rt.state.is_pinned(event_id));
    assert!(
        rt.state
            .db
            .as_ref()
            .expect("db")
            .get_event(event_id)
            .expect("get_event")
            .is_some()
    );
    assert!(
        rt.state
            .db
            .as_ref()
            .expect("db")
            .get_widget(event_id)
            .expect("get_widget")
            .is_some()
    );
    assert!(by_key(&rt.accessibility_json(), &format!("event-card-{event_id}")).is_some());

    // 7b. Verify Cmd+Z keyboard shortcut also restores a deleted event & widget.
    rt.update(|s, _| s.open_delete_confirm(event_id));
    rt.frame(DT);
    rt.click("confirm-delete-confirm");
    assert!(rt.state.events.is_empty());
    assert!(!rt.state.is_pinned(event_id));

    send_key(&mut rt, Key::Command('z'));
    assert_eq!(rt.state.events.len(), 1);
    assert!(rt.state.is_pinned(event_id));
    assert!(rt.duplicate_keys().is_empty());
}

// ---------------------------------------------------------------------------
// 4. Tabs, Search, and Sort Filter Events Accurately
// ---------------------------------------------------------------------------

#[test]
fn tabs_search_and_sort_filter_events_accurately() {
    let mut rt = build_main_runtime(false);
    rt.update(|s, _| seed_demo_events(s));
    rt.frame(0.0);
    rt.settle_all();
    rt.frame(DT);

    let counts = rt.state.filter_counts();
    assert_eq!(counts.all, 6);
    assert_eq!(counts.upcoming, 4);
    assert_eq!(counts.past, 1);
    assert_eq!(counts.celebrated, 1);

    // Click through All, Upcoming, Past, and Celebrated tabs and verify counts & rendered cards.
    let tab_cases = [
        ("filter-tab-all", EventFilter::All, counts.all),
        (
            "filter-tab-upcoming",
            EventFilter::Upcoming,
            counts.upcoming,
        ),
        ("filter-tab-past", EventFilter::Past, counts.past),
        (
            "filter-tab-celebrated",
            EventFilter::Celebrated,
            counts.celebrated,
        ),
    ];

    for (tab_key, expected_filter, expected_count) in tab_cases {
        rt.click(tab_key);
        assert_eq!(rt.state.active_filter, expected_filter);

        let visible_ids: Vec<i64> = rt
            .state
            .visible_events()
            .into_iter()
            .map(|ev| ev.id)
            .collect();
        assert_eq!(
            visible_ids.len(),
            expected_count,
            "tab '{tab_key}' visible count mismatch"
        );

        let tree = rt.accessibility_json();
        for ev in &rt.state.events {
            let card_key = format!("event-card-{}", ev.id);
            let should_show = visible_ids.contains(&ev.id);
            assert_eq!(
                by_key(&tree, &card_key).is_some(),
                should_show,
                "tab '{tab_key}': card '{card_key}' visibility mismatch"
            );
        }
    }

    // Return to All and test live search filtering + clearing.
    rt.click("filter-tab-all");
    rt.click("search-input");
    type_text(&mut rt, "Hike");
    assert_eq!(rt.state.visible_events().len(), 1);
    assert_eq!(rt.state.visible_events()[0].title, "Winter Solstice Hike");
    assert!(by_key(&rt.accessibility_json(), "btn-search-clear").is_some());

    rt.click("btn-search-clear");
    assert!(rt.state.search_edit.text.is_empty());
    assert_eq!(rt.state.visible_events().len(), counts.all);

    // Search with zero matches renders the empty state with a Clear search recovery button.
    rt.click("search-input");
    type_text(&mut rt, "nonexistent-countdown-xyz");
    assert!(rt.state.visible_events().is_empty());
    assert!(by_key(&rt.accessibility_json(), "empty-state").is_some());
    rt.click("btn-empty-clear-search");
    assert_eq!(rt.state.visible_events().len(), counts.all);

    // Verify sort cycling: Soonest -> Latest -> TitleAsc -> RecentlyAdded -> Soonest.
    assert_eq!(rt.state.settings.sort_order, SortOrder::Soonest);
    let soonest_titles: Vec<&str> = rt
        .state
        .visible_events()
        .into_iter()
        .map(|ev| ev.title.as_str())
        .collect();
    assert_eq!(
        soonest_titles,
        vec![
            "Minimaldoro v2.0 Launch",
            "Winter Solstice Hike",
            "New Year's Eve",
            "Alex's Birthday",
            "First Prototype Shipped",
            "Design System Milestone",
        ]
    );

    rt.click("btn-sort-cycle");
    assert_eq!(rt.state.settings.sort_order, SortOrder::Latest);
    let latest_titles: Vec<&str> = rt
        .state
        .visible_events()
        .into_iter()
        .map(|ev| ev.title.as_str())
        .collect();
    assert_eq!(latest_titles.first().copied(), Some("Alex's Birthday"));
    assert_eq!(
        latest_titles.last().copied(),
        Some("Design System Milestone")
    );

    rt.click("btn-sort-cycle");
    assert_eq!(rt.state.settings.sort_order, SortOrder::TitleAsc);
    let alpha_titles: Vec<&str> = rt
        .state
        .visible_events()
        .into_iter()
        .map(|ev| ev.title.as_str())
        .collect();
    assert_eq!(
        alpha_titles,
        vec![
            "Alex's Birthday",
            "Design System Milestone",
            "First Prototype Shipped",
            "Minimaldoro v2.0 Launch",
            "New Year's Eve",
            "Winter Solstice Hike",
        ]
    );

    rt.click("btn-sort-cycle");
    assert_eq!(rt.state.settings.sort_order, SortOrder::RecentlyAdded);
    let recent = rt.state.visible_events();
    assert_eq!(recent.len(), 6);
    assert_eq!(recent[0].title, "Design System Milestone");
    for pair in recent.windows(2) {
        let a = (Reverse(pair[0].created_at.as_str()), Reverse(pair[0].id));
        let b = (Reverse(pair[1].created_at.as_str()), Reverse(pair[1].id));
        assert!(a <= b, "RecentlyAdded order violated: {a:?} > {b:?}");
    }
    assert_eq!(
        rt.state
            .db
            .as_ref()
            .expect("db")
            .load_settings()
            .expect("load_settings")
            .sort_order,
        SortOrder::RecentlyAdded
    );

    rt.click("btn-sort-cycle");
    assert_eq!(rt.state.settings.sort_order, SortOrder::Soonest);
    assert!(rt.duplicate_keys().is_empty());
}

// ---------------------------------------------------------------------------
// 5. Widget View Never Flashes First-Run & Handles Deleted Events Gracefully
// ---------------------------------------------------------------------------

#[test]
fn widget_view_never_flashes_first_run_and_handles_deleted_event() {
    let today = scene_today();
    let mut state = AppState::new_headless();
    state.today = today;
    state.settings.terms_accepted = false;
    state.settings.privacy_accepted = false;
    state.modal = ActiveModal::FirstRun(FirstRunForm::default());

    let (pinned_event, other_event) = {
        let db = state.db.as_mut().expect("in-memory db");
        db.save_settings(&state.settings)
            .expect("save unaccepted settings");

        let ev_a = db
            .add_event(&EventDraft {
                title: "Solstice Launch".to_string(),
                date: add_days_iso(today, 5),
                time_hm: Some("10:00".to_string()),
                color: EventColor::Vermilion,
                reminder: Reminder::TwoHoursBefore,
                recurrence: Recurrence::None,
                notes: String::new(),
            })
            .expect("insert event A");
        let ev_b = db
            .add_event(&EventDraft {
                title: "Fallback Trap Event".to_string(),
                date: add_days_iso(today, 15),
                time_hm: None,
                color: EventColor::Cobalt,
                reminder: Reminder::None,
                recurrence: Recurrence::None,
                notes: String::new(),
            })
            .expect("insert event B");

        let record = WidgetRecord {
            event_id: ev_a.id,
            x: 120,
            y: 80,
            width: DEFAULT_WIDGET_WIDTH,
            height: DEFAULT_WIDGET_HEIGHT,
            layer: WidgetLayer::Floating,
            style: WidgetStyle::Solid,
            opacity: 0.96,
            placement_json: None,
        };
        db.upsert_widget(&record).expect("persist widget A");
        state.widgets.insert(ev_a.id, record);
        (ev_a, ev_b)
    };

    let pinned_id = pinned_event.id;
    let other_id = other_event.id;
    state.events.push(pinned_event);
    state.events.push(other_event);

    let mut rt = Runtime::new(
        state,
        widget_view::view,
        WIDGET_STANDARD_SIZE,
        Env::new(false, 2.0),
    );
    rt.set_window_key(Some(&widget_window_key(pinned_id)));
    rt.frame(0.0);
    rt.settle_all();
    rt.frame(DT);

    // Even with terms_accepted == false and ActiveModal::FirstRun active, widget renders cleanly.
    assert!(!rt.state.settings.first_run_complete());
    assert!(matches!(rt.state.modal, ActiveModal::FirstRun(_)));
    assert!(rt.duplicate_keys().is_empty());

    let active_tree = rt.accessibility_json();
    assert_no_first_run_modal(&active_tree, "widget_view with incomplete first-run");
    assert!(by_key(&active_tree, &format!("widget-card-{pinned_id}")).is_some());
    assert!(tree_contains_text(&active_tree, "Solstice Launch"));
    assert!(tree_contains_text(&active_tree, "5"));
    assert!(tree_contains_text(&active_tree, "days left"));

    // Deleting the bound event switches widget_view to the graceful "Event removed" fallback
    // rather than silently switching to the other remaining event.
    rt.update(|s, tx| s.delete_event_by_id(pinned_id, tx));
    rt.frame(DT);
    rt.settle_all();
    rt.frame(DT);

    assert_eq!(rt.state.events.len(), 1);
    assert_eq!(rt.state.events[0].id, other_id);
    assert!(rt.duplicate_keys().is_empty());

    let removed_tree = rt.accessibility_json();
    assert_no_first_run_modal(&removed_tree, "removed widget_view");
    assert!(by_key(&removed_tree, &format!("widget-card-{pinned_id}")).is_none());
    assert!(by_key(&removed_tree, &format!("widget-card-{other_id}")).is_none());
    assert!(by_key(&removed_tree, "widget-card-removed").is_some());
    assert!(by_key(&removed_tree, "widget-removed-close-btn").is_some());
    assert!(tree_contains_text(&removed_tree, "Event removed"));
    assert!(
        !tree_contains_text(&removed_tree, "Fallback Trap Event"),
        "removed widget must never silently display another event"
    );
}

// ---------------------------------------------------------------------------
// 6. Escape Key Closes All Dismissible Modals & Respects First-Run Guard
// ---------------------------------------------------------------------------

#[test]
fn escape_key_closes_all_dismissible_modals_and_respects_first_run() {
    let mut rt = build_main_runtime(false);
    rt.update(|s, _| seed_demo_events(s));
    rt.frame(0.0);
    rt.settle_all();
    rt.frame(DT);

    // 1. Settings modal closes on Escape.
    rt.click("btn-settings");
    assert!(matches!(rt.state.modal, ActiveModal::Settings));
    assert!(by_key(&rt.accessibility_json(), "settings-dialog").is_some());
    send_key(&mut rt, Key::Escape);
    assert!(matches!(rt.state.modal, ActiveModal::None));
    assert!(by_key(&rt.accessibility_json(), "settings-dialog").is_none());

    // 2. About modal closes on Escape.
    rt.click("footer-link-about");
    assert!(matches!(
        rt.state.modal,
        ActiveModal::About(AboutTab::About)
    ));
    assert!(by_key(&rt.accessibility_json(), "about-dialog").is_some());
    send_key(&mut rt, Key::Escape);
    assert!(matches!(rt.state.modal, ActiveModal::None));
    assert!(by_key(&rt.accessibility_json(), "about-dialog").is_none());

    // 3. New Event modal (with autofocused text input) closes on Escape.
    rt.click("btn-new-event");
    assert!(matches!(rt.state.modal, ActiveModal::EventForm(_)));
    assert!(by_key(&rt.accessibility_json(), "event-form-dialog").is_some());
    send_key(&mut rt, Key::Escape);
    assert!(matches!(rt.state.modal, ActiveModal::None));
    assert!(by_key(&rt.accessibility_json(), "event-form-dialog").is_none());

    // 4. ConfirmDelete modal closes on Escape without deleting the event.
    let target_id = rt.state.events[0].id;
    let count_before = rt.state.events.len();
    rt.update(|s, _| s.open_delete_confirm(target_id));
    rt.frame(DT);
    assert!(matches!(
        rt.state.modal,
        ActiveModal::ConfirmDelete { event_id, .. } if event_id == target_id
    ));
    assert!(
        by_key(
            &rt.accessibility_json(),
            &format!("confirm-delete-{target_id}-dialog")
        )
        .is_some()
    );
    send_key(&mut rt, Key::Escape);
    assert!(matches!(rt.state.modal, ActiveModal::None));
    assert_eq!(rt.state.events.len(), count_before);

    // 5. Incomplete FirstRunModal cannot be bypassed with Escape.
    apply_scene(&mut rt, "first-run");
    assert!(!rt.state.settings.first_run_complete());
    assert!(matches!(rt.state.modal, ActiveModal::FirstRun(_)));

    send_key(&mut rt, Key::Escape);
    assert!(
        matches!(rt.state.modal, ActiveModal::FirstRun(_)),
        "Escape must never bypass incomplete FirstRunModal"
    );
    assert!(by_key(&rt.accessibility_json(), "firstrun-dialog").is_some());

    // Expanding inline Terms preview and pressing Escape closes only the preview,
    // keeping FirstRunModal locked open; a second Escape still keeps it open.
    rt.click("firstrun-doc-terms");
    assert!(matches!(
        &rt.state.modal,
        ActiveModal::FirstRun(form) if form.active_doc == Some(AboutTab::Terms)
    ));
    send_key(&mut rt, Key::Escape);
    assert!(matches!(
        &rt.state.modal,
        ActiveModal::FirstRun(form) if form.active_doc.is_none()
    ));
    send_key(&mut rt, Key::Escape);
    assert!(matches!(rt.state.modal, ActiveModal::FirstRun(_)));
    assert!(by_key(&rt.accessibility_json(), "firstrun-dialog").is_some());
    assert!(rt.duplicate_keys().is_empty());
}

// ---------------------------------------------------------------------------
// 7. Legacy Electron v0 WAL DB Upgrade & JSON Backup Round-Trip
// ---------------------------------------------------------------------------

#[test]
fn legacy_electron_wal_db_upgrade_and_json_backup_round_trip() {
    let dir = tempdir().expect("tempdir");
    let legacy_dir = dir.path().join("legacy-electron");
    let target_dir = dir.path().join("native-v2");
    fs::create_dir_all(&legacy_dir).expect("create legacy dir");

    let legacy_path = legacy_dir.join("countdown.db");
    let legacy_wal_path = legacy_dir.join("countdown.db-wal");
    let target_path = target_dir.join("countdown.db");

    // Create a realistic legacy Electron v0 database with active uncheckpointed WAL,
    // NULL columns, missing height/notified/recurrence/notes columns, and an orphan widget.
    let legacy_conn = Connection::open(&legacy_path).expect("open legacy db");
    legacy_conn
        .execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA wal_autocheckpoint = 0;
             PRAGMA user_version = 0;
             CREATE TABLE events (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 title TEXT NOT NULL,
                 date TEXT NOT NULL,
                 color TEXT,
                 reminder TEXT,
                 celebrated INTEGER,
                 created_at TEXT
             );
             CREATE TABLE widgets (
                 event_id INTEGER PRIMARY KEY,
                 x INTEGER,
                 y INTEGER,
                 width REAL
             );
             CREATE TABLE settings (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );",
        )
        .expect("create legacy v0 schema");

    legacy_conn
        .execute(
            "INSERT INTO events (title, date, color, reminder, celebrated, created_at)
             VALUES (?1, ?2, NULL, NULL, NULL, NULL)",
            params!["Legacy Launch", "2027-04-10"],
        )
        .expect("insert event 1 with NULL legacy columns");
    let event1_id = legacy_conn.last_insert_rowid();

    legacy_conn
        .execute(
            "INSERT INTO widgets (event_id, x, y, width) VALUES (?1, NULL, 96, 280.0)",
            params![event1_id],
        )
        .expect("insert valid legacy widget missing height & x");
    legacy_conn
        .execute(
            "INSERT INTO widgets (event_id, x, y, width) VALUES (9999, 50, 50, 260.0)",
            [],
        )
        .expect("insert orphan widget");

    legacy_conn
        .execute_batch(
            "INSERT INTO settings (key, value) VALUES
                 ('theme', 'dark'),
                 ('termsAccepted', 'true'),
                 ('privacyAccepted', 'true'),
                 ('autoStart', 'false');",
        )
        .expect("insert legacy settings");

    // Second event written while wal_autocheckpoint = 0 so it sits in the active WAL sidecar.
    legacy_conn
        .execute(
            "INSERT INTO events (title, date, color, reminder, celebrated, created_at)
             VALUES (?1, ?2, ?3, ?4, 1, ?5)",
            params![
                "WAL Sidecar Milestone",
                "2025-11-01",
                "#cc3a05",
                "At time of event",
                "2025-01-01 00:00:00",
            ],
        )
        .expect("insert WAL sidecar event");

    assert!(
        legacy_wal_path.is_file() && fs::metadata(&legacy_wal_path).expect("wal meta").len() > 0,
        "legacy database must have an active non-empty WAL sidecar prior to migration"
    );

    // Migrate WAL-safely while legacy_conn is still open.
    let migrated =
        migrate_legacy_db_file(&legacy_path, &target_path).expect("WAL-safe migration succeeds");
    assert!(migrated);
    assert!(
        legacy_path.is_file(),
        "original legacy database must remain intact"
    );
    drop(legacy_conn);

    // Open migrated DB to execute v0 -> v1 -> v2 schema upgrades and verify every detail.
    let migrated_db = Database::open_at(&target_path).expect("open migrated database");
    let migrated_events = migrated_db.list_events().expect("list migrated events");
    assert_eq!(
        migrated_events.len(),
        2,
        "both base and WAL-sidecar events must survive migration"
    );

    let ev_legacy = migrated_events
        .iter()
        .find(|ev| ev.title == "Legacy Launch")
        .expect("Legacy Launch event");
    assert_eq!(ev_legacy.date, "2027-04-10");
    assert_eq!(ev_legacy.color, EventColor::Amber);
    assert_eq!(ev_legacy.reminder, Reminder::TwoHoursBefore);
    assert_eq!(ev_legacy.recurrence, Recurrence::None);
    assert_eq!(ev_legacy.time_hm, None);
    assert_eq!(ev_legacy.notes, "");
    assert!(!ev_legacy.celebrated);
    assert!(!ev_legacy.notified);
    assert!(!ev_legacy.created_at.is_empty());
    assert!(!ev_legacy.updated_at.is_empty());

    let ev_wal = migrated_events
        .iter()
        .find(|ev| ev.title == "WAL Sidecar Milestone")
        .expect("WAL sidecar event must survive migration");
    assert_eq!(ev_wal.date, "2025-11-01");
    assert_eq!(ev_wal.color, EventColor::Vermilion);
    assert_eq!(ev_wal.reminder, Reminder::AtTimeOfEvent);
    assert!(ev_wal.celebrated);
    assert!(!ev_wal.notified);

    // Orphan widget removed; valid widget gets defaulted x & height + v2 layer/style defaults.
    let migrated_widgets = migrated_db.list_widgets().expect("list migrated widgets");
    assert_eq!(migrated_widgets.len(), 1);
    assert!(
        migrated_db
            .get_widget(9999)
            .expect("orphan lookup")
            .is_none()
    );
    let valid_widget = migrated_db
        .get_widget(ev_legacy.id)
        .expect("valid widget lookup")
        .expect("valid widget should survive migration");
    assert_eq!(valid_widget.x, 120);
    assert_eq!(valid_widget.y, 96);
    assert!((valid_widget.width - 280.0).abs() < 0.01);
    assert!((valid_widget.height - DEFAULT_WIDGET_HEIGHT).abs() < 0.01);
    assert_eq!(valid_widget.layer, WidgetLayer::Floating);
    assert_eq!(valid_widget.style, WidgetStyle::Solid);

    let migrated_settings = migrated_db.load_settings().expect("load migrated settings");
    assert_eq!(migrated_settings.theme, ThemeMode::Dark);
    assert!(migrated_settings.first_run_complete());
    assert!(!migrated_settings.auto_start);

    // Export migrated data to JSON and round-trip into a fresh database.
    let backup_path = dir.path().join("backups").join("minimaldoro-export.json");
    backup::export_to_file(&backup_path, &migrated_events, Some(&migrated_settings))
        .expect("export_to_file should succeed");
    assert!(backup_path.is_file());

    let fresh_db_path = dir.path().join("fresh.db");
    let mut fresh_db = Database::open_at(&fresh_db_path).expect("open fresh db");
    let first_import =
        backup::import_from_file(&backup_path, &mut fresh_db, true).expect("first import");
    assert_eq!(
        first_import,
        ImportSummary {
            imported: 2,
            skipped_duplicates: 0,
            invalid_entries: 0,
            settings_restored: true,
        }
    );

    let imported_events = fresh_db.list_events().expect("list imported events");
    assert_eq!(imported_events.len(), migrated_events.len());
    for (orig, restored) in migrated_events.iter().zip(imported_events.iter()) {
        assert_eq!(restored.title, orig.title);
        assert_eq!(restored.date, orig.date);
        assert_eq!(restored.time_hm, orig.time_hm);
        assert_eq!(restored.color, orig.color);
        assert_eq!(restored.reminder, orig.reminder);
        assert_eq!(restored.recurrence, orig.recurrence);
        assert_eq!(restored.notes, orig.notes);
        assert_eq!(restored.celebrated, orig.celebrated);
    }
    assert_eq!(
        fresh_db.load_settings().expect("load imported settings"),
        migrated_settings
    );

    // Importing the same backup a second time deduplicates cleanly without creating duplicates.
    let second_import =
        backup::import_from_file(&backup_path, &mut fresh_db, false).expect("second import");
    assert_eq!(
        second_import,
        ImportSummary {
            imported: 0,
            skipped_duplicates: 2,
            invalid_entries: 0,
            settings_restored: false,
        }
    );
    assert_eq!(fresh_db.list_events().expect("list after dedup").len(), 2);
}

// ---------------------------------------------------------------------------
// 8. 'At Time of Event', Sleep Catch-Up (12h Grace), Dedup, & Midnight Wake
// ---------------------------------------------------------------------------

#[test]
fn reminder_at_time_of_event_and_sleep_catchup_and_midnight_wake() {
    let mut db = Database::open_in_memory().expect("open in-memory db");
    let date = NaiveDate::from_ymd_opt(2026, 6, 15).expect("valid date");

    let launch = db
        .add_event(&EventDraft {
            title: "Launch Keynote".to_string(),
            date: "2026-06-15".to_string(),
            time_hm: Some("14:00".to_string()),
            color: EventColor::Vermilion,
            reminder: Reminder::AtTimeOfEvent,
            recurrence: Recurrence::None,
            notes: String::new(),
        })
        .expect("add launch event");

    let release_cut = db
        .add_event(&EventDraft {
            title: "Release Cut".to_string(),
            date: "2026-06-15".to_string(),
            time_hm: Some("12:00".to_string()),
            color: EventColor::Amber,
            reminder: Reminder::TwoHoursBefore,
            recurrence: Recurrence::None,
            notes: String::new(),
        })
        .expect("add release_cut event");

    let tomorrow = db
        .add_event(&EventDraft {
            title: "Post-Launch Retro".to_string(),
            date: "2026-06-16".to_string(),
            time_hm: Some("15:00".to_string()),
            color: EventColor::Cobalt,
            reminder: Reminder::AtTimeOfEvent,
            recurrence: Recurrence::None,
            notes: String::new(),
        })
        .expect("add tomorrow event");

    // 1. 'At time of event' does NOT fire 1 minute early, and DOES fire at exact event time.
    let launch_trigger =
        reminder_trigger_time(&launch, date).expect("AtTimeOfEvent must produce a trigger");
    assert_eq!(launch_trigger, local_dt(2026, 6, 15, 14, 0, 0));

    assert!(
        evaluate_due_reminders(
            std::slice::from_ref(&launch),
            launch_trigger - Duration::minutes(1),
        )
        .is_empty(),
        "AtTimeOfEvent must not fire before the event time"
    );

    let due_at_event = evaluate_due_reminders(std::slice::from_ref(&launch), launch_trigger);
    assert_eq!(due_at_event.len(), 1);
    assert_eq!(due_at_event[0].event_id, launch.id);
    assert_eq!(due_at_event[0].title, "Launch Keynote is here!");
    assert_eq!(due_at_event[0].subtitle, "Happening now");

    // 2. Sleep catch-up fires inside the 12h grace window and stops once past 12h.
    let cut_trigger =
        reminder_trigger_time(&release_cut, date).expect("TwoHoursBefore must produce a trigger");
    assert_eq!(cut_trigger, local_dt(2026, 6, 15, 10, 0, 0));

    let wake_6h_late = cut_trigger + Duration::hours(6);
    let catchup_due = evaluate_due_reminders(std::slice::from_ref(&release_cut), wake_6h_late);
    assert_eq!(catchup_due.len(), 1);
    assert_eq!(catchup_due[0].event_id, release_cut.id);
    assert_eq!(catchup_due[0].title, "Release Cut");

    let at_grace_boundary = cut_trigger + Duration::hours(REMINDER_GRACE_HOURS);
    assert_eq!(
        evaluate_due_reminders(std::slice::from_ref(&release_cut), at_grace_boundary).len(),
        1,
        "reminder must still catch up at exact 12h grace boundary"
    );

    let past_grace = cut_trigger + Duration::hours(REMINDER_GRACE_HOURS) + Duration::minutes(1);
    assert!(
        evaluate_due_reminders(std::slice::from_ref(&release_cut), past_grace).is_empty(),
        "reminder older than 12h grace window must not fire"
    );

    // 3. Persisting notified = true prevents duplicate fires.
    db.mark_notified(launch.id, true)
        .expect("mark launch notified");
    let launch_notified = db
        .get_event(launch.id)
        .expect("reload launch")
        .expect("launch exists");
    assert!(launch_notified.notified);
    assert!(
        evaluate_due_reminders(std::slice::from_ref(&launch_notified), launch_trigger).is_empty(),
        "notified = true must prevent duplicate fire at trigger time"
    );
    assert!(
        evaluate_due_reminders(
            std::slice::from_ref(&launch_notified),
            launch_trigger + Duration::minutes(30),
        )
        .is_empty(),
        "notified = true must prevent duplicate fire inside grace window"
    );

    // 4. next_wake_unix_ms picks the earliest of next pending reminder or local midnight.
    let morning = local_dt(2026, 6, 15, 9, 0, 0);
    let midnight_ms = next_local_midnight(morning).timestamp_millis();

    // No pending reminders -> wakes at local midnight.
    assert_eq!(next_wake_unix_ms(&[], morning), midnight_ms);

    // With 10:00 (release_cut), 14:00 (launch), and tomorrow 15:00 -> picks 10:00 (earliest).
    let all_three = [release_cut.clone(), launch.clone(), tomorrow.clone()];
    assert_eq!(
        next_wake_unix_ms(&all_three, morning),
        cut_trigger.timestamp_millis()
    );
    assert!(cut_trigger.timestamp_millis() < midnight_ms);

    // Once release_cut is notified, picks launch at 14:00 (still before midnight).
    let mut cut_notified = release_cut;
    cut_notified.notified = true;
    assert_eq!(
        next_wake_unix_ms(
            &[cut_notified.clone(), launch.clone(), tomorrow.clone()],
            morning,
        ),
        launch_trigger.timestamp_millis()
    );

    // Once both today reminders are notified, tomorrow's 15:00 reminder is after tonight's
    // midnight, so next_wake_unix_ms targets local midnight for countdown rollover.
    assert_eq!(
        next_wake_unix_ms(&[cut_notified, launch_notified, tomorrow], morning),
        midnight_ms
    );
}
