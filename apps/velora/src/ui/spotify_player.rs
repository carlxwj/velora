//! The SpotifyControls plugin (Settings → Rencord Plugins): a small player above the
//! user panel that controls your Spotify (the app on your PC, or whichever
//! device is playing) through Spotify Connect: play / pause, next, previous,
//! shuffle, repeat, the seek bar, volume, and your playlists. The music itself plays
//! in Spotify; Velora only sends the commands (see `discord::spotify`).
//!
//! While Deezer's or Apple Music's app plays instead, the same player shows
//! and controls that, through the system's media controls (`nowplaying`),
//! with only the buttons the app takes.

use crate::app::Velora;
use crate::backend::{Command, SpotifyRequest};
use crate::style::{bold_font, icon_font, Theme};
use discord::spotify::{Command as Sp, Device, Player, Playlist};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Order, Rect, Sense, Stroke, Ui};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Heights of the panel: playing, and the one-line "nothing playing" form.
const FULL: f32 = 112.0;
const SHORT: f32 = 56.0;
const GREEN: Color32 = Color32::from_rgb(0x1d, 0xb9, 0x54);

const PLAY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="currentColor" d="M23.28 12C23.28 12.56 22.99 13.07 22.51 13.36L8 22.24C7.51 22.54 6.88 22.55 6.37 22.27C5.87 21.99 5.56 21.45 5.55 20.88V3.12C5.56 2.55 5.87 2.01 6.37 1.73C6.88 1.45 7.51 1.46 8 1.76L22.51 10.64C22.99 10.93 23.28 11.44 23.28 12Z"/></svg>"#;
const PAUSE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="currentColor" d="M21.08 3.75V20.25C21.08 21.16 20.34 21.9 19.42 21.9H15.3C14.39 21.9 13.65 21.16 13.65 20.25V3.75C13.65 2.84 14.39 2.1 15.3 2.1H19.42C20.34 2.1 21.08 2.84 21.08 3.75ZM8.7 2.1H4.57C3.66 2.1 2.92 2.84 2.92 3.75V20.25C2.92 21.16 3.66 21.9 4.57 21.9H8.7C9.61 21.9 10.35 21.16 10.35 20.25V3.75C10.35 2.84 9.61 2.1 8.7 2.1Z"/></svg>"#;
pub(super) const NEXT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="currentColor" d="M20.25 2.92V21.08C20.25 21.53 19.88 21.9 19.42 21.9C18.97 21.9 18.6 21.53 18.6 21.08V13.94L6.27 21.65C5.76 21.96 5.13 21.98 4.6 21.7C4.08 21.41 3.75 20.86 3.75 20.26V3.74C3.75 3.14 4.08 2.59 4.6 2.3C5.13 2.02 5.76 2.04 6.27 2.35L18.6 10.06V2.92C18.6 2.47 18.97 2.1 19.42 2.1C19.88 2.1 20.25 2.47 20.25 2.92Z"/></svg>"#;
pub(super) const PREVIOUS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="currentColor" d="M20.25 3.74V20.26C20.24 20.86 19.92 21.4 19.39 21.69C18.87 21.98 18.24 21.96 17.73 21.65L5.4 13.94V21.08C5.4 21.53 5.03 21.9 4.57 21.9C4.12 21.9 3.75 21.53 3.75 21.08V2.92C3.75 2.47 4.12 2.1 4.57 2.1C5.03 2.1 5.4 2.47 5.4 2.92V10.06L17.73 2.35C18.24 2.04 18.87 2.02 19.4 2.3C19.92 2.59 20.25 3.14 20.25 3.74Z"/></svg>"#;
const SHUFFLE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 7h3c3.5 0 5 10 9.5 10H20"/><path d="M3 17h3c1.6 0 2.7-2 3.7-4.3"/><path d="M14.3 9.6C15.2 8.2 16.2 7 18 7h2"/><path d="m17 4 3 3-3 3"/><path d="m17 14 3 3-3 3"/></svg>"#;
const REPEAT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m17 2 3 3-3 3"/><path d="M4 11V9a4 4 0 0 1 4-4h12"/><path d="m7 22-3-3 3-3"/><path d="M20 13v2a4 4 0 0 1-4 4H4"/></svg>"#;
const LIST: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M3 6h12M3 11h12M3 16h7"/><path d="M19 5v10.5"/><circle cx="16.5" cy="16" r="2.5" fill="currentColor" stroke="none"/></svg>"#;
/// Discord's SpotifyNeutralIcon.
pub(super) const SPOTIFY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="currentColor" d="M12 0.72C5.8 0.72 0.72 5.8 0.72 12C0.72 18.2 5.8 23.28 12 23.28C18.2 23.28 23.28 18.2 23.28 12C23.28 5.8 18.26 0.72 12 0.72ZM17.19 17.02C16.96 17.36 16.57 17.47 16.23 17.25C13.58 15.61 10.25 15.27 6.3 16.17C5.91 16.29 5.57 16 5.46 15.67C5.34 15.27 5.63 14.93 5.97 14.82C10.25 13.86 13.97 14.26 16.91 16.06C17.3 16.23 17.36 16.68 17.19 17.02ZM18.54 13.92C18.26 14.31 17.75 14.48 17.36 14.2C14.31 12.34 9.69 11.77 6.13 12.9C5.68 13.02 5.18 12.79 5.06 12.34C4.95 11.89 5.18 11.38 5.63 11.27C9.74 10.03 14.82 10.65 18.32 12.79C18.66 12.96 18.82 13.52 18.54 13.92ZM18.66 10.76C15.05 8.62 9.01 8.39 5.57 9.46C5.01 9.63 4.44 9.29 4.27 8.79C4.1 8.22 4.44 7.66 4.95 7.49C8.95 6.3 15.55 6.53 19.73 9.01C20.23 9.29 20.4 9.97 20.12 10.48C19.84 10.87 19.16 11.04 18.66 10.76Z"/></svg>"#;

