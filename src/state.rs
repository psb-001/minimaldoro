//! Shared live application state, modal state machines, event/widget mutations,
//! settings synchronization, and zero-CPU timer/scheduler orchestration.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::{NaiveDate, Utc};
use rune::{
    AppHandle, ColorScheme, PopupMenuRequest, TextEdit, Tray, Tx, WakeKey, WindowHandle,
    WindowPlacement,
};

use crate::backend::db::Database;
use crate::backend::platform;
use crate::backend::scheduler::{
    evaluate_due_reminders, events_needing_recurrence_roll, next_wake_unix_ms,
};
use crate::domain::date::{
    add_days_iso, calendar_days_between, effective_date, now_local, today_local,
};
use crate::domain::validation::{
    cascade_widget_position, clamp_widget_bounds, clamp_widget_size, validate_event_draft,
};
use crate::domain::{
    AppSettings, DEFAULT_WIDGET_HEIGHT, DEFAULT_WIDGET_WIDTH, DeletedEventSnapshot, Event,
    EventColor, EventDraft, EventFilter, Recurrence, Reminder, SortOrder, ThemeMode, WidgetLayer,
    WidgetRecord, WidgetStyle,
};

/// Wall-clock scheduler wake for midnight rollover and due reminder notifications.
pub const SCHEDULER_WAKE: WakeKey = WakeKey::new(1);

/// Monotonic wake for toast auto-dismissal.
pub const TOAST_WAKE: WakeKey = WakeKey::new(2);

/// Monotonic debounce wake for flushing widget drag/resize placements to SQLite.
pub const PLACEMENT_DEBOUNCE_WAKE: WakeKey = WakeKey::new(3);

/// Stable window key for the primary Minimaldoro window.
pub const MAIN_WINDOW_KEY: &str = "main";

const TOAST_DURATION_SECS: f64 = 4.5;
const PLACEMENT_DEBOUNCE_SECS: f64 = 0.35;
const MAX_UNDO_STACK: usize = 20;
const MIN_WIDGET_OPACITY: f32 = 0.55;
const MAX_WIDGET_OPACITY: f32 = 1.0;

/// Formats the stable Rune window key for a pinned desktop widget.
pub fn widget_window_key(event_id: i64) -> String {
    format!("widget-{event_id}")
}

/// Parses an event ID back out of a pinned widget window key.
pub fn parse_widget_window_key(key: &str) -> Option<i64> {
    key.strip_prefix("widget-")?.parse::<i64>().ok()
}

/// Active tab inside the About & Legal modal (and inline legal preview in First Run).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AboutTab {
    About,
    Privacy,
    Terms,
}

/// Form state for the mandatory first-run legal consent modal.
#[derive(Debug, Clone, Default)]
pub struct FirstRunForm {
    pub terms_checked: bool,
    pub privacy_checked: bool,
    pub active_doc: Option<AboutTab>,
    pub error: Option<String>,
}

/// Editable form state for creating or editing a countdown event.
#[derive(Debug, Clone)]
pub struct EventFormState {
    pub editing_id: Option<i64>,
    pub title: TextEdit,
    pub date: TextEdit,
    pub time_hm: TextEdit,
    pub notes: TextEdit,
    pub color: EventColor,
    pub reminder: Reminder,
    pub recurrence: Recurrence,
    pub error: Option<String>,
}

impl EventFormState {
    /// Initializes a blank creation form defaulting to 7 days from `today`.
    pub fn new_create(today: NaiveDate, default_reminder: Reminder) -> Self {
        Self {
            editing_id: None,
            title: TextEdit::new(""),
            date: TextEdit::new(add_days_iso(today, 7)),
            time_hm: TextEdit::new(""),
            notes: TextEdit::new(""),
            color: EventColor::default(),
            reminder: default_reminder,
            recurrence: Recurrence::None,
            error: None,
        }
    }

    /// Initializes an editing form populated from an existing [`Event`].
    pub fn new_edit(event: &Event) -> Self {
        Self {
            editing_id: Some(event.id),
            title: TextEdit::new(&event.title),
            date: TextEdit::new(&event.date),
            time_hm: TextEdit::new(event.time_hm.as_deref().unwrap_or("")),
            notes: TextEdit::new(&event.notes),
            color: event.color,
            reminder: event.reminder,
            recurrence: event.recurrence,
            error: None,
        }
    }

    /// Converts the current form inputs into an unvalidated [`EventDraft`].
    pub fn to_draft(&self) -> EventDraft {
        let trimmed_time = self.time_hm.text.trim();
        EventDraft {
            title: self.title.text.clone(),
            date: self.date.text.clone(),
            time_hm: if trimmed_time.is_empty() {
                None
            } else {
                Some(trimmed_time.to_string())
            },
            color: self.color,
            reminder: self.reminder,
            recurrence: self.recurrence,
            notes: self.notes.text.clone(),
        }
    }
}

/// Active modal dialog presented over the main window.
#[derive(Debug, Clone, Default)]
pub enum ActiveModal {
    #[default]
    None,
    FirstRun(FirstRunForm),
    EventForm(Box<EventFormState>),
    Settings,
    About(AboutTab),
    ConfirmDelete {
        event_id: i64,
        title: String,
    },
}

/// Ephemeral toast notification banner state.
#[derive(Debug, Clone)]
pub struct ToastState {
    pub message: String,
    pub is_error: bool,
    pub can_undo: bool,
    pub expires_at: f64,
}

/// Aggregate event counts per sidebar/tab filter bucket.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FilterCounts {
    pub all: usize,
    pub upcoming: usize,
    pub past: usize,
    pub celebrated: usize,
}

