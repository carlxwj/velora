//! Home → Shop, laid out as Discord web's (its modules and CSS, read
//! 2026-12-27): Featured (a collection's hero, shelves, "Find your style"),
//! Browse (the collections, or a search with its filters), the Orbs Shop and
//! the games' own shops. Buying happens on discord.com.

mod item;

use super::button::{Button, Look, Size};
use super::profile::my_profile::TAB_WISHLIST;
use super::store::{loading_or_error, page_header, try_again, StoreAction};
use super::{paint_avatar, paint_cover_at, paint_icon};
use crate::app::Velora;
use crate::features::StorePage;
use crate::i18n::{tr, trf};
use crate::style::{bold_font, icon, icon_font, medium, overlay, Theme};
use discord::commerce::{Money, Shop, ShopBlock, ShopCategory, ShopProduct};
use discord::Id;
use eframe::egui::{
    self, pos2, vec2, Align2, CentralPanel, Color32, CursorIcon, FontId, Frame, Margin, Order, Rect, Rounding, Sense, SidePanel, Stroke, Ui, UiBuilder,
};
use std::collections::{HashMap, HashSet};

/// Discord's column: four 252 px cards, 24 px apart.
const COLUMN: f32 = 1080.0;
const CARD_MIN: f32 = 246.0;
const CARD_H: f32 = 246.0;
const GAP: f32 = 24.0;
/// Browse without a filter: collections to a page.
const COLLECTIONS: usize = 5;
/// "Find your style" grows by this much, up to three times.
const FEED_STEP: usize = 12;
const FEED_MAX: usize = 36;

/// The Shop's search field, as Discord's `item_types`, in its filters' order.
const KINDS: [(&str, &str); 5] = [
    ("AVATAR_DECORATION", "Avatar Decorations"),
    ("NAMEPLATE", "Nameplates"),
    ("PROFILE_EFFECT", "Profile Effects"),
    ("PROFILE_FRAME", "Profile Frames"),
    ("BUNDLE", "Bundles"),
];

const COLORS: [(&str, u32); 10] = [
    ("PURPLE", 0x9b59b6),
    ("BLUE", 0x3498db),
    ("GREEN", 0x2ecc71),
    ("BROWN", 0xa0522d),
    ("YELLOW", 0xf1c40f),
    ("ORANGE", 0xe67e22),
    ("RED", 0xe74c3c),
    ("PINK", 0xec407a),
    ("WHITE", 0xffffff),
    ("BLACK", 0x262626),
];

type Paths = &'static [(bool, &'static str)];

/// The themes: Discord's name, the label, the icon.
const THEMES: [(&str, &str, Paths); 10] = [
    ("ANIME", "Anime", &[(false, "M20.97 2.61C20.53 2.31 19.97 2.24 19.47 2.44C18.06 2.99 15.21 3.91 12 3.91C8.79 3.91 5.94 2.99 4.52 2.44C4.03 2.24 3.47 2.31 3.03 2.61C2.59 2.91 2.33 3.41 2.33 3.94V9.56C2.33 13.17 3.3 16.58 5.07 19.15C6.9 21.81 9.36 23.28 12 23.28C14.64 23.28 17.1 21.81 18.93 19.15C20.7 16.58 21.67 13.17 21.67 9.56V3.94C21.67 3.41 21.41 2.91 20.97 2.61ZM6.96 12.54C6.67 12.87 6.15 12.9 5.82 12.6C5.49 12.31 5.46 11.8 5.75 11.46C6.33 10.82 7.38 10.39 8.37 10.39C9.36 10.39 10.41 10.82 10.99 11.46C11.29 11.8 11.26 12.31 10.93 12.6C10.59 12.9 10.08 12.87 9.78 12.54C9.51 12.23 8.89 12 8.37 12C7.85 12 7.23 12.24 6.96 12.54ZM16.08 17.36C15.07 18.56 13.58 19.25 12 19.25C10.43 19.25 8.94 18.56 7.93 17.36C7.72 17.14 7.65 16.83 7.74 16.55C7.84 16.26 8.08 16.05 8.38 16C8.67 15.96 8.97 16.07 9.15 16.31C9.86 17.16 10.9 17.64 12 17.64C13.1 17.64 14.14 17.16 14.85 16.31C15.14 15.97 15.65 15.93 15.99 16.22C16.32 16.51 16.36 17.02 16.08 17.36H16.08ZM18.18 12.6C17.85 12.9 17.34 12.87 17.04 12.54C16.77 12.24 16.15 12 15.63 12C15.11 12 14.49 12.24 14.22 12.54C13.92 12.88 13.41 12.91 13.07 12.61C12.74 12.31 12.71 11.8 13.01 11.46C13.58 10.82 14.63 10.39 15.63 10.39C16.62 10.39 17.67 10.82 18.25 11.46C18.39 11.62 18.46 11.83 18.45 12.05C18.44 12.26 18.34 12.46 18.18 12.6Z")]),
    ("GAMING", "Gaming", &[(false, "M23.23 16.3C23.23 16.3 23.23 16.29 23.23 16.29L21.69 8.37C21.69 8.37 21.69 8.36 21.69 8.36C21.2 5.68 18.86 3.73 16.14 3.73H7.85C5.12 3.73 2.78 5.69 2.31 8.38L0.77 16.29C0.77 16.29 0.77 16.3 0.77 16.3C0.52 17.76 1.23 19.21 2.54 19.89C3.85 20.57 5.45 20.33 6.5 19.28L6.53 19.25L10.26 15.01H13.74L17.47 19.25C17.49 19.26 17.5 19.27 17.51 19.28C18.14 19.92 19 20.27 19.9 20.27C20.9 20.27 21.85 19.83 22.49 19.06C23.13 18.3 23.4 17.29 23.23 16.3H23.23ZM9.74 10.5H8.99V11.25C8.99 11.66 8.65 12 8.24 12C7.82 12 7.49 11.66 7.49 11.25V10.5H6.73C6.32 10.5 5.98 10.16 5.98 9.74C5.98 9.33 6.32 8.99 6.73 8.99H7.49V8.24C7.49 7.82 7.82 7.49 8.24 7.49C8.65 7.49 8.99 7.82 8.99 8.24V8.99H9.74C10.16 8.99 10.5 9.33 10.5 9.74C10.5 10.16 10.16 10.5 9.74 10.5ZM13.5 9.74C13.5 9.33 13.84 8.99 14.26 8.99H16.51C16.93 8.99 17.27 9.33 17.27 9.74C17.27 10.16 16.93 10.5 16.51 10.5H14.26C13.84 10.5 13.5 10.16 13.5 9.74ZM21.44 17.97C21.15 18.38 20.72 18.66 20.22 18.74C19.63 18.85 19.02 18.66 18.58 18.23L15.74 15.01H16.14C18.09 15.01 19.9 14 20.93 12.34L21.75 16.57C21.84 17.06 21.72 17.56 21.44 17.97Z")]),
    ("CUTE_COZY", "Cute & Cozy", &[(false, "M19.52 7.49H2.98C2.56 7.49 2.22 7.82 2.22 8.24V12.75C2.23 15.34 3.34 17.81 5.28 19.52H2.98C2.56 19.52 2.22 19.86 2.22 20.27C2.22 20.69 2.56 21.02 2.98 21.02H19.52C19.94 21.02 20.27 20.69 20.27 20.27C20.27 19.86 19.94 19.52 19.52 19.52H17.21C18.36 18.5 19.24 17.2 19.75 15.75C21.73 15.63 23.28 13.99 23.28 12V11.25C23.28 9.17 21.6 7.49 19.52 7.49ZM21.78 12C21.78 13 21.12 13.88 20.16 14.16C20.23 13.7 20.27 13.22 20.27 12.75V9.12C21.17 9.44 21.78 10.29 21.78 11.25V12ZM10.5 5.23V2.22C10.5 1.81 10.83 1.47 11.25 1.47C11.66 1.47 12 1.81 12 2.22V5.23C12 5.65 11.66 5.98 11.25 5.98C10.83 5.98 10.5 5.65 10.5 5.23ZM13.5 5.23V2.22C13.5 1.81 13.84 1.47 14.26 1.47C14.67 1.47 15.01 1.81 15.01 2.22V5.23C15.01 5.65 14.67 5.98 14.26 5.98C13.84 5.98 13.5 5.65 13.5 5.23ZM7.49 5.23V2.22C7.49 1.81 7.82 1.47 8.24 1.47C8.66 1.47 8.99 1.81 8.99 2.22V5.23C8.99 5.65 8.66 5.98 8.24 5.98C7.82 5.98 7.49 5.65 7.49 5.23Z")]),
    ("SCI_FI", "Sci-Fi", &[(false, "M23.01 5.67C22.29 4.43 20.39 4.15 17.51 4.86C14.62 2.63 10.67 2.36 7.51 4.18C4.35 6 2.59 9.54 3.05 13.16C0.45 15.85 0.48 17.45 0.99 18.33C1.47 19.16 2.47 19.52 3.79 19.52C4.7 19.5 5.61 19.37 6.49 19.14C9.38 21.37 13.33 21.63 16.49 19.82C19.65 18 21.41 14.47 20.95 10.85C22.13 9.63 22.91 8.47 23.17 7.47C23.36 6.78 23.3 6.18 23.01 5.67ZM21.72 7.08C21.15 9.22 17.15 12.47 13.49 14.57C7.12 18.23 2.81 18.47 2.29 17.58C2.16 17.34 2.23 16.9 2.5 16.35C2.77 15.85 3.09 15.37 3.47 14.94C3.63 15.4 3.82 15.84 4.05 16.27C4.13 16.41 4.28 16.49 4.43 16.47C4.97 16.41 5.5 16.3 6.02 16.16C8.02 15.64 10.41 14.61 12.75 13.27C15.09 11.92 17.16 10.38 18.62 8.93C19 8.55 19.35 8.15 19.68 7.72C19.77 7.59 19.78 7.42 19.7 7.29C19.44 6.88 19.16 6.49 18.84 6.12C20.18 5.9 21.41 5.92 21.71 6.43C21.79 6.57 21.8 6.8 21.72 7.08V7.08Z")]),
    ("FOOD_DRINKS", "Food & Drinks", &[(false, "M21.08 2.92V21.9C21.08 22.36 20.71 22.73 20.25 22.73C19.79 22.73 19.42 22.36 19.42 21.9V16.95H14.48C14.02 16.95 13.65 16.58 13.65 16.12C13.69 14.15 13.94 12.18 14.39 10.26C15.4 6.08 17.32 3.28 19.93 2.17C20.18 2.06 20.47 2.08 20.7 2.24C20.94 2.39 21.07 2.65 21.08 2.92ZM11.16 2.79C11.12 2.5 10.92 2.25 10.64 2.14C10.36 2.03 10.05 2.09 9.82 2.28C9.59 2.47 9.48 2.77 9.54 3.06L10.34 7.88H7.88V2.92C7.88 2.47 7.51 2.1 7.05 2.1C6.59 2.1 6.22 2.47 6.22 2.92V7.88H3.76L4.56 3.06C4.62 2.77 4.51 2.47 4.28 2.28C4.05 2.09 3.74 2.03 3.46 2.14C3.18 2.25 2.98 2.5 2.94 2.79L2.11 7.74C2.1 7.78 2.1 7.83 2.1 7.88C2.1 10.29 3.85 12.35 6.22 12.75V21.9C6.22 22.36 6.59 22.73 7.05 22.73C7.51 22.73 7.88 22.36 7.88 21.9V12.75C10.25 12.35 12 10.29 12 7.88C12 7.83 12 7.78 11.99 7.74L11.16 2.79Z")]),
    ("FANTASY", "Fantasy", &[(false, "M23.28 14.26C23.28 14.67 22.94 15.01 22.53 15.01H21.02V16.51C21.02 16.93 20.69 17.26 20.27 17.26C19.86 17.26 19.52 16.93 19.52 16.51V15.01H18.02C17.6 15.01 17.26 14.67 17.26 14.26C17.26 13.84 17.6 13.5 18.02 13.5H19.52V12C19.52 11.58 19.86 11.25 20.27 11.25C20.69 11.25 21.02 11.58 21.02 12V13.5H22.53C22.94 13.5 23.28 13.84 23.28 14.26ZM5.23 6.74H6.74V8.24C6.74 8.66 7.07 8.99 7.49 8.99C7.9 8.99 8.24 8.66 8.24 8.24V6.74H9.74C10.16 6.74 10.5 6.4 10.5 5.98C10.5 5.57 10.16 5.23 9.74 5.23H8.24V3.73C8.24 3.31 7.9 2.98 7.49 2.98C7.07 2.98 6.74 3.31 6.74 3.73V5.23H5.23C4.82 5.23 4.48 5.57 4.48 5.98C4.48 6.4 4.82 6.74 5.23 6.74ZM17.26 18.02H16.51V17.26C16.51 16.85 16.18 16.51 15.76 16.51C15.34 16.51 15.01 16.85 15.01 17.26V18.02H14.26C13.84 18.02 13.5 18.35 13.5 18.77C13.5 19.18 13.84 19.52 14.26 19.52H15.01V20.27C15.01 20.69 15.34 21.02 15.76 21.02C16.18 21.02 16.51 20.69 16.51 20.27V19.52H17.26C17.68 19.52 18.02 19.18 18.02 18.77C18.02 18.35 17.68 18.02 17.26 18.02ZM20.58 7.49 7.49 20.58C6.9 21.17 5.95 21.17 5.36 20.58L3.42 18.64C2.83 18.05 2.83 17.1 3.42 16.51L16.51 3.42C17.1 2.83 18.05 2.83 18.64 3.42L20.58 5.36C21.17 5.95 21.17 6.9 20.58 7.49ZM19.52 6.42 17.58 4.48 14.57 7.49 16.51 9.43 19.52 6.42Z")]),
    ("ANIMALS_PETS", "Animals", &[(false, "M23.28 9.99C23.28 11.54 22.02 12.81 20.46 12.81C18.9 12.81 17.64 11.54 17.64 9.99C17.64 8.43 18.9 7.17 20.46 7.17C22.02 7.17 23.28 8.43 23.28 9.99ZM6.36 9.99C6.36 8.43 5.1 7.17 3.54 7.17C1.98 7.17 0.72 8.43 0.72 9.99C0.72 11.54 1.98 12.81 3.54 12.81C5.1 12.81 6.36 11.54 6.36 9.99ZM8.37 7.97C9.93 7.97 11.19 6.71 11.19 5.15C11.19 3.59 9.93 2.33 8.37 2.33C6.82 2.33 5.55 3.59 5.55 5.15C5.55 6.71 6.82 7.97 8.37 7.97ZM15.63 7.97C17.18 7.97 18.45 6.71 18.45 5.15C18.45 3.59 17.18 2.33 15.63 2.33C14.07 2.33 12.81 3.59 12.81 5.15C12.81 6.71 14.07 7.97 15.63 7.97ZM17.95 14.1C17.13 13.64 16.52 12.88 16.26 11.97C15.7 10.08 13.97 8.78 12 8.78C10.03 8.78 8.3 10.08 7.74 11.97C7.49 12.88 6.88 13.64 6.06 14.1C4.44 14.97 3.62 16.84 4.07 18.63C4.52 20.41 6.13 21.67 7.97 21.67C8.51 21.67 9.04 21.56 9.53 21.35C11.11 20.7 12.88 20.7 14.46 21.35C16.44 22.22 18.75 21.36 19.69 19.41C20.63 17.46 19.86 15.12 17.95 14.1V14.1Z")]),
    ("NATURE", "Nature", &[(false, "M21.84 2.93C21.82 2.51 21.49 2.18 21.07 2.16C13.22 1.7 6.93 4.06 4.25 8.49C3.32 10.01 2.86 11.77 2.93 13.55C2.98 14.68 3.21 15.81 3.62 16.87C3.66 17 3.78 17.1 3.92 17.13C4.05 17.16 4.2 17.12 4.3 17.01L13.06 8.12C13.39 7.79 13.91 7.79 14.23 8.12C14.55 8.44 14.55 8.96 14.23 9.28L4.65 19.01L3.19 20.47C2.87 20.78 2.85 21.27 3.13 21.61C3.28 21.79 3.49 21.89 3.72 21.9C3.95 21.91 4.17 21.82 4.33 21.66L6.07 19.93C7.52 20.63 8.99 21.02 10.45 21.07Q10.63 21.08 10.8 21.08C12.46 21.08 14.09 20.62 15.51 19.75C19.94 17.07 22.31 10.78 21.84 2.93Z")]),
    ("MOVIES_TV_SHOWS", "Movies & TV", &[(false, "M21.08 9.52H9.33L20.46 6.59C20.67 6.53 20.85 6.39 20.96 6.2C21.07 6.01 21.1 5.78 21.04 5.57L20.2 2.48C19.96 1.61 19.07 1.1 18.2 1.33L2.49 5.48C2.07 5.59 1.71 5.86 1.49 6.24C1.27 6.61 1.22 7.06 1.33 7.48L2.1 10.3C2.1 10.32 2.1 10.33 2.1 10.35V19.42C2.1 20.34 2.84 21.08 3.75 21.08H20.25C21.16 21.08 21.9 20.34 21.9 19.42V10.35C21.9 9.89 21.53 9.52 21.08 9.52ZM18.62 2.92 19.24 5.2 15.77 6.12 12.87 4.44 18.62 2.92ZM6.8 6.05 9.7 7.72 3.55 9.34 2.93 7.07 6.8 6.05Z")]),
    ("DARK_MOODY", "Dark & Moody", &[(false, "M12 0.72C6.22 0.72 1.53 5.24 1.53 10.79C1.53 14.23 3.37 17.44 6.36 19.28V20.86C6.36 21.75 7.08 22.47 7.97 22.47H8.78C9 22.47 9.18 22.29 9.18 22.07V19.28C9.17 18.85 9.5 18.48 9.93 18.45C10.16 18.43 10.37 18.51 10.54 18.66C10.7 18.82 10.79 19.03 10.79 19.25V22.07C10.79 22.3 10.97 22.48 11.19 22.48H12.81C13.03 22.48 13.21 22.3 13.21 22.07V19.28C13.2 18.85 13.53 18.48 13.96 18.45C14.18 18.43 14.4 18.51 14.57 18.66C14.73 18.82 14.82 19.03 14.82 19.25V22.07C14.82 22.3 15 22.48 15.22 22.48H16.03C16.92 22.48 17.64 21.75 17.64 20.86V19.28C20.63 17.44 22.47 14.23 22.47 10.79C22.47 5.24 17.78 0.72 12 0.72ZM8.37 14.42C7.26 14.42 6.36 13.52 6.36 12.4C6.36 11.29 7.26 10.39 8.37 10.39C9.49 10.39 10.39 11.29 10.39 12.4C10.39 13.52 9.49 14.42 8.37 14.42ZM15.63 14.42C14.51 14.42 13.61 13.52 13.61 12.4C13.61 11.29 14.51 10.39 15.63 10.39C16.74 10.39 17.64 11.29 17.64 12.4C17.64 13.52 16.74 14.42 15.63 14.42Z")]),
];
const HEART: Paths = &[(false, "M23.28 9.38C23.28 16.43 12.83 22.14 12.38 22.37C12.14 22.5 11.86 22.5 11.62 22.37C11.17 22.14 0.72 16.43 0.72 9.38C0.72 5.93 3.52 3.14 6.96 3.14C9.04 3.14 10.86 4.03 12 5.54C13.14 4.03 14.96 3.14 17.04 3.14C20.48 3.14 23.28 5.93 23.28 9.38Z")];
const HEART_OUTLINE: Paths = &[(false, "M16.86 3.05C14.91 3.05 13.17 3.82 12 5.15C10.83 3.82 9.09 3.05 7.14 3.05C3.6 3.06 0.72 5.93 0.72 9.47C0.72 16.51 11.01 22.13 11.45 22.36C11.79 22.55 12.21 22.55 12.55 22.36C12.99 22.13 23.28 16.51 23.28 9.47C23.28 5.93 20.4 3.06 16.86 3.05ZM16.33 16.9C14.97 18.05 13.53 19.08 12 19.99C10.47 19.08 9.03 18.05 7.67 16.9C5.56 15.09 3.05 12.33 3.05 9.47C3.05 7.22 4.88 5.39 7.14 5.39C8.87 5.39 10.32 6.3 10.92 7.77C11.1 8.21 11.53 8.5 12 8.5C12.47 8.5 12.9 8.21 13.08 7.77C13.68 6.3 15.13 5.39 16.86 5.39C19.12 5.39 20.95 7.22 20.95 9.47C20.95 12.33 18.44 15.09 16.33 16.9Z")];

