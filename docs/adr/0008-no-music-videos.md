# ADR 0008 — Android: no music videos; the MP4 helpers stay for the audio path

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/android/video.rs` → the module header

Android: no music videos (CPU decoding costs too much battery). A player fails at
once, so the cover art stays.

The MP4 byte helpers at the top are here for the audio path (`stream.rs`, `m4a.rs`),
which reads the same boxes to find where a song's parts are.
