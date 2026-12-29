//! Home → Nitro Home, Shop and Quests, drawn natively from Discord's own
//! endpoints (see `discord::commerce`). Buying and claiming still happen on
//! discord.com (payments and captchas), everything else is in-app.

use super::button::{icon_button, Button, Look, Size};
use super::nitro::{self, Gate};
use crate::app::Velora;
use crate::backend::Command;
use crate::features::StorePage;
use crate::style::{bold_font, icon, icon_font, overlay, Theme};
use discord::commerce::Quest;
use eframe::egui::{
    self, pos2, vec2, Align2, CentralPanel, Color32, FontId, Frame, Margin, Rect, RichText, Sense, Stroke,
    TopBottomPanel, Ui,
};

const NITRO_PINK: Color32 = Color32::from_rgb(0xff, 0x73, 0xfa);

pub(super) fn parse_time(s: &str) -> Option<chrono::DateTime<chrono::Local>> {
    chrono::DateTime::parse_from_rfc3339(s).ok().map(|d| d.with_timezone(&chrono::Local))
}

/// A rounded rect filled with a left → right gradient.
fn hgradient_rrect(painter: &egui::Painter, rect: Rect, r: f32, left: Color32, right: Color32) {
    super::gradient::rounded_rect(painter, rect, super::liquid::corner(r, rect.height()), 90.0, &[(0.0, left), (1.0, right)]);
}

/// Discord's Orbs, afloat (the Orbs Shop's own picture, see-through around them).
const ORBS_ART: &str = "https://cdn.discordapp.com/assets/content/8f774ab3b8482a9fd205e8b7285cc372448c4893d8fe9b50d37ddb70c922240d#fit=1692x510";

/// One Orb: the sharp one of [`ORBS_ART`].
fn paint_orb(ui: &Ui, center: egui::Pos2, r: f32) {
    let uv = Rect::from_min_max(pos2(1058.0 / 1692.0, 153.0 / 510.0), pos2(1284.0 / 1692.0, 379.0 / 510.0));
    egui::Image::new(ORBS_ART).uv(uv).show_loading_spinner(false).paint_at(ui, Rect::from_center_size(center, vec2(2.0 * r, 2.0 * r)));
}

/// The page header: icon, bottom border. (Discord names no page there.) `right` draws on the right.
pub(super) fn page_header(ui: &mut Ui, t: &Theme, id: &str, glyph: &str, add: impl FnOnce(&mut Ui)) {
    TopBottomPanel::top(egui::Id::new(id))
        .exact_height(super::HEADER)
        .frame(Frame::none().fill(t.bg_primary).inner_margin(Margin { left: 16.0, right: 16.0, top: 0.0, bottom: 1.0 }))
        .show_inside(ui, |ui| {
            let full = Rect::from_min_max(ui.max_rect().min - vec2(16.0, 0.0), ui.max_rect().max + vec2(16.0, 1.0));
            ui.painter().hline(full.x_range(), full.bottom() - 0.5, Stroke::new(1.0_f32, t.border_subtle));
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new(glyph).font(icon_font(22.0)).color(t.header_primary));
                add(ui);
            });
        });
}

/// "◎ 320" chip (right-aligned in a header).
fn orbs_chip(ui: &mut Ui, t: &Theme, orbs: Option<u64>) {
    let Some(n) = orbs else { return };
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| super::shop::orbs_pill(ui, t, n));
}

/// The button under a page that would not load, centred like its message.
pub(super) fn try_again(ui: &mut Ui, t: &Theme) -> bool {
    ui.add_space(16.0);
    ui.vertical_centered(|ui| Button::secondary("Try again").size(Size::Sm).show(ui, t).clicked()).inner
}

pub(super) fn loading_or_error<T>(ui: &mut Ui, t: &Theme, state: &Option<Result<T, String>>, what: &str) -> bool {
    match state {
        None => {
            ui.add_space(16.0);
            super::chat_placeholder::text_rows(ui, 1, t.text_normal, 6);
            true
        }
        Some(Err(e)) => {
            ui.add_space(80.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(crate::i18n::trf("Couldn't load {what}.", &[("what", &crate::i18n::tr(what))])).font(bold_font(16.0)).color(t.header_primary));
                ui.add_space(4.0);
                ui.label(RichText::new(e).size(13.0).color(t.text_muted));
            });
            true
        }
        Some(Ok(_)) => false,
    }
}

pub(super) enum StoreAction {
    Open(String),
    Enroll(discord::Id, Option<String>),
    Page(StorePage),
    ClaimedTab(bool),
    Retry(StorePage),
    /// Play a video quest in Velora.
    Watch(discord::Id),
    /// Put a product on your wishlist, or take it off.
    Wish(discord::Id, bool),
    /// Show a product in its dialog.
    Item(discord::Id),
    /// Open a product's "More" menu there.
    More(discord::Id, egui::Pos2),
}

