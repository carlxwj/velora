//! The Shop's moving pictures: Discord's banners and packs are WebM videos
//! (VP9, up to 4240 px wide, often see-through) that loop without sound.
//! They are too big for [`crate::video`]'s clips, which keep every frame, so
//! each is decoded as it plays, on a thread of its own, one frame at a time.
//! The thread ends a moment after the picture was last drawn.
//!
//! A WebM keeps its transparency as a second video beside each frame, which
//! Windows' decoder leaves out: [`alpha_webm`] makes a file of just that one,
//! decoded in step with the first.

use crate::video::{mp4_frames, opacity_frames, FrameRows};
use eframe::egui::{self, load::BytesPoll, Color32, ColorImage};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::sync_channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Not drawn for this long: the video stops (and starts over next time).
const UNSEEN: Duration = Duration::from_millis(500);

struct Shared {
    /// The newest frame, not on the graphics card yet.
    frame: Mutex<Option<ColorImage>>,
    seen: Mutex<Instant>,
    ended: AtomicBool,
}

impl Shared {
    fn wanted(&self) -> bool {
        self.seen.lock().is_ok_and(|s| s.elapsed() < UNSEEN)
    }
}

struct Playing {
    shared: Arc<Shared>,
    texture: Option<egui::TextureHandle>,
    /// Couldn't be played: not tried again at every frame.
    failed: bool,
}

thread_local! {
    static PLAYING: RefCell<HashMap<String, Playing>> = RefCell::default();
}

/// The frame of `url` to draw now over `size` pixels (covering them), once
/// there is one: the still picture shows until then. Call it at each frame
/// it is on screen.
pub fn texture(ctx: &egui::Context, url: &str, size: [f32; 2]) -> Option<egui::TextureHandle> {
    // (In steps, so resizing the window doesn't start it over at every pixel.)
    let cover = size.map(|v| (v.max(1.0) / 256.0).ceil() as usize * 256);
    let key = format!("{url}#{}x{}", cover[0], cover[1]);
    PLAYING.with_borrow_mut(|playing| {
        if !playing.contains_key(&key) {
            let Ok(BytesPoll::Ready { bytes, .. }) = ctx.try_load_bytes(url) else { return None };
            let bytes = crate::net_images::shared_bytes(bytes);
            let shared = Arc::new(Shared { frame: Mutex::default(), seen: Mutex::new(Instant::now()), ended: AtomicBool::new(false) });
            let (sh, wake, name) = (shared.clone(), ctx.clone(), url.to_owned());
            let started = std::thread::Builder::new().name("discord-loop-video".into()).spawn(move || {
                let show = |img| {
                    if let Ok(mut f) = sh.frame.lock() {
                        *f = Some(img);
                    }
                    // (Not at once: videos side by side share a repaint.)
                    wake.request_repaint_after(Duration::from_millis(20));
                };
                match play(&bytes, cover, &|| sh.wanted(), &show) {
                    Ok(()) => sh.ended.store(true, Ordering::Relaxed),
                    Err(e) => log::warn!("loop video: {e} ({})", crate::net_images::log_url(&name)),
                }
            });
            playing.insert(key.clone(), Playing { shared, texture: None, failed: started.is_err() });
        }
        let p = playing.get_mut(&key)?;
        if p.failed {
            return None;
        }
        if let Ok(mut seen) = p.shared.seen.lock() {
            *seen = Instant::now();
        }
        if let Some(img) = p.shared.frame.lock().ok().and_then(|mut f| f.take()) {
            match &mut p.texture {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => p.texture = Some(ctx.load_texture("loop-video", img, egui::TextureOptions::LINEAR)),
            }
        }
        p.texture.clone()
    })
}

/// Once a frame: the videos that ended give back their texture.
pub fn purge() {
    PLAYING.with_borrow_mut(|p| p.retain(|_, v| !v.shared.ended.load(Ordering::Relaxed)));
}