/// The effect of the card pointed at, among those on screen (see
/// `profile_effect`'s slots; a product's dialog has 40).
const CARD_EFFECT_SLOT: u8 = 41;

/// The profile an effect is shown on, and the one a frame goes around.
const EFFECT_PROFILE: &str = "https://cdn.discordapp.com/assets/content/3e995a411944311d4d318143819ce2d6623bb74c0fc162d6726e0377c3c31a4f.png#fit=300x1";
const FRAME_PROFILE: &str = "https://cdn.discordapp.com/assets/content/a859611882903f1102a796c08c68278917821af3e87eb9191df74bf78426971d.png";
/// The "Orbs Apprentice" badge, which Orbs buy.
const ORB_BADGE_SKU: Id = Id(1342211853484429445);
const ORB_BADGE: &str = "https://cdn.discordapp.com/assets/content/615334270467aa3d5adc86cc67efee89f8380a87b945a96e89ec2eb37c27993d.png";
const ORB_BADGE_VIDEO: &str = "https://cdn.discordapp.com/assets/content/ccaa60fae2114887bfa2e413be11d62c6d194139ee0f33671825ff06a1050692.webm";

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
enum Tab {
    #[default]
    Featured,
    Browse,
    Orbs,
    Collection(Id),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Recent,
    Popular,
    PriceUp,
    PriceDown,
    Relevance,
}

impl Sort {
    fn label(self) -> &'static str {
        match self {
            Sort::Recent => "Recently Added",
            Sort::Popular => "Popular",
            Sort::PriceUp => "Price (low to high)",
            Sort::PriceDown => "Price (high to low)",
            Sort::Relevance => "Relevance",
        }
    }
}

/// What Browse looks for.
#[derive(Clone, Default)]
struct Filters {
    kinds: [bool; 5],
    orbs: bool,
    collabs: bool,
    colors: [bool; 10],
    themes: [bool; 10],
    text: String,
    sort: Option<Sort>,
}

impl Filters {
    /// Something results can be more or less relevant to.
    fn relevance(&self) -> bool {
        !self.text.is_empty() || self.colors.iter().chain(&self.themes).any(|on| *on)
    }

    fn any(&self) -> bool {
        self.relevance() || self.orbs || self.collabs || self.kinds.iter().any(|on| *on)
    }

    /// The order picked, or Discord's own for these filters.
    fn order(&self) -> Sort {
        match self.sort {
            Some(Sort::Relevance) if !self.relevance() => Sort::Recent,
            Some(sort) => sort,
            None if self.relevance() => Sort::Relevance,
            None if self.kinds.iter().any(|on| *on) => Sort::Popular,
            None => Sort::Recent,
        }
    }

    /// Nothing to look for: Browse shows the collections instead.
    fn idle(&self) -> bool {
        !self.any() && self.order() == Sort::Recent
    }

    fn path(&self, offset: usize, limit: usize) -> String {
        let (sort, way) = match self.order() {
            Sort::Recent => ("recency", "desc"),
            Sort::Popular => ("popularity", "desc"),
            Sort::PriceUp => ("price", "asc"),
            Sort::PriceDown => ("price", "desc"),
            Sort::Relevance => ("relevance", "desc"),
        };
        let mut path = format!("/shop/search?offset={offset}&limit={limit}&sort_type={sort}&sort_direction={way}&published_collections_only=true");
        let on = |flags: &[bool]| -> Vec<usize> { flags.iter().enumerate().filter(|(_, on)| **on).map(|(i, _)| i).collect() };
        for i in on(&self.kinds) {
            path += &format!("&item_types={}", KINDS[i].0);
        }
        for i in on(&self.colors) {
            path += &format!("&colors=COLLECTIBLES_COLOR_{}", COLORS[i].0);
        }
        for i in on(&self.themes) {
            path += &format!("&themes=COLLECTIBLES_THEME_{}", THEMES[i].0);
        }
        if self.orbs {
            path += "&orbs_eligible=true";
        }
        if self.collabs {
            path += "&is_first_party=false";
        }
        if !self.text.is_empty() {
            path += &format!("&search={}", discord::http::url_encode(&self.text));
        }
        path
    }
}

/// How "Find your style" is ordered.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Feed {
    Recommended,
    #[default]
    Popular,
    Recent,
    PriceUp,
    /// "Shuffle!", its seed.
    Random(u64),
}

/// Where the Shop is.
#[derive(Clone, Default)]
struct ShopView {
    tab: Tab,
    filters: Filters,
    /// The search as it's typed, and when it last changed.
    typed: String,
    typed_at: f64,
    /// Browse's page, from 0.
    page: usize,
    /// Back to the top of the page.
    top: bool,
    /// Browse's filters, if you chose to show or hide them.
    show_filters: Option<bool>,
    feed: Feed,
    feed_steps: usize,
    /// The bar's open menu, and its rect the frame before.
    menu: Option<(Menu, Rect)>,
    /// A product's menu: where, and the pass it opened.
    more: Option<(Id, egui::Pos2, u64)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    Browse,
    Games,
    /// The tabs there's no room for.
    More,
}

