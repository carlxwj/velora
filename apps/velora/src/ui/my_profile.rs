//! Your own full profile, which Discord opens as an editor: the tiles that
//! change its looks on the left (« folds them), the card edited where it's
//! drawn, and Board / Activity / Wishlist on the right. The editing itself is
//! Settings → Profiles' (`profile_editor`).
//!
//! What it sends is what Discord web's code sends (read 2026-12-26): widgets
//! whole to `PUT /users/@me/widgets`, wishlist items to
//! `/users/@me/wishlist/items` and `/users/@me/wishlists/{id}/items/{sku}`.
//! Anything Discord wants a captcha for is left to discord.com.

use super::*;
use crate::features::StorePage;
use crate::style::{medium, Theme};
use crate::ui::profile_editor::{pick_picture, Picture, Tile};
use crate::ui::shop::Shopper;
use discord::commerce::ShopProduct;
use reqwest::Method;
use serde_json::{json, Value};

/// Your profile as Discord sent it: widgets Velora doesn't draw are in it
/// too, and go back with the others when one changes.
const RAW: &str = "mp:profile";
const WIDGETS: &str = "mp:widgets";
const WISHLIST: &str = "mp:wishlist";
const WISH_EDIT: &str = "mp:wish-edit";
const AVATARS: &str = "mp:avatars";
const SUGGESTED: &str = "mp:suggested";
const FEATURED: &str = "mp:featured";
pub(in crate::ui) const TAB_WISHLIST: u8 = 5;

/// The game widgets: their type, title and how many games each takes.
const GAME_WIDGETS: [(&str, &str, usize); 4] = [("favorite_games", "Favorite Game", 1), ("played_games", "Games I Like", 20), ("current_games", "Games in Rotation", 5), ("want_to_play_games", "Want to Play", 20)];

/// A window over the profile editor.
pub enum Dialog {
    /// "Select an Image", for the avatar.
    Picture,
    /// The avatar's decoration; the one worn before, for Cancel.
    Decoration(Option<crate::ui::profile_editor::Cosmetic>),
    /// A game to add to the widget of this type.
    Game { kind: &'static str, search: String },
}

/// `widgets` with `game` added to the one of type `kind` (made if there's
/// none). None when it's there already or the widget is full.
fn with_game(widgets: &[Value], kind: &str, game: &str) -> Option<Vec<Value>> {
    let most = GAME_WIDGETS.iter().find(|(k, ..)| *k == kind)?.2;
    let mut list = widgets.to_vec();
    let entry = json!({ "game_id": game });
    let Some(w) = list.iter_mut().find(|w| w["data"]["type"] == kind) else {
        list.push(json!({ "data": { "type": kind, "games": [entry] } }));
        return Some(list);
    };
    let games = w["data"]["games"].as_array_mut()?;
    if games.iter().any(|g| g["game_id"].as_str() == Some(game)) {
        return None;
    }
    // (A new favourite takes the old one's place.)
    if most == 1 {
        games.clear();
    }
    if games.len() >= most {
        return None;
    }
    games.push(entry);
    Some(list)
}

/// The widgets as Discord web sends them back. None when there's one whose
/// form Velora doesn't know: sending the rest without it would erase it.
fn submission(widgets: &[Value]) -> Option<Vec<Value>> {
    let keep = |from: &Value, keys: &[&str]| -> Value { keys.iter().filter(|k| !from[**k].is_null()).map(|k| (k.to_string(), from[*k].clone())).collect::<serde_json::Map<_, _>>().into() };
    widgets
        .iter()
        .map(|w| {
            let kind = w["data"]["type"].as_str()?;
            let data = if kind == "application" {
                keep(&w["data"], &["type", "application_id"])
            } else if GAME_WIDGETS.iter().any(|(k, ..)| *k == kind) {
                let games: Vec<Value> = w["data"]["games"].as_array()?.iter().map(|g| keep(g, &["game_id", "comment", "tags"])).collect();
                json!({ "type": kind, "games": games })
            } else {
                return None;
            };
            let mut out = keep(w, &["id"]);
            out["data"] = data;
            Some(out)
        })
        .collect()
}

/// A wishlist item as the shop's product card draws it.
fn wished_product(item: &Value, shop: &[&ShopProduct]) -> Option<ShopProduct> {
    let sku = Id::from_value(&item["sku_id"])?;
    if let Some(p) = shop.iter().flat_map(|p| std::iter::once(*p).chain(&p.variants)).find(|p| p.sku_id == sku) {
        return Some(p.clone());
    }
    let items = match &item["bundle_items"] {
        Value::Array(list) => json!(list),
        _ if item["collectibles_item"].is_object() => json!([item["collectibles_item"]]),
        _ => json!([]),
    };
    serde_json::from_value(json!({ "sku_id": item["sku_id"], "name": item["sku_name"].as_str().unwrap_or_default(), "type": items[0]["type"].as_u64().unwrap_or(0), "items": items })).ok()
}

/// A tab's section title.
fn title(ui: &mut Ui, t: &Theme, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, text, medium(14.0), t.header_primary);
    ui.add_space(8.0);
}

