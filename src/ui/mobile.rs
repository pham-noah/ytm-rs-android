//! The phone layout (the Android build held upright): the same pages, rows, cards, now
//! playing and settings as the desktop window, in a phone's chrome. A mini player and
//! tabs along the bottom take the sidebar's and the player bar's place; in now playing
//! the bottom area holds its seek bar and buttons instead.
//!
//! Everything phone-only lives here, so the shared code only asks [`phone`] at the few
//! places where the two layouts part.

use std::sync::atomic::{AtomicU32, Ordering};

use egui::{Align2, Color32, Rect, Sense, Ui, Vec2, pos2, vec2};

use super::widgets::{self, icon_at, named, paint_cover, text_at};
use super::{Action, App, LibTab, NpTab, Page, Repeat, fmt_time, pages, shell};
use crate::theme::{self, icon};

/// Wider than this (a tablet, a phone turned sideways) the desktop layout fits.
const PHONE_MAX_W: f32 = 600.0;
pub(crate) const MINI_H: f32 = 60.0;
pub(crate) const TABS_H: f32 = 60.0;
/// The tabs' column in landscape.
const RAIL_W: f32 = 64.0;
/// Now playing's seek bar, buttons and their bottom row.
const CONTROLS_H: f32 = 216.0;

/// Whether to lay the app out for a phone: the Android build, in either orientation. A phone
/// on its side is 1200 wide and 540 tall — wide enough to pass for a desktop, far too short
/// to carry one: the sidebar ate the width and the player bar half the height.
pub(super) fn phone(ctx: &egui::Context) -> bool {
    if !cfg!(target_os = "android") {
        return false;
    }
    let r = ctx.content_rect();
    r.width() < PHONE_MAX_W || r.height() < PHONE_MAX_W
}

/// The bottom area's height while the phone layout shows (f32 bits; 0 when it doesn't).
static BAR_H: AtomicU32 = AtomicU32::new(0);

/// For `App::bar_height`: now playing ends where the bottom area starts.
pub(super) fn bar_height() -> Option<f32> {
    match BAR_H.load(Ordering::Relaxed) {
        0 => None,
        bits => Some(f32::from_bits(bits)),
    }
}

/// The window's chrome and the page, for a phone. `covered`: now playing fills the
/// screen, so the page under it isn't drawn.
pub(super) fn layout(app: &mut App, ui: &mut Ui, now: f64, covered: bool) {
    let ctx = ui.ctx().clone();
    let np = theme::anim_bool(&ctx, "np-open", app.np_open && app.current().is_some(), 0.42);
    // On its side the tabs go up the left edge and only the mini player is left along the
    // bottom; upright, the two share the bar as before.
    let rail = landscape(&ctx);
    let playing = app.current().is_some();
    // A phone on its side is short: the mini player gives back a quarter of itself, which is
    // the difference between a card row that ends at its artwork and one that ends at its name.
    let mini = if rail { 48.0 } else { MINI_H };
    let base_h = match (rail, playing) {
        (true, true) => mini,
        (true, false) => 0.0,
        (false, _) => TABS_H + if playing { mini } else { 0.0 },
    };
    // A downloaded update adds a strip on top of the bar (not in landscape, no room to
    // spare there). It also raises `bar_height`, so the toast floats above the strip too.
    let update_h = if rail { 0.0 } else { update_pending(app).then_some(52.0).unwrap_or(0.0) };
    let h = base_h + update_h;
    BAR_H.store(h.to_bits(), Ordering::Relaxed);

    let bar_alpha = app.look().app.bar_alpha.clamp(0.0, 1.0);
    if h > 0.0 {
        egui::Panel::bottom("player")
            .resizable(false)
            .exact_size(h)
            .frame(egui::Frame::new().fill(theme::panel(bar_alpha)))
            .show_separator_line(false)
            .show(ui, |ui| {
                let r = ui.max_rect();
                let mut y = r.top();
                if update_h > 0.0 {
                    update_strip(app, ui, Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), update_h)));
                    y += update_h;
                }
                if playing {
                    mini_player(app, ui, Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), mini)), now);
                    y += mini;
                }
                if !rail {
                    tabs(app, ui, Rect::from_min_max(pos2(r.left(), y), pos2(r.right(), y + TABS_H)));
                }
            });
    }
    if rail {
        egui::Panel::left("tabs-rail")
            .resizable(false)
            .exact_size(RAIL_W)
            .frame(egui::Frame::new().fill(theme::panel(bar_alpha)))
            .show_separator_line(false)
            .show(ui, |ui| tabs_rail(app, ui, ui.max_rect()));
    }
    // Now playing's controls ride up with it, over its backdrop.
    if np >= 1.0 {
        // A swipe down closes it: from its header, or anywhere over the artwork alone (the
        // lyrics and Up next scroll).
        let screen = ctx.content_rect();
        let from = if app.np_tab == NpTab::Art { screen.bottom() - CONTROLS_H } else { screen.top() + 110.0 };
        let area = Rect::from_min_max(screen.min, pos2(screen.right(), from));
        if swipe(ui, egui::Id::unique("np-swipe"), area).is_some_and(|d| d.y > 90.0 && d.y > d.x.abs() * 1.5) {
            app.np_open = false;
        }
    }
    if np > 0.001 {
        let screen = ctx.content_rect();
        let r = Rect::from_min_max(pos2(screen.left(), screen.bottom() - CONTROLS_H), screen.max).translate(vec2(0.0, screen.height() * (1.0 - np)));
        egui::Area::new(egui::Id::unique("np-controls")).order(egui::Order::Foreground).fixed_pos(r.min).show(&ctx, |ui| {
            ui.set_min_size(r.size());
            controls(app, ui, r, now);
        });
    }
    if covered {
        return;
    }
    egui::CentralPanel::default()
        .frame(egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 0, top: 10, bottom: 0 }))
        .show(ui, |ui| {
            ui.scope(|ui| {
                ui.set_max_width(ui.available_width() - 12.0);
                shell::top_bar(app, ui);
            });
            ui.add_space(6.0);
            pages::page(app, ui, now);
        });
}

/// Where now playing lays out its artwork and lyrics: above the controls on a phone,
/// with narrower side margins.
pub(super) fn np_body(ctx: &egui::Context, r: Rect) -> Rect {
    if !phone(ctx) {
        return r;
    }
    Rect::from_min_max(pos2(r.left() - 12.0, r.top()), pos2(r.right() + 12.0, r.bottom() + 20.0 - CONTROLS_H))
}

