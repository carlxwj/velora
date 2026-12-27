//! Mod View: one member as a moderator sees them, in a panel beside the chat
//! (Discord's member mod view sidebar, opened by "Open in Mod View" on a
//! member, or from Server Settings → Members).
//!
//! A card with their name and the Message, Kick, Ban, Timeout and Copy ID
//! buttons, over three pages: the overview (signals, server activity, mod
//! permissions, roles, account), every permission they hold and which roles
//! grant it, and the audit log entries about them. What it shows is asked
//! for as it opens and on Refresh, the way Discord web asks: the member,
//! `POST …/members/supplemental` (how they joined), one message search with
//! three tabs (messages, links, media) and the audit log filtered to them.

use super::{input, PERM_GROUPS};
use crate::app::Velora;
use crate::i18n::{tr, trf};
use crate::style::{bold_font, medium, overlay, Theme};
use crate::ui::moderation::{ModPanel, ModView};
use discord::http::SearchQuery;
use discord::model::{permissions, Id, User};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, FontId, Order, Pos2, Rect, Rounding, Sense, Stroke, Ui};
use reqwest::Method;
use serde_json::{json, Value};

/// The panel's width (Discord's 472 px sidebar).
pub const WIDTH: f32 = 472.0;

// Discord's icons (24 px view box unless said), from Discord web.
const CHAT: &[(bool, &str)] = &[(false, "M22.73 12C22.73 15.77 20.75 19.26 17.52 21.2C14.29 23.14 10.28 23.24 6.96 21.47L3.45 22.64C2.85 22.84 2.2 22.68 1.76 22.24C1.32 21.8 1.16 21.15 1.36 20.55L2.53 17.04C0.44 13.1 1 8.27 3.95 4.92C6.89 1.57 11.61 0.39 15.78 1.97C19.96 3.54 22.72 7.54 22.73 12Z")];
const KICK: &[(bool, &str)] = &[(false, "M18.18 17.89C18.36 18.1 18.4 18.39 18.28 18.64C18.16 18.89 17.91 19.05 17.64 19.05H2.84C2.56 19.05 2.31 18.89 2.2 18.64C2.08 18.39 2.12 18.1 2.3 17.89C3.61 16.32 5.25 15.21 7.07 14.62C4.8 13.2 3.74 10.45 4.48 7.88C5.21 5.31 7.56 3.54 10.24 3.54C12.91 3.54 15.26 5.31 16 7.88C16.73 10.45 15.68 13.2 13.41 14.62C15.23 15.21 16.86 16.32 18.18 17.89ZM22.57 12H18.34C17.96 12 17.64 12.32 17.64 12.7C17.64 13.09 17.96 13.41 18.34 13.41H22.57C22.96 13.41 23.28 13.09 23.28 12.7C23.28 12.32 22.96 12 22.57 12Z")];
const BAN: &[(bool, &str)] = &[(false, "M4.92 9.3C4.33 8.72 4.33 7.76 4.92 7.18L10.94 1.16C11.52 0.57 12.48 0.57 13.06 1.16C13.65 1.75 13.65 2.7 13.06 3.29L7.05 9.3C6.46 9.89 5.51 9.89 4.92 9.3ZM22.84 10.94C22.25 10.35 21.3 10.35 20.71 10.94L14.7 16.95C14.11 17.54 14.11 18.49 14.7 19.08C15.28 19.67 16.24 19.67 16.82 19.08L22.84 13.06C23.43 12.48 23.43 11.52 22.84 10.94ZM19.54 9.45 14.55 4.46C14.48 4.39 14.38 4.35 14.28 4.35C14.18 4.35 14.09 4.39 14.02 4.46L8.22 10.26C8.15 10.33 8.11 10.42 8.11 10.52C8.11 10.62 8.15 10.72 8.22 10.79L9.65 12.22L2.67 19.21C2.1 19.8 2.12 20.73 2.69 21.31C3.27 21.88 4.2 21.9 4.79 21.33L11.78 14.35L13.21 15.78C13.28 15.85 13.38 15.89 13.48 15.89C13.58 15.89 13.67 15.85 13.74 15.78L19.54 9.99C19.61 9.92 19.65 9.82 19.65 9.72C19.65 9.62 19.61 9.52 19.54 9.45Z")];
const TIMEOUT: &[(bool, &str)] = &[(false, "M20.25 8.7C20.25 8.02 20.8 7.46 21.49 7.46C22.17 7.46 22.73 8.02 22.73 8.7C22.73 9.38 22.17 9.94 21.49 9.94C20.8 9.94 20.25 9.38 20.25 8.7ZM19.01 6.22C19.7 6.22 20.25 5.67 20.25 4.99C20.25 4.3 19.7 3.75 19.01 3.75C18.33 3.75 17.77 4.3 17.77 4.99C17.77 5.67 18.33 6.22 19.01 6.22ZM21.97 12C21.51 11.96 21.12 12.3 21.08 12.75C20.67 17.55 16.58 21.2 11.77 21.06C6.95 20.93 3.08 17.06 2.94 12.24C2.8 7.43 6.44 3.34 11.24 2.92C11.7 2.89 12.04 2.49 12 2.03C11.96 1.58 11.56 1.24 11.11 1.27C5.44 1.76 1.13 6.59 1.29 12.28C1.46 17.97 6.03 22.54 11.72 22.71C17.41 22.87 22.24 18.56 22.73 12.89C22.74 12.67 22.67 12.46 22.53 12.29C22.39 12.12 22.19 12.02 21.97 12ZM12 4.57C16.1 4.57 19.42 7.9 19.42 12C19.42 16.1 16.1 19.42 12 19.42C7.9 19.42 4.57 16.1 4.57 12C4.58 7.9 7.9 4.58 12 4.57ZM11.18 12C11.18 12.46 11.54 12.82 12 12.82H16.95C17.41 12.82 17.77 12.46 17.77 12C17.77 11.54 17.41 11.18 16.95 11.18H12.82V7.05C12.82 6.59 12.46 6.22 12 6.22C11.54 6.22 11.18 6.59 11.18 7.05V12ZM15.3 3.75C15.98 3.75 16.54 3.2 16.54 2.51C16.54 1.83 15.98 1.27 15.3 1.27C14.62 1.27 14.06 1.83 14.06 2.51C14.06 3.2 14.62 3.75 15.3 3.75Z")];
const CHAT_WARNING: &[(bool, &str)] = &[(false, "M20.94 11C20.95 11.66 20.88 12.3 20.76 12.93C20.01 12.59 19.18 12.4 18.3 12.4C15.04 12.4 12.4 15.04 12.4 18.3C12.4 19.18 12.59 20.01 12.93 20.76C10.72 21.2 8.38 20.87 6.33 19.78L3.07 20.87C2.52 21.05 1.91 20.91 1.5 20.5C1.09 20.09 0.95 19.48 1.13 18.93L2.22 15.67C0.28 12.02 0.8 7.55 3.53 4.44C6.26 1.33 10.63 0.24 14.51 1.7C18.38 3.16 20.94 6.86 20.94 11ZM23.6 21.23C23.81 21.59 23.81 22.03 23.6 22.39C23.39 22.76 22.99 22.98 22.56 22.98H14.04C13.61 22.98 13.21 22.76 13 22.39C12.79 22.03 12.79 21.59 13 21.23L17.26 13.83C17.48 13.46 17.87 13.23 18.3 13.23C18.73 13.23 19.12 13.46 19.34 13.83ZM17.91 17.13V19.08C17.91 19.3 18.08 19.47 18.3 19.47C18.52 19.47 18.69 19.3 18.69 19.08V17.13C18.69 16.91 18.52 16.74 18.3 16.74C18.08 16.74 17.91 16.91 17.91 17.13ZM18.3 21.42C18.62 21.42 18.89 21.16 18.89 20.83C18.89 20.51 18.62 20.25 18.3 20.25C17.98 20.25 17.72 20.51 17.72 20.83C17.72 21.16 17.98 21.42 18.3 21.42Z")];
const ID: &[(bool, &str)] = &[(false, "M10.35 11.18C10.35 12.09 9.61 12.82 8.7 12.82C7.79 12.82 7.05 12.09 7.05 11.18C7.05 10.26 7.79 9.52 8.7 9.52C9.61 9.52 10.35 10.26 10.35 11.18ZM22.73 4.57V19.42C22.73 20.34 21.99 21.08 21.08 21.08H2.92C2.01 21.08 1.27 20.34 1.27 19.42V4.57C1.27 3.66 2.01 2.92 2.92 2.92H21.08C21.99 2.92 22.73 3.66 22.73 4.57ZM12.8 15.92C12.53 14.92 11.9 14.06 11.03 13.51C11.97 12.57 12.26 11.15 11.75 9.91C11.24 8.68 10.04 7.87 8.7 7.87C7.36 7.87 6.16 8.68 5.65 9.91C5.14 11.15 5.43 12.57 6.37 13.51C5.5 14.06 4.87 14.92 4.6 15.92C4.49 16.36 4.75 16.81 5.19 16.92C5.64 17.04 6.09 16.77 6.2 16.33C6.47 15.27 7.55 14.48 8.7 14.48C9.85 14.48 10.93 15.27 11.2 16.33C11.31 16.77 11.76 17.04 12.21 16.92C12.65 16.81 12.91 16.36 12.8 15.92ZM19.42 13.65C19.42 13.19 19.06 12.82 18.6 12.82H14.48C14.02 12.82 13.65 13.19 13.65 13.65C13.65 14.11 14.02 14.48 14.48 14.48H18.6C19.06 14.48 19.42 14.11 19.42 13.65ZM19.42 10.35C19.42 9.89 19.06 9.52 18.6 9.52H14.48C14.02 9.52 13.65 9.89 13.65 10.35C13.65 10.81 14.02 11.18 14.48 11.18H18.6C19.06 11.18 19.42 10.81 19.42 10.35Z")];
const REFRESH: &[(bool, &str)] = &[(false, "M22.31 3.75V8.7C22.31 9.38 21.76 9.94 21.08 9.94H16.12C15.44 9.94 14.89 9.38 14.89 8.7C14.89 8.02 15.44 7.46 16.12 7.46H18.08L17.28 6.66C15.82 5.19 13.85 4.37 11.78 4.36H11.74C9.69 4.36 7.73 5.16 6.27 6.59C5.78 7.07 4.99 7.06 4.52 6.57C4.04 6.08 4.05 5.3 4.53 4.82C6.46 2.94 9.05 1.88 11.74 1.89H11.79C14.51 1.89 17.12 2.98 19.03 4.91L19.84 5.71V3.75C19.84 3.07 20.39 2.51 21.08 2.51C21.76 2.51 22.31 3.07 22.31 3.75ZM17.73 17.41C16.27 18.84 14.31 19.64 12.26 19.64H12.22C10.15 19.63 8.17 18.81 6.72 17.34L5.92 16.54H7.88C8.56 16.54 9.11 15.98 9.11 15.3C9.11 14.62 8.56 14.06 7.88 14.06H2.92C2.24 14.06 1.69 14.62 1.69 15.3V20.25C1.69 20.93 2.24 21.49 2.92 21.49C3.61 21.49 4.16 20.93 4.16 20.25V18.29L4.97 19.09C6.88 21.02 9.49 22.11 12.21 22.11H12.26C14.96 22.12 17.55 21.06 19.47 19.18C19.96 18.7 19.97 17.92 19.49 17.43C19.01 16.94 18.23 16.93 17.74 17.41H17.73Z")];
const LINK: &[(bool, &str)] = &[(false, "M10.95 17.9C11.17 18.12 11.29 18.42 11.29 18.73C11.29 19.04 11.17 19.34 10.95 19.56L10.45 20.05C9.38 21.13 7.93 21.73 6.42 21.72C4.11 21.72 2.04 20.33 1.15 18.2C0.27 16.07 0.76 13.62 2.39 11.99L5.77 8.61C7.23 7.15 9.37 6.6 11.36 7.16C13.35 7.73 14.88 9.33 15.35 11.35C15.45 11.76 15.33 12.19 15.02 12.48C14.71 12.77 14.28 12.87 13.87 12.75C13.47 12.62 13.16 12.29 13.08 11.88C12.8 10.69 11.9 9.74 10.72 9.41C9.55 9.07 8.28 9.4 7.42 10.26L4.04 13.64C3.08 14.6 2.79 16.05 3.31 17.31C3.83 18.57 5.06 19.39 6.42 19.39C7.31 19.39 8.17 19.04 8.8 18.4L9.29 17.9C9.51 17.68 9.81 17.56 10.12 17.56C10.43 17.56 10.73 17.68 10.95 17.9ZM21.61 3.95C19.38 1.72 15.77 1.72 13.55 3.95L13.05 4.45C12.59 4.9 12.59 5.64 13.05 6.1C13.51 6.55 14.25 6.55 14.7 6.1L15.2 5.6C16.51 4.28 18.65 4.28 19.96 5.6C21.28 6.92 21.28 9.05 19.96 10.36L16.58 13.74C15.95 14.37 15.09 14.72 14.2 14.72C12.64 14.72 11.28 13.65 10.92 12.12C10.78 11.5 10.15 11.11 9.52 11.25C8.89 11.4 8.5 12.03 8.65 12.65C9.25 15.23 11.55 17.05 14.19 17.05H14.2C15.71 17.06 17.16 16.46 18.23 15.39L21.61 12.01C23.83 9.78 23.83 6.17 21.61 3.95Z")];
const MEDIA: &[(bool, &str)] = &[(false, "M21.08 2.92H6.22C5.31 2.92 4.57 3.66 4.57 4.57V6.22H2.92C2.01 6.22 1.27 6.96 1.27 7.88V19.42C1.27 20.34 2.01 21.08 2.92 21.08H17.77C18.69 21.08 19.42 20.34 19.42 19.42V17.77H21.08C21.99 17.77 22.73 17.04 22.73 16.12V4.57C22.73 3.66 21.99 2.92 21.08 2.92ZM16.54 6.22C17.22 6.22 17.77 6.78 17.77 7.46C17.77 8.15 17.22 8.7 16.54 8.7C15.85 8.7 15.3 8.15 15.3 7.46C15.3 6.78 15.85 6.22 16.54 6.22ZM17.77 19.42H2.92V7.88H4.57V16.12C4.57 17.04 5.31 17.77 6.22 17.77H17.77V19.42ZM21.08 16.12H6.22V11.25L9.35 8.12C9.51 7.96 9.72 7.87 9.94 7.87C10.16 7.87 10.37 7.96 10.52 8.12L15.64 13.24L18.29 10.59C18.61 10.27 19.13 10.27 19.46 10.59L21.08 12.21V16.12Z")];
pub(in crate::ui) const SHIELD_USER: &[(bool, &str)] = &[(false, "M20.06 3.14H3.94C3.05 3.14 2.33 3.86 2.33 4.75V10.39C2.33 15.7 4.9 18.92 7.06 20.68C9.38 22.58 11.69 23.23 11.79 23.25C11.93 23.29 12.08 23.29 12.21 23.25C12.32 23.23 14.62 22.58 16.95 20.68C19.1 18.92 21.67 15.7 21.67 10.39V4.75C21.67 3.86 20.95 3.14 20.06 3.14ZM16.33 11.94 13.28 13.16 15.06 15.55C15.33 15.9 15.26 16.41 14.9 16.67C14.54 16.94 14.04 16.87 13.77 16.51L12 14.15L10.23 16.51C9.96 16.87 9.46 16.94 9.1 16.67C8.74 16.41 8.67 15.9 8.94 15.55L10.72 13.16L7.67 11.94C7.26 11.78 7.06 11.31 7.22 10.89C7.39 10.48 7.86 10.28 8.27 10.45L11.19 11.62V8.78C11.19 8.33 11.56 7.97 12 7.97C12.44 7.97 12.81 8.33 12.81 8.78V11.62L15.73 10.45C16.14 10.28 16.61 10.48 16.78 10.89C16.94 11.31 16.74 11.78 16.33 11.94Z")];
const SHIELD_LOCK: &[(bool, &str)] = &[(false, "M20.06 3.14H3.94C3.05 3.14 2.33 3.86 2.33 4.75V10.39C2.33 15.7 4.9 18.92 7.06 20.68C9.38 22.58 11.69 23.22 11.79 23.25C11.93 23.29 12.08 23.29 12.21 23.25C12.32 23.22 14.62 22.58 16.95 20.68C19.1 18.92 21.67 15.7 21.67 10.39V4.75C21.67 3.86 20.95 3.14 20.06 3.14ZM16.6 10.15 10.96 15.79C10.81 15.94 10.6 16.03 10.39 16.03C10.18 16.03 9.97 15.94 9.82 15.79L7.4 13.38C7.09 13.06 7.09 12.55 7.4 12.24C7.72 11.92 8.23 11.92 8.54 12.24L10.39 14.08L15.46 9.01C15.77 8.7 16.28 8.7 16.6 9.01C16.91 9.33 16.91 9.84 16.6 10.15H16.6Z")];
const CIRCLE_PLUS: &[(bool, &str)] = &[(false, "M12 1.27C6.08 1.27 1.27 6.08 1.27 12C1.27 17.92 6.08 22.73 12 22.73C17.92 22.73 22.73 17.92 22.73 12C22.72 6.08 17.92 1.28 12 1.27ZM16.12 12.82H12.82V16.12C12.82 16.58 12.46 16.95 12 16.95C11.54 16.95 11.18 16.58 11.18 16.12V12.82H7.88C7.42 12.82 7.05 12.46 7.05 12C7.05 11.54 7.42 11.18 7.88 11.18H11.18V7.88C11.18 7.42 11.54 7.05 12 7.05C12.46 7.05 12.82 7.42 12.82 7.88V11.18H16.12C16.58 11.18 16.95 11.54 16.95 12C16.95 12.46 16.58 12.82 16.12 12.82Z")];
const CHECK: &[(bool, &str)] = &[(false, "M22.78 7.1 9.58 20.3C9.34 20.53 9.03 20.66 8.7 20.66C8.37 20.66 8.05 20.53 7.82 20.3L2.05 14.53C1.56 14.04 1.56 13.26 2.05 12.77C2.53 12.29 3.32 12.29 3.8 12.77L8.7 17.67L21.02 5.35C21.51 4.87 22.29 4.87 22.78 5.35C23.26 5.83 23.26 6.62 22.78 7.1L22.78 7.1Z")];
const CROSS: &[(bool, &str)] = &[(false, "M20.3 18.55C20.78 19.03 20.78 19.82 20.3 20.3C19.82 20.79 19.03 20.79 18.55 20.3L12 13.75L5.45 20.3C4.97 20.78 4.18 20.78 3.7 20.3C3.21 19.82 3.21 19.03 3.7 18.55L10.25 12L3.7 5.45C3.22 4.97 3.22 4.18 3.7 3.7C4.18 3.21 4.97 3.21 5.45 3.7L12 10.25L18.55 3.7C19.03 3.21 19.82 3.21 20.3 3.7C20.79 4.18 20.79 4.97 20.3 5.45L13.75 12L20.3 18.55Z")];
const CLOSE: &[(bool, &str)] = &[(false, "M20.3 18.55C20.78 19.03 20.78 19.82 20.3 20.3C19.82 20.79 19.03 20.79 18.55 20.3L12 13.75L5.45 20.3C4.97 20.78 4.18 20.78 3.7 20.3C3.21 19.82 3.21 19.03 3.7 18.55L10.25 12L3.7 5.45C3.22 4.97 3.22 4.18 3.7 3.7C4.18 3.21 4.97 3.21 5.45 3.7L12 10.25L18.55 3.7C19.03 3.21 19.82 3.21 20.3 3.7C20.79 4.18 20.79 4.97 20.3 5.45L13.75 12L20.3 18.55Z")];
const JOINED: &[(bool, &str)] = &[(false, "M20.06 2.33H17.64V1.53C17.64 1.08 17.28 0.72 16.83 0.72C16.39 0.72 16.03 1.08 16.03 1.53V2.33H7.97V1.53C7.97 1.08 7.61 0.72 7.17 0.72C6.72 0.72 6.36 1.08 6.36 1.53V2.33H3.94C3.05 2.33 2.33 3.05 2.33 3.94V20.06C2.33 20.95 3.05 21.67 3.94 21.67H20.06C20.95 21.67 21.67 20.95 21.67 20.06V3.94C21.67 3.05 20.95 2.33 20.06 2.33ZM14.42 15.22H12.81V16.83C12.81 17.28 12.44 17.64 12 17.64C11.56 17.64 11.19 17.28 11.19 16.83V15.22H9.58C9.14 15.22 8.78 14.86 8.78 14.42C8.78 13.97 9.14 13.61 9.58 13.61H11.19V12C11.19 11.56 11.56 11.19 12 11.19C12.44 11.19 12.81 11.56 12.81 12V13.61H14.42C14.86 13.61 15.22 13.97 15.22 14.42C15.22 14.86 14.86 15.22 14.42 15.22ZM3.94 7.17V3.94H6.36V4.75C6.36 5.19 6.72 5.55 7.17 5.55C7.61 5.55 7.97 5.19 7.97 4.75V3.94H16.03V4.75C16.03 5.19 16.39 5.55 16.83 5.55C17.28 5.55 17.64 5.19 17.64 4.75V3.94H20.06V7.17H3.94Z")];
const GROUP_PLUS: &[(bool, &str)] = &[(false, "M12.4 18.3C12.4 18.42 12.4 18.53 12.41 18.65H-0.26C-0.54 18.65 -0.8 18.5 -0.93 18.25C-1.07 18 -1.06 17.7 -0.9 17.47C0.17 15.81 1.76 14.54 3.61 13.86C1.51 12.46 0.57 9.85 1.3 7.42C2.03 5 4.26 3.35 6.79 3.35C9.32 3.35 11.55 5 12.28 7.42C13.02 9.85 12.08 12.46 9.97 13.86C11.1 14.28 12.12 14.91 13 15.71C12.62 16.49 12.4 17.37 12.4 18.3ZM19.75 12.58C19.28 12.46 18.8 12.4 18.3 12.4C16.53 12.4 14.94 13.18 13.86 14.42C13.56 14.16 13.25 13.91 12.92 13.68C12.75 13.56 12.7 13.33 12.82 13.15C14.6 10.52 14.46 7.03 12.47 4.55C12.4 4.46 12.37 4.35 12.4 4.24C12.42 4.13 12.5 4.03 12.6 3.98C15.3 2.62 18.6 3.59 20.13 6.2C21.34 8.26 21.12 10.78 19.75 12.58ZM23.17 18.3C23.17 18.62 22.91 18.89 22.59 18.89H18.89V22.59C18.89 22.91 18.62 23.17 18.3 23.17C17.98 23.17 17.72 22.91 17.72 22.59V18.89H14.01C13.69 18.89 13.43 18.62 13.43 18.3C13.43 17.98 13.69 17.72 14.01 17.72H17.72V14.01C17.72 13.69 17.98 13.43 18.3 13.43C18.62 13.43 18.89 13.69 18.89 14.01V17.72H22.59C22.91 17.72 23.17 17.98 23.17 18.3Z")];
const BOOK_CHECK: &[(bool, &str)] = &[(false, "M23.28 4.75V19.25C23.28 19.69 22.92 20.06 22.47 20.06H15.22C13.89 20.06 12.81 21.13 12.81 22.47C12.81 22.8 12.61 23.11 12.29 23.23C12.04 23.32 11.76 23.29 11.54 23.14C11.32 22.99 11.19 22.74 11.19 22.47C11.19 21.14 10.11 20.06 8.78 20.06H1.53C1.08 20.06 0.72 19.69 0.72 19.25V4.75C0.72 4.31 1.08 3.94 1.53 3.94H7.97C9.75 3.94 11.19 5.39 11.19 7.17V16C11.19 16.43 11.52 16.79 11.95 16.83C12.17 16.85 12.39 16.77 12.55 16.61C12.71 16.46 12.81 16.25 12.81 16.03V7.17C12.81 5.39 14.25 3.94 16.03 3.94H22.47C22.92 3.94 23.28 4.31 23.28 4.75Z")];
const CHEVRON_RIGHT: &[(bool, &str)] = &[(false, "M17.83 12.88 9.58 21.13C9.09 21.61 8.31 21.61 7.82 21.13C7.34 20.64 7.34 19.86 7.82 19.37L15.2 12L7.82 4.63C7.34 4.14 7.34 3.36 7.82 2.87C8.31 2.39 9.09 2.39 9.58 2.87L17.83 11.12C18.06 11.35 18.19 11.67 18.19 12C18.19 12.33 18.06 12.64 17.83 12.88Z")];
const CHEVRON_SMALL_RIGHT: &[(bool, &str)] = &[(false, "M16.24 12.64 10.24 18.64C9.88 18.99 9.31 18.99 8.96 18.64C8.61 18.28 8.61 17.71 8.96 17.36L14.32 12L8.96 6.64C8.61 6.28 8.61 5.71 8.96 5.36C9.32 5.01 9.89 5.01 10.24 5.36L16.24 11.36C16.41 11.53 16.5 11.76 16.5 12C16.5 12.24 16.41 12.47 16.24 12.64Z")];
const ARROW_LEFT: &[(bool, &str)] = &[(false, "M22.31 12C22.31 12.68 21.76 13.24 21.08 13.24H5.92L11.23 18.55C11.71 19.03 11.71 19.82 11.23 20.3C10.74 20.79 9.96 20.79 9.48 20.3L2.05 12.88C1.82 12.65 1.69 12.33 1.69 12C1.69 11.67 1.82 11.36 2.05 11.12L9.48 3.7C9.96 3.22 10.74 3.22 11.23 3.7C11.71 4.18 11.71 4.97 11.23 5.45L5.92 10.76H21.08C21.76 10.76 22.31 11.32 22.31 12Z")];
/// Mod View's own title icon (16 px view box).
const MOD_VIEW: &[(bool, &str)] = &[(false, "M14.6 1.95V4.43C14.6 4.73 14.35 4.97 14.05 4.97C13.75 4.97 13.5 4.73 13.5 4.43V2.5H11.57C11.27 2.5 11.02 2.25 11.02 1.95C11.02 1.65 11.27 1.4 11.57 1.4H14.05C14.35 1.4 14.6 1.65 14.6 1.95ZM14.05 11.02C13.75 11.02 13.5 11.27 13.5 11.57V13.5H11.57C11.27 13.5 11.02 13.75 11.02 14.05C11.02 14.35 11.27 14.6 11.57 14.6H14.05C14.35 14.6 14.6 14.35 14.6 14.05V11.57C14.6 11.27 14.35 11.02 14.05 11.02ZM4.43 13.5H2.5V11.57C2.5 11.27 2.25 11.02 1.95 11.02C1.65 11.02 1.4 11.27 1.4 11.57V14.05C1.4 14.35 1.65 14.6 1.95 14.6H4.43C4.73 14.6 4.97 14.35 4.97 14.05C4.97 13.75 4.73 13.5 4.43 13.5ZM1.95 4.97C2.25 4.97 2.5 4.73 2.5 4.43V2.5H4.43C4.73 2.5 4.97 2.25 4.97 1.95C4.97 1.65 4.73 1.4 4.43 1.4H1.95C1.65 1.4 1.4 1.65 1.4 1.95V4.43C1.4 4.73 1.65 4.97 1.95 4.97ZM6.14 8.93C5.4 9.25 4.75 9.77 4.26 10.42C4.13 10.59 4.11 10.81 4.21 11C4.3 11.18 4.49 11.3 4.7 11.3H11.3C11.51 11.3 11.7 11.18 11.79 11C11.89 10.81 11.87 10.59 11.74 10.42C11.25 9.77 10.6 9.25 9.86 8.93C10.69 8.16 10.98 6.96 10.57 5.9C10.16 4.85 9.14 4.15 8 4.15C6.87 4.15 5.85 4.85 5.44 5.9C5.03 6.96 5.31 8.16 6.15 8.93H6.14Z")];

