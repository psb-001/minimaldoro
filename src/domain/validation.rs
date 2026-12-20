use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::domain::date::{parse_date, parse_time};
use crate::domain::model::{
    DEFAULT_WIDGET_HEIGHT, DEFAULT_WIDGET_WIDTH, EventDraft, MAX_WIDGET_HEIGHT, MAX_WIDGET_WIDTH,
    MIN_WIDGET_HEIGHT, MIN_WIDGET_WIDTH,
};

pub const MAX_TITLE_CHARS: usize = 120;
pub const MAX_NOTES_CHARS: usize = 500;

const CASCADE_STEP: i32 = 32;
const COLLISION_THRESHOLD: i32 = 12;
const MAX_CASCADE_STEPS: i32 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DisplayRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub fn validate_event_draft(
    draft: &EventDraft,
    allow_past: bool,
    today: NaiveDate,
) -> Result<EventDraft, String> {
    let title = draft.title.trim().to_string();
    if title.is_empty() {
        return Err("Event title is required.".to_string());
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(format!(
            "Event title must be {MAX_TITLE_CHARS} characters or fewer."
        ));
    }

    let date_str = draft.date.trim().to_string();
    let Some(parsed_date) = parse_date(&date_str) else {
        return Err("Please enter a valid date in YYYY-MM-DD format.".to_string());
    };
    if !allow_past && parsed_date < today {
        return Err("Event date cannot be in the past.".to_string());
    }

    let time_hm = match draft.time_hm.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(raw) => {
            if parse_time(raw).is_none() {
                return Err("Please enter a valid time in HH:MM format.".to_string());
            }
            Some(raw.to_string())
        }
    };

    let notes = draft.notes.trim().to_string();
    if notes.chars().count() > MAX_NOTES_CHARS {
        return Err(format!(
            "Notes must be {MAX_NOTES_CHARS} characters or fewer."
        ));
    }

    Ok(EventDraft {
        title,
        date: date_str,
        time_hm,
        color: draft.color,
        reminder: draft.reminder,
        recurrence: draft.recurrence,
        notes,
    })
}

pub fn clamp_widget_size(width: f32, height: f32) -> (f32, f32) {
    let w = if width.is_finite() {
        width.clamp(MIN_WIDGET_WIDTH, MAX_WIDGET_WIDTH)
    } else {
        DEFAULT_WIDGET_WIDTH
    };
    let h = if height.is_finite() {
        height.clamp(MIN_WIDGET_HEIGHT, MAX_WIDGET_HEIGHT)
    } else {
        DEFAULT_WIDGET_HEIGHT
    };
    (w, h)
}

fn intersection_area(wx1: i64, wy1: i64, wx2: i64, wy2: i64, display: &DisplayRect) -> i128 {
    let dx1 = i64::from(display.x);
    let dy1 = i64::from(display.y);
    let dx2 = dx1 + i64::from(display.width);
    let dy2 = dy1 + i64::from(display.height);

    let overlap_w = (wx2.min(dx2) - wx1.max(dx1)).max(0);
    let overlap_h = (wy2.min(dy2) - wy1.max(dy1)).max(0);
    i128::from(overlap_w) * i128::from(overlap_h)
}

fn distance_sq_to_display(wx1: i64, wy1: i64, wx2: i64, wy2: i64, display: &DisplayRect) -> i128 {
    // Compare doubled center coordinates against doubled display bounds to stay exact in integers.
    let cx2 = i128::from(wx1) + i128::from(wx2);
    let cy2 = i128::from(wy1) + i128::from(wy2);
    let dx1 = i128::from(display.x) * 2;
    let dy1 = i128::from(display.y) * 2;
    let dx2 = (i128::from(display.x) + i128::from(display.width)) * 2;
    let dy2 = (i128::from(display.y) + i128::from(display.height)) * 2;

    let dist_x = if cx2 < dx1 {
        dx1 - cx2
    } else if cx2 > dx2 {
        cx2 - dx2
    } else {
        0
    };
    let dist_y = if cy2 < dy1 {
        dy1 - cy2
    } else if cy2 > dy2 {
        cy2 - dy2
    } else {
        0
    };
    dist_x * dist_x + dist_y * dist_y
}

