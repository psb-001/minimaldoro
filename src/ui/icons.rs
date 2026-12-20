//! Hand-crafted 24×24 monochrome inline SVG icons for Minimaldoro.
//!
//! Every icon uses `currentColor` (zero hardcoded hex colors) on a crisp 24×24
//! grid with a uniform `1.85` stroke weight and round caps/joins so Rune's GPU
//! glyph atlas tints and rasterizes them cleanly across Light and Dark themes.

use rune::Icon;

/// Minimal geometric hourglass / horizon countdown mark for Minimaldoro.
pub const LOGO_MARK: Icon = Icon {
    name: "md-logo-mark",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M6 3.5h12M6 20.5h12"/><path d="M7.5 3.5v2.2c0 2.1 1.4 4 3.3 5L12 11.4l1.2-0.7c1.9-1 3.3-2.9 3.3-5V3.5"/><path d="M7.5 20.5v-2.2c0-2.1 1.4-4 3.3-5L12 12.6l1.2 0.7c1.9 1 3.3 2.9 3.3 5v2.2"/><path d="M9.6 18.2L12 15.6l2.4 2.6Z" fill="currentColor" stroke="none"/></g>"#,
};

/// Add / create action (`+`).
pub const PLUS: Icon = Icon {
    name: "md-plus",
    view: 24.0,
    body: r#"<path d="M12 5v14M5 12h14" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// Close / dismiss action (`×`).
pub const CLOSE: Icon = Icon {
    name: "md-close",
    view: 24.0,
    body: r#"<path d="M18 6L6 18M6 6l12 12" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// Minimize window / hide to tray (`−`).
pub const MINIMIZE: Icon = Icon {
    name: "md-minimize",
    view: 24.0,
    body: r#"<path d="M5 12h14" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// Unpinned desktop widget outline pushpin.
pub const PIN: Icon = Icon {
    name: "md-pin",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1 -1.11 1.79l-1.78 0.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1 -1v-0.76a2 2 0 0 0 -1.11 -1.79l-1.78 -0.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1 -1a2 2 0 0 0 0 -4H8a2 2 0 0 0 0 4a1 1 0 0 1 1 1Z"/></g>"#,
};

/// Pinned desktop widget solid pushpin (exact silhouette match with `PIN`).
pub const PIN_FILLED: Icon = Icon {
    name: "md-pin-filled",
    view: 24.0,
    body: r#"<g stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17v5" fill="none"/><path d="M9 10.76a2 2 0 0 1 -1.11 1.79l-1.78 0.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1 -1v-0.76a2 2 0 0 0 -1.11 -1.79l-1.78 -0.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1 -1a2 2 0 0 0 0 -4H8a2 2 0 0 0 0 4a1 1 0 0 1 1 1Z" fill="currentColor"/></g>"#,
};

/// Overflow menu trigger (`···`).
pub const MORE: Icon = Icon {
    name: "md-more",
    view: 24.0,
    body: r#"<g fill="currentColor" stroke="none"><circle cx="5" cy="12" r="1.65"/><circle cx="12" cy="12" r="1.65"/><circle cx="19" cy="12" r="1.65"/></g>"#,
};

/// Edit event pencil.
pub const EDIT: Icon = Icon {
    name: "md-edit",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M17 3a2.83 2.83 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5Z"/><path d="M15 5l4 4"/></g>"#,
};

/// Delete event trash bin.
pub const TRASH: Icon = Icon {
    name: "md-trash",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18"/><path d="M8 6V4a2 2 0 0 1 2 -2h4a2 2 0 0 1 2 2v2"/><path d="M19 6l-1 14a2 2 0 0 1 -2 2H8a2 2 0 0 1 -2 -2L5 6"/><path d="M10 11v6M14 11v6"/></g>"#,
};

/// Duplicate / copy to clipboard.
pub const COPY: Icon = Icon {
    name: "md-copy",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="12" height="12" rx="2"/><path d="M5 15H4a2 2 0 0 1 -2 -2V4a2 2 0 0 1 2 -2h9a2 2 0 0 1 2 2v1"/></g>"#,
};

/// Confirmation / completed checkmark.
pub const CHECK: Icon = Icon {
    name: "md-check",
    view: 24.0,
    body: r#"<path d="M20 6L9 17l-5-5" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// Celebrate milestone four-point sparkle.
pub const SPARKLE: Icon = Icon {
    name: "md-sparkle",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M10.5 3Q11.5 9 17.5 10Q11.5 11 10.5 17Q9.5 11 3.5 10Q9.5 9 10.5 3Z"/><path d="M18.5 3v3M17 4.5h3"/><path d="M18.5 16v5M16 18.5h5"/></g>"#,
};

/// Undo / restore celebrated event.
pub const UNDO: Icon = Icon {
    name: "md-undo",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M9 14L4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/></g>"#,
};

/// Reminder notification bell.
pub const BELL: Icon = Icon {
    name: "md-bell",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9"/><path d="M10.3 21a1.94 1.94 0 0 0 3.4 0"/></g>"#,
};

/// Target date calendar.
pub const CALENDAR: Icon = Icon {
    name: "md-calendar",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="18" rx="2.5"/><path d="M16 2v4M8 2v4M3 10h18"/></g>"#,
};

/// Time / countdown clock.
pub const CLOCK: Icon = Icon {
    name: "md-clock",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3.2 2"/></g>"#,
};

/// Recurring event cycle arrows.
pub const REPEAT: Icon = Icon {
    name: "md-repeat",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M17 2l4 4-4 4"/><path d="M3 11V9a4 4 0 0 1 4 -4h14"/><path d="M7 22l-4-4 4-4"/><path d="M21 13v2a4 4 0 0 1 -4 4H3"/></g>"#,
};

/// Filter / search lens.
pub const SEARCH: Icon = Icon {
    name: "md-search",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="7.5"/><path d="M20.5 20.5l-4.2-4.2"/></g>"#,
};

/// Preferences gear.
pub const SETTINGS: Icon = Icon {
    name: "md-settings",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M12.22 2h-0.44a2 2 0 0 0 -2 2v0.18a2 2 0 0 1 -1 1.73l-0.43 0.25a2 2 0 0 1 -2 0l-0.15 -0.08a2 2 0 0 0 -2.73 0.73l-0.22 0.38a2 2 0 0 0 0.73 2.73l0.15 0.1a2 2 0 0 1 1 1.72v0.51a2 2 0 0 1 -1 1.74l-0.15 0.09a2 2 0 0 0 -0.73 2.73l0.22 0.38a2 2 0 0 0 2.73 0.73l0.15 -0.08a2 2 0 0 1 2 0l0.43 0.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h0.44a2 2 0 0 0 2 -2v-0.18a2 2 0 0 1 1 -1.73l0.43 -0.25a2 2 0 0 1 2 0l0.15 0.08a2 2 0 0 0 2.73 -0.73l0.22 -0.39a2 2 0 0 0 -0.73 -2.73l-0.15 -0.08a2 2 0 0 1 -1 -1.74v-0.5a2 2 0 0 1 1 -1.74l0.15 -0.09a2 2 0 0 0 0.73 -2.73l-0.22 -0.38a2 2 0 0 0 -2.73 -0.73l-0.15 0.08a2 2 0 0 1 -2 0l-0.43 -0.25a2 2 0 0 1 -1 -1.73V4a2 2 0 0 0 -2 -2Z"/></g>"#,
};

/// Sort order bidirectional arrows.
pub const SORT: Icon = Icon {
    name: "md-sort",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M7 4v16M3 16l4 4 4-4"/><path d="M17 20V4M13 8l4-4 4 4"/></g>"#,
};

/// Widget z-order / surface layers.
pub const LAYERS: Icon = Icon {
    name: "md-layers",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2.5L2.5 7.25 12 12 21.5 7.25Z"/><path d="M2.5 12L12 16.75l9.5-4.75"/><path d="M2.5 16.75L12 21.5l9.5-4.75"/></g>"#,
};

/// Light appearance sun.
pub const SUN: Icon = Icon {
    name: "md-sun",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2.5 12h2M19.5 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/></g>"#,
};

/// Dark appearance crescent moon.
pub const MOON: Icon = Icon {
    name: "md-moon",
    view: 24.0,
    body: r#"<path d="M12 3a6.5 6.5 0 0 0 9 9a9 9 0 1 1 -9 -9Z" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// System appearance desktop monitor.
pub const MONITOR: Icon = Icon {
    name: "md-monitor",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect x="2.5" y="3.5" width="19" height="13" rx="2"/><path d="M8 20.5h8M12 16.5v4"/></g>"#,
};

/// Export backup / download.
pub const DOWNLOAD: Icon = Icon {
    name: "md-download",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1 -2 2H5a2 2 0 0 1 -2 -2v-4"/><path d="M7 10l5 5 5-5M12 15V3"/></g>"#,
};

/// Import backup / upload.
pub const UPLOAD: Icon = Icon {
    name: "md-upload",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1 -2 2H5a2 2 0 0 1 -2 -2v-4"/><path d="M17 8l-5-5-5 5M12 3v12"/></g>"#,
};

/// Data directory folder.
pub const FOLDER: Icon = Icon {
    name: "md-folder",
    view: 24.0,
    body: r#"<path d="M20 20a2 2 0 0 0 2 -2V8a2 2 0 0 0 -2 -2h-7.9a2 2 0 0 1 -1.69 -0.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0 -2 2v13a2 2 0 0 0 2 2Z" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// Open external link.
pub const EXTERNAL_LINK: Icon = Icon {
    name: "md-external-link",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M15 3h6v6M10 14L21 3"/><path d="M18 13v6a2 2 0 0 1 -2 2H5a2 2 0 0 1 -2 -2V8a2 2 0 0 1 2 -2h6"/></g>"#,
};

/// Information / about badge.
pub const INFO: Icon = Icon {
    name: "md-info",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 16v-4"/><circle cx="12" cy="8.2" r="1.05" fill="currentColor" stroke="none"/></g>"#,
};

/// Privacy / local-only security shield.
pub const SHIELD: Icon = Icon {
    name: "md-shield",
    view: 24.0,
    body: r#"<path d="M12 2.5L4.5 5.8v5.4c0 5.1 3.2 9.4 7.5 10.8 4.3-1.4 7.5-5.7 7.5-10.8V5.8L12 2.5Z" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// Document / license / notes sheet.
pub const FILE_TEXT: Icon = Icon {
    name: "md-file-text",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M14.5 2.5H6a2 2 0 0 0 -2 2v15a2 2 0 0 0 2 2h12a2 2 0 0 0 2 -2V8L14.5 2.5Z"/><path d="M14 2.5V8h6"/><path d="M8 13h8M8 17h6M8 9h2"/></g>"#,
};

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    const ALL_ICONS: [&Icon; 31] = [
        &LOGO_MARK,
        &PLUS,
        &CLOSE,
        &MINIMIZE,
        &PIN,
        &PIN_FILLED,
        &MORE,
        &EDIT,
        &TRASH,
        &COPY,
        &CHECK,
        &SPARKLE,
        &UNDO,
        &BELL,
        &CALENDAR,
        &CLOCK,
        &REPEAT,
        &SEARCH,
        &SETTINGS,
        &SORT,
        &LAYERS,
        &SUN,
        &MOON,
        &MONITOR,
        &DOWNLOAD,
        &UPLOAD,
        &FOLDER,
        &EXTERNAL_LINK,
        &INFO,
        &SHIELD,
        &FILE_TEXT,
    ];

    #[test]
    fn all_icons_have_unique_names_valid_view_box_and_monochrome_svg() {
        let mut names = HashSet::new();
        for icon in ALL_ICONS {
            assert!(!icon.name.is_empty(), "icon name must not be empty");
            assert!(
                names.insert(icon.name),
                "duplicate icon name: {}",
                icon.name
            );
            assert_eq!(icon.view, 24.0, "icon {} should use 24x24 grid", icon.name);
            assert_eq!(
                icon.view_box(),
                Some([0.0, 0.0, 24.0, 24.0]),
                "icon {} view_box failed to resolve",
                icon.name
            );
            assert!(
                !icon.body.contains('#'),
                "monochrome icon {} must not embed hex colors",
                icon.name
            );
            assert!(
                icon.body.contains("currentColor"),
                "icon {} must paint with currentColor",
                icon.name
            );
        }
    }
}