/// A 28 px round button over a card's top right corner.
pub(in crate::ui) fn corner_button(ui: &mut Ui, t: &Theme, card: Rect, id: egui::Id, glyph: &str, tip: &str) -> bool {
    let r = Rect::from_min_size(pos2(card.right() - 36.0, card.top() + 8.0), vec2(28.0, 28.0));
    let resp = ui.interact(r, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    // (Dark under it: Liquid Glass surfaces let the picture show through.)
    ui.painter().rect_filled(r, 8.0, Color32::from_black_alpha(140));
    ui.painter().rect_filled(r, 8.0, if resp.hovered() { t.bg_hover } else { t.surface_high });
    ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, icon_font(12.0), t.header_primary);
    super::super::a11y(&resp, egui::WidgetType::Button, tip);
    resp.on_hover_text(tip).clicked()
}

impl Velora {
    /// Leave your profile's window for another page.
    fn leave_my_profile(&mut self) {
        self.full_profile = None;
        self.settings_open = false;
        self.profile_editor.closed();
    }

    pub(super) fn my_profile_ui(&mut self, ctx: &egui::Context, me: Id) {
        let Some(fp) = &self.full_profile else { return };
        let (mut tab, opened) = (fp.tab, fp.opened_frame);
        self.api_get_once(&format!("outbox:{me}"), format!("/content-inventory/users/{me}/outbox"));
        self.api_get_once(RAW, format!("/users/{me}/profile"));
        self.my_profile_answers(me);
        let t = self.theme.clone();
        let screen = ctx.screen_rect();
        let busy = self.profile_editor.popup_open()
            || self.tag_picker.is_some()
            || self.emoji_picker.is_some()
            || self.captcha.is_some()
            || self.viewer.is_some()
            || self.profile_more.is_some()
            || ctx.memory(|m| m.any_popup_open())
            || ctx.data(|d| d.get_temp::<RecentMenu>(egui::Id::new("recent_activity_menu")).is_some());
        let mut close = ctx.input(|i| i.key_pressed(Key::Escape));
        close |= crate::style::backdrop(ctx, "full_profile_bg", Order::Foreground, 184).clicked() && ctx.cumulative_pass_nr() > opened + 1;
        // (Taking the whole of a small window, as other profiles do.)
        let (narrow, short) = (screen.width() < 929.0, screen.height() < 785.0);
        let size = vec2(if narrow { screen.width() } else { 1244.0_f32.min(screen.width() - 96.0) }, if short { screen.height() } else { 800.0_f32.min(screen.height() - 96.0) });
        let modal = Rect::from_center_size(screen.center(), size);
        let corner = if narrow || short { 0.0 } else { 16.0 };
        let bar = if short { crate::ui::TITLE_BAR } else { 0.0 };
        let pad = if narrow { 24.0 } else { 40.0 };
        const SIDE: f32 = 232.0;
        let room = modal.width() - 2.0 * pad;
        let fold_id = egui::Id::new("my_profile_folded");
        // Without the room for three columns, the tiles start folded.
        let mut folded = ctx.data(|d| d.get_temp::<bool>(fold_id)).unwrap_or(room < 960.0);
        let card_w = (room * 0.36).clamp(300.0, 400.0);
        let mut leave = false;
        egui::Area::new(egui::Id::new("full_profile")).order(Order::Foreground).fixed_pos(modal.min).show(ctx, |ui| {
            if ui.ctx().cumulative_pass_nr() <= opened + 1 {
                ui.ctx().move_to_top(ui.layer_id());
            }
            above_backdrop(ui);
            ui.expand_to_include_rect(modal);
            motion::tag(ui, Motion::Modal, 0);
            ui.painter().add(egui::Shape::Rect(POPOUT_SHADOW.as_shape(modal, Rounding::same(corner))));
            ui.painter().rect(modal, corner, t.bg_primary, Stroke::new(1.0_f32, crate::ui::modal_border(&t)));
            let x = Rect::from_min_size(pos2(modal.right() - 40.0, modal.top() + 8.0 + bar), vec2(32.0, 32.0));
            close |= card_button(ui, x, egui::Id::new("full_profile_close"), Some(icon::CLOSE), "Close", false).clicked();

            let inner = Rect::from_min_max(modal.min + vec2(pad, pad + bar), pos2(modal.right() - pad, modal.bottom()));
            let (key, mut shown) = match self.profile_shown(me) {
                Ok(shown) => shown,
                Err(error) => {
                    let mut wait = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                    match error {
                        Some(e) => drop(wait.label(RichText::new(e).size(14.0).color(t.text_muted))),
                        None => crate::ui::chat_placeholder::text_rows(&mut wait, 2, t.text_normal, 5),
                    }
                    return;
                }
            };
            let column = |x: f32, w: f32| Rect::from_min_max(pos2(x, inner.top()), pos2(x + w, inner.bottom()));
            let mut x = inner.left();
            let mut switched = false;
            if folded {
                let r = Rect::from_min_size(pos2(modal.left() + 8.0, modal.top() + 8.0 + bar), vec2(32.0, 32.0));
                if card_button(ui, r, egui::Id::new("my_profile_unfold"), Some(icon::CHEVRON_SMALL_RIGHT), "Show editing options", false).clicked() {
                    folded = false;
                }
            } else {
                let mut side = ui.new_child(egui::UiBuilder::new().max_rect(column(x, SIDE)).layout(egui::Layout::top_down(egui::Align::Min)));
                side.set_clip_rect(modal.shrink(1.0));
                crate::ui::scroll::vertical().id_salt("my_profile_tiles").auto_shrink([false, false]).show(&mut side, |ui| {
                    ui.set_width(SIDE - 8.0);
                    switched = self.profile_tiles(ui, &t, &shown, Some(&mut folded));
                    ui.add_space(24.0);
                });
                x += SIDE + 24.0;
            }
            // (Not once the dropdown has moved on to another profile.)
            if !switched {
                let mut middle = ui.new_child(egui::UiBuilder::new().max_rect(column(x, card_w)).layout(egui::Layout::top_down(egui::Align::Min)));
                middle.set_clip_rect(modal.shrink(1.0));
                crate::ui::scroll::vertical().id_salt("my_profile_card").auto_shrink([false, false]).show(&mut middle, |ui| {
                    leave = self.profile_editor_card(ui, card_w, &mut shown);
                    ui.add_space(24.0);
                });
            }
            self.profile_kept(key, shown);
            x += card_w + 32.0;
            let right = Rect::from_min_max(pos2(x, inner.top() + 20.0), pos2(inner.right(), inner.bottom() - 16.0));
            // (Beside the open tiles a narrow window has no room for the tabs.)
            if right.width() >= 220.0 {
                self.my_profile_tabs(ui, &t, right, me, &mut tab);
            }
            if self.profile_editor.unsaved() {
                let w = 720.0_f32.min(modal.width() - 60.0);
                let at = Rect::from_center_size(modal.center(), vec2(w, modal.height()));
                let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(at));
                bar.set_clip_rect(modal);
                self.profile_save_bar(&mut bar, &t, key);
            }
        });
        ctx.data_mut(|d| d.insert_temp(fold_id, folded));
        self.profile_picker_ui(ctx, &t);
        if let Some(fp) = self.full_profile.as_mut() {
            fp.tab = tab;
        }
        if leave {
            // (What was typed is still there when the profile is opened again.)
            self.full_profile = None;
            self.profile_editor.closed();
        } else if close && !busy {
            if self.profile_editor.unsaved() {
                crate::ui::server_settings::nag_save_bar(ctx);
            } else {
                self.full_profile = None;
                self.profile_editor.closed();
                self.api_results.remove(RAW);
                self.api_results.remove(WISHLIST);
            }
        }
    }

    /// The answers to what the window's tabs sent.
    fn my_profile_answers(&mut self, me: Id) {
        match self.api_take(WIDGETS) {
            Some(Ok(v)) => {
                if let Some(Ok(raw)) = self.api_results.get_mut(RAW) {
                    raw["widgets"] = v["widgets"].clone();
                }
                let widgets: Vec<_> = v["widgets"].as_array().into_iter().flatten().filter_map(|w| serde_json::from_value(w.clone()).ok()).collect();
                if let Some(Ok(p)) = self.profiles.get_mut(&(me, None)) {
                    p.widgets = widgets;
                }
            }
            Some(Err(e)) => self.left_to_discord(&e, "Couldn't change your widgets: {error}", "change your widgets"),
            None => {}
        }
        match self.api_take(WISH_EDIT) {
            // (Both changes answer with the whole list.)
            Some(Ok(v)) => {
                if self.api_results.get(WISHLIST).is_none() {
                    // The first item made the list: the profile says which it is.
                    self.api_results.remove(RAW);
                }
                self.api_results.insert(WISHLIST.into(), Ok(v));
            }
            Some(Err(e)) => self.left_to_discord(&e, "Couldn't change your wishlist: {error}", "change your wishlist"),
            None => {}
        }
    }

    /// A refused change: said as it is, or when Discord wants a captcha,
    /// opened on discord.com (solved from here, one got the account signed
    /// out everywhere on 2026-12-26).
    pub(in crate::ui) fn left_to_discord(&mut self, error: &str, failed: &str, what: &str) {
        if crate::captcha_view::Challenge::from_error(error).is_some() {
            self.ctx.open_url(egui::OpenUrl::new_tab("https://discord.com/channels/@me"));
            self.toast(crate::i18n::trf("Opened discord.com: {what} there.", &[("what", &crate::i18n::tr(what))]), false);
        } else {
            self.toast(crate::i18n::trf(failed, &[("error", &error)]), true);
        }
    }

    fn save_widgets(&mut self, widgets: &[Value]) {
        if self.api_busy(WIDGETS) {
            return;
        }
        match submission(widgets) {
            Some(list) => self.api(WIDGETS, Method::PUT, "/users/@me/widgets", Some(json!({ "widgets": list }))),
            None => {
                self.ctx.open_url(egui::OpenUrl::new_tab("https://discord.com/channels/@me"));
                self.toast(crate::i18n::trf("Opened discord.com: {what} there.", &[("what", &crate::i18n::tr("change your widgets"))]), false);
            }
        }
    }

    fn my_profile_tabs(&mut self, ui: &mut Ui, t: &Theme, right: Rect, me: Id, tab: &mut u8) {
        if !matches!(*tab, TAB_BOARD | TAB_ACTIVITY | TAB_WISHLIST) {
            *tab = TAB_BOARD;
        }
        let mut rui = ui.new_child(egui::UiBuilder::new().max_rect(right).layout(egui::Layout::top_down(egui::Align::Min)));
        let labels = [(TAB_BOARD, "Board"), (TAB_ACTIVITY, "Activity"), (TAB_WISHLIST, "Wishlist")].map(|(k, l)| (k, crate::i18n::tr(l).to_string()));
        profile_tab_row(&mut rui, t, &labels, tab);
        let y = rui.cursor().top();
        rui.painter().hline(right.x_range(), y - 0.5, Stroke::new(1.0_f32, t.border_subtle));
        rui.add_space(18.0 - rui.spacing().item_spacing.y);
        let shown = *tab;
        crate::ui::scroll::vertical().id_salt(("my_profile_right", shown)).auto_shrink([false, false]).show(&mut rui, |ui| {
            ui.set_width(right.width() - 8.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            match shown {
                TAB_BOARD => self.my_board(ui, t),
                TAB_WISHLIST => self.my_wishlist(ui, t),
                _ => self.my_activity(ui, t, me),
            }
            ui.add_space(16.0);
        });
    }

    fn my_activity(&mut self, ui: &mut Ui, t: &Theme, me: Id) {
        let acts: Vec<discord::model::Activity> = self.store.activities_of(me).iter().filter(|a| a.kind != 4).cloned().collect();
        if !acts.is_empty() {
            title(ui, t, crate::i18n::tr("Current activity"));
            for a in &acts {
                self.activity_card(ui, a, me, false);
                ui.add_space(12.0);
            }
        }
        let recent = match self.api_results.get(&format!("outbox:{me}")) {
            Some(Ok(v)) => v["entries"].as_array().cloned().unwrap_or_default(),
            _ => Vec::new(),
        };
        if !recent.is_empty() {
            self.recent_activity_ui(ui, t, &recent, true);
            return;
        }
        title(ui, t, crate::i18n::tr("Recent activity"));
        ui.label(RichText::new(crate::i18n::tr("You'll see your activity from the last 30 days here.")).size(14.0).color(t.text_muted));
        if ui.link(RichText::new(crate::i18n::tr("Learn More")).size(14.0).color(t.text_link)).clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab("https://support.discord.com/hc/articles/7931156448919"));
        }
    }

    fn my_board(&mut self, ui: &mut Ui, t: &Theme) {
        self.api_get_once(FEATURED, "/widget-configs/featured");
        let widgets = match self.api_results.get(RAW) {
            Some(Ok(v)) => v["widgets"].as_array().cloned().unwrap_or_default(),
            Some(Err(e)) => {
                ui.label(RichText::new(e.as_str()).size(14.0).color(t.text_muted));
                return;
            }
            None => {
                crate::ui::chat_placeholder::tiles(ui, t.text_normal, vec2(ui.available_width(), 72.0), 12.0, 3, 8.0);
                return;
            }
        };
        let app_of = |v: &Value| Id::from_value(&v["application_id"]);
        let mut save: Option<Vec<Value>> = None;
        let mut add: Option<&'static str> = None;
        for (i, w) in widgets.iter().enumerate() {
            let top = ui.cursor().min;
            let kind = w["data"]["type"].as_str().unwrap_or_default();
            let known = GAME_WIDGETS.iter().find(|(k, ..)| *k == kind);
            if known.is_some() {
                let widgets = serde_json::from_value(w.clone()).into_iter().collect();
                self.board_ui(ui, t, &discord::model::UserProfile { widgets, ..Default::default() });
            } else {
                // A game's own widget: its name (what it says is Discord's to draw).
                let app = app_of(&w["data"]);
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
                ui.painter().rect_filled(r, 16.0, overlay(0.16));
                let name = app.and_then(|a| self.app_tile(ui, t, Rect::from_min_size(r.min + vec2(12.0, 12.0), vec2(40.0, 40.0)), a));
                ui.painter().text(pos2(r.left() + 64.0, r.center().y), Align2::LEFT_CENTER, name.unwrap_or_else(|| crate::i18n::tr("Widget").to_string()), medium(14.0), t.text_normal);
                ui.add_space(12.0);
            }
            let card = Rect::from_min_max(top, pos2(ui.max_rect().right(), ui.cursor().top()));
            if corner_button(ui, t, card, egui::Id::new(("widget_remove", i)), icon::CLOSE, crate::i18n::tr("Remove Widget")) {
                let mut rest = widgets.clone();
                rest.remove(i);
                save = Some(rest);
            }
            if let Some((kind, _, _)) = known {
                let beside = card.translate(vec2(-34.0, 0.0));
                if corner_button(ui, t, beside, egui::Id::new(("widget_add", i)), icon::ADD, crate::i18n::tr("Add a Game")) {
                    add = Some(kind);
                }
            }
        }

        title(ui, t, crate::i18n::tr("Personalize your profile with widgets"));
        let mut tiles: Vec<(String, Option<Id>, Option<&'static str>)> =
            GAME_WIDGETS.iter().filter(|(k, ..)| !widgets.iter().any(|w| w["data"]["type"] == *k)).map(|(k, name, _)| (crate::i18n::tr(name).to_string(), None, Some(*k))).collect();
        if let Some(Ok(v)) = self.api_results.get(FEATURED) {
            let mine: Vec<Id> = widgets.iter().filter_map(|w| app_of(&w["data"])).collect();
            let featured = v["applications"].as_array().into_iter().flatten().filter_map(|a| Some((a["name"].as_str()?.to_string(), Some(Id::from_value(&a["id"])?), None)));
            tiles.extend(featured.filter(|(_, id, _)| !id.is_some_and(|id| mine.contains(&id))).take(2));
        }
        let w = ((ui.available_width() - 12.0) / 2.0).floor();
        let mut browse = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
            for (name, app, kind) in &tiles {
                let (r, resp) = ui.allocate_exact_size(vec2(w - 0.01, 96.0), Sense::click());
                crate::ui::a11y(&resp, egui::WidgetType::Button, name);
                ui.painter().rect(r, 12.0, overlay(if resp.hovered() { 0.16 } else { 0.08 }), Stroke::new(1.0_f32, t.border_subtle));
                let art = Rect::from_min_size(r.min + vec2(12.0, 12.0), vec2(36.0, 36.0));
                match app {
                    Some(app) => drop(self.app_tile(ui, t, art, *app)),
                    None => {
                        ui.painter().rect_filled(art, 8.0, overlay(0.16));
                        crate::ui::paint_icon(ui.painter(), art.shrink(8.0), icon::GAME_CONTROLLER, t.header_primary);
                    }
                }
                ui.painter().text(pos2(r.right() - 20.0, r.top() + 22.0), Align2::CENTER_CENTER, icon::ADD, icon_font(12.0), t.interactive_normal);
                let name = crate::ui::elide_text_emoji(ui, name, &medium(14.0), r.width() - 24.0);
                ui.painter().text(pos2(r.left() + 12.0, r.bottom() - 20.0), Align2::LEFT_CENTER, name, medium(14.0), t.header_primary);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    match kind {
                        Some(kind) => add = Some(kind),
                        // (A game's own widget is linked to your account there.)
                        None => browse = true,
                    }
                }
            }
        });
        ui.add_space(16.0);
        browse |= ui.vertical_centered(|ui| crate::ui::settings::secondary_button(ui, t, "Browse all widgets").clicked()).inner;
        if browse {
            self.open_discord(ui, "choose your widgets");
        }
        if let Some(kind) = add {
            self.profile_editor.dialog = Some(Dialog::Game { kind, search: String::new() });
        }
        if let Some(list) = save {
            self.save_widgets(&list);
        }
    }

    /// A game's icon in `r`; returns its name once known.
    fn app_tile(&self, ui: &Ui, t: &Theme, r: Rect, app: Id) -> Option<String> {
        let known = self.apps.get(&app);
        match known.and_then(|info| crate::ui::game_picture(ui, info, r.width())) {
            Some(u) => crate::ui::paint_small_cover(ui, r, &u, Rounding::same(8.0)),
            None => {
                ui.painter().rect_filled(r, 8.0, overlay(0.16));
                crate::ui::paint_icon(ui.painter(), r.shrink(r.width() * 0.22), icon::GAME_CONTROLLER, t.interactive_normal);
            }
        }
        if known.is_none() {
            self.apps_wanted.borrow_mut().insert(app);
        }
        known.map(|a| a.name.clone())
    }

    /// Your wishlist's id: the key of the profile's settings for it.
    fn wishlist_id(&self) -> Option<String> {
        match self.api_results.get(RAW) {
            Some(Ok(v)) => v["wishlist_settings"].as_object().and_then(|o| o.keys().next().cloned()),
            _ => None,
        }
    }

    /// Put a product on your wishlist, or take it off.
    pub(in crate::ui) fn wish(&mut self, sku: Id, on: bool) {
        if self.api_busy(WISH_EDIT) {
            return;
        }
        if on {
            self.api(WISH_EDIT, Method::POST, "/users/@me/wishlist/items", Some(json!({ "sku_id": sku.to_string() })));
        } else if let Some(id) = self.wishlist_id() {
            self.api(WISH_EDIT, Method::DELETE, format!("/users/@me/wishlists/{id}/items/{sku}"), None);
        }
    }

    /// What's on your wishlist, for the Shop's hearts (`None` until known).
    pub(in crate::ui) fn wished(&mut self) -> Option<std::collections::HashSet<Id>> {
        let me = self.store.me_id()?;
        self.api_get_once(RAW, format!("/users/{me}/profile"));
        self.my_profile_answers(me);
        if !matches!(self.api_results.get(RAW), Some(Ok(_))) {
            return None;
        }
        let Some(id) = self.wishlist_id() else { return Some(Default::default()) };
        self.api_get_once(WISHLIST, format!("/wishlists/{id}"));
        match self.api_results.get(WISHLIST) {
            Some(Ok(v)) => Some(v["wishlist_items"].as_array().into_iter().flatten().filter_map(|i| Id::from_value(&i["sku_id"])).collect()),
            _ => None,
        }
    }

    fn my_wishlist(&mut self, ui: &mut Ui, t: &Theme) {
        // (Its id is the key of the profile's settings for it.)
        let id = match self.api_results.get(RAW) {
            Some(Ok(v)) => v["wishlist_settings"].as_object().and_then(|o| o.keys().next().cloned()),
            Some(Err(e)) => {
                ui.label(RichText::new(e.as_str()).size(14.0).color(t.text_muted));
                return;
            }
            None => {
                crate::ui::chat_placeholder::tiles(ui, t.text_normal, vec2(ui.available_width(), 72.0), 12.0, 3, 8.0);
                return;
            }
        };
        if let Some(id) = &id {
            self.api_get_once(WISHLIST, format!("/wishlists/{id}"));
        }
        let asked = egui::Id::new("my_profile_shop_asked");
        if self.shop.is_none() && !ui.data(|d| d.get_temp::<bool>(asked).unwrap_or(false)) {
            ui.data_mut(|d| d.insert_temp(asked, true));
            self.fetch_shop();
        }
        let Some(me) = self.store.me.clone() else { return };
        let nitro = self.has_nitro();
        let shop: Vec<&ShopProduct> = match [&self.shop_catalog, &self.shop].into_iter().flatten().find_map(|s| s.as_ref().ok()) {
            Some(s) => s.categories.iter().flat_map(|c| &c.products).collect(),
            _ => Vec::new(),
        };
        let items = match self.api_results.get(WISHLIST) {
            Some(Ok(v)) => v["wishlist_items"].as_array().cloned().unwrap_or_default(),
            Some(Err(e)) => {
                ui.label(RichText::new(e.as_str()).size(14.0).color(t.text_muted));
                Vec::new()
            }
            None => Vec::new(),
        };
        let mine: Vec<ShopProduct> = items.iter().filter_map(|i| wished_product(i, &shop)).collect();
        // shortcut: the shop's first products stand in for Discord's own picks, use theirs once their address is known.
        let ideas: Vec<ShopProduct> = shop.iter().filter(|p| !mine.iter().any(|m| m.sku_id == p.sku_id)).take(6).map(|p| (*p).clone()).collect();

        let (mut open_shop, mut remove, mut wish, mut action) = (false, None, None, None);
        let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
        let count = if items.len() == 1 { crate::i18n::tr("1 item").to_string() } else { crate::i18n::trf("{n} items", &[("n", &items.len())]) };
        ui.painter().text(head.left_center(), Align2::LEFT_CENTER, count, medium(14.0), t.header_primary);
        let mut end = ui.new_child(egui::UiBuilder::new().max_rect(head).layout(egui::Layout::right_to_left(egui::Align::Center)));
        open_shop |= crate::ui::settings::primary_button(&mut end, t, "Add Item").clicked();
        ui.add_space(12.0);
        let w = ((ui.available_width() - 12.0) / 2.0).floor() - 0.01;
        let mut grid = |ui: &mut Ui, list: &[ShopProduct], mine: bool| {
            // (Row by row: a card is a scope of its own, which doesn't wrap.)
            for row in list.chunks(2) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for p in row {
                        let at = ui.scope(|ui| crate::ui::shop::product_card(ui, t, p, w, &Shopper { me: &me, nitro, orbs: None }));
                        let id = egui::Id::new(("wish", mine, p.sku_id));
                        let (glyph, tip) = if mine { (icon::CLOSE, "Remove from Wishlist") } else { (icon::ADD, "Add to Wishlist") };
                        if corner_button(ui, t, at.response.rect, id, glyph, crate::i18n::tr(tip)) {
                            *(if mine { &mut remove } else { &mut wish }) = Some(p.sku_id);
                        } else if at.inner.is_some() {
                            action = at.inner;
                        }
                    }
                });
                ui.add_space(12.0);
            }
        };
        if mine.is_empty() {
            ui.label(RichText::new(crate::i18n::tr("Your wishlist is empty.")).size(14.0).color(t.text_muted));
        } else {
            grid(ui, &mine, true);
        }
        if !ideas.is_empty() {
            ui.add_space(24.0);
            title(ui, t, crate::i18n::tr("Suggested items for you"));
            grid(ui, &ideas, false);
        }
        self.apply_store_action(action);
        if !self.api_busy(WISH_EDIT) {
            if let Some(sku) = remove {
                self.wish(sku, false);
            } else if let Some(sku) = wish {
                self.wish(sku, true);
            }
        }
        if open_shop {
            self.leave_my_profile();
            self.open_store_page(StorePage::Shop);
        }
    }

    /// The window open over the editor, if any.
    pub(in crate::ui) fn profile_dialog_ui(&mut self, ctx: &egui::Context, t: &Theme) {
        let Some(mut dialog) = self.profile_editor.dialog.take() else { return };
        let mut done = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        let mut kept = false;
        let width = if matches!(dialog, Dialog::Decoration(_)) { 600.0 } else { 480.0 };
        let outside = crate::ui::guild_pages::modal_frame_on(ctx, t, "profile_dialog", Order::Tooltip, width, |ui| {
            Frame::none().inner_margin(Margin::same(24.0)).show(ui, |ui| {
                ui.set_width(width - 48.0);
                let name = match &dialog {
                    Dialog::Picture => "Select an Image",
                    Dialog::Decoration(_) => "Change Decoration",
                    Dialog::Game { .. } => "Add a Game",
                };
                let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
                ui.painter().text(head.left_center(), Align2::LEFT_CENTER, crate::i18n::tr(name), bold_font(20.0), t.header_primary);
                done |= crate::ui::guild_pages::close_button(ui, t, head.right_center() - vec2(14.0, 0.0), "profile_dialog");
                ui.add_space(16.0);
                match &mut dialog {
                    Dialog::Picture => kept = self.picture_dialog(ui, t),
                    Dialog::Decoration(_) => {
                        let (cancel, apply) = self.decoration_dialog(ui, t);
                        done |= cancel;
                        kept = apply;
                    }
                    Dialog::Game { kind, search } => kept = self.game_dialog(ui, t, kind, search),
                }
            });
        });
        done |= outside;
        if done && !kept {
            if let Dialog::Decoration(before) = &dialog {
                self.profile_editor.draft.decoration = before.clone();
            }
        }
        if !done && !kept {
            self.profile_editor.dialog = Some(dialog);
        }
    }

    /// Upload, GIF, your recent avatars. True once one is chosen.
    fn picture_dialog(&mut self, ui: &mut Ui, t: &Theme) -> bool {
        self.api_get_once(AVATARS, "/users/@me/avatars");
        let nitro = self.full_nitro();
        let mut chosen = None;
        let mut done = false;
        let half = vec2((ui.available_width() - 12.0) / 2.0, 120.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for (gif, label) in [(false, "Upload Image"), (true, "Choose GIF")] {
                let (r, resp) = ui.allocate_exact_size(half, Sense::click());
                crate::ui::a11y(&resp, egui::WidgetType::Button, crate::i18n::tr(label));
                ui.painter().rect_filled(r, 8.0, overlay(if resp.hovered() { 0.16 } else { 0.08 }));
                ui.painter().circle_filled(r.center() - vec2(0.0, 14.0), 26.0, t.accent);
                ui.painter().text(r.center() - vec2(0.0, 14.0), Align2::CENTER_CENTER, if gif { icon::GIF } else { icon::ADD }, icon_font(20.0), Color32::WHITE);
                ui.painter().text(pos2(r.center().x, r.bottom() - 18.0), Align2::CENTER_CENTER, crate::i18n::tr(label), medium(14.0), t.header_primary);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    if gif && !nitro {
                        self.toast(crate::i18n::tr("You need Nitro to change this."), true);
                    } else {
                        chosen = pick_picture(ui.ctx());
                    }
                }
            }
        });
        let recent: Vec<(String, String)> = match self.api_results.get(AVATARS) {
            Some(Ok(v)) => v["avatars"].as_array().or_else(|| v.as_array()).into_iter().flatten().filter_map(|a| Some((a["id"].as_str()?.to_string(), a["storage_hash"].as_str()?.to_string()))).take(6).collect(),
            _ => Vec::new(),
        };
        if let (Some(me), false) = (self.store.me_id(), recent.is_empty()) {
            ui.add_space(20.0);
            title(ui, t, crate::i18n::tr("Recent Avatars"));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                for (id, hash) in &recent {
                    let (r, resp) = ui.allocate_exact_size(vec2(60.0, 60.0), Sense::click());
                    let uri = format!("https://cdn.discordapp.com/avatars/{me}/archived/{id}/{hash}.png?size=160");
                    paint_avatar(ui, r, Some(uri.clone()), "");
                    if resp.hovered() {
                        ui.painter().circle_stroke(r.center(), 32.0, Stroke::new(2.0_f32, t.accent));
                    }
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        chosen = Some(Picture::recent(id, uri, hash.starts_with("a_")));
                    }
                }
            });
        }
        if !nitro {
            ui.add_space(20.0);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
            ui.painter().rect_filled(r, 8.0, overlay(0.08));
            ui.painter().text(r.left_center() + vec2(16.0, 0.0), Align2::LEFT_CENTER, crate::i18n::tr("Animate your avatar with Nitro"), FontId::proportional(14.0), t.text_normal);
            let mut end = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(vec2(12.0, 0.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
            if crate::ui::settings::primary_button(&mut end, t, "Get Nitro").clicked() {
                self.leave_my_profile();
                self.open_store_page(StorePage::Nitro);
                done = true;
            }
        }
        if let Some(p) = chosen {
            self.draft_avatar(p);
            done = true;
        }
        done
    }

    /// Your decorations beside your avatar wearing the one picked, which the
    /// draft follows. Returns (Cancel, Apply) clicks.
    fn decoration_dialog(&mut self, ui: &mut Ui, t: &Theme) -> (bool, bool) {
        let mut out = (false, false);
        self.load_owned();
        let mut shop = false;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            ui.vertical(|ui| {
                ui.set_width(328.0);
                title(ui, t, crate::i18n::tr("Your Decorations"));
                self.cosmetic_menu(ui, t, Tile::Decoration);
                ui.add_space(12.0);
                shop = crate::ui::settings::secondary_button(ui, t, "Check out the Shop").clicked();
            });
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 220.0), Sense::hover());
            ui.painter().rect_filled(r, 8.0, overlay(0.08));
            if let Some((avatar, decoration)) = self.profile_editor.pictured() {
                let av = Rect::from_center_size(r.center(), vec2(128.0, 128.0));
                paint_avatar(ui, av, Some(crate::ui::anim(avatar)), "");
                if let Some(uri) = decoration {
                    egui::Image::new(uri).paint_at(ui, av.expand(av.width() * 0.1));
                }
            }
        });
        ui.add_space(16.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            out.1 = crate::ui::settings::primary_button(ui, t, "Apply").clicked();
            out.0 = crate::ui::settings::secondary_button(ui, t, "Cancel").clicked();
        });
        if shop {
            self.leave_my_profile();
            self.open_store_page(StorePage::Shop);
            out.0 = true;
        }
        out
    }

    /// Search Discord's games (its suggestions until you type). True once
    /// one is added.
    fn game_dialog(&mut self, ui: &mut Ui, t: &Theme, kind: &str, search: &mut String) -> bool {
        self.api_get_once(SUGGESTED, "/users/@me/widgets/suggested-games");
        let edit = ui.add(TextEdit::singleline(search).desired_width(ui.available_width()).margin(Margin::symmetric(12.0, 10.0)).hint_text(crate::i18n::tr("Search for a game")));
        if ui.memory(|m| m.focused().is_none()) {
            edit.request_focus();
        }
        ui.add_space(12.0);
        // (Asked once you've stopped typing for a moment.)
        let typed = search.trim().to_lowercase();
        let now = ui.input(|i| i.time);
        let since_id = egui::Id::new("game_dialog_typed");
        if edit.changed() {
            ui.data_mut(|d| d.insert_temp(since_id, now));
        }
        let tag = format!("mp:games:{typed}");
        if !typed.is_empty() {
            if now - ui.data(|d| d.get_temp::<f64>(since_id)).unwrap_or(0.0) > 0.3 {
                self.api_get_once(&tag, format!("/games/autocomplete?q={}&filter_group=default", discord::http::url_encode(&typed)));
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(320));
            }
        }
        let found: Vec<(Id, Option<String>)> = if typed.is_empty() {
            let v = self.api_results.get(SUGGESTED).and_then(|r| r.as_ref().ok());
            let key = if kind == "want_to_play_games" { "suggested_wishlist_games" } else { "suggested_games" };
            v.and_then(|v| v[key].as_array()).into_iter().flatten().filter_map(Id::from_value).map(|id| (id, None)).collect()
        } else {
            let v = self.api_results.get(&tag).and_then(|r| r.as_ref().ok());
            v.and_then(Value::as_array).into_iter().flatten().filter_map(|g| Some((Id::from_value(&g["id"])?, g["name"].as_str().map(str::to_string)))).collect()
        };
        let mut picked = None;
        crate::ui::scroll::vertical().id_salt("game_dialog_list").max_height(320.0).min_scrolled_height(320.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if found.is_empty() {
                let text = if typed.is_empty() || self.api_busy(&tag) { "Type a game's name." } else { "No games found." };
                ui.label(RichText::new(crate::i18n::tr(text)).size(14.0).color(t.text_muted));
            }
            for (id, name) in found.iter().take(25) {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, 8.0, overlay(0.12));
                }
                let known = self.app_tile(ui, t, Rect::from_min_size(r.min + vec2(8.0, 6.0), vec2(36.0, 36.0)), *id);
                let name = name.clone().or(known).unwrap_or_default();
                crate::ui::a11y(&resp, egui::WidgetType::Button, &name);
                ui.painter_at(r).text(pos2(r.left() + 56.0, r.center().y), Align2::LEFT_CENTER, name, medium(16.0), t.header_primary);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    picked = Some(*id);
                }
            }
        });
        let Some(game) = picked else { return false };
        let widgets = match self.api_results.get(RAW) {
            Some(Ok(v)) => v["widgets"].as_array().cloned().unwrap_or_default(),
            _ => return true,
        };
        match with_game(&widgets, kind, &game.to_string()) {
            Some(list) => self.save_widgets(&list),
            None => self.toast(crate::i18n::tr("That game is already there, or the widget is full."), true),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_joins_its_widget_and_the_others_stay() {
        let app = json!({ "id": "9", "updated_at": "x", "data": { "type": "application", "application_id": "77" } });
        let liked = json!({ "id": "3", "data": { "type": "played_games", "games": [{ "game_id": "1", "comment": "hi", "tags": ["lfg"], "extra": 1 }] } });
        let list = with_game(&[app, liked], "played_games", "2").unwrap();
        assert_eq!(
            submission(&list).unwrap(),
            vec![
                json!({ "id": "9", "data": { "type": "application", "application_id": "77" } }),
                json!({ "id": "3", "data": { "type": "played_games", "games": [{ "game_id": "1", "comment": "hi", "tags": ["lfg"] }, { "game_id": "2" }] } }),
            ]
        );
        assert!(with_game(&list, "played_games", "2").is_none(), "there already");
        // A favourite takes the other's place; a new widget has no id yet.
        let one = with_game(&[], "favorite_games", "1").unwrap();
        assert_eq!(submission(&with_game(&one, "favorite_games", "2").unwrap()).unwrap(), vec![json!({ "data": { "type": "favorite_games", "games": [{ "game_id": "2" }] } })]);
        // One Velora can't send back: nothing is sent, so it isn't erased.
        assert!(submission(&[json!({ "id": "1", "data": { "type": "clips_gallery", "clips": [{}] } })]).is_none());
    }

    #[test]
    fn a_wished_item_missing_from_the_shop_still_has_its_card() {
        let item = json!({ "sku_id": "5", "sku_name": "Crown", "collectibles_item": { "type": 0, "sku_id": "5", "asset": "a_1" } });
        let p = wished_product(&item, &[]).unwrap();
        assert_eq!((p.sku_id, p.name.as_str(), p.items.len()), (Id(5), "Crown", 1));
        assert!(p.preview().is_some());
    }
}
