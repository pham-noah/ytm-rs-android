//! Android: no tray. `Tray::new` fails with [`Unsupported`], so "Close to tray" never
//! takes effect and the setting says why.

/// What the tray's icon and menu ask the app to do: the same list as the desktop's, since
/// the settings and `integrations.rs` name every one of them, though nothing sends them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    Click,
    Toggle,
    PlayPause,
    Next,
    Prev,
    Recognize,
    Quit,
}

/// A tray can't be made here: a phone has no desktop to put it in.
#[derive(Debug)]
pub struct Unsupported(pub String);

impl std::fmt::Display for Unsupported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Unsupported {}

/// How soon a second click makes a double-click: it never happens without a tray.
pub fn double_click_time() -> std::time::Duration {
    std::time::Duration::from_millis(500)
}

pub struct Tray;

impl Tray {
    pub fn new(_icon: &crate::appicon::Variant, _wake: impl Fn() + Send + Sync + Clone + 'static) -> anyhow::Result<Self> {
        Err(Unsupported("a phone has no tray".to_owned()).into())
    }

    pub fn set_shown(&mut self, _shown: bool) {}

    pub fn set_now(&mut self, _song: Option<(&str, &str)>, _playing: bool) {}
}

pub fn take() -> Vec<Cmd> {
    Vec::new()
}

/// The UI may be losing focus because a tray icon or menu is being used. Never, here.
pub fn interacting() -> bool {
    false
}

/// The frame that saw the tray interaction has now handled focus and tray commands.
pub fn finish_interaction() {}
