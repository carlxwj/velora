//! Discord's Activities (games and apps played together in a call): the
//! launcher over the call's controls, the picker with every one Discord
//! offers there, and the one running, which is a web page of its maker's.
//!
//! The page runs in a webview of its own (`embed_view.rs`), inside a small
//! host page that speaks the Embedded App SDK's protocol with it
//! (`activity-host.html`). What it asks for (who is here, a sign-in) is
//! answered here; it never sees the account's token.

use crate::app::{PlayerPlace, Velora};
use crate::embed_view::EmbedView;
use crate::style::{bold_font, icon, icon_font, overlay, Theme};
use discord::model::{Id, User};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, FontId, Order, Rect, RichText, Rounding, Sense, Stroke, Ui};
use reqwest::Method;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

const LAUNCH: &str = "activity:launch";
const TICKET: &str = "activity:ticket";
const REFRESH: &str = "activity:refresh";
const CONSENT: &str = "activity:consent";
const AUTHORIZE: &str = "activity:authorize";
const LEAVE: &str = "activity:leave";
/// How many of the activities you opened last the picker keeps.
const RECENT: usize = 8;

/// One activity of Discord's list.
#[derive(Clone, Debug, PartialEq)]
struct Card {
    app: Id,
    name: String,
    description: String,
    icon: Option<String>,
    cover: Option<String>,
    /// Discord's tag on it ("NEW", "UPDATED", "PROMOTED").
    label: Option<&'static str>,
}

/// An activity running in a call (`EMBEDDED_ACTIVITY_UPDATE_V2`).
#[derive(Clone, Debug, PartialEq)]
struct Instance {
    app: Id,
    id: String,
    launch: String,
    location: String,
    channel: Id,
    guild: Option<Id>,
    users: Vec<Id>,
}

impl Instance {
    fn read(d: &Value) -> Option<Self> {
        let at = &d["location"];
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        Some(Self {
            app: Id::from_value(&d["application_id"])?,
            id: d["composite_instance_id"].as_str().or(d["instance_id"].as_str()).unwrap_or_default().to_string(),
            launch: text(&d["launch_id"]),
            location: text(&at["id"]),
            channel: Id::from_value(&at["channel_id"])?,
            guild: Id::from_value(&at["guild_id"]).or_else(|| Id::from_value(&d["guild_id"])),
            users: d["participants"].as_array().into_iter().flatten().filter_map(|p| Id::from_value(&p["user_id"])).collect(),
        })
    }
}

/// The activity open in this window.
struct Running {
    at: Instance,
    name: String,
    frame: String,
    view: Option<EmbedView>,
    /// The page's address, once its ticket came: opened where the call shows.
    src: Option<String>,
    /// What the page was allowed (its OAuth2 scopes), as Discord told it.
    scopes: HashSet<String>,
    events: HashSet<String>,
    speaking: HashSet<Id>,
    /// Where it goes once this frame is on screen (see `pending_place`).
    place: Option<(Rect, Rect)>,
}

/// A sign-in the page asked for (`AUTHORIZE`).
struct SignIn {
    nonce: Value,
    query: String,
    scopes: Vec<String>,
    /// Your answer is needed: Discord says it wasn't allowed yet.
    ask: bool,
}

#[derive(Default)]
pub struct Activities {
    /// The picker: what is searched, and the pass it opened in.
    picker: Option<(String, u64)>,
    /// The five suggestions over a call button.
    launcher: Option<(Rect, u64)>,
    shelf: HashMap<Option<Id>, Result<Arc<Vec<Card>>, String>>,
    instances: HashMap<(Id, Id), Instance>,
    /// Asked for: (call, app, when).
    launching: Option<(Id, Id, Instant)>,
    running: Option<Running>,
    sign_in: Option<SignIn>,
    refresh: Option<Value>,
}

fn shelf_tag(guild: Option<Id>) -> String {
    format!("activity:shelf:{}", guild.map(|g| g.to_string()).unwrap_or_default())
}

/// Discord's list: each activity it offers, in its order.
fn read_shelf(v: &Value, now: chrono::DateTime<chrono::Utc>) -> Vec<Card> {
    let apps: HashMap<Id, &Value> = v["applications"].as_array().into_iter().flatten().filter_map(|a| Some((Id::from_value(&a["id"])?, a))).collect();
    let mut seen = HashSet::new();
    v["activities"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|config| {
            let app = Id::from_value(&config["application_id"])?;
            let a = apps.get(&app)?;
            if !seen.insert(app) {
                return None;
            }
            let assets = &v["assets"][app.to_string()];
            let cover = assets
                .as_array()
                .into_iter()
                .flatten()
                .chain(assets.as_object().into_iter().flat_map(|o| o.values()))
                .find(|x| x["name"] == "embedded_cover")
                .and_then(|x| Some(format!("https://cdn.discordapp.com/app-assets/{app}/{}.png?size=512", x["id"].as_str()?)))
                .or_else(|| Some(format!("https://cdn.discordapp.com/app-icons/{app}/{}.png?size=512", a["cover_image"].as_str()?)));
            // (An advertiser's is tagged as such, whatever else it is.)
            let ad = config["displays_advertisements"] == true;
            let platform = &config["client_platform_config"]["web"];
            let date = |k: &str| platform[k].as_str().and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok());
            let label = match (platform["label_type"].as_u64(), date("label_from"), date("label_until")) {
                _ if ad => Some("PROMOTED"),
                (Some(kind @ (1 | 2)), Some(from), Some(until)) if from < now && now < until => Some(if kind == 1 { "NEW" } else { "UPDATED" }),
                _ => None,
            };
            Some(Card {
                app,
                name: a["name"].as_str().unwrap_or_default().to_string(),
                description: a["description"].as_str().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" "),
                icon: a["icon"].as_str().map(|i| format!("https://cdn.discordapp.com/app-icons/{app}/{i}.png?size=128")),
                cover,
                label,
            })
        })
        .collect()
}

