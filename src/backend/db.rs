//! Native SQLite persistence engine, versioned transactional schema migrations,
//! and WAL-safe legacy Electron database migration for Minimaldoro.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};

use crate::domain::validation::clamp_widget_size;
use crate::domain::{
    APP_ID, AppSettings, DEFAULT_WIDGET_HEIGHT, DEFAULT_WIDGET_WIDTH, DeletedEventSnapshot, Event,
    EventColor, EventDraft, Recurrence, Reminder, SortOrder, ThemeMode, WidgetLayer, WidgetRecord,
    WidgetStyle,
};

const CURRENT_SCHEMA_VERSION: i64 = 2;
const DEFAULT_COLOR_HEX: &str = "#ffb83e";
const DEFAULT_REMINDER_STR: &str = "2 hours before";
const MIN_WIDGET_OPACITY: f32 = 0.55;
const MAX_WIDGET_OPACITY: f32 = 1.0;
const DEFAULT_WIDGET_OPACITY: f32 = 0.95;

const EVENT_SELECT_COLUMNS: &str = "id, title, date, time_hm, color, reminder, recurrence, notes, celebrated, notified, created_at, updated_at";
const WIDGET_SELECT_COLUMNS: &str =
    "event_id, x, y, width, height, layer, style, opacity, placement_json";

/// Native SQLite database handle backing Minimaldoro's events, pinned widgets, and settings.
#[derive(Debug)]
pub struct Database {
    conn: Connection,
    path: Option<PathBuf>,
}