impl Velora {
    pub(super) fn apply_store_action(&mut self, action: Option<StoreAction>) {
        match action {
            Some(StoreAction::Open(url)) => self.ctx.open_url(egui::OpenUrl::new_tab(url)),
            Some(StoreAction::Enroll(quest, sealed)) => self.backend.send(Command::EnrollQuest { quest, sealed }),
            Some(StoreAction::Watch(id)) => self.watch_quest(id),
            Some(StoreAction::Wish(sku, on)) => self.wish(sku, on),
            Some(StoreAction::Item(sku)) => {
                if !self.open_shop_item(sku) {
                    self.ctx.open_url(egui::OpenUrl::new_tab(super::shop::product_url(sku)));
                }
            }
            // (The Shop's own: see `shop_ui`.)
            Some(StoreAction::More(..)) => {}
            Some(StoreAction::Page(p)) => self.open_store_page(p),
            Some(StoreAction::ClaimedTab(on)) => self.quests_claimed_tab = on,
            Some(StoreAction::Retry(StorePage::Nitro)) => self.retry_nitro(),
            Some(StoreAction::Retry(p)) => {
                match p {
                    StorePage::Shop => (self.shop, self.shop_orbs, self.shop_catalog) = (None, None, None),
                    StorePage::Quests => self.quests = None,
                    StorePage::Nitro => {}
                }
                self.open_store_page(p);
            }
            None => {}
        }
    }

    /// Start a video quest: accept it if needed, then play it here.
    fn watch_quest(&mut self, id: discord::Id) {
        let Some(Ok(list)) = &self.quests else { return };
        let Some(q) = list.quests.iter().find(|q| q.id == id) else { return };
        let Some((task, url)) = q.video() else { return };
        let size = task.assets.as_ref().and_then(|a| a.video_low_res.as_ref().or(a.video.as_ref())).map(|v| (v.width, v.height)).unwrap_or((1280, 720));
        let (target, done, enrolled, sealed) = (task.target as f64, q.progress_seconds(), q.enrolled(), q.traffic_metadata_sealed.clone());
        let title = q.config.messages.quest_name.clone();
        if !enrolled {
            self.backend.send(Command::EnrollQuest { quest: id, sealed });
        }
        // Resume where you left off (Discord counts from there).
        let start = if done + 2.0 < target { done } else { 0.0 };
        self.quest_video = Some(crate::quest_video::QuestVideo::start(&self.ctx, id, title, url, target, start, size));
    }

