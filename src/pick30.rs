//! Orbit 0.29 — the native eyedropper of the creator tools. The web page used
//! the browser's EyeDropper API; without the shell WebView Orbit covers the
//! screens with an almost invisible window, and a click there reads the one
//! pixel under the mouse. Escape or a right click cancels. Nothing else of the
//! screen is read or kept.

use crate::Event;
use serde_json::json;
use std::cell::RefCell;
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::{Dwm::DwmFlush, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};
use winit::event_loop::EventLoopProxy;

thread_local! {
    static PICK: RefCell<Option<(HWND, EventLoopProxy<Event>)>> = const { RefCell::new(None) };
}

/// "#rrggbb" of a GDI color (0x00bbggrr).
pub fn hex(c: COLORREF) -> String {
    let v = c.0;
    format!("#{:02x}{:02x}{:02x}", v & 0xff, (v >> 8) & 0xff, (v >> 16) & 0xff)
}

pub fn active() -> bool {
    PICK.with(|p| p.borrow().is_some())
}

/// Starts picking; a second call while picking does nothing.
pub fn start(owner: HWND, proxy: EventLoopProxy<Event>) {
    if active() {
        return;
    }
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: module.into(),
            hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
            lpszClassName: w!("OrbitPick30"),
            ..Default::default()
        };
        RegisterClassW(&class);
        let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        let (cx, cy) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TOOLWINDOW,
            w!("OrbitPick30"),
            w!("Orbit"),
            WS_POPUP,
            x,
            y,
            cx,
            cy,
            Some(owner),
            None,
            Some(module.into()),
            None,
        ) else {
            return;
        };
        // nearly transparent, but it still takes the clicks
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 1, LWA_ALPHA);
        PICK.with(|p| *p.borrow_mut() = Some((hwnd, proxy)));
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = crate::foreground30(hwnd);
        let _ = SetFocus(Some(hwnd));
    }
}

fn finish(color: Option<String>) {
    let Some((hwnd, proxy)) = PICK.with(|p| p.borrow_mut().take()) else { return };
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
    if let Some(c) = color {
        let _ = proxy.send_event(Event::ShortcutValue("devkit-color".into(), json!(c)));
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_LBUTTONDOWN => {
                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                // the overlay goes first, so the pixel is the one the user sees
                let _ = ShowWindow(hwnd, SW_HIDE);
                let _ = DwmFlush();
                let dc = GetDC(None);
                let c = GetPixel(dc, pt.x, pt.y);
                ReleaseDC(None, dc);
                finish((c.0 != CLR_INVALID).then(|| hex(c)));
                LRESULT(0)
            }
            WM_RBUTTONDOWN => {
                finish(None);
                LRESULT(0)
            }
            WM_KEYDOWN if VIRTUAL_KEY(wparam.0 as u16) == VK_ESCAPE => {
                finish(None);
                LRESULT(0)
            }
            WM_ACTIVATE if (wparam.0 & 0xffff) as u32 == WA_INACTIVE => {
                // another window took over (Alt+Tab): stop picking
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                LRESULT(0)
            }
            WM_CLOSE => {
                finish(None);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gdi_colors_become_css_hex() {
        assert_eq!(hex(COLORREF(0x00_33_22_11)), "#112233");
        assert_eq!(hex(COLORREF(0x00_ff_ff_ff)), "#ffffff");
    }
}
