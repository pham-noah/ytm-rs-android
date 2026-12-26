use std::collections::VecDeque;
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender};
use discord_rich_presence::activity::{Activity, ActivityType, Assets, Button, StatusDisplayType, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};

pub use crate::discord_data::*;

use std::time::{Duration, Instant};

/// How soon the worker tries Discord again while it isn't running (s).
const RETRY: Duration = Duration::from_secs(15);

/// Application ID from the Discord Developer Portal, for the client only: the card's
/// types are in `discord_data.rs`, which has no use for it.
const CLIENT_ID: &str = "1521756469433991299";

/// Discord takes this many updates per `WINDOW` and drops the rest without an error: the
/// last of many would be lost, and an older song or time stay on the card.
const MAX_SENDS: usize = 5;
/// Discord's 20 s, and one more for its clock starting later than ours.
const WINDOW: Duration = Duration::from_secs(21);

pub struct Discord {
    tx: Sender<Option<Card>>,
}

impl Discord {
    pub fn spawn() -> Option<Self> {
        let id = std::env::var("YTM_DISCORD_ID").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| CLIENT_ID.to_owned());
        let (tx, rx) = crossbeam_channel::unbounded();
        std::thread::Builder::new().name("discord".into()).spawn(move || run(&id, rx)).ok()?;
        Some(Self { tx })
    }

    /// `None` clears the status (paused / stopped).
    pub fn set(&self, card: Option<Card>) {
        let _ = self.tx.send(card);
    }
}

/// How long until Discord takes another update, `sent` being when the last ones went out,
/// oldest first and at most `MAX_SENDS` of them.
fn wait_to_send(sent: &VecDeque<Instant>, now: Instant) -> Duration {
    match sent.front() {
        Some(&first) if sent.len() >= MAX_SENDS => WINDOW.saturating_sub(now.saturating_duration_since(first)),
        _ => Duration::ZERO,
    }
}

