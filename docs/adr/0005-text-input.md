# ADR 0005 — Typing on the phone: a Java TextInput view

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/android/text.rs` → the module header

Typing on the phone's keyboard. NativeActivity's own view isn't a text editor, so a
keyboard sends it only keys its key map knows: no "ñ" or "á", no words committed from
suggestions. Instead the Java `TextInput` view takes the keyboard while an egui text
field has focus and passes what's typed here, where it becomes egui events.