    /// The video quest player: the clip, how much is watched, and the
    /// progress reports to Discord.
    pub fn quest_video_ui(&mut self, ctx: &egui::Context) {
        // Dev aid: VELORA_DEV_VIEW=quest-video plays the first video quest
        // without reporting anything to Discord.
        static DEV_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if self.quest_video.is_none() && crate::diagnostics::dev_var("VELORA_DEV_VIEW").as_deref() == Ok("quest-video") {
            if let Some(Ok(list)) = &self.quests {
                let pick = list.quests.iter().find_map(|q| q.video().map(|(task, url)| (q.id, q.config.messages.quest_name.clone(), url, task.target as f64)));
                if let Some((id, title, url, target)) = pick.filter(|_| !DEV_STARTED.swap(true, std::sync::atomic::Ordering::Relaxed)) {
                    let mut v = crate::quest_video::QuestVideo::start(ctx, id, title, url, target, 0.0, (1280, 720));
                    v.report = false;
                    self.quest_video = Some(v);
                }
            }
        }
        let Some(v) = self.quest_video.as_mut() else { return };
        let t = self.theme.clone();
        let (position, loading, finished, error) = {
            let mut s = v.shared.lock().expect("quest video");
            if let Some(frame) = s.frame.take() {
                match &mut v.texture {
                    Some(tex) => tex.set(frame, egui::TextureOptions::LINEAR),
                    None => v.texture = Some(ctx.load_texture("quest-video", frame, egui::TextureOptions::LINEAR)),
                }
            }
            (s.position, s.loading, s.finished, s.error.clone())
        };
        // Report the watched time every few seconds, and the end.
        let (quest, target) = (v.quest, v.target);
        let mut report = None;
        if v.report && !v.completed && (position - v.reported >= 5.0 || (position >= target && v.reported < target)) {
            let at = position.min(target);
            v.reported = at;
            report = Some(at);
            if at >= target {
                v.completed = true;
            }
        }
        let completed = v.completed;
        let plain = v.plain;
        let title = v.title.clone();
        let (vw, vh) = v.size;
        let texture = v.texture.as_ref().map(|tx| (tx.id(), tx.size_vec2()));

        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let screen = ctx.screen_rect();
        crate::style::backdrop(ctx, "quest_video_bg", egui::Order::Foreground, 200);
        let w = (screen.width() - 120.0).min(960.0);
        let h = w * vh.max(1) as f32 / vw.max(1) as f32;
        let h = h.min(screen.height() - 200.0);
        let w = w.min(h * vw.max(1) as f32 / vh.max(1) as f32);
        let area = egui::Area::new(egui::Id::new("quest_video")).order(egui::Order::Foreground).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            ui.ctx().move_to_top(ui.layer_id());
            Frame::none().fill(t.bg_secondary).rounding(12.0).stroke(Stroke::new(1.0_f32, t.border_subtle)).inner_margin(Margin::same(16.0)).show(ui, |ui| {
                ui.set_width(w);
                ui.horizontal(|ui| {
                    let heading = if plain { title.to_uppercase() } else { crate::i18n::trf("{title} QUEST", &[("title", &title.to_uppercase())]) };
                    ui.label(RichText::new(heading).font(bold_font(13.0)).color(t.accent_text()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, &t, icon::CLOSE, Size::Sm, if plain { "Close" } else { "Close (progress so far is kept)" }).on_hover_text(crate::i18n::tr(if plain { "Close" } else { "Close (progress so far is kept)" })).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            close = true;
                        }
                    });
                });
                ui.add_space(10.0);
                let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
                ui.painter().rect_filled(rect, 8.0, Color32::BLACK);
                match (texture, &error) {
                    (_, Some(e)) => {
                        ui.painter().text(rect.center(), Align2::CENTER_CENTER, e, FontId::proportional(15.0), t.text_muted);
                    }
                    (Some((id, size)), None) => {
                        let scale = (rect.width() / size.x).min(rect.height() / size.y);
                        let img = Rect::from_center_size(rect.center(), size * scale);
                        ui.painter().image(id, img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    (None, None) => {
                        ui.put(Rect::from_center_size(rect.center(), vec2(32.0, 32.0)), egui::Spinner::new().size(32.0));
                        if loading {
                            ui.painter().text(rect.center() + vec2(0.0, 36.0), Align2::CENTER_CENTER, crate::i18n::tr("Loading the video…"), FontId::proportional(14.0), t.text_muted);
                        }
                    }
                }
                ui.add_space(12.0);
                // Watched / needed.
                let frac = (position / target.max(1.0)).clamp(0.0, 1.0) as f32;
                let (bar, _) = ui.allocate_exact_size(vec2(w, 6.0), Sense::hover());
                ui.painter().rect_filled(bar, 3.0, overlay(0.2));
                ui.painter().rect_filled(Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * frac, bar.bottom())), 3.0, t.accent);
                ui.add_space(8.0);
                let mmss = |s: f64| format!("{}:{:02}", s as u64 / 60, s as u64 % 60);
                let line = if plain {
                    crate::i18n::trf("{watched} / {needed}  ·  Picture only, no sound yet", &[("watched", &mmss(position.min(target))), ("needed", &mmss(target))])
                } else if completed {
                    crate::i18n::tr("Quest complete! Claim your reward from the Quests page.").to_string()
                } else if finished {
                    crate::i18n::tr("The video ended before the quest's time; play it again to finish.").to_string()
                } else {
                    crate::i18n::trf("Watched {watched} of {needed}  ·  Picture only, no sound yet", &[("watched", &mmss(position.min(target))), ("needed", &mmss(target))])
                };
                ui.label(RichText::new(line).size(14.0).color(if completed { Color32::from_rgb(0x23, 0xa5, 0x5a) } else { t.text_muted }));
            });
        });
        // Clicking off the player closes it (the progress so far is kept).
        close |= super::pressed_outside(ctx, area.response.rect);

        if let Some(at) = report {
            self.api("qv:progress", reqwest::Method::POST, format!("/quests/{quest}/video-progress"), Some(serde_json::json!({ "timestamp": at })));
            if at >= target {
                self.toast(crate::i18n::tr("Video quest complete! Claim the reward from Quests."), false);
                self.backend.send(Command::FetchQuests);
            }
        }
        if let Some(Err(e)) = self.api_take("qv:progress") {
            self.toast(crate::i18n::trf("Discord didn't count that watch time: {e}", &[("e", &e)]), true);
        }
        if finished && !completed && !plain {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        if close {
            // Count what was watched before leaving.
            if !completed && self.quest_video.as_ref().is_some_and(|v| v.report && position > v.reported + 1.0) {
                self.api("qv:progress", reqwest::Method::POST, format!("/quests/{quest}/video-progress"), Some(serde_json::json!({ "timestamp": position.min(target) })));
            }
            self.quest_video = None;
            if !plain {
                self.backend.send(Command::FetchQuests);
            }
        }
    }

    pub(crate) fn has_nitro(&self) -> bool {
        self.store.me.as_ref().and_then(|u| u.premium_type).is_some_and(|p| p > 0)
            || matches!(&self.nitro, Some(Ok(subs)) if subs.iter().any(|s| s.kind == 1 && s.status == 1))
    }

    // ---- Quests ---------------------------------------------------------------

    pub fn quests_ui(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        let mut action = None;
        let claimed_tab = self.quests_claimed_tab;
        page_header(ui, &t, "quests_header", icon::QUESTS, |ui| {
            ui.add_space(30.0);
            for (label, on) in [("All Quests", false), ("Claimed Quests", true)] {
                let selected = claimed_tab == on;
                let g = ui.painter().layout_no_wrap(crate::i18n::tr(label).into(), crate::style::medium(16.0), Color32::PLACEHOLDER);
                let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 8.0, 48.0), Sense::click());
                let fg = if selected || resp.hovered() { t.header_primary } else { t.interactive_normal };
                ui.painter().galley(pos2(r.left() + 4.0, r.center().y - g.size().y / 2.0), g, fg);
                if selected {
                    ui.painter().rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - 2.0), r.right_bottom()), 1.0, t.header_primary);
                }
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    action = Some(StoreAction::ClaimedTab(on));
                }
                ui.add_space(12.0);
            }
            orbs_chip(ui, &t, self.orbs);
        });

        // Discord's column: at most 1300 px wide, centred, 20 px padding.
        let side = ((ui.available_width() - 1300.0) / 2.0).max(0.0) + 20.0;
        CentralPanel::default().frame(Frame::none().fill(t.bg_primary).inner_margin(Margin::symmetric(side, 0.0))).show_inside(ui, |ui| {
            if loading_or_error(ui, &t, &self.quests, "Quests") {
                if matches!(self.quests, Some(Err(_))) && try_again(ui, &t) {
                    action = Some(StoreAction::Retry(StorePage::Quests));
                }
                return;
            }
            let Some(Ok(list)) = &self.quests else { return };
            let now = chrono::Local::now();
            let mut quests: Vec<&Quest> = list
                .quests
                .iter()
                .filter(|q| {
                    if claimed_tab {
                        q.claimed()
                    } else {
                        !q.claimed() && parse_time(&q.config.expires_at).map_or(true, |e| e > now) && parse_time(&q.config.starts_at).map_or(true, |s| s <= now)
                    }
                })
                .collect();
            // Discord's Sort and Filter, above the tiles.
            let view_id = egui::Id::new("quests_view");
            let (mut sort, mut filter): (usize, usize) = ui.data(|d| d.get_temp(view_id)).unwrap_or_default();
            quests.retain(|q| match filter {
                1 => q.reward().is_some_and(|r| r.kind == 4),
                2 => !q.is_video(),
                3 => q.is_video(),
                _ => true,
            });
            match sort {
                1 => quests.sort_by_key(|q| std::cmp::Reverse(parse_time(&q.config.starts_at))),
                2 => quests.sort_by_key(|q| parse_time(&q.config.expires_at)),
                // Ones you've started first, like Discord's "Suggested".
                _ => quests.sort_by_key(|q| (!(q.enrolled() && !q.completed()), q.completed())),
            }
            crate::ui::scroll::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.add_space(24.0);
                if !claimed_tab {
                    if let Some(a) = orbs_banner(ui, &t) {
                        action = Some(a);
                    }
                    ui.add_space(28.0);
                }
                let title = if claimed_tab { crate::i18n::trf("Claimed Quests – {count}", &[("count", &quests.len())]) } else { crate::i18n::tr("Available Quests").to_string() };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(title).font(bold_font(20.0)).color(t.header_primary));
                    if ui.available_width() < 340.0 {
                        return;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for (id, value, options) in [("quests_filter", &mut filter, &["Filter", "Orbs", "Play a game", "Watch a video"][..]), ("quests_sort", &mut sort, &["Suggested quests", "Most Recent", "Expiring Soon"][..])] {
                            super::select::Select::from_id_salt(id).width(160.0).selected_text(crate::i18n::tr(options[*value])).show_ui(ui, |ui| {
                                for (i, o) in options.iter().enumerate() {
                                    // ("Filter" is the button's name; its row clears it.)
                                    let label = if *o == "Filter" { "All Quests" } else { o };
                                    if super::select::option(ui, i == *value, crate::i18n::tr(label)).clicked() {
                                        *value = i;
                                    }
                                }
                            });
                        }
                    });
                });
                ui.data_mut(|d| d.insert_temp(view_id, (sort, filter)));
                ui.add_space(16.0);
                if quests.is_empty() {
                    ui.add_space(30.0);
                    ui.vertical_centered(|ui| {
                        let msg = if claimed_tab { "Quests you claim will show up here." } else { "No quests right now. Check back soon!" };
                        ui.label(RichText::new(crate::i18n::tr(msg)).size(15.0).color(t.text_muted));
                    });
                    return;
                }
                // Discord's grid: as many 336 px (or wider) tiles as fit, 24 px apart.
                let gap = 24.0;
                let w = ui.available_width();
                let cols = quest_cols(w);
                let tile_w = ((w - gap * (cols as f32 - 1.0)) / cols as f32).floor();
                let nitro = self.has_nitro();
                for row in quests.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for q in row {
                            if let Some(a) = quest_tile(ui, &t, q, tile_w, nitro, now) {
                                action = Some(a);
                            }
                        }
                    });
                    ui.add_space(gap);
                }
                ui.add_space(16.0);
            });
        });
        self.apply_store_action(action);
    }

    // ---- Nitro Home -------------------------------------------------------------

    /// Home → Nitro Home, decided as Discord decides it (`ui::nitro`):
    /// Streamer Mode or paused purchases get their panel; Nitro subscribers
    /// get their home (`ui::nitro_subscriber`); everyone else gets the
    /// marketing page once what it's drawn from is in.
    pub fn nitro_ui(&mut self, ui: &mut Ui) {
        match (self.nitro_gate(true), self.has_tier2()) {
            (Gate::Ready, false) => self.nitro_marketing_ui(ui),
            (gate @ (Gate::StreamerMode | Gate::Paused), _) => self.nitro_gate_ui(ui, &gate),
            // (Its own wait: your profile and the Nitro program's rewards.)
            (_, true) => {
                if !self.nitro_subscriber_ui(ui) {
                    self.nitro_gate_ui(ui, &Gate::Loading);
                }
            }
            (gate, false) => self.nitro_gate_ui(ui, &gate),
        }
    }

    /// The NITRO bar over what stands before the page.
    fn nitro_gate_ui(&mut self, ui: &mut Ui, gate: &Gate) {
        let t = self.theme.clone();
        let page = ui.max_rect();
        ui.painter().rect_filled(page, 0.0, t.bg_primary);
        let action = nitro_bar(ui, &t);
        let rest = Rect::from_min_max(pos2(page.left(), page.top() + 48.0), page.max);
        if let Some(a) = nitro::gate_panel(ui, &t, rest, gate) {
            self.apply_gate_act(a);
        }
        self.apply_store_action(action);
    }
}

