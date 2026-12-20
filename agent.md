# Minimaldoro Agent Guide (`agent.md`)

This file governs how AI coding agents work in this repository. Follow every rule below without exception.

---

## 1. Mandatory Model & Subagent Orchestration Policy

- **Model Lock:** **ONLY use Antigravity Neon** (`Gemini 4 Neon` — `Model: "inherit"` when invoking native subagents). Never switch to weaker models (`flash`, `flash_lite`) or third-party providers unless the user explicitly overrides this rule.
- **Minimum Parallelism:** Every non-trivial task (codebase review, architecture refactor, multi-module implementation, bug triage, or verification pass) **MUST use a minimum of 5 subagents** and **scale up to the maximum practical number of parallel/staged subagents** that cleanly partition the work without overlapping file writes.
- **Subagent Ownership Rules:**
  1. Partition work by clean module boundaries (e.g., Domain/Date Math, SQLite/Migration Backend, Backup/Scheduler Backend, OS/Platform/Widget Shell, Design System/Theme/Icons, Main Window UI, Native Widget UI, Modals/Dialogs, Automated Testing & Headless Verification, CI/Docs).
  2. Never assign two concurrent write subagents to edit the same file.
  3. Every subagent receives exact verified types, module boundaries, and acceptance criteria before writing code.
  4. Always run a final integration, compilation (`cargo check`, `cargo clippy`, `cargo test`), and headless visual verification pass after parallel waves merge.

---

## 2. Project Identity & Core Architecture