impl ShopView {
    fn go(&mut self, tab: Tab) {
        (self.tab, self.page, self.top, self.filters) = (tab, 0, true, Filters::default());
        self.typed.clear();
    }

    /// Browse with other filters: from its first page.
    fn look_for(&mut self, filters: Filters) {
        (self.filters, self.page, self.top) = (filters, 0, true);
    }
}

/// Who the cards are for.
pub(super) struct Shopper<'a> {
    pub me: &'a discord::model::User,
    pub nitro: bool,
    pub orbs: Option<u64>,
}

/// What a page of cards is drawn with.
struct Cards<'a> {
    who: Shopper<'a>,
    wished: Option<&'a HashSet<Id>>,
    index: HashMap<Id, &'a ShopProduct>,
}

impl<'a> Cards<'a> {
    fn find(&self, ids: &[Id]) -> Vec<&'a ShopProduct> {
        let mut seen = HashSet::new();
        // (Without a price it isn't sold here: Discord leaves it out.)
        let sold = |p: &&ShopProduct| p.shown(0).regular_price().is_some() || orb_price(p.shown(0)).is_some();
        ids.iter().filter_map(|id| self.index.get(id).copied()).filter(sold).filter(|p| seen.insert(p.sku_id)).collect()
    }
}

/// Every product by its SKU; a colour's leads to the product it's one of.
fn index<'a>(shops: impl Iterator<Item = &'a Shop>) -> HashMap<Id, &'a ShopProduct> {
    let mut out = HashMap::new();
    for p in shops.flat_map(|s| &s.categories).flat_map(|c| &c.products) {
        for sku in p.variants.iter().map(|v| v.sku_id).chain([p.sku_id]) {
            out.entry(sku).or_insert(p);
        }
    }
    out
}

pub(super) fn product_url(sku: Id) -> String {
    format!("https://discord.com/shop#itemSkuId={sku}")
}

/// The colour picked on a product's card.
fn variant_id(sku: Id) -> egui::Id {
    egui::Id::new(("shop_variant", sku))
}

/// A product's price in Orbs, if Orbs buy it.
fn orb_price(p: &ShopProduct) -> Option<&Money> {
    p.prices.values().flat_map(|pr| pr.country_prices.prices.iter()).find(|m| m.currency == "discord_orb")
}

/// Cards per row and their width: Discord's `minmax(246px, 1fr)`.
fn shop_cols(w: f32) -> (usize, f32) {
    let cols = (((w + GAP) / (CARD_MIN + GAP)).floor() as usize).max(1);
    (cols, ((w - GAP * (cols as f32 - 1.0)) / cols as f32).floor())
}

/// `ids` in an order `seed` decides.
fn shuffled(ids: &[Id], seed: u64) -> Vec<Id> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut out = ids.to_vec();
    out.sort_by_cached_key(|id| {
        let mut h = DefaultHasher::new();
        (seed, id).hash(&mut h);
        h.finish()
    });
    out
}

/// The ends of a CSS `linear-gradient`, which Discord's blocks run downwards.
fn css_gradient(css: &str) -> Option<[Color32; 2]> {
    let body = css.trim().strip_prefix("linear-gradient(")?.strip_suffix(')')?;
    let mut depth = 0;
    let colors: Vec<Color32> = body
        .split(|c| {
            depth += (c == '(') as i32 - (c == ')') as i32;
            c == ',' && depth == 0
        })
        .filter_map(|part| css_color(part.trim()))
        .collect();
    Some([*colors.first()?, *colors.last()?])
}

fn css_color(css: &str) -> Option<Color32> {
    if css.starts_with("transparent") {
        return Some(Color32::TRANSPARENT);
    }
    if let Some(list) = css.strip_prefix("rgba(").or_else(|| css.strip_prefix("rgb(")) {
        let n: Vec<f32> = list.split(')').next()?.split(',').filter_map(|n| n.trim().parse().ok()).collect();
        let [r, g, b] = [*n.first()?, *n.get(1)?, *n.get(2)?].map(|v| v as u8);
        return Some(crate::style::rgba(r, g, b, (n.get(3).copied().unwrap_or(1.0) * 255.0) as u8));
    }
    css.starts_with('#').then(|| crate::style::parse_hex(css.split(' ').next()?))?
}

fn svg(ui: &Ui, key: &str, paths: Paths, color: Color32, c: egui::Pos2, size: f32) {
    egui::Image::new(super::settings_icons::shape(key, "0 0 24 24", paths, color)).paint_at(ui, Rect::from_center_size(c, vec2(size, size)));
}

/// `add` in Discord's column, centred on the page.
fn column<R>(ui: &mut Ui, max: f32, add: impl FnOnce(&mut Ui, f32) -> R) -> R {
    let full = ui.available_width();
    let w = (full - 64.0).min(max).max(200.0).floor();
    let at = pos2((ui.max_rect().left() + (full - w) / 2.0).round(), ui.cursor().top());
    ui.allocate_new_ui(UiBuilder::new().max_rect(Rect::from_min_size(at, vec2(w, f32::INFINITY))), |ui| {
        ui.set_width(w);
        add(ui, w)
    })
    .inner
}

/// Cards that are still coming.
fn waiting(ui: &mut Ui, t: &Theme, w: f32, rows: usize) {
    let (cols, card) = shop_cols(w);
    super::chat_placeholder::tiles(ui, t.text_normal, vec2(card, CARD_H), GAP, cols * rows, 8.0);
}

/// The Shop's place, kept while the app runs.
fn view_id() -> egui::Id {
    egui::Id::new("shop_view")
}

/// The Shop opens on its Orbs tab.
pub(super) fn show_orbs(ui: &Ui) {
    ui.data_mut(|d| d.get_temp_mut_or_default::<ShopView>(view_id()).go(Tab::Orbs));
}

impl Velora {
    /// The games with a shop of their own: their app, name and icon.
    fn game_shops(&mut self) -> Vec<(Id, String, Option<String>)> {
        self.api_get_once("shop:stores", "/partner-sdk/storefront-config");
        let ids: Vec<Id> = match self.api_result("shop:stores") {
            Some(Ok(v)) => v["storefronts"].as_array().into_iter().flatten().filter(|s| s["collectibles_shop_navigation_enabled"] == true).filter_map(|s| Id::from_value(&s["application_id"])).collect(),
            _ => return Vec::new(),
        };
        if ids.is_empty() {
            return Vec::new();
        }
        let query: Vec<String> = ids.iter().map(|id| format!("application_ids={id}")).collect();
        self.api_get_once("shop:games", format!("/applications/public?{}", query.join("&")));
        let Some(Ok(apps)) = self.api_result("shop:games") else { return Vec::new() };
        let app = |id: &Id| {
            let a = apps.as_array()?.iter().find(|a| Id::from_value(&a["id"]) == Some(*id))?;
            let icon = a["icon"].as_str().map(|i| format!("https://cdn.discordapp.com/app-icons/{id}/{i}.png?size=64"));
            Some((*id, a["name"].as_str()?.to_owned(), icon))
        };
        ids.iter().filter_map(app).collect()
    }

    /// The products a search finds, and how many there are in all.
    fn shop_search(&mut self, path: &str) -> Option<Result<(Vec<Id>, usize), String>> {
        let tag = format!("shop:{path}");
        self.api_get_once(&tag, path);
        self.api_result(&tag).map(|r| match r {
            Ok(v) => Ok((v["skus"].as_array().into_iter().flatten().filter_map(Id::from_value).collect(), v["pagination"]["total"].as_u64().unwrap_or(0) as usize)),
            Err(e) => Err(e.clone()),
        })
    }

    pub fn shop_ui(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        let mut action = None;
        let view_id = view_id();
        let mut view: ShopView = ui.data(|d| d.get_temp(view_id)).unwrap_or_default();
        let games = self.game_shops();
        let mut wishlist = false;
        shop_bar(ui, &t, &mut view, self.orbs, &games, &mut wishlist, &mut action);

        // A search starts once you stop typing.
        let now = ui.input(|i| i.time);
        if view.typed.trim() != view.filters.text {
            let left = view.typed_at + 0.35 - now;
            if left <= 0.0 {
                let filters = Filters { text: view.typed.trim().to_owned(), ..view.filters.clone() };
                view.look_for(filters);
                view.tab = Tab::Browse;
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left));
            }
        }

        let me = self.store.me.clone().unwrap_or_default();
        let wished = self.wished();
        // (Asked before the page borrows the Shop.)
        let browsing = view.tab == Tab::Browse;
        if browsing {
            filter_panel(ui, &t, &mut view);
        }
        let size = 5 * shop_cols((ui.available_width() - 64.0).min(COLUMN)).0;
        let search = (browsing && !view.filters.idle()).then(|| view.filters.path(view.page * size, size));
        let feed = match view.feed {
            Feed::Recent => Some(Sort::Recent),
            Feed::PriceUp => Some(Sort::PriceUp),
            _ => None,
        };
        let feed = feed.filter(|_| matches!(view.tab, Tab::Featured | Tab::Orbs)).map(|s| Filters { sort: Some(s), orbs: view.tab == Tab::Orbs, ..Default::default() }.path(0, FEED_MAX));
        let found = search.as_deref().or(feed.as_deref()).map(|path| (format!("shop:{path}"), self.shop_search(path)));
        let mut again = None;

        CentralPanel::default().frame(Frame::none().fill(t.bg_primary)).show_inside(ui, |ui| {
            let page = match view.tab {
                Tab::Featured => &self.shop,
                Tab::Orbs => &self.shop_orbs,
                Tab::Browse | Tab::Collection(_) => &self.shop_catalog,
            };
            // (A collection on show in Featured is known before the catalog.)
            let shops = [&self.shop_catalog, &self.shop, &self.shop_orbs].map(|s| s.as_ref().and_then(|s| s.as_ref().ok()));
            let collection = match view.tab {
                Tab::Collection(id) => shops.iter().flatten().flat_map(|s| &s.categories).find(|c| c.sku_id == id),
                _ => None,
            };
            if collection.is_none() && loading_or_error(ui, &t, page, "the Shop") {
                if matches!(page, Some(Err(_))) && try_again(ui, &t) {
                    action = Some(StoreAction::Retry(StorePage::Shop));
                }
                return;
            }
            let cards = Cards { who: Shopper { me: &me, nitro: self.has_nitro(), orbs: self.orbs }, wished: wished.as_ref(), index: index(shops.iter().flatten().copied()) };
            let catalog = shops[0];
            let mut scroll = super::scroll::vertical().id_salt(("shop_page", view.tab)).auto_shrink([false, false]);
            if std::mem::take(&mut view.top) {
                scroll = scroll.vertical_scroll_offset(0.0);
            }
            scroll.show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                match view.tab {
                    Tab::Featured | Tab::Orbs => {
                        let Some(Ok(shop)) = page else { return };
                        for (i, block) in shop.blocks.iter().enumerate() {
                            let list = block.ranked_sku_ids.as_deref().map(|ids| cards.find(ids)).unwrap_or_default();
                            match block.kind {
                                0 => shop_hero(ui, &t, block, &list, &cards, &mut view, &mut action),
                                2 => shop_feed(ui, &t, block, found.as_ref(), catalog.is_some(), &cards, &mut view, &mut action, &mut again),
                                3 => column(ui, COLUMN, |ui, w| wide_banner(ui, &t, block, w)),
                                4 if !list.is_empty() => shop_shelf(ui, &t, i, block, &list, &cards, &mut view, &mut action),
                                _ => {}
                            }
                        }
                    }
                    Tab::Browse => column(ui, COLUMN, |ui, w| {
                        ui.add_space(20.0);
                        browse_controls(ui, &t, &mut view, w);
                        ui.add_space(GAP);
                        let total = match &found {
                            None => {
                                let list: Vec<&ShopCategory> = catalog.into_iter().flat_map(|s| &s.categories).filter(|c| !c.products.is_empty()).collect();
                                for cat in list.iter().skip(view.page * COLLECTIONS).take(COLLECTIONS) {
                                    if catalog_banner(ui, &t, cat, w) {
                                        view.go(Tab::Collection(cat.sku_id));
                                    }
                                    ui.add_space(GAP);
                                    let products: Vec<&ShopProduct> = cat.products.iter().collect();
                                    grid(ui, &t, &products, w, &cards, &mut action);
                                    ui.add_space(GAP);
                                }
                                list.len().div_ceil(COLLECTIONS)
                            }
                            Some((_, None)) => {
                                waiting(ui, &t, w, 3);
                                0
                            }
                            Some((tag, Some(Err(e)))) => {
                                if couldnt(ui, &t, e) {
                                    again = Some(tag.clone());
                                }
                                0
                            }
                            Some((_, Some(Ok((ids, total))))) => {
                                let products = cards.find(ids);
                                if products.is_empty() {
                                    nothing_found(ui, &t);
                                }
                                grid(ui, &t, &products, w, &cards, &mut action);
                                total.div_ceil(size)
                            }
                        };
                        if total > 1 {
                            ui.add_space(16.0);
                            let (line, _) = ui.allocate_exact_size(vec2(w, 21.0), Sense::hover());
                            ui.painter().hline(line.x_range(), line.top() + 0.5, Stroke::new(1.0_f32, t.border_subtle));
                            if let Some(n) = super::members::pager(ui, &t, view.page as u32 + 1, total as u32, false) {
                                (view.page, view.top) = (n as usize - 1, true);
                                ui.ctx().request_repaint();
                            }
                        }
                    }),
                    Tab::Collection(_) => {
                        let Some(cat) = collection else { return };
                        let hero = Hero { banner: cat.hero_banner_url.as_deref().or(cat.catalog_banner_url.as_deref()), logo: cat.hero_logo_url.as_deref(), logo_h: 120.0, title: &cat.name, ..Default::default() };
                        paint_hero(ui, &t, &hero);
                        let products: Vec<&ShopProduct> = cat.products.iter().collect();
                        column(ui, COLUMN, |ui, w| grid(ui, &t, &products, w, &cards, &mut action));
                    }
                }
                ui.add_space(40.0);
            });
        });
        if let Some(tag) = again {
            self.api_take(&tag);
        }
        if let Some(StoreAction::More(sku, at)) = action {
            view.more = Some((sku, at, ui.ctx().cumulative_pass_nr()));
        }
        if let Some((sku, at, opened)) = view.more {
            use super::guild_menu::{draw_menu, item, Row};
            let on = wished.as_ref().map(|w| w.contains(&sku));
            let mut rows = vec![item(None, "Copy Link", 0u8), item(None, "Open on discord.com", 1)];
            if let Some(on) = on {
                rows.push(Row::Sep);
                rows.push(item(None, if on { "Remove from Wishlist" } else { "Add to Wishlist" }, 2));
            }
            let (mut picked, mut rects) = (None, Vec::new());
            draw_menu(ui.ctx(), &t, egui::Id::new("shop_more"), at, &rows, 0, &mut picked, &mut rects);
            let outside = ui.ctx().cumulative_pass_nr() > opened + 1 && ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !rects.iter().any(|r: &Rect| r.contains(p))));
            if picked.is_some() || outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                view.more = None;
            }
            match picked {
                Some(0) => ui.ctx().copy_text(product_url(sku)),
                Some(1) => action = Some(StoreAction::Open(product_url(sku))),
                Some(_) => action = Some(StoreAction::Wish(sku, on != Some(true))),
                None => {}
            }
        }
        ui.data_mut(|d| d.insert_temp(view_id, view));
        if wishlist {
            self.open_full_profile_on(me, None, TAB_WISHLIST);
        }
        self.apply_store_action(action);
    }
}

