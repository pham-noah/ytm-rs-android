//! See `docs/adr/0012-no-discord.md`.

pub use crate::discord_data::*;

/// The client: never there.
pub struct Discord;

impl Discord {
    pub fn spawn() -> Option<Self> {
        None
    }

    pub fn set(&self, _card: Option<Card>) {}
}