/// `frame` made a whole number of times smaller, as small as still covers
/// `cover`: each pixel the average of a square of them. (A finer filter took
/// over a processor core for one banner; the graphics card does the rest.)
fn shrunk(frame: &FrameRows, cover: [usize; 2]) -> ColorImage {
    let [w, h] = frame.size;
    let k = (w / cover[0].max(1)).min(h / cover[1].max(1)).clamp(1, 15);
    let [nw, nh] = [w / k, h / k];
    let (mut line, mut sums) = (vec![0u8; w * 4], vec![0u16; w * 4]);
    let mut pixels = Vec::with_capacity(nw * nh);
    let area = (k * k) as u32;
    for y in 0..nh {
        sums.fill(0);
        for i in 0..k {
            (frame.row)(y * k + i, &mut line);
            sums.iter_mut().zip(&line).for_each(|(s, v)| *s += *v as u16);
        }
        pixels.extend(sums.chunks_exact(k * 4).map(|px| {
            let mut t = [0u32; 3];
            for p in px.chunks_exact(4) {
                (0..3).for_each(|c| t[c] += p[c] as u32);
            }
            let [r, g, b] = t.map(|v| ((v + area / 2) / area) as u8);
            Color32::from_rgb(r, g, b)
        }));
    }
    ColorImage { size: [nw, nh], pixels }
}

/// Decode `bytes` over and over at real speed while it is `wanted`, each
/// frame given to `show`.
pub fn play(bytes: &[u8], cover: [usize; 2], wanted: &dyn Fn() -> bool, show: &dyn Fn(ColorImage)) -> Result<(), String> {
    let alpha = alpha_webm(bytes);
    let mut start = Instant::now();
    while wanted() {
        let (mut last, mut step) = (0i64, 0i64);
        let mut any = false;
        frames(bytes, alpha.as_ref(), cover, &mut |ts, img| {
            (step, last, any) = (if any { ts - last } else { 0 }, ts, true);
            let due = start + Duration::from_nanos(ts.max(0) as u64 * 100);
            let now = Instant::now();
            match due.checked_duration_since(now) {
                Some(early) => std::thread::sleep(early),
                // Too slow a computer: it plays on from here, late.
                None if now - due > Duration::from_millis(300) => start += now - due,
                None => {}
            }
            show(img);
            wanted()
        })?;
        if !any {
            return Err("no picture".into());
        }
        start += Duration::from_nanos((last + step).max(0) as u64 * 100);
    }
    Ok(())
}

/// Each frame of `bytes` (its time in 100 ns), see-through where `alpha`'s is.
fn frames(bytes: &[u8], alpha: Option<&Alpha>, cover: [usize; 2], on_frame: &mut dyn FnMut(i64, ColorImage) -> bool) -> Result<(), String> {
    let scale = |f: &FrameRows| shrunk(f, cover);
    let Some(alpha) = alpha else { return mp4_frames(bytes, &scale, on_frame) };
    std::thread::scope(|s| {
        let (tx, rx) = sync_channel::<ColorImage>(2);
        s.spawn(move || {
            if let Err(e) = opacity_frames(&alpha.webm, &scale, &mut |_, img| tx.send(img).is_ok()) {
                log::warn!("loop video: its transparency: {e}");
            }
        });
        let (mut rx, mut opacity) = (Some(rx), None);
        mp4_frames(bytes, &scale, &mut |ts, mut img| {
            if let Some(next) = rx.as_ref().and_then(|rx| rx.recv().ok()) {
                opacity = Some(next);
                if alpha.still {
                    rx = None;
                }
            }
            if let Some(a) = opacity.as_ref().filter(|a| a.size == img.size) {
                for (p, a) in img.pixels.iter_mut().zip(&a.pixels) {
                    let a = a.r();
                    let [r, g, b] = [p.r(), p.g(), p.b()].map(|v| ((v as u16 * a as u16 + 127) / 255) as u8);
                    *p = Color32::from_rgba_premultiplied(r, g, b, a);
                }
            }
            on_frame(ts, img)
        })
    })
}

// ---- WebM (EBML) ---------------------------------------------------------------