// ---- The bar -----------------------------------------------------------------

/// Discord's bar: the tabs (two with a menu under them), the search, your
/// wishlist and your Orbs.
fn shop_bar(ui: &mut Ui, t: &Theme, view: &mut ShopView, orbs: Option<u64>, games: &[(Id, String, Option<String>)], wishlist: &mut bool, action: &mut Option<StoreAction>) {
    let mut tabs = vec![(Some(Tab::Featured), None, tr("Featured")), (Some(Tab::Browse), Some(Menu::Browse), tr("Browse")), (Some(Tab::Orbs), None, tr("Orbs Shop"))];
    if !games.is_empty() {
        tabs.push((None, Some(Menu::Games), tr("Game Shops")));
    }
    // The last tabs go under "More" until the search has room.
    let width = |s: &str| ui.painter().layout_no_wrap(s.to_owned(), medium(16.0), Color32::PLACEHOLDER).size().x;
    const TAB_GAP: f32 = 32.0;
    let tab_w = |menu: bool, label: &str| width(label) + if menu { 24.0 } else { 0.0 } + TAB_GAP;
    let room = ui.available_width() - 148.0 - if orbs.is_some() { 96.0 } else { 0.0 };
    let left = |tabs: &[(Option<Tab>, Option<Menu>, &str)]| room - tabs.iter().map(|(_, menu, label)| tab_w(menu.is_some(), label)).sum::<f32>();
    let mut rest = Vec::new();
    while tabs.len() > 1 && left(&tabs) - if rest.is_empty() { 0.0 } else { tab_w(true, tr("More")) } < 160.0 {
        rest.insert(0, tabs.pop().unwrap());
    }
    if !rest.is_empty() {
        tabs.push((None, Some(Menu::More), tr("More")));
    }
    let search_w = left(&tabs).clamp(80.0, 256.0);
    let pointer = ui.input(|i| i.pointer.hover_pos());
    let mut open = None;
    page_header(ui, t, "shop_header", icon::SHOP, |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(36.0);
        for (tab, menu, label) in &tabs {
            let on = match tab {
                None if *menu == Some(Menu::More) => rest.iter().any(|(tab, ..)| *tab == Some(view.tab)),
                Some(Tab::Browse) => matches!(view.tab, Tab::Browse | Tab::Collection(_)),
                tab => *tab == Some(view.tab),
            };
            let g = ui.painter().layout_no_wrap(label.to_string(), medium(16.0), Color32::PLACEHOLDER);
            let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + if menu.is_some() { 24.0 } else { 0.0 }, super::HEADER - 1.0), Sense::click());
            let fg = if on || resp.hovered() { t.header_primary } else { t.text_normal };
            let text_w = g.size().x;
            ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, fg);
            let kept = menu.is_some_and(|m| view.menu.is_some_and(|(open, area)| open == m && pointer.is_some_and(|p| area.union(r).contains(p))));
            if menu.is_some() {
                let shown = resp.hovered() || kept;
                paint_icon(ui.painter(), Rect::from_center_size(pos2(r.left() + text_w + 15.0, r.center().y), vec2(16.0, 16.0)), if shown { icon::CHEVRON_UP } else { icon::CHEVRON_DOWN }, fg);
                if shown {
                    open = menu.map(|m| (m, r));
                }
            }
            if on || resp.hovered() || kept {
                let line = Rect::from_min_max(pos2(r.left(), r.bottom() - 2.0), r.right_bottom());
                ui.painter().rect_filled(line, 1.0, if on { t.header_primary } else { t.accent });
            }
            super::a11y(&resp, egui::WidgetType::Button, label);
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                if let Some(tab) = tab {
                    view.go(*tab);
                }
            }
            ui.add_space(TAB_GAP);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(n) = orbs {
                orbs_pill(ui, t, n);
                ui.add_space(8.0);
            }
            let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
            ui.painter().rect(r, 8.0, if resp.hovered() { overlay(0.16) } else { overlay(0.08) }, Stroke::new(1.0_f32, overlay(0.12)));
            svg(ui, "shop-heart", HEART, t.header_primary, r.center(), 16.0);
            super::a11y(&resp, egui::WidgetType::Button, tr("Wishlist"));
            *wishlist = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tr("Wishlist")).clicked();
            ui.add_space(8.0);
            search_field(ui, t, view, search_w);
        });
    });
    view.menu = open.map(|(menu, tab)| {
        let rows: Vec<(Option<&str>, &str)> = match menu {
            Menu::Browse => KINDS.iter().map(|(_, label)| (None, tr(label))).chain([(None, tr("Collabs")), (None, tr("Shop All"))]).collect(),
            Menu::Games => games.iter().map(|(_, name, icon)| (icon.as_deref(), name.as_str())).collect(),
            // (The games themselves, rather than a menu in the menu.)
            Menu::More => rest.iter().filter(|(tab, ..)| tab.is_some()).map(|(.., label)| (None, *label)).chain(rest.iter().filter(|(tab, ..)| tab.is_none()).flat_map(|_| games).map(|(_, name, icon)| (icon.as_deref(), name.as_str()))).collect(),
        };
        let (picked, area) = drop_menu(ui.ctx(), t, tab.left_bottom() + vec2(1.0, 2.0), &rows);
        match (menu, picked) {
            (Menu::Browse, Some(i)) => {
                view.go(Tab::Browse);
                match i {
                    0..=4 => view.filters.kinds[i] = true,
                    5 => view.filters.collabs = true,
                    _ => {}
                }
            }
            (Menu::Games, Some(i)) => *action = Some(StoreAction::Open(format!("https://discord.com/game-shop/{}", games[i].0))),
            (Menu::More, Some(i)) => match rest.iter().filter_map(|(tab, ..)| *tab).nth(i) {
                Some(tab) => view.go(tab),
                None => *action = Some(StoreAction::Open(format!("https://discord.com/game-shop/{}", games[i - rest.iter().filter(|(tab, ..)| tab.is_some()).count()].0))),
            },
            _ => {}
        }
        // (Up to its tab, so the pointer can cross the gap.)
        (menu, if picked.is_some() { Rect::NOTHING } else { Rect::from_min_max(pos2(area.left(), tab.bottom()), area.max) })
    });
}

/// A tab's menu, open while the pointer is over either.
fn drop_menu(ctx: &egui::Context, t: &Theme, at: egui::Pos2, rows: &[(Option<&str>, &str)]) -> (Option<usize>, Rect) {
    let mut picked = None;
    let area = egui::Area::new(egui::Id::new("shop_tab_menu")).order(Order::Foreground).fixed_pos(at).constrain_to(ctx.screen_rect().shrink(8.0)).show(ctx, |ui| {
        super::ctx_menu_frame(t).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let icon_w = if rows.iter().any(|(icon, _)| icon.is_some()) { 26.0 } else { 0.0 };
            let galleys: Vec<_> = rows.iter().map(|(_, label)| ui.painter().layout_no_wrap(label.to_string(), medium(14.0), t.header_primary)).collect();
            let w = galleys.iter().map(|g| g.size().x).fold(60.0, f32::max) + icon_w + 16.0;
            for (i, ((icon, label), g)) in rows.iter().zip(galleys).enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(w, 34.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, 4.0, t.bg_hover);
                }
                if let Some(url) = icon {
                    super::paint_small_cover(ui, Rect::from_center_size(pos2(r.left() + 17.0, r.center().y), vec2(18.0, 18.0)), url, Rounding::same(4.0));
                }
                ui.painter().galley(pos2(r.left() + 8.0 + icon_w, r.center().y - g.size().y / 2.0), g, t.header_primary);
                super::a11y(&resp, egui::WidgetType::Button, label);
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    picked = Some(i);
                }
            }
        });
    });
    (picked, area.response.rect)
}

fn search_field(ui: &mut Ui, t: &Theme, view: &mut ShopView, w: f32) {
    let (field, _) = ui.allocate_exact_size(vec2(w, 32.0), Sense::hover());
    ui.painter().rect(field, 8.0, t.input_bg, Stroke::new(1.0_f32, t.border_subtle));
    ui.painter().text(pos2(field.left() + 16.0, field.center().y), Align2::CENTER_CENTER, icon::SEARCH, icon_font(16.0), t.interactive_normal);
    let edit = egui::TextEdit::singleline(&mut view.typed)
        .frame(false)
        .margin(Margin::symmetric(0.0, 0.0))
        .hint_text(egui::RichText::new(tr("Search the Shop")).color(t.text_muted))
        .font(FontId::proportional(14.0))
        .text_color(t.text_normal)
        .vertical_align(egui::Align::Center);
    if ui.put(Rect::from_min_max(pos2(field.left() + 30.0, field.top() + 1.0), pos2(field.right() - 8.0, field.bottom() - 1.0)), edit).changed() {
        view.typed_at = ui.input(|i| i.time);
    }
}

/// "◎ 320": your Orbs, as Discord's pill.
pub(super) fn orbs_pill(ui: &mut Ui, t: &Theme, n: u64) {
    let g = ui.painter().layout_no_wrap(n.to_string(), bold_font(16.0), t.header_primary);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 46.0, 32.0), Sense::hover());
    ui.painter().rect(r, 8.0, overlay(0.08), Stroke::new(1.0_f32, overlay(0.12)));
    paint_icon(ui.painter(), Rect::from_center_size(pos2(r.left() + 22.0, r.center().y), vec2(18.0, 18.0)), icon::ORBS, t.header_primary);
    ui.painter().galley(pos2(r.left() + 35.0, r.center().y - g.size().y / 2.0), g, t.header_primary);
    resp.on_hover_text(tr("Your Orbs"));
}

// ---- Featured and the Orbs Shop ------------------------------------------------

#[derive(Default)]
struct Hero<'a> {
    banner: Option<&'a str>,
    /// The same as a looping video.
    moving: Option<&'a str>,
    /// Behind the banner, from its top to its bottom.
    background: Option<[Color32; 2]>,
    logo: Option<&'a str>,
    logo_h: f32,
    title: &'a str,
    text: &'a str,
    button: Option<&'a str>,
}