fn pick_target_display(
    x: i32,
    y: i32,
    width: f32,
    height: f32,
    displays: &[DisplayRect],
) -> Option<&DisplayRect> {
    let wx1 = i64::from(x);
    let wy1 = i64::from(y);
    let wx2 = wx1 + width.ceil() as i64;
    let wy2 = wy1 + height.ceil() as i64;

    let mut best_intersecting: Option<(&DisplayRect, i128)> = None;
    let mut best_nearest: Option<(&DisplayRect, i128)> = None;

    for display in displays.iter().filter(|d| d.width > 0 && d.height > 0) {
        let area = intersection_area(wx1, wy1, wx2, wy2, display);
        if area > 0 {
            if best_intersecting.is_none_or(|(_, best_area)| area > best_area) {
                best_intersecting = Some((display, area));
            }
        } else {
            let dist_sq = distance_sq_to_display(wx1, wy1, wx2, wy2, display);
            if best_nearest.is_none_or(|(_, best_dist)| dist_sq < best_dist) {
                best_nearest = Some((display, dist_sq));
            }
        }
    }

    best_intersecting.or(best_nearest).map(|(d, _)| d)
}

pub fn clamp_widget_bounds(
    x: i32,
    y: i32,
    width: f32,
    height: f32,
    displays: &[DisplayRect],
) -> (i32, i32, f32, f32) {
    let (w, h) = clamp_widget_size(width, height);
    let Some(target) = pick_target_display(x, y, w, h, displays) else {
        return (x, y, w, h);
    };

    let wi = w.ceil() as i64;
    let hi = h.ceil() as i64;
    let min_x = i64::from(target.x);
    let max_x = (min_x + i64::from(target.width) - wi).max(min_x);
    let min_y = i64::from(target.y);
    let max_y = (min_y + i64::from(target.height) - hi).max(min_y);

    let clamped_x = i64::from(x)
        .clamp(min_x, max_x)
        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    let clamped_y = i64::from(y)
        .clamp(min_y, max_y)
        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;

    (clamped_x, clamped_y, w, h)
}

fn collides_with_existing(x: i32, y: i32, existing_positions: &[(i32, i32)]) -> bool {
    existing_positions.iter().any(|&(ex, ey)| {
        (i64::from(x) - i64::from(ex)).abs() <= i64::from(COLLISION_THRESHOLD)
            && (i64::from(y) - i64::from(ey)).abs() <= i64::from(COLLISION_THRESHOLD)
    })
}

pub fn cascade_widget_position(
    existing_positions: &[(i32, i32)],
    anchor_x: i32,
    anchor_y: i32,
    width: f32,
    height: f32,
    displays: &[DisplayRect],
) -> (i32, i32) {
    let (clamped_w, clamped_h) = clamp_widget_size(width, height);

    for step in 0..MAX_CASCADE_STEPS {
        let offset = step.saturating_mul(CASCADE_STEP);
        let raw_x = anchor_x.saturating_add(offset);
        let raw_y = anchor_y.saturating_add(offset);
        let (cx, cy, _, _) = clamp_widget_bounds(raw_x, raw_y, clamped_w, clamped_h, displays);
        if !collides_with_existing(cx, cy, existing_positions) {
            return (cx, cy);
        }
    }

    // If forward cascade hit the bottom-right display edge and stayed colliding,
    // step backward along the diagonal so widgets still separate cleanly.
    for step in 1..MAX_CASCADE_STEPS {
        let offset = step.saturating_mul(CASCADE_STEP);
        let raw_x = anchor_x.saturating_sub(offset);
        let raw_y = anchor_y.saturating_sub(offset);
        let (cx, cy, _, _) = clamp_widget_bounds(raw_x, raw_y, clamped_w, clamped_h, displays);
        if !collides_with_existing(cx, cy, existing_positions) {
            return (cx, cy);
        }
    }

    let (cx, cy, _, _) = clamp_widget_bounds(anchor_x, anchor_y, clamped_w, clamped_h, displays);
    (cx, cy)
}