/// The playing song along the top of the bottom area: tap it for now playing.
fn mini_player(app: &mut App, ui: &mut Ui, r: Rect, now: f64) {
    let Some(t) = app.current().cloned() else { return };
    let status = app.audio.status.clone();
    let total = status.duration().map(|d| d.as_secs_f32()).or(t.duration.map(|d| d as f32)).unwrap_or(0.0);
    let pos = status.position_smooth().as_secs_f32().min(total.max(0.0));

    // The whole strip opens now playing (a tap or a swipe up); its buttons take their own
    // taps first.
    let open = named(ui.interact(r, ui.scope_id().with("mini-open"), Sense::click()), "Open now playing");
    let up = swipe(ui, egui::Id::unique("mini-swipe"), r).is_some_and(|d| d.y < -40.0 && d.y.abs() > d.x.abs());
    if open.clicked() || up {
        app.actions.push(Action::OpenNowPlaying(true));
    }

    // Progress: a hairline along the top.
    let line = Rect::from_min_size(r.min, vec2(r.width(), 2.0));
    ui.painter().rect_filled(line, 0.0, theme::glass(0.12));
    if total > 0.0 {
        ui.painter().rect_filled(Rect::from_min_size(line.min, vec2(line.width() * pos / total, 2.0)), 0.0, app.accent_color());
    }

    let cy = r.center().y + 1.0;
    let art = Rect::from_center_size(pos2(r.left() + 16.0 + 22.0, cy), Vec2::splat(44.0));
    paint_cover(ui, art, &t.thumbs, theme::thumb_radius(), 1.0);

    // Right: play / pause, next.
    let next = Rect::from_center_size(pos2(r.right() - 16.0 - 20.0, cy), Vec2::splat(40.0));
    let play = Rect::from_center_size(pos2(next.left() - 26.0, cy), Vec2::splat(44.0));
    if play_button(app, ui, play, 19.0, now).clicked() {
        app.toggle();
    }
    let mut nui = ui.new_child(egui::UiBuilder::new().max_rect(next));
    if widgets::icon_button(&mut nui, icon::SKIP_FORWARD, 20.0, "Next", false).clicked() {
        app.next();
    }

    let x = art.right() + 12.0;
    let w = (play.left() - 8.0 - x).max(40.0);
    text_at(ui, pos2(x, cy - 19.0), &t.title, theme::semibold(15.0), theme::text(), w);
    text_at(ui, pos2(x, cy + 1.0), &t.artist_line(), theme::regular(13.0), theme::text_dim(), w);
}

