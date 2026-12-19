# ADR 0012 — Android: no Discord Rich Presence; the card's shape stays

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/android/discord.rs` → the module header

Android: no Discord Rich Presence. There is no local Discord to hand a card to, so the
client never starts; the card's shape still lives in `discord_data.rs` for the settings.