impl Database {
    /// Opens the default per-user Minimaldoro SQLite database, automatically migrating a
    /// legacy Electron `countdown.db` (including uncheckpointed WAL frames) on first run.
    pub fn open_default() -> Result<Self, String> {
        let dirs = rune::dirs::AppDirs::new(APP_ID)
            .ok_or_else(|| "could not resolve application data directory".to_string())?;
        let target_path = dirs.data().join("countdown.db");
        if let Some(parent) = target_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                format!(
                    "failed to create database directory '{}': {e}",
                    parent.display()
                )
            })?;
        }

        maybe_migrate_legacy_electron_db(&target_path)?;
        Self::open_at(target_path)
    }

    /// Opens (or creates) a SQLite database at `path`, applies connection PRAGMAs, and
    /// runs any pending `PRAGMA user_version` schema migrations.
    pub fn open_at(path: impl Into<PathBuf>) -> Result<Self, String> {
        let path = path.into();
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| {
                format!(
                    "failed to create database directory '{}': {e}",
                    parent.display()
                )
            })?;
        }

        let mut conn = Connection::open(&path)
            .map_err(|e| format!("failed to open database '{}': {e}", path.display()))?;
        configure_connection(&conn, true)?;
        run_migrations(&mut conn)?;

        Ok(Self {
            conn,
            path: Some(path),
        })
    }

    /// Opens an ephemeral in-memory SQLite database with the full migrated schema.
    pub fn open_in_memory() -> Result<Self, String> {
        let mut conn = Connection::open_in_memory()
            .map_err(|e| format!("failed to open in-memory database: {e}"))?;
        configure_connection(&conn, false)?;
        run_migrations(&mut conn)?;

        Ok(Self { conn, path: None })
    }

    /// Returns the filesystem path of the opened database, or `None` for in-memory instances.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Returns the directory containing the database file, or `None` for in-memory instances.
    pub fn data_dir(&self) -> Option<PathBuf> {
        self.path
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
    }

    // -------------------------------------------------------------------------
    // Events CRUD
    // -------------------------------------------------------------------------

    /// Lists all events ordered deterministically by date, optional time, and id.
    pub fn list_events(&self) -> Result<Vec<Event>, String> {
        let sql = format!(
            "SELECT {EVENT_SELECT_COLUMNS} FROM events ORDER BY date ASC, COALESCE(time_hm, '') ASC, id ASC"
        );
        let mut stmt = self
            .conn
            .prepare(&sql)
            .map_err(|e| format!("failed to prepare list_events query: {e}"))?;
        let rows = stmt
            .query_map([], row_to_event)
            .map_err(|e| format!("failed to execute list_events query: {e}"))?;

        let mut events = Vec::new();
        for row in rows {
            events.push(row.map_err(|e| format!("failed to decode event row: {e}"))?);
        }
        Ok(events)
    }

    /// Fetches a single event by `id`, returning `Ok(None)` if it does not exist.
    pub fn get_event(&self, id: i64) -> Result<Option<Event>, String> {
        get_event_on(&self.conn, id)
    }

    /// Inserts a new event from `draft` inside an `IMMEDIATE` transaction and returns it.
    pub fn add_event(&mut self, draft: &EventDraft) -> Result<Event, String> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("failed to start add_event transaction: {e}"))?;

        let time_hm = normalize_optional_text(draft.time_hm.as_deref());
        tx.execute(
            "INSERT INTO events (
                title, date, time_hm, color, reminder, recurrence, notes,
                celebrated, notified, created_at, updated_at
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                0, 0, datetime('now'), datetime('now')
             )",
            params![
                draft.title,
                draft.date,
                time_hm,
                draft.color.as_hex(),
                draft.reminder.as_str(),
                draft.recurrence.as_str(),
                draft.notes,
            ],
        )
        .map_err(|e| format!("failed to insert event: {e}"))?;

        let id = tx.last_insert_rowid();
        let event = get_event_on(&tx, id)?
            .ok_or_else(|| format!("inserted event {id} could not be reloaded"))?;
        tx.commit()
            .map_err(|e| format!("failed to commit add_event transaction: {e}"))?;
        Ok(event)
    }

    /// Updates an existing event.
    ///
    /// Preserves `notified` when only non-scheduling fields (`title`, `color`, `notes`) change,
    /// and resets `notified = false` only when `date`, `time_hm`, `reminder`, or `recurrence`
    /// actually changes.
    pub fn update_event(&mut self, id: i64, draft: &EventDraft) -> Result<Event, String> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("failed to start update_event transaction: {e}"))?;

        let current = get_event_on(&tx, id)?.ok_or_else(|| format!("event {id} does not exist"))?;

        let current_time_hm = normalize_optional_text(current.time_hm.as_deref());
        let next_time_hm = normalize_optional_text(draft.time_hm.as_deref());
        let schedule_changed = current.date != draft.date
            || current_time_hm != next_time_hm
            || current.reminder.as_str() != draft.reminder.as_str()
            || current.recurrence.as_str() != draft.recurrence.as_str();
        let next_notified = if schedule_changed {
            false
        } else {
            current.notified
        };

        tx.execute(
            "UPDATE events
                SET title = ?1,
                    date = ?2,
                    time_hm = ?3,
                    color = ?4,
                    reminder = ?5,
                    recurrence = ?6,
                    notes = ?7,
                    notified = ?8,
                    updated_at = datetime('now')
              WHERE id = ?9",
            params![
                draft.title,
                draft.date,
                next_time_hm,
                draft.color.as_hex(),
                draft.reminder.as_str(),
                draft.recurrence.as_str(),
                draft.notes,
                i32::from(next_notified),
                id,
            ],
        )
        .map_err(|e| format!("failed to update event {id}: {e}"))?;

        let updated = get_event_on(&tx, id)?
            .ok_or_else(|| format!("updated event {id} could not be reloaded"))?;
        tx.commit()
            .map_err(|e| format!("failed to commit update_event transaction: {e}"))?;
        Ok(updated)
    }

    /// Deletes an event (cascading its widget via foreign key) and returns a snapshot of the
    /// removed event and optional widget to support 1-click Undo.
    pub fn delete_event(&mut self, id: i64) -> Result<Option<DeletedEventSnapshot>, String> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("failed to start delete_event transaction: {e}"))?;

        let Some(event) = get_event_on(&tx, id)? else {
            return Ok(None);
        };
        let widget = get_widget_on(&tx, id)?;

        tx.execute("DELETE FROM events WHERE id = ?1", params![id])
            .map_err(|e| format!("failed to delete event {id}: {e}"))?;

        tx.commit()
            .map_err(|e| format!("failed to commit delete_event transaction: {e}"))?;
        Ok(Some(DeletedEventSnapshot { event, widget }))
    }

    /// Restores a previously deleted event snapshot (and its pinned widget, if present),
    /// preserving the original event ID when unused or allocating a new ID otherwise.
    pub fn restore_event(&mut self, snap: &DeletedEventSnapshot) -> Result<Event, String> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("failed to start restore_event transaction: {e}"))?;

        let id_taken = if snap.event.id > 0 {
            tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM events WHERE id = ?1)",
                params![snap.event.id],
                |row| row.get::<_, i64>(0),
            )
            .map(|v| v != 0)
            .map_err(|e| format!("failed to check event id availability: {e}"))?
        } else {
            true
        };

        let time_hm = normalize_optional_text(snap.event.time_hm.as_deref());
        let restored_id = if !id_taken {
            tx.execute(
                "INSERT INTO events (
                    id, title, date, time_hm, color, reminder, recurrence, notes,
                    celebrated, notified, created_at, updated_at
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                    ?9, ?10,
                    COALESCE(NULLIF(?11, ''), datetime('now')),
                    COALESCE(NULLIF(?12, ''), datetime('now'))
                 )",
                params![
                    snap.event.id,
                    snap.event.title,
                    snap.event.date,
                    time_hm,
                    snap.event.color.as_hex(),
                    snap.event.reminder.as_str(),
                    snap.event.recurrence.as_str(),
                    snap.event.notes,
                    i32::from(snap.event.celebrated),
                    i32::from(snap.event.notified),
                    snap.event.created_at,
                    snap.event.updated_at,
                ],
            )
            .map_err(|e| format!("failed to restore event {}: {e}", snap.event.id))?;
            snap.event.id
        } else {
            tx.execute(
                "INSERT INTO events (
                    title, date, time_hm, color, reminder, recurrence, notes,
                    celebrated, notified, created_at, updated_at
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                    ?8, ?9,
                    COALESCE(NULLIF(?10, ''), datetime('now')),
                    COALESCE(NULLIF(?11, ''), datetime('now'))
                 )",
                params![
                    snap.event.title,
                    snap.event.date,
                    time_hm,
                    snap.event.color.as_hex(),
                    snap.event.reminder.as_str(),
                    snap.event.recurrence.as_str(),
                    snap.event.notes,
                    i32::from(snap.event.celebrated),
                    i32::from(snap.event.notified),
                    snap.event.created_at,
                    snap.event.updated_at,
                ],
            )
            .map_err(|e| format!("failed to restore event with new id: {e}"))?;
            tx.last_insert_rowid()
        };

        if let Some(widget) = &snap.widget {
            let (width, height) = clamp_widget_size(widget.width, widget.height);
            let opacity = clamp_widget_opacity(widget.opacity);
            let placement_json = normalize_optional_text(widget.placement_json.as_deref());
            tx.execute(
                "INSERT INTO widgets (
                    event_id, x, y, width, height, layer, style, opacity, placement_json
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(event_id) DO UPDATE SET
                    x = excluded.x,
                    y = excluded.y,
                    width = excluded.width,
                    height = excluded.height,
                    layer = excluded.layer,
                    style = excluded.style,
                    opacity = excluded.opacity,
                    placement_json = excluded.placement_json",
                params![
                    restored_id,
                    widget.x,
                    widget.y,
                    f64::from(width),
                    f64::from(height),
                    widget.layer.as_str(),
                    widget.style.as_str(),
                    f64::from(opacity),
                    placement_json,
                ],
            )
            .map_err(|e| format!("failed to restore widget for event {restored_id}: {e}"))?;
        }

        let restored = get_event_on(&tx, restored_id)?
            .ok_or_else(|| format!("restored event {restored_id} could not be reloaded"))?;
        tx.commit()
            .map_err(|e| format!("failed to commit restore_event transaction: {e}"))?;
        Ok(restored)
    }

    /// Marks an event as celebrated or un-celebrated and returns the updated record.
    pub fn set_celebrated(&mut self, id: i64, celebrated: bool) -> Result<Event, String> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("failed to start set_celebrated transaction: {e}"))?;

        let affected = tx
            .execute(
                "UPDATE events
                    SET celebrated = ?1,
                        updated_at = datetime('now')
                  WHERE id = ?2",
                params![i32::from(celebrated), id],
            )
            .map_err(|e| format!("failed to update celebrated state for event {id}: {e}"))?;
        if affected == 0 {
            return Err(format!("event {id} does not exist"));
        }

        let event = get_event_on(&tx, id)?
            .ok_or_else(|| format!("event {id} could not be reloaded after set_celebrated"))?;
        tx.commit()
            .map_err(|e| format!("failed to commit set_celebrated transaction: {e}"))?;
        Ok(event)
    }

    /// Duplicates an existing event with `"{title} (Copy)"` and reset `celebrated`/`notified` flags.
    pub fn duplicate_event(&mut self, id: i64) -> Result<Event, String> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("failed to start duplicate_event transaction: {e}"))?;

        let original =
            get_event_on(&tx, id)?.ok_or_else(|| format!("event {id} does not exist"))?;
        let copy_title = format!("{} (Copy)", original.title);
        let time_hm = normalize_optional_text(original.time_hm.as_deref());

        tx.execute(
            "INSERT INTO events (
                title, date, time_hm, color, reminder, recurrence, notes,
                celebrated, notified, created_at, updated_at
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                0, 0, datetime('now'), datetime('now')
             )",
            params![
                copy_title,
                original.date,
                time_hm,
                original.color.as_hex(),
                original.reminder.as_str(),
                original.recurrence.as_str(),
                original.notes,
            ],
        )
        .map_err(|e| format!("failed to duplicate event {id}: {e}"))?;

        let new_id = tx.last_insert_rowid();
        let copy = get_event_on(&tx, new_id)?
            .ok_or_else(|| format!("duplicated event {new_id} could not be reloaded"))?;
        tx.commit()
            .map_err(|e| format!("failed to commit duplicate_event transaction: {e}"))?;
        Ok(copy)
    }

    /// Updates an event's `notified` flag.
    pub fn mark_notified(&mut self, id: i64, notified: bool) -> Result<(), String> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("failed to start mark_notified transaction: {e}"))?;

        let affected = tx
            .execute(
                "UPDATE events
                    SET notified = ?1,
                        updated_at = datetime('now')
                  WHERE id = ?2",
                params![i32::from(notified), id],
            )
            .map_err(|e| format!("failed to update notified state for event {id}: {e}"))?;
        if affected == 0 {
            return Err(format!("event {id} does not exist"));
        }

        tx.commit()
            .map_err(|e| format!("failed to commit mark_notified transaction: {e}"))?;
        Ok(())
    }

    /// Advances a recurring event to `new_date` and resets `notified` and `celebrated` to `false`.
    pub fn advance_recurring_event(&mut self, id: i64, new_date: &str) -> Result<Event, String> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("failed to start advance_recurring_event transaction: {e}"))?;

        let affected = tx
            .execute(
                "UPDATE events
                    SET date = ?1,
                        notified = 0,
                        celebrated = 0,
                        updated_at = datetime('now')
                  WHERE id = ?2",
                params![new_date, id],
            )
            .map_err(|e| format!("failed to advance recurring event {id}: {e}"))?;
        if affected == 0 {
            return Err(format!("event {id} does not exist"));
        }

        let event = get_event_on(&tx, id)?
            .ok_or_else(|| format!("recurring event {id} could not be reloaded"))?;
        tx.commit()
            .map_err(|e| format!("failed to commit advance_recurring_event transaction: {e}"))?;
        Ok(event)
    }

    // -------------------------------------------------------------------------
    // Widgets CRUD
    // -------------------------------------------------------------------------

    /// Lists all persisted desktop widget records ordered by `event_id`.
    pub fn list_widgets(&self) -> Result<Vec<WidgetRecord>, String> {
        let sql = format!("SELECT {WIDGET_SELECT_COLUMNS} FROM widgets ORDER BY event_id ASC");
        let mut stmt = self
            .conn
            .prepare(&sql)
            .map_err(|e| format!("failed to prepare list_widgets query: {e}"))?;
        let rows = stmt
            .query_map([], row_to_widget)
            .map_err(|e| format!("failed to execute list_widgets query: {e}"))?;

        let mut widgets = Vec::new();
        for row in rows {
            widgets.push(row.map_err(|e| format!("failed to decode widget row: {e}"))?);
        }
        Ok(widgets)
    }

    /// Fetches a persisted widget record for `event_id`, if pinned.
    pub fn get_widget(&self, event_id: i64) -> Result<Option<WidgetRecord>, String> {
        get_widget_on(&self.conn, event_id)
    }

    /// Inserts or updates a pinned widget record, clamping size and opacity `[0.55..=1.0]`
    /// and verifying that its referenced event exists.
    pub fn upsert_widget(&mut self, widget: &WidgetRecord) -> Result<(), String> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("failed to start upsert_widget transaction: {e}"))?;

        let event_exists = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM events WHERE id = ?1)",
                params![widget.event_id],
                |row| row.get::<_, i64>(0),
            )
            .map(|v| v != 0)
            .map_err(|e| format!("failed to verify event {}: {e}", widget.event_id))?;
        if !event_exists {
            return Err(format!(
                "cannot persist widget: event {} does not exist",
                widget.event_id
            ));
        }

        let (width, height) = clamp_widget_size(widget.width, widget.height);
        let opacity = clamp_widget_opacity(widget.opacity);
        let placement_json = normalize_optional_text(widget.placement_json.as_deref());

        tx.execute(
            "INSERT INTO widgets (
                event_id, x, y, width, height, layer, style, opacity, placement_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(event_id) DO UPDATE SET
                x = excluded.x,
                y = excluded.y,
                width = excluded.width,
                height = excluded.height,
                layer = excluded.layer,
                style = excluded.style,
                opacity = excluded.opacity,
                placement_json = excluded.placement_json",
            params![
                widget.event_id,
                widget.x,
                widget.y,
                f64::from(width),
                f64::from(height),
                widget.layer.as_str(),
                widget.style.as_str(),
                f64::from(opacity),
                placement_json,
            ],
        )
        .map_err(|e| format!("failed to upsert widget for event {}: {e}", widget.event_id))?;

        tx.commit()
            .map_err(|e| format!("failed to commit upsert_widget transaction: {e}"))?;
        Ok(())
    }

    /// Updates a pinned widget's geometry and optional serialized Rune `WindowPlacement`.
    pub fn update_widget_bounds(
        &mut self,
        event_id: i64,
        x: i32,
        y: i32,
        width: f32,
        height: f32,
        placement_json: Option<&str>,
    ) -> Result<(), String> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("failed to start update_widget_bounds transaction: {e}"))?;

        let (width, height) = clamp_widget_size(width, height);
        let placement_json = normalize_optional_text(placement_json);
        let affected = tx
            .execute(
                "UPDATE widgets
                    SET x = ?1,
                        y = ?2,
                        width = ?3,
                        height = ?4,
                        placement_json = ?5
                  WHERE event_id = ?6",
                params![
                    x,
                    y,
                    f64::from(width),
                    f64::from(height),
                    placement_json,
                    event_id,
                ],
            )
            .map_err(|e| format!("failed to update widget bounds for event {event_id}: {e}"))?;
        if affected == 0 {
            return Err(format!("widget for event {event_id} does not exist"));
        }

        tx.commit()
            .map_err(|e| format!("failed to commit update_widget_bounds transaction: {e}"))?;
        Ok(())
    }

    /// Removes a pinned widget row by `event_id` (no-op if already absent).
    pub fn remove_widget(&mut self, event_id: i64) -> Result<(), String> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("failed to start remove_widget transaction: {e}"))?;

        tx.execute("DELETE FROM widgets WHERE event_id = ?1", params![event_id])
            .map_err(|e| format!("failed to remove widget for event {event_id}: {e}"))?;

        tx.commit()
            .map_err(|e| format!("failed to commit remove_widget transaction: {e}"))?;
        Ok(())
    }

    /// Deletes any widget rows whose `event_id` no longer exists in `events`.
    pub fn cleanup_orphaned_widgets(&mut self) -> Result<usize, String> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("failed to start cleanup_orphaned_widgets transaction: {e}"))?;

        let removed = tx
            .execute(
                "DELETE FROM widgets WHERE event_id NOT IN (SELECT id FROM events)",
                [],
            )
            .map_err(|e| format!("failed to cleanup orphaned widgets: {e}"))?;

        tx.commit()
            .map_err(|e| format!("failed to commit cleanup_orphaned_widgets transaction: {e}"))?;
        Ok(removed)
    }

    // -------------------------------------------------------------------------
    // Settings CRUD
    // -------------------------------------------------------------------------

    /// Reads a raw key-value entry from the `settings` table.
    pub fn get_raw_setting(&self, key: &str) -> Result<Option<String>, String> {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()
            .map(Option::flatten)
            .map_err(|e| format!("failed to read setting '{key}': {e}"))
    }

    /// Writes a single raw key-value entry to the `settings` table.
    pub fn set_raw_setting(&mut self, key: &str, value: &str) -> Result<(), String> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("failed to start set_raw_setting transaction: {e}"))?;

        tx.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )
        .map_err(|e| format!("failed to write setting '{key}': {e}"))?;

        tx.commit()
            .map_err(|e| format!("failed to commit set_raw_setting transaction: {e}"))?;
        Ok(())
    }

    /// Loads all structured application settings, applying sensible defaults for missing keys.
    pub fn load_settings(&self) -> Result<AppSettings, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT key, value FROM settings")
            .map_err(|e| format!("failed to prepare load_settings query: {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
            })
            .map_err(|e| format!("failed to query settings: {e}"))?;

        let mut map: HashMap<String, String> = HashMap::new();
        for row in rows {
            let (key, value) = row.map_err(|e| format!("failed to decode setting row: {e}"))?;
            if let Some(value) = value {
                map.insert(key, value);
            }
        }

        let get = |key: &str| map.get(key).map(String::as_str);

        Ok(AppSettings {
            auto_start: parse_bool_setting(get("autoStart"), true),
            terms_accepted: parse_bool_setting(get("termsAccepted"), false),
            privacy_accepted: parse_bool_setting(get("privacyAccepted"), false),
            theme: ThemeMode::from_str_or_default(get("theme").unwrap_or("")),
            default_reminder: Reminder::from_str_or_default(get("defaultReminder").unwrap_or("")),
            default_widget_layer: WidgetLayer::from_str_or_default(
                get("defaultWidgetLayer").unwrap_or(""),
            ),
            default_widget_style: WidgetStyle::from_str_or_default(
                get("defaultWidgetStyle").unwrap_or(""),
            ),
            widget_opacity: get("widgetOpacity")
                .and_then(|raw| raw.trim().parse::<f32>().ok())
                .map(clamp_widget_opacity)
                .unwrap_or(DEFAULT_WIDGET_OPACITY),
            menubar_countdown: parse_bool_setting(get("menubarCountdown"), true),
            sort_order: SortOrder::from_str_or_default(get("sortOrder").unwrap_or("")),
        })
    }

    /// Persists all structured application settings atomically in a single transaction.
    pub fn save_settings(&mut self, settings: &AppSettings) -> Result<(), String> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("failed to start save_settings transaction: {e}"))?;

        let opacity_str = format!("{}", clamp_widget_opacity(settings.widget_opacity));
        let entries: [(&str, &str); 10] = [
            ("autoStart", bool_to_str(settings.auto_start)),
            ("termsAccepted", bool_to_str(settings.terms_accepted)),
            ("privacyAccepted", bool_to_str(settings.privacy_accepted)),
            ("theme", settings.theme.as_str()),
            ("defaultReminder", settings.default_reminder.as_str()),
            ("defaultWidgetLayer", settings.default_widget_layer.as_str()),
            ("defaultWidgetStyle", settings.default_widget_style.as_str()),
            ("widgetOpacity", opacity_str.as_str()),
            ("menubarCountdown", bool_to_str(settings.menubar_countdown)),
            ("sortOrder", settings.sort_order.as_str()),
        ];

        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO settings (key, value) VALUES (?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                )
                .map_err(|e| format!("failed to prepare save_settings statement: {e}"))?;
            for (key, value) in entries {
                stmt.execute(params![key, value])
                    .map_err(|e| format!("failed to save setting '{key}': {e}"))?;
            }
        }

        tx.commit()
            .map_err(|e| format!("failed to commit save_settings transaction: {e}"))?;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Shutdown
    // -------------------------------------------------------------------------

    /// Runs a best-effort `PRAGMA wal_checkpoint(TRUNCATE)` and cleanly closes the connection.
    pub fn checkpoint_and_close(self) {
        let _ = self.conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        let _ = self.conn.close();
    }
}