**Minimaldoro** (`com.minimaldoro.app`) is a **100% native, GPU-rendered Rust desktop countdown timer and event tracker** built on **[Rune](https://github.com/anomalyco/rune.git)** for **Windows, Linux, and macOS**.

### Zero Electron, Zero WebView, Zero Telemetry
- **UI & Windowing Framework:** `rune` + `rune-kit` + `rune-notify` from `https://github.com/anomalyco/rune` pinned to an exact `dev` commit SHA (`rev` in `Cargo.toml`). Every Rune git dependency MUST share the exact same URL and `rev`.
- **Native Backends (No JS/Node/WebView):**
  - GPU rendering: Metal (macOS), DirectX 12 / DirectComposition (Windows), Vulkan / `CpuPainter` fallback (Linux).
  - Windowing & Native Desktop Widgets: `SharedWindowSpec<AppState>` + `WindowOptions` + `MacWindowOptions` + `WindowsWindowOptions` + `LinuxWindowOptions` + `WindowPlacement`.
  - Persistence: Bundled SQLite via `rusqlite` in WAL mode with `PRAGMA foreign_keys = ON`, `PRAGMA busy_timeout = 5000`, versioned `PRAGMA user_version` migrations, and automatic WAL-safe migration of legacy Electron `countdown.db` files.
  - Date & Calendar Engine: Pure `chrono` local calendar-day arithmetic (DST-immune, zero UTC-date bugs, zero `-0` bugs, full `Today`, `Urgent`, `Upcoming`, `Past` count-up, `Celebrated`, and recurring Yearly/Monthly support).
  - System Tray / Menu Bar: `rune::Tray` (with macOS live menu bar countdown title, Windows/Linux tray icons, native checkboxes, and Linux GNOME `host_shown()` close safety).
  - Notifications: `rune_notify` + zero-CPU wall-clock scheduler (`Tx::wake_at_wall_time_key`, `App::on_clock_change`, `App::on_power`).
  - Auto-Start on Login: `rune::login_item` (`SMAppService` on macOS, `HKCU\...\Run` on Windows, XDG `.desktop` on Linux).
  - Single Instance & Deep Links: `rune::single_instance("com.minimaldoro.app")` + `minimaldoro://` URL scheme.
  - Native File Dialogs: `Tx::save_file` / `Tx::open_file` (`native-file-dialog` feature) for JSON backup export & import.

---

## 3. Native Cross-Platform Desktop Widget Contract (Windows, Linux, macOS)

Every pinned countdown event opens as an independent native OS window sharing live `AppState` (`SharedWindowSpec<AppState>`):

| Platform | Window & Widget Behavior |
|---|---|
| **Windows** | `borderless(true)`, `transparent(true)`, `WindowsWindowOptions::tool_window(true).no_activate(true).undecorated_shadow(true)`, optional `WindowBackdrop::Acrylic`, `always_on_top` toggle, native `.window_drag_only()` & `.window_resize(ResizeEdge::*)`, persisted geometry clamped to `rune::displays()`. |
| **macOS** | `borderless(true)`, `transparent(true)`, `MacWindowOptions::nonactivating_panel(true).corner_radius(18.0).shadow(true)`, supports **Floating** (`level(3)`), **Normal** (`level(0)`), and **Desktop** (`level(-2147483623)`) z-order levels + all-Spaces `collection_behavior`, native dragging & resizing. |
| **Linux** | `borderless(true)`, `transparent(true)`, `LinuxWindowOptions::skip_taskbar(true)` (X11 `_NET_WM_STATE_SKIP_TASKBAR`), `WindowBackdrop::Blur` (Wayland KDE/ext-background-effect), `always_on_top`, native `.window_drag_only()` & `.window_resize(ResizeEdge::*)`, graceful Wayland compositor placement handling, and in-window `rune_kit::Menu::from_popup_menu` fallback for context menus. |

### Non-Negotiable Widget Rules
1. Always set explicit `.min_size((180.0, 110.0))` and `.max_size((460.0, 340.0))` on widget `WindowOptions` (Rune's default minimum is `420×400`).
2. Never render `FirstRunModal` or main-window chrome inside widget windows.
3. Never delete a persisted widget row solely due to transient render/load errors; only remove widget rows on explicit user unpin or cascade event deletion.
4. Deleting or celebrating an event must immediately update or cleanly close its open widget window via shared `AppState` with zero stale pin state.
5. Never allow unsafe code (`#![forbid(unsafe_code)]`) across the crate.

---

## 4. Rune Engineering Guardrails

- **Layout differences from CSS:**
  - `flex-shrink` defaults to `0` — explicitly call `.shrink()` and `.truncate()` on flexible text/title groups so action buttons never overflow.
  - `.center_y()` aliases `.items_center()` (cross-axis); inside `col()`, use `.justify_center()` for vertical centering or `.center()` for both axes.
  - Scrollable `.grow(1.0)` regions inside `col()` require bounded ancestor height (`.h_full()`) AND `.min_h(0.0)` on intermediate `col()` ancestors.
  - Borders consume `0 pt` unless `.border_layout()` is used.
- **State & Performance:**
  - Always attach stable `.key(...)` identifiers to interactive, animated, or list elements.
  - `AppSpec::poll` MUST return `false` when no visible state changed so idle windows draw `0` frames.
  - Check `tx.text_focused()` inside window-level `on_key` handlers before consuming non-modified keys.
  - Keep `[profile.dev]` configured with `debug = "line-tables-only"`, `split-debuginfo = "unpacked"`, and `[profile.dev.package."*"] debug = false` to avoid excessive link memory.
- **Visual Accessibility & Offline Privacy:**
  - Zero external network requests for fonts or assets (100% offline-first).
  - Every color swatch MUST have distinct, WCAG AA+ verified ink/accent/tint values for both Light and Dark themes.
  - Every dialog MUST support `Escape` to close, safe backdrop dismissal, scroll overflow protection, and clear focus return.

---

## 5. Verification Checklist (Required Before Finishing Any Change)

1. `cargo fmt --check` — clean Rust formatting (LF line endings enforced by `.gitattributes`).
2. `cargo clippy --all-targets` — zero warnings.
3. `cargo test` — all unit tests (date/DST math, validation, SQLite v0→v2 migrations, WAL legacy migration, reminder scheduler, JSON export/import) and headless Rune `Runtime` UI interaction tests pass.
4. Headless visual inspection via Rune CLI flags:
   ```sh
   cargo run -- --list-scenes --json
   cargo run -- --snap out-light.png --scene default --settle --size 780x680 --scale 2 --theme light
   cargo run -- --snap out-dark.png --scene dark --settle --size 780x680 --scale 2 --theme dark
   cargo run -- --snap out-widget.png --scene widget-upcoming --settle --size 260x168 --scale 2 --theme light
   cargo run -- --tree out-tree.json --scene default --settle --size 780x680
   ```
   Inspect rendered PNGs visually to verify typography, spacing, contrast, truncation, and zero clipping/overlap.