/// Discord's hero: a picture across the page that fades out behind the first
/// row of cards, the logo or title on its left, a button on its right (true
/// when pressed).
fn paint_hero(ui: &mut Ui, t: &Theme, hero: &Hero) -> bool {
    let window = ui.ctx().screen_rect().width();
    let (picture_h, head_h) = ((window * 0.24).max(200.0), (window * 0.18).max(130.0));
    let page = Rect::from_min_size(pos2(ui.max_rect().left(), ui.cursor().top()), vec2(ui.available_width(), picture_h));
    if ui.is_rect_visible(page) {
        // Discord's mask: whole down to 40 %, gone at the bottom.
        let mask = |y: f32| match (y - page.top()) / page.height() {
            f if f < 0.4 => 1.0,
            f if f < 0.6 => 1.0 - (f - 0.4),
            f if f < 0.8 => 0.8 - 2.0 * (f - 0.6),
            f => 0.4 - 2.0 * (f - 0.8),
        };
        if let Some([top, bottom]) = hero.background {
            super::gradient::shaded(ui.painter(), page, 0.0, 1, 10, |q| top.lerp_to_gamma(bottom, (q.y - page.top()) / page.height()).gamma_multiply(mask(q.y)));
        }
        let still = || match egui::Image::new(super::fitted(ui, hero.banner?, page.size())).load_for_size(ui.ctx(), page.size()) {
            Ok(egui::load::TexturePoll::Ready { texture }) => Some(texture),
            _ => None,
        };
        if let Some(texture) = super::loop_frame(ui, hero.moving, page.size()).or_else(still) {
            let (tw, th) = (texture.size.x.max(1.0), texture.size.y.max(1.0));
            let scale = (page.width() / tw).max(page.height() / th);
            let (vw, vh) = (page.width() / scale / tw, page.height() / scale / th);
            let mut mesh = egui::Mesh::with_texture(texture.id);
            // Darker towards its sides.
            let (xs, ys) = ([(0.0, 0.6), (0.12, 1.0), (0.88, 1.0), (1.0, 0.6)], [0.0, 0.4, 0.6, 0.8, 1.0]);
            for y in ys {
                for (x, light) in xs {
                    let at = page.min + page.size() * vec2(x, y);
                    let a = mask(at.y) * 255.0;
                    let v = (a * light) as u8;
                    mesh.vertices.push(egui::epaint::Vertex::new(at, pos2((1.0 - vw) / 2.0 + vw * x, vh * y), Color32::from_rgba_premultiplied(v, v, v, a as u8)));
                }
            }
            for row in 0..ys.len() as u32 - 1 {
                for i in 0..xs.len() as u32 - 1 {
                    let (a, b) = (row * 4 + i, (row + 1) * 4 + i);
                    mesh.add_triangle(a, a + 1, b);
                    mesh.add_triangle(b, a + 1, b + 1);
                }
            }
            ui.painter().add(mesh);
        }
    }
    column(ui, COLUMN, |ui, w| {
        let (head, _) = ui.allocate_exact_size(vec2(w, head_h), Sense::hover());
        let mut clicked = false;
        let mut room = w;
        if let Some(label) = hero.button {
            let b = Button::new(Look::OverlayPrimary, label);
            let bw = b.measure(ui);
            let r = Rect::from_min_size(pos2(head.right() - bw, head.center().y - 20.0), vec2(bw, 40.0));
            clicked = b.show_at(ui, t, r, ui.id().with("shop_hero")).clicked();
            room -= bw + 24.0;
        }
        match hero.logo {
            Some(url) => {
                let logo = egui::Image::new(logo_at(ui, url, hero.logo_h));
                if let Ok(egui::load::TexturePoll::Ready { texture }) = logo.load_for_size(ui.ctx(), head.size()) {
                    let scale = (hero.logo_h / texture.size.y.max(1.0)).min(540.0_f32.min(room) / texture.size.x.max(1.0));
                    let size = texture.size * scale;
                    logo.paint_at(ui, Rect::from_min_size(pos2(head.left(), head.center().y - size.y / 2.0), size));
                }
            }
            None => {
                let text = |s: &str, font, color| ui.painter().layout(s.to_owned(), font, color, room.min(640.0));
                let (a, b) = (text(hero.title, bold_font(32.0), t.header_primary), text(hero.text, FontId::proportional(16.0), t.text_muted));
                let gap = if hero.text.trim().is_empty() { 0.0 } else { 12.0 };
                let top = head.center().y - (a.size().y + gap + b.size().y) / 2.0;
                let below = top + a.size().y + gap;
                ui.painter().galley(pos2(head.left(), top), a, t.header_primary);
                ui.painter().galley(pos2(head.left(), below), b, t.text_muted);
            }
        }
        clicked
    })
}

fn shop_hero(ui: &mut Ui, t: &Theme, block: &ShopBlock, list: &[&ShopProduct], cards: &Cards, view: &mut ShopView, action: &mut Option<StoreAction>) {
    let orbs = view.tab == Tab::Orbs;
    let hero = Hero {
        banner: block.hero_banner_url.as_deref(),
        moving: block.hero_banner_animated_url.as_deref(),
        background: block.banner_display_config.as_ref().and_then(|d| css_gradient(d.background_style.as_deref()?)),
        logo: block.hero_logo_url.as_deref(),
        logo_h: block.logo_display_config.as_ref().and_then(|d| d.desktop_max_height).unwrap_or(90.0),
        title: block.title.as_deref().or(block.name.as_deref()).unwrap_or_default(),
        text: block.summary.as_deref().unwrap_or_default(),
        button: if orbs { Some("Go to Quest Home") } else { block.category_sku_id.map(|_| "Shop the Collection") },
    };
    if paint_hero(ui, t, &hero) {
        match block.category_sku_id {
            _ if orbs => *action = Some(StoreAction::Page(StorePage::Quests)),
            Some(id) => view.go(Tab::Collection(id)),
            None => {}
        }
    }
    column(ui, COLUMN, |ui, w| if orbs { grid(ui, t, list, w, cards, action) } else { carousel(ui, t, "hero", list, w, cards, action) });
}