/// The 48 px bar: Discord's NITRO wordmark, and Gift Nitro.
fn nitro_bar(ui: &mut Ui, t: &Theme) -> Option<StoreAction> {
    let page = ui.max_rect();
    let (bar, _) = ui.allocate_exact_size(vec2(page.width(), 48.0), Sense::hover());
    ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, Stroke::new(1.0_f32, t.border_subtle));
    ui.painter().text(pos2(bar.left() + 28.0, bar.center().y), Align2::CENTER_CENTER, icon::NITRO, icon_font(20.0), t.header_primary);
    ui.painter().text(pos2(bar.left() + 44.0, bar.center().y), Align2::LEFT_CENTER, "NITRO", display_black(16.0), t.header_primary);
    let words = ui.painter().layout_no_wrap(crate::i18n::tr("Gift Nitro").to_owned(), crate::style::medium(14.0), t.header_primary).size().x;
    let gift_w = (words + 44.0).max(120.0);
    let gift = Rect::from_min_size(pos2(bar.right() - 16.0 - gift_w, bar.center().y - 16.0), vec2(gift_w, 32.0));
    let clicked = gift_button(ui, t, gift, "nitro_gift_top").on_hover_text(crate::i18n::tr("Opens on discord.com")).clicked();
    clicked.then(|| StoreAction::Open("https://discord.com/nitro".into()))
}

