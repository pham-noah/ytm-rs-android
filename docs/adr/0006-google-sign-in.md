# ADR 0006 — Sign in with Google: a WebView in LoginActivity

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/android/login.rs` → the module header

"Sign in with Google" on Android: the Kotlin `LoginActivity` shows Google's sign-in
page in a WebView and, once it lands on music.youtube.com with a session, hands back
the youtube.com `Cookie` header (HttpOnly cookies included, read from CookieManager).