/// A section's title with room for controls at its end.
fn section(ui: &mut Ui, t: &Theme, title: &str, w: f32) -> Rect {
    ui.add_space(56.0);
    let (row, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
    let title = super::elide_text_emoji(ui, title, &bold_font(20.0), w * 0.5);
    ui.painter().text(row.left_center(), Align2::LEFT_CENTER, title, bold_font(20.0), t.header_primary);
    ui.add_space(GAP);
    row
}

#[allow(clippy::too_many_arguments)]
fn shop_shelf(ui: &mut Ui, t: &Theme, n: usize, block: &ShopBlock, list: &[&ShopProduct], cards: &Cards, view: &mut ShopView, action: &mut Option<StoreAction>) {
    column(ui, COLUMN, |ui, w| {
        let name = block.name.as_deref().unwrap_or_default();
        let row = section(ui, t, name, w);
        if let Some(id) = block.category_sku_id {
            let all = trf("Shop All {name}", &[("name", &name)]);
            let b = Button::secondary(block.button_text.as_deref().unwrap_or(&all));
            let bw = b.measure(ui).min(w * 0.45);
            if b.show_at(ui, t, Rect::from_min_max(pos2(row.right() - bw, row.top()), row.max), ui.id().with("all")).clicked() {
                view.go(Tab::Collection(id));
            }
        }
        carousel(ui, t, n, list, w, cards, action);
    });
}

/// "Find your style": the feed's products in the order picked.
#[allow(clippy::too_many_arguments)]
fn shop_feed(ui: &mut Ui, t: &Theme, block: &ShopBlock, found: Option<&(String, Option<Result<(Vec<Id>, usize), String>>)>, catalog: bool, cards: &Cards, view: &mut ShopView, action: &mut Option<StoreAction>, again: &mut Option<String>) {
    let none: &[Id] = &[];
    let ranked = block.ranked_sku_ids.as_deref().unwrap_or(none);
    let orders = block.sorted_sku_ids.as_ref();
    let recommended = orders.and_then(|o| o.recommended.as_deref()).filter(|l| !l.is_empty());
    let popular = orders.and_then(|o| o.popular.as_deref()).unwrap_or(ranked);
    column(ui, COLUMN, |ui, w| {
        let row = section(ui, t, tr("Find Your Style"), w);
        let mut end = ui.new_child(UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
        end.spacing_mut().item_spacing.x = 12.0;
        let before = view.feed;
        if Button::secondary("Shuffle!").show(&mut end, t).clicked() {
            view.feed = Feed::Random(end.input(|i| i.time).to_bits());
        }
        let mut options = vec![(Feed::Popular, "Popular"), (Feed::Recent, "Recently Added"), (Feed::PriceUp, "Price (low to high)")];
        if recommended.is_some() {
            options.insert(0, (Feed::Recommended, "Recommended for You"));
        }
        let shown = options.iter().find(|(f, _)| *f == view.feed).map_or("Shuffled", |(_, label)| label);
        super::select::Select::from_id_salt("shop_feed").width((w * 0.3).clamp(150.0, 280.0)).selected_text(tr(shown)).show_ui(&mut end, |ui| {
            for (feed, label) in options {
                super::select::option_value(ui, &mut view.feed, feed, tr(label));
            }
        });
        if w > 640.0 {
            end.label(egui::RichText::new(tr("Sort by")).font(medium(16.0)).color(t.header_primary));
        }
        if view.feed != before {
            view.feed_steps = 0;
        }
        let list = match (view.feed, found) {
            (Feed::Recent | Feed::PriceUp, Some((_, Some(Ok((ids, _)))))) => cards.find(ids),
            (Feed::Recent | Feed::PriceUp, Some((tag, Some(Err(e))))) => {
                if couldnt(ui, t, e) {
                    *again = Some(tag.clone());
                }
                return;
            }
            (Feed::Recent | Feed::PriceUp, _) => Vec::new(),
            (Feed::Random(seed), _) => cards.find(&shuffled(popular, seed)[..popular.len().min(FEED_MAX)]),
            (Feed::Recommended, _) => cards.find(recommended.unwrap_or(ranked)),
            (Feed::Popular, _) => cards.find(&popular[..popular.len().min(2 * FEED_MAX)]),
        };
        if list.is_empty() || !catalog {
            return waiting(ui, t, w, 3);
        }
        let n = (FEED_STEP * (view.feed_steps + 1)).min(FEED_MAX);
        grid(ui, t, &list[..n.min(list.len())], w, cards, action);
        // More as the end comes near, then the way to the rest.
        if n < list.len().min(FEED_MAX) {
            if ui.cursor().top() < ui.clip_rect().bottom() + CARD_H {
                view.feed_steps += 1;
                ui.ctx().request_repaint();
            }
        } else {
            ui.add_space(16.0);
            ui.vertical_centered(|ui| {
                if Button::primary("Shop All").width(320.0).show(ui, t).clicked() {
                    view.go(Tab::Browse);
                }
            });
        }
    });
}

/// `url` decoded for a logo `h` points tall, whatever its width: a banner's
/// logo is up to 3400 pixels wide, 18 MB of video memory for a corner of it.
fn logo_at(ui: &Ui, url: &str, h: f32) -> String {
    format!("{url}#fit=1x{}", (h * ui.ctx().pixels_per_point()).ceil() as u32)
}

/// A text block over a picture across the column.
fn wide_banner(ui: &mut Ui, t: &Theme, block: &ShopBlock, w: f32) {
    ui.add_space(32.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, (w * 358.0 / 2120.0).max(182.0)), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    ui.painter().rect_filled(rect, 16.0, Color32::BLACK);
    if let Some(url) = &block.wide_banner_url {
        super::paint_cover_moving(ui, rect, url, block.wide_banner_animated_url.as_deref(), Rounding::same(16.0), vec2(1.0, 0.5), 1.0);
    }
    ui.painter().rect_stroke(rect.shrink(0.5), 16.0, Stroke::new(1.0_f32, t.border_subtle));
    let text = |s: &Option<String>, font, color: Color32| ui.painter().layout(s.clone().unwrap_or_default(), font, color, 400.0_f32.min(w - 48.0));
    // (White on Discord's dark picture, in every theme.)
    let (title, body) = (text(&block.title, bold_font(20.0), Color32::WHITE), text(&block.body, FontId::proportional(14.0), Color32::from_gray(200)));
    let logo_h = if block.logo_url.is_some() { 36.0 + 12.0 } else { 0.0 };
    let mut at = pos2(rect.left() + 32.0, rect.center().y - (logo_h + title.size().y + 8.0 + body.size().y) / 2.0);
    if let Some(url) = &block.logo_url {
        let logo = egui::Image::new(logo_at(ui, url, 36.0));
        if let Ok(egui::load::TexturePoll::Ready { texture }) = logo.load_for_size(ui.ctx(), vec2(216.0, 36.0)) {
            logo.paint_at(ui, Rect::from_min_size(at, texture.size * (36.0 / texture.size.y.max(1.0))));
        }
        at.y += logo_h;
    }
    let below = at.y + title.size().y + 8.0;
    ui.painter().galley(at, title, Color32::WHITE);
    ui.painter().galley(pos2(at.x, below), body, Color32::WHITE);
}

// ---- Browse ------------------------------------------------------------------

fn browse_controls(ui: &mut Ui, t: &Theme, view: &mut ShopView, w: f32) {
    let (row, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
    let mut end = ui.new_child(UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
    end.spacing_mut().item_spacing.x = 10.0;
    let shown = view.show_filters.unwrap_or_else(|| roomy(ui));
    // The label, then its icon.
    let label = tr(if shown { "Hide Filters" } else { "Show Filters" });
    let g = end.painter().layout_no_wrap(label.to_owned(), medium(16.0), t.header_primary);
    let (r, resp) = end.allocate_exact_size(vec2(g.size().x + 56.0, 40.0), Sense::click());
    end.painter().rect(r, 8.0, if resp.hovered() { overlay(0.16) } else { overlay(0.1) }, Stroke::new(1.0_f32, overlay(0.08)));
    end.painter().galley(pos2(r.left() + 16.0, r.center().y - g.size().y / 2.0), g, t.header_primary);
    paint_icon(end.painter(), Rect::from_center_size(pos2(r.right() - 25.0, r.center().y), vec2(20.0, 20.0)), icon::FILTERS, t.header_primary);
    super::a11y(&resp, egui::WidgetType::Button, label);
    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        view.show_filters = Some(!shown);
    }
    let before = view.filters.order();
    let mut sort = before;
    super::select::Select::from_id_salt("shop_sort").width((w * 0.3).clamp(150.0, 200.0)).selected_text(tr(sort.label())).show_ui(&mut end, |ui| {
        for s in [Sort::Recent, Sort::Popular, Sort::PriceUp, Sort::PriceDown, Sort::Relevance] {
            if s != Sort::Relevance || view.filters.relevance() {
                super::select::option_value(ui, &mut sort, s, tr(s.label()));
            }
        }
    });
    if sort != before {
        view.look_for(Filters { sort: Some(sort), ..view.filters.clone() });
    }
    if w > 480.0 {
        end.label(egui::RichText::new(tr("Sort by")).font(medium(16.0)).color(t.header_primary));
    }
}

/// Room for the filters beside the cards (Discord's windows from 1400 px).
fn roomy(ui: &Ui) -> bool {
    ui.ctx().screen_rect().width() >= 1400.0
}

/// Browse's filters, down the page's right side.
fn filter_panel(ui: &mut Ui, t: &Theme, view: &mut ShopView) {
    if !view.show_filters.unwrap_or_else(|| roomy(ui)) {
        return;
    }
    SidePanel::right("shop_filters").exact_width(260.0).resizable(false).show_separator_line(false).frame(Frame::none().fill(t.bg_primary)).show_inside(ui, |ui| {
        let edge = ui.max_rect();
        ui.painter().vline(edge.left() + 0.5, edge.y_range(), Stroke::new(1.0_f32, t.border_subtle));
        super::scroll::vertical().id_salt("shop_filters_list").auto_shrink([false, false]).show(ui, |ui| {
            Frame::none().inner_margin(Margin::symmetric(12.0, 15.0)).show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let mut f = view.filters.clone();
                let mut changed = false;
                let heading = |ui: &mut Ui, label: &str| {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
                    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, tr(label), bold_font(16.0), t.header_primary);
                    ui.add_space(8.0);
                };
                let check = |ui: &mut Ui, on: &mut bool, label: &str| {
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
                    let b = Rect::from_min_size(pos2(r.left(), r.center().y - 10.0), vec2(20.0, 20.0));
                    if *on {
                        ui.painter().rect_filled(b, 4.0, t.accent);
                        super::select::paint_tick(ui.painter(), b.center(), 16.0, Color32::WHITE);
                    } else {
                        ui.painter().rect_stroke(b.shrink(0.5), 4.0, Stroke::new(1.0_f32, if resp.hovered() { t.interactive_hover } else { overlay(0.4) }));
                    }
                    ui.painter().text(pos2(r.left() + 32.0, r.center().y), Align2::LEFT_CENTER, tr(label), FontId::proportional(16.0), t.text_normal);
                    super::a11y(&resp, egui::WidgetType::Checkbox, tr(label));
                    let clicked = resp.on_hover_cursor(CursorIcon::PointingHand).clicked();
                    *on ^= clicked;
                    clicked
                };
                heading(ui, "Item Type");
                for (on, (_, label)) in f.kinds.iter_mut().zip(KINDS) {
                    changed |= check(ui, on, label);
                }
                ui.add_space(16.0);
                heading(ui, "Show Only");
                changed |= check(ui, &mut f.orbs, "Orbs Eligible");
                changed |= check(ui, &mut f.collabs, "Collabs");
                ui.add_space(16.0);
                heading(ui, "Colors");
                let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 80.0), Sense::hover());
                for (i, (on, (name, hex))) in f.colors.iter_mut().zip(COLORS).enumerate() {
                    let c = area.min + vec2(18.0 + 44.0 * (i % 5) as f32, 18.0 + 44.0 * (i / 5) as f32);
                    let r = Rect::from_center_size(c, vec2(36.0, 36.0));
                    let resp = ui.interact(r, ui.id().with(("color", i)), Sense::click());
                    let color = Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
                    super::gradient::rounded_rect(ui.painter(), r, 18.0, 180.0, &[(0.0, color), (0.5, color), (1.0, color.lerp_to_gamma(Color32::BLACK, 0.3))]);
                    ui.painter().circle_stroke(c, 17.5, Stroke::new(1.0_f32, overlay(0.12)));
                    if *on {
                        ui.painter().circle_stroke(c, 20.0, Stroke::new(2.0_f32, t.accent));
                        super::select::paint_tick(ui.painter(), c, 20.0, if name == "WHITE" { Color32::BLACK } else { Color32::WHITE });
                    }
                    super::a11y(&resp, egui::WidgetType::Checkbox, name.to_lowercase());
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        (*on, changed) = (!*on, true);
                    }
                }
                ui.add_space(24.0);
                heading(ui, "Theme");
                let (w, left) = (ui.available_width(), ui.cursor().left());
                let mut at = ui.cursor().min;
                for (i, (on, (name, label, paths))) in f.themes.iter_mut().zip(THEMES).enumerate() {
                    // ("Gaming" is Discord's label here in French too.)
                    let label = if name == "GAMING" { label } else { tr(label) };
                    let g = ui.painter().layout_no_wrap(label.to_owned(), medium(16.0), t.header_primary);
                    let size = vec2(g.size().x + 50.0, 38.0);
                    if at.x > left && at.x + size.x > left + w {
                        at = pos2(left, at.y + 47.0);
                    }
                    let r = Rect::from_min_size(at, size);
                    at.x += size.x + 8.0;
                    let resp = ui.interact(r, ui.id().with(("theme", i)), Sense::click());
                    let fill = if *on { t.accent } else if resp.hovered() { overlay(0.16) } else { overlay(0.08) };
                    ui.painter().rect(r, 19.0, fill, Stroke::new(1.0_f32, overlay(0.08)));
                    let fg = if *on { Color32::WHITE } else { t.header_primary };
                    svg(ui, &format!("shop-{name}"), paths, fg, pos2(r.left() + 21.0, r.center().y), 16.0);
                    ui.painter().galley_with_override_text_color(pos2(r.left() + 36.0, r.center().y - g.size().y / 2.0), g, fg);
                    super::a11y(&resp, egui::WidgetType::Checkbox, label);
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        (*on, changed) = (!*on, true);
                    }
                }
                ui.allocate_exact_size(vec2(w, at.y + 38.0 - ui.cursor().top()), Sense::hover());
                if f.any() {
                    ui.add_space(24.0);
                    if Button::secondary("Reset Filters").width(w).show(ui, t).clicked() {
                        (f, changed) = (Filters { sort: f.sort, ..Default::default() }, true);
                        view.typed.clear();
                    }
                }
                if changed {
                    view.look_for(f);
                }
            });
        });
    });
}

/// A collection's banner in Browse; true when clicked.
fn catalog_banner(ui: &mut Ui, t: &Theme, cat: &ShopCategory, w: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 180.0), Sense::click());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, 16.0, t.bg_secondary_alt);
        if let Some(url) = &cat.catalog_banner_url {
            super::paint_cover_moving(ui, rect, url, cat.catalog_banner_animated_url.as_deref(), Rounding::same(16.0), vec2(0.0, 0.5), 1.0);
        } else {
            ui.painter().text(rect.left_center() + vec2(32.0, 0.0), Align2::LEFT_CENTER, &cat.name, bold_font(32.0), t.header_primary);
        }
        let c = pos2(rect.right() - 36.0, rect.center().y);
        ui.painter().circle_filled(c, 16.0, Color32::from_black_alpha(if resp.hovered() { 220 } else { 160 }));
        paint_icon(ui.painter(), Rect::from_center_size(c, vec2(18.0, 18.0)), icon::CHEVRON_SMALL_RIGHT, Color32::WHITE);
    }
    super::a11y(&resp, egui::WidgetType::Button, &cat.name);
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn nothing_found(ui: &mut Ui, t: &Theme) {
    ui.add_space(48.0);
    ui.vertical_centered(|ui| {
        let art = "https://cdn.discordapp.com/assets/content/a72233587aaf964fc327663677974641a235719ad6445da58f931094cb799f66.png";
        ui.add(egui::Image::new(art).max_height(160.0));
        ui.add_space(16.0);
        ui.label(egui::RichText::new(tr("No results found")).font(bold_font(20.0)).color(t.header_primary));
        ui.add_space(8.0);
        ui.label(egui::RichText::new(tr("Try other filters or another search.")).size(16.0).color(t.text_muted));
    });
}

/// A search that failed; true to ask again.
fn couldnt(ui: &mut Ui, t: &Theme, e: &str) -> bool {
    loading_or_error::<()>(ui, t, &Some(Err(e.to_owned())), "the Shop");
    try_again(ui, t)
}

// ---- Cards -------------------------------------------------------------------

fn grid(ui: &mut Ui, t: &Theme, list: &[&ShopProduct], w: f32, cards: &Cards, action: &mut Option<StoreAction>) {
    let (cols, card_w) = shop_cols(w);
    for row in list.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for p in row {
                tile(ui, t, p, card_w, cards, action);
            }
        });
        ui.add_space(GAP);
    }
}

