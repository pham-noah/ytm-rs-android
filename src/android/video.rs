//! Android: no music videos (CPU decoding costs too much battery). A player fails at
//! once, so the cover art stays.
//!
//! The MP4 byte helpers at the top are here for the audio path (`stream.rs`, `m4a.rs`),
//! which reads the same boxes to find where a song's parts are.

use std::sync::Arc;

use crate::audio::AudioStatus;
use crate::innertube::VideoStream;

// ---------------------------------------------------------------------------- MP4

pub(crate) fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

pub(crate) fn be64(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// The complete boxes in `b`: type, contents.
pub(crate) fn boxes(b: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let size = be32(b, at)? as usize;
        let body = b.get(at + 8..at + size).filter(|_| size >= 8)?;
        let kind = &b[at + 4..at + 8];
        at += size;
        Some((kind, body))
    })
}

/// The first box along `path`.
pub(crate) fn find<'a>(b: &'a [u8], path: &[&str]) -> Option<&'a [u8]> {
    let (head, rest) = path.split_first()?;
    let body = boxes(b).find(|(kind, _)| *kind == head.as_bytes())?.1;
    if rest.is_empty() { Some(body) } else { find(body, rest) }
}

// ------------------------------------------------------------------------- frames

pub struct Frame {
    pub pts: f64,
    pub image: egui::ColorImage,
}

pub const GLOW_SIZE: [usize; 2] = [32, 18];

pub fn glow_colors(_frame: &egui::ColorImage) -> Vec<[f32; 3]> {
    vec![[0.0; 3]; GLOW_SIZE[0] * GLOW_SIZE[1]]
}

/// The part of a frame inside black bars: there are no frames here, so never one.
pub fn content_uv(_frame: &egui::ColorImage) -> Option<egui::Rect> {
    None
}

pub struct Player {
    height: u32,
}

impl Player {
    pub fn start(stream: VideoStream, _http: reqwest::Client, _status: Arc<AudioStatus>) -> Self {
        Self { height: stream.height }
    }

    /// How tall the stream it would play is: the quality it would play at.
    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn take_due(&self) -> Option<Frame> {
        None
    }

    pub fn failed(&self) -> bool {
        true
    }
}

/// An animated cover: without the decoder it stays still.
pub struct Loop;

impl Loop {
    pub fn start(_url: String, _http: reqwest::Client, _side: u32) -> Self {
        Self
    }

    pub fn take_due(&mut self, _now: f64, _playing: bool) -> Option<Frame> {
        None
    }

    pub fn failed(&self) -> bool {
        true
    }
}
