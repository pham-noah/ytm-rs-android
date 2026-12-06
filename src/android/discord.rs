//! Android: no Discord Rich Presence. There is no local Discord to hand a card to, so the
//! client never starts; the card's shape still lives in `discord_data.rs` for the settings.

pub use crate::discord_data::*;

/// The client: never there.
pub struct Discord;

impl Discord {
    pub fn spawn() -> Option<Self> {
        None
    }

    pub fn set(&self, _card: Option<Card>) {}
}
