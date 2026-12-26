//! The badge before a server's name in the channel list's header (and on
//! Discover's cards): Discord's "flower star" with an icon, picked and drawn
//! the way Discord web does it (its `GuildBadge` and the header's boost gem,
//! read 2026-12-11). The shapes are Discord's own SVG paths, rasterised once
//! per size and kept as a texture.

use crate::style::{bold_font, Theme};
use discord::model::Guild;
use eframe::egui::{self, Color32, Painter, Pos2, Rect, TextureHandle, TextureOptions, Ui};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// What Discord shows before a server's name.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum GuildBadge {
    Verified,
    Partnered,
    VerifiedPartnered,
    /// A Community server: a house in the star, Discord's purple-to-pink
    /// star once anyone boosts it.
    Community { boosted: bool },
    /// A Community server anyone can find in Discover: Discord's globe.
    Discoverable,
    /// Neither of those but boosted: the server's level as a gem
    /// (0 = boosts below Level 1).
    Boosted { tier: u8 },
}

/// The badge's size in the header (Discord: 18 px).
pub const SIZE: f32 = 18.0;

/// Who can join, as Discord's badge tooltip says it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Visibility {
    Public,
    InviteOnly,
    ApplyToJoin,
}

/// What Discord reads off a server for its badge (`getGuildTraits`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Traits {
    pub verified: bool,
    pub partnered: bool,
    pub community: bool,
    pub visibility: Visibility,
    /// Anyone boosts it (or it has a level).
    pub premium: bool,
    pub boosts: u32,
    pub tier: u8,
}

impl Traits {
    pub fn of(g: &Guild) -> Self {
        let has = |f: &str| g.features.as_ref().is_some_and(|fs| fs.iter().any(|x| x == f));
        let visibility = if has("COMMUNITY") && has("DISCOVERABLE") {
            Visibility::Public
        } else if has("MEMBER_VERIFICATION_MANUAL_APPROVAL") && has("MEMBER_VERIFICATION_GATE_ENABLED") {
            Visibility::ApplyToJoin
        } else {
            Visibility::InviteOnly
        };
        let (boosts, tier) = (g.premium_subscription_count.unwrap_or(0), g.premium_tier.unwrap_or(0));
        Self { verified: has("VERIFIED"), partnered: has("PARTNERED"), community: has("COMMUNITY"), visibility, premium: boosts > 0 || tier > 0, boosts, tier }
    }

    /// The badge the header shows, if any.
    pub fn badge(&self) -> Option<GuildBadge> {
        Some(match (self.verified, self.partnered) {
            (true, true) => GuildBadge::VerifiedPartnered,
            (true, false) => GuildBadge::Verified,
            (false, true) => GuildBadge::Partnered,
            _ if self.community && self.visibility == Visibility::Public => GuildBadge::Discoverable,
            _ if self.community => GuildBadge::Community { boosted: self.premium },
            _ if self.premium => GuildBadge::Boosted { tier: self.tier.min(3) },
            _ => return None,
        })
    }
}

