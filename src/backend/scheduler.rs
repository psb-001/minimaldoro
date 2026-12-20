use chrono::{DateTime, Local, NaiveDate};

use crate::domain::date::{
    EventTiming, calendar_days_between, compute_timing, effective_date, format_event_date,
    is_reminder_due, next_local_midnight, parse_date, reminder_trigger_time,
};
use crate::domain::{Event, Recurrence, Reminder};

/// Grace window (in hours) after a reminder trigger during which wake-from-sleep catch-up fires.
pub const REMINDER_GRACE_HOURS: i64 = 12;

/// Maximum Unicode character length for event titles in the menu bar summary before truncation.
const MENUBAR_TITLE_MAX_CHARS: usize = 16;

/// Minimum lead time (in milliseconds) for the next scheduled wakeup to prevent spin loops.
const MIN_WAKE_LEAD_MS: i64 = 1_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueNotification {
    pub event_id: i64,
    pub title: String,
    pub subtitle: String,
    pub body: String,
}

/// Evaluates all events and returns human-friendly notifications for reminders currently due.
pub fn evaluate_due_reminders(events: &[Event], now: DateTime<Local>) -> Vec<DueNotification> {
    let today = now.date_naive();
    let mut due = Vec::new();

    for event in events {
        if !is_reminder_due(event, now, REMINDER_GRACE_HOURS) {
            continue;
        }

        let notification = if event.reminder == Reminder::AtTimeOfEvent {
            DueNotification {
                event_id: event.id,
                title: format!("{} is here!", event.title),
                subtitle: "Happening now".to_string(),
                body: format!("Your countdown for {} has arrived.", event.title),
            }
        } else {
            let reminder_label = event.reminder.as_str();
            let reminder_lower = reminder_label.to_lowercase();
            let formatted_date = format_notification_date(event, today);
            DueNotification {
                event_id: event.id,
                title: event.title.clone(),
                subtitle: reminder_label.to_string(),
                body: format!("Coming up {reminder_lower} ({formatted_date})."),
            }
        };

        due.push(notification);
    }

    due
}

/// Computes the next wall-clock wake timestamp (Unix ms) across midnight and upcoming reminders.
pub fn next_wake_unix_ms(events: &[Event], now: DateTime<Local>) -> i64 {
    let mut best = next_local_midnight(now).timestamp_millis();
    let today = now.date_naive();

    for event in events {
        if event.celebrated || event.notified {
            continue;
        }
        if let Some(trigger) = reminder_trigger_time(event, today)
            && trigger > now
        {
            best = best.min(trigger.timestamp_millis());
        }
    }

    let min_wake = now.timestamp_millis().saturating_add(MIN_WAKE_LEAD_MS);
    best.max(min_wake)
}

/// Computes the compact menu bar / tray countdown summary for the nearest upcoming or today event.
pub fn compute_menubar_summary(events: &[Event], today: NaiveDate) -> Option<String> {
    let mut best: Option<(i64, &str, i64, &Event)> = None;

    for event in events {
        if event.celebrated {
            continue;
        }
        let Some(eff_date) = effective_date(event, today) else {
            continue;
        };
        let days_left = calendar_days_between(today, eff_date);
        if days_left < 0 {
            continue;
        }

        let time_key = event.time_hm.as_deref().unwrap_or("");
        let candidate_key = (days_left, time_key, event.id);
        let is_better = match best {
            None => true,
            Some((best_days, best_time, best_id, _)) => {
                candidate_key < (best_days, best_time, best_id)
            }
        };

        if is_better {
            best = Some((days_left, time_key, event.id, event));
        }
    }

    let (days_left, _, _, event) = best?;
    let title = truncate_title(&event.title, MENUBAR_TITLE_MAX_CHARS);
    if days_left == 0 {
        Some(format!("Today · {title}"))
    } else {
        Some(format!("{days_left}d · {title}"))
    }
}

