# ADR 0010 — Android: no system-wide media shortcuts

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/android/hotkeys.rs` → the module header

A phone has no system-wide shortcuts: no keyboard to grab the combinations from, and
nothing else to control while it's in the background. The settings' Shortcuts tab is
left out too (see `hidden_tab`), so this is the whole of it.