fn run(id: &str, rx: Receiver<Option<Card>>) {
    let mut client: Option<DiscordIpcClient> = None;
    let mut want: Option<Card> = None;
    let mut dirty = false;
    let mut next_try = Instant::now();
    let mut sent = VecDeque::with_capacity(MAX_SENDS);
    loop {
        // Newer states still come in while one waits its turn: the last goes out.
        let wait = wait_to_send(&sent, Instant::now());
        match rx.recv_timeout(if dirty && !wait.is_zero() { wait } else { RETRY }) {
            Ok(p) => {
                // Let a burst (skip, skip, seek) settle, then send only the last state.
                std::thread::sleep(Duration::from_millis(400));
                want = rx.try_iter().last().unwrap_or(p);
                dirty = true;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if !dirty || !wait_to_send(&sent, Instant::now()).is_zero() {
            continue;
        }
        if client.is_none() {
            if Instant::now() < next_try {
                continue;
            }
            let mut c = DiscordIpcClient::new(id);
            match c.connect() {
                Ok(()) => {
                    log::info!("discord: connected");
                    client = Some(c);
                }
                Err(_) => {
                    next_try = Instant::now() + RETRY;
                    continue;
                }
            }
        }
        let c = client.as_mut().expect("connected above");
        if sent.len() == MAX_SENDS {
            sent.pop_front();
        }
        sent.push_back(Instant::now());
        let res = match &want {
            Some(card) => c.set_activity(activity(card)),
            None => c.clear_activity(),
        };
        // Read Discord's reply: it reports rejected payloads there, and leaving
        // replies unread would fill the pipe over a long session.
        let res = res.and_then(|()| c.recv());
        match res {
            Ok((_, reply)) => {
                if reply["evt"] == "ERROR" {
                    log::warn!("discord rejected activity: {}", reply["data"]);
                } else {
                    log::debug!("discord: activity set: {}", reply["data"]);
                }
                dirty = false;
            }
            Err(e) => {
                log::warn!("discord: {e}; reconnecting");
                let _ = c.close();
                client = None;
                next_try = Instant::now() + RETRY;
            }
        }
    }
    if let Some(mut c) = client {
        let _ = c.close();
    }
}

fn activity(c: &Card) -> Activity<'_> {
    let mut a = Activity::new().activity_type(ActivityType::Listening).status_display_type(match c.status {
        Status::Name => StatusDisplayType::Name,
        Status::Line1 => StatusDisplayType::Details,
        Status::Line2 => StatusDisplayType::State,
    });
    if let Some(name) = &c.name {
        a = a.name(field(name));
    }
    if let Some(l) = &c.lines[0] {
        a = a.details(field(&l.text));
        if let Some(u) = &l.url {
            a = a.details_url(u.as_str());
        }
    }
    if let Some(l) = &c.lines[1] {
        a = a.state(field(&l.text));
        if let Some(u) = &l.url {
            a = a.state_url(u.as_str());
        }
    }
    if let Some(art) = &c.art {
        let mut assets = Assets::new().large_image(art.as_str());
        if let Some(l) = &c.lines[2] {
            assets = assets.large_text(field(&l.text));
        }
        if let Some(u) = &c.art_url {
            assets = assets.large_url(u.as_str());
        }
        if let Some(b) = &c.badge {
            assets = assets.small_image(b.url.as_str()).small_text(field(&b.name));
        }
        a = a.assets(assets);
    }
    if let Some((start, end)) = c.times {
        let mut ts = Timestamps::new().start(start);
        if let Some(end) = end {
            ts = ts.end(end);
        }
        a = a.timestamps(ts);
    }
    a.buttons(c.buttons.iter().map(|(label, url)| Button::new(*label, url.as_str())).collect())
}

/// Discord rejects text fields shorter than 2 or longer than 128 characters.
fn field(s: &str) -> String {
    let mut out: String = s.chars().take(128).collect();
    while out.chars().count() < 2 {
        out.push('\u{2800}');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song() -> Presence {
        Presence {
            video_id: "v1".into(),
            title: "Believer".into(),
            artist: "Imagine Dragons".into(),
            artist_id: Some("UC1".into()),
            album: Some("Evolve".into()),
            album_id: None,
            art: Some("https://img/1".into()),
            artist_pic: Some(Badge { name: "Imagine Dragons".into(), url: "https://img/a".into() }),
            app_icon: "vinyl",
            start_ms: 1000,
            end_ms: Some(200_000),
            paused: false,
            jam: None,
        }
    }

    const SONG_URL: &str = "https://music.youtube.com/watch?v=v1";
    const ARTIST_URL: &str = "https://music.youtube.com/channel/UC1";

    #[test]
    fn a_burst_goes_out_at_once_then_waits_for_discord() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let mut sent: VecDeque<_> = (0..4).map(at).collect();
        assert_eq!(wait_to_send(&sent, at(4)), Duration::ZERO);
        sent.push_back(at(4));
        assert_eq!(wait_to_send(&sent, at(5)), WINDOW - Duration::from_secs(5));
        assert_eq!(wait_to_send(&sent, start + WINDOW), Duration::ZERO);
    }

    #[test]
    fn defaults_keep_the_old_card() {
        let c = Card::new(&song(), &Prefs::default());
        assert_eq!(c.lines[0], Some(Line { text: "Believer".into(), url: Some(SONG_URL.into()) }));
        assert_eq!(c.lines[1], Some(Line { text: "Imagine Dragons".into(), url: None }));
        assert_eq!(c.lines[2].as_ref().map(|l| l.text.as_str()), Some("Evolve"));
        assert_eq!(c.times, Some((1000, Some(200_000))));
        assert_eq!(c.buttons, vec![("Listen on YouTube Music", SONG_URL.to_owned())]);
        assert_eq!(c.status_text(), "Believer");
        assert_eq!(c.member_text(), "Believer - Imagine Dragons");
        assert_eq!(c.name(), APP_NAME);
    }

    #[test]
    fn hidden_details_leave_only_the_name() {
        let prefs = Prefs { hide_details: true, app_name: " Music ".into(), ..Prefs::default() };
        let c = Card::new(&song(), &prefs);
        assert_eq!(c, Card { name: Some("Music".into()), status: Status::Name, ..Default::default() });
        assert_eq!(c.status_text(), "Music");
    }

    #[test]
    fn line_three_and_badge_need_the_art() {
        let prefs = Prefs { art: false, badge: BadgeShows::Artist, ..Prefs::default() };
        let c = Card::new(&song(), &prefs);
        assert!(c.lines[2].is_none() && c.badge.is_none() && c.art.is_none());
    }

    #[test]
    fn badge_is_the_artists_picture() {
        let prefs = Prefs { badge: BadgeShows::Artist, ..Prefs::default() };
        let c = Card::new(&song(), &prefs);
        let a = serde_json::to_value(activity(&c)).unwrap();
        assert_eq!(a["assets"]["small_image"], "https://img/a");
        assert_eq!(a["assets"]["small_text"], "Imagine Dragons");
        // No picture found: no badge, rather than an empty one.
        let c = Card::new(&Presence { artist_pic: None, ..song() }, &prefs);
        let a = serde_json::to_value(activity(&c)).unwrap();
        assert!(a["assets"]["small_image"].is_null() && a["assets"]["large_image"] == "https://img/1");
    }

    #[test]
    fn badge_can_be_the_picked_app_icon() {
        let prefs = Prefs { badge: BadgeShows::AppIcon, ..Prefs::default() };
        let a = serde_json::to_value(activity(&Card::new(&song(), &prefs))).unwrap();
        assert_eq!(a["assets"]["small_image"], "https://grapedjuice.github.io/ytm-rs/badge/vinyl.png");
        assert_eq!(a["assets"]["small_text"], APP_NAME);
        // Renamed, it's named that way.
        let c = Card::new(&song(), &Prefs { app_name: "Tunes".into(), ..prefs });
        assert_eq!(c.badge.unwrap().name, "Tunes");
        assert!(Card::new(&song(), &Prefs::default()).badge.is_none());
    }

    #[test]
    fn every_app_icon_has_its_badge_on_the_website() {
        for v in crate::appicon::ALL {
            let url = v.badge_url();
            assert!(std::path::Path::new(&format!("site/badge/{}.png", v.id)).exists(), "{url}");
            assert_eq!(crate::appicon::Variant::by_badge_url(&url).map(|b| b.id), Some(v.id));
            assert!(url.len() <= 256);
        }
    }

    #[test]
    fn badge_switch_saved_before_it_had_choices_still_loads() {
        let p: Prefs = serde_json::from_str(r#"{"badge":true}"#).unwrap();
        assert_eq!(p.badge, BadgeShows::AppIcon);
        let p: Prefs = serde_json::from_str(r#"{"badge":false,"when_paused":true}"#).unwrap();
        assert_eq!((p.badge, p.when_paused), (BadgeShows::Nothing, true));
        let p: Prefs = serde_json::from_str(&serde_json::to_string(&Prefs { badge: BadgeShows::Artist, ..Prefs::default() }).unwrap()).unwrap();
        assert_eq!(p.badge, BadgeShows::Artist);
    }

    #[test]
    fn button_goes_out_within_discords_limits() {
        let a = serde_json::to_value(activity(&Card::new(&song(), &Prefs::default()))).unwrap();
        assert_eq!(a["buttons"], serde_json::json!([{ "label": "Listen on YouTube Music", "url": SONG_URL }]));
        for page in Page::ALL {
            assert!(page.button().chars().count() <= 32, "{page:?}");
        }
        // Switched off, none are sent: Discord turns down an empty list.
        let c = Card::new(&song(), &Prefs { show_buttons: false, ..Prefs::default() });
        assert!(c.buttons.is_empty());
        assert!(serde_json::to_value(activity(&c)).unwrap()["buttons"].is_null());
    }

    #[test]
    fn same_card_allows_clock_drift_not_seeks_or_edits() {
        let prefs = Prefs::default();
        let c = Card::new(&song(), &prefs);
        let at = |start_ms: i64| Card::new(&Presence { start_ms, end_ms: song().end_ms.map(|e| e + start_ms - song().start_ms), ..song() }, &prefs);
        assert!(c.same(&at(song().start_ms + 150)));
        assert!(!c.same(&at(song().start_ms + 5_000)));
        assert!(!c.same(&Card::new(&song(), &Prefs { app_name: "Mine".into(), ..Prefs::default() })));
        // Paused, the clock doesn't show.
        let paused = |start_ms: i64| Card::new(&Presence { paused: true, start_ms, ..song() }, &prefs);
        assert!(paused(0).same(&paused(60_000)));
    }

    #[test]
    fn paused_drops_the_progress_bar() {
        let c = Card::new(&Presence { paused: true, ..song() }, &Prefs::default());
        assert_eq!(c.times, None);
        assert!(Card::new(&song(), &Prefs::default()).times.is_some());
    }

    #[test]
    fn jam_button_only_in_a_room() {
        let prefs = Prefs { buttons: [Page::Jam, Page::None], ..Prefs::default() };
        assert!(Card::new(&song(), &prefs).buttons.is_empty());
        let link = "https://grapedjuice.github.io/ytm-rs/jam/?c=ABC234";
        let c = Card::new(&Presence { jam: Some(link.into()), ..song() }, &prefs);
        assert_eq!(c.buttons, vec![("Listen together", link.to_owned())]);
    }

    #[test]
    fn links_and_buttons_skip_missing_pages() {
        let prefs = Prefs {
            lines: [Show::Album, Show::Artist, Show::Title],
            links: [true, true],
            art_link: true,
            buttons: [Page::Album, Page::Artist],
            ..Prefs::default()
        };
        let c = Card::new(&song(), &prefs);
        // No album id: the album line isn't a link, and the artwork opens the song.
        assert_eq!(c.lines[0].as_ref().and_then(|l| l.url.clone()), None);
        assert_eq!(c.lines[1].as_ref().and_then(|l| l.url.as_deref()), Some(ARTIST_URL));
        assert_eq!(c.art_url.as_deref(), Some(SONG_URL));
        assert_eq!(c.buttons, vec![("View artist", ARTIST_URL.to_owned())]);
    }

    #[test]
    fn same_button_twice_shows_once() {
        let prefs = Prefs { buttons: [Page::Song, Page::Song], ..Prefs::default() };
        assert_eq!(Card::new(&song(), &prefs).buttons.len(), 1);
    }

    #[test]
    fn empty_status_line_falls_back_to_the_name() {
        let prefs = Prefs { lines: [Show::Nothing, Show::Artist, Show::Album], ..Prefs::default() };
        let c = Card::new(&song(), &prefs);
        assert_eq!((c.status, c.status_text()), (Status::Name, APP_NAME));
    }

    #[test]
    fn prefs_saved_before_a_field_existed_still_load() {
        let p: Prefs = serde_json::from_str(r#"{"when_paused":true}"#).unwrap();
        assert_eq!(p, Prefs { when_paused: true, ..Prefs::default() });
    }
}
