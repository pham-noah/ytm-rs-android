# ADR 0018 — The Discord card's shape: data kept apart from the client

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/discord_data.rs` → the module header

The Discord card's shape its settings are saved in: what a presence says and how the
card looks. Kept apart from the client (`discord.rs`), since the phone has no Discord
to talk to but still draws the settings and the card.