/// Shared application state accessed by the main window, all pinned desktop widget
/// windows, system tray callbacks, deep-link handlers, and headless tests.
pub struct AppState {
    pub db: Option<Database>,
    pub events: Vec<Event>,
    pub widgets: HashMap<i64, WidgetRecord>,
    pub settings: AppSettings,
    pub widget_windows: HashMap<i64, WindowHandle>,
    pub main_window: Option<WindowHandle>,
    pub app_handle: Option<AppHandle<AppState>>,
    pub tray_slot: Arc<Mutex<Option<Tray>>>,
    pub tray_host_available: bool,
    pub headless: bool,
    pub today: NaiveDate,
    pub active_filter: EventFilter,
    pub search_edit: TextEdit,
    pub highlighted_event_id: Option<i64>,
    pub modal: ActiveModal,
    pub toast: Option<ToastState>,
    pub undo_stack: Vec<DeletedEventSnapshot>,
    pub pending_popup_menu: Option<PopupMenuRequest>,
    pub pending_widget_placements: HashMap<i64, (i32, i32, f32, f32, Option<String>)>,
    pub main_placement: Option<WindowPlacement>,
    pub widget_preview_event_id: Option<i64>,
    placement_flush_at: Option<f64>,
    next_scheduler_wake_ms: Option<i64>,
}

impl AppState {
    /// Creates live application state hydrated from a persisted SQLite [`Database`].
    ///
    /// Opens the mandatory [`ActiveModal::FirstRun`] modal if legal consent has not yet
    /// been recorded in `settings`.
    pub fn new_live(db: Database, tray_slot: Arc<Mutex<Option<Tray>>>) -> Self {
        let events = db.list_events().unwrap_or_default();
        let widgets = db
            .list_widgets()
            .unwrap_or_default()
            .into_iter()
            .map(|widget| (widget.event_id, widget))
            .collect();
        let settings = db.load_settings().unwrap_or_default();
        let modal = if settings.first_run_complete() {
            ActiveModal::None
        } else {
            ActiveModal::FirstRun(FirstRunForm::default())
        };

        Self {
            db: Some(db),
            events,
            widgets,
            settings,
            widget_windows: HashMap::new(),
            main_window: None,
            app_handle: None,
            tray_slot,
            tray_host_available: true,
            headless: false,
            today: today_local(),
            active_filter: EventFilter::All,
            search_edit: TextEdit::default(),
            highlighted_event_id: None,
            modal,
            toast: None,
            undo_stack: Vec::new(),
            pending_popup_menu: None,
            pending_widget_placements: HashMap::new(),
            main_placement: None,
            widget_preview_event_id: None,
            placement_flush_at: None,
            next_scheduler_wake_ms: None,
        }
    }

    /// Creates deterministic headless state backed by an in-memory SQLite database
    /// with onboarding consent already accepted.
    pub fn new_headless() -> Self {
        let mut settings = AppSettings {
            terms_accepted: true,
            privacy_accepted: true,
            ..AppSettings::default()
        };

        let db = match Database::open_in_memory() {
            Ok(mut db) => {
                let _ = db.save_settings(&settings);
                if let Ok(loaded) = db.load_settings() {
                    settings = loaded;
                }
                Some(db)
            }
            Err(_) => None,
        };

        Self {
            db,
            events: Vec::new(),
            widgets: HashMap::new(),
            settings,
            widget_windows: HashMap::new(),
            main_window: None,
            app_handle: None,
            tray_slot: Arc::new(Mutex::new(None)),
            tray_host_available: false,
            headless: true,
            today: today_local(),
            active_filter: EventFilter::All,
            search_edit: TextEdit::default(),
            highlighted_event_id: None,
            modal: ActiveModal::None,
            toast: None,
            undo_stack: Vec::new(),
            pending_popup_menu: None,
            pending_widget_placements: HashMap::new(),
            main_placement: None,
            widget_preview_event_id: None,
            placement_flush_at: None,
            next_scheduler_wake_ms: None,
        }
    }

    /// Resolves whether the UI should render in dark mode given the OS appearance.
    pub fn is_dark(&self, system_dark: bool) -> bool {
        match self.settings.theme {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => system_dark,
        }
    }

    /// Converts the active [`ThemeMode`] into Rune's native [`ColorScheme`].
    pub fn color_scheme(&self) -> ColorScheme {
        match self.settings.theme {
            ThemeMode::System => ColorScheme::System,
            ThemeMode::Light => ColorScheme::Light,
            ThemeMode::Dark => ColorScheme::Dark,
        }
    }

    /// Looks up an event by ID.
    pub fn event_by_id(&self, event_id: i64) -> Option<&Event> {
        self.events.iter().find(|event| event.id == event_id)
    }

    /// Looks up a pinned widget record by event ID.
    pub fn widget_for(&self, event_id: i64) -> Option<&WidgetRecord> {
        self.widgets.get(&event_id)
    }

    /// Computes event counts for the `All`, `Upcoming`, `Past`, and `Celebrated` tabs.
    pub fn filter_counts(&self) -> FilterCounts {
        let mut counts = FilterCounts {
            all: self.events.len(),
            upcoming: 0,
            past: 0,
            celebrated: 0,
        };

        for event in &self.events {
            if event.celebrated {
                counts.celebrated += 1;
            } else if event_days_from_today(event, self.today) >= 0 {
                counts.upcoming += 1;
            } else {
                counts.past += 1;
            }
        }

        counts
    }

