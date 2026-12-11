//! Hand-rolled window size/position persistence for the main window.
//!
//! Replaces `tauri-plugin-window-state`: the plugin only let us override the state
//! *filename*, not its directory, and always `create_dir_all`ed `%APPDATA%\<id>` even
//! in portable mode. Rolling our own lets the state live next to the rest of the
//! config (`moonpool_dir`) in both modes - `%USERPROFILE%\.moonpool\moonpool-config\
//! window-state.json` when installed, `{MP_DATA}\window-state.json` in a portable
//! bundle - so nothing leaks outside a portable folder and there's no stray AppData
//! directory.
//!
//! Scope is deliberately small: physical size + position, a maximized flag and the
//! anchored edges (see `snap`) for the `main` window. A missing or corrupt file falls back to the config default size/pos
//! (1200x780, at the OS default position) by simply doing nothing on restore.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
#[cfg(windows)]
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewWindow};

use crate::snap::{self, Anchor, Span};

/// A real window is never smaller than this; used to reject degenerate saved state
/// (the borderless minimize sliver) and to validate a file before restoring it.
const MIN_DIM: u32 = 300;

#[derive(Clone, Serialize, Deserialize, Default)]
struct WinState {
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    #[serde(default)]
    maximized: bool,
    #[serde(default)]
    anchor: Anchor,
}

/// `<moonpool_dir>/window-state.json`, mode-aware via `moonpool_dir`.
fn state_file(app: &tauri::AppHandle) -> Option<PathBuf> {
    crate::moonpool_dir(app).map(|d| d.join("window-state.json"))
}

/// Read the saved state, or None if absent / unreadable / corrupt (so callers fall
/// back to the window's config defaults).
fn load(path: &PathBuf) -> Option<WinState> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<WinState>(&text).ok()
}

/// Whether the saved rect overlaps any currently-connected monitor, so we don't
/// restore the window onto a display that has since been unplugged (stranding it
/// off-screen). If we can't enumerate monitors, assume it's fine.
fn on_screen(window: &WebviewWindow, s: &WinState) -> bool {
    let monitors = match window.available_monitors() {
        Ok(m) if !m.is_empty() => m,
        _ => return true,
    };
    monitors.iter().any(|m| overlaps(m, s))
}

fn overlaps(m: &Monitor, s: &WinState) -> bool {
    let (l, t) = (s.x, s.y);
    let (r, b) = (s.x + s.width as i32, s.y + s.height as i32);
    let mp = m.position();
    let ms = m.size();
    let (ml, mt) = (mp.x, mp.y);
    let (mr, mb) = (mp.x + ms.width as i32, mp.y + ms.height as i32);
    // Standard AABB overlap test.
    l < mr && r > ml && t < mb && b > mt
}

/// Restore the main window's geometry from disk, returning whether it was placed on
/// screen: on its anchored edges if it has any, else at the saved position, wholly inside
/// the work area either way. No-op
/// (keep config defaults) when there's no file, it's corrupt, or the saved size is
/// degenerate. Call in `setup` before the poller starts.
pub fn restore(window: &WebviewWindow) -> bool {
    let Some(path) = state_file(window.app_handle()) else {
        return false;
    };
    let Some(s) = load(&path) else {
        log(window, "restore: no readable saved state".into());
        return false; // absent or corrupt -> config default size/pos
    };
    if s.width < MIN_DIM || s.height < MIN_DIM {
        log(
            window,
            format!("restore: saved size {}x{} too small", s.width, s.height),
        );
        return false;
    }
    let _ = window.set_size(PhysicalSize::new(s.width, s.height));
    let monitors = window.available_monitors().unwrap_or_default();
    // The saved monitor may be gone or resized; the anchor still means something.
    let target = monitors
        .iter()
        .find(|m| overlaps(m, &s))
        .cloned()
        .or_else(|| window.primary_monitor().ok().flatten())
        .and_then(|m| {
            // With no anchor a spot on no monitor means nothing; leave the OS default.
            (s.anchor != Anchor::default() || on_screen(window, &s))
                .then(|| anchored(window, &m, (s.x, s.y), (s.width, s.height), s.anchor))
        });
    let placed = target.is_some_and(|p| window.set_position(p).is_ok());
    let areas: Vec<_> = monitors.iter().map(|m| *m.work_area()).collect();
    log(
        window,
        format!(
            "restore: saved {}x{} at {},{} anchor={:?} target={target:?} now={:?} work areas={areas:?}",
            s.width,
            s.height,
            s.x,
            s.y,
            s.anchor,
            window.outer_position().ok()
        ),
    );
    if s.maximized {
        let _ = window.maximize();
    }
    placed
}

