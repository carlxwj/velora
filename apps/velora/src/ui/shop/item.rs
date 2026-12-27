//! A product's own dialog, over the Shop: Discord's (module and CSS read
//! 2026-12-27). What it is and its price on the left, how it looks on you on
//! the right. Buying, gifting and Nitro open discord.com.

use super::*;
use crate::ui::button::Look;
use discord::commerce::ShopItem;
use std::sync::Arc;

const SIZE: egui::Vec2 = vec2(960.0, 650.0);
const LEFT: f32 = 330.0;
const PAD: f32 = 24.0;
/// The profile effect's place among those on screen (cards use 0 to 9).
const EFFECT_SLOT: u8 = 40;

/// The product on show.
#[derive(Clone)]
struct Sheet {
    product: Arc<ShopProduct>,
    /// Its collection: its page, its name, and what goes behind the preview.
    collection: (Id, String, Option<String>),
    /// That collection's products, for the arrows.
    list: Arc<[Id]>,
    /// The piece picked, of a bundle's.
    piece: usize,
    /// When it opened (its effect plays from there).
    opening: u64,
}

fn sheet_id() -> egui::Id {
    egui::Id::new("shop_sheet")
}

/// What an item is, as Discord names it.
fn kind_name(kind: u8) -> &'static str {
    match kind {
        0 => "Avatar Decoration",
        1 => "Profile Effect",
        2 => "Nameplate",
        _ => "Profile Frame",
    }
}

/// What an item is called: in a bundle, its own product's name.
fn item_name<'a>(p: &'a ShopProduct, item: &ShopItem) -> &'a str {
    let bundled = p.bundled_products.as_array().into_iter().flatten().find(|b| Id::from_value(&b["sku_id"]) == Some(item.sku_id));
    bundled.and_then(|b| b["name"].as_str()).unwrap_or(&p.name)
}

impl Velora {
    /// Show product `sku` in its dialog. False when the Shop doesn't have it
    /// (or isn't here yet).
    pub(in crate::ui) fn open_shop_item(&mut self, sku: Id) -> bool {
        let shops = [&self.shop_catalog, &self.shop, &self.shop_orbs].map(|s| s.as_ref().and_then(|s| s.as_ref().ok()));
        let found = shops.into_iter().flatten().flat_map(|s| &s.categories).find_map(|c| c.products.iter().find(|p| p.sku_id == sku || p.variants.iter().any(|v| v.sku_id == sku)).map(|p| (c, p)));
        let Some((c, p)) = found else { return false };
        // (Credits, the Orbs badge: nothing to try on.)
        if !p.shown(0).items.iter().any(|i| i.kind == 3 || i.preview().is_some()) {
            return false;
        }
        let sheet = Sheet {
            product: Arc::new(p.clone()),
            collection: (c.sku_id, c.name.clone(), c.pdp_bg_url.clone().or(c.catalog_banner_url.clone())),
            list: c.products.iter().map(|p| p.sku_id).collect(),
            piece: 0,
            opening: self.ctx.cumulative_pass_nr(),
        };
        self.ctx.data_mut(|d| d.insert_temp(sheet_id(), sheet));
        self.ctx.request_repaint();
        true
    }

