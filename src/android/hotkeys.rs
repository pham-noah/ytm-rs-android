//! See `docs/adr/0010-no-shortcuts.md`.

/// The shortcuts' state, as the app holds it: on a phone, nothing.
#[derive(Default)]
pub struct State;

impl State {
    pub fn new(_dir: &std::path::Path) -> Self {
        Self
    }

    /// Whether a combination is being recorded for a command: never on a phone.
    pub fn capturing(&self) -> bool {
        false
    }
}