/// Counts non-celebrated events whose timing is `Today` or `Urgent` (0..=3 days remaining).
pub fn urgent_and_today_count(events: &[Event], today: NaiveDate) -> u32 {
    let count = events
        .iter()
        .filter(|event| {
            !event.celebrated
                && matches!(
                    compute_timing(event, today, None),
                    EventTiming::Today { .. } | EventTiming::Urgent { .. }
                )
        })
        .count();

    u32::try_from(count).unwrap_or(u32::MAX)
}

/// Returns `(event_id, new_effective_date_iso)` for non-celebrated recurring events whose stored
/// raw date is strictly before `today`, so callers can persist the rolled date and reset `notified`.
pub fn events_needing_recurrence_roll(events: &[Event], today: NaiveDate) -> Vec<(i64, String)> {
    let mut rolled = Vec::new();

    for event in events {
        if event.celebrated || event.recurrence == Recurrence::None {
            continue;
        }

        let Some(raw_date) = parse_date(event.date.trim()) else {
            continue;
        };
        if raw_date >= today {
            continue;
        }

        if let Some(next_date) = effective_date(event, today)
            && next_date > raw_date
        {
            rolled.push((event.id, next_date.format("%Y-%m-%d").to_string()));
        }
    }

    rolled
}

fn format_notification_date(event: &Event, today: NaiveDate) -> String {
    match effective_date(event, today) {
        Some(date) => format_event_date(date, today, event.time_hm.as_deref()),
        None => event.date.clone(),
    }
}

