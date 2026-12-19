# ADR 0015 — Player.java: what the system knows of the player

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `android/app/src/main/java/io/github/gabialonso/ytmrs/Player.java` → `class Player`

What the system knows of the player: the MediaSession (lock screen, notification,
headset and Bluetooth buttons), audio focus, and the locks that keep streaming going
with the screen off. The player itself is in Rust; this follows what Rust says and
passes the buttons back. Main thread only.
