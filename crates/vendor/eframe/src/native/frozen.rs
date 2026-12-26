//! Velora: notices a window whose picture no longer reaches the screen.
//!
//! With AMD's OpenGL driver a see-through window sometimes keeps showing one
//! old frame for good: Velora runs, answers clicks and presents frames, but
//! Windows never gets them, and resizing or minimizing doesn't help. Only a new
//! window does (`GlowWinitApp::replace_window`).
//!
//! The pixel in the window's top left corner changes shade every few seconds,
//! and what Windows shows of it is read back a moment later.
#![allow(unsafe_code)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use glow::HasContext as _;
use winapi::shared::windef::HWND;
use winapi::um::{wingdi, winuser};

/// Test aid: frames are not presented, as when the picture freezes, until the
/// window is replaced.
pub static DROP_FRAMES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Asks for a new main window in place of the open one, once that isn't in full
/// screen: a fresh surface, whatever the driver made of the old one.
pub static RENEW_WINDOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

const SHADES: [u8; 2] = [0, 24];
/// Readings in a row that didn't follow the pixel before the window counts as frozen.
const MISSES: u8 = 3;

/// Whether the readings follow the pixel.
#[derive(Default)]
struct Verdict {
    last: Option<u8>,
    /// It has followed once: this window's picture can be read at all.
    works: bool,
    misses: u8,
}

impl Verdict {
    /// `in_use`: this is the active window. Others may be read as they were
    /// (a locked PC), so a reading that didn't follow counts only then.
    fn read(&mut self, shade: u8, in_use: bool) {
        match self.last.replace(shade) {
            Some(last) if last.abs_diff(shade) >= 6 => (self.works, self.misses) = (true, 0),
            Some(_) if self.works && in_use => self.misses = self.misses.saturating_add(1),
            _ => {}
        }
    }
}

#[derive(Default)]
struct Check {
    running: bool,
    verdict: Verdict,
}

pub struct Watch {
    lit: bool,
    at: Instant,
    check: Arc<Mutex<Check>>,
}

impl Default for Watch {
    fn default() -> Self {
        Self { lit: false, at: Instant::now(), check: Arc::default() }
    }
}

impl Watch {
    fn misses(&self) -> u8 {
        self.check.lock().map_or(0, |c| c.verdict.misses)
    }

    /// The last reading didn't follow: frames are wanted to look again.
    pub fn doubtful(&self) -> bool {
        self.misses() > 0
    }

    pub fn frozen(&self) -> bool {
        self.misses() >= MISSES
    }

