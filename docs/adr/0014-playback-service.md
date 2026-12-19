# ADR 0014 — PlaybackService: the foreground service and the app's media browser

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `android/app/src/main/java/io/github/gabialonso/ytmrs/PlaybackService.java` → `class PlaybackService`

Keeps the process in the foreground while music plays, so Android doesn't stop it
with the screen off, and shows the media notification. While paused the notification
stays (and can be swiped away) but the service is no longer in the foreground.

It is the app's media browser too: Android Auto, Wear, a car's screen and anything
else that speaks `MediaBrowser` see "Up next" — the queue from the song playing
down — and can pick a row, which plays it here. Rust hands the list over as JSON
(`Bridge#setQueue`); a pick comes back as `Bridge#onQueuePlay`.