fn truncate_title(title: &str, max_chars: usize) -> String {
    let trimmed = title.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let prefix: String = trimmed.chars().take(max_chars).collect();
    format!("{}…", prefix.trim_end())
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, TimeZone};

    use super::*;
    use crate::domain::EventColor;

    fn local_dt(y: i32, m: u32, d: u32, hh: u32, mm: u32, ss: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(y, m, d, hh, mm, ss)
            .earliest()
            .expect("valid local datetime")
    }

    fn make_event(
        id: i64,
        title: &str,
        date: &str,
        time_hm: Option<&str>,
        reminder: Reminder,
        recurrence: Recurrence,
    ) -> Event {
        Event {
            id,
            title: title.to_string(),
            date: date.to_string(),
            time_hm: time_hm.map(ToOwned::to_owned),
            color: EventColor::from_hex_or_default("#ffb83e"),
            reminder,
            recurrence,
            notes: String::new(),
            celebrated: false,
            notified: false,
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn at_time_of_event_reminder_fires_with_arrived_copy() {
        let event = make_event(
            1,
            "Launch",
            "2026-06-15",
            Some("14:00"),
            Reminder::AtTimeOfEvent,
            Recurrence::None,
        );
        let now = local_dt(2026, 6, 15, 14, 5, 0);

        let due = evaluate_due_reminders(&[event], now);
        assert_eq!(
            due,
            vec![DueNotification {
                event_id: 1,
                title: "Launch is here!".to_string(),
                subtitle: "Happening now".to_string(),
                body: "Your countdown for Launch has arrived.".to_string(),
            }]
        );
    }

    #[test]
    fn pre_event_reminder_fires_and_respects_12h_sleep_catchup_window() {
        let event = make_event(
            2,
            "Demo Day",
            "2026-06-15",
            Some("14:00"),
            Reminder::from_str_or_default("2 hours before"),
            Recurrence::None,
        );
        // Trigger is 2026-06-15 12:00 local time.
        let trigger = reminder_trigger_time(&event, NaiveDate::from_ymd_opt(2026, 6, 15).unwrap())
            .expect("trigger must exist");

        // Before trigger -> not due.
        let before = trigger - Duration::minutes(1);
        assert!(evaluate_due_reminders(std::slice::from_ref(&event), before).is_empty());

        // 6 hours after trigger (sleep catch-up inside 12h grace window) -> due!
        let catchup = trigger + Duration::hours(6);
        let due = evaluate_due_reminders(std::slice::from_ref(&event), catchup);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].event_id, 2);
        assert_eq!(due[0].title, "Demo Day");
        assert_eq!(due[0].subtitle, event.reminder.as_str());
        assert_eq!(
            due[0].body,
            format!(
                "Coming up {} (Jun 15 · 14:00).",
                event.reminder.as_str().to_lowercase()
            )
        );

        // 12 hours and 1 minute after trigger -> expired outside grace window.
        let expired = trigger + Duration::hours(REMINDER_GRACE_HOURS) + Duration::minutes(1);
        assert!(evaluate_due_reminders(std::slice::from_ref(&event), expired).is_empty());

        // Already notified or celebrated -> never fires again.
        let mut notified_event = event.clone();
        notified_event.notified = true;
        assert!(evaluate_due_reminders(&[notified_event], catchup).is_empty());

        let mut celebrated_event = event;
        celebrated_event.celebrated = true;
        assert!(evaluate_due_reminders(&[celebrated_event], catchup).is_empty());
    }

    #[test]
    fn next_wake_picks_earliest_between_midnight_and_future_reminders() {
        let now = local_dt(2026, 6, 15, 10, 0, 0);
        let midnight_ms = next_local_midnight(now).timestamp_millis();

        // No events -> wakes at next local midnight.
        assert_eq!(next_wake_unix_ms(&[], now), midnight_ms);

        // Future reminder today at 14:00 (AtTimeOfEvent) -> earlier than midnight.
        let today_event = make_event(
            1,
            "Standup",
            "2026-06-15",
            Some("14:00"),
            Reminder::AtTimeOfEvent,
            Recurrence::None,
        );
        let today_trigger_ms = reminder_trigger_time(&today_event, now.date_naive())
            .expect("trigger")
            .timestamp_millis();
        assert_eq!(
            next_wake_unix_ms(std::slice::from_ref(&today_event), now),
            today_trigger_ms
        );

        // If today's event is already notified or celebrated, falls back to midnight.
        let mut notified = today_event.clone();
        notified.notified = true;
        assert_eq!(next_wake_unix_ms(&[notified], now), midnight_ms);

        let mut celebrated = today_event.clone();
        celebrated.celebrated = true;
        assert_eq!(next_wake_unix_ms(&[celebrated], now), midnight_ms);

        // Reminder tomorrow afternoon is later than tonight's midnight -> wakes at midnight.
        let tomorrow_event = make_event(
            2,
            "Tomorrow",
            "2026-06-16",
            Some("15:00"),
            Reminder::AtTimeOfEvent,
            Recurrence::None,
        );
        assert_eq!(next_wake_unix_ms(&[tomorrow_event], now), midnight_ms);

        // Enforces minimum +1000ms lead time when the next trigger is < 1s away.
        let today_trigger = reminder_trigger_time(&today_event, now.date_naive()).expect("trigger");
        let just_before_trigger = today_trigger - Duration::milliseconds(200);
        assert_eq!(
            next_wake_unix_ms(&[today_event], just_before_trigger),
            just_before_trigger.timestamp_millis() + MIN_WAKE_LEAD_MS
        );
    }

    #[test]
    fn menubar_summary_selects_nearest_and_truncates_utf8_and_emoji_safely() {
        let today = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();

        // Empty or only celebrated/past -> None.
        assert_eq!(compute_menubar_summary(&[], today), None);
        let mut celebrated_today = make_event(
            1,
            "Done",
            "2026-06-15",
            None,
            Reminder::None,
            Recurrence::None,
        );
        celebrated_today.celebrated = true;
        let past_event = make_event(
            2,
            "Yesterday",
            "2026-06-14",
            None,
            Reminder::None,
            Recurrence::None,
        );
        assert_eq!(
            compute_menubar_summary(&[celebrated_today, past_event], today),
            None
        );

        // Picks nearest upcoming event (3d over 10d).
        let far = make_event(
            3,
            "Conference",
            "2026-06-25",
            None,
            Reminder::None,
            Recurrence::None,
        );
        let near = make_event(
            4,
            "Launch",
            "2026-06-18",
            None,
            Reminder::None,
            Recurrence::None,
        );
        assert_eq!(
            compute_menubar_summary(&[far, near.clone()], today),
            Some("3d · Launch".to_string())
        );

        // Today event wins over 3d event.
        let today_ev = make_event(
            5,
            "Ship v2",
            "2026-06-15",
            None,
            Reminder::None,
            Recurrence::None,
        );
        assert_eq!(
            compute_menubar_summary(&[near, today_ev], today),
            Some("Today · Ship v2".to_string())
        );

        // Exact 16-char title is preserved without ellipsis.
        let exact_16 = make_event(
            6,
            "1234567890123456",
            "2026-06-16",
            None,
            Reminder::None,
            Recurrence::None,
        );
        assert_eq!(
            compute_menubar_summary(&[exact_16], today),
            Some("1d · 1234567890123456".to_string())
        );

        // Long emoji & UTF-8 title is truncated by Unicode scalar values, never panicking.
        let emoji_event = make_event(
            7,
            "🚀🎉🔥✨🌟💫🎯🏆🎸🎨🎭🎬🎤🎧🎹🥁EXTRA",
            "2026-06-15",
            None,
            Reminder::None,
            Recurrence::None,
        );
        assert_eq!(
            compute_menubar_summary(&[emoji_event], today),
            Some("Today · 🚀🎉🔥✨🌟💫🎯🏆🎸🎨🎭🎬🎤🎧🎹🥁…".to_string())
        );

        let cjk_event = make_event(
            8,
            "日本語カウントダウンイベント予定表の長いタイトル",
            "2026-06-17",
            None,
            Reminder::None,
            Recurrence::None,
        );
        assert_eq!(
            compute_menubar_summary(&[cjk_event], today),
            Some("2d · 日本語カウントダウンイベント予定…".to_string())
        );
    }

    #[test]
    fn urgent_and_today_count_only_counts_active_0_to_3_days() {
        let today = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();
        let mut celebrated_today = make_event(
            1,
            "Done Today",
            "2026-06-15",
            None,
            Reminder::None,
            Recurrence::None,
        );
        celebrated_today.celebrated = true;

        let events = vec![
            celebrated_today,
            make_event(
                2,
                "Past",
                "2026-06-14",
                None,
                Reminder::None,
                Recurrence::None,
            ),
            make_event(
                3,
                "Today",
                "2026-06-15",
                None,
                Reminder::None,
                Recurrence::None,
            ),
            make_event(
                4,
                "Tomorrow",
                "2026-06-16",
                None,
                Reminder::None,
                Recurrence::None,
            ),
            make_event(
                5,
                "Three Days",
                "2026-06-18",
                None,
                Reminder::None,
                Recurrence::None,
            ),
            make_event(
                6,
                "Four Days",
                "2026-06-19",
                None,
                Reminder::None,
                Recurrence::None,
            ),
        ];

        assert_eq!(urgent_and_today_count(&events, today), 3);
    }

    #[test]
    fn recurrence_roll_identifies_past_active_recurring_events_only() {
        let today = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();

        let mut celebrated_yearly = make_event(
            1,
            "Done Yearly",
            "2025-05-01",
            None,
            Reminder::None,
            Recurrence::Yearly,
        );
        celebrated_yearly.celebrated = true;

        let events = vec![
            celebrated_yearly,
            make_event(
                2,
                "Non-recurring past",
                "2026-06-01",
                None,
                Reminder::None,
                Recurrence::None,
            ),
            make_event(
                3,
                "Monthly today",
                "2026-06-15",
                None,
                Reminder::None,
                Recurrence::Monthly,
            ),
            make_event(
                4,
                "Yearly future",
                "2026-12-25",
                None,
                Reminder::None,
                Recurrence::Yearly,
            ),
            make_event(
                5,
                "Monthly past",
                "2026-05-10",
                None,
                Reminder::None,
                Recurrence::Monthly,
            ),
            make_event(
                6,
                "Yearly past",
                "2025-06-10",
                None,
                Reminder::None,
                Recurrence::Yearly,
            ),
        ];

        let rolled = events_needing_recurrence_roll(&events, today);
        assert_eq!(
            rolled,
            vec![(5, "2026-07-10".to_string()), (6, "2027-06-10".to_string())]
        );
    }
}