/// The page's address, as Discord's client builds it.
fn page_address(at: &Instance, frame: &str, ticket: &str) -> String {
    let mut q = url::form_urlencoded::Serializer::new(String::new());
    q.append_pair("instance_id", &at.id).append_pair("location_id", &at.location).append_pair("launch_id", &at.launch).append_pair("discord_proxy_ticket", ticket);
    if let Some(g) = at.guild {
        q.append_pair("guild_id", &g.to_string());
    }
    q.append_pair("channel_id", &at.channel.to_string()).append_pair("frame_id", frame).append_pair("platform", "desktop");
    format!("https://{}.discordsays.com/?{}", at.app, q.finish())
}

/// The code in the address Discord sends a sign-in back to.
fn code_of(location: &str) -> Option<String> {
    url::Url::parse(location).ok()?.query_pairs().find(|(k, _)| k == "code").map(|(_, v)| v.into_owned())
}

fn user_json(u: &User) -> Value {
    json!({
        "id": u.id.to_string(), "username": u.username, "global_name": u.global_name, "discriminator": u.discriminator.as_deref().unwrap_or("0"),
        "avatar": u.avatar, "bot": u.bot, "flags": 0, "public_flags": u.public_flags, "avatar_decoration_data": null,
    })
}

/// A random UUID (version 4), as the page wants its frame named.
fn uuid() -> String {
    let mut b: [u8; 16] = rand::random();
    b[6] = b[6] & 0x0f | 0x40;
    b[8] = b[8] & 0x3f | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

/// What a page may ask to see, in words.
fn scope_label(scope: &str) -> &str {
    match scope {
        "identify" => "Access your username, avatar, and banner",
        "email" => "Access your email address",
        "guilds" => "Know what servers you're in",
        "guilds.join" => "Join servers for you",
        "guilds.members.read" => "Read your member info (nickname, avatar, roles, etc) for servers you belong to",
        "connections" => "Access your third-party connections",
        "applications.commands" => "Create commands",
        "applications.entitlements" => "Read your application entitlements",
        "rpc.activities.write" => "Update your activity",
        "rpc.voice.read" => "Read your voice settings and listen for voice events",
        "relationships.read" => "Access your friends list",
        other => other,
    }
}

impl Velora {
    /// The call you're in: its server and channel.
    fn activity_call(&self) -> Option<(Option<Id>, Id)> {
        self.voice.as_ref().filter(|v| v.connected).map(|v| (v.guild, v.channel))
    }

    /// Whether activities can be started in this call (servers may forbid them).
    pub fn activities_allowed(&self) -> bool {
        let Some((guild, channel)) = self.activity_call() else { return false };
        guild.is_none() || !self.is_stage(channel) && self.store.channels.get(&channel).and_then(|c| self.store.channel_perms(c)).is_none_or(|p| p & (1 << 39 | 1 << 3) != 0)
    }

    pub fn activity_open(&self) -> bool {
        self.activities.launcher.is_some() || self.activities.picker.is_some()
    }

    /// An activity is open in `channel`'s call, here.
    pub fn activity_in(&self, channel: Id) -> bool {
        self.activities.running.as_ref().is_some_and(|r| r.at.channel == channel)
    }

    fn fetch_shelf(&mut self, guild: Option<Id>) {
        if matches!(self.activities.shelf.get(&guild), Some(Ok(_))) {
            return;
        }
        self.activities.shelf.remove(&guild);
        let query = guild.map(|g| format!("?guild_id={g}")).unwrap_or_default();
        self.api_get_once(&shelf_tag(guild), format!("/activities/shelf{query}"));
    }

    pub fn activity_launcher_open(&self) -> bool {
        self.activities.launcher.is_some()
    }

    /// Where the button is now (the window may be resized under it).
    pub fn activity_anchor(&mut self, anchor: Rect) {
        if let Some(l) = self.activities.launcher.as_mut() {
            l.0 = anchor;
        }
    }

    /// The tile beside yours while you're alone in a call: the first
    /// activities' icons on Discord's purple.
    pub fn activity_hint(&mut self, ui: &mut Ui, r: Rect) {
        let guild = self.activity_call().and_then(|c| c.0);
        if !self.activities.shelf.contains_key(&guild) {
            self.fetch_shelf(guild);
        }
        super::call::gradient_rrect(ui.painter(), r, 8.0, Color32::from_rgb(54, 10, 46), Color32::from_rgb(6, 2, 8));
        let Some(Ok(cards)) = self.activities.shelf.get(&guild) else { return };
        let size = (r.height() * 0.3).clamp(40.0, 112.0);
        let c = r.center() - vec2(0.0, r.height() * 0.1);
        for (i, card) in cards.iter().filter(|c| c.icon.is_some()).take(3).enumerate() {
            let (dx, dy, s) = [(-0.95, 0.12, 0.8), (0.95, 0.12, 0.8), (0.0, 0.0, 1.0)][i];
            paint_icon(ui, Rect::from_center_size(c + vec2(dx, dy) * size, vec2(s, s) * size), card, size * 0.22);
        }
    }

    /// The Activities button: the suggestions above it (or close them).
    pub fn toggle_activities(&mut self, anchor: Rect) {
        let Some((guild, _)) = self.activity_call() else { return };
        if self.activities.launcher.take().is_some() {
            return;
        }
        self.fetch_shelf(guild);
        self.activities.launcher = Some((anchor, self.ctx.cumulative_pass_nr()));
    }

    pub fn open_activity_picker(&mut self) {
        let Some((guild, _)) = self.activity_call() else { return };
        self.fetch_shelf(guild);
        self.activities.launcher = None;
        self.activities.picker = Some((String::new(), self.ctx.cumulative_pass_nr()));
    }

    /// Start `app` in the call you're in, or join it where it runs already.
    fn launch_activity(&mut self, app: Id) {
        let (Some((guild, channel)), Some(session)) = (self.activity_call(), self.store.session_id.clone()) else { return };
        self.activities.picker = None;
        self.activities.launcher = None;
        if self.activities.running.as_ref().is_some_and(|r| r.at.app == app && r.at.channel == channel) {
            return;
        }
        self.close_activity();
        self.prefs.recent_activities.retain(|a| *a != app);
        self.prefs.recent_activities.insert(0, app);
        self.prefs.recent_activities.truncate(RECENT);
        self.save_prefs();
        self.activities.launching = Some((channel, app, Instant::now()));
        self.api(LAUNCH, Method::POST, format!("/activities/{channel}/{app}"), Some(json!({ "session_id": session, "guild_id": guild.map(|g| g.to_string()) })));
    }

    /// Leave the activity open here.
    pub fn close_activity(&mut self) {
        self.activities.launching = None;
        self.activities.sign_in = None;
        self.activities.refresh = None;
        let Some(r) = self.activities.running.take() else { return };
        log::info!("activity: closed");
        let session = self.store.session_id.clone();
        self.api(LEAVE, Method::POST, format!("/applications/{}/activities/{}/instances/{}/leave", r.at.app, r.at.location, r.at.id), Some(json!({ "session_id": session })));
    }

    /// `EMBEDDED_ACTIVITY_UPDATE_V2`, and the ones running as you connect.
    pub fn activity_update(&mut self, d: &Value) {
        let Some(at) = Instance::read(d) else { return };
        let key = (at.channel, at.app);
        if at.users.is_empty() {
            self.activities.instances.remove(&key);
        } else {
            self.activities.instances.insert(key, at.clone());
        }
        let me = self.store.me_id();
        let there = me.is_some_and(|m| at.users.contains(&m));
        if let Some(r) = self.activities.running.as_mut().filter(|r| r.at.app == at.app && r.at.channel == at.channel) {
            if there {
                r.at.users = at.users;
                self.activity_event("ACTIVITY_INSTANCE_PARTICIPANTS_UPDATE", self.activity_people());
            } else {
                // (Ended, or left from another of your devices.)
                self.close_activity();
            }
            return;
        }
        if there && self.activities.launching.is_some_and(|(c, a, _)| (c, a) == key) {
            self.activities.launching = None;
            let (app, channel) = (at.app, at.channel);
            self.activities.running = Some(Running { name: self.activity_name(at.app), at, frame: uuid(), view: None, src: None, scopes: HashSet::new(), events: HashSet::new(), speaking: HashSet::new(), place: None });
            self.activity_ticket(TICKET, app, channel);
        }
    }

    fn activity_ticket(&mut self, tag: &str, app: Id, channel: Id) {
        self.api(tag, Method::POST, format!("/applications/{app}/proxy-tickets"), Some(json!({ "use_stateless_ticket": true, "channel_id": channel.to_string() })));
    }

    fn activity_name(&self, app: Id) -> String {
        self.activities.shelf.values().flatten().flat_map(|s| s.iter()).find(|c| c.app == app).map(|c| c.name.clone()).unwrap_or_else(|| crate::i18n::tr("Activity").to_string())
    }

    fn activity_people(&self) -> Value {
        let users = self.activities.running.as_ref().map(|r| r.at.users.as_slice()).unwrap_or_default();
        let me = self.store.me.as_ref();
        json!({ "participants": users.iter().filter_map(|id| me.filter(|m| m.id == *id).or_else(|| self.store.users.get(id))).map(user_json).collect::<Vec<_>>() })
    }

    /// Send the page a message (a frame of the protocol).
    fn activity_send(&self, frame: Value) {
        if let Some(v) = self.activities.running.as_ref().and_then(|r| r.view.as_ref()) {
            v.run(&format!("window.__send&&window.__send({frame})"));
        }
    }

    fn activity_event(&self, name: &str, data: Value) {
        if self.activities.running.as_ref().is_some_and(|r| r.events.contains(name)) {
            self.activity_send(json!({ "cmd": "DISPATCH", "evt": name, "data": data, "nonce": null }));
        }
    }

    fn activity_error(&self, cmd: &str, nonce: &Value, code: u32, message: &str) {
        self.activity_send(json!({ "cmd": cmd, "evt": "ERROR", "data": { "code": code, "message": message }, "nonce": nonce }));
    }

    /// Everything that isn't drawing: answers from Discord, the page's
    /// questions, and where the page is on screen.
    pub fn activities_tick(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if let Some((guild, _)) = self.activity_call() {
            if let Some(answer) = self.api_take(&shelf_tag(guild)) {
                let shelf = answer.map(|v| Arc::new(read_shelf(&v, chrono::Utc::now())));
                match &shelf {
                    Ok(s) => log::info!("activities: {} offered here", s.len()),
                    Err(e) => log::warn!("activities: {e}"),
                }
                self.activities.shelf.insert(guild, shelf);
            }
        }
        if let Some(Err(e)) = self.api_take(LAUNCH) {
            self.activities.launching = None;
            self.toast(crate::i18n::trf("Couldn't start the activity: {e}", &[("e", &e)]), true);
        }
        if self.activities.launching.is_some_and(|(_, _, at)| at.elapsed() > Duration::from_secs(20)) {
            self.activities.launching = None;
            self.toast(crate::i18n::tr("The activity didn't start. Try again.").to_string(), true);
        }
        let _ = self.api_take(LEAVE);
        // Out of the call (or moved to another): out of its activity.
        if self.activities.running.as_ref().is_some_and(|r| self.voice.as_ref().is_none_or(|v| v.channel != r.at.channel)) {
            self.close_activity();
        }
        if self.voice.is_none() {
            self.activities.picker = None;
            self.activities.launcher = None;
        }
        match self.api_take(TICKET) {
            Some(Ok(v)) => {
                if let Some(r) = self.activities.running.as_mut() {
                    r.src = Some(page_address(&r.at, &r.frame, v["ticket"].as_str().unwrap_or_default()));
                }
            }
            Some(Err(e)) => {
                self.toast(crate::i18n::trf("Couldn't start the activity: {e}", &[("e", &e)]), true);
                self.close_activity();
            }
            None => {}
        }
        if let (Some(nonce), Some(answer)) = (self.activities.refresh.clone(), self.api_take(REFRESH)) {
            self.activities.refresh = None;
            match answer {
                Ok(v) => self.activity_send(json!({ "cmd": "REQUEST_PROXY_TICKET_REFRESH", "evt": null, "data": { "ticket": v["ticket"] }, "nonce": nonce })),
                Err(_) => self.activity_error("REQUEST_PROXY_TICKET_REFRESH", &nonce, 1000, "Couldn't refresh the ticket"),
            }
        }
        self.activity_sign_in(ctx);

        let mut messages = Vec::new();
        if let Some(r) = self.activities.running.as_mut() {
            if let Some(v) = r.view.as_mut() {
                for e in v.poll() {
                    match e {
                        crate::embed_view::Event::Message(m) => messages.push(m),
                        crate::embed_view::Event::Open(_) | crate::embed_view::Event::Fullscreen(_) => {}
                    }
                }
            }
        }
        for m in messages {
            self.activity_command(&m);
        }
        self.activity_speaking();
        self.place_activity(ctx, frame);
    }

    /// `SPEAKING_START` / `SPEAKING_STOP`, for a page allowed to hear of them.
    fn activity_speaking(&mut self) {
        let Some(r) = self.activities.running.as_ref().filter(|r| r.events.contains("SPEAKING_START") || r.events.contains("SPEAKING_STOP")) else { return };
        let channel = r.at.channel;
        let now: HashSet<Id> = self.store.voice.get(&channel).into_iter().flatten().copied().filter(|u| self.is_speaking(*u)).collect();
        for (set, other, name) in [(&now, &r.speaking, "SPEAKING_START"), (&r.speaking, &now, "SPEAKING_STOP")] {
            for u in set.difference(other) {
                self.activity_event(name, json!({ "channel_id": channel.to_string(), "user_id": u.to_string() }));
            }
        }
        if let Some(r) = self.activities.running.as_mut() {
            r.speaking = now;
        }
    }

    /// The page over the box the call drew for it, hidden when the call
    /// isn't shown or something is drawn over it.
    fn place_activity(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let me = self.store.me.as_ref().map(user_json);
        let Some(r) = self.activities.running.as_mut() else { return };
        let pass = ctx.cumulative_pass_nr();
        let place: Option<PlayerPlace> = ctx.data(|d| d.get_temp(egui::Id::new("activity_place"))).filter(|p: &PlayerPlace| p.pass == pass);
        if let (None, Some(src), Some(p), Some(user)) = (&r.view, &r.src, place, me) {
            let origin = format!("https://{}.discordsays.com", r.at.app);
            let host = include_str!("activity-host.html").replace("__ORIGIN__", &origin).replace(
                "__CONFIG__",
                // (In a script: no "</script>" may come out of a name.)
                &json!({ "origin": origin, "src": src, "app": r.at.app.to_string(), "frame": r.frame, "user": user }).to_string().replace('<', "\\u003c"),
            );
            match EmbedView::activity(frame, ctx, r.at.channel, host, p.rect, ctx.pixels_per_point()) {
                Ok(v) => {
                    log::info!("activity: page opened");
                    r.view = Some(v);
                }
                Err(e) => {
                    log::warn!("activity: {e}");
                    self.toast(e, true);
                    self.close_activity();
                    return;
                }
            }
        }
        let Some(v) = r.view.as_mut() else { return };
        match place.filter(|p| p.on_top && EmbedView::in_view(p.rect, p.clip)) {
            Some(p) if v.misplaced(p.rect, p.clip, ctx.pixels_per_point(), ctx.zoom_factor(), p.rounding) => {
                r.place = Some((p.rect, p.clip));
                ctx.request_repaint();
            }
            Some(_) => {}
            None => {
                r.place = None;
                v.hide();
            }
        }
    }

    /// Move the page where the last frame drew its box (first thing in a frame).
    pub fn settle_activity(&mut self, ctx: &egui::Context) {
        if let Some(r) = self.activities.running.as_mut() {
            if let (Some((rect, clip)), Some(v)) = (r.place.take(), r.view.as_mut()) {
                v.place(rect, clip, ctx.pixels_per_point(), ctx.zoom_factor(), 8.0);
            }
        }
    }

    /// The activity's box in its call. Its name and "Leave" are over it.
    pub fn activity_stage(&mut self, ui: &mut Ui, t: &Theme, area: Rect) {
        let Some(r) = self.activities.running.as_ref() else { return };
        let head = Rect::from_min_size(area.min, vec2(area.width(), 32.0));
        ui.painter_at(head).text(pos2(head.left() + 4.0, head.center().y - 4.0), Align2::LEFT_CENTER, &r.name, crate::style::medium(14.0), t.header_primary);
        let leave = super::button::Button::critical("Leave Activity").size(super::button::Size::Sm);
        let w = leave.measure(ui);
        let left = leave.show_at(ui, t, Rect::from_min_size(pos2(head.right() - w, head.top() - 4.0), vec2(w, 28.0)), egui::Id::new("activity_leave")).clicked();
        let rect = Rect::from_min_max(pos2(area.left(), head.bottom()), area.max);
        ui.painter().rect_filled(rect, 8.0, Color32::from_rgb(18, 18, 20));
        if ui.ctx().viewport_id() != egui::ViewportId::ROOT {
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, crate::i18n::tr("The activity is in the main window."), FontId::proportional(14.0), t.text_muted);
        } else {
            if r.view.is_none() {
                ui.put(Rect::from_center_size(rect.center(), vec2(32.0, 32.0)), egui::Spinner::new().size(32.0).color(t.text_muted));
            }
            let on_top = [rect.center(), rect.left_top() + vec2(4.0, 4.0), rect.right_top() + vec2(-4.0, 4.0), rect.left_bottom() + vec2(4.0, -4.0), rect.right_bottom() - vec2(4.0, 4.0)]
                .iter()
                .all(|p| ui.ctx().layer_id_at(*p).is_none_or(|l| l == ui.layer_id()));
            let place = PlayerPlace { key: (r.at.app, 0), rect, clip: ui.clip_rect(), on_top: on_top && !self.activity_open(), rounding: 8.0, pass: ui.ctx().cumulative_pass_nr() };
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("activity_place"), place));
        }
        if left {
            self.close_activity();
        }
    }

    /// "Join": an activity others are in, in the call you're in.
    pub fn activity_join_bar(&mut self, ui: &mut Ui, channel: Id, area: Rect) {
        let me = self.store.me_id();
        let Some(at) = self.activities.instances.values().find(|i| i.channel == channel && !me.is_some_and(|m| i.users.contains(&m))) else { return };
        let (app, name) = (at.app, self.activity_name(at.app));
        let label = crate::i18n::trf("Join {name}", &[("name", &name)]);
        let text = ui.painter().layout_no_wrap(label, crate::style::medium(14.0), Color32::WHITE);
        let b = Rect::from_center_size(pos2(area.center().x, area.top() + 24.0), vec2(text.size().x + 56.0, 36.0));
        let r = ui.interact(b, egui::Id::new("activity_join"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        ui.painter().rect_filled(b, 8.0, if r.hovered() { crate::voice_call::VOICE_GREEN.lerp_to_gamma(Color32::BLACK, 0.12) } else { crate::voice_call::VOICE_GREEN });
        ui.painter().text(pos2(b.left() + 22.0, b.center().y), Align2::CENTER_CENTER, icon::APPS, icon_font(18.0), Color32::WHITE);
        ui.painter().galley(pos2(b.left() + 40.0, b.center().y - text.size().y / 2.0), text, Color32::WHITE);
        if r.clicked() {
            self.launch_activity(app);
        }
    }

    // --- what the page asks -------------------------------------------------

    fn activity_command(&mut self, message: &str) {
        let Ok(m) = serde_json::from_str::<Value>(message) else { return };
        let (cmd, args, nonce) = (m["cmd"].as_str().unwrap_or_default(), &m["args"], m["nonce"].clone());
        let Some(r) = self.activities.running.as_mut() else { return };
        let (app, channel, guild) = (r.at.app, r.at.channel, r.at.guild);
        // (From the host page, after Discord checked the page's own token.)
        if cmd == "__SCOPES" {
            r.scopes = args.as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
            return;
        }
        if cmd == "__CLOSE" {
            log::info!("activity: the page closed itself");
            return self.close_activity();
        }
        log::debug!("activity: {cmd}");
        let allowed = |r: &Running, scope: &str| r.scopes.contains(scope);
        let data = match cmd {
            "SUBSCRIBE" | "UNSUBSCRIBE" => {
                let evt = m["evt"].as_str().unwrap_or_default().to_string();
                if evt.starts_with("SPEAKING_") && !allowed(r, "rpc.voice.read") {
                    return self.activity_error(cmd, &nonce, 4006, "Not authenticated or invalid scope");
                }
                if cmd == "SUBSCRIBE" {
                    r.events.insert(evt.clone());
                } else {
                    r.events.remove(&evt);
                }
                self.activity_send(json!({ "cmd": cmd, "evt": null, "data": { "evt": evt }, "nonce": nonce }));
                match evt.as_str() {
                    "CURRENT_USER_UPDATE" => {
                        if let Some(me) = &self.store.me {
                            self.activity_event(&evt, user_json(me));
                        }
                    }
                    "ACTIVITY_LAYOUT_MODE_UPDATE" => self.activity_event(&evt, json!({ "layout_mode": 0 })),
                    "ACTIVITY_INSTANCE_PARTICIPANTS_UPDATE" => self.activity_event(&evt, self.activity_people()),
                    _ => {}
                }
                return;
            }
            "AUTHORIZE" => return self.activity_authorize(app, args, nonce),
            "GET_ACTIVITY_INSTANCE_CONNECTED_PARTICIPANTS" => self.activity_people(),
            "GET_CURRENT_USER" => self.store.me.as_ref().map(user_json).unwrap_or_default(),
            "GET_CONTEXT" => json!({ "surface": { "type": 1, "channel_id": channel.to_string(), "guild_id": guild.map(|g| g.to_string()) }, "launch": {}, "platform": "desktop" }),
            "GET_CHANNEL" => {
                if args["channel_id"] != channel.to_string() || !allowed(r, "guilds") {
                    return self.activity_error(cmd, &nonce, 4006, "Not authenticated or invalid scope");
                }
                let c = self.store.channels.get(&channel);
                json!({ "id": channel.to_string(), "type": c.map_or(2, |c| c.kind), "guild_id": guild.map(|g| g.to_string()), "name": c.and_then(|c| c.name.clone()), "voice_states": [], "messages": [] })
            }
            "GET_GUILD" => {
                let g = guild.filter(|g| args["guild_id"] == g.to_string() && allowed(r, "guilds")).and_then(|g| self.store.guilds.get(&g));
                let Some(g) = g else { return self.activity_error(cmd, &nonce, 4006, "Not authenticated or invalid scope") };
                json!({ "id": g.guild.id.to_string(), "name": g.guild.name, "icon_url": null })
            }
            "GET_CHANNEL_PERMISSIONS" => {
                if !allowed(r, "guilds.members.read") {
                    return self.activity_error(cmd, &nonce, 4006, "Not authenticated or invalid scope");
                }
                let perms = self.store.channels.get(&channel).and_then(|c| self.store.channel_perms(c)).unwrap_or(0);
                json!({ "permissions": perms.to_string() })
            }
            "USER_SETTINGS_GET_LOCALE" => json!({ "locale": crate::i18n::locale() }),
            "ENCOURAGE_HW_ACCELERATION" => json!({ "enabled": true }),
            "GET_PLATFORM_BEHAVIORS" => json!({ "iosKeyboardResizesView": false }),
            "SET_CONFIG" => json!({ "use_interactive_pip": args["use_interactive_pip"].as_bool().unwrap_or(false) }),
            "SET_ORIENTATION_LOCK_STATE" | "CAPTURE_LOG" => json!({}),
            "GET_SKUS_EMBEDDED" => json!({ "skus": [] }),
            "GET_ENTITLEMENTS_EMBEDDED" => json!({ "entitlements": [] }),
            // shortcut: accepted but not shown on your profile, until someone misses it.
            "SET_ACTIVITY" => {
                let mut a = args["activity"].clone();
                if let Some(o) = a.as_object_mut() {
                    o.entry("type").or_insert(json!(0));
                    o.insert("name".into(), json!(r.name));
                    o.insert("application_id".into(), json!(app.to_string()));
                }
                a
            }
            "OPEN_EXTERNAL_LINK" => {
                let url = args["url"].as_str().filter(|u| crate::embed_view::is_web(u)).map(String::from);
                let opened = url.is_some();
                if let Some(url) = url {
                    // (Always asked: the page can send this without a click.)
                    self.ask_before_leaving(url);
                }
                json!({ "opened": opened })
            }
            "OPEN_INVITE_DIALOG" => {
                if guild.is_some() {
                    self.open_invite(channel);
                }
                json!({})
            }
            "REQUEST_PROXY_TICKET_REFRESH" => {
                self.activities.refresh = Some(nonce);
                return self.activity_ticket(REFRESH, app, channel);
            }
            _ => return self.activity_error(cmd, &nonce, 4002, "Invalid command"),
        };
        self.activity_send(json!({ "cmd": cmd, "evt": null, "data": data, "nonce": nonce }));
    }

    /// The page wants to know who you are: allowed before, Discord says so
    /// and it goes through; else you're asked.
    fn activity_authorize(&mut self, app: Id, args: &Value, nonce: Value) {
        if args["client_id"].as_str().is_some_and(|c| c != app.to_string()) || self.activities.sign_in.is_some() {
            return self.activity_error("AUTHORIZE", &nonce, 4007, "Invalid client id");
        }
        let given = if args["scope"].is_null() { &args["scopes"] } else { &args["scope"] };
        let scopes: Vec<String> = match given {
            Value::String(s) => s.split_whitespace().map(String::from).collect(),
            v => v.as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect(),
        };
        let mut q = url::form_urlencoded::Serializer::new(String::new());
        q.append_pair("client_id", &app.to_string()).append_pair("response_type", "code").append_pair("scope", &scopes.join(" "));
        for k in ["state", "code_challenge", "code_challenge_method", "nonce"] {
            if let Some(v) = args[k].as_str() {
                q.append_pair(k, v);
            }
        }
        let query = q.finish();
        self.api(CONSENT, Method::GET, format!("/oauth2/authorize?{query}"), None);
        self.activities.sign_in = Some(SignIn { nonce, query, scopes, ask: false });
    }

    fn activity_sign_in(&mut self, ctx: &egui::Context) {
        let Some(s) = &self.activities.sign_in else { return };
        let mut go = false;
        let mut refuse = false;
        if s.ask {
            let t = self.theme.clone();
            let name = self.activities.running.as_ref().map(|r| r.name.clone()).unwrap_or_default();
            let title = crate::i18n::trf("{name} wants to access your account", &[("name", &name)]);
            let answer = super::button::Alert::new("activity_consent", &title, super::button::Button::primary("Authorize")).subtitle(crate::i18n::tr("This will allow the activity to:")).order(Order::Tooltip).show(ctx, &t, |ui| {
                for scope in &s.scopes {
                    ui.horizontal_top(|ui| {
                        ui.label(RichText::new(icon::CHECK).font(icon_font(14.0)).color(crate::voice_call::VOICE_GREEN));
                        ui.add(egui::Label::new(RichText::new(crate::i18n::tr(scope_label(scope))).size(14.0).color(t.text_normal)).wrap());
                    });
                    ui.add_space(4.0);
                }
            });
            (go, refuse) = (answer.confirm, answer.cancel);
        }
        match self.api_take(CONSENT) {
            Some(Ok(v)) if v["authorized"] == true => go = true,
            Some(Ok(_)) => {
                if let Some(s) = &mut self.activities.sign_in {
                    s.ask = true;
                }
            }
            Some(Err(e)) => {
                log::warn!("activity: sign-in: {e}");
                refuse = true;
            }
            None => {}
        }
        if go {
            if let Some(s) = &mut self.activities.sign_in {
                s.ask = false;
                let path = format!("/oauth2/authorize?{}", s.query);
                self.api(AUTHORIZE, Method::POST, path, Some(json!({ "permissions": "0", "authorize": true })));
            }
        }
        let code = match self.api_take(AUTHORIZE) {
            Some(Ok(v)) => v["location"].as_str().and_then(code_of),
            Some(Err(e)) => {
                log::warn!("activity: sign-in: {e}");
                None
            }
            None if !refuse => return,
            None => None,
        };
        let Some(s) = self.activities.sign_in.take() else { return };
        match code {
            Some(code) => self.activity_send(json!({ "cmd": "AUTHORIZE", "evt": null, "data": { "code": code }, "nonce": s.nonce })),
            None => self.activity_error("AUTHORIZE", &s.nonce, 5000, "OAuth2 Error: access_denied: The resource owner or authorization server denied the request"),
        }
    }

    // --- the launcher and the picker ----------------------------------------

    pub fn activities_ui(&mut self, ctx: &egui::Context) {
        let Some((guild, _)) = self.activity_call() else { return };
        self.activity_launcher_ui(ctx, guild);
        self.activity_picker_ui(ctx, guild);
    }

    /// Discord's "Suggested Activities" over the call's controls: five of
    /// them, and "See All".
    fn activity_launcher_ui(&mut self, ctx: &egui::Context, guild: Option<Id>) {
        let Some((anchor, opened)) = self.activities.launcher else { return };
        let t = self.theme.clone();
        let screen = ctx.screen_rect().shrink(8.0);
        let w = 610.0_f32.min(screen.width());
        let size = vec2(w, 154.0);
        let min = pos2((anchor.center().x - w / 2.0).clamp(screen.left(), (screen.right() - w).max(screen.left())), (anchor.top() - 15.0 - size.y).max(screen.top()));
        let shelf = self.activities.shelf.get(&guild).cloned();
        let (mut launch, mut all) = (None, false);
        let area = egui::Area::new(egui::Id::new("activity_launcher")).order(Order::Foreground).fixed_pos(min).show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(size, Sense::hover());
            ui.painter().rect_filled(r, 12.0, t.bg_floating);
            ui.painter().rect_stroke(r, 12.0, Stroke::new(1.0_f32, t.border_subtle));
            let y = r.top() + 25.0;
            ui.painter().text(pos2(r.left() + 24.0, y), Align2::CENTER_CENTER, icon::APPS, icon_font(22.0), t.header_primary);
            ui.painter().text(pos2(r.left() + 41.0, y), Align2::LEFT_CENTER, crate::i18n::tr("Suggested Activities"), crate::style::medium(14.0), t.header_primary);
            let see = ui.painter().layout_no_wrap(crate::i18n::tr("See All").to_string(), crate::style::medium(14.0), t.header_primary);
            let b = Rect::from_min_max(pos2(r.right() - 38.0 - see.size().x, y - 12.0), pos2(r.right() - 8.0, y + 12.0));
            let br = ui.interact(b, egui::Id::new("activity_see_all"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            super::a11y(&br, egui::WidgetType::Button, crate::i18n::tr("See All"));
            let color = if br.hovered() { t.header_primary } else { t.interactive_normal };
            ui.painter().galley_with_override_text_color(pos2(b.left() + 4.0, y - see.size().y / 2.0), see, color);
            ui.painter().text(pos2(b.right() - 9.0, y), Align2::CENTER_CENTER, icon::CHEVRON, icon_font(11.0), color);
            all = br.clicked();
            let gap = 16.0;
            let cw = (r.width() - 26.0 - 4.0 * gap) / 5.0;
            let tile = |i: usize| Rect::from_min_size(pos2(r.left() + 13.0 + i as f32 * (cw + gap), r.top() + 54.0), vec2(cw, 88.0));
            match &shelf {
                Some(Ok(cards)) => {
                    for (i, c) in cards.iter().take(5).enumerate() {
                        let b = tile(i);
                        let resp = ui.interact(b, egui::Id::new(("activity_suggested", c.app.0)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                        super::a11y(&resp, egui::WidgetType::Button, &c.name);
                        paint_picture(ui, b, c, Rounding::same(8.0));
                        if resp.hovered() {
                            ui.painter().rect_stroke(b.expand(2.0), 10.0, Stroke::new(2.0_f32, t.header_primary));
                        }
                        if resp.on_hover_text(&c.name).clicked() {
                            launch = Some(c.app);
                        }
                    }
                }
                Some(Err(e)) => {
                    let text = crate::i18n::trf("Couldn't load the activities: {e}", &[("e", e)]);
                    let g = ui.painter().layout(text, FontId::proportional(13.0), t.danger, r.width() - 32.0);
                    ui.painter().galley(pos2(r.left() + 16.0, r.top() + 60.0), g, t.danger);
                }
                None => {
                    for i in 0..5 {
                        ui.painter().rect_filled(tile(i), 8.0, overlay(0.06));
                    }
                }
            }
        });
        if all {
            self.open_activity_picker();
        } else if let Some(app) = launch {
            self.launch_activity(app);
        } else if ctx.cumulative_pass_nr() > opened + 1 && (ctx.input(|i| i.key_pressed(egui::Key::Escape)) || super::pressed_outside(ctx, area.response.rect.union(anchor))) {
            self.activities.launcher = None;
        }
    }

    /// Discord's picker: search, the ones you opened last, and all of them,
    /// two by two.
    fn activity_picker_ui(&mut self, ctx: &egui::Context, guild: Option<Id>) {
        let Some((mut query, opened)) = self.activities.picker.take() else { return };
        let t = self.theme.clone();
        crate::style::backdrop(ctx, "activity_picker_dim", Order::Foreground, 150);
        let screen = ctx.screen_rect();
        let size = vec2(500.0_f32.min(screen.width() - 32.0), 680.0_f32.min(screen.height() - 64.0));
        let shelf = self.activities.shelf.get(&guild).cloned();
        let recent = self.prefs.recent_activities.clone();
        let (mut launch, mut retry) = (None, false);
        let area = egui::Area::new(egui::Id::new("activity_picker")).order(Order::Foreground).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(size, Sense::click());
            ui.painter().rect_filled(r, 8.0, t.bg_floating);
            ui.painter().rect_stroke(r, 8.0, Stroke::new(1.0_f32, super::modal_border(&t)));
            let mut field = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(r.min + vec2(16.0, 16.0), vec2(r.width() - 32.0, 40.0))));
            super::expression::search_field(&mut field, &t, &mut query, crate::i18n::tr("Search"), "activities", true);
            let list = Rect::from_min_max(pos2(r.left() + 16.0, r.top() + 64.0), pos2(r.right() - 4.0, r.bottom() - 1.0));
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(list));
            ui.set_clip_rect(list);
            crate::ui::scroll::vertical().id_salt("activity_list").auto_shrink([false, false]).show(&mut ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
                let width = list.width() - 20.0;
                let title = |ui: &mut Ui, text: &str| {
                    let (h, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
                    ui.painter().text(pos2(h.left(), h.bottom() - 9.0), Align2::LEFT_CENTER, crate::i18n::tr(text), crate::style::medium(16.0), t.header_primary);
                };
                let cards = match &shelf {
                    Some(Ok(cards)) => cards,
                    Some(Err(e)) => {
                        ui.add_space(16.0);
                        ui.label(RichText::new(crate::i18n::trf("Couldn't load the activities: {e}", &[("e", e)])).color(t.danger));
                        retry = super::button::Button::secondary("Try Again").show(ui, &t).clicked();
                        return;
                    }
                    None => {
                        super::chat_placeholder::tiles(ui, t.text_normal, vec2(width, 180.0), 12.0, 3, 8.0);
                        return;
                    }
                };
                let q = query.trim().to_lowercase();
                let opened: Vec<&Card> = recent.iter().filter_map(|a| cards.iter().find(|c| c.app == *a)).collect();
                if q.is_empty() && !opened.is_empty() {
                    title(ui, "Recent");
                    let (row, _) = ui.allocate_exact_size(vec2(width, 48.0), Sense::hover());
                    for (i, c) in opened.iter().enumerate() {
                        let b = Rect::from_min_size(row.min + vec2(i as f32 * 58.0, 0.0), vec2(48.0, 48.0));
                        let resp = ui.interact(b, egui::Id::new(("activity_recent", c.app.0)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                        super::a11y(&resp, egui::WidgetType::Button, &c.name);
                        paint_icon(ui, b, c, 12.0);
                        if resp.on_hover_text(&c.name).clicked() {
                            launch = Some(c.app);
                        }
                    }
                    ui.add_space(12.0);
                }
                let found: Vec<&Card> = cards.iter().filter(|c| q.is_empty() || c.name.to_lowercase().contains(&q) || c.description.to_lowercase().contains(&q)).collect();
                title(ui, "Activities");
                if found.is_empty() {
                    ui.label(RichText::new(crate::i18n::tr("No activities found.")).color(t.text_muted));
                }
                let cw = (width - 12.0) / 2.0;
                for pair in found.chunks(2) {
                    let (row, _) = ui.allocate_exact_size(vec2(width, 180.0), Sense::hover());
                    if !ui.is_rect_visible(row) {
                        continue;
                    }
                    for (i, c) in pair.iter().enumerate() {
                        let b = Rect::from_min_size(row.min + vec2(i as f32 * (cw + 12.0), 0.0), vec2(cw, 180.0));
                        if paint_card(ui, &t, b, c) {
                            launch = Some(c.app);
                        }
                    }
                }
                ui.add_space(8.0);
            });
        });
        let close = ctx.cumulative_pass_nr() > opened + 1 && (ctx.input(|i| i.key_pressed(egui::Key::Escape)) || super::pressed_outside(ctx, area.response.rect));
        if !close {
            self.activities.picker = Some((query, opened));
        }
        if retry {
            self.fetch_shelf(guild);
        }
        if let Some(app) = launch {
            self.launch_activity(app);
        }
    }
}

