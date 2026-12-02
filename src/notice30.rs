//! Orbit 0.29 — short notices ("Skopiowano link", "Zapisano zrzut") drawn
//! natively. The web shell showed them as `#toast` at the bottom of the
//! window; this small window takes neither clicks nor focus and hides itself
//! after 3.5 s, so notices no longer need the shell WebView.

use crate::frame30::rgb;
use std::cell::RefCell;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dwm::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::*,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

const CLASS: windows::core::PCWSTR = w!("OrbitNotice30");
const HIDE_TIMER: usize = 30;
pub const SHOWN_MS: u32 = 3500;

struct Notice {
    hwnd: HWND,
    owner: HWND,
    factory: ID2D1Factory,
    dwrite: IDWriteFactory,
    font: Option<IDWriteTextFormat>,
    rt: Option<ID2D1HwndRenderTarget>,
    text: String,
    scale: f32,
    dark: bool,
    accent: (u8, u8, u8),
    /// Logical size of the text box.
    size: (f32, f32),
}

thread_local! {
    static NOTICE: RefCell<Option<Notice>> = const { RefCell::new(None) };
}

/// The notice window, for the tests.
pub fn hwnd() -> Option<isize> {
    NOTICE.with(|n| n.borrow().as_ref().map(|n| n.hwnd.0 as isize))
}

/// Shows `text` at the bottom centre of `owner`'s client area for 3.5 s;
/// a new notice replaces the one shown.
pub fn show(owner: HWND, text: &str, scale: f32, dark: bool, accent: (u8, u8, u8)) {
    if text.trim().is_empty() {
        return;
    }
    let same_owner = NOTICE.with(|n| n.borrow().as_ref().map(|n| n.owner == owner));
    if same_owner == Some(false) {
        hide_now(true);
    }
    if NOTICE.with(|n| n.borrow().is_none()) && !create(owner) {
        return;
    }
    NOTICE.with(|n| {
        let Ok(mut n) = n.try_borrow_mut() else { return };
        let Some(n) = n.as_mut() else { return };
        n.text = text.to_string();
        n.scale = scale.max(0.5);
        n.dark = dark;
        n.accent = accent;
        n.size = n.measure();
        n.place();
        unsafe {
            let _ = ShowWindow(n.hwnd, SW_SHOWNOACTIVATE);
            let _ = InvalidateRect(Some(n.hwnd), None, false);
            SetTimer(Some(n.hwnd), HIDE_TIMER, SHOWN_MS, None);
        }
    });
}

/// Hides the notice; `destroy` also drops its window.
pub fn hide_now(destroy: bool) {
    let hwnd = NOTICE.with(|n| n.borrow().as_ref().map(|n| n.hwnd));
    let Some(hwnd) = hwnd else { return };
    unsafe {
        let _ = KillTimer(Some(hwnd), HIDE_TIMER);
        let _ = ShowWindow(hwnd, SW_HIDE);
        if destroy {
            NOTICE.with(|n| *n.borrow_mut() = None);
            let _ = DestroyWindow(hwnd);
        }
    }
}

fn create(owner: HWND) -> bool {
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return false };
        let class = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: module.into(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&class);
        let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
        let Ok(hwnd) = CreateWindowExW(ex, CLASS, w!("Orbit"), WS_POPUP, 0, 0, 10, 10, Some(owner), None, Some(module.into()), None) else {
            return false;
        };
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as _, std::mem::size_of_val(&corner) as u32);
        let (Ok(factory), Ok(dwrite)) = (D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None), DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED)) else {
            let _ = DestroyWindow(hwnd);
            return false;
        };
        let font = dwrite.CreateTextFormat(w!("Segoe UI"), None, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 13.0, w!("")).ok().inspect(|f| {
            let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        });
        NOTICE.with(|n| {
            *n.borrow_mut() = Some(Notice { hwnd, owner, factory, dwrite, font, rt: None, text: String::new(), scale: 1.0, dark: false, accent: (0x4f, 0x7c, 0xf7), size: (0.0, 0.0) });
        });
        true
    }
}

/// Padding around the text, as on the web (12 × 20 px).
const PAD: (f32, f32) = (20.0, 12.0);
const MAX_W: f32 = 520.0;