/// The app the player shows: its name, colour, logo (and that one's key) and
/// program.
struct Brand {
    name: &'static str,
    color: Color32,
    logo: &'static [u8],
    key: &'static str,
    exe: &'static str,
}

static BRANDS: [Brand; 3] = [
    Brand { name: "Spotify", color: GREEN, logo: SPOTIFY, key: "sp-logo", exe: "spotify.exe" },
    Brand {
        name: "Deezer",
        color: Color32::from_rgb(0xa2, 0x38, 0xff),
        logo: br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M18.81 4.16v3.03H24V4.16h-5.19zM6.27 8.38v3.027h5.189V8.38h-5.19zm12.54 0v3.027H24V8.38h-5.19zM6.27 12.594v3.027h5.189v-3.027h-5.19zm6.271 0v3.027h5.19v-3.027h-5.19zm6.27 0v3.027H24v-3.027h-5.19zM0 16.81v3.029h5.19v-3.03H0zm6.27 0v3.029h5.189v-3.03h-5.19zm6.271 0v3.029h5.19v-3.03h-5.19zm6.27 0v3.029H24v-3.03h-5.19Z"/></svg>"#,
        key: "deezer-logo",
        exe: "deezer.exe",
    },
    Brand {
        name: "Apple Music",
        color: Color32::from_rgb(0xfa, 0x2d, 0x48),
        logo: br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M20 2.6v13.1a3.4 3.4 0 1 1-2-3.1V7.1L9.5 8.9v9.3a3.4 3.4 0 1 1-2-3.1V5.2c0-.5.3-.9.8-1l10.5-2.3c.6-.1 1.2.2 1.2.7Z"/></svg>"#,
        key: "apple-music-logo",
        exe: "applemusic.exe",
    },
];

/// A song's cover from the system: which song, its name in egui's image
/// cache, and the picture once read.
#[derive(Default)]
struct AppCover {
    song: String,
    uri: String,
    bytes: Option<Arc<[u8]>>,
}

type AppWatcher = OnceLock<Option<nowplaying::Watcher>>;