/// Discord's FlowerStar (16 × 16, even-odd).
const STAR: &str = "M16.68 8C16.68 8.81 16.1 9.42 15.58 9.95C15.29 10.26 14.99 10.57 14.88 10.85C14.77 11.1 14.76 11.52 14.76 11.93C14.75 12.68 14.73 13.54 14.14 14.14C13.54 14.73 12.68 14.75 11.93 14.76C11.52 14.76 11.1 14.77 10.85 14.88C10.57 14.99 10.26 15.29 9.95 15.58C9.42 16.1 8.81 16.68 8 16.68C7.19 16.68 6.58 16.1 6.05 15.58C5.74 15.29 5.43 14.99 5.15 14.88C4.9 14.77 4.48 14.76 4.07 14.76C3.32 14.75 2.46 14.73 1.86 14.14C1.27 13.54 1.25 12.68 1.24 11.93C1.24 11.52 1.23 11.1 1.12 10.85C1.01 10.57 0.71 10.26 0.42 9.95C-0.1 9.42 -0.68 8.81 -0.68 8C-0.68 7.19 -0.1 6.58 0.42 6.05C0.71 5.74 1.01 5.43 1.12 5.15C1.23 4.9 1.24 4.48 1.24 4.07C1.25 3.32 1.27 2.46 1.86 1.86C2.46 1.27 3.32 1.25 4.07 1.24C4.48 1.24 4.9 1.23 5.15 1.12C5.43 1.01 5.74 0.71 6.05 0.42C6.58 -0.1 7.19 -0.68 8 -0.68C8.81 -0.68 9.42 -0.1 9.95 0.42C10.26 0.71 10.57 1.01 10.85 1.12C11.1 1.23 11.52 1.24 11.93 1.24C12.68 1.25 13.54 1.27 14.14 1.86C14.73 2.46 14.75 3.32 14.76 4.07C14.76 4.48 14.77 4.9 14.88 5.15C14.99 5.43 15.29 5.74 15.58 6.05C16.1 6.58 16.68 7.19 16.68 8Z";
/// HomeIcon (24 × 24): a Community server.
const HOUSE: &str = "M21.9 11.18V21.08C21.9 21.53 21.53 21.9 21.08 21.9H15.3C14.84 21.9 14.48 21.53 14.48 21.08V15.71C14.48 15.48 14.29 15.3 14.06 15.3H9.94C9.71 15.3 9.52 15.48 9.52 15.71V21.08C9.52 21.53 9.16 21.9 8.7 21.9H2.92C2.47 21.9 2.1 21.53 2.1 21.08V11.18C2.1 10.74 2.27 10.32 2.58 10.01L10.83 1.76C11.48 1.11 12.52 1.11 13.17 1.76L21.42 10.01C21.73 10.32 21.9 10.74 21.9 11.18Z";
/// CheckmarkSmallIcon (24 × 24, even-odd): verified.
const CHECK: &str = "M22.78 7.1 9.58 20.3C9.34 20.53 9.03 20.66 8.7 20.66C8.37 20.66 8.05 20.53 7.82 20.3L2.05 14.53C1.56 14.04 1.56 13.26 2.05 12.77C2.53 12.29 3.32 12.29 3.8 12.77L8.7 17.67L21.02 5.35C21.51 4.87 22.29 4.87 22.78 5.35C23.26 5.83 23.26 6.62 22.78 7.1L22.78 7.1Z";
/// The partner handshake (16 × 16).
const PARTNER: &str = "M15.42 6.82 13.92 3.82C13.69 3.36 13.12 3.17 12.66 3.4L11.2 4.13L8.12 3.32C8.04 3.3 7.96 3.3 7.88 3.32L4.8 4.13L3.34 3.4C2.88 3.17 2.31 3.36 2.08 3.82L0.58 6.82C0.35 7.28 0.54 7.85 1 8.08L2.59 8.87L5.85 11.2C5.89 11.24 5.95 11.26 6.01 11.28L9.77 12.22C9.93 12.26 10.1 12.21 10.21 12.09L12.56 9.74L13.45 8.86L15 8.08C15.46 7.85 15.65 7.28 15.42 6.82ZM12.2 8.78 10.17 7.16C9.99 7.01 9.72 7.03 9.55 7.2C8.5 8.25 7.33 8.12 6.59 7.65L9.13 5.18H11L12.6 8.38L12.2 8.78ZM9.74 11.24 6.32 10.39 3.43 8.32 5.08 5.03 8 4.26 8.58 4.41 5.93 6.97 5.93 6.98C5.73 7.18 5.63 7.46 5.66 7.75C5.69 8.03 5.85 8.28 6.09 8.44C7.29 9.21 8.75 9.08 9.9 8.14L11.53 9.45L9.74 11.24ZM8.22 13.28C8.17 13.49 7.98 13.64 7.77 13.64C7.73 13.64 7.69 13.64 7.65 13.63L5.2 13.01C5.15 13 5.09 12.97 5.04 12.94L3.5 11.83C3.3 11.68 3.26 11.4 3.4 11.19C3.55 10.99 3.83 10.93 4.04 11.07L5.52 12.12L7.88 12.71C8.13 12.78 8.29 13.03 8.22 13.28Z";
/// ExperimentalWebBadgeIcon (24 × 24): its own star, then the globe.
const WEB_STAR: &str = "M25.02 12C25.02 13.21 24.15 14.12 23.38 14.93C22.94 15.39 22.48 15.86 22.31 16.27C22.16 16.65 22.15 17.28 22.14 17.89C22.12 19.03 22.1 20.31 21.21 21.21C20.31 22.1 19.03 22.12 17.89 22.14C17.28 22.15 16.65 22.16 16.27 22.31C15.86 22.48 15.39 22.94 14.93 23.38C14.12 24.15 13.21 25.02 12 25.02C10.79 25.02 9.88 24.15 9.07 23.38C8.61 22.94 8.14 22.48 7.73 22.31C7.35 22.16 6.72 22.15 6.11 22.14C4.97 22.12 3.69 22.1 2.79 21.21C1.9 20.31 1.88 19.03 1.86 17.89C1.85 17.28 1.84 16.65 1.69 16.27C1.52 15.86 1.06 15.39 0.62 14.93C-0.15 14.12 -1.02 13.21 -1.02 12C-1.02 10.79 -0.15 9.88 0.62 9.07C1.06 8.61 1.52 8.14 1.69 7.73C1.84 7.35 1.85 6.72 1.86 6.11C1.88 4.97 1.9 3.69 2.79 2.79C3.69 1.9 4.97 1.88 6.11 1.86C6.72 1.85 7.35 1.84 7.73 1.69C8.14 1.52 8.61 1.06 9.07 0.62C9.88 -0.15 10.79 -1.02 12 -1.02C13.21 -1.02 14.12 -0.15 14.93 0.62C15.39 1.06 15.86 1.52 16.27 1.69C16.65 1.84 17.28 1.85 17.89 1.86C19.03 1.88 20.31 1.9 21.21 2.79C22.1 3.69 22.12 4.97 22.14 6.11C22.15 6.72 22.16 7.35 22.31 7.73C22.48 8.14 22.94 8.61 23.38 9.07C24.15 9.88 25.02 10.79 25.02 12Z";
const WEB_GLOBE: &str = "M12 4.71C7.97 4.71 4.71 7.97 4.71 12C4.71 16.03 7.97 19.29 12 19.29C16.03 19.29 19.29 16.03 19.29 12C19.29 7.98 16.02 4.71 12 4.71ZM17.61 11.19H15.48C15.37 9.6 14.88 8.06 14.04 6.71C15.95 7.45 17.31 9.16 17.61 11.19ZM12 17.33C11.37 16.6 10.35 15.1 10.15 12.81H13.86C13.75 14.07 13.36 15.29 12.7 16.37C12.49 16.71 12.26 17.03 12 17.33ZM10.15 11.19C10.25 9.93 10.64 8.71 11.3 7.63C11.51 7.29 11.74 6.97 12 6.67C12.63 7.4 13.65 8.9 13.85 11.19H10.15ZM9.96 6.71C9.12 8.06 8.63 9.6 8.52 11.19H6.39C6.69 9.16 8.05 7.45 9.96 6.71ZM6.39 12.81H8.52C8.63 14.4 9.12 15.94 9.96 17.29C8.05 16.55 6.69 14.84 6.39 12.81ZM14.04 17.29C14.88 15.94 15.37 14.4 15.48 12.81H17.61C17.31 14.84 15.95 16.55 14.04 17.29Z";
/// BoostTier1/2/3SimpleIcon (24 × 24): Level 1 (and below, even-odd), 2, 3.
const GEM_1: &str = "M15.15 23.25C15.15 24 14.55 24.6 13.8 24.6H10.2C9.45 24.6 8.85 24 8.85 23.25C8.85 22.5 9.45 21.9 10.2 21.9H13.8C14.55 21.9 15.15 22.5 15.15 23.25ZM12 10.65C12.99 10.65 13.8 9.84 13.8 8.85C13.8 7.86 12.99 7.05 12 7.05C11.01 7.05 10.2 7.86 10.2 8.85C10.2 9.84 11.01 10.65 12 10.65ZM23.2 15.23 21.81 21.49C21.64 22.25 21.09 22.87 20.36 23.12C20.12 23.21 19.86 23.25 19.6 23.25C19.1 23.25 18.62 23.08 18.22 22.77L15.28 20.55H8.72L5.78 22.77C5.38 23.08 4.9 23.25 4.39 23.25C4.14 23.25 3.88 23.21 3.64 23.12C2.91 22.86 2.36 22.25 2.19 21.49L0.8 15.23C0.65 14.55 0.83 13.84 1.27 13.3L4.4 9.54C4.52 8.14 4.85 6.75 5.37 5.44C6.87 1.7 9.54 -0.64 10.62 -1.48C11.43 -2.11 12.57 -2.11 13.38 -1.48C14.46 -0.64 17.13 1.7 18.63 5.44C19.15 6.75 19.48 8.14 19.6 9.54L22.73 13.3C23.17 13.84 23.35 14.55 23.2 15.23ZM9.05 17.85H14.95C17.14 13.83 17.54 10 16.12 6.44C14.97 3.56 12.92 1.64 12 0.88C11.08 1.64 9.03 3.56 7.88 6.44C6.46 10 6.86 13.83 9.05 17.85ZM6.51 18.83C5.62 17.16 4.98 15.37 4.61 13.51L3.49 14.86L4.68 20.22L6.51 18.83ZM20.51 14.86 19.39 13.51C19.02 15.37 18.38 17.16 17.48 18.83L19.32 20.22L20.51 14.86Z";
const GEM_2: &str = "M14.7 22.8C14.7 23.3 14.3 23.7 13.8 23.7H10.2C9.7 23.7 9.3 23.3 9.3 22.8C9.3 22.3 9.7 21.9 10.2 21.9H13.8C14.3 21.9 14.7 22.3 14.7 22.8ZM22.76 15.13 21.37 21.39C21.23 21.99 20.8 22.49 20.21 22.69C19.63 22.9 18.98 22.8 18.5 22.41L15.43 20.1H8.57L5.5 22.41C5.02 22.8 4.37 22.9 3.79 22.69C3.2 22.49 2.77 21.99 2.63 21.39L1.24 15.13C1.12 14.59 1.26 14.02 1.62 13.59L4.83 9.73C4.94 8.32 5.26 6.93 5.79 5.61C7.24 1.97 9.84 -0.31 10.9 -1.12C11.55 -1.63 12.45 -1.63 13.1 -1.12C14.15 -0.31 16.76 1.97 18.21 5.61C18.74 6.93 19.06 8.32 19.17 9.73L22.38 13.59C22.74 14.02 22.88 14.59 22.76 15.13ZM7.09 18.96Q5.28 15.66 4.89 12.47L3 14.74L4.39 21L4.41 20.99L7.09 18.96ZM13.35 8.85C13.35 8.1 12.75 7.5 12 7.5C11.25 7.5 10.65 8.1 10.65 8.85C10.65 9.6 11.25 10.2 12 10.2C12.75 10.2 13.35 9.6 13.35 8.85ZM21 14.74 19.11 12.47Q18.72 15.65 16.91 18.96L19.59 20.98L19.61 21L21 14.74Z";
const GEM_3: &str = "M9.06 19.1C8.55 20.21 6.86 22.8 2.1 22.8C1.6 22.8 1.2 22.4 1.2 21.9C1.2 17.14 3.79 15.45 4.9 14.94C5.35 14.74 5.88 14.94 6.09 15.39C6.3 15.84 6.1 16.37 5.64 16.58C4.92 16.91 3.32 17.97 3.04 20.96C6.03 20.68 7.09 19.08 7.42 18.36C7.63 17.9 8.16 17.7 8.61 17.91C9.06 18.12 9.26 18.65 9.06 19.1ZM22.78 2.9C22.73 2 22 1.27 21.1 1.22C19.68 1.13 16.06 1.26 13.06 4.26L7.5 9.83C7.15 10.18 6.58 10.18 6.23 9.83C5.87 9.48 5.87 8.91 6.23 8.56L9.21 5.57C9.34 5.44 9.38 5.25 9.31 5.08C9.24 4.91 9.08 4.8 8.9 4.8H5.96C5.49 4.8 5.03 4.99 4.69 5.33L0.83 9.19C0.35 9.67 0.18 10.38 0.39 11.03C0.61 11.68 1.17 12.15 1.85 12.24L6.18 12.85L11.15 17.82L11.75 22.15C11.85 22.83 12.32 23.39 12.97 23.6C13.15 23.67 13.35 23.7 13.54 23.7C14.02 23.7 14.48 23.51 14.81 23.17L18.67 19.31C19.01 18.97 19.2 18.51 19.2 18.04V15.1C19.2 14.92 19.09 14.76 18.92 14.69C18.75 14.62 18.56 14.66 18.43 14.79L15.44 17.77C15.27 17.95 15.02 18.05 14.77 18.04C14.52 18.03 14.29 17.92 14.13 17.73C13.82 17.36 13.85 16.81 14.19 16.48L19.74 10.94C22.74 7.93 22.87 4.32 22.78 2.9V2.9Z";

