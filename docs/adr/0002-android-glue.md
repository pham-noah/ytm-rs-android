# ADR 0002 — Android glue: the NativeActivity entry, and the JNI bridge to Kotlin

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/android/mod.rs` → the module header

Android glue: the NativeActivity entry point and the JNI bridge to the Kotlin side
(`android/app/src/main/java/.../Bridge.java`).

Rust → Kotlin: static methods on `Bridge`, called through `call`.
Kotlin → Rust: the `Java_..._Bridge_*` functions in the modules that handle them
(sign-in in `login.rs`, media buttons in `media.rs`).
