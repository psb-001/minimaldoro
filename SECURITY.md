# Security Policy

## Reporting a Vulnerability

If you discover a security vulnerability in Minimaldoro, please report it privately so it can be assessed and patched before public disclosure.

**Do NOT open a public GitHub issue for security vulnerabilities.**

Instead, submit a confidential report via **[GitHub Private Security Advisories](https://github.com/psb-001/minimaldoro/security/advisories/new)**.

Please include:
- A clear description of the vulnerability and affected component
- Steps to reproduce or a minimal proof of concept
- Potential impact and affected platforms (Windows, Linux, macOS)
- Any suggested fix or mitigation

## Response Timeline

- **Acknowledgment:** Within 48 hours
- **Initial assessment:** Within 1 week
- **Fix or mitigation:** Depends on severity; critical issues are prioritized for immediate release

## Supported Versions

| Version | Stack | Supported |
|---------|-------|-----------|
| `2.0.x` | Native Rust + Rune (Windows, Linux, macOS) | ✅ Yes |
| `1.0.x` | Legacy Electron (Windows) | ❌ End of Life |
| `< 1.0` | Legacy Electron pre-releases | ❌ No |

Users on v1.0.x should upgrade to v2.0.x; existing local `countdown.db` files are migrated automatically on first launch.

## Security Architecture

### Memory Safety (`#![forbid(unsafe_code)]`)
- The Minimaldoro crate compiles with `#![forbid(unsafe_code)]` across both `src/main.rs` and `src/lib.rs`, preventing unsafe pointer manipulation and memory-corruption bugs in application code.

### 100% Offline Desktop Runtime & Reduced Attack Surface
- **Zero Electron / WebView / Node.js:** v2.0 replaces Chromium and JavaScript runtimes with a native Rust + Rune binary, eliminating browser-engine and IPC preload attack surfaces.
- **Zero Background Network Requests:** The Minimaldoro desktop application collects zero telemetry, analytics, or crash reports, makes zero remote web-font or asset requests, and runs no background auto-updater.
- **External Link Allowlist:** User-clicked links opened from the app are strictly validated by `is_allowed_external_url` (`src/domain/validation.rs`), permitting only trusted HTTPS origins (`https://github.com/psb-001`, `https://psb-001.github.io`, and `https://github.com/anomalyco/rune`) while blocking `http:`, `javascript:`, `file:`, control characters, backslashes, and `..` path traversal.

### Local Storage & Input Validation
- **Transactional SQLite:** All data is stored locally in a per-user SQLite database (`rusqlite` bundled SQLite) configured with `PRAGMA foreign_keys = ON`, `PRAGMA journal_mode = WAL`, `PRAGMA busy_timeout = 5000`, `IMMEDIATE` write transactions, parameterized queries (preventing SQL injection), and an explicit `PRAGMA wal_checkpoint(TRUNCATE)` on shutdown.
- **Strict Domain & Backup Validation:** Event inputs enforce strict character bounds (title ≤ 120 chars, notes ≤ 500 chars) and strict `YYYY-MM-DD` / `HH:MM` parsing. JSON backup imports enforce a 10 MiB payload ceiling, schema version verification, per-entry validation, and deduplication; exports write atomically via a sibling temporary file.
- **Native File Dialogs:** JSON export and import access only the exact file path you explicitly choose in your OS file dialog.

### Least-Privilege System Integration
- Minimaldoro **never requires administrator privileges** to install or run.
- Optional *Launch at Login* uses per-user OS mechanisms via `rune::login_item` (`SMAppService` on macOS, `HKCU` Startup Registry on Windows, XDG autostart `.desktop` on Linux).
- Deep link routing (`minimaldoro://`) validates scheme and route segments strictly (`event/<id>`, `new`, `widget/<id>`, `settings`) and ignores malformed or foreign URLs.

### Code Signing
- Community release builds are currently **not code signed**.
- Windows SmartScreen or macOS Gatekeeper may display an unrecognized-publisher prompt on first launch; verify you downloaded the package from the official GitHub Releases page.

## Best Practices for Users

- Download Minimaldoro only from the [official GitHub Releases page](https://github.com/psb-001/minimaldoro/releases) or build directly from source.
- Keep Minimaldoro updated to the latest `2.0.x` release.
- Treat exported JSON backup files as personal data if your event titles or notes contain private details.
- Review the [Privacy Policy](https://psb-001.github.io/minimaldoro/#privacy) (also available verbatim inside **About & Legal** in the app).