impl Notice {
    fn measure(&self) -> (f32, f32) {
        let Some(font) = &self.font else { return (200.0, 20.0) };
        let wide: Vec<u16> = self.text.encode_utf16().collect();
        let Ok(layout) = (unsafe { self.dwrite.CreateTextLayout(&wide, font, MAX_W - 2.0 * PAD.0, 400.0) }) else { return (200.0, 20.0) };
        let mut m = DWRITE_TEXT_METRICS::default();
        let _ = unsafe { layout.GetMetrics(&mut m) };
        (m.widthIncludingTrailingWhitespace.ceil() + 2.0, m.height.ceil())
    }

    fn place(&mut self) {
        let mut rc = RECT::default();
        let mut origin = POINT::default();
        unsafe {
            let _ = GetClientRect(self.owner, &mut rc);
            let _ = ClientToScreen(self.owner, &mut origin);
        }
        let s = self.scale;
        let w = ((self.size.0 + 2.0 * PAD.0) * s).round() as i32;
        let h = ((self.size.1 + 2.0 * PAD.1) * s).round() as i32;
        let x = origin.x + ((rc.right - rc.left) - w) / 2;
        let y = origin.y + (rc.bottom - rc.top) - h - (25.0 * s).round() as i32;
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOP), x, y, w, h, SWP_NOACTIVATE);
        }
        if let Some(rt) = &self.rt {
            if unsafe { rt.Resize(&D2D_SIZE_U { width: w.max(1) as u32, height: h.max(1) as u32 }) }.is_err() {
                self.rt = None;
            }
        }
    }

    fn paint(&mut self) {
        if self.rt.is_none() {
            let mut rc = RECT::default();
            unsafe {
                let _ = GetClientRect(self.hwnd, &mut rc);
                let props = D2D1_RENDER_TARGET_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, ..Default::default() };
                let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd: self.hwnd,
                    pixelSize: D2D_SIZE_U { width: (rc.right - rc.left).max(1) as u32, height: (rc.bottom - rc.top).max(1) as u32 },
                    presentOptions: D2D1_PRESENT_OPTIONS_NONE,
                };
                self.rt = self.factory.CreateHwndRenderTarget(&props, &hwnd_props).ok();
            }
        }
        let Some(rt) = self.rt.clone() else { return };
        let dpi = 96.0 * self.scale;
        let (w, h) = (self.size.0 + 2.0 * PAD.0, self.size.1 + 2.0 * PAD.1);
        let (bg, line) = if self.dark { (rgb(0x24, 0x26, 0x2b), rgb(0x3a, 0x3e, 0x47)) } else { (rgb(0xff, 0xff, 0xff), rgb(0xdd, 0xe1, 0xe8)) };
        let (r, g, b) = self.accent;
        unsafe {
            rt.SetDpi(dpi, dpi);
            rt.BeginDraw();
            rt.Clear(Some(&bg));
            if let (Ok(line_b), Ok(text_b)) = (rt.CreateSolidColorBrush(&line, None), rt.CreateSolidColorBrush(&rgb(r, g, b), None)) {
                let rr = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: 0.5, top: 0.5, right: w - 0.5, bottom: h - 0.5 }, radiusX: 8.0, radiusY: 8.0 };
                rt.DrawRoundedRectangle(&rr, &line_b, 1.0, None);
                if let Some(f) = &self.font {
                    let wide: Vec<u16> = self.text.encode_utf16().collect();
                    let box_ = D2D_RECT_F { left: PAD.0 - 1.0, top: PAD.1, right: w - PAD.0 + 1.0, bottom: h - PAD.1 };
                    rt.DrawText(&wide, f, &box_, &text_b, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                }
            }
            if rt.EndDraw(None, None).is_err() {
                self.rt = None;
            }
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                NOTICE.with(|n| {
                    if let Ok(mut n) = n.try_borrow_mut() {
                        if let Some(n) = n.as_mut().filter(|n| n.hwnd == hwnd) {
                            n.paint();
                        }
                    }
                });
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == HIDE_TIMER => {
                let _ = KillTimer(Some(hwnd), HIDE_TIMER);
                let _ = ShowWindow(hwnd, SW_HIDE);
                LRESULT(0)
            }
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            WM_ERASEBKGND => LRESULT(1),
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