    /// Returns events matching `active_filter` and `search_edit`, ordered by `settings.sort_order`.
    pub fn visible_events(&self) -> Vec<&Event> {
        let query = self.search_edit.text.trim().to_lowercase();
        let today = self.today;

        let mut filtered: Vec<&Event> = self
            .events
            .iter()
            .filter(|event| {
                let matches_filter = match self.active_filter {
                    EventFilter::All => true,
                    EventFilter::Upcoming => {
                        !event.celebrated && event_days_from_today(event, today) >= 0
                    }
                    EventFilter::Past => {
                        !event.celebrated && event_days_from_today(event, today) < 0
                    }
                    EventFilter::Celebrated => event.celebrated,
                };
                if !matches_filter {
                    return false;
                }

                if query.is_empty() {
                    return true;
                }

                event.title.to_lowercase().contains(&query)
                    || event.notes.to_lowercase().contains(&query)
                    || event.date.to_lowercase().contains(&query)
                    || effective_date(event, today)
                        .is_some_and(|d| d.format("%Y-%m-%d").to_string().contains(&query))
            })
            .collect();

        match self.settings.sort_order {
            SortOrder::Soonest => {
                fn soonest_key(ev: &Event, today: NaiveDate) -> (u8, i64, &str, String, i64) {
                    let days = event_days_from_today(ev, today);
                    let (bucket, primary_order) = if ev.celebrated {
                        (2u8, days.saturating_neg())
                    } else if days >= 0 {
                        (0u8, days)
                    } else {
                        (1u8, days.saturating_neg())
                    };
                    let time_key = ev.time_hm.as_deref().unwrap_or("");
                    (
                        bucket,
                        primary_order,
                        time_key,
                        ev.title.to_lowercase(),
                        ev.id,
                    )
                }
                filtered.sort_by(|a, b| soonest_key(a, today).cmp(&soonest_key(b, today)));
            }
            SortOrder::Latest => {
                fn latest_key(
                    ev: &Event,
                    today: NaiveDate,
                ) -> (bool, Reverse<i64>, Reverse<&str>, String, i64) {
                    let days = event_days_from_today(ev, today);
                    let time_key = ev.time_hm.as_deref().unwrap_or("");
                    (
                        ev.celebrated,
                        Reverse(days),
                        Reverse(time_key),
                        ev.title.to_lowercase(),
                        ev.id,
                    )
                }
                filtered.sort_by(|a, b| latest_key(a, today).cmp(&latest_key(b, today)));
            }
            SortOrder::TitleAsc => {
                filtered.sort_by(|a, b| {
                    let key = |ev: &Event| {
                        (
                            ev.title.to_lowercase(),
                            event_days_from_today(ev, today),
                            ev.id,
                        )
                    };
                    key(a).cmp(&key(b))
                });
            }
            SortOrder::RecentlyAdded => {
                filtered.sort_by(|a, b| {
                    (Reverse(a.created_at.as_str()), Reverse(a.id))
                        .cmp(&(Reverse(b.created_at.as_str()), Reverse(b.id)))
                });
            }
        }

        filtered
    }

    /// Returns the nearest non-celebrated event happening today or in the future.
    pub fn next_upcoming_event(&self) -> Option<&Event> {
        let mut best: Option<(i64, &str, i64, &Event)> = None;

        for event in &self.events {
            if event.celebrated {
                continue;
            }
            let Some(target) = effective_date(event, self.today) else {
                continue;
            };
            let days = calendar_days_between(self.today, target);
            if days < 0 {
                continue;
            }

            let time_key = event.time_hm.as_deref().unwrap_or("");
            let candidate = (days, time_key, event.id);
            let is_better = match best {
                None => true,
                Some((best_days, best_time, best_id, _)) => {
                    candidate < (best_days, best_time, best_id)
                }
            };
            if is_better {
                best = Some((days, time_key, event.id, event));
            }
        }

        best.map(|(_, _, _, event)| event)
    }

    /// Returns whether `event_id` currently has a pinned desktop widget.
    pub fn is_pinned(&self, event_id: i64) -> bool {
        self.widgets.contains_key(&event_id)
    }

    /// Shows a toast banner and arms `TOAST_WAKE` to auto-dismiss after 4.5 seconds.
    pub fn show_toast(
        &mut self,
        msg: impl Into<String>,
        is_error: bool,
        can_undo: bool,
        tx: &mut Tx,
    ) {
        let expires_at = tx.clock() + TOAST_DURATION_SECS;
        self.toast = Some(ToastState {
            message: msg.into(),
            is_error,
            can_undo,
            expires_at,
        });
        tx.wake_at_key(TOAST_WAKE, expires_at);
    }

    /// Dismisses any active toast banner and cancels its timer wake.
    pub fn dismiss_toast(&mut self, tx: &mut Tx) {
        self.toast = None;
        tx.cancel_wake(TOAST_WAKE);
    }

    /// Opens the event creation modal.
    pub fn open_new_event_modal(&mut self) {
        self.modal = ActiveModal::EventForm(Box::new(EventFormState::new_create(
            self.today,
            self.settings.default_reminder,
        )));
    }

    /// Opens the event editing modal pre-populated with `event_id`.
    pub fn open_edit_event_modal(&mut self, event_id: i64) {
        if let Some(event) = self.event_by_id(event_id).cloned() {
            self.modal = ActiveModal::EventForm(Box::new(EventFormState::new_edit(&event)));
        }
    }

    /// Opens the Settings modal.
    pub fn open_settings_modal(&mut self) {
        self.modal = ActiveModal::Settings;
    }

    /// Opens the About & Legal modal focused on `tab`.
    pub fn open_about_modal(&mut self, tab: AboutTab) {
        self.modal = ActiveModal::About(tab);
    }

    /// Opens the deletion confirmation modal for `event_id`.
    pub fn open_delete_confirm(&mut self, event_id: i64) {
        if let Some(event) = self.event_by_id(event_id) {
            self.modal = ActiveModal::ConfirmDelete {
                event_id,
                title: event.title.clone(),
            };
        }
    }

    /// Closes the active modal unless mandatory first-run consent is still incomplete.
    pub fn close_modal(&mut self) {
        if matches!(self.modal, ActiveModal::FirstRun(_)) && !self.settings.first_run_complete() {
            return;
        }
        self.modal = ActiveModal::None;
    }