/// A row of cards that arrows (or a sideways wheel) move along.
fn carousel(ui: &mut Ui, t: &Theme, key: impl std::hash::Hash, list: &[&ShopProduct], w: f32, cards: &Cards, action: &mut Option<StoreAction>) {
    let (row, _) = ui.allocate_exact_size(vec2(w, CARD_H), Sense::hover());
    if !ui.is_rect_visible(row) {
        return;
    }
    let step = CARD_MIN + GAP;
    let max = (list.len() as f32 * step - GAP - w).max(0.0);
    let id = egui::Id::new(("shop_row", egui::Id::new(key)));
    let mut to: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    if ui.rect_contains_pointer(row) {
        to -= ui.input(|i| i.smooth_scroll_delta.x);
    }
    to = to.clamp(0.0, max);
    let at = ui.ctx().animate_value_with_time(id.with("at"), to, if super::animating() { 0.25 } else { 0.0 });
    let mut inner = ui.new_child(UiBuilder::new().max_rect(row));
    inner.set_clip_rect(ui.clip_rect().intersect(row.expand(1.0)));
    for (i, p) in list.iter().enumerate() {
        let r = Rect::from_min_size(row.min + vec2(i as f32 * step - at, 0.0), vec2(CARD_MIN, CARD_H));
        if r.right() > row.left() && r.left() < row.right() {
            tile(&mut inner.new_child(UiBuilder::new().id_salt(("card", i)).max_rect(r)), t, p, CARD_MIN, cards, action);
        }
    }
    for (back, shown) in [(true, to > 0.0), (false, to < max)] {
        if !shown {
            continue;
        }
        let r = Rect::from_center_size(pos2(if back { row.left() + 28.0 } else { row.right() - 28.0 }, row.center().y), vec2(38.0, 38.0));
        let resp = ui.interact(r, id.with(back), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        ui.painter().rect(r, 8.0, if resp.hovered() { Color32::from_gray(38) } else { Color32::from_black_alpha(225) }, Stroke::new(1.0_f32, overlay(0.12)));
        paint_icon(ui.painter(), Rect::from_center_size(r.center(), vec2(20.0, 20.0)), if back { icon::ARROW_LEFT } else { icon::ARROW_RIGHT }, Color32::WHITE);
        super::a11y(&resp, egui::WidgetType::Button, tr(if back { "Previous" } else { "Next" }));
        if resp.clicked() {
            let page = ((w + GAP) / step).floor().max(1.0) * step;
            to = (to + if back { -page } else { page }).clamp(0.0, max);
        }
    }
    ui.data_mut(|d| d.insert_temp(id, to));
}

/// A product's card with its heart, once your wishlist is known.
fn tile(ui: &mut Ui, t: &Theme, p: &ShopProduct, w: f32, cards: &Cards, action: &mut Option<StoreAction>) {
    let card = ui.scope(|ui| product_card(ui, t, p, w, &cards.who));
    if card.inner.is_some() {
        *action = card.inner;
    }
    let Some(wished) = cards.wished else { return };
    let rect = card.response.rect;
    if !ui.is_rect_visible(rect) {
        return;
    }
    let sku = p.shown(ui.data(|d| d.get_temp(variant_id(p.sku_id))).unwrap_or(0)).sku_id;
    let on = wished.contains(&sku);
    if !on && !ui.rect_contains_pointer(rect) {
        return;
    }
    let r = Rect::from_min_size(pos2(rect.right() - 44.0, rect.top() + 12.0), vec2(32.0, 32.0));
    let resp = ui.interact(r, card.response.id.with("wish"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    ui.painter().rect_filled(r, 8.0, Color32::from_black_alpha(if resp.hovered() { 200 } else { 140 }));
    let tip = if on { "Remove from Wishlist" } else { "Add to Wishlist" };
    heart(ui, r.center(), on);
    super::a11y(&resp, egui::WidgetType::Button, tr(tip));
    if resp.on_hover_text(tr(tip)).clicked() {
        *action = Some(StoreAction::Wish(sku, !on));
    }
}

/// The wishlist's heart: pink once it's on it.
fn heart(ui: &Ui, c: egui::Pos2, on: bool) {
    if on {
        svg(ui, "shop-heart-on", HEART, Color32::from_rgb(0xff, 0x1a, 0x5e), c, 18.0);
    } else {
        svg(ui, "shop-heart-outline", HEART_OUTLINE, Color32::WHITE, c, 18.0);
    }
}

/// A card's colour, and the one it fades to under its text: black where the
/// theme lets the window show through, as in Discord's darkest theme.
fn card_colors(t: &Theme) -> [Color32; 2] {
    if super::liquid::on() || t.bg_secondary.a() < 255 { [Color32::BLACK; 2] } else { [t.bg_secondary_alt, t.bg_secondary] }
}

/// One product as Discord's card: the item on a blank avatar, name or
/// profile, its name and price at the foot, where the button rises under
/// the pointer. A click shows it whole, a right click its menu.
pub(super) fn product_card(ui: &mut Ui, t: &Theme, group: &ShopProduct, w: f32, who: &Shopper) -> Option<StoreAction> {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, CARD_H), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if !ui.is_rect_visible(rect) {
        return None;
    }
    // The same item in several colours: the picked one is on show.
    let picked = ui.data(|d| d.get_temp(variant_id(group.sku_id))).unwrap_or(0usize);
    let p = group.shown(picked);
    let hovered = ui.rect_contains_pointer(rect);
    let ([back, ground], round) = (card_colors(t), super::liquid::corner(8.0, CARD_H));
    // (A gradient, which a glass theme leaves alone.)
    super::gradient::rounded_rect(ui.painter(), rect, round, 180.0, &[(0.0, back), (1.0, back)]);
    // Discord's 0.25 s, easing out.
    let lift = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("lift"), hovered, if super::animating() { 0.25 } else { 0.0 }, egui::emath::easing::cubic_out);
    // (A bundle's ready-made picture grows instead: 0.3 s, easing in and out.)
    let zoom = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("zoom"), hovered, if super::animating() { 0.3 } else { 0.0 }, egui::emath::easing::sin_in_out);
    let ready_made = p.preview_assets.as_ref().is_some_and(|a| a.fg_static.is_some());
    let mut art = ui.new_child(UiBuilder::new().max_rect(rect));
    art.set_clip_rect(ui.clip_rect().intersect(rect.shrink(1.0)));
    let zone = Rect::from_min_max(rect.min, rect.max - vec2(0.0, 56.0)).translate(vec2(0.0, if ready_made { 0.0 } else { -6.0 * lift }));
    product_art(&art, t, rect, zone, p, who, (hovered, 1.0 + 0.08 * zoom));
    let foot = Rect::from_min_max(pos2(rect.left(), rect.bottom() - if p.kind == 1000 { 100.0 } else { 146.0 }), rect.max);
    if ready_made {
        // Discord's two shades, the second over the first as it's hovered.
        let shade = |stops: &[(f32, f32)], a: f32| {
            let stops: Vec<_> = stops.iter().map(|(at, alpha)| (*at, ground.gamma_multiply(alpha * a))).collect();
            super::gradient::rounded_rect(ui.painter(), foot, round, 180.0, &stops);
        };
        shade(&[(0.26, 0.0), (0.34, 0.15), (0.42, 0.38), (0.5, 0.58), (0.58, 0.72), (0.7, 0.85), (0.85, 0.9), (1.0, 0.92)], 1.0);
        if lift > 0.0 {
            shade(&[(0.0, 0.0), (0.09, 0.12), (0.18, 0.4), (0.28, 0.78), (0.38, 0.95), (0.48, 1.0), (1.0, 1.0)], lift);
        }
    } else {
        super::gradient::rounded_rect(ui.painter(), foot, round, 180.0, &[(0.0, Color32::TRANSPARENT), (0.7, ground.gamma_multiply(0.8)), (1.0, ground)]);
    }
    ui.painter().rect_stroke(rect.shrink(1.0), round, Stroke::new(2.0_f32, overlay(egui::lerp(0.08..=0.16, lift))));

    let orbs = orb_price(p);
    let money = if who.nitro { p.nitro_price().or(p.regular_price()) } else { p.regular_price() }.filter(|m| m.currency != "discord_orb");
    let exclusive = orbs.is_some() && money.is_none();
    let badge = p.badge_override.clone().or_else(|| exclusive.then(|| tr("Orbs Exclusive").to_owned()));
    if let Some(badge) = badge.filter(|b| !b.trim().is_empty()) {
        let orb = if p.badge_override.is_none() { 13.0 } else { 0.0 };
        let ink = Color32::from_gray(10);
        let g = ui.painter().layout_no_wrap(badge.to_uppercase(), bold_font(10.0), ink);
        let pill = Rect::from_min_size(rect.min + vec2(13.0, 13.0), vec2(g.size().x + 16.0 + orb, 17.0));
        ui.painter().rect_filled(pill, 8.5, Color32::WHITE);
        if orb > 0.0 {
            paint_icon(ui.painter(), Rect::from_center_size(pos2(pill.left() + 13.0, pill.center().y), vec2(12.0, 12.0)), icon::ORBS, ink);
        }
        ui.painter().galley(pos2(pill.left() + 8.0 + orb, pill.center().y - g.size().y / 2.0), g, ink);
    }

    let (left, right) = (rect.left() + 14.0, rect.right() - 14.0);
    // Under the pointer the price gives way to the button.
    let rise = if money.is_some() { lift } else { 0.0 };
    let (name_y, price_y) = (rect.bottom() - egui::lerp(47.0..=60.0, rise), rect.bottom() - 23.0);
    let dots = swatches(ui, t, group, picked, resp.id, pos2(right, egui::lerp(price_y..=name_y, rise)), hovered);
    // A bundle: how many things are in it, before its name.
    let mut x = left;
    if p.kind == 1000 && !p.items.is_empty() {
        x = ui.painter().text(pos2(x, name_y), Align2::LEFT_CENTER, trf("{n} items", &[("n", &p.items.len())]), bold_font(14.0), t.header_primary).right() + 4.0;
    }
    let name = super::elide_text_emoji(ui, &group.name, &medium(14.0), if rise > 0.0 { dots - 6.0 } else { right } - x);
    ui.painter().text(pos2(x, name_y), Align2::LEFT_CENTER, name, medium(14.0), t.header_primary);
    let price = money.map(|m| m.display_in(crate::i18n::locale())).or(orbs.map(|o| o.amount.to_string())).unwrap_or_default();
    let mut buy = false;
    if rise > 0.0 {
        // (Not a `scope`: that takes a place in the row, and the cards after moved.)
        {
            let ui = &mut ui.new_child(UiBuilder::new().max_rect(rect));
            ui.multiply_opacity(rise);
            let top = rect.bottom() - 44.0 + 6.4 * (1.0 - rise);
            let gift = Rect::from_min_size(pos2(right - 32.0, top), vec2(32.0, 32.0));
            let b = Rect::from_min_max(pos2(left, top), pos2(gift.left() - 8.0, gift.bottom()));
            let label = trf("Buy for {price}", &[("price", &price)]);
            buy = Button::primary(&label).size(Size::Sm).show_at(ui, t, b, resp.id.with("buy")).clicked();
            buy |= Button::primary("").size(Size::Sm).icon(icon::GIFT).show_at(ui, t, gift, resp.id.with("gift")).on_hover_text(tr("Send as a Gift")).clicked();
        }
    }
    if buy {
        return Some(StoreAction::Open(product_url(p.sku_id)));
    }
    if rise < 1.0 {
        let faded = |c: Color32| c.gamma_multiply(1.0 - rise);
        // (More Orbs than you have: greyed.)
        let short = exclusive && who.orbs.is_some_and(|have| orbs.is_some_and(|o| o.amount > have));
        let color = faded(if short { t.text_muted } else { t.header_primary });
        let mark = if exclusive { Some(icon::ORBS) } else { (who.nitro && p.nitro_price().is_some()).then_some(icon::NITRO) };
        let mut x = left;
        if let Some(mark) = mark {
            paint_icon(ui.painter(), Rect::from_center_size(pos2(x + 8.0, price_y), vec2(16.0, 16.0)), mark, color);
            x += 21.0;
        }
        let end = ui.painter().text(pos2(x, price_y), Align2::LEFT_CENTER, &price, bold_font(14.0), color).right();
        if let Some(off) = p.bundle_discount() {
            ui.painter().text(pos2(end + 4.0, price_y), Align2::LEFT_CENTER, format!("(-{off}%)"), bold_font(14.0), faded(Color32::from_rgb(0x3f, 0xa3, 0x63)));
        }
    }
    super::a11y(&resp, egui::WidgetType::Button, format!("{} {price}", group.name));
    let tip = p.about();
    let resp = if tip.is_empty() { resp } else { resp.on_hover_text(&tip) };
    if resp.secondary_clicked() {
        return resp.interact_pointer_pos().map(|at| StoreAction::More(p.sku_id, at));
    }
    resp.clicked().then_some(StoreAction::Item(p.sku_id))
}

/// A product's colours, ending at `end`: overlapping dots, spread out under
/// the pointer. Returns where they start.
fn swatches(ui: &mut Ui, t: &Theme, group: &ShopProduct, picked: usize, id: egui::Id, end: egui::Pos2, open: bool) -> f32 {
    let n = group.variants.len();
    if n < 2 {
        return end.x;
    }
    // (Four at most: more, and a "+" stands for the rest.)
    let shown = if n > 4 { 3 } else { n };
    let picked = picked.min(n - 1);
    let first = picked.saturating_sub(shown - 1);
    let step = if open { 26.0 } else { 15.0 };
    let more = if n > shown { step } else { 0.0 };
    let x = |i: usize| end.x - 10.0 - more - (first + shown - 1 - i) as f32 * step;
    let ring = card_colors(t)[1];
    if more > 0.0 {
        let c = pos2(end.x - 10.0, end.y);
        ui.painter().circle(c, 8.0, Color32::from_gray(48), Stroke::new(1.0_f32, overlay(0.3)));
        ui.painter().text(c, Align2::CENTER_CENTER, "+", bold_font(12.0), Color32::WHITE);
    }
    // The picked one over the others.
    let mut order: Vec<usize> = (first..first + shown).collect();
    order.sort_by_key(|i| std::cmp::Reverse(i.abs_diff(picked)));
    for i in order {
        let v = &group.variants[i];
        let c = pos2(x(i), end.y);
        let [r, g, b] = v.swatch().unwrap_or([128; 3]);
        let color = Color32::from_rgb(r, g, b);
        if i == picked {
            ui.painter().circle_filled(c, 11.0, ring);
            ui.painter().circle_filled(c, 7.5, color);
            ui.painter().circle_stroke(c, 9.5, Stroke::new(1.0_f32, t.header_primary));
        } else {
            ui.painter().circle_filled(c, if open { 11.0 } else { 9.0 }, ring);
            ui.painter().circle_filled(c, if open { 10.0 } else { 8.0 }, color);
        }
        if open {
            let dot = ui.interact(Rect::from_center_size(c, vec2(24.0, 24.0)), id.with(("colour", i)), Sense::click());
            let name = v.variant_label.as_deref().unwrap_or(&v.name);
            super::a11y(&dot, egui::WidgetType::RadioButton, name);
            if dot.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(name).clicked() {
                ui.data_mut(|d| d.insert_temp(variant_id(group.sku_id), i));
            }
        }
    }
    x(first) - 10.0
}

