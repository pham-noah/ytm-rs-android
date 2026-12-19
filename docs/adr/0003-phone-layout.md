# ADR 0003 — The phone layout lives in one module

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/ui/mobile.rs` → the module header

The phone layout (the Android build held upright): the same pages, rows, cards, now
playing and settings as the desktop window, in a phone's chrome. A mini player and
tabs along the bottom take the sidebar's and the player bar's place; in now playing
the bottom area holds its seek bar and buttons instead.

Everything phone-only lives here, so the shared code only asks `phone` at the few
places where the two layouts part.
