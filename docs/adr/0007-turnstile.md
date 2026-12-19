# ADR 0007 — Cloudflare Turnstile: the challenge page in a WebView

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/android/turnstile.rs` → the module header

Cloudflare Turnstile for the Better Lyrics API on Android, done as the desktop build
does it (src/turnstile.rs): the API's own challenge page runs in a WebView (the Java
`Turnstile`) and its widget reports the token. It normally passes without being seen;
if Cloudflare wants an interaction while the app is on screen, the page shows in a
dialog. Nothing here solves or forges the challenge.