/// Discord's display face for Nitro's headings: display face Black Italic.
fn display_black(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name(crate::style::DISPLAY_BLACK_ITALIC.into()))
}

/// Gift Nitro's button: the gift and the words.
fn gift_button(ui: &mut Ui, t: &Theme, r: Rect, id: &str) -> egui::Response {
    let resp = ui.interact(r, egui::Id::new(id), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().rect_filled(r, 8.0, if resp.hovered() { overlay(0.18) } else { overlay(0.12) });
    let g = ui.painter().layout_no_wrap(crate::i18n::tr("Gift Nitro").to_string(), crate::style::medium(14.0), t.header_primary);
    let x = r.center().x - (g.size().x + 20.0) / 2.0;
    ui.painter().text(pos2(x + 7.0, r.center().y), Align2::CENTER_CENTER, icon::GIFT, icon_font(14.0), t.header_primary);
    ui.painter().galley(pos2(x + 20.0, r.center().y - g.size().y / 2.0), g, t.header_primary);
    resp
}

/// The "Introducing Discord Orbs" banner at the top of Quests.
fn orbs_banner(ui: &mut Ui, t: &Theme) -> Option<StoreAction> {
    use super::button::{Button, Look};
    let mut action = None;
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, (w * 0.4).clamp(300.0, 500.0)), Sense::hover());
    hgradient_rrect(ui.painter(), rect, 12.0, Color32::from_rgb(0x0b, 0x0c, 0x1e), Color32::from_rgb(0x2a, 0x1f, 0x6e));
    super::paint_cover_at(ui, rect, ORBS_ART, egui::Rounding::same(12.0), vec2(1.0, 0.5));
    // From the bottom up: the terms, the way to the shop, what Orbs are.
    let (x, room) = (rect.left() + 32.0, w - 64.0);
    let mut y = rect.bottom() - 32.0;
    let mut button = |ui: &mut Ui, look, label, id: &str| {
        let b = Button::new(look, label);
        let r = Rect::from_min_size(pos2(x, y - 40.0), vec2(b.measure(ui).min(room), 40.0));
        y = r.top() - 8.0;
        b.show_at(ui, t, r, egui::Id::new(id)).clicked()
    };
    if button(ui, Look::OverlaySecondary, "Discord Orbs Terms", "orbs_terms") {
        action = Some(StoreAction::Open("https://discord.com/terms/paid-services-terms".into()));
    }
    if button(ui, Look::OverlayPrimary, "Explore Orbs Shop", "orbs_shop") {
        super::shop::show_orbs(ui);
        action = Some(StoreAction::Page(StorePage::Shop));
    }
    let body = ui.painter().layout(crate::i18n::tr("Reward Your Play. Earn through Quests. Spend in the Shop.").to_owned(), FontId::proportional(16.0), Color32::WHITE, room);
    y -= 16.0 + body.size().y;
    ui.painter().galley(pos2(x, y), body, Color32::WHITE);
    let mut job = egui::text::LayoutJob::default();
    let font = bold_font(40.0);
    job.append(&crate::i18n::tr("Introducing Discord Orbs").to_uppercase(), 0.0, egui::TextFormat { line_height: Some(44.0), ..egui::TextFormat::simple(font, Color32::WHITE) });
    job.wrap.max_width = room.min(440.0);
    let title = ui.fonts(|f| f.layout_job(job));
    ui.painter().galley(pos2(x, y - 12.0 - title.size().y), title, Color32::WHITE);
    action
}

