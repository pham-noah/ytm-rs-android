# ADR 0001 — The Android build: a cdylib beside an untouched main.rs

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/lib.rs` → the module header

The Android build: a cdylib whose `android_main` NativeActivity starts.

Desktop builds keep using `main.rs` untouched (this file is empty there), so merging
upstream stays simple. The module list mirrors `main.rs`; modules that only make
sense on a desktop are swapped for the Android versions in `src/android/`.
