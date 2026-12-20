use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
use serde::{Deserialize, Serialize};

use crate::domain::model::{Event, Recurrence, Reminder};

const URGENT_THRESHOLD_DAYS: i64 = 3;

const MONTH_ABBR: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EventTiming {
    Celebrated,
    Today {
        hours_left: Option<i64>,
        minutes_left: Option<i64>,
    },
    Urgent {
        days: i64,
    },
    Upcoming {
        days: i64,
    },
    Past {
        days_ago: i64,
    },
}

impl EventTiming {
    pub fn is_urgent(&self) -> bool {
        matches!(self, Self::Today { .. } | Self::Urgent { .. })
    }

    pub fn is_today(&self) -> bool {
        matches!(self, Self::Today { .. })
    }

    pub fn is_past(&self) -> bool {
        matches!(self, Self::Past { .. })
    }

    pub fn primary_number(&self) -> String {
        self.hero_figure()
    }

    pub fn hero_figure(&self) -> String {
        match self {
            Self::Celebrated => "Done".to_string(),
            Self::Today { .. } => "Today".to_string(),
            Self::Urgent { days } | Self::Upcoming { days } => days.to_string(),
            Self::Past { days_ago } => days_ago.to_string(),
        }
    }

    pub fn unit_label(&self) -> String {
        match self {
            Self::Celebrated => "Celebrated".to_string(),
            Self::Today {
                hours_left,
                minutes_left,
            } => match (hours_left, minutes_left) {
                (Some(h), Some(m)) if *h > 0 && *m > 0 => format!("In {h}h {m}m"),
                (Some(h), _) if *h > 0 => format!("In {h}h"),
                (_, Some(m)) if *m > 0 => format!("In {m}m"),
                _ => "Happening today".to_string(),
            },
            Self::Urgent { days } => {
                if *days == 1 {
                    "day left".to_string()
                } else {
                    "days left".to_string()
                }
            }
            Self::Upcoming { days } => {
                if *days == 1 {
                    "day remaining".to_string()
                } else {
                    "days remaining".to_string()
                }
            }
            Self::Past { days_ago } => {
                if *days_ago == 1 {
                    "day ago".to_string()
                } else {
                    "days ago".to_string()
                }
            }
        }
    }

    pub fn compact_badge(&self) -> String {
        match self {
            Self::Celebrated => "Done".to_string(),
            Self::Today { .. } => "Today".to_string(),
            Self::Urgent { days } | Self::Upcoming { days } => format!("{days}d"),
            Self::Past { days_ago } => format!("{days_ago}d ago"),
        }
    }
}

pub fn today_local() -> NaiveDate {
    Local::now().date_naive()
}