pub fn is_allowed_external_url(url: &str) -> bool {
    if url.is_empty()
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
        || url.contains('\\')
    {
        return false;
    }

    let allowed = url == "https://github.com/psb-001"
        || url.starts_with("https://github.com/psb-001/")
        || url == "https://psb-001.github.io"
        || url.starts_with("https://psb-001.github.io/")
        || url == "https://github.com/anomalyco/rune"
        || url.starts_with("https://github.com/anomalyco/rune/");

    if !allowed {
        return false;
    }

    let path_part = url.split(['?', '#']).next().unwrap_or(url);
    if path_part.split('/').any(|seg| seg == "..") {
        return false;
    }

    let lower = url.to_ascii_lowercase();
    !lower.contains("%2e") && !lower.contains("%5c")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::model::{EventColor, Recurrence, Reminder};

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn base_draft() -> EventDraft {
        EventDraft {
            title: "  Release Day  ".to_string(),
            date: " 2026-08-15 ".to_string(),
            time_hm: Some(" 14:30 ".to_string()),
            color: EventColor::Vermilion,
            reminder: Reminder::OneHourBefore,
            recurrence: Recurrence::Yearly,
            notes: "  Ship v2.0  ".to_string(),
        }
    }

    #[test]
    fn validate_event_draft_normalizes_and_enforces_rules() {
        let today = d(2026, 7, 31);

        // Valid draft gets trimmed and normalized
        let ok = validate_event_draft(&base_draft(), false, today).unwrap();
        assert_eq!(ok.title, "Release Day");
        assert_eq!(ok.date, "2026-08-15");
        assert_eq!(ok.time_hm.as_deref(), Some("14:30"));
        assert_eq!(ok.notes, "Ship v2.0");

        // Blank/whitespace time_hm normalizes to None
        let mut blank_time = base_draft();
        blank_time.time_hm = Some("   ".to_string());
        let ok = validate_event_draft(&blank_time, false, today).unwrap();
        assert_eq!(ok.time_hm, None);

        // Exact 120-char Unicode title & 500-char notes pass
        let mut max_ok = base_draft();
        max_ok.title = "é".repeat(120);
        max_ok.notes = "★".repeat(500);
        assert!(validate_event_draft(&max_ok, false, today).is_ok());

        // Empty title fails
        let mut empty_title = base_draft();
        empty_title.title = "   ".to_string();
        assert!(validate_event_draft(&empty_title, false, today).is_err());

        // Overlong title fails
        let mut long_title = base_draft();
        long_title.title = "a".repeat(121);
        assert!(validate_event_draft(&long_title, false, today).is_err());

        // Overlong notes fails
        let mut long_notes = base_draft();
        long_notes.notes = "n".repeat(501);
        assert!(validate_event_draft(&long_notes, false, today).is_err());

        // Invalid date format fails
        let mut bad_date = base_draft();
        bad_date.date = "2026-8-5".to_string();
        assert!(validate_event_draft(&bad_date, false, today).is_err());

        // Non-existent date fails
        bad_date.date = "2026-02-29".to_string();
        assert!(validate_event_draft(&bad_date, false, today).is_err());

        // Past date rejected when allow_past is false, accepted when true
        let mut past = base_draft();
        past.date = "2026-07-30".to_string();
        assert!(validate_event_draft(&past, false, today).is_err());
        assert!(validate_event_draft(&past, true, today).is_ok());

        // Today is allowed even when allow_past is false
        let mut on_today = base_draft();
        on_today.date = "2026-07-31".to_string();
        assert!(validate_event_draft(&on_today, false, today).is_ok());

        // Invalid time fails
        let mut bad_time = base_draft();
        bad_time.time_hm = Some("25:00".to_string());
        assert!(validate_event_draft(&bad_time, false, today).is_err());
        bad_time.time_hm = Some("9:30".to_string());
        assert!(validate_event_draft(&bad_time, false, today).is_err());
    }

    #[test]
    fn clamp_widget_size_handles_nan_infinity_and_bounds() {
        let (w, h) = clamp_widget_size(f32::NAN, f32::NAN);
        assert!((w - DEFAULT_WIDGET_WIDTH).abs() < f32::EPSILON);
        assert!((h - DEFAULT_WIDGET_HEIGHT).abs() < f32::EPSILON);

        let (w, h) = clamp_widget_size(f32::INFINITY, f32::NEG_INFINITY);
        assert!((w - DEFAULT_WIDGET_WIDTH).abs() < f32::EPSILON);
        assert!((h - DEFAULT_WIDGET_HEIGHT).abs() < f32::EPSILON);

        let (w, h) = clamp_widget_size(-50.0, 0.0);
        assert!((w - MIN_WIDGET_WIDTH).abs() < f32::EPSILON);
        assert!((h - MIN_WIDGET_HEIGHT).abs() < f32::EPSILON);

        let (w, h) = clamp_widget_size(900.0, 800.0);
        assert!((w - MAX_WIDGET_WIDTH).abs() < f32::EPSILON);
        assert!((h - MAX_WIDGET_HEIGHT).abs() < f32::EPSILON);

        let (w, h) = clamp_widget_size(300.0, 200.0);
        assert!((w - 300.0).abs() < f32::EPSILON);
        assert!((h - 200.0).abs() < f32::EPSILON);
    }

    #[test]
    fn clamp_widget_bounds_handles_multi_monitor_and_disconnected_screens() {
        let left = DisplayRect {
            x: -1920,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let primary = DisplayRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let displays = [left, primary];

        // Inside primary -> unchanged
        let (x, y, w, h) = clamp_widget_bounds(100, 120, 260.0, 168.0, &displays);
        assert_eq!((x, y), (100, 120));
        assert!((w - 260.0).abs() < f32::EPSILON);
        assert!((h - 168.0).abs() < f32::EPSILON);

        // Straddling monitors (more on primary: 160px vs 100px on left) -> clamps onto primary
        let (x, y, _, _) = clamp_widget_bounds(-100, 200, 260.0, 168.0, &displays);
        assert_eq!((x, y), (0, 200));

        // Far off-screen to the left -> clamps to nearest (left monitor left edge)
        let (x, y, _, _) = clamp_widget_bounds(-2400, 200, 260.0, 168.0, &displays);
        assert_eq!((x, y), (-1920, 200));

        // Disconnected right monitor -> clamps onto primary right/bottom edges
        let (x, y, _, _) = clamp_widget_bounds(2500, 1500, 260.0, 168.0, &[primary]);
        assert_eq!((x, y), (1920 - 260, 1080 - 168));

        // Empty display list still clamps size and preserves coordinates
        let (x, y, w, h) = clamp_widget_bounds(50, 60, 999.0, 10.0, &[]);
        assert_eq!((x, y), (50, 60));
        assert!((w - MAX_WIDGET_WIDTH).abs() < f32::EPSILON);
        assert!((h - MIN_WIDGET_HEIGHT).abs() < f32::EPSILON);
    }

    #[test]
    fn cascade_widget_position_avoids_collisions_and_clamps() {
        let primary = [DisplayRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }];

        // No existing widgets -> uses anchor directly
        assert_eq!(
            cascade_widget_position(&[], 100, 100, 260.0, 168.0, &primary),
            (100, 100)
        );

        // Existing at anchor -> offsets by +32, +32
        assert_eq!(
            cascade_widget_position(&[(100, 100)], 100, 100, 260.0, 168.0, &primary),
            (132, 132)
        );

        // Existing within 12px of step 1 -> advances to step 2 (+64, +64)
        assert_eq!(
            cascade_widget_position(&[(100, 100), (140, 128)], 100, 100, 260.0, 168.0, &primary),
            (164, 164)
        );

        // Existing at bottom-right corner -> cascades cleanly inward instead of overlapping
        let corner = (1920 - 260, 1080 - 168);
        let next = cascade_widget_position(&[corner], corner.0, corner.1, 260.0, 168.0, &primary);
        assert_eq!(next, (corner.0 - 32, corner.1 - 32));
    }

    #[test]
    fn external_url_allowlist_permits_only_trusted_origins() {
        assert!(is_allowed_external_url("https://github.com/psb-001"));
        assert!(is_allowed_external_url("https://github.com/psb-001/"));
        assert!(is_allowed_external_url(
            "https://github.com/psb-001/minimaldoro"
        ));
        assert!(is_allowed_external_url(
            "https://github.com/psb-001/minimaldoro/releases/latest"
        ));
        assert!(is_allowed_external_url("https://psb-001.github.io"));
        assert!(is_allowed_external_url("https://psb-001.github.io/"));
        assert!(is_allowed_external_url(
            "https://psb-001.github.io/minimaldoro/privacy"
        ));
        assert!(is_allowed_external_url("https://github.com/anomalyco/rune"));
        assert!(is_allowed_external_url(
            "https://github.com/anomalyco/rune/issues"
        ));

        // Disallowed origins, schemes, prefix spoofs, and traversal attempts
        assert!(!is_allowed_external_url(""));
        assert!(!is_allowed_external_url(
            "http://github.com/psb-001/minimaldoro"
        ));
        assert!(!is_allowed_external_url(
            "https://github.com/psb-001-evil/x"
        ));
        assert!(!is_allowed_external_url(
            "https://psb-001.github.io.evil.com/"
        ));
        assert!(!is_allowed_external_url(
            "https://github.com/anomalyco/rune-fake"
        ));
        assert!(!is_allowed_external_url(
            "https://github.com/psb-001/../other/repo"
        ));
        assert!(!is_allowed_external_url(
            "https://github.com/psb-001/%2e%2e/other"
        ));
        assert!(!is_allowed_external_url(
            "https://github.com/psb-001/minimaldoro\n"
        ));
        assert!(!is_allowed_external_url("https://example.com"));
        assert!(!is_allowed_external_url("javascript:alert(1)"));
        assert!(!is_allowed_external_url("file:///etc/passwd"));
    }
}
