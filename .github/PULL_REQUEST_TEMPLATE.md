## Summary

<!-- Briefly describe what this pull request changes and why. -->

## Related Issue

<!-- Link any related issues using GitHub keywords (e.g., Fixes #123, Closes #456, or N/A). -->

- Closes #

## Type of Change

- [ ] Bug fix (non-breaking change that fixes an issue)
- [ ] New feature (non-breaking change that adds functionality)
- [ ] Breaking change (fix or feature causing existing behavior or storage schema to change)
- [ ] Refactor / Performance improvement
- [ ] UI / Visual polish
- [ ] Documentation / CI / Packaging

## Verification Checklist

- [ ] Formatting verified with `cargo fmt --check`
- [ ] Lints pass cleanly with `cargo clippy --all-targets -- -D warnings`
- [ ] Tests pass with `cargo test --all-targets`
- [ ] Crate-wide `#![forbid(unsafe_code)]` is preserved (no `unsafe` code introduced)
- [ ] Headless Rune `--snap` visual check run for UI changes (e.g., `cargo run -- --snap target/smoke.png --scene default --settle --size 780x680 --scale 1`) or N/A
- [ ] Cross-platform impact evaluated for **Windows**, **Linux** (Wayland & X11), and **macOS** (windowing, tray/menu bar, notifications, file paths)

## Screenshots / Visual Proof

<!-- For UI, layout, or widget changes, attach before/after screenshots or headless `--snap` renders. Leave blank or write N/A for non-visual changes. -->