pub fn now_local() -> DateTime<Local> {
    Local::now()
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    let bytes = s.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes[0..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || !bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

pub fn parse_time(s: &str) -> Option<NaiveTime> {
    let bytes = s.as_bytes();
    if bytes.len() != 5
        || bytes[2] != b':'
        || !bytes[0..2].iter().all(u8::is_ascii_digit)
        || !bytes[3..5].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    NaiveTime::parse_from_str(s, "%H:%M").ok()
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn clamped_date(year: i32, month: u32, desired_day: u32) -> Option<NaiveDate> {
    let day = desired_day.min(days_in_month(year, month));
    NaiveDate::from_ymd_opt(year, month, day)
}

pub fn effective_date(event: &Event, today: NaiveDate) -> Option<NaiveDate> {
    let base = parse_date(&event.date)?;
    if event.celebrated || event.recurrence == Recurrence::None || base >= today {
        return Some(base);
    }

    match event.recurrence {
        Recurrence::None => Some(base),
        Recurrence::Yearly => {
            let candidate = clamped_date(today.year(), base.month(), base.day())?;
            if candidate >= today {
                Some(candidate)
            } else {
                let next_year = today.year().checked_add(1)?;
                clamped_date(next_year, base.month(), base.day())
            }
        }
        Recurrence::Monthly => {
            let candidate = clamped_date(today.year(), today.month(), base.day())?;
            if candidate >= today {
                Some(candidate)
            } else {
                let (next_year, next_month) = if today.month() == 12 {
                    (today.year().checked_add(1)?, 1)
                } else {
                    (today.year(), today.month() + 1)
                };
                clamped_date(next_year, next_month, base.day())
            }
        }
    }
}

pub fn calendar_days_between(today: NaiveDate, target: NaiveDate) -> i64 {
    (target - today).num_days()
}

pub fn compute_timing(
    event: &Event,
    today: NaiveDate,
    now: Option<DateTime<Local>>,
) -> EventTiming {
    if event.celebrated {
        return EventTiming::Celebrated;
    }

    let Some(target) = effective_date(event, today) else {
        return EventTiming::Past { days_ago: 0 };
    };

    let days = calendar_days_between(today, target);
    match days {
        ..0 => EventTiming::Past {
            days_ago: days.saturating_neg(),
        },
        0 => {
            let (hours_left, minutes_left) = now
                .zip(event.time_hm.as_deref())
                .and_then(|(now_dt, hm)| {
                    let event_dt = local_event_datetime(target, Some(hm))?;
                    let remaining_secs = (event_dt - now_dt).num_seconds();
                    if remaining_secs > 0 {
                        let total_mins = remaining_secs.saturating_add(59) / 60;
                        Some((Some(total_mins / 60), Some(total_mins % 60)))
                    } else {
                        None
                    }
                })
                .unwrap_or((None, None));
            EventTiming::Today {
                hours_left,
                minutes_left,
            }
        }
        1..=URGENT_THRESHOLD_DAYS => EventTiming::Urgent { days },
        _ => EventTiming::Upcoming { days },
    }
}

pub fn format_event_date(date: NaiveDate, today: NaiveDate, time_hm: Option<&str>) -> String {
    let month = MONTH_ABBR
        .get(date.month0() as usize)
        .copied()
        .unwrap_or("Jan");
    let day = date.day();

    let base = if date.year() == today.year() {
        format!("{month} {day}")
    } else {
        format!("{month} {day}, {}", date.year())
    };

    match time_hm.map(str::trim).filter(|s| !s.is_empty()) {
        Some(hm) => format!("{base} · {hm}"),
        None => base,
    }
}

fn resolve_local_datetime(ndt: NaiveDateTime) -> Option<DateTime<Local>> {
    if let Some(dt) = Local.from_local_datetime(&ndt).earliest() {
        return Some(dt);
    }
    // Handle nonexistent wall-clock times during DST spring-forward gaps by
    // advancing minute-by-minute up to 3 hours to the first valid local instant.
    for mins in 1..=180 {
        let candidate = Duration::try_minutes(mins)
            .and_then(|delta| ndt.checked_add_signed(delta))
            .and_then(|shifted| Local.from_local_datetime(&shifted).earliest());
        if let Some(dt) = candidate {
            return Some(dt);
        }
    }
    None
}

pub fn local_event_datetime(date: NaiveDate, time_hm: Option<&str>) -> Option<DateTime<Local>> {
    let time = match time_hm.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => parse_time(raw)?,
        None => NaiveTime::from_hms_opt(0, 0, 0)?,
    };
    resolve_local_datetime(NaiveDateTime::new(date, time))
}

pub fn reminder_trigger_time(event: &Event, today: NaiveDate) -> Option<DateTime<Local>> {
    if event.celebrated || event.reminder == Reminder::None {
        return None;
    }
    let offset_secs = event.reminder.offset_seconds()?;
    let target_date = effective_date(event, today)?;
    let event_dt = local_event_datetime(target_date, event.time_hm.as_deref())?;
    let offset = Duration::try_seconds(offset_secs)?;
    event_dt.checked_sub_signed(offset)
}

pub fn is_reminder_due(event: &Event, now: DateTime<Local>, grace_hours: i64) -> bool {
    if event.celebrated || event.notified || event.reminder == Reminder::None {
        return false;
    }
    let Some(trigger) = reminder_trigger_time(event, now.date_naive()) else {
        return false;
    };
    let Some(grace) = Duration::try_hours(grace_hours) else {
        return false;
    };
    let Some(window_end) = trigger.checked_add_signed(grace) else {
        return now >= trigger;
    };
    now >= trigger && now <= window_end
}

pub fn next_local_midnight(now: DateTime<Local>) -> DateTime<Local> {
    now.date_naive()
        .succ_opt()
        .and_then(|next_day| {
            NaiveTime::from_hms_opt(0, 0, 1)
                .and_then(|t| resolve_local_datetime(NaiveDateTime::new(next_day, t)))
        })
        .unwrap_or_else(|| now + Duration::hours(24))
}

pub fn add_days_iso(base: NaiveDate, days: i64) -> String {
    let target = Duration::try_days(days)
        .and_then(|delta| base.checked_add_signed(delta))
        .unwrap_or(base);
    target.format("%Y-%m-%d").to_string()
}

pub fn add_years_iso(base: NaiveDate, years: i32) -> String {
    let target = base
        .year()
        .checked_add(years)
        .and_then(|target_year| clamped_date(target_year, base.month(), base.day()))
        .unwrap_or(base);
    target.format("%Y-%m-%d").to_string()
}

#[cfg(test)]
mod tests {
    use chrono::Timelike;

    use super::*;
    use crate::domain::model::EventColor;

    fn make_event(date: &str) -> Event {
        Event {
            id: 1,
            title: "Test Event".to_string(),
            date: date.to_string(),
            time_hm: None,
            color: EventColor::Amber,
            reminder: Reminder::TwoHoursBefore,
            recurrence: Recurrence::None,
            notes: String::new(),
            celebrated: false,
            notified: false,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn strict_date_and_time_parsing() {
        assert_eq!(parse_date("2026-07-31"), Some(d(2026, 7, 31)));
        assert_eq!(parse_date("2028-02-29"), Some(d(2028, 2, 29)));
        assert_eq!(parse_date("2026-02-29"), None);
        assert_eq!(parse_date("2026-7-5"), None);
        assert_eq!(parse_date("2026-07-31T00:00:00"), None);
        assert_eq!(parse_date(" 2026-07-31 "), None);
        assert_eq!(parse_date("+2026-07-31"), None);
        assert_eq!(parse_date("2026-13-01"), None);
        assert_eq!(parse_date(""), None);

        assert_eq!(parse_time("00:00"), NaiveTime::from_hms_opt(0, 0, 0));
        assert_eq!(parse_time("14:30"), NaiveTime::from_hms_opt(14, 30, 0));
        assert_eq!(parse_time("23:59"), NaiveTime::from_hms_opt(23, 59, 0));
        assert_eq!(parse_time("24:00"), None);
        assert_eq!(parse_time("12:60"), None);
        assert_eq!(parse_time("9:30"), None);
        assert_eq!(parse_time("09:30:00"), None);
        assert_eq!(parse_time(" 09:30 "), None);
        assert_eq!(parse_time(""), None);
    }

    #[test]
    fn calendar_days_between_is_exact_and_dst_immune() {
        // Across US spring-forward (2026-03-08) and fall-back (2026-11-01)
        assert_eq!(calendar_days_between(d(2026, 3, 7), d(2026, 3, 9)), 2);
        assert_eq!(calendar_days_between(d(2026, 10, 31), d(2026, 11, 2)), 2);
        assert_eq!(calendar_days_between(d(2026, 7, 31), d(2026, 7, 31)), 0);
        assert_eq!(calendar_days_between(d(2026, 7, 31), d(2026, 7, 30)), -1);
        assert_eq!(calendar_days_between(d(2024, 2, 28), d(2024, 3, 1)), 2);
        assert_eq!(calendar_days_between(d(2025, 2, 28), d(2025, 3, 1)), 1);
    }

    #[test]
    fn effective_date_handles_recurrence_and_leap_clamping() {
        let mut yearly = make_event("2024-02-29");
        yearly.recurrence = Recurrence::Yearly;

        // Non-leap year before Feb 28 -> Feb 28 of that year
        assert_eq!(
            effective_date(&yearly, d(2025, 2, 28)),
            Some(d(2025, 2, 28))
        );
        // Non-leap year after Feb 28 -> next year's Feb 28
        assert_eq!(effective_date(&yearly, d(2025, 3, 1)), Some(d(2026, 2, 28)));
        // Advancing into leap year restores Feb 29
        assert_eq!(effective_date(&yearly, d(2027, 3, 1)), Some(d(2028, 2, 29)));
        assert_eq!(
            effective_date(&yearly, d(2028, 2, 29)),
            Some(d(2028, 2, 29))
        );

        // Celebrated events stay on their base date
        yearly.celebrated = true;
        assert_eq!(effective_date(&yearly, d(2027, 3, 1)), Some(d(2024, 2, 29)));

        // Monthly recurrence clamping 31st across short months and year rollover
        let mut monthly = make_event("2025-01-31");
        monthly.recurrence = Recurrence::Monthly;
        assert_eq!(
            effective_date(&monthly, d(2025, 2, 10)),
            Some(d(2025, 2, 28))
        );
        assert_eq!(
            effective_date(&monthly, d(2025, 2, 28)),
            Some(d(2025, 2, 28))
        );
        assert_eq!(
            effective_date(&monthly, d(2025, 3, 1)),
            Some(d(2025, 3, 31))
        );
        assert_eq!(
            effective_date(&monthly, d(2025, 4, 15)),
            Some(d(2025, 4, 30))
        );

        let mut mid_month = make_event("2025-01-15");
        mid_month.recurrence = Recurrence::Monthly;
        assert_eq!(
            effective_date(&mid_month, d(2025, 12, 20)),
            Some(d(2026, 1, 15))
        );
        // Future base date is returned untouched
        assert_eq!(
            effective_date(&mid_month, d(2024, 6, 1)),
            Some(d(2025, 1, 15))
        );
    }

    #[test]
    fn compute_timing_and_labels_cover_all_variants() {
        let today = d(2026, 7, 31);

        // Celebrated
        let mut celebrated = make_event("2026-08-05");
        celebrated.celebrated = true;
        let t = compute_timing(&celebrated, today, None);
        assert_eq!(t, EventTiming::Celebrated);
        assert!(!t.is_urgent());
        assert!(!t.is_today());
        assert!(!t.is_past());
        assert_eq!(t.hero_figure(), "Done");
        assert_eq!(t.primary_number(), "Done");
        assert_eq!(t.unit_label(), "Celebrated");
        assert_eq!(t.compact_badge(), "Done");

        // Today (untimed)
        let today_event = make_event("2026-07-31");
        let t = compute_timing(&today_event, today, None);
        assert_eq!(
            t,
            EventTiming::Today {
                hours_left: None,
                minutes_left: None,
            }
        );
        assert!(t.is_urgent());
        assert!(t.is_today());
        assert!(!t.is_past());
        assert_eq!(t.hero_figure(), "Today");
        assert_eq!(t.unit_label(), "Happening today");
        assert_eq!(t.compact_badge(), "Today");

        // Today (timed and still ahead)
        let mut timed_today = make_event("2026-07-31");
        timed_today.time_hm = Some("15:30".to_string());
        let now_morning = local_event_datetime(today, Some("13:15")).unwrap();
        let t = compute_timing(&timed_today, today, Some(now_morning));
        assert_eq!(
            t,
            EventTiming::Today {
                hours_left: Some(2),
                minutes_left: Some(15),
            }
        );
        assert_eq!(t.hero_figure(), "Today");
        assert_eq!(t.unit_label(), "In 2h 15m");

        // Today (timed, exact hours only)
        let now_exact = local_event_datetime(today, Some("13:30")).unwrap();
        let t = compute_timing(&timed_today, today, Some(now_exact));
        assert_eq!(t.unit_label(), "In 2h");

        // Today (timed, under 1 hour)
        let now_soon = local_event_datetime(today, Some("15:10")).unwrap();
        let t = compute_timing(&timed_today, today, Some(now_soon));
        assert_eq!(t.unit_label(), "In 20m");

        // Today (timed, already passed earlier today)
        let now_evening = local_event_datetime(today, Some("19:00")).unwrap();
        let t = compute_timing(&timed_today, today, Some(now_evening));
        assert_eq!(t.unit_label(), "Happening today");

        // Urgent (1..=3 days)
        let urgent_1 = make_event("2026-08-01");
        let t1 = compute_timing(&urgent_1, today, None);
        assert_eq!(t1, EventTiming::Urgent { days: 1 });
        assert!(t1.is_urgent());
        assert!(!t1.is_today());
        assert_eq!(t1.hero_figure(), "1");
        assert_eq!(t1.unit_label(), "day left");
        assert_eq!(t1.compact_badge(), "1d");

        let urgent_3 = make_event("2026-08-03");
        let t3 = compute_timing(&urgent_3, today, None);
        assert_eq!(t3, EventTiming::Urgent { days: 3 });
        assert!(t3.is_urgent());
        assert_eq!(t3.unit_label(), "days left");
        assert_eq!(t3.compact_badge(), "3d");

        // Upcoming (> 3 days)
        let upcoming = make_event("2026-08-14");
        let tu = compute_timing(&upcoming, today, None);
        assert_eq!(tu, EventTiming::Upcoming { days: 14 });
        assert!(!tu.is_urgent());
        assert!(!tu.is_past());
        assert_eq!(tu.hero_figure(), "14");
        assert_eq!(tu.unit_label(), "days remaining");
        assert_eq!(tu.compact_badge(), "14d");

        // Past
        let past_1 = make_event("2026-07-30");
        let tp1 = compute_timing(&past_1, today, None);
        assert_eq!(tp1, EventTiming::Past { days_ago: 1 });
        assert!(tp1.is_past());
        assert!(!tp1.is_urgent());
        assert_eq!(tp1.hero_figure(), "1");
        assert_eq!(tp1.unit_label(), "day ago");
        assert_eq!(tp1.compact_badge(), "1d ago");

        let past_5 = make_event("2026-07-26");
        let tp5 = compute_timing(&past_5, today, None);
        assert_eq!(tp5, EventTiming::Past { days_ago: 5 });
        assert_eq!(tp5.unit_label(), "days ago");
        assert_eq!(tp5.compact_badge(), "5d ago");
    }

    #[test]
    fn format_event_date_same_and_different_year_with_time() {
        let today = d(2026, 5, 10);
        assert_eq!(format_event_date(d(2026, 7, 31), today, None), "Jul 31");
        assert_eq!(
            format_event_date(d(2026, 7, 31), today, Some("14:30")),
            "Jul 31 · 14:30"
        );
        assert_eq!(format_event_date(d(2027, 1, 1), today, None), "Jan 1, 2027");
        assert_eq!(
            format_event_date(d(2027, 1, 1), today, Some("09:00")),
            "Jan 1, 2027 · 09:00"
        );
        assert_eq!(
            format_event_date(d(2026, 7, 31), today, Some("   ")),
            "Jul 31"
        );
    }

    #[test]
    fn reminder_trigger_and_due_solve_at_time_and_sleep_grace() {
        let target = d(2026, 7, 31);
        let mut at_time = make_event("2026-07-31");
        at_time.time_hm = Some("10:00".to_string());
        at_time.reminder = Reminder::AtTimeOfEvent;

        let event_dt = local_event_datetime(target, Some("10:00")).unwrap();
        assert_eq!(reminder_trigger_time(&at_time, target), Some(event_dt));

        // 1 second before: not yet due
        assert!(!is_reminder_due(
            &at_time,
            event_dt - Duration::seconds(1),
            6
        ));
        // Exact event time: DUE (fixes legacy diff > 0 && diff <= 0 bug)
        assert!(is_reminder_due(&at_time, event_dt, 6));
        // 3 hours late after laptop sleep (within 6h grace): DUE
        assert!(is_reminder_due(&at_time, event_dt + Duration::hours(3), 6));
        // 6 hours late (exact boundary): DUE
        assert!(is_reminder_due(&at_time, event_dt + Duration::hours(6), 6));
        // 6h 1s late (outside grace): not due
        assert!(!is_reminder_due(
            &at_time,
            event_dt + Duration::hours(6) + Duration::seconds(1),
            6
        ));

        // Already notified -> not due
        at_time.notified = true;
        assert!(!is_reminder_due(&at_time, event_dt, 6));

        // Celebrated -> no trigger and not due
        at_time.notified = false;
        at_time.celebrated = true;
        assert_eq!(reminder_trigger_time(&at_time, target), None);
        assert!(!is_reminder_due(&at_time, event_dt, 6));

        // Reminder::None -> no trigger and not due
        at_time.celebrated = false;
        at_time.reminder = Reminder::None;
        assert_eq!(reminder_trigger_time(&at_time, target), None);
        assert!(!is_reminder_due(&at_time, event_dt, 6));
    }

    #[test]
    fn next_local_midnight_and_iso_helpers() {
        let now = local_event_datetime(d(2026, 7, 31), Some("14:30")).unwrap();
        let next = next_local_midnight(now);
        assert_eq!(next.date_naive(), d(2026, 8, 1));
        assert_eq!(next.hour(), 0);
        assert_eq!(next.minute(), 0);
        assert_eq!(next.second(), 1);
        assert!(next > now);

        assert_eq!(add_days_iso(d(2026, 7, 31), 1), "2026-08-01");
        assert_eq!(add_days_iso(d(2026, 7, 31), 7), "2026-08-07");
        assert_eq!(add_days_iso(d(2026, 7, 31), 30), "2026-08-30");
        assert_eq!(add_days_iso(d(2026, 12, 31), 1), "2027-01-01");

        assert_eq!(add_years_iso(d(2024, 2, 29), 1), "2025-02-28");
        assert_eq!(add_years_iso(d(2024, 2, 29), 4), "2028-02-29");
        assert_eq!(add_years_iso(d(2026, 7, 31), 1), "2027-07-31");
    }
}
