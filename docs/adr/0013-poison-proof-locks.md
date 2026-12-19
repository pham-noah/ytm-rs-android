# ADR 0013 — Poison-proof lock guards

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/sync.rs` → the module header

Poison-proof lock guards: recovering the guard after a panic instead of
unwrapping, so one panic under lock doesn't take every later lock with it.