/// Migrates a legacy SQLite database file into `target_path` WAL-safely without modifying
/// or deleting the original legacy file.
///
/// Returns `Ok(true)` if a legacy database was migrated, or `Ok(false)` if `legacy_path`
/// does not exist or `target_path` already exists.
pub fn migrate_legacy_db_file(legacy_path: &Path, target_path: &Path) -> Result<bool, String> {
    if !legacy_path.is_file() || target_path.exists() || legacy_path == target_path {
        return Ok(false);
    }

    if let Some(parent) = target_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| {
            format!(
                "failed to create target database directory '{}': {e}",
                parent.display()
            )
        })?;
    }

    let file_name = target_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "target database path has no valid UTF-8 file name".to_string())?;
    let staging_path = target_path.with_file_name(format!(".{file_name}.migrating"));
    if staging_path.exists() {
        let _ = std::fs::remove_file(&staging_path);
    }
    let staging_str = staging_path
        .to_str()
        .ok_or_else(|| "staging database path is not valid UTF-8".to_string())?;

    {
        let legacy_conn = Connection::open(legacy_path).map_err(|e| {
            format!(
                "failed to open legacy database '{}': {e}",
                legacy_path.display()
            )
        })?;
        legacy_conn
            .execute_batch("PRAGMA busy_timeout = 5000;")
            .map_err(|e| format!("failed to set busy_timeout on legacy database: {e}"))?;
        // Flush any pending WAL frames into the legacy database when writable; even if the
        // file is read-only or busy, VACUUM INTO still reads the latest committed WAL state.
        let _ = legacy_conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");

        if let Err(e) = legacy_conn.execute("VACUUM INTO ?1", params![staging_str]) {
            let _ = std::fs::remove_file(&staging_path);
            return Err(format!(
                "failed to vacuum legacy database '{}' into '{}': {e}",
                legacy_path.display(),
                target_path.display()
            ));
        }
    }

    if let Err(e) = std::fs::rename(&staging_path, target_path) {
        let _ = std::fs::remove_file(&staging_path);
        return Err(format!(
            "failed to finalize migrated database '{}': {e}",
            target_path.display()
        ));
    }

    Ok(true)
}