    pub(in crate::ui) fn shop_item_ui(&mut self, ctx: &egui::Context) {
        let Some(mut sheet) = ctx.data(|d| d.get_temp::<Sheet>(sheet_id())) else { return };
        let t = self.theme.clone();
        let group = sheet.product.clone();
        let picked = ctx.data(|d| d.get_temp(variant_id(group.sku_id))).unwrap_or(0usize);
        let p = group.shown(picked);
        let items: Vec<&ShopItem> = p.items.iter().filter(|i| i.kind == 3 || i.preview().is_some()).collect();
        sheet.piece = sheet.piece.min(items.len().saturating_sub(1));
        let me = self.store.me.clone().unwrap_or_default();
        let wished = self.wished();
        let (nitro, orbs) = (self.has_nitro(), self.orbs);
        let effect = items.get(sheet.piece).filter(|i| i.kind == 1).map(|i| i.sku_id);
        if let Some(sku) = effect {
            let locale = discord::http::account_locale().unwrap_or_else(|| "en-US".into());
            self.api_get_once(&format!("effect:{sku}"), format!("/collectibles-products/{sku}?locale={locale}"));
        }

        let screen = ctx.screen_rect();
        let size = vec2(SIZE.x.min(screen.width() - 32.0), SIZE.y.min(screen.height() - 64.0));
        let (mut action, mut close, mut go) = (None, false, None);
        let outside = crate::ui::guild_pages::modal_frame_on(ctx, &t, "shop_item", Order::Foreground, size.x, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let left = Rect::from_min_size(rect.min, vec2(LEFT, size.y));
            let right = Rect::from_min_max(pos2(left.right(), rect.top()), rect.max);
            let Some(item) = items.get(sheet.piece).copied() else { return };
            let who = Shopper { me: &me, nitro, orbs };
            details(ui, &t, left, &group, p, picked, &items, &mut sheet.piece, &who, &mut action);
            backdrop(ui, right, sheet.collection.2.as_deref());
            let mut stage = ui.new_child(UiBuilder::new().max_rect(right));
            stage.set_clip_rect(ui.clip_rect().intersect(right));
            worn(&mut stage, &t, right, p, item, &me);
            if let Some(sku) = effect {
                self.paint_profile_effect(&mut stage, profile_rect(right), sku, sheet.opening, EFFECT_SLOT, false);
            }

            // Over it: the collection, and what to do with the product.
            let chip = ui.painter().layout_no_wrap(sheet.collection.1.clone(), medium(14.0), Color32::WHITE);
            let r = Rect::from_min_size(right.min + vec2(16.0, 16.0), vec2(chip.size().x + 42.0, 32.0));
            let resp = ui.interact(r, sheet_id().with("collection"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            dark(ui, r, resp.hovered());
            paint_icon(ui.painter(), Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), vec2(16.0, 16.0)), icon::SHOP, Color32::WHITE);
            ui.painter().galley(pos2(r.left() + 32.0, r.center().y - chip.size().y / 2.0), chip, Color32::WHITE);
            super::super::a11y(&resp, egui::WidgetType::Button, &sheet.collection.1);
            if resp.clicked() {
                (go, close) = (Some(sheet.collection.0), true);
            }
            let corner = |n: f32| Rect::from_min_size(pos2(right.right() - 48.0 - 42.0 * n, right.top() + 16.0), vec2(32.0, 32.0));
            close |= round(ui, corner(0.0), "close", tr("Close"), |ui, r| paint_icon(ui.painter(), r, icon::CLOSE, Color32::WHITE));
            if round(ui, corner(1.0), "share", tr("Copy Link"), |ui, r| paint_icon(ui.painter(), r, icon::FORWARD, Color32::WHITE)) {
                ui.ctx().copy_text(product_url(p.sku_id));
                self.toast_success(tr("Link Copied!"));
            }
            if let Some(on) = wished.as_ref().map(|w| w.contains(&p.sku_id)) {
                if round(ui, corner(2.0), "wish", tr(if on { "Remove from Wishlist" } else { "Add to Wishlist" }), |ui, r| heart(ui, r.center(), on)) {
                    action = Some(StoreAction::Wish(p.sku_id, !on));
                }
            }
            // The rest of the collection, under the pointer.
            let here = sheet.list.iter().position(|id| *id == group.sku_id);
            let shown = ui.ctx().animate_bool_with_time(sheet_id().with("arrows"), ui.rect_contains_pointer(right), if super::super::animating() { 0.3 } else { 0.0 });
            if let Some(here) = here.filter(|_| shown > 0.0) {
                ui.scope(|ui| {
                    ui.multiply_opacity(shown);
                    for (back, to) in [(true, here.checked_sub(1)), (false, Some(here + 1))] {
                        let Some(to) = to.and_then(|i| sheet.list.get(i)) else { continue };
                        let r = Rect::from_center_size(pos2(if back { right.left() + 32.0 } else { right.right() - 32.0 }, right.center().y), vec2(32.0, 32.0));
                        let glyph = if back { icon::ARROW_LEFT } else { icon::ARROW_RIGHT };
                        if round(ui, r, if back { "back" } else { "next" }, tr(if back { "Previous" } else { "Next" }), |ui, r| paint_icon(ui.painter(), r, glyph, Color32::WHITE)) {
                            go = Some(*to);
                        }
                    }
                });
            }
        });
        let keys = ctx.input(|i| (i.key_pressed(egui::Key::Escape), i.key_pressed(egui::Key::ArrowRight) as usize, i.key_pressed(egui::Key::ArrowLeft) as usize));
        sheet.piece = (sheet.piece + keys.1).min(items.len().saturating_sub(1)).saturating_sub(keys.2);
        if outside || close || keys.0 {
            ctx.data_mut(|d| d.remove::<Sheet>(sheet_id()));
        } else {
            ctx.data_mut(|d| d.insert_temp(sheet_id(), sheet));
        }
        match go {
            Some(id) if close => {
                ctx.data_mut(|d| d.get_temp_mut_or_default::<ShopView>(view_id()).go(Tab::Collection(id)));
                self.open_store_page(StorePage::Shop);
            }
            Some(sku) => {
                self.open_shop_item(sku);
            }
            None => {}
        }
        self.apply_store_action(action);
    }
}