/// A blank avatar: one of Velora's own (see `net_images::default_avatar`).
fn blank_avatar(ui: &Ui, rect: Rect) {
    egui::Image::new("https://cdn.discordapp.com/embed/avatars/0.png").rounding(rect.width() / 2.0).paint_at(ui, rect);
}

/// A Nitro coin on two others, as Discord draws its credits. The coin on top
/// floats and sways: close to Discord's, a Rive animation this can't play.
fn nitro_coins(ui: &Ui, c: egui::Pos2) {
    let sway = if super::animating() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        (ui.input(|i| i.time) * std::f64::consts::TAU / 3.0).sin() as f32
    } else {
        0.0
    };
    let coin = |c: egui::Pos2, size: egui::Vec2, tilt: egui::emath::Rot2, fill: Color32| {
        let ring: Vec<_> = (0..48).map(|i| c + tilt * (size * egui::Vec2::angled(i as f32 / 48.0 * std::f32::consts::TAU))).collect();
        ui.painter().add(egui::Shape::convex_polygon(ring, fill, Stroke::new(1.5_f32, Color32::from_rgb(0xf0, 0x8c, 0xf5))));
    };
    let [edge, side, face] = [Color32::from_rgb(0x3a, 0x2f, 0xa8), Color32::from_rgb(0x7a, 0x45, 0xd6), Color32::from_rgb(0xc5, 0x4f, 0xe6)];
    let flat = egui::emath::Rot2::IDENTITY;
    for (y, fill) in [(48.0, edge), (41.0, side), (35.0, edge), (28.0, side)] {
        coin(c + vec2(-2.0, y), vec2(46.0, 13.0), flat, fill);
    }
    let tilt = egui::emath::Rot2::from_angle(0.45 + 0.08 * sway);
    let c = c + vec2(0.0, 3.0 * sway);
    coin(c + vec2(4.0, -13.0), vec2(35.0, 42.0), tilt, edge);
    coin(c + vec2(-1.0, -16.0), vec2(35.0, 42.0), tilt, face);
    coin(c + vec2(-1.0, -16.0), vec2(28.0, 34.0), tilt, side);
    ui.painter().text(c + vec2(-1.0, -16.0), Align2::CENTER_CENTER, icon::NITRO, icon_font(36.0), Color32::from_rgb(0xff, 0xd3, 0xf6));
}

/// `product` in use, in `zone` (or across the whole `card`), as Discord
/// previews each kind.
fn product_art(ui: &Ui, t: &Theme, card: Rect, zone: Rect, product: &ShopProduct, who: &Shopper, (hovered, zoom): (bool, f32)) {
    let round = Rounding::same(8.0);
    let cover = |url: &str, rect: Rect, keep: egui::Vec2| paint_cover_at(ui, rect, &super::fitted(ui, url, rect.size()), round, keep);
    if let Some(url) = product.preview_assets.as_ref().and_then(|a| a.fg_static.as_deref()) {
        if let Some(back) = product.preview_assets.as_ref().and_then(|a| a.bg_static.as_deref()) {
            cover(back, card, vec2(0.5, 0.5));
        }
        let moving = product.preview_assets.as_ref().and_then(|a| a.fg_video.as_deref()).filter(|_| hovered);
        return super::paint_cover_moving(ui, card, url, moving, round, vec2(0.5, 1.0), zoom);
    }
    let Some(item) = product.items.iter().find(|i| i.kind == 3 || i.preview().is_some()) else {
        // The Orbs badge, else Nitro credits.
        if product.sku_id == ORB_BADGE_SKU {
            super::paint_cover_moving(ui, Rect::from_center_size(zone.center(), vec2(164.0, 164.0)), ORB_BADGE, Some(ORB_BADGE_VIDEO), Rounding::ZERO, vec2(0.5, 0.5), 1.0);
        } else {
            nitro_coins(ui, zone.center());
        }
        return;
    };
    match (item.kind, item.preview()) {
        (0, Some(still)) => {
            let avatar = Rect::from_center_size(zone.center(), vec2(120.0, 120.0));
            if hovered {
                paint_avatar(ui, avatar, Some(who.me.avatar_or_default(256)), who.me.display_name());
            } else {
                blank_avatar(ui, avatar);
            }
            let playing = hovered && super::animating() && item.asset.as_deref().is_some_and(|a| a.starts_with("a_"));
            let moving = playing.then(|| crate::video::frame_uri(&still.replace("passthrough=false", "passthrough=true"), true)).flatten();
            egui::Image::new(moving.unwrap_or_else(|| still.replace("size=160", "size=240"))).paint_at(ui, avatar.expand(12.0));
        }
        (2, Some(plate)) => {
            for (n, fade) in [(-2.0, 0.35), (-1.0, 0.8), (1.0, 0.45), (2.0, 0.15)] {
                let y = zone.center().y + 46.0 * n;
                let ink = overlay(0.09 * fade);
                ui.painter().circle_filled(pos2(card.left() + 33.0, y), 16.0, ink);
                ui.painter().circle(pos2(card.left() + 44.0, y + 11.0), 5.5, ink, Stroke::new(2.0_f32, card_colors(t)[0]));
                ui.painter().rect_filled(Rect::from_min_size(pos2(card.left() + 62.0, y - 6.5), vec2(card.width() * 0.44, 13.0)), 6.5, ink);
            }
            let row = Rect::from_center_size(zone.center(), vec2(card.width() - 16.0, 42.0));
            let moving = super::plate_video(&plate);
            super::paint_cover_moving(ui, row, &plate, Some(&moving).filter(|_| hovered).map(String::as_str), round, vec2(1.0, 0.5), 1.0);
            let avatar = Rect::from_center_size(pos2(card.left() + 33.0, row.center().y), vec2(32.0, 32.0));
            if hovered {
                paint_avatar(ui, avatar, Some(who.me.avatar_or_default(64)), who.me.display_name());
                ui.painter().text(pos2(card.left() + 60.0, row.center().y), Align2::LEFT_CENTER, crate::streamer::name(who.me), medium(16.0), Color32::WHITE);
            } else {
                blank_avatar(ui, avatar);
                ui.painter().circle(avatar.right_bottom() - vec2(5.0, 5.0), 5.5, Color32::from_gray(130), Stroke::new(2.0_f32, Color32::from_gray(24)));
                ui.painter().rect_filled(Rect::from_min_size(pos2(card.left() + 62.0, row.center().y - 6.5), vec2(card.width() * 0.5, 13.0)), 6.5, Color32::from_rgba_unmultiplied(150, 149, 154, 128));
            }
        }
        (3, _) => {
            let Some((shapes, past)) = super::profile_frame::shop_frame(item) else { return };
            let w = (card.width() - 48.0) / (1.0 + 2.0 * past.x);
            let profile = Rect::from_min_size(pos2(card.center().x - w / 2.0, zone.top() + 16.0 + past.y * w), vec2(w, w * 352.0 / 180.0));
            let shapes = shapes(ui.ctx(), profile);
            ui.painter().extend(shapes.back);
            ui.painter().rect_filled(profile, 4.0, if t.light { Color32::from_gray(240) } else { Color32::from_rgb(24, 24, 27) });
            egui::Image::new(super::fitted(ui, FRAME_PROFILE, profile.size())).rounding(4.0).paint_at(ui, profile);
            ui.painter().rect_stroke(profile, 4.0, Stroke::new(1.0_f32, overlay(0.2)));
            ui.painter().extend(shapes.front);
        }
        (_, Some(effect)) => {
            paint_cover_at(ui, card, EFFECT_PROFILE, round, vec2(0.5, 0.0));
            let playing = hovered && super::animating() && {
                let layers = serde_json::json!({ "effects": item.effects });
                super::profile_effect::paint_effect(ui, card, &layers, item.sku_id, 0, CARD_EFFECT_SLOT, false)
            };
            if !hovered {
                super::profile_effect::rewind(ui.ctx(), item.sku_id, CARD_EFFECT_SLOT);
            }
            // (Its picture stays until the effect plays.)
            if !playing {
                cover(&effect, card, vec2(0.5, 0.0));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shop_lays_out_four_and_finds_orb_prices() {
        assert_eq!(shop_cols(1080.0), (4, 252.0));
        assert_eq!((shop_cols(1079.0).0, shop_cols(516.0).0, shop_cols(200.0).0), (4, 2, 1));
        let p: ShopProduct = serde_json::from_value(serde_json::json!({ "prices": { "0": { "country_prices": { "prices": [{ "amount": 4100, "currency": "discord_orb", "exponent": 0 }] } } } })).unwrap();
        assert_eq!(orb_price(&p).map(|m| m.amount), Some(4100));
        assert!(orb_price(&ShopProduct::default()).is_none());
    }

    #[test]
    fn a_hovered_card_leaves_the_next_one_in_place() {
        let ctx = egui::Context::default();
        crate::style::install_fonts(&ctx);
        let t = Theme::default();
        let me = discord::model::User::default();
        let p: ShopProduct = serde_json::from_value(serde_json::json!({ "sku_id": "1", "name": "Pack", "type": 1000, "prices": { "0": { "country_prices": { "prices": [{ "amount": 899, "currency": "eur", "exponent": 2 }] } } } })).unwrap();
        let mut frame = |time: f64, pointer: egui::Pos2| {
            let mut next = 0.0;
            let input = egui::RawInput { time: Some(time), events: vec![egui::Event::PointerMoved(pointer)], ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = GAP;
                        let who = Shopper { me: &me, nitro: false, orbs: None };
                        product_card(ui, &t, &p, 200.0, &who);
                        next = ui.cursor().left();
                    });
                });
            });
            next
        };
        let still = frame(0.0, pos2(900.0, 900.0));
        for i in 1..6 {
            assert_eq!(frame(i as f64 * 0.1, pos2(100.0, 100.0)), still);
        }
    }

    #[test]
    fn filters_ask_for_what_is_picked() {
        let mut f = Filters::default();
        assert!(f.idle());
        assert!(Filters { sort: Some(Sort::PriceUp), ..Default::default() }.path(20, 20).starts_with("/shop/search?offset=20&limit=20&sort_type=price&sort_direction=asc&"));
        f.kinds[1] = true;
        assert!(!f.idle() && f.path(0, 5).contains("sort_type=popularity") && f.path(0, 5).ends_with("&item_types=NAMEPLATE"));
        (f.colors[1], f.themes[2], f.orbs, f.collabs) = (true, true, true, true);
        f.text = "a&b".into();
        let path = f.path(0, 5);
        assert!(path.contains("sort_type=relevance") && path.contains("&search=a%26b"), "{path}");
        assert!(path.contains("&colors=COLLECTIBLES_COLOR_BLUE&themes=COLLECTIBLES_THEME_CUTE_COZY&orbs_eligible=true&is_first_party=false"), "{path}");
        // Relevance means nothing once there's nothing to be relevant to.
        assert!(Filters { sort: Some(Sort::Relevance), ..Default::default() }.idle());
    }

    #[test]
    fn a_colour_leads_to_its_product() {
        let shop: Shop = serde_json::from_value(serde_json::json!({ "categories": [{ "products": [{ "sku_id": "1", "type": 2000, "variants": [{ "sku_id": "1" }, { "sku_id": "2" }] }, { "sku_id": "3" }] }] })).unwrap();
        let index = index([&shop].into_iter());
        assert_eq!([1, 2, 3].map(|n| index[&Id(n)].sku_id), [Id(1), Id(1), Id(3)]);
    }

    #[test]
    fn shuffling_keeps_everything() {
        let ids: Vec<Id> = (1..50).map(Id).collect();
        let (a, b) = (shuffled(&ids, 1), shuffled(&ids, 2));
        assert!(a != b && a == shuffled(&ids, 1));
        assert_eq!(a.iter().collect::<HashSet<_>>().len(), ids.len());
    }

    #[test]
    fn hero_backgrounds_are_read() {
        assert_eq!(css_gradient("linear-gradient(180deg, #14140D 0%, #3E4231 100%)"), Some([Color32::from_rgb(0x14, 0x14, 0x0d), Color32::from_rgb(0x3e, 0x42, 0x31)]));
        let [top, bottom] = css_gradient("linear-gradient(180deg, rgba(39, 30, 173, 0.3), transparent)").unwrap();
        assert_eq!((top.a(), bottom), (76, Color32::TRANSPARENT));
        assert_eq!(css_gradient("url(a.png)"), None);
    }
}
