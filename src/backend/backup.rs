use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::backend::db::Database;
use crate::domain::date::today_local;
use crate::domain::validation::validate_event_draft;
use crate::domain::{AppSettings, Event, EventColor, EventDraft, Recurrence, Reminder};

/// Current JSON backup bundle schema version.
pub const BACKUP_SCHEMA_VERSION: u32 = 2;

/// Maximum accepted backup JSON payload size (10 MiB).
pub const MAX_BACKUP_BYTES: usize = 10 * 1024 * 1024;

static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

fn default_color_hex() -> String {
    EventColor::from_hex_or_default("").as_hex().to_string()
}

fn default_reminder_str() -> String {
    Reminder::from_str_or_default("").as_str().to_string()
}

fn default_recurrence_str() -> String {
    Recurrence::from_str_or_default("").as_str().to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportedEvent {
    pub title: String,
    pub date: String,
    #[serde(default)]
    pub time_hm: Option<String>,
    #[serde(default = "default_color_hex")]
    pub color: String,
    #[serde(default = "default_reminder_str")]
    pub reminder: String,
    #[serde(default = "default_recurrence_str")]
    pub recurrence: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub celebrated: bool,
}

impl From<&Event> for ExportedEvent {
    fn from(event: &Event) -> Self {
        Self {
            title: event.title.clone(),
            date: event.date.clone(),
            time_hm: event.time_hm.clone(),
            color: event.color.as_hex().to_string(),
            reminder: event.reminder.as_str().to_string(),
            recurrence: event.recurrence.as_str().to_string(),
            notes: event.notes.clone(),
            celebrated: event.celebrated,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupBundle {
    pub schema_version: u32,
    #[serde(default)]
    pub app_version: String,
    #[serde(default)]
    pub exported_at: String,
    #[serde(default)]
    pub events: Vec<ExportedEvent>,
    #[serde(default)]
    pub settings: Option<AppSettings>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportSummary {
    pub imported: usize,
    pub skipped_duplicates: usize,
    pub invalid_entries: usize,
    pub settings_restored: bool,
}

/// Serializes events and optional app settings into a pretty-printed JSON backup bundle.
pub fn export_to_json(events: &[Event], settings: Option<&AppSettings>) -> Result<String, String> {
    let bundle = BackupBundle {
        schema_version: BACKUP_SCHEMA_VERSION,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        exported_at: Utc::now().to_rfc3339(),
        events: events.iter().map(ExportedEvent::from).collect(),
        settings: settings.cloned(),
    };

    serde_json::to_string_pretty(&bundle)
        .map_err(|err| format!("Failed to serialize backup JSON: {err}"))
}

/// Writes a JSON backup bundle atomically to `path` via a sibling temp file and rename.
pub fn export_to_file(
    path: &Path,
    events: &[Event],
    settings: Option<&AppSettings>,
) -> Result<(), String> {
    let payload = export_to_json(events, settings)?;

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|err| {
            format!(
                "Failed to create backup directory '{}': {err}",
                parent.display()
            )
        })?;
    }

    let (tmp_path, mut tmp_file) = create_sibling_temp_file(path)?;
    let write_result = (|| -> std::io::Result<()> {
        tmp_file.write_all(payload.as_bytes())?;
        tmp_file.flush()?;
        let _ = tmp_file.sync_all();
        Ok(())
    })();

    // Close the file handle before renaming (required on Windows).
    drop(tmp_file);

    if let Err(err) = write_result {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "Failed to write temporary backup file for '{}': {err}",
            path.display()
        ));
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "Failed to finalize backup file '{}': {err}",
            path.display()
        ));
    }

    Ok(())
}

/// Parses and validates a JSON backup payload, rejecting oversized or unsupported schema bundles.
pub fn parse_backup_json(raw: &str) -> Result<BackupBundle, String> {
    if raw.len() > MAX_BACKUP_BYTES {
        return Err(format!(
            "Backup payload exceeds maximum size of {} bytes (got {} bytes)",
            MAX_BACKUP_BYTES,
            raw.len()
        ));
    }

    let bundle: BackupBundle =
        serde_json::from_str(raw).map_err(|err| format!("Invalid backup JSON: {err}"))?;

    validate_schema_version(bundle.schema_version)?;
    Ok(bundle)
}