    /// Validates first-run legal consent, persists settings, syncs OS login-item
    /// registration if auto-start is enabled, closes onboarding, and starts scheduling.
    pub fn submit_first_run(&mut self, tx: &mut Tx) {
        let ActiveModal::FirstRun(form) = &mut self.modal else {
            return;
        };

        if !form.terms_checked || !form.privacy_checked {
            form.error = Some(
                "Please accept both the Terms & Conditions and Privacy Policy to continue."
                    .to_string(),
            );
            return;
        }
        form.error = None;

        self.settings.terms_accepted = true;
        self.settings.privacy_accepted = true;

        if let Err(err) = self.persist_settings() {
            self.settings.terms_accepted = false;
            self.settings.privacy_accepted = false;
            if let ActiveModal::FirstRun(form) = &mut self.modal {
                form.error = Some(format!("Could not save acceptance: {err}"));
            }
            return;
        }

        if !self.headless && self.settings.auto_start {
            platform::sync_login_item_async(true);
        }

        self.modal = ActiveModal::None;
        let _ = self.run_scheduler_pass(tx);
    }

    /// Validates and persists the active event form.
    ///
    /// Keeps the modal open with an inline error (preserving all typed edits) on any
    /// validation or database error.
    pub fn submit_event_form(&mut self, tx: &mut Tx) {
        let (editing_id, draft) = match &self.modal {
            ActiveModal::EventForm(form) => (form.editing_id, form.to_draft()),
            _ => return,
        };

        let allow_past = editing_id.is_some() || draft.recurrence != Recurrence::None;
        let validated = match validate_event_draft(&draft, allow_past, self.today) {
            Ok(valid) => valid,
            Err(err) => {
                if let ActiveModal::EventForm(form) = &mut self.modal {
                    form.error = Some(err);
                }
                return;
            }
        };

        if let Some(id) = editing_id {
            let updated = match self.db.as_mut() {
                Some(db) => match db.update_event(id, &validated) {
                    Ok(ev) => ev,
                    Err(err) => {
                        if let ActiveModal::EventForm(form) = &mut self.modal {
                            form.error = Some(format!("Failed to save event: {err}"));
                        }
                        return;
                    }
                },
                None => {
                    let Some(existing) = self.event_by_id(id).cloned() else {
                        if let ActiveModal::EventForm(form) = &mut self.modal {
                            form.error = Some("Event no longer exists.".to_string());
                        }
                        return;
                    };
                    let schedule_changed = existing.date != validated.date
                        || existing.time_hm != validated.time_hm
                        || existing.reminder != validated.reminder
                        || existing.recurrence != validated.recurrence;
                    Event {
                        title: validated.title,
                        date: validated.date,
                        time_hm: validated.time_hm,
                        color: validated.color,
                        reminder: validated.reminder,
                        recurrence: validated.recurrence,
                        notes: validated.notes,
                        notified: if schedule_changed {
                            false
                        } else {
                            existing.notified
                        },
                        ..existing
                    }
                }
            };

            let updated_id = updated.id;
            if let Some(slot) = self.events.iter_mut().find(|ev| ev.id == updated_id) {
                *slot = updated;
            } else {
                self.events.push(updated);
            }
            self.highlighted_event_id = Some(updated_id);
            self.modal = ActiveModal::None;
            self.reschedule_and_sync(tx);
            self.show_toast("Event updated", false, false, tx);
        } else {
            let created = match self.db.as_mut() {
                Some(db) => match db.add_event(&validated) {
                    Ok(ev) => ev,
                    Err(err) => {
                        if let ActiveModal::EventForm(form) = &mut self.modal {
                            form.error = Some(format!("Failed to add event: {err}"));
                        }
                        return;
                    }
                },
                None => {
                    let next_id = self.events.iter().map(|ev| ev.id).max().unwrap_or(0) + 1;
                    let now_iso = Utc::now().to_rfc3339();
                    Event {
                        id: next_id,
                        title: validated.title,
                        date: validated.date,
                        time_hm: validated.time_hm,
                        color: validated.color,
                        reminder: validated.reminder,
                        recurrence: validated.recurrence,
                        notes: validated.notes,
                        celebrated: false,
                        notified: false,
                        created_at: now_iso.clone(),
                        updated_at: now_iso,
                    }
                }
            };

            let created_id = created.id;
            self.events.push(created);
            self.highlighted_event_id = Some(created_id);
            self.modal = ActiveModal::None;
            self.reschedule_and_sync(tx);
            self.show_toast("Event added", false, false, tx);
        }
    }

    /// Confirms deletion from [`ActiveModal::ConfirmDelete`].
    pub fn confirm_delete_event(&mut self, tx: &mut Tx) {
        let ActiveModal::ConfirmDelete { event_id, .. } = self.modal else {
            return;
        };
        self.delete_event_by_id(event_id, tx);
    }

