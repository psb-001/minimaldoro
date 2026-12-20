# Contributing to Minimaldoro

Thanks for your interest in contributing to Minimaldoro! Minimaldoro v2.0+ is a 100% native **Rust (Edition 2024)** + **[Rune](https://github.com/anomalyco/rune)** desktop application for Windows, Linux, and macOS.

If you are an AI coding agent working in this repository, read [agent.md](agent.md) first for architecture rules and engineering guardrails.

## Prerequisites

- [Rust toolchain](https://rustup.rs/) supporting **Rust Edition 2024** (`rustc`, `cargo`, `rustfmt`, `clippy`)
- Git
- Native OS build tools (Xcode Command Line Tools on macOS, MSVC Build Tools on Windows, C compiler + Wayland/X11 development libraries on Linux)
- Optional: the `rune` CLI for live UI hot-reloading (`rune dev`) and packaging (`rune bundle`)

## Development Setup

1. **Fork & clone** the repository:
   ```bash
   git clone https://github.com/your-username/minimaldoro.git
   cd minimaldoro
   ```

2. **Run the application locally:**
   ```bash
   cargo run
   ```
   Or, if you have the Rune CLI installed and are iterating on `src/ui/`:
   ```bash
   rune dev
   ```

3. **Run checks and tests:**
   ```bash
   cargo fmt --check
   cargo clippy --all-targets
   cargo test
   ```

## Project Structure

```text
minimaldoro/
├── src/
│   ├── main.rs            # Binary entrypoint (#![forbid(unsafe_code)])
│   ├── lib.rs             # App wiring, single-instance, lifecycle & headless app builder
│   ├── state.rs           # Shared AppState, modal state machines, undo stack & scheduler wiring
│   ├── scenes.rs          # Deterministic headless scenes for snapshots & tests
│   ├── legal.rs           # Single-source-of-truth About, Privacy Policy & Terms constants
│   ├── domain/            # Pure business logic (zero OS/UI dependencies)
│   │   ├── model.rs       # Event, EventDraft, WidgetRecord, AppSettings, enums
│   │   ├── date.rs        # DST-immune local calendar math, recurrence & reminder timing
│   │   └── validation.rs  # Draft validation, display clamping, cascade & URL allowlist
│   ├── backend/           # Persistence, backups, scheduling & native OS shell
│   │   ├── db.rs          # Bundled SQLite (WAL, v0→v2 migrations, legacy v1.x migration)
│   │   ├── backup.rs      # Atomic JSON export & validating, deduplicating import
│   │   ├── scheduler.rs   # Due reminders (12h sleep grace), wake planning & tray summary
│   │   └── platform.rs    # Native widgets, tray, notifications, menus, shortcuts & deep links
│   └── ui/                # Rune GPU UI views and design system
│       ├── theme.rs       # Light/Dark Warm Editorial palette & WCAG AA+ swatch tokens
│       ├── icons.rs       # Vector icon definitions
│       ├── components.rs  # Reusable buttons, chips, badges & toast bar
│       ├── main_view.rs   # Dashboard titlebar, spotlight, filter tabs, search & card grid
│       ├── event_card.rs  # Countdown card layout and inline actions
│       ├── widget_view.rs # Responsive cross-platform desktop widget view
│       └── modals.rs      # FirstRun, EventForm, Settings, About & ConfirmDelete modals
├── tests/                 # Integration & headless Rune UI interaction tests
├── docs/                  # GitHub Pages landing page & README screenshots
├── assets/                # Application icons and branding assets
├── Cargo.toml             # Crate manifest, pinned Rune rev & bundle metadata
├── rune.toml              # Rune dev hot-patch & bundle configuration
└── agent.md               # Architecture contract & engineering guardrails
```

## Tech Stack

- **Language:** Rust (Edition 2024)
- **UI & Native Shell:** `rune`, `rune-kit`, `rune-notify` (pinned to the exact same `rev` in `Cargo.toml`)
- **Database:** `rusqlite` with bundled SQLite
- **Date & Serialization:** `chrono`, `serde`, `serde_json`

## Code Style & Engineering Guardrails

- **Zero unsafe code:** `#![forbid(unsafe_code)]` is enforced across the crate.
- **Formatting & lints:** Always run `cargo fmt` and ensure `cargo clippy --all-targets` reports zero warnings.
- **Line endings:** Keep LF line endings across source and documentation files (enforced by `.gitattributes`).
- **Offline-first & private:** Never introduce remote font loads, external tracking scripts, or unprompted background network calls in the desktop app. Keep external URL links validated through `is_allowed_external_url`.
- **Accessibility:** Any new color token or surface must meet WCAG AA+ contrast in both Light and Dark themes. Modals must support `Escape` dismissal (except mandatory first-run legal consent) and scroll cleanly on small viewports.
- **Rune layout & state discipline:** Follow the layout, idle-redraw (`poll`), stable `.key(...)`, and widget min/max size rules documented in [agent.md](agent.md).
- **Single source of truth for version:** Application version is read automatically from `Cargo.toml` via `env!("CARGO_PKG_VERSION")` in `src/legal.rs`. Do not hardcode version strings elsewhere.

## Headless Visual Verification

Whenever you modify UI layout, typography, colors, modals, or desktop widgets, capture and visually inspect headless Rune snapshots before opening a PR:

```bash
# List all registered scenes
cargo run -- --list-scenes --json

# Render Light, Dark, and Widget scenes at 2x scale
cargo run -- --snap out-light.png --scene default --settle --size 780x680 --scale 2 --theme light
cargo run -- --snap out-dark.png --scene dark --settle --size 780x680 --scale 2 --theme dark
cargo run -- --snap out-widget.png --scene widget-upcoming --settle --size 260x168 --scale 2 --theme light

# Inspect layout / accessibility tree
cargo run -- --tree out-tree.json --scene default --settle --size 780x680
```

Verify crisp typography, proper text truncation (no overflow or overlapping buttons), readable contrast in both themes, and clean widget alignment. Remove temporary `out-*.png` / `out-*.json` files before committing unless you are intentionally updating `docs/screenshot-*.png`.

## Commit Messages

Use clear, descriptive messages following [Conventional Commits](https://www.conventionalcommits.org/):

- `feat: add monthly recurrence clamping for short months`
- `fix: clamp off-screen widgets after external monitor disconnect`
- `docs: update headless verification commands in README`
- `test: cover WAL-safe migration from legacy v1.x database`
- `chore: bump pinned Rune commit rev`

## Pull Request Checklist

1. Create a focused branch from `main`:
   ```bash
   git checkout -b feat/your-feature
   ```
2. Keep PRs focused — one feature, refactor, or fix per PR.
3. Run the full verification suite locally:
   - `cargo fmt --check`
   - `cargo clippy --all-targets`
   - `cargo test`
   - Headless `--snap` visual inspection for any UI change (attach before/after screenshots to the PR description)
4. Update `README.md` or `CHANGELOG.md` if you change user-facing behavior.
5. For release PRs, bump `version` in `Cargo.toml` and document changes under `CHANGELOG.md`.

## Reporting Bugs & Feature Requests

- **Bugs:** Open a [GitHub Issue](https://github.com/psb-001/minimaldoro/issues) with steps to reproduce, expected vs. actual behavior, your OS (Windows / Linux + compositor / macOS version), and screenshots if UI-related.
- **Feature Requests:** Open an issue describing the problem you are solving and your proposed approach.
- **Security Vulnerabilities:** Do **not** open a public issue — please follow [SECURITY.md](SECURITY.md).

## License

By contributing, you agree that your contributions will be licensed under the [MIT License](LICENSE).
