use serde::{Deserialize, Serialize};

pub const APP_ID: &str = "com.minimaldoro.app";
pub const APP_NAME: &str = "Minimaldoro";
pub const URL_SCHEME: &str = "minimaldoro";

pub const DEFAULT_WIDGET_WIDTH: f32 = 260.0;
pub const DEFAULT_WIDGET_HEIGHT: f32 = 168.0;
pub const MIN_WIDGET_WIDTH: f32 = 180.0;
pub const MIN_WIDGET_HEIGHT: f32 = 110.0;
pub const MAX_WIDGET_WIDTH: f32 = 460.0;
pub const MAX_WIDGET_HEIGHT: f32 = 340.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum EventColor {
    #[default]
    Amber,
    Tangerine,
    Vermilion,
    Coral,
    Violet,
    Cobalt,
    Emerald,
    Slate,
}

impl EventColor {
    pub const ALL: [EventColor; 8] = [
        Self::Amber,
        Self::Tangerine,
        Self::Vermilion,
        Self::Coral,
        Self::Violet,
        Self::Cobalt,
        Self::Emerald,
        Self::Slate,
    ];

    pub fn as_hex(&self) -> &'static str {
        match self {
            Self::Amber => "#ffb83e",
            Self::Tangerine => "#ff8105",
            Self::Vermilion => "#fa520f",
            Self::Coral => "#e11d48",
            Self::Violet => "#7c3aed",
            Self::Cobalt => "#2563eb",
            Self::Emerald => "#059669",
            Self::Slate => "#64748b",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Amber => "Amber",
            Self::Tangerine => "Tangerine",
            Self::Vermilion => "Vermilion",
            Self::Coral => "Coral Rose",
            Self::Violet => "Violet",
            Self::Cobalt => "Cobalt",
            Self::Emerald => "Emerald",
            Self::Slate => "Slate",
        }
    }

    pub fn from_hex_or_default(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "#ffb83e" | "#ffd06a" => Self::Amber,
            "#ff8105" => Self::Tangerine,
            "#fa520f" | "#cc3a05" => Self::Vermilion,
            "#e11d48" => Self::Coral,
            "#7c3aed" => Self::Violet,
            "#2563eb" => Self::Cobalt,
            "#059669" => Self::Emerald,
            "#64748b" | "#e0e0e0" => Self::Slate,
            _ => Self::Amber,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Reminder {
    None,
    AtTimeOfEvent,
    FifteenMinutesBefore,
    OneHourBefore,
    #[default]
    TwoHoursBefore,
    ThreeHoursBefore,
    SixHoursBefore,
    OneDayBefore,
    ThreeDaysBefore,
    OneWeekBefore,
}

impl Reminder {
    pub const ALL: [Reminder; 10] = [
        Self::None,
        Self::AtTimeOfEvent,
        Self::FifteenMinutesBefore,
        Self::OneHourBefore,
        Self::TwoHoursBefore,
        Self::ThreeHoursBefore,
        Self::SixHoursBefore,
        Self::OneDayBefore,
        Self::ThreeDaysBefore,
        Self::OneWeekBefore,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::None => "None",
            Self::AtTimeOfEvent => "At time of event",
            Self::FifteenMinutesBefore => "15 minutes before",
            Self::OneHourBefore => "1 hour before",
            Self::TwoHoursBefore => "2 hours before",
            Self::ThreeHoursBefore => "3 hours before",
            Self::SixHoursBefore => "6 hours before",
            Self::OneDayBefore => "1 day before",
            Self::ThreeDaysBefore => "3 days before",
            Self::OneWeekBefore => "1 week before",
        }
    }

    pub fn short_label(&self) -> &'static str {
        match self {
            Self::None => "Off",
            Self::AtTimeOfEvent => "At event",
            Self::FifteenMinutesBefore => "15m before",
            Self::OneHourBefore => "1h before",
            Self::TwoHoursBefore => "2h before",
            Self::ThreeHoursBefore => "3h before",
            Self::SixHoursBefore => "6h before",
            Self::OneDayBefore => "1d before",
            Self::ThreeDaysBefore => "3d before",
            Self::OneWeekBefore => "1w before",
        }
    }

    pub fn from_str_or_default(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "none" | "off" => Self::None,
            "at time of event" | "at event" | "at_time_of_event" | "attimeofevent" => {
                Self::AtTimeOfEvent
            }
            "15 minutes before"
            | "15m before"
            | "15 mins before"
            | "fifteen_minutes_before"
            | "fifteenminutesbefore" => Self::FifteenMinutesBefore,
            "1 hour before" | "1h before" | "one_hour_before" | "onehourbefore" => {
                Self::OneHourBefore
            }
            "2 hours before" | "2h before" | "two_hours_before" | "twohoursbefore" => {
                Self::TwoHoursBefore
            }
            "3 hours before" | "3h before" | "three_hours_before" | "threehoursbefore" => {
                Self::ThreeHoursBefore
            }
            "6 hours before" | "6h before" | "six_hours_before" | "sixhoursbefore" => {
                Self::SixHoursBefore
            }
            "1 day before" | "1d before" | "one_day_before" | "onedaybefore" => Self::OneDayBefore,
            "3 days before" | "3d before" | "three_days_before" | "threedaysbefore" => {
                Self::ThreeDaysBefore
            }
            "1 week before" | "1w before" | "one_week_before" | "oneweekbefore" => {
                Self::OneWeekBefore
            }
            _ => Self::TwoHoursBefore,
        }
    }

    pub fn offset_seconds(&self) -> Option<i64> {
        match self {
            Self::None => None,
            Self::AtTimeOfEvent => Some(0),
            Self::FifteenMinutesBefore => Some(900),
            Self::OneHourBefore => Some(3_600),
            Self::TwoHoursBefore => Some(7_200),
            Self::ThreeHoursBefore => Some(10_800),
            Self::SixHoursBefore => Some(21_600),
            Self::OneDayBefore => Some(86_400),
            Self::ThreeDaysBefore => Some(259_200),
            Self::OneWeekBefore => Some(604_800),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Recurrence {
    #[default]
    None,
    Monthly,
    Yearly,
}

impl Recurrence {
    pub const ALL: [Recurrence; 3] = [Self::None, Self::Monthly, Self::Yearly];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Monthly => "monthly",
            Self::Yearly => "yearly",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::None => "One-time",
            Self::Monthly => "Monthly",
            Self::Yearly => "Yearly",
        }
    }

    pub fn from_str_or_default(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "monthly" => Self::Monthly,
            "yearly" | "annual" | "annually" => Self::Yearly,
            "none" | "one-time" | "onetime" | "once" => Self::None,
            _ => Self::None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    pub fn from_str_or_default(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            "system" | "auto" => Self::System,
            _ => Self::System,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum WidgetLayer {
    #[default]
    Floating,
    Normal,
    Desktop,
}

impl WidgetLayer {
    pub const ALL: [WidgetLayer; 3] = [Self::Floating, Self::Normal, Self::Desktop];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Floating => "floating",
            Self::Normal => "normal",
            Self::Desktop => "desktop",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Floating => "Always on top",
            Self::Normal => "Normal window",
            Self::Desktop => "Pinned to desktop",
        }
    }

    pub fn from_str_or_default(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "floating" | "always on top" | "always_on_top" | "top" => Self::Floating,
            "normal" | "normal window" | "standard" => Self::Normal,
            "desktop" | "pinned to desktop" | "bottom" => Self::Desktop,
            _ => Self::Floating,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Floating => Self::Normal,
            Self::Normal => Self::Desktop,
            Self::Desktop => Self::Floating,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum WidgetStyle {
    #[default]
    Solid,
    Glass,
    Minimal,
}

impl WidgetStyle {
    pub const ALL: [WidgetStyle; 3] = [Self::Solid, Self::Glass, Self::Minimal];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Glass => "glass",
            Self::Minimal => "minimal",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Solid => "Solid card",
            Self::Glass => "Frosted glass",
            Self::Minimal => "Minimal",
        }
    }

    pub fn from_str_or_default(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "solid" | "solid card" => Self::Solid,
            "glass" | "frosted glass" | "frosted" => Self::Glass,
            "minimal" => Self::Minimal,
            _ => Self::Solid,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Solid => Self::Glass,
            Self::Glass => Self::Minimal,
            Self::Minimal => Self::Solid,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum EventFilter {
    #[default]
    All,
    Upcoming,
    Past,
    Celebrated,
}

impl EventFilter {
    pub const ALL: [EventFilter; 4] = [Self::All, Self::Upcoming, Self::Past, Self::Celebrated];

    pub fn label(&self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Upcoming => "Upcoming",
            Self::Past => "Past",
            Self::Celebrated => "Celebrated",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SortOrder {
    #[default]
    Soonest,
    Latest,
    TitleAsc,
    RecentlyAdded,
}

impl SortOrder {
    pub const ALL: [SortOrder; 4] = [
        Self::Soonest,
        Self::Latest,
        Self::TitleAsc,
        Self::RecentlyAdded,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Soonest => "soonest",
            Self::Latest => "latest",
            Self::TitleAsc => "title_asc",
            Self::RecentlyAdded => "recently_added",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Soonest => "Soonest first",
            Self::Latest => "Latest first",
            Self::TitleAsc => "Title (A-Z)",
            Self::RecentlyAdded => "Recently added",
        }
    }

    pub fn from_str_or_default(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "soonest" | "soonest first" => Self::Soonest,
            "latest" | "latest first" => Self::Latest,
            "title_asc" | "titleasc" | "title" | "title (a-z)" | "title (a\u{2013}z)" => {
                Self::TitleAsc
            }
            "recently_added" | "recentlyadded" | "recent" | "recently added" => Self::RecentlyAdded,
            _ => Self::Soonest,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Soonest => Self::Latest,
            Self::Latest => Self::TitleAsc,
            Self::TitleAsc => Self::RecentlyAdded,
            Self::RecentlyAdded => Self::Soonest,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Event {
    pub id: i64,
    pub title: String,
    pub date: String,
    pub time_hm: Option<String>,
    pub color: EventColor,
    pub reminder: Reminder,
    pub recurrence: Recurrence,
    pub notes: String,
    pub celebrated: bool,
    pub notified: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct EventDraft {
    pub title: String,
    pub date: String,
    pub time_hm: Option<String>,
    pub color: EventColor,
    pub reminder: Reminder,
    pub recurrence: Recurrence,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetRecord {
    pub event_id: i64,
    pub x: i32,
    pub y: i32,
    pub width: f32,
    pub height: f32,
    pub layer: WidgetLayer,
    pub style: WidgetStyle,
    pub opacity: f32,
    pub placement_json: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub auto_start: bool,
    pub terms_accepted: bool,
    pub privacy_accepted: bool,
    pub theme: ThemeMode,
    pub default_reminder: Reminder,
    pub default_widget_layer: WidgetLayer,
    pub default_widget_style: WidgetStyle,
    pub widget_opacity: f32,
    pub menubar_countdown: bool,
    pub sort_order: SortOrder,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_start: true,
            terms_accepted: false,
            privacy_accepted: false,
            theme: ThemeMode::System,
            default_reminder: Reminder::TwoHoursBefore,
            default_widget_layer: WidgetLayer::Floating,
            default_widget_style: WidgetStyle::Solid,
            widget_opacity: 0.95,
            menubar_countdown: true,
            sort_order: SortOrder::Soonest,
        }
    }
}

impl AppSettings {
    pub fn first_run_complete(&self) -> bool {
        self.terms_accepted && self.privacy_accepted
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeletedEventSnapshot {
    pub event: Event,
    pub widget: Option<WidgetRecord>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_color_roundtrip_and_legacy_hexes() {
        assert_eq!(EventColor::default(), EventColor::Amber);
        for color in EventColor::ALL {
            assert_eq!(EventColor::from_hex_or_default(color.as_hex()), color);
            assert_eq!(
                EventColor::from_hex_or_default(&format!("  {}  ", color.as_hex().to_uppercase())),
                color
            );
            assert!(!color.label().is_empty());
        }

        // Exact hex & label checks
        assert_eq!(EventColor::Amber.as_hex(), "#ffb83e");
        assert_eq!(EventColor::Tangerine.as_hex(), "#ff8105");
        assert_eq!(EventColor::Vermilion.as_hex(), "#fa520f");
        assert_eq!(EventColor::Coral.as_hex(), "#e11d48");
        assert_eq!(EventColor::Coral.label(), "Coral Rose");
        assert_eq!(EventColor::Violet.as_hex(), "#7c3aed");
        assert_eq!(EventColor::Cobalt.as_hex(), "#2563eb");
        assert_eq!(EventColor::Emerald.as_hex(), "#059669");
        assert_eq!(EventColor::Slate.as_hex(), "#64748b");

        // Legacy Electron palette mappings
        assert_eq!(
            EventColor::from_hex_or_default("#ffd06a"),
            EventColor::Amber
        );
        assert_eq!(
            EventColor::from_hex_or_default("#FFD06A"),
            EventColor::Amber
        );
        assert_eq!(
            EventColor::from_hex_or_default(" #cc3a05 "),
            EventColor::Vermilion
        );
        assert_eq!(
            EventColor::from_hex_or_default("#E0E0E0"),
            EventColor::Slate
        );

        // Unknown / empty fall back to Amber
        assert_eq!(EventColor::from_hex_or_default(""), EventColor::Amber);
        assert_eq!(
            EventColor::from_hex_or_default("#000000"),
            EventColor::Amber
        );
        assert_eq!(
            EventColor::from_hex_or_default("not-hex"),
            EventColor::Amber
        );
    }

    #[test]
    fn reminder_roundtrip_offsets_and_variants() {
        assert_eq!(Reminder::default(), Reminder::TwoHoursBefore);
        assert_eq!(Reminder::ALL.len(), 10);

        for reminder in Reminder::ALL {
            assert_eq!(Reminder::from_str_or_default(reminder.as_str()), reminder);
            assert_eq!(
                Reminder::from_str_or_default(&reminder.as_str().to_uppercase()),
                reminder
            );
            assert_eq!(
                Reminder::from_str_or_default(reminder.short_label()),
                reminder
            );
        }

        assert_eq!(Reminder::None.offset_seconds(), None);
        assert_eq!(Reminder::AtTimeOfEvent.offset_seconds(), Some(0));
        assert_eq!(Reminder::FifteenMinutesBefore.offset_seconds(), Some(900));
        assert_eq!(Reminder::OneHourBefore.offset_seconds(), Some(3_600));
        assert_eq!(Reminder::TwoHoursBefore.offset_seconds(), Some(7_200));
        assert_eq!(Reminder::ThreeHoursBefore.offset_seconds(), Some(10_800));
        assert_eq!(Reminder::SixHoursBefore.offset_seconds(), Some(21_600));
        assert_eq!(Reminder::OneDayBefore.offset_seconds(), Some(86_400));
        assert_eq!(Reminder::ThreeDaysBefore.offset_seconds(), Some(259_200));
        assert_eq!(Reminder::OneWeekBefore.offset_seconds(), Some(604_800));

        assert_eq!(Reminder::from_str_or_default(""), Reminder::TwoHoursBefore);
        assert_eq!(
            Reminder::from_str_or_default("unknown reminder"),
            Reminder::TwoHoursBefore
        );
    }

    #[test]
    fn recurrence_theme_layer_style_sort_roundtrips_and_cycles() {
        assert_eq!(Recurrence::default(), Recurrence::None);
        for rec in Recurrence::ALL {
            assert_eq!(Recurrence::from_str_or_default(rec.as_str()), rec);
            assert_eq!(Recurrence::from_str_or_default(rec.label()), rec);
        }
        assert_eq!(Recurrence::from_str_or_default("bogus"), Recurrence::None);

        assert_eq!(ThemeMode::default(), ThemeMode::System);
        for theme in ThemeMode::ALL {
            assert_eq!(ThemeMode::from_str_or_default(theme.as_str()), theme);
            assert_eq!(ThemeMode::from_str_or_default(theme.label()), theme);
        }
        assert_eq!(ThemeMode::from_str_or_default("invalid"), ThemeMode::System);

        assert_eq!(WidgetLayer::default(), WidgetLayer::Floating);
        assert_eq!(WidgetLayer::Floating.cycle(), WidgetLayer::Normal);
        assert_eq!(WidgetLayer::Normal.cycle(), WidgetLayer::Desktop);
        assert_eq!(WidgetLayer::Desktop.cycle(), WidgetLayer::Floating);
        for layer in WidgetLayer::ALL {
            assert_eq!(WidgetLayer::from_str_or_default(layer.as_str()), layer);
            assert_eq!(WidgetLayer::from_str_or_default(layer.label()), layer);
        }
        assert_eq!(
            WidgetLayer::from_str_or_default("unknown"),
            WidgetLayer::Floating
        );

        assert_eq!(WidgetStyle::default(), WidgetStyle::Solid);
        assert_eq!(WidgetStyle::Solid.cycle(), WidgetStyle::Glass);
        assert_eq!(WidgetStyle::Glass.cycle(), WidgetStyle::Minimal);
        assert_eq!(WidgetStyle::Minimal.cycle(), WidgetStyle::Solid);
        for style in WidgetStyle::ALL {
            assert_eq!(WidgetStyle::from_str_or_default(style.as_str()), style);
            assert_eq!(WidgetStyle::from_str_or_default(style.label()), style);
        }
        assert_eq!(
            WidgetStyle::from_str_or_default("unknown"),
            WidgetStyle::Solid
        );

        assert_eq!(EventFilter::default(), EventFilter::All);
        assert_eq!(EventFilter::ALL.len(), 4);
        assert_eq!(EventFilter::All.label(), "All");
        assert_eq!(EventFilter::Upcoming.label(), "Upcoming");
        assert_eq!(EventFilter::Past.label(), "Past");
        assert_eq!(EventFilter::Celebrated.label(), "Celebrated");

        assert_eq!(SortOrder::default(), SortOrder::Soonest);
        assert_eq!(SortOrder::Soonest.cycle(), SortOrder::Latest);
        assert_eq!(SortOrder::Latest.cycle(), SortOrder::TitleAsc);
        assert_eq!(SortOrder::TitleAsc.cycle(), SortOrder::RecentlyAdded);
        assert_eq!(SortOrder::RecentlyAdded.cycle(), SortOrder::Soonest);
        for order in SortOrder::ALL {
            assert_eq!(SortOrder::from_str_or_default(order.as_str()), order);
            assert_eq!(SortOrder::from_str_or_default(order.label()), order);
        }
        assert_eq!(
            SortOrder::from_str_or_default("unknown"),
            SortOrder::Soonest
        );
    }

    #[test]
    fn app_settings_defaults_first_run_and_serde() {
        let mut settings = AppSettings::default();
        assert!(settings.auto_start);
        assert!(!settings.terms_accepted);
        assert!(!settings.privacy_accepted);
        assert_eq!(settings.theme, ThemeMode::System);
        assert_eq!(settings.default_reminder, Reminder::TwoHoursBefore);
        assert_eq!(settings.default_widget_layer, WidgetLayer::Floating);
        assert_eq!(settings.default_widget_style, WidgetStyle::Solid);
        assert!((settings.widget_opacity - 0.95).abs() < f32::EPSILON);
        assert!(settings.menubar_countdown);
        assert_eq!(settings.sort_order, SortOrder::Soonest);
        assert!(!settings.first_run_complete());

        settings.terms_accepted = true;
        assert!(!settings.first_run_complete());
        settings.privacy_accepted = true;
        assert!(settings.first_run_complete());

        // Partial JSON deserializes cleanly using defaults
        let partial: AppSettings = serde_json::from_str(r#"{"theme":"Dark"}"#).unwrap();
        assert_eq!(partial.theme, ThemeMode::Dark);
        assert!(partial.auto_start);
        assert_eq!(partial.default_reminder, Reminder::TwoHoursBefore);
    }

    #[test]
    fn structs_serde_roundtrip() {
        let event = Event {
            id: 42,
            title: "Launch Day".to_string(),
            date: "2026-12-31".to_string(),
            time_hm: Some("18:00".to_string()),
            color: EventColor::Vermilion,
            reminder: Reminder::OneHourBefore,
            recurrence: Recurrence::Yearly,
            notes: "Ship v2".to_string(),
            celebrated: false,
            notified: false,
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        };
        let widget = WidgetRecord {
            event_id: 42,
            x: 120,
            y: 80,
            width: DEFAULT_WIDGET_WIDTH,
            height: DEFAULT_WIDGET_HEIGHT,
            layer: WidgetLayer::Floating,
            style: WidgetStyle::Glass,
            opacity: 0.9,
            placement_json: Some(r#"{"display":0}"#.to_string()),
        };
        let snapshot = DeletedEventSnapshot {
            event: event.clone(),
            widget: Some(widget),
        };

        let json = serde_json::to_string(&snapshot).unwrap();
        let decoded: DeletedEventSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, snapshot);
    }
}
