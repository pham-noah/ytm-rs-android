# ADR 0016 — Bridge: the JNI bridge class

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `android/app/src/main/java/io/github/gabialonso/ytmrs/Bridge.java` → `class Bridge`

The JNI bridge. Rust calls the static methods below from its own threads (see
src/android/mod.rs); the native methods are implemented in Rust.