/// The controller's state.
#[derive(Default)]
pub struct SpotifyPanel {
    now: Option<Player>,
    /// When `now` arrived: progress runs on from it while playing.
    at: Option<Instant>,
    devices: Vec<Device>,
    error: Option<String>,
    /// When Spotify was last asked, and whether that answer is still coming.
    asked: Option<Instant>,
    waiting: bool,
    playlists: Option<Result<Vec<Playlist>, String>>,
    playlists_open: bool,
    /// The seek bar being dragged: where to, 0–1.
    drag: Option<f32>,
    /// The volume slider is open, and the level it is being dragged to (0–100).
    volume_open: bool,
    volume_drag: Option<u8>,
    /// What the system's players do (set by a thread, once it listens).
    system: Option<Arc<AppWatcher>>,
    /// The music app's player, and whether it is the one shown.
    app: Option<(nowplaying::Player, &'static Brand)>,
    app_shown: bool,
    app_cover: Arc<Mutex<AppCover>>,
}

/// Whether the music app's player shows rather than Spotify's: whichever
/// plays (Spotify if both do); neither: the one that showed last.
fn app_shows(last: bool, spotify: Option<bool>, app: Option<bool>) -> bool {
    match (spotify, app) {
        (Some(true), _) | (_, None) => false,
        (None, _) | (_, Some(true)) => true,
        _ => last,
    }
}

fn time(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// A round icon button (`key` names it and its tinted icon); returns whether it was clicked.
fn icon_button(ui: &mut Ui, center: egui::Pos2, svg: &'static [u8], key: &str, color: Color32, hover_color: Color32, tip: &str) -> bool {
    let tip = crate::i18n::tr(tip);
    let r = Rect::from_center_size(center, vec2(28.0, 28.0));
    let resp = ui.interact(r, egui::Id::new(("spotify_btn", key)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip);
    let c = if resp.hovered() { hover_color } else { color };
    egui::Image::new(super::add_server::tinted_svg(key, svg, c)).paint_at(ui, Rect::from_center_size(center, vec2(18.0, 18.0)));
    resp.clicked()
}

impl SpotifyPanel {
    /// Where the track is now (moving on by itself while it plays).
    fn progress(&self) -> u64 {
        if let Some((p, _)) = self.app.as_ref().filter(|_| self.app_shown) {
            return p.position_at(crate::app::now_ms()).unwrap_or(0);
        }
        let Some(p) = &self.now else { return 0 };
        let ran = match (p.playing, self.at) {
            (true, Some(at)) => at.elapsed().as_millis() as u64,
            _ => 0,
        };
        (p.progress_ms + ran).min(p.duration_ms)
    }

    /// What the player shows, and whose.
    fn shown(&self) -> Option<(Player, &'static Brand, nowplaying::Can)> {
        let Some((p, brand)) = self.app.as_ref().filter(|_| self.app_shown) else {
            return Some((self.now.clone()?, &BRANDS[0], nowplaying::Can { seek: true, shuffle: Some(false), repeat: Some("off") }));
        };
        let shown = Player {
            playing: p.playing,
            track: p.title.clone(),
            artists: p.artist.clone(),
            duration_ms: p.duration_ms.unwrap_or(0),
            shuffle: p.can.shuffle.unwrap_or(false),
            repeat: p.can.repeat.unwrap_or("off").into(),
            ..Default::default()
        };
        Some((shown, brand, p.can.clone()))
    }

    /// Reads what the music apps do now; listening starts the first time.
    fn app_tick(&mut self, ctx: &egui::Context) {
        let system = self.system.get_or_insert_with(|| {
            let slot = Arc::new(AppWatcher::new());
            let (theirs, ctx) = (slot.clone(), ctx.clone());
            let _ = std::thread::Builder::new().name("music apps".into()).spawn(move || {
                let _ = theirs.set(nowplaying::Watcher::start(move || ctx.request_repaint()));
            });
            slot
        });
        let players = system.get().and_then(|w| w.as_ref()).map(|w| w.players()).unwrap_or_default();
        let mut apps: Vec<_> = players.into_iter().filter(|p| !p.title.is_empty()).filter_map(|p| crate::soundcloud::music_app(&p.id).and_then(|s| BRANDS.iter().find(|b| b.name == s)).map(|b| (p, b))).collect();
        apps.sort_by_key(|(p, _)| !p.playing);
        self.app = apps.into_iter().next();
        self.app_shown = app_shows(self.app_shown, self.now.as_ref().map(|p| p.playing), self.app.as_ref().map(|(p, _)| p.playing));
        let Some((p, _)) = &self.app else { return };
        let song = format!("{}|{}|{}", p.id, p.title, p.artist);
        let Ok(mut cover) = self.app_cover.lock() else { return };
        if cover.song == song {
            return;
        }
        if !cover.uri.is_empty() {
            ctx.forget_image(&cover.uri);
        }
        *cover = AppCover { uri: format!("bytes://music-app-cover-{}", crate::app::now_ms()), song: song.clone(), bytes: None };
        let (system, slot, id, ctx) = (system.clone(), self.app_cover.clone(), p.id.clone(), ctx.clone());
        let _ = std::thread::Builder::new().name("music app cover".into()).spawn(move || {
            // (The picture comes a moment after the title.)
            for _ in 0..4 {
                std::thread::sleep(Duration::from_millis(600));
                let read = system.get().and_then(|w| w.as_ref()).and_then(|w| w.cover(&id));
                let Ok(mut cover) = slot.lock() else { return };
                if cover.song != song {
                    return;
                }
                if let Some(nowplaying::Cover::Bytes(b)) = read {
                    cover.bytes = Some(b.into());
                    ctx.request_repaint();
                    return;
                }
            }
        });
    }

    /// Tell the music app shown something.
    fn app_do(&self, cmd: Sp) {
        use nowplaying::Control as C;
        let (Some((p, _)), Some(system)) = (&self.app, self.system.clone()) else { return };
        let control = match cmd {
            Sp::Play => C::Play,
            Sp::Pause => C::Pause,
            Sp::Next => C::Next,
            Sp::Previous => C::Previous,
            Sp::Seek(ms) => C::Seek(ms),
            Sp::Shuffle(on) => C::Shuffle(on),
            Sp::Repeat(mode) => C::Repeat(mode),
            Sp::Volume(_) | Sp::PlayContext(_) | Sp::Transfer(_) => return,
        };
        let id = p.id.clone();
        let _ = std::thread::Builder::new().name("music app".into()).spawn(move || {
            if !system.get().and_then(|w| w.as_ref()).is_some_and(|w| w.control(&id, &control)) {
                log::info!("music app: it didn't take {control:?}");
            }
        });
    }
}

/// Brings an app to the front by the name Windows knows it by.
#[cfg(windows)]
fn open_app(id: &str) {
    if id.chars().all(|c| c.is_ascii_alphanumeric() || "._!-".contains(c)) {
        let _ = std::process::Command::new("explorer.exe").arg(format!("shell:AppsFolder\\{id}")).spawn();
    }
}

#[cfg(not(windows))]
fn open_app(_id: &str) {}

impl Velora {
    fn spotify_on(&self) -> bool {
        self.rencord.enabled(rencord::plugins::spotify_controls::ID).is_some()
    }

    /// The controller's height in the panel stack (0 while switched off).
    pub fn spotify_panel_height(&self) -> f32 {
        match (self.spotify_on(), self.spotify_panel.app_shown || self.spotify_panel.now.is_some()) {
            (false, _) => 0.0,
            (true, true) => FULL,
            (true, false) => SHORT,
        }
    }

    /// Ask Spotify what's playing every few seconds while it plays (less
    /// often otherwise); the bar moves on by itself in between.
    pub fn spotify_panel_tick(&mut self, ctx: &egui::Context) {
        if !self.spotify_on() || self.conn != crate::app::ConnState::Online {
            return;
        }
        // (The demo listens to nothing of yours.)
        if !self.demo || crate::diagnostics::dev_var_os("VELORA_DEV_MUSIC").is_some() {
            self.spotify_panel.app_tick(ctx);
            if self.spotify_panel.app_shown && self.spotify_panel.app.as_ref().is_some_and(|(p, _)| p.playing) {
                ctx.request_repaint_after(Duration::from_millis(500));
            }
        }
        let sp = &self.spotify_panel;
        let playing = sp.now.as_ref().is_some_and(|p| p.playing);
        let focused = ctx.input(|i| i.focused);
        let every = if sp.error.is_some() {
            Duration::from_secs(30)
        } else if playing && focused {
            Duration::from_secs(3)
        } else {
            Duration::from_secs(10)
        };
        // A track that has just ended: the next one is asked for straight away.
        let ended = playing && sp.now.as_ref().is_some_and(|p| p.duration_ms > 0 && sp.progress() >= p.duration_ms);
        let due = sp.asked.is_none_or(|t| t.elapsed() >= every || (ended && t.elapsed() >= Duration::from_secs(1)));
        if due && !sp.waiting {
            self.spotify_panel.asked = Some(Instant::now());
            self.spotify_panel.waiting = true;
            self.backend.send(Command::Spotify(SpotifyRequest::State));
        }
        if playing {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    pub fn spotify_player_answer(&mut self, result: Result<(Option<Player>, Vec<Device>), String>) {
        let sp = &mut self.spotify_panel;
        sp.waiting = false;
        match result {
            Ok((now, devices)) => {
                sp.now = now;
                sp.at = Some(Instant::now());
                sp.devices = devices;
                sp.error = None;
            }
            Err(e) => {
                log::info!("spotify controller: {e}");
                sp.error = Some(e);
            }
        }
    }

    pub fn spotify_playlists_answer(&mut self, result: Result<Vec<Playlist>, String>) {
        self.spotify_panel.playlists = Some(result);
    }

    /// Something to tell Spotify: shown at once, sent, then the real state follows.
    fn spotify_do(&mut self, cmd: Sp) {
        if self.spotify_panel.app_shown {
            return self.spotify_panel.app_do(cmd);
        }
        let progress = self.spotify_panel.progress();
        if let Some(p) = self.spotify_panel.now.as_mut() {
            p.progress_ms = progress;
            match &cmd {
                Sp::Play => p.playing = true,
                Sp::Pause => p.playing = false,
                Sp::Seek(ms) => p.progress_ms = *ms,
                Sp::Shuffle(on) => p.shuffle = *on,
                Sp::Repeat(m) => p.repeat = m.clone(),
                Sp::Volume(v) => p.volume = Some(*v),
                _ => {}
            }
            self.spotify_panel.at = Some(Instant::now());
        }
        self.spotify_panel.asked = Some(Instant::now());
        self.backend.send(Command::Spotify(SpotifyRequest::Do(cmd)));
    }

    /// The controller, drawn into `rect` at the top of the user panel.
    pub fn spotify_panel_ui(&mut self, ui: &mut Ui, rect: Rect, t: &Theme) {
        let mut act: Option<Sp> = None;
        let mut toggle_list = false;
        let sp = &self.spotify_panel;
        let Some((p, brand, can)) = sp.shown() else {
            self.spotify_idle_ui(ui, rect, t);
            return;
        };
        let (color, spotify) = (brand.color, brand.name == "Spotify");

        // ---- cover, title, artists, playlists ----
        let art = Rect::from_min_size(pos2(rect.left() + 8.0, rect.top() + 8.0), vec2(40.0, 40.0));
        let cover = sp.app_cover.lock().ok().filter(|_| !spotify).and_then(|c| Some((c.uri.clone(), c.bytes.clone()?)));
        match (&p.art, cover) {
            (Some(url), _) => {
                egui::Image::new(url.as_str()).rounding(4.0).paint_at(ui, art);
            }
            (None, Some((uri, bytes))) => egui::Image::from_bytes(uri, egui::load::Bytes::Shared(bytes)).rounding(4.0).paint_at(ui, art),
            (None, None) => {
                ui.painter().rect_filled(art, 4.0, crate::style::overlay(0.08));
                egui::Image::new(super::add_server::tinted_svg(brand.key, brand.logo, color)).paint_at(ui, art.shrink(10.0));
            }
        }
        let text_left = art.right() + 10.0;
        let text_right = rect.right() - 40.0;
        let clip = ui.painter_at(Rect::from_min_max(pos2(text_left, rect.top()), pos2(text_right, art.bottom() + 2.0)));
        let line = |y: f32, text: &str, font: FontId, color: Color32| {
            let g = super::media_viewer::elided(ui, text, font, color, text_right - text_left);
            clip.galley(pos2(text_left, art.top() + y - g.size().y / 2.0), g, color);
        };
        line(11.0, &p.track, bold_font(14.0), t.header_primary);
        let sub = match &p.device {
            _ if !spotify => format!("{} · {}", p.artists, brand.name),
            Some(d) => crate::i18n::trf("{artists} · on {device}", &[("artists", &p.artists), ("device", &d)]),
            None => p.artists.clone(),
        };
        line(30.0, &sub, FontId::proportional(12.0), t.text_muted);
        // The song (cover, title, artists) opens the Spotify app; its page
        // on the web when the app isn't running here.
        let song = Rect::from_min_max(art.min, pos2(text_right, art.bottom()));
        if ui.interact(song, egui::Id::new("spotify_title"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(crate::i18n::trf("Open in {app}", &[("app", &brand.name)])).clicked() && !(cfg!(windows) && crate::games::show_running(brand.exe)) {
            if let Some(link) = &p.link {
                ui.ctx().open_url(egui::OpenUrl::new_tab(link));
            } else if let Some((app, _)) = sp.app.as_ref().filter(|_| !spotify) {
                open_app(&app.id);
            }
        }
        let list_at = pos2(rect.right() - 22.0, art.center().y);
        // (Only Spotify gives its playlists.)
        if spotify && icon_button(ui, list_at, LIST, "sp-list", t.interactive_normal, t.header_primary, "Your playlists") {
            toggle_list = true;
        }

        // ---- shuffle, previous, play / pause, next, repeat ----
        let cy = rect.top() + 68.0;
        let cx = rect.center().x;
        // (Closer in a narrow panel, so repeat stays clear of the volume.)
        let far = 84f32.min(rect.width() / 2.0 - 48.0);
        let active = |on: bool| if on { color } else { t.interactive_normal };
        if can.shuffle.is_some() && icon_button(ui, pos2(cx - far, cy), SHUFFLE, "sp-shuffle", active(p.shuffle), if p.shuffle { color } else { t.header_primary }, if p.shuffle { "Shuffle: on" } else { "Shuffle: off" }) {
            act = Some(Sp::Shuffle(!p.shuffle));
        }
        if icon_button(ui, pos2(cx - 44.0, cy), PREVIOUS, "sp-prev", t.interactive_normal, t.header_primary, "Previous") {
            act = Some(Sp::Previous);
        }
        let play = Rect::from_center_size(pos2(cx, cy), vec2(32.0, 32.0));
        let resp = ui.interact(play, egui::Id::new("spotify_play"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.painter().circle_filled(play.center(), if resp.hovered() { 17.0 } else { 16.0 }, Color32::WHITE);
        let glyph = if p.playing { (PAUSE, "sp-pause") } else { (PLAY, "sp-play") };
        egui::Image::new(super::add_server::tinted_svg(glyph.1, glyph.0, Color32::BLACK)).paint_at(ui, Rect::from_center_size(play.center(), vec2(16.0, 16.0)));
        if resp.on_hover_text(crate::i18n::tr(if p.playing { "Pause" } else { "Play" })).clicked() {
            act = Some(if p.playing { Sp::Pause } else { Sp::Play });
        }
        if icon_button(ui, pos2(cx + 44.0, cy), NEXT, "sp-next", t.interactive_normal, t.header_primary, "Next") {
            act = Some(Sp::Next);
        }
        let repeat_tip = match p.repeat.as_str() {
            "context" => "Repeat: on",
            "track" => "Repeat: this song",
            _ => "Repeat: off",
        };
        let repeat_at = pos2(cx + far, cy);
        if can.repeat.is_some() && icon_button(ui, repeat_at, REPEAT, "sp-repeat", active(p.repeat != "off"), if p.repeat != "off" { color } else { t.header_primary }, repeat_tip) {
            // Spotify's order: off → the playlist → this song → off.
            let next = match p.repeat.as_str() {
                "off" => "context",
                "context" => "track",
                _ => "off",
            };
            act = Some(Sp::Repeat(next.into()));
        }
        if p.repeat == "track" {
            ui.painter().text(repeat_at + vec2(8.0, -8.0), Align2::CENTER_CENTER, "1", bold_font(9.0), color);
        }
        for (on, at) in [(p.shuffle, pos2(cx - far, cy)), (p.repeat != "off", repeat_at)] {
            if on {
                ui.painter().circle_filled(at + vec2(0.0, 13.0), 1.5, color);
            }
        }

        // ---- the seek bar ----
        let by = rect.top() + 96.0;
        let progress = sp.progress();
        let bar = Rect::from_min_max(pos2(rect.left() + 44.0, by - 2.0), pos2(rect.right() - 44.0, by + 2.0));
        let hit = bar.expand2(vec2(4.0, 6.0));
        let seeks = can.seek && p.duration_ms > 0;
        let resp = ui.interact(hit, egui::Id::new("spotify_seek"), if seeks { Sense::click_and_drag() } else { Sense::hover() });
        let resp = if seeks { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
        let at_pointer = |resp: &egui::Response| resp.interact_pointer_pos().map(|pos| ((pos.x - bar.left()) / bar.width()).clamp(0.0, 1.0));
        let mut drag = self.spotify_panel.drag;
        if resp.dragged() || resp.is_pointer_button_down_on() {
            drag = at_pointer(&resp).or(drag);
        }
        if resp.drag_stopped() || resp.clicked() {
            if let Some(f) = at_pointer(&resp).or(drag) {
                act = Some(Sp::Seek((f as f64 * p.duration_ms as f64) as u64));
            }
            drag = None;
        }
        let shown = drag.unwrap_or(if p.duration_ms > 0 { progress as f32 / p.duration_ms as f32 } else { 0.0 });
        let hot = seeks && resp.hovered() || drag.is_some();
        ui.painter().rect_filled(bar, 2.0, crate::style::overlay(0.2));
        let filled = Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * shown, bar.bottom()));
        ui.painter().rect_filled(filled, 2.0, if hot { color } else { t.header_primary });
        if hot {
            ui.painter().circle_filled(pos2(filled.right(), bar.center().y), 6.0, Color32::WHITE);
        }
        let shown_ms = drag.map_or(progress, |f| (f as f64 * p.duration_ms as f64) as u64);
        ui.painter().text(pos2(rect.left() + 38.0, by), Align2::RIGHT_CENTER, time(shown_ms), FontId::proportional(11.0), t.text_muted);
        ui.painter().text(pos2(rect.right() - 38.0, by), Align2::LEFT_CENTER, time(p.duration_ms), FontId::proportional(11.0), t.text_muted);
        self.spotify_panel.drag = drag;

        // ---- volume, at the right end of the controls row ----
        let volume = if spotify { self.spotify_volume_ui(ui, pos2(rect.right() - 22.0, cy), p.volume, t) } else { None };
        if let Some(volume) = volume {
            act = Some(Sp::Volume(volume));
        }

        if toggle_list {
            self.toggle_spotify_playlists();
        }
        if let Some(cmd) = act {
            self.spotify_do(cmd);
        }
        self.spotify_playlists_ui(ui.ctx(), rect, t);
    }

    /// The speaker button on the controls row and, while open, its slider above it.
    /// Returns the volume to send: once, when the slider is let go (one request to
    /// Spotify per change, not one per frame of the drag).
    fn spotify_volume_ui(&mut self, ui: &mut Ui, at: egui::Pos2, volume: Option<u8>, t: &Theme) -> Option<u8> {
        let button = Rect::from_center_size(at, vec2(24.0, 24.0));
        let resp = ui.interact(button, egui::Id::new("spotify_volume"), Sense::click());
        let Some(volume) = volume else {
            // Phones and some speakers don't let Spotify Connect set their volume.
            ui.painter().text(at, Align2::CENTER_CENTER, crate::style::icon::SPEAK, icon_font(16.0), t.text_muted.gamma_multiply(0.5));
            resp.on_hover_text(crate::i18n::tr("This device's volume can't be changed from here"));
            self.spotify_panel.volume_open = false;
            return None;
        };
        let shown = self.spotify_panel.volume_drag.unwrap_or(volume);
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let hot = resp.hovered() || self.spotify_panel.volume_open;
        let glyph = if shown == 0 { crate::style::icon::MUTE } else { crate::style::icon::SPEAK };
        ui.painter().text(at, Align2::CENTER_CENTER, glyph, icon_font(16.0), if hot { t.header_primary } else { t.interactive_normal });
        if resp.on_hover_text(crate::i18n::trf("Volume: {n}%", &[("n", &shown)])).clicked() {
            self.spotify_panel.volume_open = !self.spotify_panel.volume_open;
        }
        if !self.spotify_panel.volume_open {
            return None;
        }
        let pop = Rect::from_min_size(pos2(at.x - 30.0, button.top() - 164.0), vec2(60.0, 156.0));
        let mut send = None;
        let mut drag = self.spotify_panel.volume_drag;
        let area = egui::Area::new(egui::Id::new("spotify_volume_pop")).order(Order::Foreground).fixed_pos(pop.min).constrain(true).show(ui.ctx(), |ui| {
            let (r, _) = ui.allocate_exact_size(pop.size(), Sense::hover());
            ui.painter().rect_filled(r, 10.0, t.bg_floating);
            ui.painter().rect_stroke(r, 10.0, Stroke::new(1.0_f32, t.border_subtle));
            let track = Rect::from_center_size(pos2(r.center().x, r.top() + 72.0), vec2(6.0, 110.0));
            let tr = ui.interact(track.expand2(vec2(18.0, 8.0)), egui::Id::new("spotify_volume_track"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let level = |pos: egui::Pos2| (((track.bottom() - pos.y) / track.height()).clamp(0.0, 1.0) * 100.0).round() as u8;
            if tr.dragged() || tr.is_pointer_button_down_on() {
                drag = tr.interact_pointer_pos().map(level).or(drag);
            }
            if tr.drag_stopped() || tr.clicked() {
                send = tr.interact_pointer_pos().map(level).or(drag);
                drag = None;
            }
            let v = send.or(drag).unwrap_or(volume);
            let fill_h = track.height() * f32::from(v) / 100.0;
            ui.painter().rect_filled(track, 3.0, crate::style::overlay(0.2));
            ui.painter().rect_filled(Rect::from_min_max(pos2(track.left(), track.bottom() - fill_h), track.max), 3.0, GREEN);
            ui.painter().circle_filled(pos2(track.center().x, track.bottom() - fill_h), 8.0, Color32::WHITE);
            ui.painter().text(pos2(r.center().x, r.bottom() - 16.0), Align2::CENTER_CENTER, format!("{v}%"), FontId::proportional(12.0), t.text_normal);
        });
        self.spotify_panel.volume_drag = drag;
        // A press anywhere else closes it.
        let outside = ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p) && !button.contains(p)));
        if outside {
            self.spotify_panel.volume_open = false;
        }
        send.filter(|v| *v != volume)
    }

    /// Nothing is playing (or Spotify can't be reached): say so, and offer to
    /// start it on this PC.
    fn spotify_idle_ui(&mut self, ui: &mut Ui, rect: Rect, t: &Theme) {
        let sp = &self.spotify_panel;
        let logo = Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), vec2(24.0, 24.0));
        egui::Image::new(super::add_server::tinted_svg("sp-logo", SPOTIFY, GREEN)).paint_at(ui, logo);
        let (title, sub) = match (&sp.error, sp.asked) {
            (Some(e), _) => ("Spotify", crate::i18n::tr(e).to_string()),
            (None, None) => ("Spotify", crate::i18n::tr("Connecting…").to_string()),
            (None, Some(_)) => (crate::i18n::tr("Nothing playing"), crate::i18n::tr("Play something in Spotify, Deezer or Apple Music.").to_string()),
        };
        let pc = sp.devices.iter().find(|d| d.kind.eq_ignore_ascii_case("computer")).cloned();
        let button_w = if sp.error.is_none() { 92.0 } else { 0.0 };
        let clip = ui.painter_at(Rect::from_min_max(pos2(logo.right() + 10.0, rect.top()), pos2(rect.right() - button_w - 12.0, rect.bottom())));
        let room = clip.clip_rect().width();
        let shown = super::elide_text_emoji(ui, title, &bold_font(14.0), room);
        clip.text(pos2(logo.right() + 10.0, rect.center().y - 9.0), Align2::LEFT_CENTER, shown, bold_font(14.0), t.header_primary);
        let shown = super::elide_text_emoji(ui, &sub, &FontId::proportional(12.0), room);
        clip.text(pos2(logo.right() + 10.0, rect.center().y + 9.0), Align2::LEFT_CENTER, shown, FontId::proportional(12.0), t.text_muted);
        if !sub.is_empty() && sub.len() > 40 {
            ui.interact(rect, egui::Id::new("spotify_idle_tip"), Sense::hover()).on_hover_text(sub);
        }
        if sp.error.is_some() {
            return;
        }
        let b = Rect::from_min_size(pos2(rect.right() - button_w - 8.0, rect.center().y - 14.0), vec2(button_w, 28.0));
        let resp = ui.interact(b, egui::Id::new("spotify_idle_button"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.painter().rect_filled(b, 6.0, if resp.hovered() { crate::style::overlay(0.2) } else { crate::style::overlay(0.12) });
        let (label, tip) = match &pc {
            Some(d) => (crate::i18n::tr("Use this PC"), crate::i18n::trf("Play on {name}", &[("name", &d.name)])),
            None => (crate::i18n::tr("Playlists"), crate::i18n::tr("Your playlists").to_string()),
        };
        ui.painter().text(b.center(), Align2::CENTER_CENTER, label, crate::style::medium(13.0), t.header_primary);
        if resp.on_hover_text(tip).clicked() {
            match pc {
                Some(d) => self.spotify_do(Sp::Transfer(d.id)),
                None => self.toggle_spotify_playlists(),
            }
        }
        self.spotify_playlists_ui(ui.ctx(), rect, t);
    }

    fn toggle_spotify_playlists(&mut self) {
        let sp = &mut self.spotify_panel;
        sp.playlists_open = !sp.playlists_open;
        if sp.playlists_open && !matches!(sp.playlists, Some(Ok(_))) {
            sp.playlists = None;
            self.backend.send(Command::Spotify(SpotifyRequest::Playlists));
        }
    }

    /// Your playlists, in a list over the chat right of the panel: a click plays one.
    fn spotify_playlists_ui(&mut self, ctx: &egui::Context, panel: Rect, t: &Theme) {
        if !self.spotify_panel.playlists_open {
            return;
        }
        let mut pick: Option<String> = None;
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        // Right of the panel, its bottom level with the panel's (its height
        // worked out here: an area placed by its bottom would use last frame's).
        let rows = match &self.spotify_panel.playlists {
            Some(Ok(list)) if !list.is_empty() => (list.len() as f32 * 40.0).min(320.0),
            _ => 24.0,
        };
        let height = 8.0 + 20.0 + 6.0 + rows + 8.0;
        let at = pos2(panel.right() + 12.0, (panel.bottom() - height).max(ctx.screen_rect().top() + 40.0));
        let area = egui::Area::new(egui::Id::new("spotify_playlists")).order(Order::Foreground).fixed_pos(at).show(ctx, |ui| {
            egui::Frame::none().fill(t.bg_floating).rounding(8.0).stroke(Stroke::new(1.0_f32, t.border_subtle)).inner_margin(8.0).show(ui, |ui| {
                ui.set_width(260.0);
                ui.label(egui::RichText::new(crate::i18n::tr("Your playlists")).font(bold_font(14.0)).color(t.header_primary));
                ui.add_space(6.0);
                match &self.spotify_panel.playlists {
                    None => {
                        super::chat_placeholder::text_rows(ui, 1, t.text_normal, 3);
                    }
                    Some(Err(e)) => {
                        ui.label(egui::RichText::new(e).size(13.0).color(t.danger));
                    }
                    Some(Ok(list)) if list.is_empty() => {
                        ui.label(egui::RichText::new(crate::i18n::tr("No playlists on your Spotify.")).size(13.0).color(t.text_muted));
                    }
                    Some(Ok(list)) => {
                        crate::ui::scroll::vertical().max_height(rows).min_scrolled_height(rows).show(ui, |ui| {
                            for pl in list {
                                let (r, resp) = ui.allocate_exact_size(vec2(260.0, 40.0), Sense::click());
                                if resp.hovered() {
                                    ui.painter().rect_filled(r, 4.0, crate::style::overlay(0.08));
                                }
                                let cover = Rect::from_min_size(pos2(r.left() + 4.0, r.top() + 4.0), vec2(32.0, 32.0));
                                match &pl.image {
                                    Some(url) => {
                                        egui::Image::new(url.as_str()).rounding(4.0).paint_at(ui, cover);
                                    }
                                    None => {
                                        ui.painter().rect_filled(cover, 4.0, crate::style::overlay(0.1));
                                    }
                                }
                                let clip = ui.painter_at(Rect::from_min_max(pos2(cover.right() + 8.0, r.top()), r.max));
                                clip.text(pos2(cover.right() + 8.0, r.center().y), Align2::LEFT_CENTER, &pl.name, crate::style::medium(14.0), t.text_normal);
                                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    pick = Some(pl.uri.clone());
                                }
                            }
                        });
                    }
                }
            });
        });
        close |= super::pressed_outside(ctx, area.response.rect) && !ctx.input(|i| i.pointer.interact_pos().is_some_and(|p| panel.contains(p)));
        if let Some(uri) = pick {
            self.spotify_do(Sp::PlayContext(uri));
            close = true;
        }
        if close {
            self.spotify_panel.playlists_open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::app_shows;

    #[test]
    fn the_player_shows_whichever_plays() {
        let (on, off) = (Some(true), Some(false));
        assert!(app_shows(false, off, on) && app_shows(false, None, off), "the app plays, or is alone");
        assert!(!app_shows(true, on, on) && !app_shows(true, off, None), "Spotify plays too, or the app closed");
        assert!(app_shows(true, off, off) && !app_shows(false, off, off), "both paused: no change");
    }
}