const KICK_MEMBERS: u64 = 1 << 1;
const BAN_MEMBERS: u64 = 1 << 2;
const MANAGE_GUILD: u64 = 1 << 5;
const VIEW_AUDIT_LOG: u64 = 1 << 7;
const MANAGE_NICKNAMES: u64 = 1 << 27;
const MODERATE_MEMBERS: u64 = 1 << 40;
/// Who may open Mod View: any one of these (Discord's list).
const MOD_VIEW_PERMS: u64 = permissions::ADMINISTRATOR | MANAGE_GUILD | BAN_MEMBERS | KICK_MEMBERS | MODERATE_MEMBERS | permissions::MANAGE_ROLES | MANAGE_NICKNAMES;
/// Every permission Discord has: bits 0 to 53 but 47 ("All (53)").
const ALL_PERMS: u64 = ((1u64 << 54) - 1) & !(1u64 << 47);
/// The ones a moderator looks for ("Mod Permissions").
const MOD_PERMS: u64 = (1 << 4) | (1 << 28) | (1 << 43) | (1 << 30) | (1 << 29) | (1 << 5) | (1 << 1) | (1 << 2) | (1 << 40) | (1 << 17) | (1 << 13) | (1 << 34) | (1 << 44) | (1 << 33) | (1 << 3);
/// "Elevated": the ones a server's 2FA requirement covers (Kick, Ban,
/// Administrator, Manage Channels / Server / Roles / Messages / Threads,
/// Timeout).
const ELEVATED: u64 = (1 << 1) | (1 << 2) | (1 << 3) | (1 << 4) | (1 << 5) | (1 << 28) | (1 << 13) | (1 << 34) | (1 << 40);
/// Discord's positive status green (ticks, "No Mod Permissions").
const POSITIVE: Color32 = Color32::from_rgb(0x23, 0xa5, 0x5a);
/// Discord's Media tab: these file types.
const MEDIA_EXTENSIONS: [&str; 12] = ["png", "jpg", "webp", "mov", "mp4", "qt", "gif", "mp3", "wav", "flac", "ogg", "opus"];
/// Audit log entries Discord never folds together.
const UNFOLDED: [u64; 8] = [72, 73, 74, 75, 26, 27, 28, 121];

