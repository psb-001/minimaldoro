# Changelog

All notable changes to Minimaldoro will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.0.0] - 2026-12-20

Complete native rewrite of Minimaldoro in **Rust (Edition 2024)** and **[Rune](https://github.com/anomalyco/rune)**, replacing the legacy Electron/Svelte/Node.js stack with a fast, 100% offline GPU-rendered desktop application for **Windows, Linux, and macOS**.

### Added
- **Cross-Platform Native GPU UI** — Metal (macOS), DirectX 12 / DirectComposition (Windows), and Vulkan + `CpuPainter` fallback (Linux), with zero-frame idle rendering and `#![forbid(unsafe_code)]` across the crate.
- **Native Cross-Platform Desktop Widgets** — Independent borderless, transparent OS windows sharing live `AppState`:
  - Three window layers: *Always on top* (`Floating`), *Normal window* (`Normal`), and *Pinned to desktop* (`Desktop` via macOS `kCGDesktopWindowLevel`), with macOS all-Spaces non-activating panels, Windows tool-windows, and Linux `skip_taskbar`.
  - Three visual styles: *Solid card*, *Frosted glass* (Windows Acrylic, Linux Wayland Blur, macOS translucent surface), and *Minimal*, plus configurable opacity (`55%–100%`) and OS Reduced Transparency / Increased Contrast handling.
  - Responsive 3-tier layouts (`Compact`, `Standard`, `Expanded`) across `180×110` to `460×340`, native drag & edge/corner resize, collision-avoiding cascade placement, and live multi-monitor work-area clamping.
  - Right-click native context menus (with Linux in-window `rune_kit::Menu` fallback).
- **System Tray, Menu Bar Countdown & Badges** — Cross-platform `rune::Tray` menu with live theme switcher, widget show/hide, and Launch at Login toggle; macOS live menu bar countdown summary; macOS Dock & Windows/Linux taskbar urgent/today badge counts.
- **Light, Dark & System Themes** — Warm Editorial Minimalism theme system with an 8-color WCAG AA+ verified palette (*Amber*, *Tangerine*, *Vermilion*, *Coral Rose*, *Violet*, *Cobalt*, *Emerald*, *Slate*).
- **Rich Event Features** — Optional `HH:MM` time-of-day with live `In Xh Ym` countdowns on event day, *Yearly* & *Monthly* recurrence (with leap-year and month-end clamping), event notes, *Celebrated* toggle with *Restore Active*, event duplication, and 10 reminder presets.
- **Search, Sort, Tabs & Undo** — Filter tabs (*All*, *Upcoming*, *Past*, *Celebrated*) with live count pills, instant search, 4 sort orders (*Soonest first*, *Latest first*, *Title (A-Z)*, *Recently added*), Next-Up spotlight banner, and 1-click **Undo Delete** (`Mod+Z`) that restores both the event and its widget.
- **JSON Export & Import Backups** — Atomic JSON export (`schema_version = 2`) and validating, deduplicating import via native Save/Open file dialogs, plus 1-click *Reveal Data Folder*.
- **Automatic Legacy v1.x Database Migration** — Automatically detects and migrates existing Electron `countdown.db` files on first run using WAL-safe `VACUUM INTO` staging and versioned `PRAGMA user_version` (`v0 → v2`) migrations without altering the original file.
- **Deep Links, Single Instance & Keyboard Shortcuts** — `com.minimaldoro.app` single-instance activation, `minimaldoro://` URL routing (`event/<id>`, `new`, `widget/<id>`, `settings`), native application menu bar, and full keyboard shortcuts (`Mod+N`, `Mod+F`, `Mod+Z`, `Mod+1..4`, `Mod+,`, `Mod+W`, `Mod+Q`, `Esc`).
- **Deterministic Headless Verification** — 11 built-in deterministic scenes (`--list-scenes`, `--snap`, `--tree`) and comprehensive unit & headless runtime test coverage.

### Changed
- Replaced Electron 33, Svelte 5, Vite 6, Tailwind CSS, and `better-sqlite3` with native Rust + Rune (`rune`, `rune-kit`, `rune-notify`) and bundled `rusqlite`.
- Unified Privacy Policy and Terms & Conditions text in `src/legal.rs` so First Run onboarding and the About & Legal modal display identical verbatim legal copy.
- Removed the legacy Electron auto-updater so the desktop app makes **zero background network requests**; updates are obtained directly from official GitHub Releases.
- Replaced Electron's auto-start implementation with cross-platform `rune::login_item` (`SMAppService` on macOS, `HKCU` Startup on Windows, XDG autostart on Linux).

### Fixed
- **DST Off-by-One Countdown Bug** — Replaced millisecond-division date math with pure `chrono` local calendar-day arithmetic immune to 23-hour and 25-hour DST transitions.
- **UTC `today` Boundary Bug** — Eliminated UTC date skew so countdowns roll over accurately at local midnight (`next_local_midnight` + OS clock-change listener).
- **`At time of event` Reminders Never Firing** — Fixed broken `diff > 0 && diff <= 0` comparison; reminders now fire accurately at trigger time and include a 12-hour catch-up grace window after system sleep.
- **Widget Unpin Races & Fake Resize Handle** — Eliminated stale pin state and broken CSS resize handles by using shared `AppState`, native OS drag/resize handles, explicit min/max bounds, and safe close handling that never drops persisted widget rows on transient errors or shutdown.
- **`FirstRunModal` Flashing in Widgets & Trapping Users** — Widget windows never mount onboarding modals; closing the main window during onboarding or on Linux desktops without a tray host exits cleanly instead of stranding or trapping the user.
- **WCAG Contrast Failures** — Replaced illegible light-yellow and light-gray foreground colors with distinct, WCAG AA+ verified Light and Dark ink/surface tokens.
- **Unclean Shutdown & Database Integrity** — Added transactional `IMMEDIATE` writes, `PRAGMA foreign_keys = ON`, `PRAGMA busy_timeout = 5000`, and an explicit `PRAGMA wal_checkpoint(TRUNCATE)` + clean DB close on app quit.
- **Google Fonts Privacy Leak** — Removed all remote web-font requests from the desktop application for a genuinely 100% offline runtime.
- **Cross-Platform Widget Parity** — Delivered native desktop widget windowing across Windows, Linux, and macOS instead of Windows-only Electron workarounds.

## [1.0.2] - 2026-07-04

### Fixed
- CI/CD: replaced unavailable `andelf/delete-release-asset` action with `gh` CLI script
- CI/CD: added `--publish never` to electron-builder to fix `GH_TOKEN` missing error on tag builds
- CI/CD: simplified workflow — removed Chocolatey install, added build verification step

## [1.0.1] - 2026-07-04

### Fixed
- CI/CD: fixed `buildResources` path, split Vite/Electron build steps, added build output verification

## [1.0.0] - 2026-07-04

### Fixed
- App not reopening after close — window now properly shows when relaunched from desktop or Start Menu

### Changed
- Updated app icon to new logo.ico across all platforms and build configs
- Bumped version to 1.0.0 for stable release

## [0.1.0] - 2026-07-02

### Added
- Initial public release
- Event creation, editing, and deletion with custom colors and reminders
- Desktop widgets — pin events to desktop as resizable, always-on-top windows
- System tray icon with quick actions (Open, Auto-start toggle, Quit)
- Native Windows notifications for upcoming events
- Auto-start on login (enabled by default)
- Widget persistence across reboots
- Context menu for widgets (right-click to unpin)
- First-run consent flow with Terms & Conditions and Privacy Policy
- About modal with version info, privacy policy, and terms tabs
- Footer links for quick access to About, Privacy, and Terms
- Dynamic app version display from package.json
- Auto-updater configured for GitHub Releases
- GitHub Actions CI/CD pipeline for Windows installer builds

### Changed
- Widget redesigned with left accent bar, clean white background, and event-color countdown
- Event cards styled with card-like buttons, borders, and hover states
- Tabs restyled as pill buttons with active fill state
- Topbar buttons given frosted-glass card treatment
- App shell given subtle dot-grid background texture
- Pin button on cards shows solid filled icon when event is pinned

### Fixed
- Widget stretching and oversized countdown typography
- Invisible card action buttons — now always visible with proper hover states
- About modal prop declaration for Svelte 5 runes mode compatibility
- Auto-updater feed URL configuration for GitHub Releases

### Known Limitations
- Windows-only (macOS/Linux not yet supported)
- No code signing — Windows SmartScreen may show warnings on first install
- No theme support (dark/light mode)
- No export/import for events
- No celebration animations
