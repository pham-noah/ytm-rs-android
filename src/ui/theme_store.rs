//! Themes from outside the app: installed from where they're shared (a link, or a card in
//! Settings › Themes) or from a file, and removed again.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::theme_updates::{Updates, may_ask_unasked};
use super::App;
use crate::preset::{self, InstallError};
use crate::themes_site::{self, Card, FetchError, Version};

/// The list in Settings is asked for again after this long, while it's on show; sooner
/// when the last answer was none.
const TOP_FOR: Duration = Duration::from_secs(10 * 60);
const TOP_RETRY: Duration = Duration::from_secs(60);
/// The list as last heard, kept for the next run. A larger file isn't one.
const TOP_FILE: &str = "theme-gallery.json";
const TOP_FILE_MAX: u64 = 256 * 1024;

/// How long until the list is asked for again: `asked` is how long ago it last was (never,
/// if `None`) and `failed` whether that got no answer. Zero when it's due.
fn top_due_in(asked: Option<Duration>, failed: bool) -> Duration {
    let every = if failed { TOP_RETRY } else { TOP_FOR };
    asked.map_or(Duration::ZERO, |ago| every.saturating_sub(ago))
}

/// What came back from a thread or the backend.
pub(super) enum Event {
    /// A theme's file from the site. `show`: it came by a link, so Settings opens on it.
    Downloaded { slug: String, file: Result<String, FetchError>, show: bool },
    /// The most downloaded themes.
    Top(Result<Vec<Card>, FetchError>),
    /// A theme file picked in Settings.
    Picked(Result<String, Failure>),
    /// The version of every theme on the site.
    Versions(Vec<Version>),
    /// A newer version of an installed theme.
    Updated { slug: String, file: Result<String, FetchError> },
    /// A theme in use that came with the app before.
    Restored { slug: String, file: Result<String, FetchError> },
    /// The path of the picture of an installed theme, asked for on its own (`ask_picture`).
    Picture { slug: String, image: String },
}

pub(super) struct Themes {
    pub(super) tx: crossbeam_channel::Sender<Event>,
    rx: crossbeam_channel::Receiver<Event>,
    /// Being downloaded: asked for again meanwhile, a theme isn't fetched twice.
    installing: HashSet<String>,
    /// The most downloaded themes, as last heard, in this run or (`top_read`) before it, when
    /// they were asked for, whether the answer is still to come, and whether the last one
    /// was none.
    top: Vec<Card>,
    top_read: bool,
    top_asked: Option<Instant>,
    top_loading: bool,
    top_failed: bool,
    /// Each installed theme's picture on the site, read once from beside its file.
    images: HashMap<String, Option<String>>,
    /// The themes whose picture was asked for on its own in this run, whatever the answer.
    pub(super) pictures_asked: HashSet<String>,
    pub(super) updates: Updates,
}

impl Themes {
    pub(super) fn new(updates: Updates) -> Self {
        Self { updates, ..Self::default() }
    }

    /// Notes the picture of the theme `id`, if it's an installed one.
    fn note_picture(&mut self, dir: &Path, id: &str, image: &str) {
        if preset::is_installed(id) && noted_image(dir, id).as_deref() != Some(image) {
            note_image(dir, id, image);
            self.images.remove(id);
        }
    }

    /// Whether the picture of the installed theme `id`, looked for beside its file, is still to
    /// be asked for: none is noted, the theme is from the site by its `source`, and it wasn't
    /// asked for in this run.
    fn lacks_picture(&self, id: &str, source: &str) -> bool {
        matches!(self.images.get(id), Some(None)) && themes_site::version_of(source, id).is_some() && !self.pictures_asked.contains(id)
    }
}

impl Default for Themes {
    fn default() -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        Self { tx, rx, installing: HashSet::new(), top: Vec::new(), top_read: false, top_asked: None, top_loading: false, top_failed: false, images: HashMap::new(), pictures_asked: HashSet::new(), updates: Updates::default() }
    }
}

/// Why a theme wasn't installed, as it's told: one message each (`say`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Failure {
    Unreachable,
    NotFound,
    Newer,
    Invalid,
    Save,
    /// The site has no address yet, so there's nowhere to download from.
    NoSite,
}