/// Imports validated, non-duplicate events (and optionally settings) from a parsed backup bundle.
pub fn import_bundle_into_db(
    bundle: &BackupBundle,
    db: &mut Database,
    restore_settings: bool,
) -> Result<ImportSummary, String> {
    validate_schema_version(bundle.schema_version)?;

    let existing_events = db.list_events()?;
    let mut seen_keys: HashSet<(String, String, Option<String>)> = existing_events
        .iter()
        .map(|ev| dedup_key(&ev.title, &ev.date, ev.time_hm.as_deref()))
        .collect();

    let today = today_local();
    let mut summary = ImportSummary::default();

    for entry in &bundle.events {
        let draft = EventDraft {
            title: entry.title.clone(),
            date: entry.date.clone(),
            time_hm: entry.time_hm.clone(),
            color: EventColor::from_hex_or_default(&entry.color),
            reminder: Reminder::from_str_or_default(&entry.reminder),
            recurrence: Recurrence::from_str_or_default(&entry.recurrence),
            notes: entry.notes.clone(),
        };

        let validated = match validate_event_draft(&draft, true, today) {
            Ok(valid) => valid,
            Err(_) => {
                summary.invalid_entries += 1;
                continue;
            }
        };

        let key = dedup_key(
            &validated.title,
            &validated.date,
            validated.time_hm.as_deref(),
        );
        if seen_keys.contains(&key) {
            summary.skipped_duplicates += 1;
            continue;
        }

        let created = db.add_event(&validated)?;
        if entry.celebrated {
            db.set_celebrated(created.id, true)?;
        }

        seen_keys.insert(key);
        summary.imported += 1;
    }

    if restore_settings && let Some(settings) = &bundle.settings {
        db.save_settings(settings)?;
        summary.settings_restored = true;
    }

    Ok(summary)
}

/// Reads, validates, and imports a JSON backup file from disk into `db`.
pub fn import_from_file(
    path: &Path,
    db: &mut Database,
    restore_settings: bool,
) -> Result<ImportSummary, String> {
    let metadata = fs::metadata(path)
        .map_err(|err| format!("Failed to inspect backup file '{}': {err}", path.display()))?;
    if metadata.len() > MAX_BACKUP_BYTES as u64 {
        return Err(format!(
            "Backup file '{}' exceeds maximum size of {} bytes (got {} bytes)",
            path.display(),
            MAX_BACKUP_BYTES,
            metadata.len()
        ));
    }

    let raw = fs::read_to_string(path)
        .map_err(|err| format!("Failed to read backup file '{}': {err}", path.display()))?;
    let bundle = parse_backup_json(&raw)?;
    import_bundle_into_db(&bundle, db, restore_settings)
}

fn validate_schema_version(version: u32) -> Result<(), String> {
    if !(1..=BACKUP_SCHEMA_VERSION).contains(&version) {
        return Err(format!(
            "Unsupported backup schema version {version} (supported: 1..={BACKUP_SCHEMA_VERSION})"
        ));
    }
    Ok(())
}

fn dedup_key(title: &str, date: &str, time_hm: Option<&str>) -> (String, String, Option<String>) {
    let normalized_time = time_hm
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);
    (
        title.trim().to_lowercase(),
        date.trim().to_string(),
        normalized_time,
    )
}