/// Whether the window as it stands overlaps a connected monitor.
pub fn is_on_screen(window: &WebviewWindow) -> bool {
    match (window.outer_position(), window.inner_size()) {
        (Ok(p), Ok(sz)) => on_screen(
            window,
            &WinState {
                x: p.x,
                y: p.y,
                width: sz.width,
                height: sz.height,
                ..Default::default()
            },
        ),
        _ => true,
    }
}

pub fn log(window: &WebviewWindow, line: String) {
    crate::log_line(window.app_handle(), &format!("win {line}"));
}

/// How far the visible frame sits inside the outer rect: left, top, right, bottom.
/// Windows pads a resizable window with an invisible border that would leave a gap.
#[cfg(windows)]
fn insets(window: &WebviewWindow) -> (i32, i32, i32, i32) {
    window.hwnd().map_or((0, 0, 0, 0), frame_insets)
}

#[cfg(windows)]
fn frame_insets(hwnd: windows::Win32::Foundation::HWND) -> (i32, i32, i32, i32) {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    let (mut outer, mut seen) = (RECT::default(), RECT::default());
    let ok = unsafe {
        GetWindowRect(hwnd, &mut outer).is_ok()
            && DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&mut seen as *mut RECT).cast(),
                std::mem::size_of::<RECT>() as u32,
            )
            .is_ok()
    };
    if !ok {
        return (0, 0, 0, 0);
    }
    (
        seen.left - outer.left,
        seen.top - outer.top,
        outer.right - seen.right,
        outer.bottom - seen.bottom,
    )
}

#[cfg(not(windows))]
fn insets(_: &WebviewWindow) -> (i32, i32, i32, i32) {
    (0, 0, 0, 0)
}

/// The visible spans of a window whose outer position is `pos`, and the matching
/// spans of `monitor`'s work area.
fn spans(
    window: &WebviewWindow,
    monitor: &Monitor,
    pos: (i32, i32),
    size: (u32, u32),
) -> [(Span, Span); 2] {
    let (l, t, r, b) = insets(window);
    // `size` is the inner size; the outer rect adds the frame around it.
    let (fw, fh) = match (window.outer_size(), window.inner_size()) {
        (Ok(o), Ok(i)) => (
            o.width as i32 - i.width as i32,
            o.height as i32 - i.height as i32,
        ),
        _ => (0, 0),
    };
    let area = monitor.work_area();
    [
        (
            Span {
                start: pos.0 + l,
                len: size.0 as i32 + fw - l - r,
            },
            Span {
                start: area.position.x,
                len: area.size.width as i32,
            },
        ),
        (
            Span {
                start: pos.1 + t,
                len: size.1 as i32 + fh - t - b,
            },
            Span {
                start: area.position.y,
                len: area.size.height as i32,
            },
        ),
    ]
}

/// The outer position that puts the window on `anchor` within `monitor`.
fn anchored(
    window: &WebviewWindow,
    monitor: &Monitor,
    pos: (i32, i32),
    size: (u32, u32),
    anchor: Anchor,
) -> PhysicalPosition<i32> {
    let [(wx, ax), (wy, ay)] = spans(window, monitor, pos, size);
    let (l, t, _, _) = insets(window);
    // A free axis keeps its spot, pulled inside the area.
    PhysicalPosition::new(
        snap::place(anchor.x, wx, ax) - l,
        snap::place(anchor.y, wy, ay) - t,
    )
}