/// Discord's overlay buttons: dark glass over a picture.
fn dark(ui: &Ui, r: Rect, hovered: bool) {
    ui.painter().rect(r, 8.0, Color32::from_black_alpha(if hovered { 215 } else { 170 }), Stroke::new(1.0_f32, crate::style::rgba(255, 255, 255, 20)));
}

fn round(ui: &mut Ui, r: Rect, id: &str, tip: &str, paint: impl FnOnce(&Ui, Rect)) -> bool {
    let resp = ui.interact(r, sheet_id().with(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    dark(ui, r, resp.hovered());
    paint(ui, Rect::from_center_size(r.center(), vec2(16.0, 16.0)));
    super::super::a11y(&resp, egui::WidgetType::Button, tip);
    resp.on_hover_text(tip).clicked()
}

/// What goes behind the preview, over the dialog's right corners.
fn backdrop(ui: &Ui, rect: Rect, url: Option<&str>) {
    let round = Rounding { ne: 12.0, se: 12.0, ..Rounding::ZERO };
    ui.painter().rect_filled(rect, round, Color32::from_gray(42));
    if let Some(url) = url {
        paint_cover_at(ui, rect, &super::super::fitted(ui, url, rect.size()), round, vec2(0.5, 0.5));
    }
}

/// The left side: the item, its name, a bundle's pieces, the price, the buttons.
#[allow(clippy::too_many_arguments)]
fn details(ui: &mut Ui, t: &Theme, rect: Rect, group: &ShopProduct, p: &ShopProduct, picked: usize, items: &[&ShopItem], piece: &mut usize, who: &Shopper, action: &mut Option<StoreAction>) {
    let item = items[*piece];
    let inner = rect.shrink(PAD);
    let orb = orb_price(p);
    let money = p.regular_price().filter(|m| m.currency != "discord_orb");
    let with_nitro = p.nitro_price().filter(|n| money.is_some_and(|m| n.currency == m.currency && n.amount < m.amount));
    let price = |m: &Money| m.display_in(crate::i18n::locale());

    // From the bottom up: the buttons, the price, then the name over them.
    let mut y = inner.bottom();
    if let Some(o) = orb {
        let r = Rect::from_min_max(pos2(inner.left(), y - 40.0), pos2(inner.right(), y));
        let label = trf("Get for {n} Orbs", &[("n", &o.amount)]);
        if Button::secondary(&label).icon(icon::ORBS).enabled(who.orbs.is_some_and(|have| have >= o.amount)).show_at(ui, t, r, sheet_id().with("orbs")).clicked() {
            *action = Some(StoreAction::Open(product_url(p.sku_id)));
        }
        y -= 48.0;
    }
    if let Some(m) = money {
        let gift = Rect::from_min_max(pos2(inner.right() - 40.0, y - 40.0), pos2(inner.right(), y));
        let buy = Rect::from_min_max(pos2(inner.left(), y - 40.0), pos2(gift.left() - 8.0, y));
        let label = trf("Buy for {price}", &[("price", &price(if who.nitro { with_nitro.unwrap_or(m) } else { m }))]);
        let bought = Button::primary(&label).show_at(ui, t, buy, sheet_id().with("buy")).clicked();
        let gifted = Button::new(Look::Primary, "").icon(icon::GIFT).show_at(ui, t, gift, sheet_id().with("gift")).on_hover_text(tr("Send as a Gift"));
        if bought || gifted.clicked() {
            *action = Some(StoreAction::Open(product_url(p.sku_id)));
        }
        y -= 40.0;
    }
    y -= 13.0;
    if let Some(n) = with_nitro {
        let row = Rect::from_min_max(pos2(inner.left(), y - 16.0), pos2(inner.right(), y));
        paint_icon(ui.painter(), Rect::from_center_size(pos2(row.left() + 8.0, row.center().y), vec2(16.0, 16.0)), icon::NITRO, t.text_muted);
        let words = trf("{price} with Nitro.", &[("price", &price(n))]);
        let end = ui.painter().text(pos2(row.left() + 20.0, row.center().y), Align2::LEFT_CENTER, words, medium(12.0), t.text_muted).right();
        if !who.nitro {
            let g = ui.painter().layout_no_wrap(tr("Subscribe now").to_owned(), medium(12.0), Color32::PLACEHOLDER);
            let r = Rect::from_min_size(pos2(end + 4.0, row.center().y - g.size().y / 2.0), g.size());
            let resp = ui.interact(r, sheet_id().with("nitro"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let ink = if resp.hovered() { t.header_primary } else { t.text_muted };
            ui.painter().galley(r.min, g, ink);
            ui.painter().hline(r.x_range(), r.bottom() - 1.0, Stroke::new(1.0_f32, ink));
            super::super::a11y(&resp, egui::WidgetType::Button, tr("Subscribe now"));
            if resp.clicked() {
                *action = Some(StoreAction::Page(StorePage::Nitro));
            }
        }
        y -= 20.0;
    }
    if let Some(m) = money {
        let line = pos2(inner.left(), y - 10.0);
        let end = ui.painter().text(line, Align2::LEFT_CENTER, price(m), medium(16.0), t.header_primary).right();
        if let Some(off) = p.bundle_discount() {
            ui.painter().text(pos2(end + 4.0, line.y), Align2::LEFT_CENTER, format!("(-{off}%)"), medium(16.0), Color32::from_rgb(0x3f, 0xa3, 0x63));
        }
    }
    if let Some(o) = orb {
        let ink = if who.orbs.is_some_and(|have| have < o.amount) { t.header_primary.gamma_multiply(0.5) } else { t.header_primary };
        let r = ui.painter().text(pos2(inner.right(), y - 10.0), Align2::RIGHT_CENTER, o.amount.to_string(), medium(16.0), ink);
        paint_icon(ui.painter(), Rect::from_center_size(pos2(r.left() - 12.0, r.center().y), vec2(16.0, 16.0)), icon::ORBS, ink);
    }
    y -= 20.0 + PAD;

    // The picked piece: "Name - What it is".
    let name = super::super::elide_text_emoji(ui, item_name(p, item), &medium(14.0), inner.width() * 0.6);
    let end = ui.painter().text(pos2(inner.left(), y - 9.0), Align2::LEFT_CENTER, name, medium(14.0), t.header_primary).right();
    ui.painter().text(pos2(end + 4.0, y - 9.0), Align2::LEFT_CENTER, format!("- {}", tr(kind_name(item.kind))), FontId::proportional(14.0), t.text_muted);
    y -= 18.0 + 8.0;
    if items.len() > 1 {
        let cols = ((inner.width() + 10.0) / 58.0) as usize;
        let rows = items.len().div_ceil(cols);
        let top = y - rows as f32 * 58.0 + 10.0;
        for (i, it) in items.iter().enumerate() {
            let r = Rect::from_min_size(pos2(inner.left() + (i % cols) as f32 * 58.0, top + (i / cols) as f32 * 58.0), vec2(48.0, 48.0));
            let resp = ui.interact(r, sheet_id().with(("piece", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            ui.painter().rect_filled(r, 8.0, overlay(0.08));
            let mut thumb = ui.new_child(UiBuilder::new().max_rect(r));
            thumb.set_clip_rect(ui.clip_rect().intersect(r.shrink(2.0)));
            piece_art(&mut thumb, t, r.shrink(4.0), it, None);
            let edge = if i == *piece { t.accent } else if resp.hovered() { overlay(0.3) } else { Color32::TRANSPARENT };
            ui.painter().rect_stroke(r.shrink(1.0), 8.0, Stroke::new(2.0_f32, edge));
            let label = item_name(p, it);
            super::super::a11y(&resp, egui::WidgetType::RadioButton, label);
            if resp.on_hover_text(label).clicked() {
                *piece = i;
            }
        }
        y = top - 12.0;
        ui.painter().text(pos2(inner.left(), y - 9.0), Align2::LEFT_CENTER, trf("Bundle includes {n} items", &[("n", &items.len())]), medium(14.0), t.header_primary);
        y -= 18.0 + 4.0;
    } else if group.variants.len() > 1 {
        swatches(ui, t, group, picked, sheet_id(), pos2(inner.right(), y - 14.0), true);
        y -= 32.0;
    }
    let mut job = egui::text::LayoutJob::simple(p.name.clone(), bold_font(24.0), t.header_primary, inner.width());
    job.wrap.max_rows = 2;
    let title = ui.fonts(|f| f.layout_job(job));
    y -= title.size().y;
    ui.painter().galley(pos2(inner.left(), y), title, t.header_primary);

    let art = Rect::from_min_max(inner.min, pos2(inner.right(), y - PAD));
    let size = match item.kind {
        0 => vec2(170.0, 170.0),
        2 => vec2(260.0, 42.0),
        _ => vec2(118.0, 220.0),
    };
    piece_art(ui, t, Rect::from_center_size(art.center(), size * (art.height() / size.y).min(1.0)), item, Some(who.me));
    if let Some(badge) = p.badge_override.as_deref().filter(|b| !b.trim().is_empty()) {
        let ink = Color32::from_gray(10);
        let g = ui.painter().layout_no_wrap(badge.to_uppercase(), bold_font(10.0), ink);
        let pill = Rect::from_min_size(rect.min + vec2(16.0, 16.0), vec2(g.size().x + 16.0, 17.0));
        ui.painter().rect_filled(pill, 8.5, Color32::WHITE);
        ui.painter().galley(pos2(pill.left() + 8.0, pill.center().y - g.size().y / 2.0), g, ink);
    }
}

/// A still decoration's address, or the frame it's at while it plays.
fn decoration(item: &ShopItem, play: bool) -> Option<String> {
    let still = item.preview()?;
    let moving = play && super::super::animating() && item.asset.as_deref().is_some_and(|a| a.starts_with("a_"));
    let moving = moving.then(|| crate::video::frame_uri(&still.replace("passthrough=false", "passthrough=true"), true)).flatten();
    Some(moving.unwrap_or_else(|| still.replace("size=160", "size=240")))
}

/// One item on its own, filling `r`: on `me`, or on the blank avatar and
/// profile of a thumbnail.
fn piece_art(ui: &mut Ui, t: &Theme, r: Rect, item: &ShopItem, me: Option<&discord::model::User>) {
    match item.kind {
        0 => {
            let avatar = Rect::from_center_size(r.center(), r.size() / 1.2);
            match me {
                Some(me) => paint_avatar(ui, avatar, Some(me.avatar_or_default(256)), me.display_name()),
                None => blank_avatar(ui, avatar),
            }
            if let Some(uri) = decoration(item, me.is_some()) {
                egui::Image::new(uri).paint_at(ui, r);
            }
        }
        2 => {
            let row = if me.is_some() { r } else { Rect::from_center_size(r.center(), vec2(r.width(), r.width() * 0.6)) };
            match me {
                Some(me) => plate(ui, row, item, me, true),
                None => {
                    if let Some(url) = item.preview() {
                        paint_cover_at(ui, row, &super::super::fitted(ui, &url, row.size()), Rounding::same(4.0), vec2(1.0, 0.5));
                    }
                }
            }
        }
        3 => {
            let Some((shapes, past)) = super::super::profile_frame::shop_frame(item) else { return };
            let w = (r.width() / (1.0 + 2.0 * past.x)).min(r.height() / (352.0 / 180.0 + 2.0 * past.y));
            let profile = Rect::from_center_size(r.center(), vec2(w, w * 352.0 / 180.0));
            let shapes = shapes(ui.ctx(), profile);
            ui.painter().extend(shapes.back);
            ui.painter().rect_filled(profile, 4.0, if t.light { Color32::from_gray(240) } else { Color32::from_rgb(24, 24, 27) });
            egui::Image::new(super::super::fitted(ui, FRAME_PROFILE, profile.size())).rounding(4.0).paint_at(ui, profile);
            ui.painter().extend(shapes.front);
        }
        _ => {
            paint_cover_at(ui, r, EFFECT_PROFILE, Rounding::same(4.0), vec2(0.5, 0.0));
            if let Some(url) = item.preview() {
                paint_cover_at(ui, r, &super::super::fitted(ui, &url, r.size()), Rounding::same(4.0), vec2(0.5, 0.0));
            }
        }
    }
}

/// Your row in a list with nameplate `item` behind it.
fn plate(ui: &mut Ui, row: Rect, item: &ShopItem, me: &discord::model::User, hovered: bool) {
    let mut me = me.clone();
    me.collectibles = item.asset.clone().map(|asset| discord::model::Collectibles { nameplate: Some(discord::model::Nameplate { asset, ..Default::default() }) });
    super::super::paint_nameplate(ui, row, 8.0, &me, super::super::Plate::MemberList, hovered, false, None);
    let avatar = Rect::from_center_size(pos2(row.left() + 24.0, row.center().y), vec2(32.0, 32.0));
    paint_avatar(ui, avatar, Some(me.avatar_or_default(64)), me.display_name());
    super::super::paint_status_dot(ui, avatar.right_bottom() - vec2(5.0, 5.0), 4.5, "online", Color32::from_gray(20));
    ui.painter().text(pos2(row.left() + 52.0, row.center().y), Align2::LEFT_CENTER, crate::streamer::name(&me), medium(16.0), Color32::WHITE);
}

/// Where the profile that wears an effect or a frame goes.
fn profile_rect(stage: Rect) -> Rect {
    let h = (stage.height() - 128.0).min(520.0);
    Rect::from_center_size(stage.center() + vec2(0.0, 16.0), vec2(h * 300.0 / 520.0, h))
}

/// The item as others see it on you: in a chat, a member list or your profile.
fn worn(ui: &mut Ui, t: &Theme, stage: Rect, p: &ShopProduct, item: &ShopItem, me: &discord::model::User) {
    let panel = if t.light { Color32::from_gray(250) } else { Color32::from_rgb(18, 18, 20) };
    if item.kind == 2 {
        let list = Rect::from_center_size(stage.center(), vec2(260.0, 336.0));
        ui.painter().rect_filled(list, 12.0, panel);
        let ink = |a: f32| overlay(a);
        let names = [Color32::from_rgb(0x7f, 0xc8, 0xff), Color32::from_rgb(0xf2, 0x6f, 0xd9), Color32::from_rgb(0x9b, 0xe8, 0x9b)];
        ui.painter().text(list.min + vec2(18.0, 26.0), Align2::LEFT_CENTER, format!("{} — 6", tr("Online")), medium(12.0), t.text_muted);
        for i in 0..6 {
            let row = Rect::from_min_size(list.min + vec2(8.0, 42.0 + 46.0 * i as f32), vec2(list.width() - 16.0, 42.0));
            if i == 2 {
                plate(ui, row, item, me, true);
                continue;
            }
            let avatar = Rect::from_center_size(pos2(row.left() + 24.0, row.center().y), vec2(32.0, 32.0));
            blank_avatar(ui, avatar);
            let w = [92.0, 124.0, 0.0, 78.0, 110.0, 96.0][i];
            ui.painter().rect_filled(Rect::from_min_size(pos2(row.left() + 52.0, row.center().y - 6.0), vec2(w, 12.0)), 6.0, names[i % 3].gamma_multiply(0.75));
        }
        return;
    }
    // Your profile, in the bundle's frame (or the picked one).
    let frame = if item.kind == 3 { Some(item) } else { p.items.iter().find(|i| i.kind == 3) };
    let deco = if item.kind == 0 { Some(item) } else { p.items.iter().find(|i| i.kind == 0) };
    let full = profile_rect(stage);
    let card = if item.kind == 0 { Rect::from_min_size(pos2(stage.center().x - 144.0, stage.center().y - 172.0), vec2(288.0, 236.0)) } else { full };
    let shapes = frame.and_then(super::super::profile_frame::shop_frame).map(|(shapes, _)| shapes(ui.ctx(), card));
    if let Some(s) = &shapes {
        ui.painter().extend(s.back.clone());
    }
    ui.painter().rect_filled(card, 8.0, panel);
    let banner = Rect::from_min_size(card.min, vec2(card.width(), 104.0));
    let top = Rounding { nw: 8.0, ne: 8.0, ..Rounding::ZERO };
    ui.painter().rect_filled(banner, top, me.accent_color.map_or(Color32::from_gray(188), |c| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)));
    let avatar = Rect::from_center_size(banner.left_bottom() + vec2(56.0, 0.0), vec2(80.0, 80.0));
    ui.painter().circle_filled(avatar.center(), 46.0, panel);
    paint_avatar(ui, avatar, Some(me.avatar_or_default(160)), me.display_name());
    if let Some(uri) = deco.and_then(|d| decoration(d, true)) {
        egui::Image::new(uri).paint_at(ui, avatar.expand(8.0));
    }
    super::super::paint_status_dot(ui, avatar.right_bottom() - vec2(12.0, 12.0), 7.0, "online", panel);
    let name = pos2(card.left() + 16.0, banner.bottom() + 66.0);
    ui.painter().text(name, Align2::LEFT_CENTER, crate::streamer::name(me), bold_font(20.0), t.header_primary);
    ui.painter().text(name + vec2(0.0, 22.0), Align2::LEFT_CENTER, &me.username, medium(14.0), t.text_normal);
    if card.height() > 300.0 {
        for (i, w) in [0.82, 0.64, 0.72, 0.4].into_iter().enumerate() {
            ui.painter().rect_filled(Rect::from_min_size(pos2(name.x, name.y + 52.0 + 22.0 * i as f32), vec2((card.width() - 32.0) * w, 10.0)), 5.0, overlay(0.08));
        }
    }
    if let Some(s) = shapes {
        ui.painter().extend(s.front);
    }
    if item.kind != 0 {
        return;
    }
    // A message of yours, over it.
    let chat = Rect::from_min_size(pos2(card.left() + 42.0, card.bottom() - 38.0), vec2(320.0, 154.0));
    ui.painter().add(crate::style::POPOUT_SHADOW.as_shape(chat, Rounding::same(8.0)));
    ui.painter().rect_filled(chat, 8.0, panel);
    let avatar = Rect::from_min_size(chat.min + vec2(18.0, 20.0), vec2(40.0, 40.0));
    paint_avatar(ui, avatar, Some(me.avatar_or_default(80)), me.display_name());
    if let Some(uri) = decoration(item, true) {
        egui::Image::new(uri).paint_at(ui, avatar.expand(4.0));
    }
    let x = avatar.right() + 16.0;
    let end = ui.painter().text(pos2(x, chat.top() + 28.0), Align2::LEFT_CENTER, crate::streamer::name(me), medium(16.0), t.header_primary).right();
    ui.painter().text(pos2(end + 8.0, chat.top() + 29.0), Align2::LEFT_CENTER, chrono::Local::now().format("%H:%M").to_string(), FontId::proportional(12.0), t.text_muted);
    let words = ui.painter().layout(tr("Check out my cool decoration").to_owned(), FontId::proportional(16.0), t.text_normal, chat.right() - 16.0 - x);
    ui.painter().galley(pos2(x, chat.top() + 40.0), words, t.text_normal);
    let field = Rect::from_min_max(pos2(chat.left() + 16.0, chat.bottom() - 56.0), chat.max - vec2(16.0, 16.0));
    ui.painter().rect_filled(field, 8.0, overlay(0.08));
    ui.painter().circle_filled(pos2(field.left() + 20.0, field.center().y), 10.0, t.interactive_normal);
    ui.painter().text(pos2(field.left() + 20.0, field.center().y), Align2::CENTER_CENTER, "+", bold_font(16.0), panel);
    paint_icon(ui.painter(), Rect::from_center_size(pos2(field.right() - 20.0, field.center().y), vec2(20.0, 20.0)), icon::EMOJI, t.interactive_normal);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bundles_pieces_have_their_own_names() {
        let p: ShopProduct = serde_json::from_value(serde_json::json!({
            "name": "Pack", "items": [{ "sku_id": "2", "type": 0 }, { "sku_id": "9", "type": 2 }],
            "bundled_products": [{ "sku_id": "1", "name": "A" }, { "sku_id": "2", "name": "B" }],
        }))
        .unwrap();
        assert_eq!([item_name(&p, &p.items[0]), item_name(&p, &p.items[1])], ["B", "Pack"]);
        assert_eq!(kind_name(p.items[1].kind), "Nameplate");
    }
}