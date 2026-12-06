//! Casting to a Chromecast speaker: not in the Android build. It needs the speaker's
//! control channel over OpenSSL (native-tls), which the NDK has no build of, and a phone
//! casts with its own picker. The app's settings leave the output device out (see
//! `hidden_setting`), so this is only here to satisfy `destination.rs`.

use std::net::SocketAddr;
use std::time::Duration;

/// How long after it's sent a speaker plays the music (as the desktop's).
pub const LATENCY: Duration = Duration::from_millis(8_400);

/// A speaker found on the network: none, on a phone.
#[derive(Clone, Debug, PartialEq)]
pub struct Speaker {
    pub id: String,
    pub name: String,
    addr: SocketAddr,
}

/// Why a speaker couldn't be played on, for people.
#[derive(Debug)]
pub enum Failure {
    Refused,
    Unreachable,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("casting isn't in the Android build")
    }
}

impl std::error::Error for Failure {}

pub fn set_allowed(_on: bool) {}

pub fn discover() {}

pub fn speakers() -> Vec<Speaker> {
    Vec::new()
}

pub fn describe(_e: &anyhow::Error) -> String {
    crate::tr!("airplay-failed").to_owned()
}

/// A speaker connected to: never.
pub struct Session {
    volume: Option<f32>,
}

impl Session {
    pub fn connect(_speaker: &Speaker) -> anyhow::Result<Self> {
        Err(anyhow::anyhow!("casting isn't in the Android build"))
    }

    pub fn volume(&self) -> Option<f32> {
        self.volume
    }

    pub fn play<S>(self, _source: S, _has_track: bool, _lost: impl Fn() + Send + 'static) -> anyhow::Result<Stream>
    where
        S: rodio::Source + Send + 'static,
    {
        Err(anyhow::anyhow!("casting isn't in the Android build"))
    }
}

/// A speaker playing: never.
pub struct Stream;

impl Stream {
    pub fn flush(&self) {}

    pub fn wait_for_track(&self) {}

    pub fn track_ready(&self) {}

    pub fn set_volume(&self, _v: f32) {}
}