const SEGMENT: u32 = 0x1853_8067;
const INFO: u32 = 0x1549_A966;
const TRACKS: u32 = 0x1654_AE6B;
const CLUSTER: u32 = 0x1F43_B675;
const TRACK_ENTRY: u32 = 0xAE;
const TRACK_NUMBER: u32 = 0xD7;
const VIDEO: u32 = 0xE0;
const ALPHA_MODE: u32 = 0x53C0;
const COLOUR: u32 = 0x55B0;
const COLOUR_RANGE: u32 = 0x55B9;
const TIMECODE: u32 = 0xE7;
const SIMPLE_BLOCK: u32 = 0xA3;
const BLOCK_GROUP: u32 = 0xA0;
const BLOCK: u32 = 0xA1;
const REFERENCE_BLOCK: u32 = 0xFB;
const BLOCK_ADDITIONS: u32 = 0x75A1;
const BLOCK_MORE: u32 = 0xA6;
const BLOCK_ADDITIONAL: u32 = 0xA5;

/// A variable-length number at the start of `d`: (value, bytes it takes),
/// with its length marker kept (an element's ID) or not (a size).
fn vint(d: &[u8], keep: bool) -> Option<(u64, usize)> {
    let first = *d.first()?;
    let len = first.leading_zeros() as usize + 1;
    let raw = d.get(..len.min(9))?;
    if len > 8 {
        return None;
    }
    let head = if keep { first } else { (first as u16 & ((1u16 << (8 - len)) - 1)) as u8 };
    Some((raw[1..].iter().fold(head as u64, |v, b| v << 8 | *b as u64), len))
}

/// The elements in `d`: (ID, content). Ends at the first it can't read (one
/// of unknown size, from a live stream, included).
fn elements(mut d: &[u8]) -> impl Iterator<Item = (u32, &[u8])> {
    std::iter::from_fn(move || {
        let (id, a) = vint(d, true)?;
        let (size, b) = vint(&d[a..], false)?;
        let rest = &d[a + b..];
        let content = rest.get(..usize::try_from(size).ok()?)?;
        d = &rest[content.len()..];
        Some((u32::try_from(id).ok()?, content))
    })
}

fn child(d: &[u8], id: u32) -> Option<&[u8]> {
    elements(d).find(|(i, _)| *i == id).map(|(_, c)| c)
}

fn put(out: &mut Vec<u8>, id: u32, content: &[u8]) {
    let id = id.to_be_bytes();
    out.extend(&id[id.iter().position(|b| *b != 0).unwrap_or(3)..]);
    out.extend((content.len() as u64 | 1 << 56).to_be_bytes());
    out.extend(content);
}

/// A video's transparency (see [`alpha_webm`]).
struct Alpha {
    webm: Vec<u8>,
    /// It never changes (a banner's faded edges): its first frame is enough.
    still: bool,
}

/// A frame of transparency this small says "as before".
const SAME: usize = 256;

