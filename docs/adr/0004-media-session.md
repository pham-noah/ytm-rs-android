# ADR 0004 — Media on Android: a MediaSession in Kotlin, the player in Rust

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/android/media.rs` → the module header

Android media integration: a `MediaSession` in the Kotlin `PlaybackService` (lock
screen, notification, headset and Bluetooth buttons). The service also keeps the
process in the foreground so audio goes on with the screen off.

Rust sends the song and the play state; the buttons come back through
`Bridge.onMediaCommand` as `MediaControlEvent`s, the same events souvlaki gives
the desktop builds.
