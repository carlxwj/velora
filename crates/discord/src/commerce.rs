//! Quests, the collectibles Shop and Nitro: the shapes Velora reads from
//! `GET /quests/@me`, `GET /collectibles-shop` and
//! `GET /users/@me/billing/subscriptions` (only the fields it shows).

use crate::model::Id;
use serde::Deserialize;
use std::collections::HashMap;

const CDN: &str = "https://cdn.discordapp.com";

// ---- Quests -------------------------------------------------------------------

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct QuestList {
    pub quests: Vec<Quest>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Quest {
    pub id: Id,
    pub config: QuestConfig,
    pub user_status: Option<QuestUserStatus>,
    /// Opaque, echoed back when enrolling.
    pub traffic_metadata_sealed: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct QuestConfig {
    pub starts_at: String,
    pub expires_at: String,
    pub application: QuestApp,
    pub assets: QuestAssets,
    pub messages: QuestMessages,
    pub task_config_v2: Option<QuestTasks>,
    pub rewards_config: QuestRewards,
    pub cta_config: Option<QuestCta>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct QuestApp {
    pub id: Id,
    pub name: String,
    pub link: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct QuestAssets {
    pub hero: Option<String>,
    pub logotype_dark: Option<String>,
    pub game_tile_dark: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct QuestMessages {
    pub quest_name: String,
    pub game_title: String,
    pub game_publisher: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct QuestTasks {
    pub tasks: HashMap<String, QuestTask>,
    pub join_operator: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct QuestTask {
    #[serde(rename = "type")]
    pub kind: String,
    /// Seconds to play / watch.
    pub target: u64,
    /// Video quests: the clip to watch.
    pub assets: Option<QuestTaskAssets>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct QuestTaskAssets {
    pub video: Option<QuestVideoAsset>,
    pub video_low_res: Option<QuestVideoAsset>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct QuestVideoAsset {
    /// Path on Discord's CDN (`quests/…/…_720.mp4`).
    pub url: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct QuestRewards {
    pub rewards: Vec<QuestReward>,
    pub rewards_expire_at: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct QuestReward {
    /// 1 in-game item, 3 avatar decoration, 4 Orbs.
    #[serde(rename = "type")]
    pub kind: u8,
    pub sku_id: Option<Id>,
    pub asset: Option<String>,
    pub messages: QuestRewardMessages,
    pub orb_quantity: Option<u64>,
    pub premium_orb_quantity: Option<u64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct QuestRewardMessages {
    pub name: String,
    pub name_with_article: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct QuestCta {
    pub link: Option<String>,
    pub button_label: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct QuestUserStatus {
    pub enrolled_at: Option<String>,
    pub completed_at: Option<String>,
    pub claimed_at: Option<String>,
    pub progress: HashMap<String, QuestProgress>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct QuestProgress {
    pub value: f64,
}

/// `https://cdn.discordapp.com/<path>` for a quest asset path.
pub fn quest_asset(path: &str) -> String {
    if path.starts_with("http") {
        path.to_string()
    } else {
        format!("{CDN}/{path}")
    }
}

impl Quest {
    pub fn hero_url(&self) -> Option<String> {
        self.config.assets.hero.as_deref().filter(|p| !p.is_empty() && *p != "PLACEHOLDER").map(quest_asset)
    }

    pub fn logo_url(&self) -> Option<String> {
        self.config.assets.logotype_dark.as_deref().filter(|p| !p.is_empty() && *p != "PLACEHOLDER").map(quest_asset)
    }

    pub fn reward(&self) -> Option<&QuestReward> {
        self.config.rewards_config.rewards.first()
    }

    /// The main task (desktop play or video first), if any.
    pub fn task(&self) -> Option<&QuestTask> {
        let tasks = &self.config.task_config_v2.as_ref()?.tasks;
        ["PLAY_ON_DESKTOP", "WATCH_VIDEO", "STREAM_ON_DESKTOP", "PLAY_ACTIVITY", "ACHIEVEMENT_IN_ACTIVITY", "WATCH_VIDEO_ON_MOBILE"]
            .iter()
            .find_map(|k| tasks.get(*k))
            .or_else(|| tasks.values().next())
    }

    /// The desktop video task and its MP4 (720p when offered).
    pub fn video(&self) -> Option<(&QuestTask, String)> {
        let task = self.config.task_config_v2.as_ref()?.tasks.get("WATCH_VIDEO")?;
        let assets = task.assets.as_ref()?;
        let v = assets.video_low_res.as_ref().or(assets.video.as_ref()).filter(|v| v.url.ends_with(".mp4"))?;
        Some((task, quest_asset(&v.url)))
    }

    /// Seconds already counted on the main task.
    pub fn progress_seconds(&self) -> f64 {
        let Some(task) = self.task() else { return 0.0 };
        self.user_status.as_ref().and_then(|s| s.progress.get(&task.kind)).map_or(0.0, |p| p.value)
    }

    pub fn is_video(&self) -> bool {
        self.task().is_some_and(|t| t.kind.starts_with("WATCH_VIDEO"))
    }

    /// Only shown on phones (no desktop task).
    pub fn mobile_only(&self) -> bool {
        self.config.task_config_v2.as_ref().is_some_and(|t| !t.tasks.is_empty() && t.tasks.keys().all(|k| k.ends_with("_ON_MOBILE")))
    }

    pub fn enrolled(&self) -> bool {
        self.user_status.as_ref().is_some_and(|s| s.enrolled_at.is_some())
    }

    pub fn completed(&self) -> bool {
        self.user_status.as_ref().is_some_and(|s| s.completed_at.is_some())
    }

    pub fn claimed(&self) -> bool {
        self.user_status.as_ref().is_some_and(|s| s.claimed_at.is_some())
    }

    /// Progress 0..=1 on the main task.
    pub fn progress(&self) -> f32 {
        let Some(task) = self.task() else { return 0.0 };
        let done = self.user_status.as_ref().and_then(|s| s.progress.get(&task.kind)).map_or(0.0, |p| p.value);
        if task.target == 0 {
            return 0.0;
        }
        (done / task.target as f64).clamp(0.0, 1.0) as f32
    }
}

// ---- Shop ---------------------------------------------------------------------

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Shop {
    pub categories: Vec<ShopCategory>,
    /// What a tab's page is made of, from top to bottom.
    #[serde(rename = "shop_blocks", deserialize_with = "readable")]
    pub blocks: Vec<ShopBlock>,
}

/// Which of the Shop's lists to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopPart {
    /// The Featured tab: its blocks and the collections they show.
    Home,
    /// The Orbs Shop tab.
    Orbs,
    /// Every collection with all its products (3 MB).
    Catalog,
}

/// A block of a tab's page.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ShopBlock {
    /// 0 hero, 2 feed, 3 wide banner, 4 shelf.
    #[serde(rename = "type")]
    pub kind: u32,
    pub name: Option<String>,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub body: Option<String>,
    pub button_text: Option<String>,
    pub category_sku_id: Option<Id>,
    pub hero_banner_url: Option<String>,
    /// The same picture as a WebM video that loops (as every `_animated_url`).
    pub hero_banner_animated_url: Option<String>,
    pub hero_logo_url: Option<String>,
    pub logo_url: Option<String>,
    pub wide_banner_url: Option<String>,
    pub wide_banner_animated_url: Option<String>,
    pub banner_display_config: Option<ShopDisplay>,
    pub logo_display_config: Option<ShopDisplay>,
    pub ranked_sku_ids: Option<Vec<Id>>,
    pub sorted_sku_ids: Option<ShopRanking>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ShopDisplay {
    /// A CSS `linear-gradient(…)`.
    pub background_style: Option<String>,
    pub desktop_max_height: Option<f32>,
}

/// The feed's products in Discord's orders.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ShopRanking {
    pub popular: Option<Vec<Id>>,
    pub recommended: Option<Vec<Id>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ShopCategory {
    pub sku_id: Id,
    pub name: String,
    pub summary: String,
    pub hero_banner_url: Option<String>,
    pub hero_banner_animated_url: Option<String>,
    pub hero_logo_url: Option<String>,
    pub catalog_banner_url: Option<String>,
    pub catalog_banner_animated_url: Option<String>,
    /// What goes behind a product's preview, in its dialog.
    pub pdp_bg_url: Option<String>,
    pub products: Vec<ShopProduct>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ShopProduct {
    pub sku_id: Id,
    pub name: String,
    pub summary: String,
    /// 0 avatar decoration, 1 profile effect, 2 nameplate, 3 profile frame,
    /// 1000 bundle, 2000 the same item in several colours (`variants`).
    #[serde(rename = "type")]
    pub kind: u32,
    pub items: Vec<ShopItem>,
    /// "0" regular price, "4" with Nitro.
    pub prices: HashMap<String, ShopPrice>,
    /// A bundle's products (kept raw: one odd entry mustn't lose the Shop).
    pub bundled_products: serde_json::Value,
    /// The colours of a type 2000 product, each a product of its own.
    #[serde(deserialize_with = "readable")]
    pub variants: Vec<ShopProduct>,
    /// A variant's colour: its name, and "#RRGGBB".
    pub variant_label: Option<String>,
    pub variant_value: Option<String>,
    /// The badge on its card ("Limited").
    pub badge_override: Option<String>,
    pub preview_assets: Option<PreviewAssets>,
}

/// A bundle's picture, ready made: what's in it, and what goes behind.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct PreviewAssets {
    pub fg_static: Option<String>,
    /// `fg_static` as a see-through WebM video, for a card pointed at.
    pub fg_video: Option<String>,
    pub bg_static: Option<String>,
}

/// The entries that can be read: one odd one mustn't lose the Shop.
fn readable<'de, D: serde::Deserializer<'de>, T: serde::de::DeserializeOwned>(d: D) -> Result<Vec<T>, D::Error> {
    let list = Option::<Vec<serde_json::Value>>::deserialize(d)?.unwrap_or_default();
    Ok(list.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ShopItem {
    #[serde(rename = "type")]
    pub kind: u8,
    pub sku_id: Id,
    pub asset: Option<String>,
    pub label: Option<String>,
    #[serde(rename = "thumbnailPreviewSrc")]
    pub thumbnail: Option<String>,
    /// A profile effect's animated layers.
    pub effects: serde_json::Value,
    /// A profile frame's pictures, and the card they're drawn for.
    pub layers: serde_json::Value,
    pub inner_width: Option<f32>,
    pub overflow_top: Option<f32>,
    pub overflow_bottom: Option<f32>,
    pub overflow_horizontal: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ShopPrice {
    pub country_prices: CountryPrices,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct CountryPrices {
    pub country_code: String,
    pub prices: Vec<Money>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Money {
    pub amount: u64,
    pub currency: String,
    pub exponent: u32,
}

impl Money {
    /// `display` as `locale` writes prices: "23,99 €" in French.
    pub fn display_in(&self, locale: &str) -> String {
        if locale != "fr" || self.currency == "discord_orb" {
            return self.display();
        }
        let sign = match self.currency.to_ascii_lowercase().as_str() {
            "eur" => "€".to_owned(),
            "usd" => "$".to_owned(),
            "gbp" => "£".to_owned(),
            c => c.to_uppercase(),
        };
        let digits: String = self.display().chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
        format!("{}\u{a0}{sign}", digits.replace('.', ","))
    }

    /// "£8.99", "$7.99", "8.99 PLN".
    pub fn display(&self) -> String {
        // No currency has more than a few decimals; 18 is what fits in a u64.
        let exponent = self.exponent.min(18);
        let div = 10u64.pow(exponent);
        let num = if exponent == 0 {
            self.amount.to_string()
        } else {
            format!("{}.{:0width$}", self.amount / div, self.amount % div, width = exponent as usize)
        };
        match self.currency.to_ascii_lowercase().as_str() {
            "usd" => format!("${num}"),
            "gbp" => format!("£{num}"),
            "eur" => format!("€{num}"),
            "jpy" => format!("¥{num}"),
            "discord_orb" => format!("{num} Orbs"),
            c => format!("{num} {}", c.to_uppercase()),
        }
    }
}

impl ShopProduct {
    fn price(&self, key: &str) -> Option<&Money> {
        self.prices.get(key)?.country_prices.prices.first()
    }

    /// Its description. A bundle's leaves a gap for what's in it.
    pub fn about(&self) -> String {
        let mut names: Vec<&str> = self.bundled_products.as_array().into_iter().flatten().filter_map(|p| p["name"].as_str()).collect();
        names.dedup();
        self.summary.replace("{joinedItems}", &names.join(", ")).trim().to_owned()
    }

    /// The product on show: the picked colour, or the product itself.
    pub fn shown(&self, variant: usize) -> &ShopProduct {
        self.variants.get(variant).or(self.variants.first()).unwrap_or(self)
    }

    /// A variant's colour as `[r, g, b]`.
    pub fn swatch(&self) -> Option<[u8; 3]> {
        let hex = self.variant_value.as_deref()?.trim_start_matches('#');
        let n = u32::from_str_radix(hex, 16).ok().filter(|_| hex.len() == 6)?;
        Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
    }

    pub fn regular_price(&self) -> Option<&Money> {
        self.price("0")
    }

    pub fn nitro_price(&self) -> Option<&Money> {
        self.price("4")
    }

    /// What a bundle takes off its products' prices, in whole percent (rounded, as Discord does).
    pub fn bundle_discount(&self) -> Option<u32> {
        let price = self.regular_price()?;
        let apart: Vec<Money> = self.bundled_products.as_array()?.iter().map(|p| ShopProduct::deserialize(p).ok()?.regular_price().cloned()).collect::<Option<_>>()?;
        if apart.iter().any(|m| m.currency != price.currency) {
            return None;
        }
        let sum: u64 = apart.iter().map(|m| m.amount).sum();
        (sum > price.amount).then(|| ((sum - price.amount) as f64 * 100.0 / sum as f64).round() as u32).filter(|p| *p > 0)
    }

    /// Picture to show on the card: decoration, nameplate or effect art.
    pub fn preview(&self) -> Option<(u8, String)> {
        self.items.iter().find_map(|i| i.preview().map(|u| (i.kind, u)))
    }
}

impl ShopItem {
    pub fn preview(&self) -> Option<String> {
        match self.kind {
            0 => self.asset.as_ref().map(|a| format!("{CDN}/avatar-decoration-presets/{a}.png?size=160&passthrough=false")),
            1 => self.thumbnail.clone(),
            2 => self.asset.as_ref().map(|a| {
                let a = if a.ends_with('/') { a.clone() } else { format!("{a}/") };
                format!("{CDN}/assets/collectibles/{a}static.png")
            }),
            _ => None,
        }
    }
}

// ---- Nitro --------------------------------------------------------------------

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Subscription {
    pub id: Id,
    /// 1 Nitro (premium).
    #[serde(rename = "type")]
    pub kind: u8,
    /// 1 active, 2 past due, 3 canceled, 4 ended, 5 inactive, 6 account hold.
    pub status: u8,
    pub current_period_start: Option<String>,
    pub current_period_end: Option<String>,
    pub canceled_at: Option<String>,
    pub created_at: Option<String>,
    pub items: Vec<SubscriptionItem>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SubscriptionItem {
    pub plan_id: Id,
    pub quantity: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_formats_like_discord() {
        let m = Money { amount: 899, currency: "gbp".into(), exponent: 2 };
        assert_eq!(m.display(), "£8.99");
        let m = Money { amount: 3099, currency: "usd".into(), exponent: 2 };
        assert_eq!(m.display(), "$30.99");
        let m = Money { amount: 905, currency: "pln".into(), exponent: 2 };
        assert_eq!(m.display(), "9.05 PLN");
        assert_eq!(m.display_in("fr"), "9,05\u{a0}PLN");
        let m = Money { amount: 2399, currency: "eur".into(), exponent: 2 };
        assert_eq!((m.display_in("fr"), m.display_in("en-US")), ("23,99\u{a0}€".into(), "€23.99".into()));
    }

    #[test]
    fn a_product_in_several_colours_shows_the_picked_one() {
        let p: ShopProduct = serde_json::from_value(serde_json::json!({ "sku_id": "1", "type": 2000, "variants": [
            { "sku_id": "2", "variant_label": "Red", "variant_value": "#ff0010", "type": 0 },
            { "sku_id": ["odd"], "type": "odd" },
            { "sku_id": "3", "variant_value": "red" },
        ] })).unwrap();
        assert_eq!((p.shown(0).sku_id, p.shown(1).sku_id, p.shown(9).sku_id), (Id(2), Id(3), Id(2)));
        assert_eq!((p.shown(0).swatch(), p.shown(1).swatch()), (Some([255, 0, 16]), None));
        let plain: ShopProduct = serde_json::from_value(serde_json::json!({ "sku_id": "4", "variants": null })).unwrap();
        assert_eq!(plain.shown(1).sku_id, Id(4));
    }

    #[test]
    fn the_shop_keeps_the_blocks_it_can_read() {
        let s: Shop = serde_json::from_value(serde_json::json!({ "categories": [], "shop_blocks": [
            { "type": 0, "name": "Halo", "summary": null, "logo_display_config": { "background_style": null, "desktop_max_height": 120 }, "ranked_sku_ids": ["7", "8"] },
            { "type": "odd" },
            { "type": 2, "ranked_sku_ids": null, "sorted_sku_ids": { "popular": ["9"], "recommended": null } },
        ] })).unwrap();
        assert_eq!(s.blocks.len(), 2);
        assert_eq!((s.blocks[0].ranked_sku_ids.as_deref(), s.blocks[1].sorted_sku_ids.as_ref().unwrap().popular.as_deref()), (Some(&[Id(7), Id(8)][..]), Some(&[Id(9)][..])));
        assert!(serde_json::from_value::<Shop>(serde_json::json!({ "categories": [] })).unwrap().blocks.is_empty());
    }

    #[test]
    fn a_bundle_names_what_is_in_it() {
        let p: ShopProduct = serde_json::from_value(serde_json::json!({ "summary": "{joinedItems}", "bundled_products": [{ "name": "Halo" }, { "name": "Wings" }, { "name": "Wings" }] })).unwrap();
        assert_eq!(p.about(), "Halo, Wings");
        assert_eq!(ShopProduct { summary: "{joinedItems}".into(), ..Default::default() }.about(), "");
    }

    #[test]
    fn a_bundle_says_what_it_saves() {
        let price = |n: u64| serde_json::json!({ "0": { "country_prices": { "prices": [{ "amount": n, "currency": "eur", "exponent": 2 }] } } });
        let bundle = |parts: serde_json::Value| -> ShopProduct { serde_json::from_value(serde_json::json!({ "prices": price(1599), "bundled_products": parts })).unwrap() };
        assert_eq!(bundle(serde_json::json!([{ "prices": price(899) }, { "prices": price(899) }])).bundle_discount(), Some(11));
        assert_eq!(bundle(serde_json::json!([{ "prices": price(899) }, { "prices": 3 }])).bundle_discount(), None);
        assert_eq!(bundle(serde_json::Value::Null).bundle_discount(), None);
    }

    #[test]
    fn quest_progress_and_task() {
        let q: Quest = serde_json::from_value(serde_json::json!({
            "id": "1",
            "config": { "task_config_v2": { "tasks": {
                "PLAY_ON_DESKTOP": { "type": "PLAY_ON_DESKTOP", "target": 900 },
                "PLAY_ON_XBOX": { "type": "PLAY_ON_XBOX", "target": 900 }
            }, "join_operator": "or" } },
            "user_status": { "enrolled_at": "2026-10-30T15:32:22+00:00", "progress": { "PLAY_ON_DESKTOP": { "value": 450 } } }
        }))
        .unwrap();
        assert_eq!(q.task().unwrap().kind, "PLAY_ON_DESKTOP");
        assert!(q.enrolled() && !q.completed());
        assert!((q.progress() - 0.5).abs() < 1e-6);
        assert!(!q.mobile_only());
    }
}