/// The four places the tabs go, and which one the app is in.
fn tab_items(app: &App) -> [(char, &'static str, Page, bool); 4] {
    // Settings opens over the page, so while it is open it is the tab selected and the page
    // under it is not — the same rule the desktop's sidebar follows.
    let page = !app.settings_open;
    [
        (icon::HOUSE, crate::tr!("settings-home"), Page::Home, page && app.page == Page::Home),
        (icon::COMPASS, crate::tr!("nav-explore"), Page::Explore, page && app.page == Page::Explore),
        (icon::LIBRARY, crate::tr!("nav-library"), Page::Library(LibTab::Playlists), page && matches!(app.page, Page::Library(_))),
        (icon::SETTINGS, crate::tr!("settings-title"), Page::Settings, app.settings_open),
    ]
}

/// A downloaded update or a new one that's out, not yet dismissed for this version:
/// whether the strip above the mini player shows. Kept on `App` (`update_seen`) so
/// dismissal is once per version, not once per launch.
fn update_pending(app: &App) -> bool {
    let Some(u) = app.updater.as_ref() else { return false };
    let version = match u.state() {
        crate::update::State::Ready { version, .. } | crate::update::State::Available { version, .. } => version,
        _ => return false,
    };
    app.update_seen.as_ref() != Some(&version)
}

/// A downloaded update, said quietly instead of with the desktop's modal: a strip above
/// the mini player — the app's instalment of "update available", one-handed and out of
/// the way. Dismissing it is once per version (`update_seen`), so it doesn't come back
/// every launch; tapping it opens the notes dialog, where Install lives.
fn update_strip(app: &mut App, ui: &mut Ui, r: Rect) {
    let Some(updater) = app.updater.clone() else { return };
    let state = updater.state();
    let (version, ready_to_install) = match &state {
        crate::update::State::Ready { version, .. } => (version.clone(), true),
        crate::update::State::Available { version, .. } => (version.clone(), false),
        _ => return,
    };
    if app.update_seen.as_ref() == Some(&version) {
        return;
    }
    let accent = app.accent_color();
    let resp = named(ui.interact(r, ui.scope_id().with("update-strip"), Sense::click()), crate::tr!("window-update-ready"))
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    ui.painter().rect_filled(r, 0.0, theme::with_alpha(theme::lerp_color(theme::glass(0.16), accent, 0.22), 0.55 + 0.2 * h));
    // Top hairline, so the strip reads as the bar's own row.
    let line = Rect::from_min_size(r.min, vec2(r.width(), 1.0));
    ui.painter().rect_filled(line, 0.0, theme::glass(0.18));
    icon_at(ui, pos2(r.left() + 30.0, r.center().y), icon::SPARKLES, 17.0, theme::text());
    let title = if ready_to_install { crate::tr!("window-update-ready") } else { crate::tr!("window-update-available") }.to_owned();
    let sub = format!("ytm-rs {version}");
    let x = r.left() + 54.0;
    let w = (r.right() - x - 86.0).max(40.0);
    text_at(ui, pos2(x, r.center().y - 15.0), &title, theme::semibold(14.0), theme::text(), w);
    text_at(ui, pos2(x, r.center().y + 6.0), &sub, theme::regular(12.0), theme::text_dim(), w);

    // Dismiss: once per version, so it doesn't return next launch.
    let close = Rect::from_center_size(pos2(r.right() - 28.0, r.center().y), Vec2::splat(40.0));
    let close_resp = named(ui.interact(close, ui.scope_id().with("update-strip-close"), Sense::click()), crate::tr!("ui-close"))
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let ch = theme::anim_bool(ui.ctx(), close_resp.id.with("h"), close_resp.hovered(), 0.15);
    if ch > 0.0 {
        ui.painter().circle_filled(close.center(), 18.0, theme::glass(0.12 * ch));
    }
    icon_at(ui, close.center(), icon::X, 15.0, theme::text());
    if close_resp.clicked() {
        app.update_seen = Some(version.clone());
        return;
    }
    if resp.clicked() {
        app.notes_dialog = Some(super::notes::NotesDialog { version, ready: true });
    }
}

/// Home, Explore and Library, along the bottom edge.
fn tabs(app: &mut App, ui: &mut Ui, r: Rect) {
    let accent = app.accent_color();
    let items = tab_items(app);
    let w = r.width() / items.len() as f32;
    for (i, (glyph, label, page, selected)) in items.into_iter().enumerate() {
        let cell = Rect::from_min_size(pos2(r.left() + w * i as f32, r.top()), vec2(w, r.height()));
        let resp = named(ui.interact(cell, ui.scope_id().with(("tab", i)), Sense::click()), label);
        let s = theme::anim_bool(ui.ctx(), resp.id.with("s"), selected, 0.2);
        let icon_c = pos2(cell.center().x, cell.top() + 22.0);
        if s > 0.0 {
            // The selected tab's pill, as the sidebar marks the page it's on.
            let pill = Rect::from_center_size(icon_c, vec2(56.0 * (0.6 + 0.4 * s), 30.0));
            ui.painter().rect_filled(pill, 15.0, theme::with_alpha(theme::lerp_color(theme::glass(0.14), accent, 0.25), s));
        }
        let fg = theme::lerp_color(theme::text_dim(), theme::text(), s);
        let press = if resp.is_pointer_button_down_on() { 0.9 } else { 1.0 };
        icon_at(ui, icon_c, glyph, 20.0 * press, fg);
        let font = if selected { theme::semibold(12.0) } else { theme::regular(12.0) };
        ui.painter().text(pos2(cell.center().x, cell.top() + 46.0), Align2::CENTER_CENTER, label, font, fg);
        if resp.clicked() {
            app.actions.push(Action::Go(page));
        }
    }
}

/// The tabs up the left edge, for a phone on its side: icons only, no labels, no bar.
fn tabs_rail(app: &mut App, ui: &mut Ui, r: Rect) {
    let accent = app.accent_color();
    let items = tab_items(app);
    let n = items.len() as f32;
    let h = ((r.height() - 16.0) / n).min(64.0);
    let top = r.top() + (r.height() - h * n) * 0.5;
    for (i, (glyph, label, page, selected)) in items.into_iter().enumerate() {
        let cell = Rect::from_min_size(pos2(r.left(), top + h * i as f32), vec2(r.width(), h));
        let resp = named(ui.interact(cell, ui.scope_id().with(("rail", i)), Sense::click()), label);
        let s = theme::anim_bool(ui.ctx(), resp.id.with("s"), selected, 0.2);
        let icon_c = cell.center() - vec2(0.0, 6.0);
        if s > 0.0 {
            let pill = Rect::from_center_size(icon_c, vec2(56.0 * (0.6 + 0.4 * s), 30.0));
            ui.painter().rect_filled(pill, 15.0, theme::with_alpha(theme::lerp_color(theme::glass(0.14), accent, 0.25), s));
        }
        let fg = theme::lerp_color(theme::text_dim(), theme::text(), s);
        let press = if resp.is_pointer_button_down_on() { 0.9 } else { 1.0 };
        icon_at(ui, icon_c, glyph, 20.0 * press, fg);
        let font = if selected { theme::semibold(11.0) } else { theme::regular(11.0) };
        ui.painter().text(cell.center() + vec2(0.0, 18.0), Align2::CENTER_CENTER, label, font, fg);
        if resp.clicked() {
            app.actions.push(Action::Go(page));
        }
    }
}

/// How far a pull has got: the ring fills as the finger drags down, and once it's far
/// enough the page is asked for again and the ring turns until the answer arrives.
pub(super) struct Pull {
    pub progress: f32,
    pub spinning: bool,
    pub fired: bool,
}

/// A pull down on a page that's already at its top asks for that page again — the phone's
/// stand-in for a refresh key. Fires once per pull: the latch clears when the finger lifts,
/// so one long drag doesn't refetch on every frame of it.
pub(super) fn pull(ui: &Ui, at_top: bool) -> Pull {
    let ctx = ui.ctx();
    let now = ctx.input(|i| i.time);
    let latch = egui::Id::unique("pull-latch");
    let stamp = egui::Id::unique("pull-stamp");
    let (origin, pos, down) = ctx.input(|i| (i.pointer.press_origin(), i.pointer.interact_pos(), i.pointer.any_down()));
    if !down {
        ctx.data_mut(|d| d.remove::<bool>(latch));
    }
    let mut fired = false;
    let mut progress = 0.0;
    if at_top && down
        && let (Some(o), Some(p)) = (origin, pos)
    {
        let d = p - o;
        // Down the page, not across it, and far enough not to be a scroll with nowhere to go.
        if d.y > 0.0 && d.y > d.x.abs() * 1.8 {
            progress = (d.y / 96.0).clamp(0.0, 1.0);
            if progress >= 1.0 && !ctx.data(|d| d.get_temp::<bool>(latch).unwrap_or(false)) {
                ctx.data_mut(|d| d.insert_temp(latch, true));
                ctx.data_mut(|d| d.insert_temp(stamp, now));
                // The pull has taken: the phone says so under the finger as the ring fills.
                super::widgets::tick(super::widgets::Buzz::Key);
                fired = true;
            }
        }
    }
    // The ring keeps turning for a moment after the finger lifts, so the pull has an answer.
    // An idle app only draws when something happens, so it asks for the frames to turn with.
    let since = ctx.data(|d| d.get_temp::<f64>(stamp)).map_or(f64::INFINITY, |t| now - t);
    let spinning = since < 1.2;
    if spinning {
        progress = 1.0;
        ctx.request_repaint();
    }
    Pull { progress, spinning, fired }
}

impl Pull {
    /// The ring itself: at the top of the page, filling as it's pulled and turning after.
    pub(super) fn draw(&self, ui: &Ui, rect: Rect, accent: egui::Color32) {
        let a = if self.spinning { 1.0 } else { self.progress.sqrt() };
        if a <= 0.02 {
            return;
        }
        let c = pos2(rect.center().x, rect.top() + 46.0);
        let p = ui.painter();
        p.circle_filled(c, 16.0, theme::with_alpha(theme::menu_fill_solid(), 0.92 * a));
        p.circle_stroke(c, 11.0, egui::Stroke::new(2.0, theme::with_alpha(theme::text_dim(), 0.3 * a)));
        let (from, sweep) = if self.spinning {
            let t = ui.input(|i| i.time) as f32;
            (t * 5.5, 2.2)
        } else {
            (-std::f32::consts::FRAC_PI_2, self.progress * std::f32::consts::TAU)
        };
        arc(p, c, 11.0, from, sweep, 2.0, theme::with_alpha(accent, a));
    }
}

fn arc(p: &egui::Painter, c: egui::Pos2, r: f32, from: f32, sweep: f32, w: f32, color: egui::Color32) {
    let n = 28;
    let pts: Vec<egui::Pos2> = (0..=n)
        .map(|i| {
            let a = from + sweep * (i as f32 / n as f32);
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect();
    p.add(egui::Shape::line(pts, egui::Stroke::new(w, color)));
}

/// A phone on its side: 360 points of height, and the tabs and mini player under the page
/// took 120 of them — the first shelf sat behind the bar, out of the page entirely.
pub(super) fn landscape(ctx: &egui::Context) -> bool {
    let r = ctx.content_rect();
    phone(ctx) && r.width() > r.height()
}

/// Now playing's controls, under its artwork or lyrics: seek bar, transport, and a row
/// with Like, Lyrics and Up next.
fn controls(app: &mut App, ui: &mut Ui, r: Rect, now: f64) {
    let r = r.shrink2(vec2(24.0, 0.0));
    let status = app.audio.status.clone();
    let track = app.current().cloned();
    let total = status.duration().map(|d| d.as_secs_f32()).or(track.as_ref().and_then(|t| t.duration).map(|d| d as f32)).unwrap_or(0.0);
    let pos = app.seek_drag.unwrap_or(status.position_smooth().as_secs_f32()).min(total.max(0.0));
    let accent = app.accent_color();

    // Seek bar: a wide strip to grab, a thin line with a knob, the times under it.
    let line_y = r.top() + 14.0;
    let hit = Rect::from_min_max(pos2(r.left() - 8.0, line_y - 16.0), pos2(r.right() + 8.0, line_y + 16.0));
    let resp = ui.interact(hit, ui.scope_id().with("np-seek"), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::slider(total > 0.0, pos as f64, "Seek"));
    let held = theme::anim_bool(ui.ctx(), "np-seek-held", resp.dragged(), 0.12);
    let thick = 4.0 + 2.0 * held;
    let line = Rect::from_center_size(pos2(r.center().x, line_y), vec2(r.width(), thick));
    ui.painter().rect_filled(line, thick / 2.0, Color32::from_white_alpha(46));
    let frac = if total > 0.0 { pos / total } else { 0.0 };
    ui.painter().rect_filled(Rect::from_min_size(line.min, vec2(line.width() * frac, thick)), thick / 2.0, accent);
    if total > 0.0 {
        ui.painter().circle_filled(pos2(line.left() + line.width() * frac, line_y), 7.0 + 3.0 * held, Color32::WHITE);
        if let Some(p) = resp.interact_pointer_pos() {
            let t = ((p.x - line.left()) / line.width()).clamp(0.0, 1.0) * total;
            if resp.dragged() {
                app.seek_drag = Some(t);
            }
            if resp.drag_stopped() || resp.clicked() {
                app.seek_drag = None;
                app.actions.push(Action::Seek(t));
            }
        }
    }
    let dim = Color32::from_white_alpha(170);
    let times_y = line_y + 18.0;
    ui.painter().text(pos2(r.left(), times_y), Align2::LEFT_CENTER, fmt_time(pos as u32), theme::regular(12.5), dim);
    if total > 0.0 {
        ui.painter().text(pos2(r.right(), times_y), Align2::RIGHT_CENTER, fmt_time(total as u32), theme::regular(12.5), dim);
    }

    // Transport.
    let cy = r.top() + 86.0;
    let c = r.center().x;
    let step = (r.width() / 4.6).min(84.0);
    let button = |ui: &mut Ui, x: f32, glyph: char, name: &str, active: bool, size: f32| -> bool {
        let rect = Rect::from_center_size(pos2(x, cy), Vec2::splat(size + 22.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        let clicked = widgets::icon_button(&mut child, glyph, size, name, active).clicked();
        if active {
            ui.painter().circle_filled(rect.center_bottom() + vec2(0.0, -2.0), 2.0, accent);
        }
        clicked
    };
    if button(ui, c - 2.0 * step, icon::SHUFFLE, "Shuffle", app.queue.shuffled(), 20.0) {
        app.toggle_shuffle();
    }
    if button(ui, c - step, icon::SKIP_BACK, "Previous", false, 26.0) {
        app.prev();
    }
    if play_button(app, ui, Rect::from_center_size(pos2(c, cy), Vec2::splat(68.0)), 26.0, now).clicked() {
        app.toggle();
    }
    if button(ui, c + step, icon::SKIP_FORWARD, "Next", false, 26.0) {
        app.next();
    }
    let (rep_icon, rep_on) = match app.queue.repeat {
        Repeat::Off => (icon::REPEAT, false),
        Repeat::All => (icon::REPEAT, true),
        Repeat::One => (icon::REPEAT_1, true),
    };
    if button(ui, c + 2.0 * step, rep_icon, "Repeat", rep_on, 20.0) {
        app.queue.repeat = match app.queue.repeat {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        };
    }

    // Up next and Lyrics (the side panel's two views), as two tabs side by side, along
    // the bottom with room between them and the transport.
    let by = r.bottom() - 30.0;
    let no_lyrics = app.no_lyrics();
    let gap = 10.0;
    let w = (r.width() - gap) / 2.0;
    // A pill lights only for the panel actually up (or coming up) — never for the tab
    // merely chosen while its panel is still held back (lyrics loading, no-lyrics wait)
    // or sliding away. `panel_motion`'s own state this frame says which: `want` with the
    // tab set, or `last_panel` while `panel_vis` is still showing. Reading it here keeps
    // the highlight, the header song bar and the body in agreement; before, a pill could
    // glow over the untouched artwork view.
    let motion = super::nowplaying::panel_motion_for(app, ui.ctx());
    for (k, (tab, glyph, label)) in [(NpTab::UpNext, icon::LIST_MUSIC, "Up next"), (NpTab::Lyrics, icon::MIC_VOCAL, "Lyrics")].into_iter().enumerate() {
        let shown = motion.is_some_and(|(shown_tab, want, panel_vis)| (shown_tab == tab && panel_vis > 0.5) || (want && app.np_tab == tab));
        let on = shown && !(tab == NpTab::Lyrics && no_lyrics);
        let chip = Rect::from_min_size(pos2(r.left() + k as f32 * (w + gap), by - 18.0), vec2(w, 36.0));
        let resp = named(ui.interact(chip, ui.scope_id().with(("np-tab", label)), Sense::click()), label);
        let s = theme::anim_bool(ui.ctx(), resp.id.with("s"), on, 0.2);
        let off = tab == NpTab::Lyrics && no_lyrics;
        let a = if off { 0.4 } else { 1.0 };
        ui.painter().rect_filled(chip, 18.0, theme::with_alpha(theme::lerp_color(Color32::from_white_alpha(26), Color32::WHITE, s), a));
        let fg = theme::with_alpha(theme::lerp_color(Color32::WHITE, Color32::BLACK, s), a);
        let g = widgets::galley(ui, label, theme::semibold(13.5), fg, 200.0);
        let x = chip.center().x - (g.size().x + 22.0) / 2.0;
        icon_at(ui, pos2(x + 7.0, by), glyph, 15.0, fg);
        ui.painter().galley(pos2(x + 22.0, by - g.size().y / 2.0), g, fg);
        if resp.clicked() && !off {
            // Tapping the view that's showing goes back to the artwork alone.
            app.np_tab = if app.np_tab == tab { NpTab::Art } else { tab };
        }
    }
}

/// The heart for what's heard, `size` big, centred in `r`; tap to like or unlike.
fn like_button(app: &mut App, ui: &mut Ui, r: Rect, size: f32) {
    let liked = app.heard_liked();
    let heard_id = app.playing_track().map(|t| t.id.clone()).unwrap_or_default();
    let resp = named(ui.interact(r, ui.scope_id().with(("np-like", r.min.x as i32, r.min.y as i32)), Sense::click()), if liked { "Remove like" } else { "Like" });
    let pop = theme::anim_bool(ui.ctx(), ("liked", &heard_id), liked, 0.3);
    let size = size * (1.0 + 0.25 * (pop * std::f32::consts::PI).sin());
    let dim = Color32::from_white_alpha(170);
    widgets::heart(ui, r.center(), size, pop, theme::lerp_color(dim, theme::RED, pop), theme::RED);
    if resp.clicked() {
        app.actions.push(Action::LikeHeard { like: !liked, video_id: heard_id.clone(), generation: app.generation });
    }
}

/// Now playing's artwork view on a phone, laid out in `col`, as a music player has it:
/// the cover across the width, then the title with the heart beside it, and the artists.
/// False off a phone, for the desktop's own.
pub(super) fn np_cover(app: &mut App, ui: &mut Ui, col: Rect, track: &crate::model::Track) -> bool {
    if !phone(ui.ctx()) {
        return false;
    }
    let cs = &app.look().cover;
    // In line with the seek bar under it.
    let col = col.shrink2(vec2(4.0, 0.0));
    // Room under the cover for the title and artists.
    const TEXT_H: f32 = 76.0;
    let side = col.width().min(col.height() - TEXT_H).max(120.0);
    let top = col.top() + ((col.height() - side - TEXT_H) * 0.4).max(0.0);
    let art = Rect::from_min_size(pos2(col.center().x - side / 2.0, top), Vec2::splat(side));
    let radius = cs.radius.clamp(0.0, side / 2.0).max(8.0);
    widgets::paint_cover_px(ui, art, &track.thumbs, radius, 1.0, (side * ui.ctx().pixels_per_point()) as u32);
    let title_y = art.bottom() + 20.0;
    let text_w = side - 48.0;
    text_at(ui, pos2(art.left(), title_y), &track.title, theme::bold(22.0), Color32::WHITE, text_w);
    let line = track.artist_line();
    widgets::linked_text(ui, pos2(art.left(), title_y + 32.0), &line, &track.artists, theme::regular(15.0), theme::text_dim(), text_w, &mut app.actions);
    like_button(app, ui, Rect::from_center_size(pos2(art.right() - 18.0, title_y + 24.0), Vec2::splat(44.0)), 24.0);
    true
}

/// While Lyrics or Up next fill now playing, the song stays in sight in its header, between
/// the close button and the menu: a small cover, the title and artists, and the heart.
pub(super) fn np_header(app: &mut App, ui: &mut Ui, header: Rect, track: &crate::model::Track, switch_shares: bool) {
    if !phone(ui.ctx()) {
        return;
    }
    let panel = app.np_tab == NpTab::UpNext || (app.np_tab == NpTab::Lyrics && !app.no_lyrics());
    let v = theme::anim_bool(ui.ctx(), "np-header-song", panel, 0.25);
    if v <= 0.0 {
        return;
    }
    // Clear of the close button on the left and the ⋯ menu on the right.
    let r = Rect::from_min_max(pos2(header.left() + 50.0, header.top()), pos2(header.right() - 50.0, header.bottom()));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
    child.multiply_opacity(v);
    let ui = &mut child;
    let art = Rect::from_min_size(pos2(r.left(), r.center().y - 20.0), Vec2::splat(40.0));
    widgets::paint_cover_px(ui, art, &track.thumbs, 6.0, 1.0, (40.0 * ui.ctx().pixels_per_point()) as u32);
    // The Song|Video switch is drawn over this bar, at its right end, when the theme shows
    // it: leave it that room and let the like go to the ⋯ menu, which has it anyway.
    let switch = app.look().now_playing.show_video_switch;
    // The switch is drawn over this bar only where it shares it; when it doesn't, the name
    // gets the whole width and the like keeps its place.
    let shared = switch && switch_shares;
    let heart = Rect::from_center_size(pos2(r.right() - 20.0, r.center().y), Vec2::splat(40.0));
    // Reading the words is where their size matters, so the size lives here too: the heart has
    // room for it, and the lyrics page is the one place a thumb thinks to change it.
    // The size button takes the heart's place rather than sitting beside it: with both in the
    // bar the song's name had 55 points and read "Mad…".
    let size_btn = if app.np_tab == NpTab::Lyrics && !app.no_lyrics() && !shared {
        let slot = Rect::from_center_size(heart.center(), Vec2::splat(40.0));
        let label = crate::tr!("settings-text-size");
        let b = named(ui.interact(slot, ui.scope_id().with("np-text-size"), Sense::click()), label).on_hover_cursor(egui::CursorIcon::PointingHand);
        if b.hovered() {
            ui.painter().circle_filled(slot.center(), 16.0, theme::glass(0.16));
        }
        ui.painter().text(slot.center(), egui::Align2::CENTER_CENTER, "Aa", theme::semibold(15.0), if b.hovered() { Color32::WHITE } else { theme::text_dim() });
        widgets::menu_popup(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            // One row: +, the percentage, −. Left to the popup's own width the stepper stacked.
            widgets::menu_body(ui, 168.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                super::pages::percent_stepper(ui, &mut app.lyric_prefs.text_scale, super::lyric_prefs::TEXT_SCALE, crate::tr!("settings-larger"), crate::tr!("settings-smaller"));
            });
        });
        Some(slot)
    } else {
        None
    };
    let right = if shared {
        r.right() - 212.0
    } else if let Some(slot) = size_btn {
        slot.left() - 6.0
    } else {
        heart.left() - 8.0
    };
    let text_w = (right - art.right() - 16.0).max(40.0);
    text_at(ui, pos2(art.right() + 10.0, r.center().y - 19.0), &track.title, theme::semibold(15.0), Color32::WHITE, text_w);
    text_at(ui, pos2(art.right() + 10.0, r.center().y + 1.0), &track.artist_line(), theme::regular(13.0), theme::text_dim(), text_w);
    if !shared && size_btn.is_none() {
        like_button(app, ui, heart, 20.0);
    }
}

/// The round play / pause button (a spinner while the song loads), as on the player bar.
fn play_button(app: &App, ui: &mut Ui, r: Rect, glyph_r: f32, now: f64) -> egui::Response {
    let playing = app.playing();
    let resp = named(ui.interact(r, ui.scope_id().with(("play", r.min.x as i32, r.min.y as i32)), Sense::click()), if playing { "Pause" } else { "Play" });
    let accent = app.accent_color();
    let (fill, glyph) = if app.accent_controls {
        (accent, widgets::contrast(accent))
    } else {
        (if theme::light() { theme::text() } else { Color32::WHITE }, theme::on_text())
    };
    let scale = if resp.is_pointer_button_down_on() { 0.92 } else { 1.0 };
    let center = r.center();
    ui.painter().circle_filled(center, r.width() / 2.0 * scale, fill);
    let morph = theme::anim_bool(ui.ctx(), ("play-morph", r.min.y as i32), playing || app.buffering, 0.18);
    if app.buffering {
        let a = now as f32 * 6.0;
        ui.painter().add(egui::Shape::Path(egui::epaint::PathShape::line(
            (0..20).map(|i| {
                let t = a + i as f32 * 0.22;
                center + vec2(t.cos(), t.sin()) * glyph_r * 0.5
            })
            .collect(),
            egui::epaint::PathStroke::new(2.5, glyph),
        )));
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    } else if morph > 0.5 {
        widgets::pause_bars(ui, center, glyph_r * 0.42 * (2.0 * morph - 1.0).max(0.4), glyph);
    } else {
        widgets::play_triangle(ui, center + vec2(glyph_r * 0.08, 0.0), glyph_r * 0.45 * (1.0 - 2.0 * morph).max(0.4), glyph);
    }
    resp
}

// ------------------------------------------------------------------ pages

/// Width of a card in a grid with `gap` between cards: two columns on a phone, `desktop`
/// elsewhere.
/// A carousel column's width (Quick picks): the whole width on a phone, so no column
/// shows cut off at the edge.
pub(super) fn column_width(ui: &Ui, desktop: f32) -> f32 {
    if phone(ui.ctx()) { ui.available_width().floor() } else { desktop }
}

/// Frame pacing on a phone, in place of the desktop's (true when it's set): each frame
/// lays the whole UI out again, the main cost on the battery. The seek bar and the mini
/// player's line move under 2 points a second, and the clock a second at a time, so 2 fps
/// reads the same; the playing row's bars get 30, and the synced lyrics ask for their own
/// (every refresh) while they move.
pub(super) fn pace(app: &App, ctx: &egui::Context) -> bool {
    if !phone(ctx) || app.window_hidden {
        return false;
    }
    if app.playing() || app.buffering {
        let lyrics = app.np_open && app.np_tab == NpTab::Lyrics && !app.no_lyrics();
        let ms = if lyrics || widgets::equalizer_shown(ctx) { 33 } else { 500 };
        ctx.request_repaint_after(std::time::Duration::from_millis(ms));
    }
    true
}

pub(super) fn card_width(ui: &Ui, desktop: f32, gap: f32) -> f32 {
    if !phone(ui.ctx()) {
        return desktop;
    }
    // On its side the height is what runs out: a card as wide as half the screen is taller
    // than the shelf has room for, so it's a third of the width and a little under size.
    if landscape(ui.ctx()) {
        // The budget is height: an art as tall as what's left of the shelf leaves nothing for
        // the name under it, so the card is whatever fits minus the two lines that follow.
        let by_width = ((ui.available_width() - gap * 3.0) / 4.0).floor().min(desktop * 0.5);
        // A card is its art plus the room its name (up to two lines) and subtitle take: the
        // art gives that room up instead of the second line being cut by the shelf.
        let by_height = ui.available_height() - super::widgets::card_text_height_most(ui);
        return by_width.min(by_height.max(96.0));
    }
    ((ui.available_width() - gap) / 2.0).floor().min(desktop + 40.0)
}

/// Settings › About's first row: the app and its version. The Android app has its own
/// (`android/version.properties`), on top of the ytm-rs version it's built on.
pub(super) fn about_title() -> String {
    let base = env!("CARGO_PKG_VERSION");
    if !cfg!(target_os = "android") {
        return format!("ytm-rs {base}");
    }
    let props = include_str!("../../android/version.properties");
    let version = props.lines().find_map(|l| l.strip_prefix("versionName=")).unwrap_or("?").trim();
    format!("ytm-rs for Android {version} (ytm-rs {base})")
}

/// Settings' dividers, on the phone: a `divider` waits for the next row that shows and is
/// drawn above it, so hidden rows leave no stray lines and no section ends with one.
const DIVIDER: &str = "mobile-divider-pending";

/// `pages::divider`: true when it's left for the next row to draw.
pub(super) fn divider_defer(ui: &Ui) -> bool {
    phone(ui.ctx()) && {
        ui.data_mut(|d| d.insert_temp(egui::Id::unique(DIVIDER), true));
        true
    }
}

/// A new section: a divider left over from the one before isn't drawn.
pub(super) fn divider_reset(ui: &Ui) {
    if phone(ui.ctx()) {
        ui.data_mut(|d| d.insert_temp(egui::Id::unique(DIVIDER), false));
    }
}

/// A row is shown: whether a divider is waiting to go above it.
pub(super) fn divider_due(ui: &Ui) -> bool {
    phone(ui.ctx()) && ui.data_mut(|d| std::mem::take(d.get_temp_mut_or_default::<bool>(egui::Id::unique(DIVIDER))))
}

/// Settings (sections and rows, by title) that do nothing in the Android build: the
/// window, tray and taskbar, updates, files, Discord and the like, video, and themes.
/// Matched as they read, so a translation hides them too.
pub(super) fn hidden_setting(title: &str) -> bool {
    if !cfg!(target_os = "android") {
        return false;
    }
    static HIDDEN: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let hidden = HIDDEN.get_or_init(|| {
        [
            crate::tr!("settings-window"),
            crate::tr!("settings-app-icon"),
            crate::tr!("settings-keyboard-shortcuts"),
            crate::tr!("settings-connections"),
            crate::tr!("settings-themes"),
            crate::tr!("settings-output-device"),
            crate::tr!("settings-show-music-videos"),
            crate::tr!("settings-ambient-light"),
            crate::tr!("settings-windows-proxy"),
            // the interface scale fits a phone too, so it stays
            crate::tr!("settings-logarithmic-volume"),
            crate::tr!("settings-animated-background"),
            crate::tr!("settings-pulse-with-the-music"),
            crate::tr!("settings-window-material"),
            crate::tr!("settings-mini-player"),
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    });
    hidden.iter().any(|h| h == title)
}

/// A settings row on a phone: the control beside the text when it leaves the text room
/// (a switch), else under it (a button, a list to pick from). Its width is the one it
/// took last frame.
pub(super) fn setting_row(ui: &mut Ui, title: &str, desc: Option<&str>, control: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    let id = ui.scope_id().with(("setting-control", title));
    let ctl_w: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(56.0);
    let beside = w - ctl_w - 16.0 >= 170.0;
    let text_w = if beside { w - ctl_w - 16.0 } else { w };
    let title_g = widgets::galley(ui, title, theme::semibold(14.5), theme::text(), text_w);
    let desc_g = desc.map(|d| widgets::galley_wrapped(ui, d, theme::regular(12.5), theme::text_dim(), text_w, 4));
    let text_h = title_g.size().y + desc_g.as_ref().map_or(0.0, |g| g.size().y + 3.0);
    let ctl_h = 40.0;
    let h = if beside { (text_h + 26.0).max(58.0) } else { text_h + 26.0 + ctl_h + 8.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let fade = if ui.is_enabled() { 1.0 } else { 0.45 };
    let top = if beside { rect.center().y - text_h / 2.0 } else { rect.top() + 13.0 };
    ui.painter().galley(pos2(rect.left(), top), title_g.clone(), theme::with_alpha(theme::text(), fade));
    if let Some(g) = desc_g {
        ui.painter().galley(pos2(rect.left(), top + title_g.size().y + 3.0), g, theme::with_alpha(theme::text_dim(), fade));
    }
    let ctl = if beside {
        Rect::from_min_max(pos2(rect.right() - ctl_w, rect.top()), rect.max)
    } else {
        Rect::from_min_max(pos2(rect.left(), rect.bottom() - 13.0 - ctl_h), pos2(rect.right(), rect.bottom() - 13.0))
    };
    let layout = if beside { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(ctl).layout(layout));
    control(&mut cui);
    let used = cui.min_rect().width();
    if (used - ctl_w).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, used));
        ui.ctx().request_repaint();
    }
}

/// Side by side on a wider screen, one under the other on a phone.
pub(super) fn row_or_column<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    if phone(ui.ctx()) { ui.vertical(add) } else { ui.horizontal_top(add) }
}

/// How far a finger moves on a carousel before the swipe counts as sideways or up and down.
const SLOP: f32 = 8.0;
/// How far ahead a sideways flick throws a carousel: its speed times this many seconds,
/// at most a screen's width, then it settles on the nearest card.
const FLING: f32 = 0.2;
/// How long a carousel takes to settle on a card once the finger lets go.
const SETTLE: f64 = 0.28;

/// What a touch that landed on a carousel turned out to be.
#[derive(Clone, Copy)]
enum Swipe {
    /// Too short to tell yet: the carousel stays at this offset.
    Undecided(f32),
    /// Sideways: the carousel follows the finger.
    Sideways,
    /// Up or down: handed to the page, while the carousel stays at this offset.
    Page(f32),
    /// Let go after a sideways swipe: gliding from one offset to a card's, since a time.
    Settle(f32, f32, f64),
}

fn page_drag_key() -> egui::Id {
    egui::Id::unique("mobile-page-drag")
}

/// Remembers the page's scroll area (built in `ui` with this `id_salt`), so a swipe up
/// or down that lands on a carousel can be handed to it. `back`: how many pages Back
/// goes through. A page opened anew starts at its top with its carousels at their start;
/// one gone back to is where it was left.
pub(super) fn page_scroll(ui: &Ui, salt: impl egui::AsIdSalt, back: usize) {
    if !phone(ui.ctx()) {
        return;
    }
    let state = ui.make_persistent_id(egui::IdSalt::new(salt));
    // The ID ScrollArea gives its drag-to-scroll background.
    let id = state.with("area");
    let last_key = egui::Id::unique("mobile-last-page");
    let last = ui.ctx().data(|d| d.get_temp::<(egui::Id, usize)>(last_key));
    if let Some((last_id, last_back)) = last
        && last_id != id
        && back > last_back
    {
        ui.ctx().data_mut(|d| {
            d.remove::<egui::scroll_area::State>(state);
            *d.get_temp_mut_or_default::<u32>(id.with("visit")) += 1;
        });
    }
    ui.ctx().data_mut(|d| {
        d.insert_temp(last_key, (id, back));
        d.insert_temp(page_drag_key(), id);
    });
}

/// A carousel's ID, `id` on its own page and visit: each artist, each search keeps its
/// carousels' offsets until it's opened anew, rather than opening at the last one's.
pub(super) fn carousel_id(ctx: &egui::Context, id: egui::Id) -> egui::Id {
    match ctx.data(|d| d.get_temp::<egui::Id>(page_drag_key())) {
        Some(page) if phone(ctx) => id.with((page, ctx.data(|d| d.get_temp::<u32>(page.with("visit")).unwrap_or(0)))),
        _ => id,
    }
}

/// The offset to keep the carousel with scroll area `area` at, while its swipe isn't
/// sideways or it settles on a card.
pub(super) fn carousel_hold(ui: &mut Ui, area: egui::Id) -> Option<f32> {
    if !phone(ui.ctx()) {
        return None;
    }
    // No coasting of egui's own: letting go settles on a card instead (`carousel_touch`).
    ui.spacing_mut().scroll.kinetic.decay_time = 0.0;
    match ui.data(|d| d.get_temp::<Swipe>(area.with("swipe")))? {
        Swipe::Undecided(x) | Swipe::Page(x) => Some(x),
        Swipe::Settle(from, to, since) => {
            let t = ((ui.input(|i| i.time) - since) / SETTLE).clamp(0.0, 1.0) as f32;
            Some(from + (to - from) * theme::ease_out(t))
        }
        Swipe::Sideways => None,
    }
}

/// After the carousel with scroll area `area` is shown, scrolled to `offset`, with cards
/// `step` apart (0: no cards to settle on), its last one ending at `end`, `view` wide. egui gives the whole drag to the innermost
/// scroll area, which here only moves sideways; once a swipe that landed on the carousel
/// goes up or down, the page takes the drag over, with its own glide when the finger
/// lets go. A sideways one ends on a whole card. True on the frame a swipe lets go
/// headed for the last card: the shelf can load more (Quick picks' `>` does on desktop).
pub(super) fn carousel_touch(ui: &Ui, area: egui::Id, offset: f32, step: f32, end: f32, view: f32) -> bool {
    if !phone(ui.ctx()) {
        return false;
    }
    let ctx = ui.ctx();
    let key = area.with("swipe");
    let state = ctx.data(|d| d.get_temp::<Swipe>(key));
    let (down, now) = ctx.input(|i| (i.pointer.primary_down(), i.time));
    let set = |s: Swipe| {
        ctx.data_mut(|d| d.insert_temp(key, s));
        ctx.request_repaint();
    };
    match state {
        None | Some(Swipe::Settle(..)) if down && ctx.is_being_dragged(area.with("area")) => {
            // Just landed: undo this frame's move and wait for the direction.
            set(Swipe::Undecided(offset + ctx.input(|i| i.pointer.delta().x)));
        }
        Some(Swipe::Undecided(x)) if down => {
            let Some(moved) = ctx.input(|i| Some(i.pointer.latest_pos()? - i.pointer.press_origin()?)) else { return false };
            if moved.length() < SLOP {
                return false;
            }
            match ctx.data(|d| d.get_temp::<egui::Id>(page_drag_key())) {
                // Leaning towards up and down: a page scroll that crosses a carousel stays one.
                Some(page) if moved.y.abs() > moved.x.abs() * 0.8 => {
                    ctx.set_dragged_id(page);
                    set(Swipe::Page(x));
                }
                _ => set(Swipe::Sideways),
            }
        }
        Some(Swipe::Sideways) if !down => {
            // The offset runs against the finger.
            let throw = (-ctx.input(|i| i.pointer.velocity().x) * FLING).clamp(-view, view);
            // Stops with the last card at the right edge, not a page's worth of room after it.
            let max = (end - view).max(0.0);
            let to = if step > 0.0 { ((offset + throw) / step).round() * step } else { offset + throw };
            set(Swipe::Settle(offset, to.clamp(0.0, max), now));
            return max > 0.0 && to >= max - 0.5;
        }
        Some(Swipe::Settle(_, _, since)) if now - since < SETTLE => ctx.request_repaint(),
        Some(Swipe::Undecided(_) | Swipe::Page(_) | Swipe::Settle(..)) if !down => ctx.data_mut(|d| d.remove::<Swipe>(key)),
        _ => {}
    }
    false
}

/// A row of chips: wrapped onto more lines. It used to scroll sideways on a phone, which
/// cut the last chip at the screen edge with nothing to say the rest were a swipe away.
pub(super) fn wrapped_or_scroll<R>(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    if !phone(ui.ctx()) {
        return ui.horizontal_wrapped(add).inner;
    }
    // One row that slides sideways, as YouTube Music has it: three wrapped rows of chips
    // push the first shelf off the bottom of a phone's screen. The row's own swipe is taken
    // here, as a shelf's is: left to the scroll area it would also take the page's up-and-down.
    use egui::scroll_area::{DragScroll, ScrollSource};
    let sid = egui::Id::unique(id);
    let offset_id = sid.with("offset");
    let mut off: f32 = ui.data(|d| d.get_temp(offset_id)).unwrap_or(0.0);
    let top = ui.cursor().min;
    let area = egui::ScrollArea::horizontal()
        .id_salt(sid)
        .max_width(ui.available_width())
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .scroll_source(ScrollSource { drag: DragScroll::Never, ..ScrollSource::default() })
        .horizontal_scroll_offset(off);
    let out = area.show(ui, |ui| ui.horizontal(add).inner);
    let rect = Rect::from_min_max(top, pos2(out.inner_rect.right(), out.inner_rect.bottom()));
    // Where the row ends. Without it a second swipe carried the chips off the screen edge and
    // left them there, the offset remembered past the last chip.
    let max = (out.content_size.x - out.inner_rect.width()).max(0.0);
    // The swipe is read from the pointer itself, not claimed with an interaction: a drag area
    // laid over the chips took the press before the chip under it, so no chip on either page
    // could be tapped. Reading the pointer leaves every press to the chip that it lands on.
    let started_id = sid.with("started");
    let vel_id = sid.with("vel");
    let (down, pressed, at, vel) = ui.input(|i| {
        (i.pointer.any_down(), i.pointer.any_pressed(), i.pointer.interact_pos(), i.pointer.delta().x)
    });
    if pressed && at.is_some_and(|p| rect.contains(p)) {
        ui.data_mut(|d| d.insert_temp(started_id, true));
    }
    let started = ui.data(|d| d.get_temp::<bool>(started_id)).unwrap_or(false);
    if down && started && vel != 0.0 {
        off = (off - vel).clamp(0.0, max);
        ui.data_mut(|d| d.insert_temp(vel_id, vel));
    } else if !down {
        ui.data_mut(|d| d.remove_temp::<bool>(started_id));
        // A finger's last speed carries the row on a little way, as a shelf does.
        let v: f32 = ui.data(|d| d.get_temp(vel_id)).unwrap_or(0.0);
        if v.abs() > 2.0 {
            off = (off - v).clamp(0.0, max);
            ui.data_mut(|d| d.insert_temp(vel_id, v * 0.8));
            ui.ctx().request_repaint();
        } else {
            ui.data_mut(|d| d.remove_temp::<f32>(vel_id));
        }
    }
    off = off.clamp(0.0, max);
    ui.data_mut(|d| d.insert_temp(offset_id, off));
    out.inner
}

/// Whether to show a hover effect: never on a touch screen, where it would light up
/// whatever a finger passes over while scrolling, and stay after a tap.
pub(super) fn hover(on: bool) -> bool {
    on && !cfg!(target_os = "android")
}

/// The lyrics' look on Android: no blurred lines. Each blur is a Gaussian worked out on
/// the CPU, again on every frame a line's blur or size changes, too slow at a phone's
/// pixel density. (The words' glow is off too: `YTM_LYR_OFF`, set in `android_main`.)
pub(super) fn lyric_style(s: &'static crate::preset::LyricStyle) -> std::borrow::Cow<'static, crate::preset::LyricStyle> {
    if !cfg!(target_os = "android") {
        return std::borrow::Cow::Borrowed(s);
    }
    let mut s = s.clone();
    for v in s.past.iter_mut().chain(s.upcoming.iter_mut()).chain(s.past_line_synced.iter_mut()).chain(s.upcoming_line_synced.iter_mut()) {
        v[1] = 0.0;
    }
    std::borrow::Cow::Owned(s)
}

/// [`lyric_style`], as a `'static` the karaoke view can hold for the frame (the themes'
/// own is already one). A theme change leaks the last phone style: there are only as many
/// as the user changes themes.
pub(super) fn phone_style(base: &'static crate::preset::LyricStyle) -> &'static crate::preset::LyricStyle {
    static CACHE: std::sync::Mutex<Option<(&'static crate::preset::LyricStyle, &'static crate::preset::LyricStyle)>> = std::sync::Mutex::new(None);
    if !cfg!(target_os = "android") {
        return base;
    }
    let mut cache = CACHE.lock().unwrap();
    if let Some((b, s)) = *cache
        && std::ptr::eq(b, base)
    {
        return s;
    }
    let style: &'static crate::preset::LyricStyle = Box::leak(Box::new(lyric_style(base).into_owned()));
    *cache = Some((base, style));
    style
}

/// Room for a page's cover (an album's, a playlist's): `side` square on a wider screen;
/// on a phone, centred above the title at a share of the width the gaps around it can
/// afford — bigger than that and the title falls off the first screen. The square is
/// allocated where it belongs: callers paint into the returned rect, never allocate it
/// again, or layout reserves a second, empty slot and the cover lands a height low.
pub(super) fn cover_slot(ui: &mut Ui, side: f32) -> Rect {
    if !phone(ui.ctx()) {
        return ui.allocate_exact_size(Vec2::splat(side), Sense::hover()).0;
    }
    let w = ui.available_width();
    let s = (w * 0.62).clamp(side * 0.8, 280.0);
    let (row, _) = ui.allocate_exact_size(vec2(w, s), Sense::hover());
    Rect::from_center_size(row.center(), Vec2::splat(s))
}

/// A page heading's size: smaller on a phone, where the desktop size takes a line a word.
pub(super) fn title_size(ctx: &egui::Context, desktop: f32) -> f32 {
    if phone(ctx) { (desktop * 0.7).max(24.0) } else { desktop }
}

impl App {
    /// The phone's Back: closes what is lying over the page, else goes back a page. False
    /// when there is nothing left to close (the app then leaves, as Home does).
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn phone_back(&mut self, ctx: &egui::Context) -> bool {
        if self.dialog.is_some() {
            self.dialog = None;
        } else if self.settings_open && self.settings_page {
            // Settings is a sheet of categories, and a category is a page of its own: Back
            // returns to the list before it leaves Settings.
            self.settings_page = false;
        } else if self.queue_open && !self.np_open {
            // The queue floats over the page in a narrow window; on the phone it is a
            // drawer over whatever page is below it.
            self.queue_open = false;
        } else if self.np_open
            || self.settings_open
            || self.fullscreen
            || self.search_all_shown().is_some()
            || !self.back.is_empty()
        {
            self.nav_back(ctx);
        } else {
            return false;
        }
        true
    }
}

/// A swipe that started in `rect`: how far the finger went, on the frame it lets go.
fn swipe(ui: &Ui, id: egui::Id, rect: Rect) -> Option<Vec2> {
    let (down, pressed, pos) = ui.input(|i| (i.pointer.primary_down(), i.pointer.primary_pressed(), i.pointer.latest_pos()));
    // Where it started and where the finger was last seen: once it lifts, a touch
    // screen has no pointer position any more.
    let key = id.with("from");
    if pressed && let Some(p) = pos.filter(|p| rect.contains(*p)) {
        ui.data_mut(|d| d.insert_temp(key, (p, p)));
    }
    if down {
        if let Some(p) = pos {
            ui.data_mut(|d| {
                if let Some((from, _)) = d.get_temp::<(egui::Pos2, egui::Pos2)>(key) {
                    d.insert_temp(key, (from, p));
                }
            });
        }
        return None;
    }
    let (from, last) = ui.data_mut(|d| d.remove_temp::<(egui::Pos2, egui::Pos2)>(key))?;
    Some(pos.unwrap_or(last) - from)
}