impl From<FetchError> for Failure {
    fn from(e: FetchError) -> Self {
        match e {
            FetchError::Unreachable => Failure::Unreachable,
            FetchError::NotFound => Failure::NotFound,
            FetchError::TooLarge => Failure::Invalid,
            FetchError::NoSite => Failure::NoSite,
        }
    }
}

impl Failure {
    /// `None` for a built-in theme's id: that one is picked instead, which is no failure.
    pub(super) fn of(e: &InstallError) -> Option<Failure> {
        match e {
            InstallError::NewerFormat => Some(Failure::Newer),
            InstallError::TooLarge | InstallError::Invalid(_) => Some(Failure::Invalid),
            InstallError::Io(_) => Some(Failure::Save),
            InstallError::BuiltIn => None,
        }
    }

    pub(super) fn say(self) -> &'static str {
        match self {
            Failure::Unreachable => crate::tr!("themes-failed-unreachable"),
            Failure::NotFound => crate::tr!("themes-failed-not-found"),
            Failure::Newer => crate::tr!("themes-failed-newer"),
            Failure::Invalid => crate::tr!("themes-failed-invalid"),
            Failure::Save => crate::tr!("themes-failed-save"),
            Failure::NoSite => crate::tr!("themes-failed-no-site"),
        }
    }
}

/// The id a theme file gives itself, if it's a file with one.
pub(super) fn id_in(json: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Named {
        id: String,
    }
    serde_json::from_str::<Named>(json).ok().map(|n| n.id)
}

/// Where an installed theme's picture is noted: not `.json`, which is a theme's own file.
fn image_note(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.meta"))
}

/// The picture noted for an installed theme, if it's one of the site's.
fn noted_image(dir: &Path, id: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Note {
        image: String,
    }
    let note = image_note(dir, id);
    // A note is one short line: anything longer isn't one.
    if std::fs::metadata(&note).ok()?.len() > 1024 {
        return None;
    }
    let image = serde_json::from_str::<Note>(&std::fs::read_to_string(note).ok()?).ok()?.image;
    themes_site::valid_image(&image).then_some(image)
}

fn note_image(dir: &Path, id: &str, image: &str) {
    if let Err(e) = std::fs::write(image_note(dir, id), serde_json::json!({ "image": image }).to_string()) {
        log::warn!("theme {id}: its picture wasn't noted: {e}");
    }
}

/// The list as it was kept in `dir`, checked as the site's own answer is.
fn kept_top(dir: &Path) -> Vec<Card> {
    let file = dir.join(TOP_FILE);
    if std::fs::metadata(&file).map_or(true, |m| m.len() > TOP_FILE_MAX) {
        return Vec::new();
    }
    std::fs::read_to_string(file).map(|text| themes_site::cards(&text)).unwrap_or_default()
}

fn keep_top(dir: &Path, cards: &[Card]) {
    if let Err(e) = crate::cache::write_atomic(&dir.join(TOP_FILE), themes_site::cards_json(cards).as_bytes()) {
        log::warn!("themes: the list wasn't kept: {e}");
    }
}

/// A theme file picked from disk, read if it's no larger than a theme may be.
fn read_theme_file(path: &Path) -> Result<String, Failure> {
    let unread = |e: std::io::Error| {
        log::warn!("theme file {}: {e}", path.display());
        Failure::Invalid
    };
    if std::fs::metadata(path).map_err(unread)?.len() > preset::MAX_THEME_BYTES as u64 {
        log::warn!("theme file {}: too large", path.display());
        return Err(Failure::Invalid);
    }
    std::fs::read_to_string(path).map(|text| text.trim_start_matches('\u{feff}').to_owned()).map_err(unread)
}

impl App {
    pub(super) fn themes_dir(&self) -> PathBuf {
        preset::themes_dir(self.backend.data_dir())
    }

    /// Changes the theme, as a click on its card in Settings does.
    pub(super) fn set_theme(&mut self, id: &str) {
        if self.theme_id == id {
            return;
        }
        self.theme_id = id.to_owned();
        // The blur is baked into the art when it arrives: the same song needs it again.
        self.art_key = None;
        self.request_art();
    }