/// The transparency of a WebM video as a WebM video of its own (its
/// brightness is the opacity); None when it has none.
fn alpha_webm(bytes: &[u8]) -> Option<Alpha> {
    let (header_id, header) = elements(bytes).next()?;
    let segment = child(bytes, SEGMENT)?;
    let track = elements(child(segment, TRACKS)?).filter(|(id, _)| *id == TRACK_ENTRY).map(|(_, t)| t).find(|t| child(t, VIDEO).and_then(|v| child(v, ALPHA_MODE)).is_some_and(|a| a.iter().any(|b| *b != 0)))?;
    let number = child(track, TRACK_NUMBER)?.iter().fold(0u64, |v, b| v << 8 | *b as u64);

    let mut entry = Vec::new();
    for (id, content) in elements(track) {
        if id != VIDEO {
            put(&mut entry, id, content);
            continue;
        }
        let mut video = Vec::new();
        for (id, content) in elements(content).filter(|(id, _)| ![ALPHA_MODE, COLOUR].contains(id)) {
            put(&mut video, id, content);
        }
        // (Opacity goes from 0 to 255, not a picture's 16 to 235.)
        let mut colour = Vec::new();
        put(&mut colour, COLOUR_RANGE, &[2]);
        put(&mut video, COLOUR, &colour);
        put(&mut entry, VIDEO, &video);
    }
    let (mut tracks, mut out_segment) = (Vec::new(), Vec::new());
    put(&mut tracks, TRACK_ENTRY, &entry);
    put(&mut out_segment, INFO, child(segment, INFO)?);
    put(&mut out_segment, TRACKS, &tracks);

    let (mut any, mut still) = (false, true);
    for (_, cluster) in elements(segment).filter(|(id, _)| *id == CLUSTER) {
        let mut out = Vec::new();
        put(&mut out, TIMECODE, child(cluster, TIMECODE)?);
        for (_, group) in elements(cluster).filter(|(id, _)| *id == BLOCK_GROUP) {
            let Some(block) = child(group, BLOCK) else { continue };
            let (track, len) = vint(block, false)?;
            if track != number {
                continue;
            }
            // Every frame has its own, or the two would come apart.
            let alpha = child(child(child(group, BLOCK_ADDITIONS)?, BLOCK_MORE)?, BLOCK_ADDITIONAL)?;
            let mut simple = block.get(..len + 2)?.to_vec();
            simple.push(if child(group, REFERENCE_BLOCK).is_none() { 0x80 } else { 0 });
            simple.extend(alpha);
            still &= !any || alpha.len() < SAME;
            put(&mut out, SIMPLE_BLOCK, &simple);
            any = true;
        }
        put(&mut out_segment, CLUSTER, &out);
    }
    let mut out = Vec::new();
    put(&mut out, header_id, header);
    put(&mut out, SEGMENT, &out_segment);
    any.then_some(Alpha { webm: out, still })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinks_by_averaging_and_never_grows() {
        // Columns 0, 10, 20, 30…: pairs average to 5, 25, 45…
        let row = |_: usize, out: &mut [u8]| out.chunks_exact_mut(4).enumerate().for_each(|(x, p)| p.fill(x as u8 * 10));
        let f = FrameRows { size: [9, 4], at: 0, row: &row };
        let img = shrunk(&f, [4, 2]);
        assert_eq!((img.size, img.pixels[5]), ([4, 2], Color32::from_rgb(25, 25, 25)));
        assert_eq!(shrunk(&f, [100, 100]).size, [9, 4]);
    }

    #[test]
    fn damaged_files_have_no_transparency() {
        let file = include_bytes!("../testdata/see-through.webm");
        for cut in 0..file.len().min(600) {
            let _ = alpha_webm(&file[..cut]);
        }
        assert!(alpha_webm(b"").is_none());
        assert!(alpha_webm(&[0xFF; 64]).is_none());
    }

    /// Red, 64×64, 6 frames: opaque on the left half, a quarter opaque on the right.
    #[cfg(windows)]
    #[test]
    fn a_see_through_video_keeps_its_transparency() {
        let file = include_bytes!("../testdata/see-through.webm");
        let alpha = alpha_webm(file).expect("it has transparency");
        let mut n = 0;
        let played = frames(file, Some(&alpha), [64, 64], &mut |_, img| {
            let (left, right) = (img[(12, 32)], img[(52, 32)]);
            assert!(left.a() > 250 && left.r() > 240, "{left:?}");
            assert!((58..=70).contains(&right.a()) && right.r().abs_diff(right.a()) < 8, "{right:?}");
            n += 1;
            true
        });
        // Windows Server (GitHub's machines) comes without the VP9 decoder.
        let no_decoder = windows::core::Error::from(windows::Win32::Media::MediaFoundation::MF_E_TOPO_CODEC_NOT_FOUND).message();
        if played.as_ref().is_err_and(|e| *e == no_decoder) {
            eprintln!("skipped: no VP9 decoder on this Windows");
            return;
        }
        played.unwrap();
        assert_eq!(n, 6);
    }
}
