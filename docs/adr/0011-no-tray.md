# ADR 0011 — Android: no tray

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/android/tray.rs` → the module header

Android: no tray. `Tray::new` fails with `Unsupported`, so "Close to tray" never
takes effect and the setting says why.
