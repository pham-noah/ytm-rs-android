//! Android media integration: a `MediaSession` in the Kotlin `PlaybackService` (lock
//! screen, notification, headset and Bluetooth buttons). The service also keeps the
//! process in the foreground so audio goes on with the screen off.
//!
//! Rust sends the song and the play state; the buttons come back through
//! `Bridge.onMediaCommand` as [`MediaControlEvent`]s, the same events souvlaki gives
//! the desktop builds.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;
use jni::JNIEnv;
use jni::objects::{JClass, JValueOwned};
use jni::sys::{jint, jlong};

use crate::android::{call, jstr};

/// souvlaki's position type, so shared code can match on it the same way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MediaPosition(pub Duration);

/// The subset of souvlaki's events a MediaSession can send.
#[derive(Clone, Debug, PartialEq)]
pub enum MediaControlEvent {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Stop,
    SetPosition(MediaPosition),
    /// A row of the up-next tree, picked in a browser (Android Auto, Wear, a car): the
    /// queue index it stands for.
    PlayAt(usize),
}

/// See the desktop's: play and pause straight to the player, so a headset's press takes
/// effect without waiting for a frame (there may be none: the screen is off).
#[derive(Clone)]
pub struct Direct {
    audio: crate::audio::AudioHandle,
    open: Arc<AtomicBool>,
}

impl Direct {
    pub fn new(audio: crate::audio::AudioHandle) -> Self {
        Self { audio, open: Arc::new(AtomicBool::new(false)) }
    }

    /// Whether play and pause are only the player's now: something is queued and loaded,
    /// and this isn't a guest's end of a jam (whose host plays). Kept up by the UI.
    pub fn set_open(&self, open: bool) {
        self.open.store(open, Ordering::Relaxed);
    }

    /// Handles `ev` if it's play or pause and those are the player's: whether it did.
    fn handle(&self, ev: &MediaControlEvent) -> bool {
        use crate::audio::AudioCmd;
        if !self.open.load(Ordering::Relaxed) {
            return false;
        }
        let cmd = match ev {
            MediaControlEvent::Pause | MediaControlEvent::Stop => AudioCmd::Pause,
            MediaControlEvent::Play => AudioCmd::Resume,
            MediaControlEvent::Toggle if self.audio.status.playing.load(Ordering::Relaxed) => AudioCmd::Pause,
            MediaControlEvent::Toggle => AudioCmd::Resume,
            _ => return false,
        };
        log::debug!("media controls: {ev:?} straight to the player");
        self.audio.send(cmd);
        true
    }
}

type Handler = (Sender<MediaControlEvent>, Direct, Arc<dyn Fn() + Send + Sync>);
static HANDLER: Mutex<Option<Handler>> = Mutex::new(None);

static STATUS: OnceLock<Arc<crate::audio::AudioStatus>> = OnceLock::new();

/// The player's position, which the lock screen's progress bar follows.
pub fn set_status(status: Arc<crate::audio::AudioStatus>) {
    let _ = STATUS.set(status);
}

/// The song as the session was last told it.
#[derive(Default, Clone)]
struct Track {
    title: String,
    artist: String,
    album: String,
    cover: String,
    /// Listed with a length of its own, not one standing in for it.
    listed: bool,
    len: Option<Duration>,
}

pub struct Media {
    direct: Direct,
    /// The state last sent, the position then, and when: Kotlin extrapolates from it,
    /// so only changes and jumps (a seek, a new song) need sending.
    sent: Option<(bool, Duration, Instant)>,
    track: Option<Track>,
    /// The up-next list last handed to the browser tree, so it's only sent when it changes.
    queue_sig: Option<u64>,
}

impl Media {
    pub fn new(_hwnd: Option<*mut std::ffi::c_void>, tx: Sender<MediaControlEvent>, direct: Direct, wake: impl Fn() + Send + Sync + 'static) -> Option<Self> {
        *crate::sync::lock(&HANDLER) = Some((tx, direct.clone(), Arc::new(wake)));
        Some(Self { direct, sent: None, track: None, queue_sig: None })
    }

    /// See `Direct::set_open`.
    pub fn set_direct(&self, open: bool) {
        self.direct.set_open(open);
    }

    pub fn set_track(&mut self, title: &str, artist: &str, album: Option<&str>, cover: Option<&str>, secs: Option<u32>) {
        self.track = Some(Track {
            title: title.to_owned(),
            artist: artist.to_owned(),
            album: album.unwrap_or_default().to_owned(),
            cover: cover.unwrap_or_default().to_owned(),
            listed: secs.is_some(),
            len: secs.map(|s| Duration::from_secs(s as u64)),
        });
        self.show();
    }