/// Act on a move or resize that has settled. After a drag, remember the edges it was
/// dropped on; after anything else, return to the remembered ones. Either way, bring the
/// whole window inside the work area.
fn settle(window: &WebviewWindow, dragged: bool) {
    if window.is_minimized().unwrap_or(false)
        || window.is_maximized().unwrap_or(false)
        || !window.is_visible().unwrap_or(false)
    {
        return;
    }
    let (Some(path), Ok(pos), Ok(size), Ok(Some(monitor))) = (
        state_file(window.app_handle()),
        window.outer_position(),
        window.inner_size(),
        window.current_monitor(),
    ) else {
        return;
    };
    if size.width < MIN_DIM || size.height < MIN_DIM {
        return;
    }
    let mut s = load(&path).unwrap_or_default();
    let (at, size) = ((pos.x, pos.y), (size.width, size.height));
    let anchor = if dragged {
        let reach = (snap::SNAP_PX * monitor.scale_factor()).round() as i32;
        let [(wx, ax), (wy, ay)] = spans(window, &monitor, at, size);
        Anchor {
            x: snap::dropped_on(wx, ax, reach),
            y: snap::dropped_on(wy, ay, reach),
        }
    } else {
        s.anchor
    };
    if dragged && anchor != s.anchor {
        log(
            window,
            format!("anchor {:?} -> {anchor:?} after a drag", s.anchor),
        );
        s.anchor = anchor;
        write(&path, &s);
    }
    let [(wx, ax), (wy, ay)] = spans(window, &monitor, at, size);
    // Larger than the work area: shrink first; the resize settles again to place it.
    let (over_w, over_h) = ((wx.len - ax.len).max(0), (wy.len - ay.len).max(0));
    if over_w > 0 || over_h > 0 {
        let fit = (size.0 - over_w as u32, size.1 - over_h as u32);
        log(
            window,
            format!("shrink {size:?} -> {fit:?} to fit the work area"),
        );
        let _ = window.set_size(PhysicalSize::new(fit.0, fit.1));
        return;
    }
    let target = anchored(window, &monitor, at, size, anchor);
    let (x, y) = (target.x, target.y);
    if (x, y) != at {
        log(
            window,
            format!("snap {},{} -> {x},{y} (dragged={dragged})", pos.x, pos.y),
        );
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
}

/// Make the edges sticky while the window is being dragged, not only on release.
#[cfg(windows)]
pub fn install_drag_snap(window: &WebviewWindow) {
    use windows::Win32::UI::Shell::SetWindowSubclass;
    if let Ok(hwnd) = window.hwnd() {
        // Must run on the window's thread, which `setup` does.
        let ok = unsafe { SetWindowSubclass(hwnd, Some(drag_proc), 1, 0) }.as_bool();
        log(window, format!("drag snapping installed={ok}"));
    }
}

#[cfg(not(windows))]
pub fn install_drag_snap(_: &WebviewWindow) {}

/// Rewrites the rect Windows proposes during its move loop (`WM_MOVING`).
#[cfg(windows)]
unsafe extern "system" fn drag_proc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
    _id: usize,
    _data: usize,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::Foundation::{LRESULT, POINT, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::Shell::DefSubclassProc;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetWindowRect, IsZoomed, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_MOVING,
    };
    // Where the cursor grabbed the window. The position is derived from the cursor each
    // time, so a snapped window still follows it and pulls free.
    static GRAB: Mutex<Option<(i32, i32)>> = Mutex::new(None);
    // The outer rect as the loop began, to tell a real drag or resize from a mere click.
    static START: Mutex<Option<RECT>> = Mutex::new(None);

    if msg == WM_ENTERSIZEMOVE {
        let (mut cursor, mut rect) = (POINT::default(), RECT::default());
        // A maximized window changes size as the drag starts, so its offset is no use.
        let grab = (!IsZoomed(hwnd).as_bool()
            && GetCursorPos(&mut cursor).is_ok()
            && GetWindowRect(hwnd, &mut rect).is_ok())
        .then(|| (cursor.x - rect.left, cursor.y - rect.top));
        *GRAB.lock().unwrap_or_else(|e| e.into_inner()) = grab;
        let mut start = RECT::default();
        *START.lock().unwrap_or_else(|e| e.into_inner()) =
            GetWindowRect(hwnd, &mut start).is_ok().then_some(start);
    } else if msg == WM_EXITSIZEMOVE {
        let start = START.lock().unwrap_or_else(|e| e.into_inner()).take();
        let mut end = RECT::default();
        if GetWindowRect(hwnd, &mut end).is_ok() && start.is_some_and(|s| s != end) {
            DRAGGED.store(true, Ordering::SeqCst);
        }
    } else if msg == WM_MOVING {
        // For WM_MOVING, lparam points at the proposed outer rect, which we may change.
        let rect = &mut *(lparam.0 as *mut RECT);
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        let mut cursor = POINT::default();
        let grab = *GRAB.lock().unwrap_or_else(|e| e.into_inner());
        let (x, y) = match grab {
            Some((dx, dy)) if input_held() && GetCursorPos(&mut cursor).is_ok() => {
                (cursor.x - dx, cursor.y - dy)
            }
            _ => (rect.left, rect.top),
        };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let centre = POINT {
            x: x + w / 2,
            y: y + h / 2,
        };
        let monitor = MonitorFromPoint(centre, MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            let area = info.rcWork;
            let (l, t, r, b) = frame_insets(hwnd);
            let reach = (snap::SNAP_PX * f64::from(GetDpiForWindow(hwnd)) / 96.0).round() as i32;
            let sx = snap::magnet(
                Span {
                    start: x + l,
                    len: w - l - r,
                },
                Span {
                    start: area.left,
                    len: area.right - area.left,
                },
                reach,
            ) - l;
            let sy = snap::magnet(
                Span {
                    start: y + t,
                    len: h - t - b,
                },
                Span {
                    start: area.top,
                    len: area.bottom - area.top,
                },
                reach,
            ) - t;
            *rect = RECT {
                left: sx,
                top: sy,
                right: sx + w,
                bottom: sy + h,
            };
            return LRESULT(1);
        }
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

#[cfg(windows)]
fn key_down(key: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    unsafe { GetAsyncKeyState(i32::from(key.0)) < 0 }
}

/// A mouse button or the Windows key is held, so the window may still be on its way.
#[cfg(windows)]
fn input_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LBUTTON, VK_LWIN, VK_RBUTTON, VK_RWIN};
    // Both buttons, since a left-handed setup swaps which one drags.
    [VK_LBUTTON, VK_RBUTTON, VK_LWIN, VK_RWIN]
        .into_iter()
        .any(key_down)
}