fn paint_picture(ui: &Ui, r: Rect, c: &Card, rounding: Rounding) {
    ui.painter().rect_filled(r, rounding, overlay(0.06));
    if let Some(url) = c.cover.as_ref().or(c.icon.as_ref()) {
        super::paint_cover(ui, r, url, rounding);
    }
}

fn paint_icon(ui: &Ui, r: Rect, c: &Card, rounding: f32) {
    match &c.icon {
        Some(url) => super::paint_small_cover(ui, r, url, Rounding::same(rounding)),
        None => {
            ui.painter().rect_filled(r, rounding, overlay(0.1));
            ui.painter().text(r.center(), Align2::CENTER_CENTER, icon::APPS, icon_font(r.width() * 0.5), Color32::WHITE);
        }
    }
}

/// One activity: its picture and tag, its icon, its name and a line about it.
fn paint_card(ui: &mut Ui, t: &Theme, r: Rect, c: &Card) -> bool {
    let resp = ui.interact(r, egui::Id::new(("activity_card", c.app.0)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    super::a11y(&resp, egui::WidgetType::Button, &c.name);
    ui.painter().rect_filled(r, 12.0, overlay(if resp.hovered() { 0.12 } else { 0.06 }));
    paint_picture(ui, r.with_max_y(r.top() + 126.0), c, Rounding { nw: 12.0, ne: 12.0, sw: 0.0, se: 0.0 });
    if let Some(label) = c.label {
        let g = ui.painter().layout_no_wrap(crate::i18n::tr(label).to_string(), bold_font(11.0), Color32::BLACK);
        let b = Rect::from_min_size(pos2(r.right() - 8.0 - g.size().x - 16.0, r.top() + 8.0), vec2(g.size().x + 16.0, 16.0));
        ui.painter().rect_filled(b, 8.0, Color32::WHITE);
        ui.painter().galley(b.center() - g.size() / 2.0, g, Color32::BLACK);
    }
    paint_icon(ui, Rect::from_min_size(pos2(r.left() + 8.0, r.top() + 134.0), vec2(38.0, 38.0)), c, 8.0);
    let (x, max) = (r.left() + 58.0, r.width() - 66.0);
    for (text, font, y, color) in [(&c.name, crate::style::medium(15.0), 144.0, t.header_primary), (&c.description, FontId::proportional(13.0), 163.0, t.text_muted)] {
        // (Cut before it's measured: some makers write a page of it.)
        let text: String = text.chars().take(120).collect();
        let shown = super::elide_text_emoji(ui, &text, &font, max);
        ui.painter().text(pos2(x, r.top() + y), Align2::LEFT_CENTER, shown, font, color);
    }
    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shelf_keeps_every_activity_once_in_discords_order() {
        let now = chrono::DateTime::parse_from_rfc3339("2026-12-26T00:00:00Z").unwrap().to_utc();
        let v = json!({
            "activities": [
                { "application_id": "2", "client_platform_config": { "web": { "label_type": 1, "label_from": "2026-12-01T00:00:00Z", "label_until": "2027-01-01T00:00:00Z" } } },
                { "application_id": "1", "client_platform_config": { "web": { "label_type": 1, "label_from": "2025-01-01T00:00:00Z", "label_until": "2025-02-01T00:00:00Z" } } },
                { "application_id": "2", "displays_advertisements": true },
                { "application_id": "9" },
                { "application_id": "3", "displays_advertisements": true },
            ],
            "applications": [{ "id": "3", "name": "Ad" }, { "id": "1", "name": "One", "description": "a\n b", "icon": "i", "cover_image": "c" }, { "id": "2", "name": "Two" }],
            "assets": { "2": [{ "id": "7", "name": "other" }, { "id": "8", "name": "embedded_cover" }] },
        });
        let shelf = read_shelf(&v, now);
        assert_eq!(shelf.iter().map(|c| c.app.0).collect::<Vec<_>>(), [2, 1, 3]);
        assert_eq!((shelf[0].label, shelf[1].label, shelf[2].label), (Some("NEW"), None, Some("PROMOTED")));
        assert_eq!(shelf[0].cover.as_deref(), Some("https://cdn.discordapp.com/app-assets/2/8.png?size=512"));
        assert_eq!(shelf[1].cover.as_deref(), Some("https://cdn.discordapp.com/app-icons/1/c.png?size=512"));
        assert_eq!(shelf[1].description, "a b");
        assert!(read_shelf(&Value::Null, now).is_empty());
    }

    #[test]
    fn an_instance_gives_the_page_its_address() {
        let at = Instance::read(&json!({
            "application_id": "5", "composite_instance_id": "i-1-gc-2-3", "launch_id": "1", "guild_id": "2",
            "location": { "id": "gc-2-3", "kind": "gc", "channel_id": "3", "guild_id": "2" }, "participants": [{ "user_id": "4" }],
        }))
        .unwrap();
        assert_eq!((at.app, at.channel, at.guild, at.users.as_slice()), (Id(5), Id(3), Some(Id(2)), &[Id(4)][..]));
        assert_eq!(
            page_address(&at, "f", "a&b"),
            "https://5.discordsays.com/?instance_id=i-1-gc-2-3&location_id=gc-2-3&launch_id=1&discord_proxy_ticket=a%26b&guild_id=2&channel_id=3&frame_id=f&platform=desktop"
        );
        assert!(Instance::read(&json!({ "application_id": "5" })).is_none());
    }

    #[test]
    fn a_sign_in_gives_its_code() {
        assert_eq!(code_of("https://discord.com/?code=ab%2Bc&state=x").as_deref(), Some("ab+c"));
        assert_eq!(code_of("https://discord.com/?error=access_denied"), None);
        let u = uuid();
        assert_eq!((u.len(), &u[14..15]), (36, "4"));
    }
}
