# ytm-rs-android — architecture decision records

Decisions moved out of the code's comments by the 2026-12-19 comment audit
(`docs/comment-audit-2026-12-19.md`). Each one is linked from a one-line pointer where the
comment used to sit:

    //! See `docs/adr/NNNN-slug.md`.

Every ADR here is a decision of the fork's own code (`src/lib.rs`, `src/sync.rs`,
`src/discord_data.rs`, `src/ui/mobile.rs`, `src/android/`, `android/app/src/main/java/`), not
of an upstream file: upstream's comments stay as upstream wrote them, so picking their
commits stays clean.

| # | Decision | Source |
|---|---|---|
| [0001](0001-android-build.md) | The Android build: a cdylib beside an untouched main.rs | `src/lib.rs` → the module header |
| [0002](0002-android-glue.md) | Android glue: the NativeActivity entry, and the JNI bridge to Kotlin | `src/android/mod.rs` → the module header |
| [0003](0003-phone-layout.md) | The phone layout lives in one module | `src/ui/mobile.rs` → the module header |
| [0004](0004-media-session.md) | Media on Android: a MediaSession in Kotlin, the player in Rust | `src/android/media.rs` → the module header |
| [0005](0005-text-input.md) | Typing on the phone: a Java TextInput view | `src/android/text.rs` → the module header |
| [0006](0006-google-sign-in.md) | Sign in with Google: a WebView in LoginActivity | `src/android/login.rs` → the module header |
| [0007](0007-turnstile.md) | Cloudflare Turnstile: the challenge page in a WebView | `src/android/turnstile.rs` → the module header |
| [0008](0008-no-music-videos.md) | Android: no music videos; the MP4 helpers stay for the audio path | `src/android/video.rs` → the module header |
| [0009](0009-no-chromecast.md) | Android: no Chromecast | `src/android/chromecast.rs` → the module header |
| [0010](0010-no-shortcuts.md) | Android: no system-wide media shortcuts | `src/android/hotkeys.rs` → the module header |
| [0011](0011-no-tray.md) | Android: no tray | `src/android/tray.rs` → the module header |
| [0012](0012-no-discord.md) | Android: no Discord Rich Presence; the card's shape stays | `src/android/discord.rs` → the module header |
| [0013](0013-poison-proof-locks.md) | Poison-proof lock guards | `src/sync.rs` → the module header |
| [0014](0014-playback-service.md) | PlaybackService: the foreground service and the app's media browser | `android/app/src/main/java/io/github/gabialonso/ytmrs/PlaybackService.java` → `class PlaybackService` |
| [0015](0015-player-system.md) | Player.java: what the system knows of the player | `android/app/src/main/java/io/github/gabialonso/ytmrs/Player.java` → `class Player` |
| [0016](0016-jni-bridge.md) | Bridge: the JNI bridge class | `android/app/src/main/java/io/github/gabialonso/ytmrs/Bridge.java` → `class Bridge` |
| [0017](0017-main-activity.md) | MainActivity: the NativeActivity subclass | `android/app/src/main/java/io/github/gabialonso/ytmrs/MainActivity.java` → `class MainActivity` |
| [0018](0018-discord-card-data.md) | The Discord card's shape: data kept apart from the client | `src/discord_data.rs` → the module header |