/// `text` on two lines at most, ending in "…" when it's longer.
fn two_lines(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width);
    job.wrap.max_rows = 2;
    ui.fonts(|f| f.layout_job(job))
}

/// One quest tile: hero art, what to do, the reward and the buttons.
fn quest_tile(ui: &mut Ui, t: &Theme, q: &Quest, w: f32, nitro: bool, now: chrono::DateTime<chrono::Local>) -> Option<StoreAction> {
    let mut action = None;
    // Discord's card: 316 px tall, corners of 10.
    let h = 316.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return None;
    }
    let p = ui.painter();
    p.rect(rect, 10.0, t.bg_secondary, Stroke::new(1.0_f32, overlay(0.12)));
    // Hero.
    let hero = Rect::from_min_size(rect.min, vec2(w, 140.0));
    let top_round = egui::Rounding { nw: 10.0, ne: 10.0, sw: 0.0, se: 0.0 };
    if let Some(url) = q.hero_url() {
        super::paint_cover(ui, hero, &super::fitted(ui, &url, hero.size()), top_round);
    } else {
        ui.painter().rect_filled(hero, top_round, t.bg_tertiary);
    }
    // Darken the bottom for the logo and text.
    let mut mesh = egui::Mesh::default();
    let fade = Rect::from_min_max(pos2(hero.left(), hero.top() + 50.0), hero.max);
    for (pt, c) in [(fade.left_top(), Color32::TRANSPARENT), (fade.right_top(), Color32::TRANSPARENT), (fade.right_bottom(), Color32::from_black_alpha(200)), (fade.left_bottom(), Color32::from_black_alpha(200))] {
        mesh.colored_vertex(pt, c);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
    if let Some(logo) = q.logo_url() {
        let lr = Rect::from_min_size(pos2(hero.left() + 14.0, hero.bottom() - 70.0), vec2(w * 0.4, 44.0));
        egui::Image::new(super::fitted(ui, &logo, lr.size())).maintain_aspect_ratio(true).fit_to_exact_size(lr.size()).paint_at(ui, lr);
    }
    let small = FontId::proportional(12.0);
    let publisher = &q.config.messages.game_publisher;
    // When it ends, on the right; the publisher's name is cut before it.
    let mut ends_at = hero.right() - 12.0;
    if let Some(end) = parse_time(&q.config.expires_at) {
        let left = end - now;
        let text = if left.num_hours() < 48 && left.num_hours() >= 0 { crate::i18n::trf("Ends in {hours}h", &[("hours", &left.num_hours().max(1))]) } else { crate::i18n::trf("Ends {date}", &[("date", &crate::dates::format(&end, crate::dates::Format::DayMonth))]) };
        ends_at = ui.painter().text(pos2(hero.right() - 12.0, hero.bottom() - 14.0), Align2::RIGHT_CENTER, text, FontId::proportional(14.0), crate::style::rgba(255, 255, 255, 204)).left() - 8.0;
    }
    if !publisher.is_empty() {
        // Discord's "Promoted by ✓ publisher": its green verified mark between.
        let ink = crate::style::rgba(255, 255, 255, 204);
        let at = pos2(hero.left() + 12.0, hero.bottom() - 14.0);
        let lead = ui.painter().text(at, Align2::LEFT_CENTER, crate::i18n::tr("Promoted by"), FontId::proportional(14.0), ink);
        let check = pos2(lead.right() + 11.0, at.y);
        ui.painter().circle_filled(check, 8.0, Color32::from_rgb(0x23, 0xa5, 0x5a));
        ui.painter().text(check, Align2::CENTER_CENTER, icon::CHECK, icon_font(9.0), Color32::WHITE);
        let name = super::media_viewer::elided(ui, publisher, crate::style::medium(14.0), ink, (ends_at - check.x - 11.0).max(0.0));
        ui.painter().galley(pos2(check.x + 11.0, at.y - name.size().y / 2.0), name, ink);
    }

    // Body: the reward's picture, and beside it the quest, what it gives and how.
    let x = rect.left() + 16.0;
    let y = hero.bottom() + 18.0;
    // Reward thumbnail.
    let thumb = Rect::from_min_size(pos2(x, y), vec2(80.0, 80.0));
    ui.painter().rect_filled(thumb, 8.0, t.bg_tertiary);
    let reward = q.reward();
    match reward {
        Some(r) if r.kind == 4 => paint_orb(ui, thumb.center(), 32.0),
        Some(r) => {
            let art = r.asset.as_deref().filter(|a| !a.ends_with(".mp4") && *a != "PLACEHOLDER").map(discord::commerce::quest_asset);
            let video = r.asset.as_deref().filter(|a| a.ends_with(".mp4")).map(discord::commerce::quest_asset);
            let tile = q.config.assets.game_tile_dark.as_deref().filter(|a| *a != "PLACEHOLDER").map(discord::commerce::quest_asset);
            let frame = video.and_then(|v| crate::video::current_frame(ui.ctx(), &v, resp.hovered()));
            if let Some(src) = frame.or(art).or(tile) {
                egui::Image::new(src).rounding(8.0).paint_at(ui, thumb);
            }
        }
        None => {}
    }
    let tx = thumb.right() + 12.0;
    let text_w = rect.right() - 16.0 - tx;
    let name = crate::i18n::trf("{name} QUEST", &[("name", &q.config.messages.quest_name.trim().to_uppercase())]);
    let name_line = super::media_viewer::elided(ui, &name, bold_font(12.0), t.accent_text(), text_w);
    ui.painter().galley(pos2(tx, y + 8.0 - name_line.size().y / 2.0), name_line, t.accent_text());
    let y = y + 18.0;
    // Orbs: Nitro members get the boosted amount (Discord's "x1.2").
    let boosted = reward.filter(|r| r.kind == 4 && nitro).and_then(|r| r.premium_orb_quantity.filter(|p| Some(*p) != r.orb_quantity));
    let reward_name = match reward {
        Some(r) if r.kind == 4 => boosted.or(r.orb_quantity).map_or_else(|| r.messages.name.clone(), |n| crate::i18n::trf("{n} Orbs", &[("n", &n)])),
        Some(r) => r.messages.name.clone(),
        None => String::new(),
    };
    let claim = crate::i18n::trf("Claim {reward}", &[("reward", &reward_name)]);
    let title = two_lines(ui, &claim, bold_font(16.0), t.header_primary, text_w);
    let title_h = title.size().y.min(42.0);
    let title_w = title.size().x;
    ui.painter().with_clip_rect(Rect::from_min_size(pos2(tx, y), vec2(text_w, 42.0))).galley(pos2(tx, y), title.clone(), t.header_primary);
    // Without Nitro: what it would unlock ("Unlock 1.2x").
    let premium = reward.filter(|r| r.kind == 4).and_then(|r| r.premium_orb_quantity.filter(|p| Some(*p) != r.orb_quantity));
    if let (Some(b), Some(base)) = (premium, reward.and_then(|r| r.orb_quantity).filter(|b| *b > 0)) {
        let times = format!("{:.1}", b as f64 / base as f64);
        let times = if crate::i18n::locale() == "fr" { times.replace('.', ",") } else { times };
        let chip = if nitro { format!("x{times}") } else { crate::i18n::trf("Unlock {n}x", &[("n", &times)]) };
        let g = ui.painter().layout_no_wrap(chip, bold_font(11.0), NITRO_PINK);
        let cr = Rect::from_min_size(pos2(tx + title_w + 6.0, y + 2.0), g.size() + vec2(10.0, 4.0));
        if cr.right() < rect.right() - 16.0 {
            ui.painter().rect_filled(cr, 4.0, NITRO_PINK.gamma_multiply(0.18));
            ui.painter().galley(cr.min + vec2(5.0, 2.0), g, NITRO_PINK);
        }
    }
    let reward_text = match (reward, boosted) {
        (Some(r), Some(n)) if r.kind == 4 => crate::i18n::trf("{n} Orbs", &[("n", &n)]),
        (Some(r), _) => r.messages.name_with_article.clone(),
        _ => String::new(),
    };
    let how = quest_text(q, &reward_text);
    let desc = two_lines(ui, &how, FontId::proportional(13.0), t.text_muted, text_w);
    // Words that didn't fit show in full on hover.
    let cut = title.elided || desc.elided;
    ui.painter().galley(pos2(tx, y + title_h + 4.0), desc, t.text_muted);
    if cut {
        let words = Rect::from_min_size(pos2(tx, y - 18.0), vec2(text_w, 18.0 + title_h + 40.0));
        ui.interact(words, egui::Id::new(("quest_words", q.id.0)), Sense::hover()).on_hover_text(format!("{name}\n{claim}\n{how}"));
    }

    // Progress (accepted quests).
    let by = rect.bottom() - 12.0 - 40.0;
    if q.enrolled() && !q.claimed() {
        let frac = if q.completed() { 1.0 } else { q.progress() };
        let track = Rect::from_min_max(pos2(x, by - 20.0), pos2(rect.right() - 16.0, by - 14.0));
        ui.painter().rect_filled(track, 3.0, overlay(0.2));
        ui.painter().rect_filled(Rect::from_min_max(track.min, pos2(track.left() + track.width() * frac, track.bottom())), 3.0, t.accent);
        let label = if q.completed() { crate::i18n::tr("Completed!").to_string() } else { crate::i18n::trf("{percent}% complete", &[("percent", &(frac * 100.0).round())]) };
        ui.painter().text(pos2(x, by - 30.0), Align2::LEFT_CENTER, label, bold_font(12.0), t.header_primary);
    }
    if q.mobile_only() && !q.enrolled() {
        ui.painter().text(pos2(rect.right() - 16.0, by - 14.0), Align2::RIGHT_CENTER, crate::i18n::tr("Complete on mobile"), small, t.text_muted);
    }

    // Buttons.
    let quest_page = format!("https://discord.com/quests/{}", q.id);
    let cta_label = q.config.cta_config.as_ref().and_then(|c| c.button_label.clone()).unwrap_or_else(|| if q.is_video() { "Learn More".into() } else { "Play Now".into() });
    let cta_link = q.config.cta_config.as_ref().and_then(|c| c.link.clone()).or_else(|| q.config.application.link.clone()).unwrap_or_else(|| quest_page.clone());
    // Video quests play right here (accepting them first if needed).
    let watchable = q.video().is_some();
    let (label, look) = if q.claimed() {
        ("Claimed", Look::Secondary)
    } else if q.completed() {
        ("Claim Reward", Look::Primary)
    } else if watchable {
        ("Watch Video", Look::Primary)
    } else if q.enrolled() {
        ("Quest Accepted", Look::Secondary)
    } else {
        ("Accept Quest", Look::Primary)
    };
    // Halves, unless one side's words need more and the other can spare it.
    let room = w - 24.0 - 8.0;
    let (cta_w, main_w) = (Button::secondary(&cta_label).measure(ui), Button::new(look, label).measure(ui));
    let left_w = if cta_w > room / 2.0 { cta_w.min(room - main_w).max(room / 2.0) } else { (room - main_w).clamp(cta_w, room / 2.0) };
    let left = Rect::from_min_size(pos2(rect.left() + 12.0, by), vec2(left_w, 40.0));
    let right = Rect::from_min_size(pos2(left.right() + 8.0, by), vec2(room - left_w, 40.0));
    if Button::secondary(&cta_label).show_at(ui, t, left, egui::Id::new(("quest_cta", q.id.0))).on_hover_text(crate::i18n::tr("Opens in your browser")).clicked() {
        action = Some(StoreAction::Open(cta_link));
    }
    let b = Button::new(look, label).show_at(ui, t, right, egui::Id::new(("quest_main", q.id.0)));
    let b = match label {
        "Claim Reward" => b.on_hover_text(crate::i18n::tr("Claiming opens on discord.com")),
        "Watch Video" if !q.enrolled() => b.on_hover_text(crate::i18n::tr("Accepts the quest and plays the video here")),
        "Quest Accepted" => b.on_hover_text(crate::i18n::tr("Progress counts while you play with Discord's desktop app running")),
        _ => b,
    };
    if b.clicked() {
        action = match label {
            "Accept Quest" => Some(StoreAction::Enroll(q.id, q.traffic_metadata_sealed.clone())),
            "Watch Video" => Some(StoreAction::Watch(q.id)),
            "Claim Reward" => Some(StoreAction::Open(quest_page)),
            _ => None,
        };
    }
    action
}