    /// The up-next list the media browser (Android Auto, Wear, a car's screen) shows.
    /// Each row is (its index in the queue, video id, title, artist); picked, it comes
    /// back as `Bridge.onQueuePlay`. Only what changed is sent.
    pub fn set_queue(&mut self, items: &[(usize, String, String, String)]) {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        items.hash(&mut h);
        let sig = h.finish();
        if self.queue_sig == Some(sig) {
            return;
        }
        self.queue_sig = Some(sig);
        let rows: Vec<serde_json::Value> = items
            .iter()
            .map(|(i, id, title, artist)| serde_json::json!({ "i": i, "id": id, "t": title, "a": artist }))
            .collect();
        let json = serde_json::Value::Array(rows).to_string();
        call("setQueue", "(Ljava/lang/String;)V", |env| Ok(vec![jstr(env, &json)?]));
    }

    /// The song's cover as a local file, once downloaded (where the session can't fetch it).
    pub fn set_cover(&mut self, file: &str) {
        if let Some(t) = &mut self.track {
            t.cover = file.to_owned();
            self.show();
        }
    }

    /// The stream's length for the song, for one listed without a length. A length the
    /// player only falls back to (a music video's, standing in) isn't the song's.
    pub fn sync_length(&mut self, len: Option<Duration>) {
        if let Some(t) = &mut self.track
            && t.len.is_none()
            && len.is_some()
            && !t.listed
        {
            t.len = len;
            self.show();
        }
    }

    fn show(&mut self) {
        let Some(t) = &self.track else {
            return;
        };
        let ms = t.len.map_or(-1, |l| l.as_millis() as i64);
        call("setTrack", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;J)V", |env| {
            Ok(vec![jstr(env, &t.title)?, jstr(env, &t.artist)?, jstr(env, &t.album)?, jstr(env, &t.cover)?, JValueOwned::Long(ms)])
        });
    }

    /// A song starts playing at `at`.
    pub fn start(&mut self, at: Duration) {
        self.send(true, at);
    }

    /// Called every frame (and every background tick) with the player's state; only
    /// changes and jumps reach Kotlin.
    pub fn sync(&mut self, playing: bool, loading: bool, pos: Duration) {
        // Moving only while sound comes out (not while buffering).
        self.send(playing && !loading, pos);
    }

    fn send(&mut self, moving: bool, pos: Duration) {
        if let Some((was, at, when)) = self.sent {
            let expected = if was { at + when.elapsed() } else { at };
            let drift = pos.abs_diff(expected);
            if was == moving && drift < Duration::from_millis(1500) {
                return;
            }
        }
        self.sent = Some((moving, pos, Instant::now()));
        // The session's play state follows the sound, not the request to start it.
        let playing = moving;
        call("setState", "(ZZJ)V", |_| Ok(vec![JValueOwned::Bool(playing as u8), JValueOwned::Bool(moving as u8), JValueOwned::Long(pos.as_millis() as i64)]));
    }

    /// No volume in the session: the phone's own keys and slider are the only ones.
    pub fn sync_volume(&mut self, _volume: f32) -> Option<Duration> {
        None
    }

    /// The session shows no shuffle or repeat buttons.
    pub fn sync_modes(&mut self, _shuffle: bool, _repeat: crate::ui::Repeat) {}

    pub fn resend_shuffle(&mut self) {}

    pub fn resend_repeat(&mut self) {}
}

/// `Bridge.onQueuePlay(index)`: a song picked in the browser's up-next tree.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_gabialonso_ytmrs_Bridge_onQueuePlay(_env: JNIEnv, _class: JClass, index: jint) {
    if let Some((tx, _direct, wake)) = crate::sync::lock(&HANDLER).as_ref() {
        let _ = tx.send(MediaControlEvent::PlayAt(index.max(0) as usize));
        wake();
    }
}

/// `Bridge.onMediaCommand(cmd, arg)`: a button on the lock screen, notification or a headset.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_gabialonso_ytmrs_Bridge_onMediaCommand(_env: JNIEnv, _class: JClass, cmd: jint, arg: jlong) {
    let ev = match cmd {
        0 => MediaControlEvent::Play,
        1 => MediaControlEvent::Pause,
        2 => MediaControlEvent::Toggle,
        3 => MediaControlEvent::Next,
        4 => MediaControlEvent::Previous,
        5 => MediaControlEvent::Stop,
        6 => MediaControlEvent::SetPosition(MediaPosition(Duration::from_millis(arg.max(0) as u64))),
        _ => return,
    };
    if let Some((tx, direct, wake)) = crate::sync::lock(&HANDLER).as_ref() {
        if !direct.handle(&ev) {
            let _ = tx.send(ev);
        }
        wake();
    }
}