/// Discord's colours for the badges (its raw palette).
const GREEN_360: &str = "#23a55a";
const BRAND_500: &str = "#6d4aff";
const PRIMARY_500: &str = "#4e5058";
/// PREMIUM_GUILD_BADGE_V2_BACKGROUND: PREMIUM_TIER_2_PURPLE to _PINK at 45°.
const BOOSTED_STAR: &str = r##"<defs><linearGradient id="b" gradientTransform="rotate(45)"><stop offset="0" stop-color="#b473f5"/><stop offset="1" stop-color="#e292aa"/></linearGradient></defs>"##;

/// How a badge looks in one theme: what sets its texture apart.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Look {
    badge: GuildBadge,
    light: bool,
    /// Discord's --icon-muted (a boosted server's star).
    muted: [u8; 3],
    /// Over the server's banner (a boosted server's star turns white).
    banner: bool,
}

fn css(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

fn path(d: &str, fill: &str, evenodd: bool) -> String {
    format!(r#"<path fill="{fill}"{} d="{d}"/>"#, if evenodd { r#" fill-rule="evenodd""# } else { "" })
}

/// `inner` (paths in a `view` × `view` box) centred in the star at `size` px,
/// as Discord's FlowerStar centres its child.
fn centred(size: f32, view: f32, inner: &str) -> String {
    let at = (SIZE - size) / 2.0;
    format!(r#"<g transform="translate({at} {at}) scale({})">{inner}</g>"#, size / view)
}

impl Look {
    /// The badge as an SVG, SIZE × SIZE (Discord's markup for it).
    fn svg(&self) -> String {
        let star = |fill: &str| format!(r#"<path transform="scale({})" fill="{fill}" fill-rule="evenodd" d="{STAR}"/>"#, SIZE / 16.0);
        // Discord: icons take 3/4 of the star, the house 2 px less.
        let icon = (0.75 * SIZE).floor();
        let body = match self.badge {
            GuildBadge::Verified | GuildBadge::VerifiedPartnered => star(GREEN_360) + &centred(icon, 24.0, &path(CHECK, "#fff", true)),
            GuildBadge::Partnered => star(BRAND_500) + &centred(icon, 16.0, &path(PARTNER, "#fff", false)),
            GuildBadge::Community { boosted } => {
                let (fill, fg) = match (boosted, self.light) {
                    (true, _) => ("url(#b)", "#fff"),
                    (false, false) => ("#fff", PRIMARY_500),
                    (false, true) => (PRIMARY_500, "#fff"),
                };
                star(fill) + &centred(icon - 2.0, 24.0, &path(HOUSE, fg, false))
            }
            GuildBadge::Discoverable => {
                // BADGE_INVERTED_BACKGROUND / _TEXT: white and black, the other way round in Light.
                let (bg, fg) = if self.light { ("#000", "#fff") } else { ("#fff", "#000") };
                let globe = path(WEB_GLOBE, fg, false);
                centred(SIZE, 24.0, &(path(WEB_STAR, bg, false) + &globe))
            }
            GuildBadge::Boosted { tier } => {
                // The star in --icon-muted (white over a banner); the gem
                // 20 % white below Level 1, white, or pink at Level 3.
                let back = if self.banner { "#fff".to_string() } else { css(Color32::from_rgb(self.muted[0], self.muted[1], self.muted[2])) };
                let gem_fill = match tier {
                    0 => r#"#fff" fill-opacity="0.2"#,
                    3 => "#ff73fa",
                    _ => "#fff",
                };
                let gem = match tier {
                    2 => path(GEM_2, gem_fill, false),
                    3 => path(GEM_3, gem_fill, false),
                    _ => path(GEM_1, gem_fill, false),
                };
                star(&back) + &centred(12.0, 24.0, &gem)
            }
        };
        let defs = if self.badge == (GuildBadge::Community { boosted: true }) { BOOSTED_STAR } else { "" };
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{SIZE}" height="{SIZE}" viewBox="0 0 {SIZE} {SIZE}">{defs}{body}</svg>"#)
    }
}

/// The badges' textures, by what they show and their size in pixels.
#[derive(Clone, Default)]
struct Cache(Arc<Mutex<HashMap<(String, u32), TextureHandle>>>);

/// Paint the SVG `svg` makes (once per `key` and size) filling `rect`.
fn paint_svg(p: &Painter, key: &str, rect: Rect, svg: impl FnOnce() -> String) {
    if !p.clip_rect().intersects(rect) {
        return;
    }
    let ctx = p.ctx();
    let px = (rect.width() * ctx.pixels_per_point()).round().max(1.0) as u32;
    let cache: Cache = ctx.data_mut(|d| d.get_temp_mut_or_default::<Cache>(egui::Id::new("guild_badge_textures")).clone());
    let Ok(mut textures) = cache.0.lock() else { return };
    let tex = match textures.get(&(key.to_string(), px)) {
        Some(t) => t.clone(),
        None => {
            let image = match egui_extras::image::load_svg_bytes_with_size(svg().as_bytes(), Some(egui::SizeHint::Size(px, px))) {
                Ok(i) => i,
                Err(e) => {
                    log::warn!("guild badge {key}: {e}");
                    return;
                }
            };
            let tex = ctx.load_texture(format!("guild-badge-{key}-{px}"), image, TextureOptions::LINEAR);
            textures.insert((key.to_string(), px), tex.clone());
            tex
        }
    };
    drop(textures);
    p.image(tex.id(), rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
}

/// Paint `badge` centred on `c`, SIZE points across, as `t` shows it
/// (`banner`: over the server's banner).
pub fn paint(p: &Painter, t: &Theme, c: Pos2, badge: GuildBadge, banner: bool) {
    let muted = t.text_muted;
    let look = Look { badge, light: t.light, muted: [muted.r(), muted.g(), muted.b()], banner: banner && matches!(badge, GuildBadge::Boosted { .. }) };
    // (On whole pixels, so its edges stay as sharp as they were drawn.)
    let rect = p.round_rect_to_pixels(Rect::from_center_size(c, egui::vec2(SIZE, SIZE)));
    paint_svg(p, &format!("{look:?}"), rect, || look.svg());
}

/// What the badge's tooltip says (Discord's `getTooltipContent`).
pub struct Tip {
    pub title: String,
    pub subtitle: Option<&'static str>,
    pub description: Option<&'static str>,
}

pub fn tip(traits: &Traits, badge: GuildBadge) -> Tip {
    use crate::i18n::tr;
    let joins = match traits.visibility {
        Visibility::Public => "Anyone can join this server.",
        Visibility::ApplyToJoin => "People must submit an application to join.",
        Visibility::InviteOnly => "People with an invite link can join.",
    };
    let kind = if traits.visibility == Visibility::Public { "Discoverable Server" } else { "Community Server" };
    let (title, subtitle, description) = match badge {
        GuildBadge::Verified => (tr(kind).to_string(), Some("Verified"), Some(joins)),
        GuildBadge::Partnered => (tr(kind).to_string(), Some("Discord Partner"), Some(joins)),
        GuildBadge::VerifiedPartnered => (tr(kind).to_string(), Some("Verified & Partnered"), Some(joins)),
        GuildBadge::Community { .. } => (tr("Community Server").to_string(), None, Some(joins)),
        GuildBadge::Discoverable => (tr("Discoverable Server").to_string(), None, Some("Anyone can join this server.")),
        GuildBadge::Boosted { tier } => (tr(level(tier)).to_string(), None, None),
    };
    Tip { title, subtitle, description }
}

/// A server's level as Discord names it.
fn level(tier: u8) -> &'static str {
    match tier {
        0 => "No Level",
        1 => "Level 1",
        2 => "Level 2",
        _ => "Level 3",
    }
}

/// The badge's tooltip, laid out like Discord's: centred lines in 12 px,
/// then (for a boosted Community or verified server) the level and its
/// Boosts on Discord's purple-to-pink footer.
pub fn tooltip(ui: &mut Ui, t: &Theme, traits: &Traits, badge: GuildBadge) {
    use crate::i18n::{tr, trf};
    use egui::{Align, Layout, RichText};
    let tip = tip(traits, badge);
    ui.set_max_width(220.0);
    ui.with_layout(Layout::top_down(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new(&tip.title).font(bold_font(12.0)).color(t.header_primary));
        for line in [tip.subtitle, tip.description].into_iter().flatten() {
            ui.label(RichText::new(tr(line)).font(crate::style::medium(12.0)).color(t.text_muted));
        }
        if let GuildBadge::Boosted { .. } = badge {
            ui.label(RichText::new(trf("{n} Boosts", &[("n", &traits.boosts)])).font(crate::style::medium(12.0)).color(t.text_muted));
        }
    });
    if traits.premium && !matches!(badge, GuildBadge::Boosted { .. }) {
        footer(ui, t, traits);
    }
}

/// [`tooltip`] where Discord puts it: under the badge, centred on it.
pub fn tooltip_below(ui: &Ui, badge_rect: Rect, t: &Theme, traits: &Traits, badge: GuildBadge) {
    egui::Area::new(egui::Id::new("guild_badge_tooltip"))
        .order(egui::Order::Tooltip)
        .pivot(egui::Align2::CENTER_TOP)
        .fixed_pos(egui::pos2(badge_rect.center().x, badge_rect.bottom() + 8.0))
        .constrain(true)
        .interactable(false)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| tooltip(ui, t, traits, badge));
        });
}