    /// Settings › Themes, for a theme that came by a link. Not over the full-screen player.
    fn show_themes(&mut self) {
        if self.fullscreen {
            return;
        }
        self.go(super::Page::Settings);
        self.settings_tab = super::pages::SettingsTab::Themes;
        self.settings_page = true;
    }

    /// Installs the shared theme `slug` and changes to it: downloaded again if it's here
    /// already, which is how a newer version of it arrives. A built-in theme's id only
    /// picks that theme. `show`: asked for by a link, not from Settings.
    pub(super) fn install_theme(&mut self, slug: String, show: bool) {
        if preset::is_builtin(&slug) {
            self.set_theme(&slug);
            self.toast(crate::tr!("themes-applied", name = preset::get(&slug).name.as_str()));
            if show {
                self.show_themes();
            }
            return;
        }
        // Nowhere to download it from: said, and nothing is asked.
        if themes_site::base().is_none() {
            self.toast(Failure::NoSite.say());
            return;
        }
        if !self.themes.installing.insert(slug.clone()) {
            return;
        }
        log::info!("themes: installing {slug}");
        let (tx, backend) = (self.themes.tx.clone(), self.backend.clone());
        self.backend.spawn(async move {
            let file = themes_site::download(&slug, false).await;
            let _ = tx.send(Event::Downloaded { slug, file, show });
            backend.wake();
        });
    }

    /// Removes an installed theme; the app's own takes its place if it was in use.
    pub(super) fn remove_theme(&mut self, id: &str) {
        let name = preset::get(id).name.clone();
        let dir = self.themes_dir();
        if !preset::remove(&dir, id) {
            self.toast(crate::tr!("themes-remove-failed", name = name));
            return;
        }
        let _ = std::fs::remove_file(image_note(&dir, id));
        self.themes.images.remove(id);
        self.themes.pictures_asked.remove(id);
        self.themes.updates.installed_changed();
        if self.theme_id == id {
            self.set_theme(preset::DEFAULT_ID);
        }
        // Its lyrics too: left saved, one the app came with would be fetched again.
        if self.lyric_prefs.look.as_deref() == Some(id) {
            self.lyric_prefs.look = None;
        }
        self.toast(crate::tr!("themes-removed", name = name));
    }

    /// Settings › Themes › Import theme file: picked and read on its own thread.
    pub(super) fn pick_theme_file(&self, ctx: &egui::Context) {
        // Android: no system picker in this port yet, so a theme file can't be picked here.
        #[cfg(target_os = "android")]
        let _ = ctx;
        #[cfg(not(target_os = "android"))]
        {
            let (tx, ctx) = (self.themes.tx.clone(), ctx.clone());
            std::thread::spawn(move || {
                let dialog = rfd::FileDialog::new().set_title(crate::tr!("themes-import")).add_filter("JSON", &["json"]);
                if let Some(path) = super::picking(|| dialog.pick_file()) {
                    let _ = tx.send(Event::Picked(read_theme_file(&path)));
                    ctx.request_repaint();
                }
            });
        }
    }

    /// The theme `id` is here now, or is a newer version of itself. In use already, `set_theme`
    /// would see no change, but the cover's blur is baked into the art as the old look had it.
    pub(super) fn theme_replaced(&mut self, id: &str) {
        self.themes.images.remove(id);
        self.themes.updates.installed_changed();
        if self.theme_id == id {
            self.art_key = None;
            self.request_art();
        }
    }

    /// A theme file that arrived: installed and changed to, or said why not. `slug`: the
    /// id it was asked for by, which the file must be for.
    fn install_theme_file(&mut self, json: &str, slug: Option<&str>) -> bool {
        if slug.is_some_and(|slug| id_in(json).as_deref() != Some(slug)) {
            log::warn!("themes: the file for {} is not that theme's", slug.unwrap_or_default());
            self.toast(Failure::Invalid.say());
            return false;
        }
        let dir = self.themes_dir();
        match preset::install(&dir, json) {
            Ok(p) => {
                log::info!("themes: installed {}", p.id);
                // Its picture: from the list at once, or asked for if it's a theme from the site
                // that the list doesn't have. One noted before stays until there's an answer.
                if let Some(image) = self.themes.top.iter().find(|c| c.slug == p.id).and_then(|c| c.image.clone()) {
                    note_image(&dir, &p.id, &image);
                } else if slug.is_some() || themes_site::version_of(&p.source, &p.id).is_some() {
                    self.ask_picture(&p.id);
                }
                self.theme_replaced(&p.id);
                self.set_theme(&p.id);
                self.toast(crate::tr!("themes-installed-toast", name = p.name.as_str()));
                true
            }
            Err(e) => {
                log::warn!("themes: not installed: {e:?}");
                match Failure::of(&e) {
                    Some(failure) => self.toast(failure.say()),
                    // A built-in theme's file: that theme is here already.
                    None => {
                        let id = id_in(json).unwrap_or_default();
                        self.set_theme(&id);
                        self.toast(crate::tr!("themes-already-included", name = preset::get(&id).name.as_str()));
                    }
                }
                false
            }
        }
    }