    /// Deletes an event and any associated pinned widget, pushing a snapshot to `undo_stack`.
    pub fn delete_event_by_id(&mut self, event_id: i64, tx: &mut Tx) {
        self.pending_widget_placements.remove(&event_id);

        let snapshot = match self.db.as_mut() {
            Some(db) => match db.delete_event(event_id) {
                Ok(Some(snap)) => snap,
                Ok(None) => return,
                Err(err) => {
                    self.show_toast(format!("Failed to delete event: {err}"), true, false, tx);
                    return;
                }
            },
            None => {
                let Some(event) = self.event_by_id(event_id).cloned() else {
                    return;
                };
                DeletedEventSnapshot {
                    event,
                    widget: self.widgets.get(&event_id).cloned(),
                }
            }
        };

        let title = snapshot.event.title.clone();

        if !self.headless {
            platform::close_widget_window(self, event_id);
        } else {
            self.widget_windows.remove(&event_id);
        }

        self.events.retain(|ev| ev.id != event_id);
        self.widgets.remove(&event_id);
        if self.highlighted_event_id == Some(event_id) {
            self.highlighted_event_id = None;
        }
        if self.widget_preview_event_id == Some(event_id) {
            self.widget_preview_event_id = None;
        }
        if matches!(
            self.modal,
            ActiveModal::ConfirmDelete { event_id: id, .. } if id == event_id
        ) {
            self.modal = ActiveModal::None;
        }

        self.undo_stack.push(snapshot);
        if self.undo_stack.len() > MAX_UNDO_STACK {
            self.undo_stack.remove(0);
        }

        self.reschedule_and_sync(tx);
        self.show_toast(format!("Deleted \"{title}\""), false, true, tx);
    }

    /// Restores the most recently deleted event and re-pins its desktop widget if it had one.
    pub fn undo_last_delete(&mut self, tx: &mut Tx) {
        let Some(snapshot) = self.undo_stack.pop() else {
            return;
        };

        let restored_event = match self.db.as_mut() {
            Some(db) => match db.restore_event(&snapshot) {
                Ok(ev) => ev,
                Err(err) => {
                    self.undo_stack.push(snapshot);
                    self.show_toast(format!("Failed to restore event: {err}"), true, false, tx);
                    return;
                }
            },
            None => snapshot.event.clone(),
        };

        let restored_id = restored_event.id;
        let restored_title = restored_event.title.clone();

        self.events.retain(|ev| ev.id != restored_id);
        self.events.push(restored_event);
        self.highlighted_event_id = Some(restored_id);

        if let Some(mut widget) = snapshot.widget {
            widget.event_id = restored_id;
            let loaded_widget = self
                .db
                .as_ref()
                .and_then(|db| db.get_widget(restored_id).ok().flatten())
                .unwrap_or(widget);
            self.widgets.insert(restored_id, loaded_widget);
            if !self.headless {
                platform::open_widget_window(self, restored_id);
            }
        }

        self.reschedule_and_sync(tx);
        self.show_toast(format!("Restored \"{restored_title}\""), false, false, tx);
    }

    /// Toggles an event's celebrated state (supporting both celebrate and un-celebrate).
    pub fn toggle_celebrated(&mut self, event_id: i64, tx: &mut Tx) {
        let Some(current) = self.event_by_id(event_id).cloned() else {
            return;
        };
        let next = !current.celebrated;

        let updated = match self.db.as_mut() {
            Some(db) => match db.set_celebrated(event_id, next) {
                Ok(ev) => ev,
                Err(err) => {
                    self.show_toast(
                        format!("Failed to update event status: {err}"),
                        true,
                        false,
                        tx,
                    );
                    return;
                }
            },
            None => Event {
                celebrated: next,
                ..current
            },
        };

        let title = updated.title.clone();
        if let Some(slot) = self.events.iter_mut().find(|ev| ev.id == event_id) {
            *slot = updated;
        }

        self.reschedule_and_sync(tx);
        let msg = if next {
            format!("Celebrated \"{title}\"")
        } else {
            format!("Moved \"{title}\" back to active")
        };
        self.show_toast(msg, false, false, tx);
    }

    /// Duplicates an existing event and highlights the newly created copy.
    pub fn duplicate_event(&mut self, event_id: i64, tx: &mut Tx) {
        let duplicated = match self.db.as_mut() {
            Some(db) => match db.duplicate_event(event_id) {
                Ok(ev) => ev,
                Err(err) => {
                    self.show_toast(format!("Failed to duplicate event: {err}"), true, false, tx);
                    return;
                }
            },
            None => {
                let Some(orig) = self.event_by_id(event_id).cloned() else {
                    return;
                };
                let next_id = self.events.iter().map(|ev| ev.id).max().unwrap_or(0) + 1;
                let now_iso = Utc::now().to_rfc3339();
                Event {
                    id: next_id,
                    title: format!("{} (Copy)", orig.title),
                    celebrated: false,
                    notified: false,
                    created_at: now_iso.clone(),
                    updated_at: now_iso,
                    ..orig
                }
            }
        };

        let dup_id = duplicated.id;
        let dup_title = duplicated.title.clone();
        self.events.push(duplicated);
        self.highlighted_event_id = Some(dup_id);

        self.reschedule_and_sync(tx);
        self.show_toast(format!("Duplicated \"{dup_title}\""), false, false, tx);
    }

    /// Pins or unpins an event's native desktop widget.
    pub fn toggle_pin_widget(&mut self, event_id: i64, tx: &mut Tx) {
        if self.is_pinned(event_id) {
            self.unpin_widget(event_id, tx);
        } else {
            self.pin_widget(event_id, tx);
        }
    }