/// Discord's purple-to-pink footer under a boosted server's badge tooltip,
/// edge to edge: the gem and the level | the Boosts, split by a hairline.
fn footer(ui: &mut Ui, t: &Theme, traits: &Traits) {
    use crate::i18n::{tr, trf};
    let margin = ui.style().spacing.menu_margin;
    ui.add_space(margin.bottom);
    let (row, _) = ui.allocate_exact_size(egui::vec2(ui.min_rect().width(), 26.0), egui::Sense::hover());
    let row = Rect::from_min_max(egui::pos2(row.left() - margin.left, row.top()), egui::pos2(row.right() + margin.right, row.bottom() + margin.bottom));
    let r = ui.visuals().window_rounding;
    let mut mesh = egui::Mesh::default();
    egui::epaint::Tessellator::new(ui.ctx().pixels_per_point(), Default::default(), [1, 1], Vec::new())
        .tessellate_shape(egui::Shape::rect_filled(row, egui::Rounding { nw: 0.0, ne: 0.0, sw: r.sw, se: r.se }, Color32::WHITE), &mut mesh);
    // (90°: purple on the left, pink on the right.)
    let (purple, pink) = (Color32::from_rgb(0xb4, 0x73, 0xf5), Color32::from_rgb(0xe2, 0x92, 0xaa));
    for v in &mut mesh.vertices {
        let k = ((v.pos.x - row.left()) / row.width()).clamp(0.0, 1.0);
        v.color = purple.lerp_to_gamma(pink, k).gamma_multiply(v.color.a() as f32 / 255.0);
    }
    let p = ui.painter().with_clip_rect(row.expand(1.0));
    p.add(egui::Shape::mesh(mesh));
    p.line_segment([egui::pos2(row.center().x, row.top()), egui::pos2(row.center().x, row.bottom())], egui::Stroke::new(1.0_f32, t.surface_high));
    let font = bold_font(12.0);
    let left = Rect::from_min_max(row.min, egui::pos2(row.center().x, row.max.y));
    let label = p.layout_no_wrap(tr(level(traits.tier)).to_string(), font.clone(), Color32::WHITE);
    // The 18 px gem, 4 px pulled in and 2 px down (Discord's .gemIcon).
    let gem = 18.0;
    let x = left.center().x - (gem - 4.0 + label.size().x) / 2.0;
    paint_svg(&p, "tooltip-gem", Rect::from_min_size(egui::pos2(x, left.center().y - gem / 2.0 + 2.0), egui::vec2(gem, gem)), gem_svg);
    p.galley(egui::pos2(x + gem - 4.0, left.center().y - label.size().y / 2.0), label, Color32::WHITE);
    let right = Rect::from_min_max(egui::pos2(row.center().x, row.min.y), row.max);
    let boosts = p.layout_no_wrap(trf("{n} Boosts", &[("n", &traits.boosts)]), font, Color32::WHITE);
    p.galley(right.center() - boosts.size() / 2.0, boosts, Color32::WHITE);
    ui.add_space(-margin.bottom);
}