    /// After a frame is drawn, before it is presented.
    pub fn mark(&mut self, gl: &glow::Context, hwnd: isize, height: u32, ctx: &egui::Context) {
        let every = Duration::from_millis(if self.doubtful() { 300 } else { 2000 });
        if self.at.elapsed() >= every && readable(hwnd) {
            let start = self.check.lock().is_ok_and(|mut c| !std::mem::replace(&mut c.running, true));
            if start {
                self.at = Instant::now();
                self.lit = !self.lit;
                let (check, ctx) = (self.check.clone(), ctx.clone());
                std::thread::spawn(move || {
                    // (Long after the display has shown the frame.)
                    std::thread::sleep(Duration::from_millis(300));
                    let shade = readable(hwnd).then(|| corner(hwnd)).flatten();
                    let Ok(mut check) = check.lock() else { return };
                    check.running = false;
                    match shade {
                        Some(shade) => check.verdict.read(shade, in_use(hwnd)),
                        None => check.verdict.last = None,
                    }
                    if check.verdict.misses > 0 {
                        ctx.request_repaint_after(Duration::from_millis(50));
                    }
                });
            }
        }
        let shade = f32::from(SHADES[usize::from(self.lit)]) / 255.0;
        // SAFETY: plain GL calls on the current context; egui sets the scissor before it draws.
        unsafe {
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(0, height as i32 - 1, 1, 1);
            gl.color_mask(true, true, true, true);
            gl.clear_color(shade, shade, shade, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
    }
}

fn in_use(hwnd: isize) -> bool {
    // SAFETY: a plain call.
    unsafe { winuser::GetForegroundWindow() == hwnd as HWND }
}

/// Shown, and not kept out of captures (its picture reads black then).
fn readable(hwnd: isize) -> bool {
    let hwnd = hwnd as HWND;
    let mut affinity = 0;
    // SAFETY: calls that take any handle, also one of a window that is gone.
    unsafe {
        winuser::IsWindowVisible(hwnd) != 0
            && winuser::IsIconic(hwnd) == 0
            && winuser::GetWindowDisplayAffinity(hwnd, &mut affinity) != 0
            && affinity == 0
    }
}

/// The corner pixel as Windows has it, even under another window.
fn corner(hwnd: isize) -> Option<u8> {
    const PW_CLIENTONLY_RENDERFULLCONTENT: u32 = 1 | 2;
    // SAFETY: the device contexts and the bitmap are made and freed here.
    unsafe {
        let screen = winuser::GetDC(std::ptr::null_mut());
        let dc = wingdi::CreateCompatibleDC(screen);
        let bitmap = wingdi::CreateCompatibleBitmap(screen, 1, 1);
        let before = wingdi::SelectObject(dc, bitmap.cast());
        let printed = winuser::PrintWindow(hwnd as HWND, dc, PW_CLIENTONLY_RENDERFULLCONTENT) != 0;
        let color = wingdi::GetPixel(dc, 0, 0);
        wingdi::SelectObject(dc, before);
        wingdi::DeleteObject(bitmap.cast());
        wingdi::DeleteDC(dc);
        winuser::ReleaseDC(std::ptr::null_mut(), screen);
        (printed && color != wingdi::CLR_INVALID).then_some((color >> 8) as u8)
    }
}

/// Makes a window in full screen one row taller than its screen (out of sight).
/// A window of exactly the screen's size may be shown past Windows' compositor,
/// in a mode of the driver's own, and be black where it is see-through afterwards.
pub fn outgrow_screen(hwnd: isize) {
    let hwnd = hwnd as HWND;
    // SAFETY: a live window of this thread; the structures are filled in here.
    unsafe {
        let mut at = std::mem::zeroed();
        let mut screen: winuser::MONITORINFO = std::mem::zeroed();
        screen.cbSize = std::mem::size_of::<winuser::MONITORINFO>() as u32;
        let monitor = winuser::MonitorFromWindow(hwnd, winuser::MONITOR_DEFAULTTONEAREST);
        if winuser::GetWindowRect(hwnd, &mut at) == 0 || winuser::GetMonitorInfoW(monitor, &mut screen) == 0 {
            return;
        }
        let full = screen.rcMonitor;
        if (at.left, at.top, at.right, at.bottom) == (full.left, full.top, full.right, full.bottom) {
            let flags = winuser::SWP_NOMOVE | winuser::SWP_NOZORDER | winuser::SWP_NOACTIVATE;
            winuser::SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, full.right - full.left, full.bottom - full.top + 1, flags);
        }
    }
}

/// Windows fades a window in and out as it opens and closes: not wanted while one
/// takes another's place.
pub fn fades(hwnd: isize, on: bool) {
    use winapi::um::dwmapi;
    let off = i32::from(!on);
    // SAFETY: a window of this thread, and a BOOL that outlives the call.
    unsafe {
        if on {
            // (What was just shown or closed is on screen first.)
            dwmapi::DwmFlush();
        }
        dwmapi::DwmSetWindowAttribute(hwnd as HWND, dwmapi::DWMWA_TRANSITIONS_FORCEDISABLED, (&off as *const i32).cast(), 4);
    }
}

/// What the new window takes over from the old one: its restored place while
/// maximized, the windows inside it (a player's web page) and its capture setting.
pub fn hand_over(old: isize, new: isize) {
    let (old, new) = (old as HWND, new as HWND);
    // SAFETY: two live windows of this thread.
    unsafe {
        let mut place: winuser::WINDOWPLACEMENT = std::mem::zeroed();
        place.length = std::mem::size_of::<winuser::WINDOWPLACEMENT>() as u32;
        if winuser::IsZoomed(old) != 0 && winuser::GetWindowPlacement(old, &mut place) != 0 {
            place.showCmd = winuser::SW_HIDE as u32;
            winuser::SetWindowPlacement(new, &place);
        }
        let mut affinity = 0;
        if winuser::GetWindowDisplayAffinity(old, &mut affinity) != 0 && affinity != 0 {
            winuser::SetWindowDisplayAffinity(new, affinity);
        }
        loop {
            let child = winuser::GetWindow(old, winuser::GW_CHILD);
            if child.is_null() || winuser::SetParent(child, new).is_null() {
                break;
            }
        }
    }
}

#[test]
fn a_picture_that_stops_following_is_frozen_but_one_never_read_is_not() {
    let mut v = Verdict::default();
    for _ in 0..9 {
        v.read(0, true);
    }
    assert_eq!(v.misses, 0, "a window that always reads black");
    v.read(24, false);
    v.read(0, true);
    v.read(0, false);
    assert_eq!(v.misses, 0, "not in use");
    v.read(0, true);
    assert_eq!(v.misses, 1);
    v.read(24, true);
    assert_eq!(v.misses, 0, "a late frame");
    for _ in 0..MISSES {
        v.read(24, true);
    }
    assert_eq!(v.misses, MISSES);
}
