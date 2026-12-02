//! Orbit 0.29 — the window's own background under the native frame. While the
//! shell WebView rests (hidden), this plain child window paints the thin edge
//! around the page in the toolbar colour and keeps the edges of a restored
//! window draggable for resizing, as the shell's resize edges did.

use crate::Event;
use serde_json::json;
use std::cell::RefCell;
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
    core::w,
};
use winit::event_loop::EventLoopProxy;

const CLASS: windows::core::PCWSTR = w!("OrbitBackdrop30");

struct Backdrop {
    hwnd: HWND,
    proxy: EventLoopProxy<Event>,
    color: COLORREF,
    /// Resize grip width in device pixels; 0 when the window is maximized.
    grip: i32,
}

thread_local! {
    static BACK: RefCell<Option<Backdrop>> = const { RefCell::new(None) };
}

pub fn active() -> bool {
    BACK.with(|b| b.borrow().is_some())
}

pub fn create(parent: HWND, proxy: EventLoopProxy<Event>) -> bool {
    if active() {
        return true;
    }
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return false };
        let class = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: module.into(), lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&class);
        let Ok(hwnd) = CreateWindowExW(WINDOW_EX_STYLE::default(), CLASS, w!("Orbit"), WS_CHILD | WS_CLIPSIBLINGS, 0, 0, 10, 10, Some(parent), None, Some(module.into()), None) else {
            return false;
        };
        BACK.with(|b| *b.borrow_mut() = Some(Backdrop { hwnd, proxy, color: COLORREF(0xffffff), grip: 0 }));
        true
    }
}

pub fn destroy() {
    if let Some(b) = BACK.with(|b| b.borrow_mut().take()) {
        unsafe {
            let _ = DestroyWindow(b.hwnd);
        }
    }
}

/// Covers the parent's client area at the bottom of the z-order.
pub fn place(w: i32, h: i32, rgb: (u8, u8, u8), grip: i32, shown: bool) {
    let Some(hwnd) = BACK.with(|b| {
        let mut b = b.borrow_mut();
        let b = b.as_mut()?;
        let color = COLORREF(rgb.0 as u32 | (rgb.1 as u32) << 8 | (rgb.2 as u32) << 16);
        let changed = b.color != color;
        b.color = color;
        b.grip = grip;
        if changed {
            unsafe {
                let _ = InvalidateRect(Some(b.hwnd), None, true);
            }
        }
        Some(b.hwnd)
    }) else {
        return;
    };
    unsafe {
        let flags = SWP_NOACTIVATE | if shown { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
        let _ = SetWindowPos(hwnd, Some(HWND_BOTTOM), 0, 0, w.max(1), h.max(1), flags);
    }
}

/// Which window edge a point (client pixels) grabs, as the web edges named them.
pub fn edge_at(x: i32, y: i32, w: i32, h: i32, grip: i32) -> Option<&'static str> {
    if grip <= 0 {
        return None;
    }
    let corner = grip * 3;
    let (l, r, t, b) = (x < grip, x >= w - grip, y < grip, y >= h - grip);
    let (lc, rc, tc, bc) = (x < corner, x >= w - corner, y < corner, y >= h - corner);
    Some(match () {
        _ if (t && lc) || (l && tc) => "nw",
        _ if (t && rc) || (r && tc) => "ne",
        _ if (b && lc) || (l && bc) => "sw",
        _ if (b && rc) || (r && bc) => "se",
        _ if t => "n",
        _ if b => "s",
        _ if l => "w",
        _ if r => "e",
        _ => return None,
    })
}

fn edge_here(hwnd: HWND) -> Option<&'static str> {
    let grip = BACK.with(|b| b.borrow().as_ref().map(|b| b.grip)).unwrap_or(0);
    let mut pt = POINT::default();
    let mut rc = RECT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
        let _ = ScreenToClient(hwnd, &mut pt);
        let _ = GetClientRect(hwnd, &mut rc);
    }
    edge_at(pt.x, pt.y, rc.right, rc.bottom, grip)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_ERASEBKGND => {
                let color = BACK.with(|b| b.borrow().as_ref().map(|b| b.color)).unwrap_or(COLORREF(0xffffff));
                let dc = HDC(wparam.0 as _);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let brush = CreateSolidBrush(color);
                FillRect(dc, &rc, brush);
                let _ = DeleteObject(brush.into());
                LRESULT(1)
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_SETCURSOR => {
                let cursor = match edge_here(hwnd) {
                    Some("n" | "s") => IDC_SIZENS,
                    Some("e" | "w") => IDC_SIZEWE,
                    Some("nw" | "se") => IDC_SIZENWSE,
                    Some(_) => IDC_SIZENESW,
                    None => IDC_ARROW,
                };
                SetCursor(LoadCursorW(None, cursor).ok());
                LRESULT(1)
            }
            WM_LBUTTONDOWN => {
                if let Some(edge) = edge_here(hwnd) {
                    let proxy = BACK.with(|b| b.borrow().as_ref().map(|b| b.proxy.clone()));
                    if let Some(p) = proxy {
                        let _ = p.send_event(Event::ShortcutValue("resize-native".into(), json!(edge)));
                    }
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::edge_at;

    #[test]
    fn edges_and_corners_resize_like_the_web_edges() {
        assert_eq!(edge_at(1, 300, 1000, 800, 4), Some("w"));
        assert_eq!(edge_at(998, 300, 1000, 800, 4), Some("e"));
        assert_eq!(edge_at(500, 798, 1000, 800, 4), Some("s"));
        assert_eq!(edge_at(2, 795, 1000, 800, 4), Some("sw"));
        assert_eq!(edge_at(999, 790, 1000, 800, 4), Some("se"));
        assert_eq!(edge_at(500, 400, 1000, 800, 4), None);
        assert_eq!(edge_at(1, 300, 1000, 800, 0), None);
    }
}