fn maybe_migrate_legacy_electron_db(target_path: &Path) -> Result<bool, String> {
    if target_path.exists() {
        return Ok(false);
    }

    let mut last_err = None;
    for candidate in legacy_electron_db_candidates() {
        if !candidate.is_file() || candidate == target_path {
            continue;
        }
        match migrate_legacy_db_file(&candidate, target_path) {
            Ok(true) => return Ok(true),
            Ok(false) => continue,
            Err(err) => last_err = Some(err),
        }
    }

    if let Some(err) = last_err {
        return Err(err);
    }
    Ok(false)
}

fn legacy_electron_db_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    #[cfg(target_os = "windows")]
    {
        let roaming = env_path("APPDATA")
            .or_else(|| env_path("USERPROFILE").map(|home| home.join("AppData").join("Roaming")));
        if let Some(base) = roaming {
            candidates.push(base.join("minimaldoro").join("countdown.db"));
            candidates.push(base.join("Minimaldoro").join("countdown.db"));
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = env_path("HOME") {
            let support = home.join("Library").join("Application Support");
            candidates.push(support.join("minimaldoro").join("countdown.db"));
            candidates.push(support.join("Minimaldoro").join("countdown.db"));
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let config_base = env_path("XDG_CONFIG_HOME")
            .filter(|p| p.is_absolute())
            .or_else(|| env_path("HOME").map(|home| home.join(".config")));
        if let Some(base) = config_base {
            candidates.push(base.join("minimaldoro").join("countdown.db"));
            candidates.push(base.join("Minimaldoro").join("countdown.db"));
        }
    }

    candidates
}

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn configure_connection(conn: &Connection, is_file_db: bool) -> Result<(), String> {
    conn.execute_batch("PRAGMA busy_timeout = 5000;")
        .map_err(|e| format!("failed to configure busy_timeout pragma: {e}"))?;
    if is_file_db {
        conn.execute_batch("PRAGMA journal_mode = WAL;")
            .map_err(|e| format!("failed to enable WAL journal mode: {e}"))?;
    }
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA synchronous = NORMAL;",
    )
    .map_err(|e| format!("failed to configure SQLite pragmas: {e}"))?;
    Ok(())
}

fn read_user_version(conn: &Connection) -> Result<i64, String> {
    conn.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
        .map_err(|e| format!("failed to read PRAGMA user_version: {e}"))
}

fn run_migrations(conn: &mut Connection) -> Result<(), String> {
    let version = read_user_version(conn)?;
    if version > CURRENT_SCHEMA_VERSION {
        return Err(format!(
            "database schema version {version} is newer than supported version {CURRENT_SCHEMA_VERSION}"
        ));
    }

    if version < 1 {
        migrate_v0_to_v1(conn)?;
    }
    if version < 2 {
        migrate_v1_to_v2(conn)?;
    }

    Ok(())
}