fn tag(what: &str, v: &ModView) -> String {
    format!("modview:{what}:{}:{}", v.guild, v.user.id)
}

/// One of Discord's icons, `paths` in a `view` px view box, painted in `rect`.
fn svg(ui: &Ui, key: &str, view: u32, paths: &[(bool, &str)], rect: Rect, color: Color32) {
    let src = crate::ui::settings_icons::shape(&format!("modview-{key}"), &format!("0 0 {view} {view}"), paths, color);
    egui::Image::new(src).show_loading_spinner(false).paint_at(ui, rect);
}

/// The search tabs' body: one result each, but exact totals.
fn counts_body(user: Id) -> Value {
    let one = |extra: Value| {
        let mut q = json!({ "author_id": [user.to_string()], "limit": 1, "cursor": null });
        if let (Some(q), Some(extra)) = (q.as_object_mut(), extra.as_object()) {
            q.extend(extra.clone());
        }
        q
    };
    json!({
        "tabs": {
            "messages": one(json!({})),
            "links": one(json!({ "has": ["link"] })),
            "media": one(json!({ "attachment_extension": MEDIA_EXTENSIONS })),
        },
        "track_exact_total_hits": true,
        "include_nsfw": true,
    })
}

/// Entries about the same thing by the same person within half an hour
/// count (and show) as one, as Discord's audit log folds them. `entries`
/// come newest first; so do the groups (each its first entry's index).
fn fold_audit(entries: &[Value]) -> Vec<usize> {
    let mut groups: Vec<(usize, u64, usize)> = Vec::new();
    for i in (0..entries.len()).rev() {
        let e = &entries[i];
        let at = Id::from_value(&e["id"]).map_or(0, |id| id.timestamp_ms());
        let kind = e["action_type"].as_u64().unwrap_or(0);
        let foldable = !UNFOLDED.contains(&kind) && !(40..=42).contains(&kind) && kind != 21;
        if let Some((first, start, count)) = groups.last_mut() {
            let f = &entries[*first];
            let same = f["action_type"] == e["action_type"] && f["target_id"] == e["target_id"] && f["user_id"] == e["user_id"] && f["options"] == e["options"];
            if foldable && *count < 50 && same && at.saturating_sub(*start) < 30 * 60 * 1000 {
                *count += 1;
                continue;
            }
        }
        groups.push((i, at, 1));
    }
    groups.into_iter().rev().map(|(i, _, _)| i).collect()
}

