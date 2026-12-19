# ADR 0009 — Android: no Chromecast

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/android/chromecast.rs` → the module header

Casting to a Chromecast speaker: not in the Android build. It needs the speaker's
control channel over OpenSSL (native-tls), which the NDK has no build of, and a phone
casts with its own picker. The app's settings leave the output device out (see
`hidden_setting`), so this is only here to satisfy `destination.rs`.