fn create_sibling_temp_file(target: &Path) -> Result<(PathBuf, fs::File), String> {
    let parent = target.parent().unwrap_or_else(|| Path::new(""));
    let file_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("backup");
    let pid = std::process::id();

    for _ in 0..64 {
        let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp_name = format!(".{file_name}.tmp.{pid}.{seq}");
        let tmp_path = if parent.as_os_str().is_empty() {
            PathBuf::from(tmp_name)
        } else {
            parent.join(tmp_name)
        };

        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)
        {
            Ok(file) => return Ok((tmp_path, file)),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(format!(
                    "Failed to create temporary backup file for '{}': {err}",
                    target.display()
                ));
            }
        }
    }

    Err(format!(
        "Failed to allocate a unique temporary backup file for '{}'",
        target.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ThemeMode;
    use tempfile::tempdir;

    fn sample_event(
        id: i64,
        title: &str,
        date: &str,
        time_hm: Option<&str>,
        celebrated: bool,
    ) -> Event {
        Event {
            id,
            title: title.to_string(),
            date: date.to_string(),
            time_hm: time_hm.map(ToOwned::to_owned),
            color: EventColor::from_hex_or_default("#ffb83e"),
            reminder: Reminder::from_str_or_default("2 hours before"),
            recurrence: Recurrence::from_str_or_default("none"),
            notes: "Bring slides".to_string(),
            celebrated,
            notified: false,
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn export_and_parse_round_trip() {
        let events = vec![
            sample_event(1, "Product Launch", "2027-06-15", Some("09:30"), false),
            sample_event(2, "Old Milestone", "2024-03-01", None, true),
        ];
        let settings = AppSettings::default();

        let json = export_to_json(&events, Some(&settings)).expect("export should succeed");
        let parsed = parse_backup_json(&json).expect("parse should succeed");

        assert_eq!(parsed.schema_version, BACKUP_SCHEMA_VERSION);
        assert_eq!(parsed.app_version, env!("CARGO_PKG_VERSION"));
        assert!(!parsed.exported_at.is_empty());
        assert_eq!(parsed.events.len(), 2);
        assert_eq!(parsed.events[0].title, "Product Launch");
        assert_eq!(parsed.events[0].time_hm.as_deref(), Some("09:30"));
        assert!(!parsed.events[0].celebrated);
        assert_eq!(parsed.events[1].title, "Old Milestone");
        assert!(parsed.events[1].celebrated);
        assert!(parsed.settings.is_some());
    }

    #[test]
    fn parse_rejects_unsupported_schema_versions() {
        let v0 = r#"{"schema_version":0,"events":[]}"#;
        let err_v0 = parse_backup_json(v0).expect_err("version 0 must fail");
        assert!(err_v0.contains("Unsupported backup schema version"));

        let future = format!(
            r#"{{"schema_version":{},"events":[]}}"#,
            BACKUP_SCHEMA_VERSION + 1
        );
        let err_future = parse_backup_json(&future).expect_err("future version must fail");
        assert!(err_future.contains("Unsupported backup schema version"));
    }

    #[test]
    fn parse_rejects_oversized_payload() {
        let oversized = " ".repeat(MAX_BACKUP_BYTES + 1);
        let err = parse_backup_json(&oversized).expect_err("oversized payload must fail");
        assert!(err.contains("exceeds maximum size"));
    }

    #[test]
    fn parse_accepts_v1_minimal_backup() {
        let v1_json = r#"{
            "schema_version": 1,
            "events": [
                {
                    "title": "Legacy Event",
                    "date": "2026-08-10"
                }
            ]
        }"#;
        let bundle = parse_backup_json(v1_json).expect("v1 backup should parse");
        assert_eq!(bundle.schema_version, 1);
        assert_eq!(bundle.events.len(), 1);
        assert_eq!(bundle.events[0].title, "Legacy Event");
        assert_eq!(bundle.events[0].time_hm, None);
        assert!(!bundle.events[0].celebrated);
        assert!(bundle.settings.is_none());
    }

    #[test]
    fn file_export_import_dedup_invalid_and_celebrated_round_trip() {
        let dir = tempdir().expect("tempdir");
        let db_path = dir.path().join("test.db");
        let backup_path = dir.path().join("exports").join("minimaldoro-backup.json");

        let mut source_db = Database::open_at(&db_path).expect("open source db");
        let launch_draft = EventDraft {
            title: "Launch Day".to_string(),
            date: "2027-09-01".to_string(),
            time_hm: Some("14:00".to_string()),
            color: EventColor::from_hex_or_default("#ffb83e"),
            reminder: Reminder::from_str_or_default("2 hours before"),
            recurrence: Recurrence::from_str_or_default("yearly"),
            notes: "Release checklist".to_string(),
        };
        let past_draft = EventDraft {
            title: "Shipped v1".to_string(),
            date: "2025-01-15".to_string(),
            time_hm: None,
            color: EventColor::from_hex_or_default("#059669"),
            reminder: Reminder::from_str_or_default("none"),
            recurrence: Recurrence::from_str_or_default("none"),
            notes: "Milestone notes".to_string(),
        };

        let _ = source_db.add_event(&launch_draft).expect("add launch");
        let shipped = source_db.add_event(&past_draft).expect("add shipped");
        source_db
            .set_celebrated(shipped.id, true)
            .expect("mark celebrated");

        let exported_events = source_db.list_events().expect("list source events");
        let settings = AppSettings {
            theme: ThemeMode::Dark,
            menubar_countdown: false,
            ..AppSettings::default()
        };
        export_to_file(&backup_path, &exported_events, Some(&settings))
            .expect("export to file should succeed");
        assert!(backup_path.exists());

        // Import into a fresh database containing one existing duplicate (different case)
        let target_db_path = dir.path().join("target.db");
        let mut target_db = Database::open_at(&target_db_path).expect("open target db");
        let existing_dup = EventDraft {
            title: "launch day".to_string(),
            date: "2027-09-01".to_string(),
            time_hm: Some("14:00".to_string()),
            color: EventColor::from_hex_or_default("#ffb83e"),
            reminder: Reminder::from_str_or_default("none"),
            recurrence: Recurrence::from_str_or_default("none"),
            notes: String::new(),
        };
        target_db.add_event(&existing_dup).expect("add dup");

        let summary =
            import_from_file(&backup_path, &mut target_db, true).expect("import should succeed");
        assert_eq!(
            summary,
            ImportSummary {
                imported: 1,
                skipped_duplicates: 1,
                invalid_entries: 0,
                settings_restored: true,
            }
        );

        let restored_settings = target_db.load_settings().expect("load restored settings");
        assert_eq!(restored_settings.theme, ThemeMode::Dark);
        assert!(!restored_settings.menubar_countdown);

        let imported_events = target_db.list_events().expect("list target events");
        assert_eq!(imported_events.len(), 2);
        let restored_shipped = imported_events
            .iter()
            .find(|ev| ev.title == "Shipped v1")
            .expect("shipped event imported");
        assert!(
            restored_shipped.celebrated,
            "celebrated flag must be restored"
        );
        assert_eq!(restored_shipped.color, EventColor::Emerald);
        assert_eq!(restored_shipped.notes, "Milestone notes");

        // Re-importing with mixed invalid, intra-bundle duplicate, and distinct time_hm entry
        let mut bundle = parse_backup_json(&fs::read_to_string(&backup_path).expect("read"))
            .expect("parse bundle");
        bundle.events.push(ExportedEvent {
            title: "   ".to_string(),
            date: "2027-10-01".to_string(),
            time_hm: None,
            color: default_color_hex(),
            reminder: default_reminder_str(),
            recurrence: default_recurrence_str(),
            notes: String::new(),
            celebrated: false,
        });
        bundle.events.push(ExportedEvent {
            title: "Bad Date".to_string(),
            date: "not-a-date".to_string(),
            time_hm: None,
            color: default_color_hex(),
            reminder: default_reminder_str(),
            recurrence: default_recurrence_str(),
            notes: String::new(),
            celebrated: false,
        });
        bundle.events.push(ExportedEvent {
            title: "Launch Day".to_string(),
            date: "2027-09-01".to_string(),
            time_hm: Some("18:00".to_string()),
            color: default_color_hex(),
            reminder: default_reminder_str(),
            recurrence: default_recurrence_str(),
            notes: "Evening wrap-up".to_string(),
            celebrated: false,
        });
        bundle.events.push(ExportedEvent {
            title: "LAUNCH DAY".to_string(),
            date: "2027-09-01".to_string(),
            time_hm: Some("18:00".to_string()),
            color: default_color_hex(),
            reminder: default_reminder_str(),
            recurrence: default_recurrence_str(),
            notes: "Duplicate within bundle".to_string(),
            celebrated: false,
        });

        let summary2 =
            import_bundle_into_db(&bundle, &mut target_db, false).expect("second import");
        assert_eq!(
            summary2,
            ImportSummary {
                imported: 1,
                skipped_duplicates: 3,
                invalid_entries: 2,
                settings_restored: false,
            }
        );
    }
}