/// "3d 4h 5m 6s" until `until` (Discord's timeout countdown).
fn countdown(secs: i64) -> String {
    let s = secs.max(1);
    let (d, h, m, s) = (s / 86_400, s / 3600 % 24, s / 60 % 60, s % 60);
    let mut out = Vec::new();
    for (n, unit) in [(d, "d"), (h, "h"), (m, "m"), (s, "s")] {
        if n > 0 || !out.is_empty() {
            out.push(format!("{n}{unit}"));
        }
    }
    out.join(" ")
}

/// A date as Discord's Mod View writes it ("Dec 7, 2026").
fn short_date(unix: i64) -> String {
    crate::dates::local(unix).map(|d| crate::dates::format(&d, crate::dates::Format::ShortMonthDate)).unwrap_or_default()
}

/// A row's right-hand side.
enum Right {
    Text(String),
    /// Counting.
    Spin,
    /// A green tick or a red cross.
    Pass(bool),
    /// In red ("This is Awkward").
    Error(String),
}

/// A role chip: its colour's dot and its name (Discord's role pill).
fn role_pill(ui: &Ui, t: &Theme, at: Pos2, name: &str, color: u32) -> Rect {
    let galley = ui.painter().layout_no_wrap(name.to_string(), medium(12.0), t.header_primary);
    let r = Rect::from_min_size(at, vec2(galley.size().x + 26.0, 22.0));
    ui.painter().rect_filled(r, 4.0, overlay(0.12));
    let dot = if color == 0 { t.interactive_normal } else { Color32::from_rgb((color >> 16) as u8, (color >> 8) as u8, color as u8) };
    ui.painter().circle_filled(pos2(r.left() + 11.0, r.center().y), 4.0, dot);
    ui.painter().galley(pos2(r.left() + 19.0, r.center().y - galley.size().y / 2.0), galley, t.header_primary);
    r
}

impl Velora {
    /// Whether you may open Mod View in `guild`.
    pub fn can_mod_view(&self, guild: Id) -> bool {
        self.store.has_perm(guild, MOD_VIEW_PERMS)
    }

    /// Open Mod View on `user` in `guild` (beside that server's chat).
    pub fn open_mod_view(&mut self, guild: Id, user: User) {
        if !self.can_mod_view(guild) {
            return;
        }
        if self.current_guild != Some(guild) {
            self.select_guild(Some(guild));
        }
        // The panel takes the member list's place; search results would hide it.
        self.stop_search_players();
        self.search = None;
        let member = self.member_search_hit(guild, user.id).cloned();
        self.moderation.view = Some(ModView {
            guild,
            user,
            panel: ModPanel::Info,
            member,
            gone: false,
            join: None,
            counts: None,
            recount: None,
            audit: None,
            refreshing_until: 0.0,
            perm_search: String::new(),
        });
        self.mod_view_load();
    }

    /// Ask for everything the panel shows (as it opens, and on Refresh).
    fn mod_view_load(&mut self) {
        let Some(v) = self.moderation.view.as_mut() else { return };
        let (g, u) = (v.guild, v.user.id);
        v.counts = None;
        v.recount = None;
        let (counts, audit, join) = (tag("counts", v), tag("audit", v), tag("join", v));
        let can_audit = self.store.has_perm(g, VIEW_AUDIT_LOG);
        if let Some(v) = self.moderation.view.as_mut() {
            v.audit = (!can_audit).then(|| Err(String::new()));
        }
        self.mod_view_fetch(g, u);
        self.api(&join, Method::POST, format!("/guilds/{g}/members/supplemental"), Some(json!({ "user_ids": [u.to_string()] })));
        self.api(&counts, Method::POST, format!("/guilds/{g}/messages/search/tabs"), Some(counts_body(u)));
        if can_audit {
            self.api(&audit, Method::GET, format!("/guilds/{g}/audit-logs?limit=50&target_id={u}"), None);
        }
    }

    /// Take the answers that came.
    fn mod_view_poll(&mut self, now: f64) {
        let Some(v) = self.moderation.view.as_ref() else { return };
        let (g, u) = (v.guild, v.user.id);
        let (counts, audit, join) = (tag("counts", v), tag("audit", v), tag("join", v));
        if let Some(r) = self.api_take(&join) {
            let entry = r.ok().and_then(|list| list.as_array()?.iter().find(|e| Id::from_value(&e["user_id"]) == Some(u)).cloned());
            if let Some(v) = self.moderation.view.as_mut() {
                v.join = entry;
            }
        }
        if let Some(r) = self.api_take(&audit) {
            if let Some(v) = self.moderation.view.as_mut() {
                v.audit = Some(r);
            }
        }
        if let Some(r) = self.api_take(&counts) {
            let Some(v) = self.moderation.view.as_mut() else { return };
            match r {
                Ok(body) if body["tabs"].is_object() => {
                    let n = |tab: &str| body["tabs"][tab]["total_results"].as_u64().unwrap_or(0);
                    v.counts = Some([n("messages"), n("links"), n("media")]);
                }
                // 202: still indexing. Discord asks again when told, five times at most.
                Ok(body) => {
                    let tries = v.recount.map_or(0, |(_, n)| n) + 1;
                    if tries > 5 {
                        v.counts = Some([0; 3]);
                        v.recount = None;
                    } else {
                        let wait = body["retry_after"].as_f64().filter(|w| *w > 0.0).unwrap_or(5.0);
                        v.recount = Some((now + wait, tries));
                    }
                }
                Err(_) => v.counts = Some([0; 3]),
            }
        }
        if let Some((_, tries)) = self.moderation.view.as_ref().and_then(|v| v.recount).filter(|(at, _)| now >= *at) {
            if let Some(v) = self.moderation.view.as_mut() {
                v.recount = Some((f64::INFINITY, tries));
            }
            self.api(&counts, Method::POST, format!("/guilds/{g}/messages/search/tabs"), Some(counts_body(u)));
        }
    }

    /// Mod View is showing (beside this server's chat).
    pub fn mod_view_shown(&self) -> bool {
        self.moderation.view.as_ref().is_some_and(|v| Some(v.guild) == self.current_guild)
    }

    /// Their roles in the server (from the store, which the role buttons
    /// change at once), highest first.
    fn mod_view_roles(&self, g: Id, u: Id) -> Vec<&discord::model::Role> {
        let Some(gs) = self.store.guilds.get(&g) else { return Vec::new() };
        let ids = self.store.members.get(&(g, u)).map(|m| m.roles.as_slice()).unwrap_or(&[]);
        let mut roles: Vec<_> = gs.guild.roles.iter().filter(|r| r.id != g && ids.contains(&r.id)).collect();
        roles.sort_by_key(|r| (std::cmp::Reverse(r.position), r.id));
        roles
    }

    /// Their server-wide permissions: everything for the owner and
    /// administrators.
    fn mod_view_perms(&self, g: Id, u: Id) -> u64 {
        let Some(gs) = self.store.guilds.get(&g) else { return 0 };
        if gs.guild.owner_id == Some(u) {
            return u64::MAX;
        }
        let ids = self.store.members.get(&(g, u)).map(|m| m.roles.as_slice()).unwrap_or(&[]);
        let p = gs.guild.roles.iter().filter(|r| r.id == g || ids.contains(&r.id)).fold(0, |p, r| p | r.permission_bits());
        if p & permissions::ADMINISTRATOR != 0 {
            u64::MAX
        } else {
            p
        }
    }