    /// Every frame: what the downloads and the file picker handed over.
    pub(super) fn themes_poll(&mut self) {
        while let Ok(event) = self.themes.rx.try_recv() {
            match event {
                Event::Downloaded { slug, file, show } => {
                    self.themes.installing.remove(&slug);
                    match file {
                        Ok(json) => {
                            if self.install_theme_file(&json, Some(&slug)) && show {
                                self.show_themes();
                            }
                        }
                        Err(e) => {
                            log::warn!("themes: {slug} not downloaded: {e:?}");
                            self.toast(Failure::from(e).say());
                        }
                    }
                }
                Event::Top(top) => {
                    self.themes.top_loading = false;
                    self.themes.top_failed = top.is_err();
                    match top {
                        Ok(cards) => {
                            // The pictures of the installed ones among them, which may be newer.
                            let dir = self.themes_dir();
                            for (c, image) in cards.iter().filter_map(|c| Some((c, c.image.as_deref()?))) {
                                self.themes.note_picture(&dir, &c.slug, image);
                            }
                            self.themes.top_read = true;
                            if self.themes.top != cards {
                                let (dir, kept) = (self.backend.data_dir().to_owned(), cards.clone());
                                std::thread::spawn(move || keep_top(&dir, &kept));
                                self.themes.top = cards;
                            }
                        }
                        // What was listed before stays; with nothing, that's said.
                        Err(e) => log::warn!("themes: no list: {e:?}"),
                    }
                }
                Event::Picked(Ok(json)) => {
                    self.install_theme_file(&json, None);
                }
                Event::Picked(Err(failure)) => self.toast(failure.say()),
                Event::Versions(versions) => self.theme_versions(&versions),
                Event::Updated { slug, file } => self.theme_updated(&slug, file),
                Event::Restored { slug, file } => self.theme_restored(&slug, file),
                Event::Picture { slug, image } => {
                    let dir = self.themes_dir();
                    self.themes.note_picture(&dir, &slug, &image);
                }
            }
        }
    }

    /// The most downloaded themes, for Settings › Themes while it's on show: asked for the
    /// first time it is, and again every so often, sooner after no answer.
    /// Until there's an answer it's the list the last run kept.
    pub(super) fn top_themes(&mut self, ctx: &egui::Context) -> Vec<Card> {
        let due_in = |t: &Themes| top_due_in(t.top_asked.map(|at| at.elapsed()), t.top_failed);
        if due_in(&self.themes).is_zero() && !self.themes.top_loading {
            self.themes.top_loading = true;
            self.themes.top_asked = Some(Instant::now());
            let (tx, backend) = (self.themes.tx.clone(), self.backend.clone());
            self.backend.spawn(async move {
                let _ = tx.send(Event::Top(themes_site::top().await));
                backend.wake();
            });
        }
        // Left open and idle, it still asks again when that's due.
        if !self.themes.top_loading {
            ctx.request_repaint_after(due_in(&self.themes) + Duration::from_secs(1));
        }
        self.top_themes_known()
    }

    /// The most downloaded themes as last heard, without asking.
    pub(super) fn top_themes_known(&mut self) -> Vec<Card> {
        if !std::mem::replace(&mut self.themes.top_read, true) {
            self.themes.top = kept_top(self.backend.data_dir());
        }
        self.themes.top.clone()
    }

    /// Whether an answer about the list may still come, rather than having been none.
    pub(super) fn top_themes_coming(&self) -> bool {
        self.themes.top_loading || !self.themes.top_failed
    }