fn migrate_v0_to_v1(conn: &mut Connection) -> Result<(), String> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| format!("failed to start v0->v1 migration transaction: {e}"))?;

    if read_user_version(&tx)? >= 1 {
        return Ok(());
    }

    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS events (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            date TEXT NOT NULL,
            color TEXT NOT NULL DEFAULT '#ffb83e',
            reminder TEXT NOT NULL DEFAULT '2 hours before',
            celebrated INTEGER NOT NULL DEFAULT 0,
            notified INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE IF NOT EXISTS widgets (
            event_id INTEGER PRIMARY KEY,
            x INTEGER,
            y INTEGER,
            width REAL DEFAULT 260.0,
            height REAL DEFAULT 168.0
        );
        CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );",
    )
    .map_err(|e| format!("v0->v1 base table creation failed: {e}"))?;

    let event_cols = table_columns(&tx, "events")?;
    if !event_cols.contains("color") {
        tx.execute_batch("ALTER TABLE events ADD COLUMN color TEXT NOT NULL DEFAULT '#ffb83e';")
            .map_err(|e| format!("v0->v1 adding events.color failed: {e}"))?;
    }
    if !event_cols.contains("reminder") {
        tx.execute_batch(
            "ALTER TABLE events ADD COLUMN reminder TEXT NOT NULL DEFAULT '2 hours before';",
        )
        .map_err(|e| format!("v0->v1 adding events.reminder failed: {e}"))?;
    }
    if !event_cols.contains("celebrated") {
        tx.execute_batch("ALTER TABLE events ADD COLUMN celebrated INTEGER NOT NULL DEFAULT 0;")
            .map_err(|e| format!("v0->v1 adding events.celebrated failed: {e}"))?;
    }
    if !event_cols.contains("notified") {
        tx.execute_batch("ALTER TABLE events ADD COLUMN notified INTEGER NOT NULL DEFAULT 0;")
            .map_err(|e| format!("v0->v1 adding events.notified failed: {e}"))?;
    }
    if !event_cols.contains("created_at") {
        tx.execute_batch("ALTER TABLE events ADD COLUMN created_at TEXT NOT NULL DEFAULT '';")
            .map_err(|e| format!("v0->v1 adding events.created_at failed: {e}"))?;
    }

    // Add missing widget columns independently (fixes legacy Electron bug where width & height
    // were altered inside a single try/catch block).
    let widget_cols = table_columns(&tx, "widgets")?;
    if !widget_cols.contains("x") {
        tx.execute_batch("ALTER TABLE widgets ADD COLUMN x INTEGER DEFAULT 120;")
            .map_err(|e| format!("v0->v1 adding widgets.x failed: {e}"))?;
    }
    if !widget_cols.contains("y") {
        tx.execute_batch("ALTER TABLE widgets ADD COLUMN y INTEGER DEFAULT 120;")
            .map_err(|e| format!("v0->v1 adding widgets.y failed: {e}"))?;
    }
    if !widget_cols.contains("width") {
        tx.execute_batch("ALTER TABLE widgets ADD COLUMN width REAL DEFAULT 260.0;")
            .map_err(|e| format!("v0->v1 adding widgets.width failed: {e}"))?;
    }
    if !widget_cols.contains("height") {
        tx.execute_batch("ALTER TABLE widgets ADD COLUMN height REAL DEFAULT 168.0;")
            .map_err(|e| format!("v0->v1 adding widgets.height failed: {e}"))?;
    }

    // Sanitize legacy NULL or blank event columns.
    tx.execute(
        "UPDATE events SET color = ?1 WHERE color IS NULL OR TRIM(color) = ''",
        params![DEFAULT_COLOR_HEX],
    )
    .map_err(|e| format!("v0->v1 sanitizing events.color failed: {e}"))?;
    tx.execute(
        "UPDATE events SET reminder = ?1 WHERE reminder IS NULL OR TRIM(reminder) = ''",
        params![DEFAULT_REMINDER_STR],
    )
    .map_err(|e| format!("v0->v1 sanitizing events.reminder failed: {e}"))?;
    tx.execute_batch(
        "UPDATE events SET celebrated = 0 WHERE celebrated IS NULL;
         UPDATE events SET notified = 0 WHERE notified IS NULL;
         UPDATE events SET created_at = datetime('now') WHERE created_at IS NULL OR TRIM(created_at) = '';",
    )
    .map_err(|e| format!("v0->v1 sanitizing legacy events failed: {e}"))?;

    // Remove orphaned widgets before rebuilding widgets with a cascading foreign key.
    tx.execute_batch("DELETE FROM widgets WHERE event_id NOT IN (SELECT id FROM events);")
        .map_err(|e| format!("v0->v1 deleting orphan widgets failed: {e}"))?;

    tx.execute_batch(
        "DROP TABLE IF EXISTS widgets_v1;
         CREATE TABLE widgets_v1 (
            event_id INTEGER PRIMARY KEY,
            x INTEGER NOT NULL DEFAULT 120,
            y INTEGER NOT NULL DEFAULT 120,
            width REAL NOT NULL DEFAULT 260.0,
            height REAL NOT NULL DEFAULT 168.0,
            FOREIGN KEY (event_id) REFERENCES events(id) ON DELETE CASCADE
         );",
    )
    .map_err(|e| format!("v0->v1 creating widgets_v1 failed: {e}"))?;

    tx.execute(
        "INSERT INTO widgets_v1 (event_id, x, y, width, height)
         SELECT
            event_id,
            COALESCE(x, 120),
            COALESCE(y, 120),
            CASE WHEN width IS NULL OR width <= 0 THEN ?1 ELSE CAST(width AS REAL) END,
            CASE WHEN height IS NULL OR height <= 0 THEN ?2 ELSE CAST(height AS REAL) END
         FROM widgets",
        params![
            f64::from(DEFAULT_WIDGET_WIDTH),
            f64::from(DEFAULT_WIDGET_HEIGHT)
        ],
    )
    .map_err(|e| format!("v0->v1 copying widgets into widgets_v1 failed: {e}"))?;

    tx.execute_batch(
        "DROP TABLE widgets;
         ALTER TABLE widgets_v1 RENAME TO widgets;
         CREATE INDEX IF NOT EXISTS idx_events_date ON events(date);
         PRAGMA user_version = 1;",
    )
    .map_err(|e| format!("v0->v1 finalizing schema failed: {e}"))?;

    tx.commit()
        .map_err(|e| format!("failed to commit v0->v1 migration: {e}"))?;
    Ok(())
}

fn migrate_v1_to_v2(conn: &mut Connection) -> Result<(), String> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| format!("failed to start v1->v2 migration transaction: {e}"))?;

    if read_user_version(&tx)? >= 2 {
        return Ok(());
    }

    let event_cols = table_columns(&tx, "events")?;
    if !event_cols.contains("time_hm") {
        tx.execute_batch("ALTER TABLE events ADD COLUMN time_hm TEXT;")
            .map_err(|e| format!("v1->v2 adding events.time_hm failed: {e}"))?;
    }
    if !event_cols.contains("notes") {
        tx.execute_batch("ALTER TABLE events ADD COLUMN notes TEXT NOT NULL DEFAULT '';")
            .map_err(|e| format!("v1->v2 adding events.notes failed: {e}"))?;
    }
    if !event_cols.contains("recurrence") {
        tx.execute_batch("ALTER TABLE events ADD COLUMN recurrence TEXT NOT NULL DEFAULT 'none';")
            .map_err(|e| format!("v1->v2 adding events.recurrence failed: {e}"))?;
    }
    if !event_cols.contains("updated_at") {
        tx.execute_batch("ALTER TABLE events ADD COLUMN updated_at TEXT NOT NULL DEFAULT '';")
            .map_err(|e| format!("v1->v2 adding events.updated_at failed: {e}"))?;
    }

    tx.execute_batch(
        "UPDATE events
            SET updated_at = COALESCE(
                NULLIF(TRIM(updated_at), ''),
                NULLIF(TRIM(created_at), ''),
                datetime('now')
            )
          WHERE updated_at IS NULL OR TRIM(updated_at) = '';",
    )
    .map_err(|e| format!("v1->v2 backfilling events.updated_at failed: {e}"))?;

    let widget_cols = table_columns(&tx, "widgets")?;
    if !widget_cols.contains("layer") {
        tx.execute_batch("ALTER TABLE widgets ADD COLUMN layer TEXT NOT NULL DEFAULT 'floating';")
            .map_err(|e| format!("v1->v2 adding widgets.layer failed: {e}"))?;
    }
    if !widget_cols.contains("style") {
        tx.execute_batch("ALTER TABLE widgets ADD COLUMN style TEXT NOT NULL DEFAULT 'solid';")
            .map_err(|e| format!("v1->v2 adding widgets.style failed: {e}"))?;
    }
    if !widget_cols.contains("opacity") {
        tx.execute_batch("ALTER TABLE widgets ADD COLUMN opacity REAL NOT NULL DEFAULT 0.95;")
            .map_err(|e| format!("v1->v2 adding widgets.opacity failed: {e}"))?;
    }
    if !widget_cols.contains("placement_json") {
        tx.execute_batch("ALTER TABLE widgets ADD COLUMN placement_json TEXT;")
            .map_err(|e| format!("v1->v2 adding widgets.placement_json failed: {e}"))?;
    }

    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_events_celebrated_date ON events(celebrated, date);
         PRAGMA user_version = 2;",
    )
    .map_err(|e| format!("v1->v2 finalizing schema failed: {e}"))?;

    tx.commit()
        .map_err(|e| format!("failed to commit v1->v2 migration: {e}"))?;
    Ok(())
}