/// Win+arrows places the window without a move loop. The arrow matters: Win+D and the
/// like also hold the Windows key while the window comes and goes.
#[cfg(windows)]
fn arrow_snapping() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        VK_DOWN, VK_LEFT, VK_LWIN, VK_RIGHT, VK_RWIN, VK_UP,
    };
    [VK_LWIN, VK_RWIN].into_iter().any(key_down)
        && [VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN]
            .into_iter()
            .any(key_down)
}

/// Set once the user has placed the window, until `settle` records where.
static DRAGGED: AtomicBool = AtomicBool::new(false);

/// Watch main-window move and resize events and settle once they stop and the mouse
/// and Windows key are released.
pub fn watch(window: &WebviewWindow, moved: bool) {
    static EVENTS: AtomicU64 = AtomicU64::new(0);
    static WAITING: AtomicBool = AtomicBool::new(false);
    // Elsewhere there is no button state to read, so any move counts as a drag.
    #[cfg(windows)]
    let (dragging, held) = {
        let _ = moved;
        (arrow_snapping(), input_held as fn() -> bool)
    };
    #[cfg(not(windows))]
    let (dragging, held) = (moved, (|| false) as fn() -> bool);
    if dragging {
        DRAGGED.store(true, Ordering::SeqCst);
    }
    EVENTS.fetch_add(1, Ordering::SeqCst);
    if WAITING.swap(true, Ordering::SeqCst) {
        return;
    }
    let window = window.clone();
    std::thread::spawn(move || {
        loop {
            let before = EVENTS.load(Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(150));
            if EVENTS.load(Ordering::SeqCst) == before && !held() {
                break;
            }
        }
        WAITING.store(false, Ordering::SeqCst);
        let dragged = DRAGGED.swap(false, Ordering::SeqCst);
        let w = window.clone();
        let _ = window.run_on_main_thread(move || settle(&w, dragged));
    });
}

fn write(path: &Path, s: &WinState) {
    if let Ok(json) = serde_json::to_string_pretty(s) {
        let _ = crate::persistence::atomic_write(path, json.as_bytes());
    }
}

/// Persist the main window's geometry. Callers already gate this behind the
/// not-minimized / above-floor guard, so `save` trusts the current geometry as sane.
/// When the window is maximized we keep the previously-saved *normal* bounds and only
/// flip the flag, so a later unmaximize restores a reasonable size.
pub fn save(window: &WebviewWindow) {
    let Some(path) = state_file(window.app_handle()) else {
        return;
    };
    let maximized = window.is_maximized().unwrap_or(false);
    let mut s = load(&path).unwrap_or_default();
    if maximized {
        s.maximized = true;
    } else {
        if let (Ok(sz), Ok(pos)) = (window.inner_size(), window.outer_position()) {
            let now = WinState {
                width: sz.width,
                height: sz.height,
                x: pos.x,
                y: pos.y,
                ..s.clone()
            };
            // A collapsed window is parked off every monitor; recording that spot
            // would lose the user's position.
            if on_screen(window, &now) {
                s = now;
            } else {
                log(
                    window,
                    format!("not saving off-screen position {},{}", now.x, now.y),
                );
            }
        }
        s.maximized = false;
    }
    write(&path, &s);
}