    /// Pins an event to the desktop as a native widget window.
    ///
    /// Guards against duplicate pins so existing saved bounds are never overwritten.
    pub fn pin_widget(&mut self, event_id: i64, tx: &mut Tx) {
        let Some(event) = self.event_by_id(event_id).cloned() else {
            return;
        };

        if self.widgets.contains_key(&event_id) {
            if !self.headless && !self.widget_windows.contains_key(&event_id) {
                platform::open_widget_window(self, event_id);
            }
            return;
        }

        let displays = if self.headless {
            Vec::new()
        } else {
            platform::collect_display_rects()
        };

        let (anchor_x, anchor_y) = displays
            .first()
            .map(|primary| {
                let x =
                    primary.x + (primary.width - DEFAULT_WIDGET_WIDTH.ceil() as i32 - 36).max(24);
                let y = primary.y + 48;
                (x, y)
            })
            .unwrap_or((120, 80));

        let existing_positions: Vec<(i32, i32)> =
            self.widgets.values().map(|w| (w.x, w.y)).collect();
        let (raw_x, raw_y) = cascade_widget_position(
            &existing_positions,
            anchor_x,
            anchor_y,
            DEFAULT_WIDGET_WIDTH,
            DEFAULT_WIDGET_HEIGHT,
            &displays,
        );
        let (x, y, width, height) = clamp_widget_bounds(
            raw_x,
            raw_y,
            DEFAULT_WIDGET_WIDTH,
            DEFAULT_WIDGET_HEIGHT,
            &displays,
        );

        let record = WidgetRecord {
            event_id,
            x,
            y,
            width,
            height,
            layer: self.settings.default_widget_layer,
            style: self.settings.default_widget_style,
            opacity: self
                .settings
                .widget_opacity
                .clamp(MIN_WIDGET_OPACITY, MAX_WIDGET_OPACITY),
            placement_json: None,
        };

        if let Some(db) = self.db.as_mut()
            && let Err(err) = db.upsert_widget(&record)
        {
            self.show_toast(format!("Failed to pin widget: {err}"), true, false, tx);
            return;
        }

        self.widgets.insert(event_id, record);
        if !self.headless {
            platform::open_widget_window(self, event_id);
        }

        self.show_toast(
            format!("Pinned \"{}\" to desktop", event.title),
            false,
            false,
            tx,
        );
    }

    /// Unpins and closes a desktop widget window and deletes its persisted widget row.
    pub fn unpin_widget(&mut self, event_id: i64, tx: &mut Tx) {
        self.pending_widget_placements.remove(&event_id);

        if !self.headless {
            platform::close_widget_window(self, event_id);
        } else {
            self.widget_windows.remove(&event_id);
        }

        let removed = self.widgets.remove(&event_id);
        if let Some(db) = self.db.as_mut()
            && let Err(err) = db.remove_widget(event_id)
        {
            if let Some(record) = removed {
                self.widgets.insert(event_id, record);
            }
            self.show_toast(format!("Failed to unpin widget: {err}"), true, false, tx);
            return;
        }

        self.show_toast("Unpinned widget", false, false, tx);
    }

    /// Cycles a pinned widget's OS window layering mode (`Floating -> Normal -> Desktop`).
    pub fn cycle_widget_layer(&mut self, event_id: i64, tx: &mut Tx) {
        if let Some(next_layer) = self.widgets.get(&event_id).map(|w| w.layer.cycle()) {
            self.set_widget_layer(event_id, next_layer, tx);
        }
    }

    /// Persists a new [`WidgetLayer`] for `event_id` and reopens the widget with the new OS z-order.
    pub fn set_widget_layer(&mut self, event_id: i64, layer: WidgetLayer, tx: &mut Tx) {
        self.flush_widget_placement(event_id);

        let Some(mut updated) = self.widgets.get(&event_id).cloned() else {
            return;
        };
        if updated.layer == layer {
            return;
        }
        updated.layer = layer;

        if let Some(db) = self.db.as_mut()
            && let Err(err) = db.upsert_widget(&updated)
        {
            self.show_toast(
                format!("Failed to update widget layer: {err}"),
                true,
                false,
                tx,
            );
            return;
        }

        self.widgets.insert(event_id, updated);
        if !self.headless {
            platform::reopen_widget_window(self, event_id);
        }
        self.show_toast(format!("Widget layer: {}", layer.label()), false, false, tx);
    }

    /// Cycles a pinned widget's visual style (`Solid -> Glass -> Minimal`).
    pub fn cycle_widget_style(&mut self, event_id: i64, tx: &mut Tx) {
        if let Some(next_style) = self.widgets.get(&event_id).map(|w| w.style.cycle()) {
            self.set_widget_style(event_id, next_style, tx);
        }
    }

    /// Persists a new [`WidgetStyle`] for `event_id` and updates its native backdrop/style.
    pub fn set_widget_style(&mut self, event_id: i64, style: WidgetStyle, tx: &mut Tx) {
        self.flush_widget_placement(event_id);

        let Some(mut updated) = self.widgets.get(&event_id).cloned() else {
            return;
        };
        let old_style = updated.style;
        if old_style == style {
            return;
        }
        updated.style = style;

        if let Some(db) = self.db.as_mut()
            && let Err(err) = db.upsert_widget(&updated)
        {
            self.show_toast(
                format!("Failed to update widget style: {err}"),
                true,
                false,
                tx,
            );
            return;
        }

        self.widgets.insert(event_id, updated);
        if !self.headless {
            // Toggling frosted glass changes OS window backdrop attributes, which are applied on open.
            let backdrop_changed =
                (old_style == WidgetStyle::Glass) != (style == WidgetStyle::Glass);
            if backdrop_changed {
                platform::reopen_widget_window(self, event_id);
            }
        }
        self.show_toast(format!("Widget style: {}", style.label()), false, false, tx);
    }

    /// Records a widget's latest OS placement in memory immediately and schedules a
    /// 350ms debounced SQLite flush to prevent write storms during window dragging/resizing.
    pub fn queue_widget_placement(
        &mut self,
        event_id: i64,
        placement: WindowPlacement,
        tx: &mut Tx,
    ) {
        let Some(widget) = self.widgets.get_mut(&event_id) else {
            return;
        };

        let (x, y) = placement.position;
        let scale = if placement.scale.is_finite() && placement.scale > 0.0 {
            placement.scale
        } else {
            1.0
        };
        let raw_w = (f64::from(placement.content_size.0) / scale) as f32;
        let raw_h = (f64::from(placement.content_size.1) / scale) as f32;
        let (width, height) = clamp_widget_size(raw_w, raw_h);
        let placement_json = serialize_window_placement(&placement);

        widget.x = x;
        widget.y = y;
        widget.width = width;
        widget.height = height;
        widget.placement_json = placement_json.clone();

        self.pending_widget_placements
            .insert(event_id, (x, y, width, height, placement_json));

        let flush_at = tx.clock() + PLACEMENT_DEBOUNCE_SECS;
        self.placement_flush_at = Some(flush_at);
        tx.wake_at_key(PLACEMENT_DEBOUNCE_WAKE, flush_at);
    }

