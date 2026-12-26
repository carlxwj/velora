//! Windows' own emoji (Segoe UI Emoji), drawn by Direct2D: what Discord shows
//! in names (channels, servers, people), which are plain text there. Messages
//! keep Discord's Twemoji.

use eframe::egui;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use windows::core::{w, Interface, Result};
use windows::Win32::Foundation::BOOL;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

/// The picture's side, in pixels (Twemoji's).
const SIDE: u32 = 72;
/// The font size in it: names draw the picture 1.15 em wide, the font's em
/// is Discord's 16 px there.
const EM: f32 = SIDE as f32 / 1.15;

/// `seq` as premultiplied RGBA, [`SIDE`] square; None when Windows' font
/// lacks it, or for a flag (it only has their letters).
fn draw(seq: &str) -> Option<Vec<u8>> {
    let first = seq.chars().next()? as u32;
    if (0x1F1E6..=0x1F1FF).contains(&first) || seq.contains('\u{E007F}') {
        return None;
    }
    render(seq, first).map_err(|e| log::debug!("native emoji: {e}")).ok().flatten()
}

fn render(seq: &str, first: u32) -> Result<Option<Vec<u8>>> {
    // SAFETY: COM calls on objects made here; the buffer's size is passed along.
    unsafe {
        let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let mut fonts = None;
        write.GetSystemFontCollection(&mut fonts, false)?;
        let Some(fonts) = fonts else { return Ok(None) };
        let (mut index, mut found) = (0, BOOL(0));
        fonts.FindFamilyName(w!("Segoe UI Emoji"), &mut index, &mut found)?;
        if !found.as_bool() || !fonts.GetFontFamily(index)?.GetFont(0)?.HasCharacter(first)?.as_bool() {
            return Ok(None);
        }
        let format = write.CreateTextFormat(w!("Segoe UI Emoji"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, EM, w!("en-us"))?;
        format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;

        let imaging: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bitmap = imaging.CreateBitmap(SIDE, SIDE, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
        let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let target = d2d.CreateWicBitmapRenderTarget(&bitmap, &props)?;
        let white = target.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, None)?;
        // (The variation selector asks for the colour form of ❤, ☎…)
        let text: Vec<u16> = if seq.chars().count() == 1 { format!("{seq}\u{FE0F}") } else { seq.to_string() }.encode_utf16().collect();
        target.BeginDraw();
        target.Clear(None);
        let side = SIDE as f32;
        target.DrawText(&text, &format, &D2D_RECT_F { left: 0.0, top: 0.0, right: side, bottom: side }, &white, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, DWRITE_MEASURING_MODE_NATURAL);
        target.EndDraw(None, None)?;
        let mut px = vec![0u8; (SIDE * SIDE * 4) as usize];
        bitmap.cast::<IWICBitmapSource>()?.CopyPixels(std::ptr::null(), SIDE * 4, &mut px)?;
        px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        Ok(Some(px))
    }
}

/// `seq`'s picture as a texture, drawn the first time it is asked for.
pub fn texture(ctx: &egui::Context, seq: &str) -> Option<egui::TextureId> {
    let cache: Textures = ctx.data_mut(|d| d.get_temp_mut_or_default::<Textures>(egui::Id::new("native_emoji")).clone());
    let mut textures = cache.0.lock().ok()?;
    if let Some(t) = textures.get(seq) {
        return t.as_ref().map(|t| t.id());
    }
    let made = draw(seq).map(|px| {
        let image = egui::ColorImage::from_rgba_premultiplied([SIDE as usize; 2], &px);
        ctx.load_texture("native-emoji", image, crate::ui::SMOOTH)
    });
    textures.entry(seq.to_owned()).or_insert(made).as_ref().map(|t| t.id())
}

/// Each emoji shown so far (None: Twemoji's is shown instead).
#[derive(Clone, Default)]
struct Textures(Arc<Mutex<HashMap<String, Option<egui::TextureHandle>>>>);

#[test]
fn windows_draws_its_emoji_in_colour() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    // SAFETY: COM for this test's own thread.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let px = draw("👋").unwrap();
    assert!(px.chunks_exact(4).filter(|p| p[3] > 200 && p[0] > p[2].saturating_add(60)).count() > 500, "a yellow hand");
    assert!(draw("🇫🇷").is_none(), "flags stay Twemoji's");
}