/// The footer's rocket, in white.
fn gem_svg() -> String {
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24"><path fill="#fff" d="{GEM_2}"/></svg>"##)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn traits(features: &[&str], boosts: u32, tier: u8) -> Traits {
        let g = Guild {
            features: Some(features.iter().map(|f| f.to_string()).collect()),
            premium_subscription_count: Some(boosts),
            premium_tier: Some(tier),
            ..Default::default()
        };
        Traits::of(&g)
    }

    /// Discord's order: verified and partnered first, then Community
    /// (Discoverable when anyone can join), then a boosted server's gem.
    #[test]
    fn badges_follow_discord() {
        assert_eq!(traits(&["VERIFIED", "PARTNERED", "COMMUNITY"], 0, 0).badge(), Some(GuildBadge::VerifiedPartnered));
        assert_eq!(traits(&["VERIFIED", "COMMUNITY", "DISCOVERABLE"], 9, 2).badge(), Some(GuildBadge::Verified));
        assert_eq!(traits(&["PARTNERED"], 0, 0).badge(), Some(GuildBadge::Partnered));
        assert_eq!(traits(&["COMMUNITY", "DISCOVERABLE"], 0, 0).badge(), Some(GuildBadge::Discoverable));
        assert_eq!(traits(&["COMMUNITY"], 0, 0).badge(), Some(GuildBadge::Community { boosted: false }));
        assert_eq!(traits(&["COMMUNITY"], 1, 0).badge(), Some(GuildBadge::Community { boosted: true }));
        assert_eq!(traits(&[], 3, 1).badge(), Some(GuildBadge::Boosted { tier: 1 }));
        assert_eq!(traits(&["NEWS"], 0, 0).badge(), None);
        // Discoverable alone (no Community) doesn't count as public.
        assert_eq!(traits(&["DISCOVERABLE"], 0, 0).badge(), None);
        let apply = traits(&["COMMUNITY", "MEMBER_VERIFICATION_MANUAL_APPROVAL", "MEMBER_VERIFICATION_GATE_ENABLED"], 0, 0);
        assert_eq!(apply.visibility, Visibility::ApplyToJoin);
        assert_eq!(tip(&apply, apply.badge().unwrap()).description, Some("People must submit an application to join."));
    }

    /// Every badge is an SVG resvg draws, in both themes, with something
    /// opaque in its middle (the icon or the star around it).
    #[test]
    fn every_badge_rasterises() {
        let all = [
            GuildBadge::Verified,
            GuildBadge::Partnered,
            GuildBadge::VerifiedPartnered,
            GuildBadge::Community { boosted: false },
            GuildBadge::Community { boosted: true },
            GuildBadge::Discoverable,
            GuildBadge::Boosted { tier: 0 },
            GuildBadge::Boosted { tier: 2 },
            GuildBadge::Boosted { tier: 3 },
        ];
        for badge in all {
            for light in [false, true] {
                let look = Look { badge, light, muted: [0x96, 0x97, 0x9e], banner: false };
                let img = egui_extras::image::load_svg_bytes_with_size(look.svg().as_bytes(), Some(egui::SizeHint::Size(36, 36))).unwrap_or_else(|e| panic!("{badge:?}: {e}"));
                assert_eq!(img.size, [36, 36]);
                let opaque = img.pixels.iter().filter(|p| p.a() > 250).count();
                assert!(opaque > 36 * 36 / 3, "{badge:?} light {light}: {opaque} opaque pixels");
                // The corners are outside the star.
                assert_eq!(img.pixels[0].a(), 0, "{badge:?}");
            }
        }
    }

    /// Dark themes: a white star with a grey house; Light: the other way round.
    #[test]
    fn community_badge_colours() {
        let centre = |light: bool| {
            let look = Look { badge: GuildBadge::Community { boosted: false }, light, muted: [0; 3], banner: false };
            let img = egui_extras::image::load_svg_bytes_with_size(look.svg().as_bytes(), Some(egui::SizeHint::Size(18, 18))).unwrap();
            // Inside the star, beside the house: (2, 9); the house's wall: (9, 7).
            (img.pixels[9 * 18 + 2], img.pixels[7 * 18 + 9])
        };
        let (star, house) = centre(false);
        assert_eq!((star.r(), star.g(), star.b()), (255, 255, 255));
        assert_eq!((house.r(), house.g(), house.b()), (0x4e, 0x50, 0x58));
        let (star, house) = centre(true);
        assert_eq!((star.r(), star.g(), star.b()), (0x4e, 0x50, 0x58));
        assert_eq!((house.r(), house.g(), house.b()), (255, 255, 255));
    }
}
