# Implementation plan

- [x] Define app modules and implement shared image/settings core plus CLI path.
- [x] Build the egui workspace, clipboard workflow, navigation, crop, color picker, and status bar.
- [x] Add export settings, native save dialog, remembered settings, reset, and tooltips/shortcuts.
- [x] Run formatting, core tests, and a final build; fix compile/quality issues found.

## Verification

- `cargo fmt --all`, `cargo test`, and `cargo check` pass.
- `cargo build --target-dir target/verify` passes. The default target build was blocked because Windows denied replacing a locked `target/debug/ghd_crop.exe`.
- GUI launch and screenshot review intentionally deferred for first-pass user feedback.