    /// The panel, beside the chat (chat_side_panel).
    pub(crate) fn mod_view_ui(&mut self, ui: &mut Ui) {
        let now = ui.input(|i| i.time);
        self.mod_view_poll(now);
        let Some(v) = self.moderation.view.as_ref() else { return };
        let (g, user, panel) = (v.guild, v.user.clone(), v.panel);
        if !self.store.guilds.contains_key(&g) || !self.can_mod_view(g) {
            self.moderation.view = None;
            return;
        }
        let t = self.theme.clone();
        // Esc: back to the overview, or closed from it (Discord's binding),
        // unless something on top takes it.
        let free = !ui.ctx().memory(|m| m.any_popup_open()) && !self.server_settings_is_open() && !self.mod_dialog_open();
        if free && ui.ctx().input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.mod_view_back();
            return;
        }
        let full = ui.max_rect().shrink(8.0);
        let mut close = false;
        let mut act: Option<&'static str> = None;
        let card = self.mod_view_card(ui, &t, full, g, &user, &mut close, &mut act);
        let body = Rect::from_min_max(pos2(full.left(), card.bottom() + 8.0), full.max);
        ui.painter().rect_filled(body, 8.0, t.bg_secondary);
        let header = Rect::from_min_size(body.min, vec2(body.width(), 48.0));
        ui.painter().rect_filled(header, Rounding { nw: 8.0, ne: 8.0, sw: 0.0, se: 0.0 }, t.bg_tertiary);
        let mut back = false;
        let mut refresh = false;
        self.mod_view_header(ui, &t, header, panel, now, &mut back, &mut refresh);
        let inner = Rect::from_min_max(pos2(body.left(), header.bottom()), body.max);
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("mod_view_body", g.0, user.id.0)).max_rect(inner));
        child.set_clip_rect(inner.intersect(ui.clip_rect()));
        let mut nav: Option<ModPanel> = None;
        let mut search: Option<u8> = None;
        crate::ui::scroll::vertical().id_salt(("mod_view_scroll", panel as u8)).auto_shrink([false, false]).show(&mut child, |ui| {
            egui::Frame::none().inner_margin(egui::Margin::symmetric(16.0, 12.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                match panel {
                    ModPanel::Info => self.mod_view_info(ui, &t, g, &user, &mut nav, &mut search),
                    ModPanel::Permissions => self.mod_view_permissions(ui, &t, g, &user),
                    ModPanel::AuditLog => self.mod_view_audit(ui, &t, g),
                }
            });
        });
        ui.advance_cursor_after_rect(ui.max_rect());

        if close {
            self.moderation.view = None;
            return;
        }
        if back {
            self.mod_view_back();
        }
        if refresh {
            if let Some(v) = self.moderation.view.as_mut() {
                v.refreshing_until = now + 1.0;
            }
            self.mod_view_load();
        }
        if let Some(p) = nav {
            if let Some(v) = self.moderation.view.as_mut() {
                v.panel = p;
            }
        }
        if let Some(which) = search {
            self.mod_view_search(g, &user, which);
        }
        self.mod_view_take_role_pick();
        match act {
            Some("message") => self.open_dm_with(user.id, String::new()),
            Some("copy") => ui.ctx().copy_text(user.id.to_string()),
            Some(a) => self.mod_view_action(g, user, a),
            None => {}
        }
    }

    /// Esc and the back arrow: the overview, or closed from it.
    fn mod_view_back(&mut self) {
        let Some(v) = self.moderation.view.as_mut() else { return };
        if v.panel == ModPanel::Info {
            self.moderation.view = None;
        } else {
            v.panel = ModPanel::Info;
        }
    }

    /// The card: their picture, name and username, ×, and the Message,
    /// Kick, Ban, Timeout and Copy ID buttons. Returns its rect.
    #[allow(clippy::too_many_arguments)]
    fn mod_view_card(&self, ui: &mut Ui, t: &Theme, full: Rect, g: Id, user: &User, close: &mut bool, act: &mut Option<&'static str>) -> Rect {
        let card = Rect::from_min_size(full.min, vec2(full.width(), 121.0));
        let p = ui.painter();
        p.rect_filled(card, 8.0, overlay(0.12));
        let top = Rect::from_min_size(card.min, vec2(card.width(), 72.0));
        p.rect_filled(top, Rounding { nw: 8.0, ne: 8.0, sw: 0.0, se: 0.0 }, t.bg_tertiary);
        let av = Rect::from_min_size(pos2(top.left() + 8.0, top.top() + 12.0), vec2(48.0, 48.0));
        crate::ui::paint_avatar(ui, av, Some(user.avatar_or_default(96)), user.display_name());
        crate::ui::paint_status_dot(ui, pos2(av.right() - 6.0, av.bottom() - 6.0), 6.0, self.store.status_of(user.id), t.bg_tertiary);
        let name = self.store.name_in(Some(g), None, user);
        let text_clip = Rect::from_min_max(pos2(av.right() + 8.0, top.top()), pos2(top.right() - 44.0, top.bottom()));
        let pc = ui.painter_at(text_clip);
        pc.text(pos2(av.right() + 8.0, av.top() + 12.0), Align2::LEFT_CENTER, &name, medium(20.0), t.header_primary);
        pc.text(pos2(av.right() + 8.0, av.top() + 36.0), Align2::LEFT_CENTER, crate::streamer::username(user), medium(16.0), t.text_normal);
        let x = Rect::from_center_size(pos2(top.right() - 24.0, top.center().y), vec2(32.0, 32.0));
        let xr = ui.interact(x, egui::Id::new(("mod_view_close", user.id.0)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        svg(ui, "close", 24, CLOSE, Rect::from_center_size(x.center(), vec2(24.0, 24.0)), if xr.hovered() { t.interactive_hover } else { t.interactive_normal });
        *close |= xr.clicked();

        // The buttons: five equal cells, 48 px tall, a pixel apart.
        let is_me = Some(user.id) == self.store.me_id();
        let member = self.store.members.contains_key(&(g, user.id)) || self.moderation.view.as_ref().is_some_and(|v| v.member.is_some());
        let (kick, ban, timeout, timed_out) = self.mod_abilities(g, user);
        let mut cells: Vec<(&'static str, &str, &[(bool, &str)], bool)> = vec![("message", "Message", CHAT, !is_me)];
        if member {
            cells.push(("kick", "Kick", KICK, kick));
        }
        cells.push(("ban", "Ban", BAN, ban));
        if member {
            cells.push(if timed_out { ("untimeout", "Remove", TIMEOUT, timeout) } else { ("timeout", "Timeout", TIMEOUT, timeout) });
        }
        cells.push(("copy", "Copy ID", ID, true));
        let row = Rect::from_min_max(pos2(card.left(), top.bottom() + 1.0), card.max);
        let n = cells.len() as f32;
        let cw = (row.width() - (n - 1.0)) / n;
        for (i, (what, label, paths, enabled)) in cells.into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(row.left() + i as f32 * (cw + 1.0), row.top()), vec2(cw, row.height()));
            let rounding = Rounding { nw: 0.0, ne: 0.0, sw: if i == 0 { 8.0 } else { 0.0 }, se: if i as f32 == n - 1.0 { 8.0 } else { 0.0 } };
            let resp = ui.interact(r, egui::Id::new(("mod_view_btn", what)), if enabled { Sense::click() } else { Sense::hover() }).on_hover_text(tr(label));
            let resp = if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp };
            ui.painter().rect_filled(r, rounding, t.bg_tertiary);
            if !enabled {
                ui.painter().rect_filled(r, rounding, overlay(0.12));
            } else if resp.hovered() {
                ui.painter().rect_filled(r, rounding, overlay(0.06));
            }
            let color = if !enabled { t.interactive_muted } else if resp.hovered() { t.interactive_hover } else { t.interactive_normal };
            svg(ui, what, 24, paths, Rect::from_center_size(r.center(), vec2(24.0, 24.0)), color);
            if resp.clicked() {
                *act = Some(what);
            }
        }
        card
    }

    /// The panel's header: "Mod View" (or ← Back), Refresh, and Esc.
    #[allow(clippy::too_many_arguments)]
    fn mod_view_header(&self, ui: &mut Ui, t: &Theme, header: Rect, panel: ModPanel, now: f64, back: &mut bool, refresh: &mut bool) {
        let y = header.center().y;
        if panel == ModPanel::Info {
            svg(ui, "title", 16, MOD_VIEW, Rect::from_min_size(pos2(header.left() + 16.0, y - 8.0), vec2(16.0, 16.0)), t.header_primary);
            ui.painter().text(pos2(header.left() + 40.0, y), Align2::LEFT_CENTER, tr("Mod View"), bold_font(16.0), t.header_primary);
        } else {
            let label = ui.painter().layout_no_wrap(tr("Back").to_string(), bold_font(16.0), t.header_primary);
            let r = Rect::from_min_size(pos2(header.left() + 12.0, y - 12.0), vec2(label.size().x + 32.0, 24.0));
            let resp = ui.interact(r, egui::Id::new("mod_view_back"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let color = if resp.hovered() { t.interactive_hover } else { t.header_primary };
            svg(ui, "back", 24, ARROW_LEFT, Rect::from_min_size(pos2(r.left(), y - 10.0), vec2(20.0, 20.0)), color);
            ui.painter().galley(pos2(r.left() + 28.0, y - label.size().y / 2.0), label, color);
            *back |= resp.clicked();
        }
        // Esc: the key cap, which closes too.
        let key = Rect::from_min_size(pos2(header.right() - 16.0 - 35.0, y - 11.5), vec2(35.0, 23.0));
        let kr = ui.interact(key, egui::Id::new("mod_view_esc"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        ui.painter().rect_filled(key, 4.0, overlay(if kr.hovered() { 0.28 } else { 0.2 }));
        ui.painter().text(key.center(), Align2::CENTER_CENTER, "Esc", bold_font(12.0), t.header_primary);
        *back |= kr.clicked();
        if panel == ModPanel::Info {
            let r = Rect::from_center_size(pos2(key.left() - 8.0 - 12.0, y), vec2(24.0, 24.0));
            let busy = self.moderation.view.as_ref().is_some_and(|v| v.refreshing_until > now);
            let resp = ui.interact(r, egui::Id::new("mod_view_refresh"), if busy { Sense::hover() } else { Sense::click() }).on_hover_text(tr("Refresh"));
            if busy {
                egui::Spinner::new().size(14.0).color(t.interactive_normal).paint_at(ui, r.shrink(4.0));
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            } else {
                if resp.hovered() {
                    ui.painter().rect_filled(r, 4.0, overlay(0.08));
                }
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                svg(ui, "refresh", 24, REFRESH, r.shrink(4.0), if resp.hovered() { t.interactive_hover } else { t.interactive_normal });
                *refresh |= resp.clicked();
            }
        }
    }

    /// A section's title over its rows.
    fn mod_view_label(ui: &mut Ui, t: &Theme, text: &str) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, tr(text), medium(16.0), t.header_primary);
        ui.add_space(8.0);
    }

    /// One row of a section (Discord's 42 px "mod info item"): an icon, a
    /// name, what it says on the right, and a chevron when it opens
    /// something. `first`/`last` round the section's corners; `footer`
    /// adds a smaller line under it.
    #[allow(clippy::too_many_arguments)]
    fn mod_view_row(ui: &mut Ui, t: &Theme, icon: Option<(&str, &[(bool, &str)])>, name: &str, right: Right, nav: bool, first: bool, last: bool, footer: Option<&str>) -> egui::Response {
        let h = if footer.is_some() { 60.0 } else { 42.0 };
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), if nav { Sense::click() } else { Sense::hover() });
        let resp = if nav { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp };
        if ui.is_rect_visible(r) {
            let rounding = Rounding { nw: if first { 8.0 } else { 0.0 }, ne: if first { 8.0 } else { 0.0 }, sw: if last { 8.0 } else { 0.0 }, se: if last { 8.0 } else { 0.0 } };
            ui.painter().rect_filled(r, rounding, if nav && resp.hovered() { t.bg_hover } else { t.bg_tertiary });
            let y = r.top() + 21.0;
            let mut x = r.left() + 12.0;
            if let Some((key, paths)) = icon {
                svg(ui, key, 24, paths, Rect::from_min_size(pos2(x, y - 8.0), vec2(16.0, 16.0)), t.header_primary);
                x += 24.0;
            }
            let mut right_edge = r.right() - 12.0;
            if nav {
                svg(ui, "chevron", 24, CHEVRON_RIGHT, Rect::from_min_size(pos2(right_edge - 16.0, y - 8.0), vec2(16.0, 16.0)), t.interactive_normal);
                right_edge -= 24.0;
            }
            match right {
                Right::Text(s) => {
                    ui.painter().text(pos2(right_edge, y), Align2::RIGHT_CENTER, s, bold_font(14.0), t.text_normal);
                }
                Right::Error(s) => {
                    ui.painter().text(pos2(right_edge, y), Align2::RIGHT_CENTER, s, bold_font(14.0), t.danger);
                }
                Right::Spin => {
                    egui::Spinner::new().size(16.0).color(t.text_link).paint_at(ui, Rect::from_min_size(pos2(right_edge - 16.0, y - 8.0), vec2(16.0, 16.0)));
                }
                Right::Pass(ok) => {
                    let (key, paths, color) = if ok { ("check", CHECK, POSITIVE) } else { ("cross", CROSS, t.danger) };
                    svg(ui, key, 24, paths, Rect::from_min_size(pos2(right_edge - 16.0, y - 8.0), vec2(16.0, 16.0)), color);
                }
            }
            ui.painter_at(Rect::from_min_max(r.min, pos2(right_edge - 60.0, r.bottom()))).text(pos2(x, y), Align2::LEFT_CENTER, tr(name), bold_font(14.0), t.header_primary);
            if let Some(f) = footer {
                ui.painter().text(pos2(x, r.top() + 44.0), Align2::LEFT_CENTER, f, medium(12.0), t.text_muted);
            }
        }
        if !last {
            ui.add_space(1.0);
        }
        resp
    }

    /// The overview: Signals, Server Activity, Mod Permissions, Roles, Account.
    fn mod_view_info(&self, ui: &mut Ui, t: &Theme, g: Id, user: &User, nav: &mut Option<ModPanel>, search: &mut Option<u8>) {
        let Some(v) = self.moderation.view.as_ref() else { return };
        let now = chrono::Utc::now().timestamp();
        let member = v.member.as_ref().filter(|_| !v.gone);

        // Signals: unusual DM activity, and a timeout running.
        let unusual = member.and_then(|m| crate::ui::moderation::unix_of(&m["unusual_dm_activity_until"])).or_else(|| {
            self.member_search_hit(g, user.id).and_then(|m| crate::ui::moderation::unix_of(&m["unusual_dm_activity_until"]))
        });
        let timeout = self.mod_timeout_until(g, user.id).filter(|_| !v.gone);
        if unusual.is_some() || timeout.is_some() {
            Self::mod_view_label(ui, t, "Signals");
            if let Some(at) = unusual {
                Self::mod_view_row(ui, t, Some(("chat-warning", CHAT_WARNING)), "Unusual DM Activity", Right::Text(short_date(at)), false, true, timeout.is_none(), None);
            }
            if let Some(until) = timeout {
                Self::mod_view_row(ui, t, Some(("timeout", TIMEOUT)), "Timed Out", Right::Text(countdown(until - now)), false, unusual.is_none(), true, None);
                ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
            }
            ui.add_space(20.0);
        }

        // Server Activity: what they sent here, and the audit log about them.
        Self::mod_view_label(ui, t, "Server Activity");
        let counts = v.counts;
        let rows: [(&str, &str, &[(bool, &str)]); 3] = [("Messages", "chat", CHAT), ("Links", "link", LINK), ("Media", "media", MEDIA)];
        for (i, (name, key, paths)) in rows.into_iter().enumerate() {
            let n = counts.map(|c| c[i]);
            let right = n.map_or(Right::Spin, |n| Right::Text(n.to_string()));
            if Self::mod_view_row(ui, t, Some((key, paths)), name, right, n.is_some_and(|n| n > 0), i == 0, false, None).clicked() {
                *search = Some(i as u8);
            }
        }
        let folded = match &v.audit {
            Some(Ok(log)) => Some(Ok(fold_audit(log["audit_log_entries"].as_array().map(Vec::as_slice).unwrap_or(&[])).len())),
            Some(Err(_)) => Some(Err(())),
            None => None,
        };
        let right = match folded {
            None => Right::Spin,
            Some(Ok(n)) => Right::Text(n.to_string()),
            Some(Err(())) => Right::Error(tr("This is Awkward").to_string()),
        };
        if Self::mod_view_row(ui, t, Some(("shield-user", SHIELD_USER)), "Audit Log", right, folded.is_some_and(|f| f.is_ok_and(|n| n > 0)), false, true, None).clicked() {
            *nav = Some(ModPanel::AuditLog);
        }
        ui.add_space(20.0);

        if member.is_some() || self.store.members.contains_key(&(g, user.id)) {
            self.mod_view_mod_perms(ui, t, g, user.id, nav);
            ui.add_space(20.0);
            self.mod_view_role_row(ui, t, g, user.id);
            ui.add_space(20.0);
        }
        self.mod_view_account(ui, t, g, user, member);
    }

    /// "Mod Permissions": the moderator permissions they hold as chips
    /// (a shield on the elevated ones), and "All (N)" to see every one.
    fn mod_view_mod_perms(&self, ui: &mut Ui, t: &Theme, g: Id, u: Id, nav: &mut Option<ModPanel>) {
        let held = self.mod_view_perms(g, u);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, tr("Mod Permissions"), medium(16.0), t.header_primary);
        let all = trf("All ({count})", &[("count", &(held & ALL_PERMS).count_ones())]);
        let g_all = ui.painter().layout_no_wrap(all.to_string(), medium(14.0), t.text_normal);
        let link = Rect::from_min_max(pos2(r.right() - g_all.size().x - 18.0, r.top()), r.max);
        let resp = ui.interact(link, egui::Id::new("mod_view_all_perms"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let color = if resp.hovered() { t.interactive_hover } else { t.interactive_normal };
        ui.painter().galley(pos2(link.left(), r.center().y - g_all.size().y / 2.0), g_all, color);
        svg(ui, "chevron-small", 24, CHEVRON_SMALL_RIGHT, Rect::from_min_size(pos2(r.right() - 16.0, r.center().y - 8.0), vec2(16.0, 16.0)), color);
        if resp.clicked() {
            *nav = Some(ModPanel::Permissions);
        }
        ui.add_space(8.0);

        // The chips, in the role editor's order, wrapped.
        let chips: Vec<(&str, bool)> = PERM_GROUPS.iter().flat_map(|(_, defs)| defs.iter()).filter(|d| d.bit & MOD_PERMS != 0 && held & d.bit != 0).map(|d| (tr(d.name), d.bit & ELEVATED != 0)).collect();
        let w = ui.available_width();
        let inner_w = w - 24.0;
        let mut lines = 1;
        let mut x = 0.0;
        let widths: Vec<f32> = chips.iter().map(|(name, elevated)| ui.painter().layout_no_wrap(name.to_string(), medium(12.0), t.text_normal).size().x + 8.0 + if *elevated { 20.0 } else { 0.0 }).collect();
        for cw in &widths {
            if x > 0.0 && x + cw > inner_w {
                lines += 1;
                x = 0.0;
            }
            x += cw + 8.0;
        }
        let h = if chips.is_empty() { 42.0 } else { 24.0 + lines as f32 * 24.0 + (lines - 1) as f32 * 8.0 };
        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        ui.painter().rect_filled(rect, 8.0, t.bg_tertiary);
        if chips.is_empty() {
            ui.painter().text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, tr("No Mod Permissions"), FontId::proportional(14.0), POSITIVE);
            return;
        }
        let (mut x, mut y) = (rect.left() + 12.0, rect.top() + 12.0);
        for ((name, elevated), cw) in chips.iter().zip(widths) {
            if x > rect.left() + 12.0 && x + cw > rect.right() - 12.0 {
                x = rect.left() + 12.0;
                y += 32.0;
            }
            let chip = Rect::from_min_size(pos2(x, y), vec2(cw, 24.0));
            ui.painter().rect_filled(chip, 4.0, overlay(if *elevated { 0.2 } else { 0.12 }));
            let mut tx = chip.left() + 4.0;
            if *elevated {
                svg(ui, "shield-lock", 24, SHIELD_LOCK, Rect::from_min_size(pos2(tx, chip.top() + 4.0), vec2(16.0, 16.0)), t.text_link);
                tx += 20.0;
            }
            ui.painter().text(pos2(tx, chip.center().y), Align2::LEFT_CENTER, *name, medium(12.0), t.text_normal);
            x += cw + 8.0;
        }
    }

    /// "Roles": their roles as chips (the highest first), and + to give or
    /// take roles when you may.
    fn mod_view_role_row(&self, ui: &mut Ui, t: &Theme, g: Id, u: Id) {
        Self::mod_view_label(ui, t, "Roles");
        let roles = self.mod_view_roles(g, u);
        let can_manage = self.store.has_perm(g, permissions::MANAGE_ROLES);
        let w = ui.available_width();
        // Lay the chips out first, to know how tall the row is.
        let widths: Vec<f32> = roles.iter().map(|r| ui.painter().layout_no_wrap(r.name.clone(), medium(12.0), t.header_primary).size().x + 26.0).collect();
        let mut slots: Vec<(f32, f32)> = Vec::new();
        let (mut x, mut y) = (0.0_f32, 0.0_f32);
        for cw in widths.iter().copied().chain(can_manage.then_some(22.0)) {
            if x > 0.0 && x + cw > w - 24.0 {
                x = 0.0;
                y += 26.0;
            }
            slots.push((x, y));
            x += cw + 4.0;
        }
        let h = if roles.is_empty() && !can_manage { 42.0 } else { y + 22.0 + 24.0 };
        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        ui.painter().rect_filled(rect, 8.0, t.bg_tertiary);
        if roles.is_empty() && !can_manage {
            ui.painter().text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, tr("No Roles"), FontId::proportional(14.0), t.text_normal);
            return;
        }
        let origin = rect.min + vec2(12.0, 12.0);
        for (i, r) in roles.iter().enumerate() {
            let pill = role_pill(ui, t, origin + vec2(slots[i].0, slots[i].1), &r.name, r.color);
            if i == 0 {
                ui.interact(pill, egui::Id::new(("mod_view_top_role", r.id.0)), Sense::hover()).on_hover_text(tr("Highest Role"));
            }
        }
        if can_manage {
            let (sx, sy) = slots[roles.len()];
            let plus = Rect::from_min_size(origin + vec2(sx, sy + 1.0), vec2(20.0, 20.0));
            let resp = ui.interact(plus, egui::Id::new("mod_view_add_role"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tr("Add Role"));
            svg(ui, "circle-plus", 24, CIRCLE_PLUS, plus, if resp.hovered() { t.interactive_hover } else { t.interactive_normal });
            let popup = egui::Id::new("mod_view_roles_popup");
            if resp.clicked() {
                ui.memory_mut(|m| m.toggle_popup(popup));
            }
            if ui.memory(|m| m.is_popup_open(popup)) {
                self.mod_view_role_picker(ui, t, g, u, plus, popup);
            }
        }
    }

    /// The + button's list: every role, ticked when they have it; the ones
    /// you can't hand out greyed (the member menu's Roles submenu).
    fn mod_view_role_picker(&self, ui: &Ui, t: &Theme, g: Id, u: Id, anchor: Rect, popup: egui::Id) {
        let Some(gs) = self.store.guilds.get(&g) else { return };
        let mine = self.store.members.get(&(g, u)).map(|m| m.roles.clone()).unwrap_or_default();
        let mut roles: Vec<_> = gs.guild.roles.iter().filter(|r| r.id != g).collect();
        roles.sort_by_key(|r| (std::cmp::Reverse(r.position), r.id));
        let mut pick: Option<(Id, bool)> = None;
        let area = egui::Area::new(popup.with("area")).order(Order::Foreground).fixed_pos(anchor.left_bottom() + vec2(0.0, 4.0)).constrain(true).show(ui.ctx(), |ui| {
            crate::ui::ctx_menu_frame(t).show(ui, |ui| {
                ui.set_width(200.0);
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                crate::ui::scroll::vertical().max_height(320.0).show(ui, |ui| {
                    for r in &roles {
                        let on = mine.contains(&r.id);
                        let dot = if r.color == 0 { None } else { Some(Color32::from_rgb((r.color >> 16) as u8, (r.color >> 8) as u8, r.color as u8)) };
                        if crate::ui::moderation::check_row(ui, t, dot, &r.name, on, self.mod_can_give(g, r)).clicked() {
                            pick = Some((r.id, !on));
                        }
                    }
                });
            });
        });
        ui.ctx().move_to_top(area.response.layer_id);
        // Click elsewhere: closed.
        if ui.input(|i| i.pointer.any_pressed()) && !area.response.rect.contains(ui.input(|i| i.pointer.interact_pos().unwrap_or_default())) && !anchor.contains(ui.input(|i| i.pointer.interact_pos().unwrap_or_default())) {
            ui.memory_mut(|m| m.close_popup());
        }
        if let Some((role, add)) = pick {
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mod_view_role_pick"), (g.0, u.0, role.0, add)));
        }
    }

    /// "Account": verification, rules, account and server join dates, how
    /// they joined.
    fn mod_view_account(&self, ui: &mut Ui, t: &Theme, g: Id, user: &User, member: Option<&Value>) {
        Self::mod_view_label(ui, t, "Account");
        let Some(gs) = self.store.guilds.get(&g) else { return };
        let flags = member.and_then(|m| m["flags"].as_u64()).unwrap_or(0);
        const COMPLETED_ONBOARDING: u64 = 1 << 1;
        const BYPASSES_VERIFICATION: u64 = 1 << 2;
        let joined = member.and_then(|m| crate::ui::moderation::unix_of(&m["joined_at"]));
        if member.is_some() {
            // (Discord: verified email or phone, or let in already: a join date.)
            let passed = joined.is_some() || flags & BYPASSES_VERIFICATION != 0;
            Self::mod_view_row(ui, t, Some(("shield-user", SHIELD_USER)), "Passed Verification Level", Right::Pass(passed), false, true, false, None);
            let gated = gs.guild.features.as_ref().is_some_and(|f| f.iter().any(|f| f == "MEMBER_VERIFICATION_GATE_ENABLED"));
            if gated {
                let agreed = flags & (BYPASSES_VERIFICATION | COMPLETED_ONBOARDING) != 0 || member.is_some_and(|m| m["pending"] == json!(false));
                Self::mod_view_row(ui, t, Some(("book-check", BOOK_CHECK)), "Agreed to Rules", Right::Pass(agreed), false, false, false, None);
            }
        }
        let created = (user.id.timestamp_ms() / 1000) as i64;
        Self::mod_view_row(ui, t, Some(("joined", JOINED)), "Discord Join Date", Right::Text(short_date(created)), false, member.is_none(), member.is_none(), None);
        if member.is_none() {
            return;
        }
        // Server Join Date, with the server's icon.
        let top = ui.cursor().top();
        Self::mod_view_row(ui, t, None, "", Right::Text(joined.map(short_date).unwrap_or_default()), false, false, false, None);
        let icon = Rect::from_min_size(pos2(ui.max_rect().left() + 12.0, top + 13.0), vec2(16.0, 16.0));
        crate::ui::paint_avatar(ui, icon, gs.guild.icon_url(32), &gs.guild.name);
        ui.painter().text(pos2(icon.right() + 8.0, icon.center().y), Align2::LEFT_CENTER, tr("Server Join Date"), bold_font(14.0), t.header_primary);

        // Join Method: the invite code (or how), and who invited them.
        let join = self.moderation.view.as_ref().and_then(|v| v.join.clone()).unwrap_or(Value::Null);
        let (what, _) = super::members_page::join_method(&join);
        let kind = join["join_source_type"].as_u64().unwrap_or(0);
        let inviter = Id::from_value(&join["inviter_id"]).map(|id| self.store.users.get(&id).map_or_else(|| id.to_string(), |u| self.store.name_in(Some(g), None, u)));
        let footer = inviter.map(|name| format!("{} @{name}", tr(if kind == 1 { "Added by Bot" } else { "Invited by" })));
        let label = if kind == 0 { tr("Unknown").to_string() } else { tr(what).to_string() };
        let resp = Self::mod_view_row(ui, t, Some(("group-plus", GROUP_PLUS)), "Join Method", Right::Text(label), false, false, true, footer.as_deref());
        if kind == 0 {
            resp.on_hover_text(tr("Join method not available"));
        }
    }

    /// Every permission they hold, the roles that grant it, and a search box.
    fn mod_view_permissions(&mut self, ui: &mut Ui, t: &Theme, g: Id, user: &User) {
        Self::mod_view_label(ui, t, "All Granted Permissions");
        let member = self.store.members.contains_key(&(g, user.id)) && !self.moderation.view.as_ref().is_some_and(|v| v.gone);
        if !member {
            ui.label(egui::RichText::new(tr("User is no longer a member of this server.")).size(14.0).color(t.text_muted));
            return;
        }
        let Some(v) = self.moderation.view.as_mut() else { return };
        let mut query = std::mem::take(&mut v.perm_search);
        let w = ui.available_width();
        input(ui, t, egui::Id::new("mod_view_perm_search"), &mut query, "Search permission names, category, or description...", 1, 100, w);
        ui.add_space(12.0);
        let needle = query.trim().to_lowercase();
        if let Some(v) = self.moderation.view.as_mut() {
            v.perm_search = query;
        }
        let Some(gs) = self.store.guilds.get(&g) else { return };
        let owner = gs.guild.owner_id == Some(user.id);
        let held = self.mod_view_perms(g, user.id);
        let ids = self.store.members.get(&(g, user.id)).map(|m| m.roles.clone()).unwrap_or_default();
        let mut sorted: Vec<_> = gs.guild.roles.iter().filter(|r| r.id == g || ids.contains(&r.id)).collect();
        sorted.sort_by_key(|r| (std::cmp::Reverse(r.position), r.id));
        let can_roles = self.store.has_perm(g, permissions::MANAGE_ROLES);
        let mut open_role: Option<Id> = None;
        let mut shown = 0;
        for (group, defs) in PERM_GROUPS {
            for d in defs.iter().filter(|d| held & d.bit != 0) {
                let elevated = d.bit & ELEVATED != 0;
                let tagline = if elevated { Some(tr("Elevated")) } else if d.bit & MOD_PERMS != 0 { Some(tr("Moderator")) } else { None };
                if !needle.is_empty() {
                    let hit = |s: &str| s.to_lowercase().contains(&needle);
                    if !hit(tr(d.name)) && !hit(tr(d.desc)) && !hit(tr(group)) && !tagline.is_some_and(hit) {
                        continue;
                    }
                }
                shown += 1;
                let granting: Vec<_> = sorted.iter().filter(|r| r.permission_bits() & (d.bit | permissions::ADMINISTRATOR) != 0).collect();
                let count = granting.len() + usize::from(owner);
                egui::Frame::none().fill(t.bg_tertiary).rounding(8.0).inner_margin(12.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing = vec2(0.0, 4.0);
                    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
                    ui.painter().text(pos2(head.left(), head.top() + 9.0), Align2::LEFT_CENTER, tr(d.name), medium(16.0), t.header_primary);
                    let cat = ui.painter().text(pos2(head.left(), head.top() + 28.0), Align2::LEFT_CENTER, tr(group), FontId::proportional(12.0), t.text_muted);
                    if let Some(tag) = tagline {
                        ui.painter().circle_filled(pos2(cat.right() + 6.0, cat.center().y), 2.0, t.text_muted);
                        let mut x = cat.right() + 12.0;
                        let color = if elevated { t.text_link } else { t.text_muted };
                        if elevated {
                            svg(ui, "shield-lock", 24, SHIELD_LOCK, Rect::from_min_size(pos2(x, cat.center().y - 6.0), vec2(12.0, 12.0)), t.text_link);
                            x += 16.0;
                        }
                        let tr_rect = ui.painter().text(pos2(x, cat.center().y), Align2::LEFT_CENTER, tag, FontId::proportional(12.0), color);
                        if elevated {
                            let hover = Rect::from_min_max(pos2(cat.right() + 12.0, tr_rect.top()), tr_rect.max);
                            ui.interact(hover, egui::Id::new(("mod_view_elevated", d.bit)), Sense::hover())
                                .on_hover_text(tr("Elevated permissions grant higher levels of access to server settings, and should only be granted to highly trusted mods."));
                        }
                    }
                    ui.painter().text(pos2(head.right(), head.top() + 9.0), Align2::RIGHT_CENTER, count.to_string(), medium(14.0), t.text_normal);
                    ui.label(egui::RichText::new(tr(d.desc)).size(14.0).color(t.text_muted));
                    ui.add_space(4.0);
                    // The roles granting it, as chips (clickable to edit when you manage roles).
                    let avail = ui.available_width();
                    let names: Vec<(Option<Id>, String, u32)> = owner.then(|| (None, tr("Server Owner").to_string(), 0)).into_iter().chain(granting.iter().map(|r| (Some(r.id), if r.id == g { "@everyone".to_string() } else { r.name.clone() }, r.color))).collect();
                    let widths: Vec<f32> = names.iter().map(|(_, n, _)| ui.painter().layout_no_wrap(n.clone(), medium(12.0), t.header_primary).size().x + 26.0).collect();
                    let mut rows = 1;
                    let mut x = 0.0;
                    for cw in &widths {
                        if x > 0.0 && x + cw > avail {
                            rows += 1;
                            x = 0.0;
                        }
                        x += cw + 4.0;
                    }
                    let (area, _) = ui.allocate_exact_size(vec2(avail, rows as f32 * 26.0 - 4.0), Sense::hover());
                    let (mut x, mut y) = (area.left(), area.top());
                    for ((role, name, color), cw) in names.iter().zip(widths) {
                        if x > area.left() && x + cw > area.right() {
                            x = area.left();
                            y += 26.0;
                        }
                        let pill = role_pill(ui, t, pos2(x, y), name, *color);
                        if let Some(role) = role.filter(|_| can_roles) {
                            let r = ui.interact(pill, egui::Id::new(("mod_view_grant", d.bit, role.0)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                            if r.hovered() {
                                ui.painter().rect_stroke(pill, 4.0, Stroke::new(1.0_f32, t.interactive_normal));
                            }
                            if r.clicked() {
                                open_role = Some(role);
                            }
                        }
                        x += cw + 4.0;
                    }
                });
                ui.add_space(8.0);
            }
        }
        if shown == 0 {
            ui.label(egui::RichText::new(tr("No permissions found")).size(14.0).color(t.text_normal));
        }
        if let Some(role) = open_role {
            self.open_server_role(g, role);
        }
    }

    /// "Moderator Action Log": the audit log entries about them.
    fn mod_view_audit(&self, ui: &mut Ui, t: &Theme, g: Id) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, tr("Moderator Action Log"), medium(14.0), t.text_normal);
        ui.add_space(8.0);
        let Some(v) = self.moderation.view.as_ref() else { return };
        let log = match &v.audit {
            None => {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::hover());
                ui.painter().rect_filled(r, 8.0, t.bg_tertiary);
                egui::Spinner::new().size(20.0).paint_at(ui, Rect::from_center_size(r.center(), vec2(20.0, 20.0)));
                return;
            }
            Some(Err(_)) => {
                egui::Frame::none().fill(t.bg_tertiary).rounding(8.0).inner_margin(12.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new(tr("This is Awkward")).font(bold_font(14.0)).color(t.text_normal));
                    ui.label(egui::RichText::new(tr("We broke something. Come back later.")).size(14.0).color(t.text_muted));
                });
                return;
            }
            Some(Ok(log)) => log,
        };
        let entries = log["audit_log_entries"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let groups = fold_audit(entries);
        let last = groups.len().saturating_sub(1);
        for (n, i) in groups.into_iter().enumerate() {
            let e = &entries[i];
            let parts = self.audit_sentence(g, log, e);
            let reason = e["reason"].as_str().filter(|r| !r.is_empty());
            let date = Id::from_value(&e["id"]).and_then(|id| crate::dates::local((id.timestamp_ms() / 1000) as i64)).map(|d| crate::dates::format(&d, crate::dates::Format::Date)).unwrap_or_default();
            let rounding = Rounding { nw: if n == 0 { 8.0 } else { 0.0 }, ne: if n == 0 { 8.0 } else { 0.0 }, sw: if n == last { 8.0 } else { 0.0 }, se: if n == last { 8.0 } else { 0.0 } };
            egui::Frame::none().fill(t.bg_tertiary).rounding(rounding).inner_margin(12.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let w = ui.available_width();
                let date_g = ui.painter().layout_no_wrap(date.clone(), medium(14.0), t.header_primary);
                let mut job = egui::text::LayoutJob::default();
                for (text, strong) in &parts {
                    let (font, color) = if *strong { (bold_font(14.0), t.header_primary) } else { (FontId::proportional(14.0), t.text_normal) };
                    job.append(text, 0.0, egui::TextFormat { font_id: font, color, ..Default::default() });
                }
                job.wrap.max_width = w - date_g.size().x - 12.0;
                let galley = ui.painter().layout_job(job);
                let (row, _) = ui.allocate_exact_size(vec2(w, galley.size().y.max(18.0)), Sense::hover());
                ui.painter().galley(row.min, galley, t.text_normal);
                ui.painter().galley(pos2(row.right() - date_g.size().x, row.top()), date_g, t.header_primary);
                if let Some(reason) = reason {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(reason).size(14.0).color(t.text_muted));
                }
            });
            if n != last {
                ui.add_space(1.0);
            }
        }
    }

    /// Server Activity's rows: the messages, links or media they sent here,
    /// in the search results (Discord's message history page).
    fn mod_view_search(&mut self, g: Id, user: &User, which: u8) {
        let Some(ch) = self.current_channel else { return };
        let mut filters = SearchQuery { author_id: vec![user.id], ..Default::default() };
        let mut text = format!("from:{}", user.username);
        match which {
            1 => {
                filters.has = vec!["link".into()];
                text.push_str(" has:link");
            }
            2 => {
                filters.attachment_extension = MEDIA_EXTENSIONS.iter().map(|e| e.to_string()).collect();
                text.push_str(" has:file");
            }
            _ => {}
        }
        // From the Members page: back to the chat, where the results show.
        self.guild_pages.open = None;
        self.search_input = text.clone();
        self.run_search(Some(g), ch, false, text, filters);
    }

    /// A role picked in the + list (taken after drawing).
    fn mod_view_take_role_pick(&mut self) {
        let key = egui::Id::new("mod_view_role_pick");
        if let Some((g, u, role, add)) = self.ctx.data_mut(|d| d.remove_temp::<(u64, u64, u64, bool)>(key)) {
            self.mod_set_role(Id(g), Id(u), Id(role), add);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u64, kind: u64, target: &str, user: &str) -> Value {
        json!({ "id": id.to_string(), "action_type": kind, "target_id": target, "user_id": user })
    }

    /// A snowflake `secs` seconds after Discord's epoch.
    fn at(secs: u64) -> u64 {
        (secs * 1000) << 22
    }

    #[test]
    fn audit_entries_fold_like_discords() {
        // Newest first: two role updates a minute apart fold; one an hour
        // later doesn't; message deletes never fold.
        let list = vec![
            entry(at(10_000), 72, "5", "1"),
            entry(at(9_000), 72, "5", "1"),
            entry(at(7_260), 25, "5", "1"),
            entry(at(3_660), 25, "5", "1"),
            entry(at(3_600), 25, "5", "1"),
        ];
        assert_eq!(fold_audit(&list), vec![0, 1, 2, 4]);
        assert_eq!(fold_audit(&[]), Vec::<usize>::new());
    }

    #[test]
    fn the_counts_ask_one_search_with_three_tabs() {
        let b = counts_body(Id(7));
        assert_eq!(b["tabs"]["messages"], json!({ "author_id": ["7"], "limit": 1, "cursor": null }));
        assert_eq!(b["tabs"]["links"]["has"], json!(["link"]));
        assert_eq!(b["tabs"]["media"]["attachment_extension"].as_array().map(Vec::len), Some(12));
        assert_eq!(b["track_exact_total_hits"], json!(true));
    }

    #[test]
    fn a_timeout_counts_down_in_units() {
        assert_eq!(countdown(90_061), "1d 1h 1m 1s");
        assert_eq!(countdown(59), "59s");
        assert_eq!(countdown(3600), "1h 0m 0s");
    }

    #[test]
    fn every_permission_is_counted_once() {
        assert_eq!(ALL_PERMS.count_ones(), 53);
        assert_eq!(MOD_PERMS.count_ones(), 15);
        assert_eq!(ELEVATED & !MOD_PERMS, 0);
    }
}