    /// Flushes all debounced widget placements to SQLite.
    pub fn flush_pending_placements(&mut self) {
        self.placement_flush_at = None;
        let pending = std::mem::take(&mut self.pending_widget_placements);
        let Some(db) = self.db.as_mut() else {
            return;
        };

        for (event_id, (x, y, width, height, placement_json)) in pending {
            if self.widgets.contains_key(&event_id) {
                let _ = db.update_widget_bounds(
                    event_id,
                    x,
                    y,
                    width,
                    height,
                    placement_json.as_deref(),
                );
            }
        }
    }

    /// Updates theme preference, persists settings, and applies native color scheme.
    pub fn set_theme_mode(&mut self, mode: ThemeMode, tx: &mut Tx) {
        if self.settings.theme == mode {
            return;
        }
        self.settings.theme = mode;
        if let Err(err) = self.persist_settings() {
            self.show_toast(format!("Failed to save theme: {err}"), true, false, tx);
            return;
        }
        let scheme = self.color_scheme();
        tx.set_color_scheme(scheme);
        if let Some(app) = &self.app_handle {
            app.set_color_scheme(scheme);
        }
    }

    /// Updates launch-on-login preference, persists settings, and syncs OS login item.
    pub fn set_auto_start(&mut self, enabled: bool, tx: &mut Tx) {
        if self.settings.auto_start == enabled {
            return;
        }
        self.settings.auto_start = enabled;
        if let Err(err) = self.persist_settings() {
            self.show_toast(
                format!("Failed to save startup setting: {err}"),
                true,
                false,
                tx,
            );
            return;
        }
        if !self.headless {
            platform::sync_login_item_async(enabled);
            platform::sync_tray_and_badge(self);
        }
    }

    /// Updates the live menu bar countdown toggle, persists settings, and refreshes tray state.
    pub fn set_menubar_countdown(&mut self, enabled: bool, tx: &mut Tx) {
        if self.settings.menubar_countdown == enabled {
            return;
        }
        self.settings.menubar_countdown = enabled;
        if let Err(err) = self.persist_settings() {
            self.show_toast(
                format!("Failed to save menu bar setting: {err}"),
                true,
                false,
                tx,
            );
            return;
        }
        if !self.headless {
            platform::sync_tray_and_badge(self);
        }
    }

    /// Updates the default reminder preset used when creating new events.
    pub fn set_default_reminder(&mut self, reminder: Reminder, tx: &mut Tx) {
        if self.settings.default_reminder == reminder {
            return;
        }
        self.settings.default_reminder = reminder;
        if let Err(err) = self.persist_settings() {
            self.show_toast(
                format!("Failed to save default reminder: {err}"),
                true,
                false,
                tx,
            );
        }
    }

    /// Updates the default z-order layer used for newly pinned widgets.
    pub fn set_default_widget_layer(&mut self, layer: WidgetLayer, tx: &mut Tx) {
        if self.settings.default_widget_layer == layer {
            return;
        }
        self.settings.default_widget_layer = layer;
        if let Err(err) = self.persist_settings() {
            self.show_toast(
                format!("Failed to save default widget layer: {err}"),
                true,
                false,
                tx,
            );
        }
    }

    /// Updates the default visual style used for newly pinned widgets.
    pub fn set_default_widget_style(&mut self, style: WidgetStyle, tx: &mut Tx) {
        if self.settings.default_widget_style == style {
            return;
        }
        self.settings.default_widget_style = style;
        if let Err(err) = self.persist_settings() {
            self.show_toast(
                format!("Failed to save default widget style: {err}"),
                true,
                false,
                tx,
            );
        }
    }

    /// Updates widget opacity (`0.55..=1.0`), persists settings, and syncs live widgets.
    pub fn set_widget_opacity(&mut self, opacity: f32, tx: &mut Tx) {
        let clamped = if opacity.is_finite() {
            opacity.clamp(MIN_WIDGET_OPACITY, MAX_WIDGET_OPACITY)
        } else {
            0.95
        };
        if (self.settings.widget_opacity - clamped).abs() < 0.001 {
            return;
        }
        self.settings.widget_opacity = clamped;
        for widget in self.widgets.values_mut() {
            widget.opacity = clamped;
        }
        if let Some(db) = self.db.as_mut() {
            for widget in self.widgets.values() {
                let _ = db.upsert_widget(widget);
            }
        }
        if let Err(err) = self.persist_settings() {
            self.show_toast(
                format!("Failed to save widget opacity: {err}"),
                true,
                false,
                tx,
            );
        }
    }

    /// Updates event list sort order and persists settings.
    pub fn set_sort_order(&mut self, order: SortOrder, tx: &mut Tx) {
        if self.settings.sort_order == order {
            return;
        }
        self.settings.sort_order = order;
        if let Err(err) = self.persist_settings() {
            self.show_toast(format!("Failed to save sort order: {err}"), true, false, tx);
        }
    }

    /// Reloads events, widgets, and settings from SQLite (e.g., after a JSON backup import)
    /// and synchronizes native color scheme, tray summary, and reminder wake schedule.
    pub fn reload_from_db(&mut self, tx: &mut Tx) {
        if let Some(db) = self.db.as_ref() {
            if let Ok(events) = db.list_events() {
                self.events = events;
            }
            if let Ok(widgets) = db.list_widgets() {
                self.widgets = widgets.into_iter().map(|w| (w.event_id, w)).collect();
            }
            if let Ok(settings) = db.load_settings() {
                self.settings = settings;
            }
        }
        let scheme = self.color_scheme();
        tx.set_color_scheme(scheme);
        if let Some(app) = &self.app_handle {
            app.set_color_scheme(scheme);
        }
        self.reschedule_and_sync(tx);
    }