    /// Asks for the list again now.
    pub(super) fn retry_top_themes(&mut self) {
        self.themes.top_asked = None;
    }

    /// The address of an installed theme's picture, if one was noted for it. For a theme from
    /// the site without one it's asked for, once in a run.
    pub(super) fn theme_image(&mut self, id: &str) -> Option<String> {
        if !self.themes.images.contains_key(id) {
            let image = noted_image(&self.themes_dir(), id);
            self.themes.images.insert(id.to_owned(), image);
            if may_ask_unasked() && preset::find(id).is_some_and(|p| self.themes.lacks_picture(id, &p.source)) {
                self.ask_picture(id);
            }
        }
        self.themes.images[id].as_deref().and_then(themes_site::image_url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_failure_has_its_own_message() {
        let all = [Failure::Unreachable, Failure::NotFound, Failure::Newer, Failure::Invalid, Failure::Save, Failure::NoSite];
        let said: HashSet<&str> = all.iter().map(|f| f.say()).collect();
        assert_eq!(said.len(), all.len());
        assert!(said.iter().all(|s| !s.is_empty()));
    }

    #[test]
    fn failures_by_what_went_wrong() {
        assert_eq!(Failure::from(FetchError::Unreachable), Failure::Unreachable);
        assert_eq!(Failure::from(FetchError::NotFound), Failure::NotFound);
        assert_eq!(Failure::from(FetchError::TooLarge), Failure::Invalid);
        assert_eq!(Failure::from(FetchError::NoSite), Failure::NoSite);
        assert_eq!(Failure::of(&InstallError::NewerFormat), Some(Failure::Newer));
        assert_eq!(Failure::of(&InstallError::TooLarge), Some(Failure::Invalid));
        assert_eq!(Failure::of(&InstallError::Invalid("id".into())), Some(Failure::Invalid));
        assert_eq!(Failure::of(&InstallError::Io("denied".into())), Some(Failure::Save));
        // Not a failure: the built-in theme of that id is picked.
        assert_eq!(Failure::of(&InstallError::BuiltIn), None);
    }

    #[test]
    fn the_list_is_asked_for_again_sooner_after_no_answer() {
        let secs = Duration::from_secs;
        // Never asked: now.
        assert_eq!(top_due_in(None, false), Duration::ZERO);
        assert_eq!(top_due_in(None, true), Duration::ZERO);
        // Answered: ten minutes on.
        assert_eq!(top_due_in(Some(secs(0)), false), TOP_FOR);
        assert_eq!(top_due_in(Some(secs(90)), false), secs(510));
        assert_eq!(top_due_in(Some(secs(600)), false), Duration::ZERO);
        // No answer: a minute on, not ten, and not at once.
        assert_eq!(top_due_in(Some(secs(0)), true), TOP_RETRY);
        assert_eq!(top_due_in(Some(secs(20)), true), secs(40));
        assert_eq!(top_due_in(Some(secs(90)), true), Duration::ZERO);
    }

    #[test]
    fn the_list_is_kept_for_the_next_run() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-theme-list-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(kept_top(&dir).is_empty());
        let card = Card { slug: "midnight-drive".into(), name: "Midnight Drive".into(), owner: "Some One".into(), image: Some("/media/0123456789abcdef0123456789abcdef.webp".into()), downloads: 12 };
        keep_top(&dir, std::slice::from_ref(&card));
        assert_eq!(kept_top(&dir), [card]);
        // Damaged, another version's, too large, or with a picture from elsewhere.
        let file = dir.join(TOP_FILE);
        for bad in ["", "{ \"items\": [{ \"slug\"", "[1, 2]", "{}", "\u{0}\u{0}"] {
            std::fs::write(&file, bad).unwrap();
            assert!(kept_top(&dir).is_empty(), "{bad}");
        }
        std::fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
        assert!(kept_top(&dir).is_empty());
        std::fs::write(&file, r#"{ "items": [{ "slug": "midnight-drive", "image": "https://evil.example/x.png" }, { "slug": "../x" }] }"#).unwrap();
        assert_eq!(kept_top(&dir).iter().map(|c| (c.slug.as_str(), c.image.is_none())).collect::<Vec<_>>(), [("midnight-drive", true)]);
        std::fs::write(&file, format!(r#"{{ "items": [{{ "slug": "midnight-drive" }}], "x": "{}" }}"#, "a".repeat(TOP_FILE_MAX as usize))).unwrap();
        assert!(kept_top(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_picture_is_noted_for_an_installed_theme() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-theme-picture-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (id, image) = ("test-store-picture", "/media/0123456789abcdef0123456789abcdef.webp");
        let mut themes = Themes::default();
        // Looked for before it came, and removed again before it does.
        themes.images.insert(id.into(), None);
        themes.note_picture(&dir, id, image);
        assert!(noted_image(&dir, id).is_none() && themes.images.contains_key(id));
        preset::install(&dir, &serde_json::json!({ "id": id, "name": "Picture" }).to_string()).unwrap();
        themes.note_picture(&dir, id, image);
        assert_eq!(noted_image(&dir, id).as_deref(), Some(image));
        assert!(!themes.images.contains_key(id));
        // A newer version's takes its place, and is looked for again.
        let newer = "/media/fedcba9876543210fedcba9876543210.jpg";
        themes.images.insert(id.into(), Some(image.into()));
        themes.note_picture(&dir, id, newer);
        assert_eq!(noted_image(&dir, id).as_deref(), Some(newer));
        assert!(!themes.images.contains_key(id));
        assert!(preset::remove(&dir, id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_picture_is_asked_for_once_and_only_of_the_site() {
        let (id, image) = ("midnight-drive", "/media/0123456789abcdef0123456789abcdef.webp");
        let site = "Aeri themes: https://themes.example/theme/midnight-drive v2";
        let mut themes = Themes::default();
        // Not looked for beside its file yet.
        assert!(!themes.lacks_picture(id, site));
        themes.images.insert(id.into(), Some(image.into()));
        assert!(!themes.lacks_picture(id, site));
        themes.images.insert(id.into(), None);
        assert!(themes.lacks_picture(id, site));
        // Not from the site, or another theme's page there.
        for source in ["", "Mine", "Aeri themes: https://themes.example/theme/other v2"] {
            assert!(!themes.lacks_picture(id, source), "{source}");
        }
        // Asked for already, with no answer or none to be had.
        themes.pictures_asked.insert(id.into());
        assert!(!themes.lacks_picture(id, site));
    }

    #[test]
    fn a_files_own_id() {
        assert_eq!(id_in(r##"{ "id": "midnight-drive", "name": "Midnight Drive", "accent": "#00aaff" }"##).as_deref(), Some("midnight-drive"));
        for bad in ["", "[]", "{}", r#"{ "id": 7 }"#, r#"{ "name": "x" }"#] {
            assert_eq!(id_in(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_pictures_note_is_kept_beside_the_theme_and_checked() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-theme-notes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(noted_image(&dir, "midnight-drive"), None);
        note_image(&dir, "midnight-drive", "/media/0123456789abcdef0123456789abcdef.webp");
        assert_eq!(noted_image(&dir, "midnight-drive").as_deref(), Some("/media/0123456789abcdef0123456789abcdef.webp"));
        // Not a file the installed themes are read from.
        assert!(image_note(&dir, "midnight-drive").extension().is_some_and(|x| x != "json"));
        // One written by something else is no address to ask.
        for bad in [r#"{ "image": "https://evil.example/x.png" }"#, r#"{ "image": "/media/../x.png" }"#, "{}", "not json"] {
            std::fs::write(image_note(&dir, "midnight-drive"), bad).unwrap();
            assert_eq!(noted_image(&dir, "midnight-drive"), None, "{bad}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_theme_file_too_large_is_not_read() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-theme-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (fine, large) = (dir.join("fine.json"), dir.join("large.json"));
        std::fs::write(&fine, "\u{feff}{ \"id\": \"abc\" }").unwrap();
        std::fs::write(&large, " ".repeat(preset::MAX_THEME_BYTES + 1)).unwrap();
        assert_eq!(read_theme_file(&fine).as_deref(), Ok("{ \"id\": \"abc\" }"));
        assert_eq!(read_theme_file(&large), Err(Failure::Invalid));
        assert_eq!(read_theme_file(&dir.join("none.json")), Err(Failure::Invalid));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
