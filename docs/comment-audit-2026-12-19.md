# ytm-rs-android — comment audit, 2026-12-19

The workspace comment-audit rule applied to this repo: what the comments are, the
tautologies cut, the stale path fixed, 18 module headers moved to `docs/adr/`, and a
comment-line ratchet over the fork's own files.

## The numbers

Measured with `comment_audit.py src android/app/src --repo .` (the workspace pre-pass,
extended to read Rust and Java for this run):

| | files | lines | comment units | comment lines | share of lines |
|---|---|---|---|---|---|
| before | 150 | 114,409 | 9,793 (56 doc blocks, 9,737 line threads) | 14,722 | 12.9 % |
| after | 150 | 114,341 | 9,790 (55 doc blocks, 9,735 line threads) | 14,654 | 12.8 % |

Two owners in one tree:

| owner | files | units | comment lines |
|---|---|---|---|
| this fork's own files | 23 | 354 | 617 → 549 |
| upstream's files | 127 | 9,439 | 14,105 |

95.8 % of the comment lines are upstream's.

## What the comments are

### The fork's own files — reviewed in full (354 units)

- **Decision Record — 350 of 354.** The phone layout (`src/ui/mobile.rs`), the JNI bridge
  (`src/android/mod.rs`, `Bridge.java`), the MediaSession and the foreground service
  (`media.rs`, `Player.java`, `PlaybackService.java`), the text input, the stubs that say
  why a desktop feature is absent: rationale, measured numbers, the failure each line
  prevents.
- **Tautology — 3 cut:**
  - `src/android/media.rs` — "A song starts playing at `at`." over `pub fn start(&mut self, at: Duration)`
  - `src/ui/mobile.rs` — "// Transport." — a bare label over the transport row
  - `Player.java` — "The app is closing: the system forgets the player." over `void release()`
- **Stale — 1 fixed:** the `src/android/mod.rs` header named the bridge `Bridge.kt`; the
  file is `Bridge.java` (there has never been a Kotlin file). The header moved to ADR 0002
  with the name corrected.
- **Excuse — 0.** No TODO / FIXME / HACK / XXX anywhere under `src/` or `android/app/src`
  (grep: 0). The tool's 12 "for now" hits are the phrase "for now playing" / "asked for now".

### Upstream's files — left alone (127 files, 9,439 units, 14,105 comment lines)

Upstream's comments are upstream's to change. The fork lives by picking their commits, and
a rewrite of their comments in this tree would make every pick conflict. The tool's
candidates there — 1,999 short one-line `///` docs on items, 60 unresolved backticked names
(mostly module names and API paths), 11 "for now" — were not acted on and are not counted by
the ratchet.

## The ADR move — 18 ADRs in `docs/adr/`

The fork's module headers are the decisions of the Android build, one per module: each moved
to `docs/adr/NNNN-<slug>.md` (index: `docs/adr/README.md`) and replaced in the code by one
line, e.g. `//! See \`docs/adr/0001-android-build.md\`.` The prose is verbatim except for
KDoc/bracket references made plain.

| ADR | Decision | Source |
|---|---|---|
| [0001](adr/0001-android-build.md) | The Android build: a cdylib beside an untouched main.rs | `src/lib.rs` → the module header |
| [0002](adr/0002-android-glue.md) | Android glue: the NativeActivity entry, and the JNI bridge to Kotlin | `src/android/mod.rs` → the module header |
| [0003](adr/0003-phone-layout.md) | The phone layout lives in one module | `src/ui/mobile.rs` → the module header |
| [0004](adr/0004-media-session.md) | Media on Android: a MediaSession in Kotlin, the player in Rust | `src/android/media.rs` → the module header |
| [0005](adr/0005-text-input.md) | Typing on the phone: a Java TextInput view | `src/android/text.rs` → the module header |
| [0006](adr/0006-google-sign-in.md) | Sign in with Google: a WebView in LoginActivity | `src/android/login.rs` → the module header |
| [0007](adr/0007-turnstile.md) | Cloudflare Turnstile: the challenge page in a WebView | `src/android/turnstile.rs` → the module header |
| [0008](adr/0008-no-music-videos.md) | Android: no music videos; the MP4 helpers stay for the audio path | `src/android/video.rs` → the module header |
| [0009](adr/0009-no-chromecast.md) | Android: no Chromecast | `src/android/chromecast.rs` → the module header |
| [0010](adr/0010-no-shortcuts.md) | Android: no system-wide media shortcuts | `src/android/hotkeys.rs` → the module header |
| [0011](adr/0011-no-tray.md) | Android: no tray | `src/android/tray.rs` → the module header |
| [0012](adr/0012-no-discord.md) | Android: no Discord Rich Presence; the card's shape stays | `src/android/discord.rs` → the module header |
| [0013](adr/0013-poison-proof-locks.md) | Poison-proof lock guards | `src/sync.rs` → the module header |
| [0014](adr/0014-playback-service.md) | PlaybackService: the foreground service and the app's media browser | `PlaybackService.java` → `class PlaybackService` |
| [0015](adr/0015-player-system.md) | Player.java: what the system knows of the player | `Player.java` → `class Player` |
| [0016](adr/0016-jni-bridge.md) | Bridge: the JNI bridge class | `Bridge.java` → `class Bridge` |
| [0017](adr/0017-main-activity.md) | MainActivity: the NativeActivity subclass | `MainActivity.java` → `class MainActivity` |
| [0018](adr/0018-discord-card-data.md) | The Discord card's shape: data kept apart from the client | `src/discord_data.rs` → the module header |

18 blocks out (83 comment lines), 18 pointer lines in, 3 tautology lines cut: the tree went
114,409 → 114,341 lines.

## The ratchet

`scripts/comment_ratchet.py` counts comment lines per fork file (the same scan as the audit
tool, inline) and fails when a file goes above `scripts/comment-baseline.json`:

- `scripts/comment-baseline.json` — 23 fork files, 549 comment lines; the 132 upstream
  paths are listed and left out.
- Wired into `.github/workflows/tests.yml` (Linux leg, after clippy):
  `python3 scripts/comment_ratchet.py`.
- `--write` lowers the baseline to the tree (used for this commit: 617 → 549).
- A new fork file that carries comments fails until `--write` adds it; upstream files are
  never counted.

## Verified

- `cargo +stable check --locked --profile androidfast --target x86_64-linux-android --lib`:
  `Finished` in 1m 17s, exit 0 — one pre-existing `unreachable expression` warning in
  `src/downloads.rs:144`, not from this change.
- `./gradlew -q :app:compileDebugJavaWithJavac`: exit 0.
- `python3 scripts/comment_ratchet.py` → `comment ratchet: pass - 23 fork files, 549 comment
  lines, none above its baseline`; a probe comment added to `src/sync.rs` fails it
  (`5 comment lines, baseline 4`), and it passes again once reverted.
- `comment_audit.py src android/app/src` → 150 files, 114,341 lines, 9,790 units, 14,654
  comment lines (12.8 %).
