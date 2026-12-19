# ADR 0017 — MainActivity: the NativeActivity subclass

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `android/app/src/main/java/io/github/gabialonso/ytmrs/MainActivity.java` → `class MainActivity`

The egui app. NativeActivity loads libytm_rs.so and runs its `android_main` on a
thread of its own; this subclass tells Rust when the app is on screen and keeps the
player alive across Back.