    /// Executes a wall-clock scheduler pass:
    /// 1. Refreshes `self.today`
    /// 2. Rolls any overdue recurring events to their next occurrence
    /// 3. Evaluates and dispatches due reminder notifications (marking them `notified = true`)
    /// 4. Arms the next wall-clock `SCHEDULER_WAKE` and syncs the tray/badge summary.
    ///
    /// Returns `true` if any visible event/date state changed.
    pub fn run_scheduler_pass(&mut self, tx: &mut Tx) -> bool {
        let now = now_local();
        let new_today = now.date_naive();
        let mut changed = new_today != self.today;
        self.today = new_today;

        let rolls = events_needing_recurrence_roll(&self.events, self.today);
        for (event_id, next_date) in rolls {
            if let Some(db) = self.db.as_mut() {
                if let Ok(updated) = db.advance_recurring_event(event_id, &next_date)
                    && let Some(slot) = self.events.iter_mut().find(|ev| ev.id == event_id)
                {
                    *slot = updated;
                    changed = true;
                }
            } else if let Some(slot) = self.events.iter_mut().find(|ev| ev.id == event_id) {
                slot.date = next_date;
                slot.notified = false;
                slot.celebrated = false;
                changed = true;
            }
        }

        let due = evaluate_due_reminders(&self.events, now);
        if !due.is_empty() {
            for notification in &due {
                if let Some(db) = self.db.as_mut() {
                    let _ = db.mark_notified(notification.event_id, true);
                }
                if let Some(ev) = self
                    .events
                    .iter_mut()
                    .find(|ev| ev.id == notification.event_id)
                    && !ev.notified
                {
                    ev.notified = true;
                    changed = true;
                }
            }
            if !self.headless {
                platform::dispatch_due_notifications(due, self.app_handle.clone());
            }
        }

        let next_ms = next_wake_unix_ms(&self.events, now);
        self.next_scheduler_wake_ms = Some(next_ms);
        if !self.headless {
            tx.wake_at_unix_key(SCHEDULER_WAKE, next_ms);
            platform::sync_tray_and_badge(self);
        }

        changed
    }

    /// Rune `AppSpec::poll` hook.
    ///
    /// Handles toast auto-dismissal, debounced widget placement persistence, and
    /// midnight/reminder scheduler wakes while strictly returning `false` at rest
    /// so idle windows draw `0` frames.
    pub fn poll(&mut self, now_secs: f64, tx: &mut Tx) -> bool {
        let mut changed = false;

        if let Some(toast) = &self.toast
            && now_secs >= toast.expires_at
        {
            self.toast = None;
            tx.cancel_wake(TOAST_WAKE);
            changed = true;
        }

        if let Some(flush_at) = self.placement_flush_at
            && now_secs >= flush_at
        {
            tx.cancel_wake(PLACEMENT_DEBOUNCE_WAKE);
            self.flush_pending_placements();
        }

        if !self.headless {
            let day_rolled = today_local() != self.today;
            let wake_due = self
                .next_scheduler_wake_ms
                .is_some_and(|due_ms| Utc::now().timestamp_millis() >= due_ms);
            if (day_rolled || wake_due) && self.run_scheduler_pass(tx) {
                changed = true;
            }
        }

        changed
    }

    /// Flushes any pending widget bounds and cleanly checkpoints/closes SQLite on quit.
    pub fn on_shutdown(&mut self) {
        self.flush_pending_placements();
        if let Some(db) = self.db.take() {
            db.checkpoint_and_close();
        }
    }

    fn persist_settings(&mut self) -> Result<(), String> {
        if let Some(db) = self.db.as_mut() {
            db.save_settings(&self.settings)?;
        }
        Ok(())
    }

    fn flush_widget_placement(&mut self, event_id: i64) {
        let Some((x, y, width, height, placement_json)) =
            self.pending_widget_placements.remove(&event_id)
        else {
            return;
        };
        if self.pending_widget_placements.is_empty() {
            self.placement_flush_at = None;
        }
        if let Some(db) = self.db.as_mut()
            && self.widgets.contains_key(&event_id)
        {
            let _ =
                db.update_widget_bounds(event_id, x, y, width, height, placement_json.as_deref());
        }
    }

    fn reschedule_and_sync(&mut self, tx: &mut Tx) {
        let next_ms = next_wake_unix_ms(&self.events, now_local());
        self.next_scheduler_wake_ms = Some(next_ms);
        if !self.headless {
            tx.wake_at_unix_key(SCHEDULER_WAKE, next_ms);
            platform::sync_tray_and_badge(self);
        }
    }
}

fn event_days_from_today(event: &Event, today: NaiveDate) -> i64 {
    effective_date(event, today)
        .map(|target| calendar_days_between(today, target))
        .unwrap_or(i64::MAX)
}

fn serialize_window_placement(placement: &WindowPlacement) -> Option<String> {
    serde_json::to_string(&serde_json::json!({
        "position": [placement.position.0, placement.position.1],
        "content_position": [placement.content_position.0, placement.content_position.1],
        "content_size": [placement.content_size.0, placement.content_size.1],
        "scale": placement.scale,
        "maximized": placement.maximized,
        "minimized": placement.minimized,
        "full_screen": placement.full_screen,
        "display": placement.display.map(|((x, y), (w, h))| (x, y, w, h)),
        "work_area": placement.work_area.map(|((x, y), (w, h))| (x, y, w, h)),
    }))
    .ok()
}