fn table_columns(conn: &Connection, table: &str) -> Result<HashSet<String>, String> {
    let sql = format!("PRAGMA table_info({table})");
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| format!("failed to inspect columns of '{table}': {e}"))?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| format!("failed to read columns of '{table}': {e}"))?;

    let mut cols = HashSet::new();
    for col in rows {
        cols.insert(col.map_err(|e| format!("failed to decode column name of '{table}': {e}"))?);
    }
    Ok(cols)
}

fn get_event_on(conn: &Connection, id: i64) -> Result<Option<Event>, String> {
    let sql = format!("SELECT {EVENT_SELECT_COLUMNS} FROM events WHERE id = ?1");
    conn.query_row(&sql, params![id], row_to_event)
        .optional()
        .map_err(|e| format!("failed to fetch event {id}: {e}"))
}

fn get_widget_on(conn: &Connection, event_id: i64) -> Result<Option<WidgetRecord>, String> {
    let sql = format!("SELECT {WIDGET_SELECT_COLUMNS} FROM widgets WHERE event_id = ?1");
    conn.query_row(&sql, params![event_id], row_to_widget)
        .optional()
        .map_err(|e| format!("failed to fetch widget for event {event_id}: {e}"))
}

fn row_to_event(row: &Row<'_>) -> rusqlite::Result<Event> {
    let time_hm = normalize_optional_text(row.get::<_, Option<String>>(3)?.as_deref());
    let color_raw = row.get::<_, Option<String>>(4)?.unwrap_or_default();
    let reminder_raw = row.get::<_, Option<String>>(5)?.unwrap_or_default();
    let recurrence_raw = row.get::<_, Option<String>>(6)?.unwrap_or_default();

    Ok(Event {
        id: row.get(0)?,
        title: row.get(1)?,
        date: row.get(2)?,
        time_hm,
        color: EventColor::from_hex_or_default(&color_raw),
        reminder: Reminder::from_str_or_default(&reminder_raw),
        recurrence: Recurrence::from_str_or_default(&recurrence_raw),
        notes: row.get::<_, Option<String>>(7)?.unwrap_or_default(),
        celebrated: row.get::<_, Option<i64>>(8)?.unwrap_or(0) != 0,
        notified: row.get::<_, Option<i64>>(9)?.unwrap_or(0) != 0,
        created_at: row.get::<_, Option<String>>(10)?.unwrap_or_default(),
        updated_at: row.get::<_, Option<String>>(11)?.unwrap_or_default(),
    })
}

fn row_to_widget(row: &Row<'_>) -> rusqlite::Result<WidgetRecord> {
    let raw_w = row.get::<_, Option<f64>>(3)?;
    let raw_h = row.get::<_, Option<f64>>(4)?;
    let w = raw_w
        .filter(|v| v.is_finite())
        .map(|v| v as f32)
        .unwrap_or(DEFAULT_WIDGET_WIDTH);
    let h = raw_h
        .filter(|v| v.is_finite())
        .map(|v| v as f32)
        .unwrap_or(DEFAULT_WIDGET_HEIGHT);
    let (width, height) = clamp_widget_size(w, h);

    let layer_raw = row.get::<_, Option<String>>(5)?.unwrap_or_default();
    let style_raw = row.get::<_, Option<String>>(6)?.unwrap_or_default();
    let opacity_raw = row.get::<_, Option<f64>>(7)?;
    let opacity = clamp_widget_opacity(
        opacity_raw
            .filter(|v| v.is_finite())
            .map(|v| v as f32)
            .unwrap_or(DEFAULT_WIDGET_OPACITY),
    );
    let placement_json = normalize_optional_text(row.get::<_, Option<String>>(8)?.as_deref());

    Ok(WidgetRecord {
        event_id: row.get(0)?,
        x: row.get(1)?,
        y: row.get(2)?,
        width,
        height,
        layer: WidgetLayer::from_str_or_default(&layer_raw),
        style: WidgetStyle::from_str_or_default(&style_raw),
        opacity,
        placement_json,
    })
}