/// "Play Call of Duty for 15 minutes and win A 15m 2XP Token."
fn quest_text(q: &Quest, reward: &str) -> String {
    let game = &q.config.messages.game_title;
    let minutes = |t: &discord::commerce::QuestTask| t.target.div_ceil(60).max(1);
    match q.task() {
        Some(t) if t.kind.starts_with("WATCH_VIDEO") => crate::i18n::trf("Watch the video to win {reward}!", &[("reward", &reward)]),
        Some(t) if t.kind.starts_with("PLAY") => crate::i18n::trf("Play {game} for {minutes} minutes and win {reward}.", &[("game", game), ("minutes", &minutes(t)), ("reward", &reward)]),
        Some(t) if t.kind.starts_with("STREAM") => crate::i18n::trf("Stream {game} to a friend for {minutes} minutes and win {reward}.", &[("game", game), ("minutes", &minutes(t)), ("reward", &reward)]),
        _ => crate::i18n::trf("Complete the quest in {game} and win {reward}.", &[("game", game), ("reward", &reward)]),
    }
}

/// Quest tiles per row: Discord's `repeat(auto-fill, minmax(336px, 1fr))`
/// with 24 px gaps.
fn quest_cols(w: f32) -> usize {
    (((w + 24.0) / (336.0 + 24.0)).floor() as usize).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quests_lay_out_as_discords() {
        // Discord's quest grid: three tiles in its 1260 px column, two from 696 px.
        assert_eq!((quest_cols(1260.0), quest_cols(696.0), quest_cols(695.0), quest_cols(300.0)), (3, 2, 1, 1));
    }
}
