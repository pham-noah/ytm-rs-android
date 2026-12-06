//! A phone has no system-wide shortcuts: no keyboard to grab the combinations from, and
//! nothing else to control while it's in the background. The settings' Shortcuts tab is
//! left out too (see `hidden_tab`), so this is the whole of it.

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
