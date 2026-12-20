# Minimaldoro

![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-blue)
![Rust](https://img.shields.io/badge/Rust-2024-orange)
![Rune](https://img.shields.io/badge/UI-Rune%20GPU%20UI-fa520f)
![SQLite](https://img.shields.io/badge/database-SQLite-003B57)
![License](https://img.shields.io/badge/license-MIT-brightgreen)
[![CI](https://github.com/psb-001/minimaldoro/actions/workflows/ci.yml/badge.svg)](https://github.com/psb-001/minimaldoro/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/psb-001/minimaldoro?label=release)](https://github.com/psb-001/minimaldoro/releases/latest)

**Minimaldoro** is a 100% native, GPU-rendered desktop countdown timer and event tracker for **Windows, Linux, and macOS**, built with **Rust** and **[Rune](https://github.com/anomalyco/rune)**. Track upcoming milestones, pin crisp interactive widgets to your desktop, and stay ahead of every important date — completely offline, with zero Electron, zero WebView, and zero telemetry.

🌐 **Website:** [psb-001.github.io/minimaldoro](https://psb-001.github.io/minimaldoro/) · 📋 [Changelog](CHANGELOG.md) · 🤝 [Contributing](CONTRIBUTING.md) · ⚖️ [Code of Conduct](CODE_OF_CONDUCT.md) · 🔒 [Security](SECURITY.md) · 🤖 [Agent Guide](agent.md)

## Screenshots

![Minimaldoro Main App](docs/screenshot-app.png)
![Minimaldoro Desktop Widget](docs/screenshot-widget.png)

## Features

- **Native GPU-Rendered UI** — Hardware-accelerated rendering on Metal (macOS), DirectX 12 / DirectComposition (Windows), and Vulkan (Linux) with automatic `CpuPainter` fallback, instant startup, and zero-frame idle redraws.
- **Native Cross-Platform Desktop Widgets** — Pin any event as an independent borderless, transparent OS window sharing live application state:
  - **Window Layers:** *Always on top* (`Floating`), *Normal window* (`Normal`), and *Pinned to desktop* (`Desktop`, using native `kCGDesktopWindowLevel` on macOS, plus all-Spaces non-activating panels on macOS, borderless tool windows on Windows, and `skip_taskbar` on Linux).
  - **Visual Styles & Opacity:** *Solid card*, *Frosted glass* (Windows Acrylic, Linux Wayland Blur, macOS translucent surface), and *Minimal*, with configurable opacity (`55%–100%`) and OS Reduced Transparency / Increased Contrast support.
  - **Native Drag, Resize & Multi-Monitor Clamping:** Smooth OS-native dragging and edge/corner resizing (`180×110` to `460×340` with responsive compact/standard/expanded layouts), collision-avoiding cascade placement, and automatic clamping to connected monitor work areas on display hot-plug.
- **System Tray & macOS Live Menu Bar Countdown** — Quick tray controls (*Open*, *New Event*, *Show/Hide Widgets*, *Theme*, *Launch at Login*, *Quit*), optional live menu bar countdown text on macOS (e.g., `2d · Winter Solst…`), and Dock / taskbar badge counts for urgent and due-today events. Closes cleanly on Linux desktops without a tray host.
- **Accurate DST-Immune Calendar Engine** — Pure local calendar-day arithmetic immune to Daylight Saving Time shifts and UTC midnight drift:
  - Distinct states for **Today** (with live `In Xh Ym` countdown when timed), **Urgent** (1–3 days left), **Upcoming** (4+ days), **Past** (positive count-up, e.g. `3 days ago`), and **Celebrated** (with 1-click **Restore Active**).
  - **Yearly & Monthly Recurrence** with leap-year (`Feb 29`) and month-end (`31st`) clamping, plus optional `HH:MM` time-of-day.
- **Native OS Notifications** — Zero-CPU wall-clock scheduler (`rune-notify`) supporting 10 reminder offsets (`None`, `At time of event`, `15 minutes`, `1 hour`, `2 hours`, `3 hours`, `6 hours`, `1 day`, `3 days`, and `1 week before`), including fixed *At time of event* delivery and a 12-hour wake-from-sleep catch-up grace window.
- **Light, Dark & System Themes (WCAG AA+)** — Warm Editorial Minimalism design system with 8 hand-tuned semantic colors (*Amber*, *Tangerine*, *Vermilion*, *Coral Rose*, *Violet*, *Cobalt*, *Emerald*, *Slate*), each verified for WCAG AA+ contrast in both Light and Dark appearances.
- **Search, Sort & Filter Tabs with Live Counts** — Switch between *All*, *Upcoming*, *Past*, and *Celebrated* tabs with live count pills, instant search across titles/dates/notes, 4 sort orders (*Soonest first*, *Latest first*, *Title (A-Z)*, *Recently added*), and a Next-Up spotlight strip.
- **1-Click Undo Delete & Event Duplication** — Accidental deletions can be undone immediately from the toast banner or with `Ctrl+Z` / `Cmd+Z` (restoring both the event and its pinned desktop widget).
- **JSON Export & Import Backup** — Atomic JSON backup export and validating, deduplicating import using your OS's native Save/Open file dialogs, plus 1-click *Reveal Data Folder* in Settings.
- **Automatic WAL-Safe Upgrade from v1.x Electron** — Existing Minimaldoro v1.x users' `countdown.db` files (including uncheckpointed WAL frames) are automatically migrated via `VACUUM INTO` on first launch without altering or deleting the original file.
- **Deep Links & Single Instance** — Enforces a single running instance (`com.minimaldoro.app`) and handles `minimaldoro://` URLs:
  - `minimaldoro://event/<id>` — Open and highlight an event
  - `minimaldoro://new` — Open the New Event dialog
  - `minimaldoro://widget/<id>` — Pin and open a desktop widget for an event
  - `minimaldoro://settings` — Open Settings
- **Launch at Login** — Cross-platform per-user autostart via `rune::login_item` (`SMAppService` on macOS, Startup Registry `HKCU` on Windows, XDG autostart `.desktop` on Linux) — never requires administrator privileges.
- **100% Offline, Zero Telemetry, Zero Unsafe Code** — Compiled with `#![forbid(unsafe_code)]`. All data stays locally in SQLite; zero cloud sync, zero analytics, zero remote font requests, and strict HTTPS allowlist validation for user-clicked external links.

## Tech Stack

- **Language:** Rust (Edition 2024, `#![forbid(unsafe_code)]`)
- **UI & Native Shell:** [Rune](https://github.com/anomalyco/rune) (`rune`, `rune-kit`, `rune-notify`)
- **Database:** Bundled SQLite via `rusqlite` (WAL mode, `PRAGMA foreign_keys = ON`, versioned transactional migrations)
- **Date & Serialization:** `chrono`, `serde`, `serde_json`

## Getting Started

### Install from Release

Download the latest native build for Windows, Linux, or macOS from the [GitHub Releases page](https://github.com/psb-001/minimaldoro/releases/latest), or visit the [Minimaldoro website](https://psb-001.github.io/minimaldoro/).

| Platform | Release Asset | Contents |
|---|---|---|
| Windows (x64) | `Minimaldoro-windows-x86_64.zip` | `minimaldoro.exe` + assets |
| macOS (Apple Silicon) | `Minimaldoro-macos-aarch64.tar.gz` | `Minimaldoro.app` (macOS 13+) |
| macOS (Intel) | `Minimaldoro-macos-x86_64.tar.gz` | `Minimaldoro.app` (macOS 13+) |
| Linux (x64) | `Minimaldoro-linux-x86_64.tar.gz` | `minimaldoro` binary + `.desktop` entry |
| Verification | `SHA256SUMS.txt` | SHA-256 checksums for all archives |

### Prerequisites (Build from Source)

- [Rust toolchain](https://rustup.rs/) supporting **Rust Edition 2024** (`cargo`, `rustc`)
- Git
- Platform native build toolchain (Xcode Command Line Tools on macOS, MSVC Build Tools on Windows, standard C toolchain + Wayland/X11 dev headers on Linux)

### Build & Run from Source

```bash
# Clone the repository
git clone https://github.com/psb-001/minimaldoro.git
cd minimaldoro

# Run the native desktop app
cargo run

# Build an optimized release binary
cargo build --release

# Start minimized to system tray (after completing first-run onboarding)
cargo run -- --hidden
```

### Packaging with `rune bundle`

Packaging metadata is defined in `rune.toml` and `[package.metadata.rune.bundle]` in `Cargo.toml`. With the Rune CLI installed, build a native platform installer/bundle via:

```bash
rune bundle
```

For fast UI hot-reloading during local development:

```bash
rune dev
```

## Testing & Headless Visual Verification

Minimaldoro includes unit tests across domain calendar/DST math, validation, SQLite v0→v2 & WAL legacy migrations, backup export/import, notification scheduling, and headless Rune runtime inspection.

```bash
# Check formatting and lints
cargo fmt --check
cargo clippy --all-targets

# Run the full test suite
cargo test
```

You can render any of the 11 deterministic headless scenes (`2026-12-20`) directly to PNG or inspect the accessibility/layout tree without opening a desktop window:

```bash
# List all registered scenes as JSON
cargo run -- --list-scenes --json

# Render deterministic screenshots (Light, Dark, and Pinned Widget)
cargo run -- --snap out-light.png --scene default --settle --size 780x680 --scale 2 --theme light
cargo run -- --snap out-dark.png --scene dark --settle --size 780x680 --scale 2 --theme dark
cargo run -- --snap out-widget.png --scene widget-upcoming --settle --size 260x168 --scale 2 --theme light

# Dump the full UI/accessibility layout tree
cargo run -- --tree out-tree.json --scene default --settle --size 780x680
```

## Keyboard Shortcuts

(`Mod` = `Cmd` on macOS, `Ctrl` on Windows & Linux)

| Shortcut | Scope | Action |
|---|---|---|
| `Mod+N` | Main window | Create a new countdown event |
| `Mod+F` | Main window | Focus the search bar |
| `Mod+Z` | Main window | Undo last event deletion (when not editing text) |
| `Mod+1` – `Mod+4` | Main window | Switch filter tab (*All*, *Upcoming*, *Past*, *Celebrated*) |
| `Mod+,` | Main window | Open Settings |
| `Mod+W` | Main window | Hide to tray (or quit if tray is unavailable) |
| `Mod+W` | Widget window | Unpin the focused desktop widget |
| `Mod+Q` | Main window | Quit Minimaldoro |
| `Esc` | Main window | Close open modal or clear active search query |

## Roadmap

- [x] Native cross-platform GPU rewrite in Rust + Rune (Windows, Linux, macOS)
- [x] Multi-monitor desktop widgets with real drag, resize, layers, styles, and work-area clamping
- [x] Theme support (Light / Dark / System) with WCAG AA+ color swatches
- [x] Export / import events as JSON backups
- [x] Yearly & Monthly recurring events and optional event times
- [x] Automatic WAL-safe migration from legacy v1.x Electron databases
- [ ] Celebration micro-animations & custom confetti effects
- [ ] Code-signed release installers (Windows Authenticode & macOS notarization)
- [ ] Calendar (`.ics`) import & export

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) for the project structure, coding guidelines, headless snapshot verification workflow, and pull request checklist. AI coding agents working in this repo should follow [agent.md](agent.md).

## Security & Privacy

Minimaldoro runs 100% locally with zero telemetry or background network connections. To report a security issue privately, see [SECURITY.md](SECURITY.md).

## License

This project is licensed under the MIT License — see the [LICENSE](LICENSE) file for details.

## Author

- **psb-001** — [github.com/psb-001](https://github.com/psb-001)

---

*Built with Rust, [Rune](https://github.com/anomalyco/rune), and SQLite.*