fn normalize_optional_text(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn clamp_widget_opacity(opacity: f32) -> f32 {
    if opacity.is_finite() {
        opacity.clamp(MIN_WIDGET_OPACITY, MAX_WIDGET_OPACITY)
    } else {
        DEFAULT_WIDGET_OPACITY
    }
}

fn parse_bool_setting(raw: Option<&str>, default: bool) -> bool {
    match raw.map(str::trim) {
        Some(v) if v.eq_ignore_ascii_case("true") || v == "1" => true,
        Some(v) if v.eq_ignore_ascii_case("false") || v == "0" => false,
        _ => default,
    }
}

fn bool_to_str(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn sample_draft(title: &str, date: &str) -> EventDraft {
        EventDraft {
            title: title.to_string(),
            date: date.to_string(),
            time_hm: Some("09:30".to_string()),
            color: EventColor::from_hex_or_default("#ffb83e"),
            reminder: Reminder::from_str_or_default("2 hours before"),
            recurrence: Recurrence::from_str_or_default("none"),
            notes: "Initial notes".to_string(),
        }
    }

    #[test]
    fn fresh_install_schema_and_crud() {
        let dir = tempdir().expect("create temp dir");
        let db_path = dir.path().join("native").join("countdown.db");
        let mut db = Database::open_at(&db_path).expect("open fresh file db");

        assert_eq!(db.path(), Some(db_path.as_path()));
        assert_eq!(db.data_dir(), Some(dir.path().join("native")));
        assert_eq!(
            read_user_version(&db.conn).expect("read user_version"),
            CURRENT_SCHEMA_VERSION
        );

        let created = db
            .add_event(&sample_draft("Product Launch", "2027-05-01"))
            .expect("add event");
        assert_eq!(created.title, "Product Launch");
        assert_eq!(created.date, "2027-05-01");
        assert_eq!(created.time_hm.as_deref(), Some("09:30"));
        assert!(!created.celebrated);
        assert!(!created.notified);
        assert!(!created.created_at.is_empty());
        assert!(!created.updated_at.is_empty());

        let fetched = db
            .get_event(created.id)
            .expect("get event")
            .expect("event exists");
        assert_eq!(fetched.id, created.id);
        assert_eq!(db.list_events().expect("list events").len(), 1);

        // Celebrate and un-celebrate both work.
        let celebrated = db
            .set_celebrated(created.id, true)
            .expect("celebrate event");
        assert!(celebrated.celebrated);
        let uncelebrated = db
            .set_celebrated(created.id, false)
            .expect("un-celebrate event");
        assert!(!uncelebrated.celebrated);

        // Duplicate creates a clean uncelebrated, unnotified copy.
        db.set_celebrated(created.id, true).expect("re-celebrate");
        db.mark_notified(created.id, true).expect("mark notified");
        let copy = db.duplicate_event(created.id).expect("duplicate event");
        assert_ne!(copy.id, created.id);
        assert_eq!(copy.title, "Product Launch (Copy)");
        assert!(!copy.celebrated);
        assert!(!copy.notified);

        // Advance recurring event updates date and resets notified + celebrated.
        let advanced = db
            .advance_recurring_event(created.id, "2028-05-01")
            .expect("advance recurring event");
        assert_eq!(advanced.date, "2028-05-01");
        assert!(!advanced.celebrated);
        assert!(!advanced.notified);

        // Widget CRUD + size/opacity clamping + bounds update + removal.
        let widget = WidgetRecord {
            event_id: created.id,
            x: 150,
            y: 220,
            width: 50.0,
            height: 999.0,
            layer: WidgetLayer::from_str_or_default("floating"),
            style: WidgetStyle::from_str_or_default("solid"),
            opacity: 0.2,
            placement_json: Some("{\"monitor\":0}".to_string()),
        };
        db.upsert_widget(&widget).expect("upsert widget");
        let stored = db
            .get_widget(created.id)
            .expect("get widget")
            .expect("widget exists");
        let (expected_w, expected_h) = clamp_widget_size(50.0, 999.0);
        assert_eq!(stored.width, expected_w);
        assert_eq!(stored.height, expected_h);
        assert!((stored.opacity - MIN_WIDGET_OPACITY).abs() < 0.001);
        assert_eq!(stored.placement_json.as_deref(), Some("{\"monitor\":0}"));

        db.update_widget_bounds(created.id, 320, 410, 300.0, 200.0, Some("{\"monitor\":1}"))
            .expect("update widget bounds");
        let moved = db
            .get_widget(created.id)
            .expect("get moved widget")
            .expect("moved widget exists");
        assert_eq!(moved.x, 320);
        assert_eq!(moved.y, 410);
        assert_eq!(moved.width, 300.0);
        assert_eq!(moved.height, 200.0);
        assert_eq!(moved.placement_json.as_deref(), Some("{\"monitor\":1}"));
        assert_eq!(db.list_widgets().expect("list widgets").len(), 1);

        // Upserting a widget for a nonexistent event must fail.
        let orphan = WidgetRecord {
            event_id: 999_999,
            ..stored
        };
        assert!(db.upsert_widget(&orphan).is_err());

        db.remove_widget(created.id).expect("remove widget");
        assert!(db.get_widget(created.id).expect("get removed").is_none());
        assert_eq!(db.cleanup_orphaned_widgets().expect("cleanup"), 0);

        db.checkpoint_and_close();
    }

    #[test]
    fn legacy_electron_v0_wal_migration_and_schema_upgrade() {
        let dir = tempdir().expect("create temp dir");
        let legacy_path = dir.path().join("legacy").join("countdown.db");
        let target_path = dir.path().join("native").join("countdown.db");
        std::fs::create_dir_all(legacy_path.parent().unwrap()).expect("create legacy dir");

        // Build a genuine legacy Electron v0 database in WAL mode with:
        // - `events` missing `notified`
        // - `widgets` having `width` but missing `height` (classic Electron single-try bug)
        // - NULL color, reminder, celebrated, widget x
        // - an orphaned widget row referencing nonexistent event 9999
        // - uncheckpointed WAL sidecar writes while legacy connection remains open
        let legacy_conn = Connection::open(&legacy_path).expect("open legacy db");
        legacy_conn
            .execute_batch(
                "PRAGMA journal_mode = WAL;
                 PRAGMA wal_autocheckpoint = 0;
                 CREATE TABLE events (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    title TEXT NOT NULL,
                    date TEXT NOT NULL,
                    color TEXT DEFAULT '#ffb83e',
                    reminder TEXT DEFAULT '2 hours before',
                    celebrated INTEGER DEFAULT 0,
                    created_at TEXT DEFAULT (datetime('now'))
                 );
                 CREATE TABLE widgets (
                    event_id INTEGER PRIMARY KEY,
                    x INTEGER,
                    y INTEGER,
                    width INTEGER DEFAULT 220
                 );
                 CREATE TABLE settings (
                    key TEXT PRIMARY KEY,
                    value TEXT
                 );",
            )
            .expect("init legacy v0 schema");

        legacy_conn
            .execute(
                "INSERT INTO events (id, title, date, color, reminder, celebrated, created_at)
                 VALUES (1, 'Legacy Event', '2027-06-15', NULL, NULL, NULL, '2026-01-10 12:00:00')",
                [],
            )
            .expect("insert legacy event 1");
        legacy_conn
            .execute(
                "INSERT INTO widgets (event_id, x, y, width) VALUES (1, NULL, 240, 220)",
                [],
            )
            .expect("insert legacy widget 1");
        legacy_conn
            .execute(
                "INSERT INTO widgets (event_id, x, y, width) VALUES (9999, 50, 60, 200)",
                [],
            )
            .expect("insert orphan widget");
        legacy_conn
            .execute(
                "INSERT INTO settings (key, value) VALUES ('termsAccepted', 'true'), ('autoStart', 'false')",
                [],
            )
            .expect("insert legacy settings");

        // Second committed write residing in the `-wal` sidecar (not yet checkpointed).
        legacy_conn
            .execute(
                "INSERT INTO events (id, title, date, color, reminder, celebrated)
                 VALUES (2, 'WAL Sidecar Event', '2027-08-20', '#ff8105', '1 day before', 0)",
                [],
            )
            .expect("insert wal sidecar event");

        let wal_path = legacy_path.with_file_name("countdown.db-wal");
        assert!(
            wal_path.exists(),
            "expected legacy WAL sidecar file to exist"
        );
        assert!(
            std::fs::metadata(&wal_path).expect("wal metadata").len() > 0,
            "expected non-empty WAL sidecar prior to migration"
        );

        let migrated =
            migrate_legacy_db_file(&legacy_path, &target_path).expect("migrate legacy db");
        assert!(migrated);
        drop(legacy_conn);

        // Legacy file remains untouched as backup, and second migration is a no-op.
        assert!(legacy_path.exists());
        assert!(!migrate_legacy_db_file(&legacy_path, &target_path).expect("idempotent migrate"));

        let mut db = Database::open_at(&target_path).expect("open migrated db");
        assert_eq!(
            read_user_version(&db.conn).expect("user_version after migration"),
            CURRENT_SCHEMA_VERSION
        );

        let events = db.list_events().expect("list migrated events");
        assert_eq!(events.len(), 2);

        let ev1 = events.iter().find(|e| e.id == 1).expect("legacy event 1");
        assert_eq!(ev1.title, "Legacy Event");
        assert!(ev1.color.as_hex().eq_ignore_ascii_case(DEFAULT_COLOR_HEX));
        assert_eq!(ev1.reminder.as_str(), DEFAULT_REMINDER_STR);
        assert_eq!(ev1.recurrence.as_str(), "none");
        assert_eq!(ev1.notes, "");
        assert!(!ev1.celebrated);
        assert!(!ev1.notified);
        assert_eq!(ev1.updated_at, "2026-01-10 12:00:00");

        let ev2 = events
            .iter()
            .find(|e| e.id == 2)
            .expect("WAL sidecar event 2 must survive migration");
        assert_eq!(ev2.title, "WAL Sidecar Event");
        assert_eq!(ev2.date, "2027-08-20");
        assert!(ev2.color.as_hex().eq_ignore_ascii_case("#ff8105"));
        assert_eq!(ev2.reminder.as_str(), "1 day before");
        assert!(!ev2.updated_at.is_empty());

        // Orphan widget 9999 was removed and widget 1 got defaulted x + independent height.
        let widgets = db.list_widgets().expect("list migrated widgets");
        assert_eq!(widgets.len(), 1);
        let w1 = &widgets[0];
        assert_eq!(w1.event_id, 1);
        assert_eq!(w1.x, 120);
        assert_eq!(w1.y, 240);
        assert_eq!(w1.width, 220.0);
        assert_eq!(w1.height, DEFAULT_WIDGET_HEIGHT);
        assert_eq!(w1.layer.as_str(), "floating");
        assert_eq!(w1.style.as_str(), "solid");
        assert!((w1.opacity - DEFAULT_WIDGET_OPACITY).abs() < 0.001);

        // Legacy settings preserved.
        let settings = db.load_settings().expect("load migrated settings");
        assert!(settings.terms_accepted);
        assert!(!settings.auto_start);

        // Rebuilt widgets table enforces FK ON DELETE CASCADE.
        db.delete_event(1).expect("delete migrated event 1");
        assert!(db.get_widget(1).expect("widget cascaded").is_none());

        db.checkpoint_and_close();
    }

    #[test]
    fn smart_update_event_notified_preservation_and_reset() {
        let mut db = Database::open_in_memory().expect("open in-memory db");
        let created = db
            .add_event(&sample_draft("Exam", "2027-09-10"))
            .expect("add event");
        db.mark_notified(created.id, true).expect("mark notified");

        // Editing title, color, and notes MUST preserve notified = true.
        let cosmetic_edit = EventDraft {
            title: "Final Exam".to_string(),
            date: created.date.clone(),
            time_hm: created.time_hm.clone(),
            color: EventColor::from_hex_or_default("#fa520f"),
            reminder: created.reminder,
            recurrence: created.recurrence,
            notes: "Bring calculator".to_string(),
        };
        let after_cosmetic = db
            .update_event(created.id, &cosmetic_edit)
            .expect("cosmetic update");
        assert!(after_cosmetic.notified);
        assert_eq!(after_cosmetic.title, "Final Exam");
        assert_eq!(after_cosmetic.notes, "Bring calculator");

        // Changing date resets notified = false.
        let date_edit = EventDraft {
            date: "2027-09-12".to_string(),
            ..cosmetic_edit.clone()
        };
        let after_date = db
            .update_event(created.id, &date_edit)
            .expect("date update");
        assert!(!after_date.notified);

        // Re-mark notified, then verify changing time_hm resets notified.
        db.mark_notified(created.id, true)
            .expect("re-mark notified");
        let time_edit = EventDraft {
            time_hm: Some("14:00".to_string()),
            ..date_edit.clone()
        };
        let after_time = db
            .update_event(created.id, &time_edit)
            .expect("time update");
        assert!(!after_time.notified);

        // Re-mark notified, then verify changing reminder resets notified.
        db.mark_notified(created.id, true)
            .expect("re-mark notified");
        let reminder_edit = EventDraft {
            reminder: Reminder::from_str_or_default("1 day before"),
            ..time_edit.clone()
        };
        let after_reminder = db
            .update_event(created.id, &reminder_edit)
            .expect("reminder update");
        assert!(!after_reminder.notified);

        // Re-mark notified, then verify changing recurrence resets notified.
        db.mark_notified(created.id, true)
            .expect("re-mark notified");
        let recurrence_edit = EventDraft {
            recurrence: Recurrence::from_str_or_default("yearly"),
            ..reminder_edit
        };
        let after_recurrence = db
            .update_event(created.id, &recurrence_edit)
            .expect("recurrence update");
        assert!(!after_recurrence.notified);
    }

    #[test]
    fn cascade_delete_and_restore_undo_round_trip() {
        let mut db = Database::open_in_memory().expect("open in-memory db");
        let created = db
            .add_event(&sample_draft("Anniversary", "2027-11-20"))
            .expect("add event");
        db.mark_notified(created.id, true).expect("mark notified");

        let pinned = WidgetRecord {
            event_id: created.id,
            x: 420,
            y: 180,
            width: 280.0,
            height: 180.0,
            layer: WidgetLayer::from_str_or_default("desktop"),
            style: WidgetStyle::from_str_or_default("solid"),
            opacity: 0.88,
            placement_json: Some("{\"x\":420,\"y\":180}".to_string()),
        };
        db.upsert_widget(&pinned).expect("pin widget");

        let snapshot = db
            .delete_event(created.id)
            .expect("delete event")
            .expect("snapshot returned");
        assert_eq!(snapshot.event.id, created.id);
        assert!(snapshot.event.notified);
        assert!(snapshot.widget.is_some());

        // Event and cascaded widget are both gone.
        assert!(db.get_event(created.id).expect("check deleted").is_none());
        assert!(db.get_widget(created.id).expect("check cascaded").is_none());
        assert!(
            db.delete_event(created.id)
                .expect("delete nonexistent")
                .is_none()
        );

        // 1-click Undo restores both original event ID and its widget.
        let restored = db.restore_event(&snapshot).expect("restore snapshot");
        assert_eq!(restored.id, created.id);
        assert_eq!(restored.title, "Anniversary");
        assert!(restored.notified);

        let restored_widget = db
            .get_widget(restored.id)
            .expect("fetch restored widget")
            .expect("widget restored");
        assert_eq!(restored_widget.x, 420);
        assert_eq!(restored_widget.y, 180);
        assert_eq!(restored_widget.width, 280.0);
        assert_eq!(restored_widget.height, 180.0);
        assert_eq!(restored_widget.layer.as_str(), "desktop");
        assert!((restored_widget.opacity - 0.88).abs() < 0.001);
        assert_eq!(
            restored_widget.placement_json.as_deref(),
            Some("{\"x\":420,\"y\":180}")
        );

        // Restoring again when original ID is already taken allocates a new ID and re-attaches widget.
        let restored_copy = db
            .restore_event(&snapshot)
            .expect("restore snapshot with new id");
        assert_ne!(restored_copy.id, created.id);
        assert!(
            db.get_widget(restored_copy.id)
                .expect("fetch new widget")
                .is_some()
        );
    }

    #[test]
    fn settings_load_save_and_raw_round_trip() {
        let mut db = Database::open_in_memory().expect("open in-memory db");

        // Verify defaults on empty settings table.
        let defaults = db.load_settings().expect("load default settings");
        assert!(defaults.auto_start);
        assert!(!defaults.terms_accepted);
        assert!(!defaults.privacy_accepted);
        assert!(defaults.menubar_countdown);
        assert!((defaults.widget_opacity - DEFAULT_WIDGET_OPACITY).abs() < 0.001);

        // Save custom settings and verify full round-trip.
        let custom = AppSettings {
            auto_start: false,
            terms_accepted: true,
            privacy_accepted: true,
            theme: ThemeMode::from_str_or_default("dark"),
            default_reminder: Reminder::from_str_or_default("1 day before"),
            default_widget_layer: WidgetLayer::from_str_or_default("desktop"),
            default_widget_style: WidgetStyle::from_str_or_default("solid"),
            widget_opacity: 0.82,
            menubar_countdown: false,
            sort_order: SortOrder::from_str_or_default("title"),
        };
        db.save_settings(&custom).expect("save settings");

        let loaded = db.load_settings().expect("reload settings");
        assert_eq!(loaded.auto_start, custom.auto_start);
        assert_eq!(loaded.terms_accepted, custom.terms_accepted);
        assert_eq!(loaded.privacy_accepted, custom.privacy_accepted);
        assert_eq!(loaded.theme.as_str(), custom.theme.as_str());
        assert_eq!(
            loaded.default_reminder.as_str(),
            custom.default_reminder.as_str()
        );
        assert_eq!(
            loaded.default_widget_layer.as_str(),
            custom.default_widget_layer.as_str()
        );
        assert_eq!(
            loaded.default_widget_style.as_str(),
            custom.default_widget_style.as_str()
        );
        assert!((loaded.widget_opacity - 0.82).abs() < 0.001);
        assert_eq!(loaded.menubar_countdown, custom.menubar_countdown);
        assert_eq!(loaded.sort_order.as_str(), custom.sort_order.as_str());

        // Raw setting helpers and clamping.
        db.set_raw_setting("customKey", "customValue")
            .expect("set raw setting");
        assert_eq!(
            db.get_raw_setting("customKey").expect("get raw setting"),
            Some("customValue".to_string())
        );
        assert_eq!(db.get_raw_setting("missingKey").expect("get missing"), None);

        db.set_raw_setting("widgetOpacity", "0.10")
            .expect("set low opacity");
        let clamped = db.load_settings().expect("load clamped opacity");
        assert!((clamped.widget_opacity - MIN_WIDGET_OPACITY).abs() < 0.001);
    }
}
