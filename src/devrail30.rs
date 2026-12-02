//! Orbit 0.29 — the header of the docked developer tools, drawn natively: its
//! name, the inspected page, "pick an element", reload and close, plus the
//! left edge that changes the width. The shell drew it as `#devtools-rail`;
//! the tools themselves stay in their own window below the header.

use crate::Event;
use crate::frame30::{build_path, icon_source, rgb};
use crate::menu30::tr;
use crate::search30::{colors, text_format};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::HashMap};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::*,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::WM_MOUSELEAVE, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};
use windows_numerics::Matrix3x2;
use winit::event_loop::EventLoopProxy;

const CLASS: windows::core::PCWSTR = w!("OrbitDevRail30");
/// Header height and the draggable edge, in logical pixels (as on the web).
pub const HEADER: f32 = 38.0;
pub const GRIP: f32 = 6.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RailState {
    pub target: String,
    pub dark: bool,
    pub lang: String,
    pub scale: f32,
    pub accent: (u8, u8, u8),
    /// The tools' width in logical pixels.
    pub width: f64,
}

pub fn state_from(s: &Value, scale: f32, accent: (u8, u8, u8), width: f64) -> RailState {
    let lang = s["preferences"]["uiLanguage"].as_str().unwrap_or("en").to_string();
    let dock = &s["tools"]["inspector"];
    let tab_id = if dock["tabId"].is_null() { s["activeId"].clone() } else { dock["tabId"].clone() };
    let title = s["tabs"].as_array().and_then(|a| a.iter().find(|t| t["id"] == tab_id)).and_then(|t| t["title"].as_str()).unwrap_or("").to_string();
    RailState {
        target: if dock["pending"] == true { tr(&lang, "Otwieranie…") } else { title },
        dark: s["dark"] == true || s["incognito"] == true,
        lang,
        scale,
        accent,
        width,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Pick,
    Reload,
    Close,
    Grip,
}

#[derive(Clone, Copy, Debug)]
struct R {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl R {
    fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

struct Rail {
    hwnd: HWND,
    proxy: EventLoopProxy<Event>,
    factory: ID2D1Factory,
    title_font: Option<IDWriteTextFormat>,
    small_font: Option<IDWriteTextFormat>,
    rt: Option<ID2D1HwndRenderTarget>,
    icons: HashMap<&'static str, Option<ID2D1PathGeometry>>,
    state: RailState,
    hits: Vec<(R, Hit)>,
    hover: Option<Hit>,
    tracking: bool,
    drag: Option<(i32, f64)>,
}

thread_local! {
    static RAIL: RefCell<Option<Rail>> = const { RefCell::new(None) };
}

fn with<T: Default>(f: impl FnOnce(&mut Rail) -> T) -> T {
    RAIL.with(|r| r.try_borrow_mut().ok().and_then(|mut r| r.as_mut().map(f)).unwrap_or_default())
}

pub fn active() -> bool {
    RAIL.with(|r| r.borrow().is_some())
}

pub fn create(parent: HWND, proxy: EventLoopProxy<Event>) -> bool {
    if active() {
        return true;
    }
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return false };
        let class = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(wndproc), hInstance: module.into(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&class);
        let Ok(hwnd) = CreateWindowExW(WINDOW_EX_STYLE::default(), CLASS, w!("Orbit"), WS_CHILD | WS_CLIPSIBLINGS, 0, 0, 10, 10, Some(parent), None, Some(module.into()), None) else {
            return false;
        };
        let (Ok(factory), Ok(dwrite)) = (D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None), DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED)) else {
            let _ = DestroyWindow(hwnd);
            return false;
        };
        let rail = Rail {
            hwnd,
            proxy,
            title_font: text_format(&dwrite, 12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING),
            small_font: text_format(&dwrite, 12.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING),
            factory,
            rt: None,
            icons: HashMap::new(),
            state: RailState { scale: 1.0, ..Default::default() },
            hits: Vec::new(),
            hover: None,
            tracking: false,
            drag: None,
        };
        RAIL.with(|r| *r.borrow_mut() = Some(rail));
        true
    }
}

pub fn destroy() {
    if let Some(r) = RAIL.with(|r| r.borrow_mut().take()) {
        unsafe {
            let _ = DestroyWindow(r.hwnd);
        }
    }
}

/// Places the header over the tools' column (device pixels); the window only
/// keeps its header and its left edge, so the tools below stay visible.
pub fn set_bounds(x: i32, y: i32, w: i32, h: i32) {
    let Some((hwnd, scale)) = RAIL.with(|r| r.borrow().as_ref().map(|r| (r.hwnd, r.state.scale))) else { return };
    unsafe {
        if w <= 0 || h <= 0 {
            let _ = ShowWindow(hwnd, SW_HIDE);
            return;
        }
        let header = (HEADER * scale.max(0.5)).round() as i32;
        let grip = (GRIP * scale.max(0.5)).round() as i32;
        let region = CreateRectRgn(0, 0, w, header);
        let edge = CreateRectRgn(0, 0, grip, h);
        if !region.is_invalid() && !edge.is_invalid() {
            CombineRgn(Some(region), Some(region), Some(edge), RGN_OR);
            if SetWindowRgn(hwnd, Some(region), true) == 0 {
                let _ = DeleteObject(region.into());
            }
        }
        if !edge.is_invalid() {
            let _ = DeleteObject(edge.into());
        }
        let _ = SetWindowPos(hwnd, Some(HWND_TOP), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    with(|r| {
        if let Some(rt) = &r.rt {
            if unsafe { rt.Resize(&D2D_SIZE_U { width: w as u32, height: h as u32 }) }.is_err() {
                r.rt = None;
            }
        }
        r.layout();
        r.invalidate();
    });
}

pub fn update(state: RailState) {
    with(|r| {
        if r.state != state {
            r.state = state;
            r.layout();
            r.invalidate();
        }
    });
}

/// For end-to-end tests: the header's window and buttons (device pixels).
pub fn test_hits() -> Value {
    with(|r| {
        let k = r.state.scale.max(0.5);
        let visible = unsafe { IsWindowVisible(r.hwnd).as_bool() };
        let items: Vec<Value> = r.hits.iter().map(|(b, h)| json!({"label": format!("{h:?}").to_lowercase(), "at": [(b.x + b.w / 2.0) * k, (b.y + b.h / 2.0) * k]})).collect();
        json!({"hwnd": r.hwnd.0 as usize, "visible": visible, "target": r.state.target, "items": items})
    })
}

impl Rail {
    fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn size(&self) -> (f32, f32) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        let k = self.state.scale.max(0.5);
        ((rc.right - rc.left) as f32 / k, (rc.bottom - rc.top) as f32 / k)
    }

    fn layout(&mut self) {
        let (w, h) = self.size();
        let mut x = w - 8.0 - 28.0;
        let mut hits = Vec::new();
        for hit in [Hit::Close, Hit::Reload, Hit::Pick] {
            hits.push((R { x, y: 5.0, w: 28.0, h: 28.0 }, hit));
            x -= 30.0;
        }
        hits.push((R { x: 0.0, y: 0.0, w: GRIP, h }, Hit::Grip));
        self.hits = hits;
    }

    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits.iter().find(|(r, _)| r.has(x, y)).map(|(_, h)| *h)
    }

    fn icon(&mut self, name: &'static str) -> Option<ID2D1PathGeometry> {
        if !self.icons.contains_key(name) {
            let src = match name {
                "reload" | "close" | "code" => Some(icon_source(name)),
                _ => crate::menu30::symbol(name),
            };
            let geo = src.and_then(|s| build_path(&self.factory, s));
            self.icons.insert(name, geo);
        }
        self.icons.get(name).cloned().flatten()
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
        let (w, h) = self.size();
        let [bg, _field, hover, _sel, text, muted, line] = colors(self.state.dark);
        let (ar, ag, ab) = self.state.accent;
        let lang = self.state.lang.clone();
        let mut glyphs: Vec<(&'static str, f32, f32, bool)> = Vec::new();
        unsafe {
            let dpi = 96.0 * self.state.scale.max(0.5);
            rt.SetDpi(dpi, dpi);
            rt.BeginDraw();
            rt.Clear(Some(&bg));
            let brush = |c: D2D1_COLOR_F| rt.CreateSolidColorBrush(&c, None).ok();
            let (Some(hover_b), Some(text_b), Some(muted_b), Some(line_b), Some(accent_b)) = (brush(hover), brush(text), brush(muted), brush(line), brush(rgb(ar, ag, ab))) else {
                let _ = rt.EndDraw(None, None);
                return;
            };
            let dragging = self.drag.is_some() || self.hover == Some(Hit::Grip);
            rt.FillRectangle(&D2D_RECT_F { left: 2.0, top: 0.0, right: 4.0, bottom: h }, if dragging { &accent_b } else { &line_b });
            rt.FillRectangle(&D2D_RECT_F { left: GRIP, top: HEADER - 1.0, right: w, bottom: HEADER }, &line_b);
            glyphs.push(("code", GRIP + 10.0, 11.0, true));
            let name = tr(&lang, "Narzędzia deweloperskie");
            let first = self.hits.iter().filter(|(_, k)| *k != Hit::Grip).map(|(r, _)| r.x).fold(w, f32::min);
            let draw = |s: &str, f: &Option<IDWriteTextFormat>, r: D2D_RECT_F, b: &ID2D1SolidColorBrush| {
                if let Some(f) = f {
                    let wide: Vec<u16> = s.encode_utf16().collect();
                    if !wide.is_empty() {
                        rt.DrawText(&wide, f, &r, b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                    }
                }
            };
            let name_w = (name.chars().count() as f32 * 7.0).min((first - GRIP - 40.0) * 0.6);
            draw(&name, &self.title_font, D2D_RECT_F { left: GRIP + 34.0, top: 0.0, right: GRIP + 34.0 + name_w, bottom: HEADER }, &text_b);
            draw(&self.state.target, &self.small_font, D2D_RECT_F { left: GRIP + 42.0 + name_w, top: 0.0, right: first - 6.0, bottom: HEADER }, &muted_b);
            for (r, k) in self.hits.clone() {
                let icon = match k {
                    Hit::Pick => "pipette",
                    Hit::Reload => "reload",
                    Hit::Close => "close",
                    Hit::Grip => continue,
                };
                if self.hover == Some(k) {
                    rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h }, radiusX: 6.0, radiusY: 6.0 }, &hover_b);
                }
                glyphs.push((icon, r.x + 6.0, r.y + 6.0, false));
            }
            for (name, x, y, strong) in glyphs {
                if let Some(g) = self.icon(name) {
                    let k = 16.0 / 24.0;
                    rt.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: x, M32: y });
                    rt.DrawGeometry(&g, if strong { &accent_b } else { &muted_b }, 1.7 / k, None);
                    rt.SetTransform(&Matrix3x2::identity());
                }
            }
            if rt.EndDraw(None, None).is_err() {
                self.rt = None;
            }
        }
    }

    fn send(&self, action: &str, value: Value) {
        let _ = self.proxy.send_event(Event::ShortcutValue(action.into(), value));
    }
}

fn logical(lparam: LPARAM, scale: f32) -> (f32, f32) {
    let x = (lparam.0 & 0xffff) as i16 as f32;
    let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32;
    let k = scale.max(0.5);
    (x / k, y / k)
}

/// The width the tools get when the edge has moved from `start_x` to `x` (screen px).
pub fn dragged_width(start_width: f64, start_x: i32, x: i32, scale: f32) -> f64 {
    start_width + (start_x - x) as f64 / scale.max(0.5) as f64
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                with(|r| r.paint());
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_SETCURSOR if (lparam.0 & 0xffff) as u32 == HTCLIENT => {
                let grip = with(|r| r.hover == Some(Hit::Grip) || r.drag.is_some());
                SetCursor(LoadCursorW(None, if grip { IDC_SIZEWE } else { IDC_ARROW }).ok());
                LRESULT(1)
            }
            WM_MOUSEMOVE => {
                with(|r| {
                    if !r.tracking {
                        let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut tme);
                        r.tracking = true;
                    }
                    if let Some((sx, sw)) = r.drag {
                        let mut pt = POINT::default();
                        let _ = GetCursorPos(&mut pt);
                        r.send("devtools-width", json!(dragged_width(sw, sx, pt.x, r.state.scale)));
                        return;
                    }
                    let (x, y) = logical(lparam, r.state.scale);
                    let hit = r.hit(x, y);
                    if hit != r.hover {
                        r.hover = hit;
                        r.invalidate();
                    }
                });
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                with(|r| {
                    r.tracking = false;
                    if r.drag.is_none() && r.hover.take().is_some() {
                        r.invalidate();
                    }
                });
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                with(|r| {
                    let (x, y) = logical(lparam, r.state.scale);
                    if r.hit(x, y) == Some(Hit::Grip) {
                        let mut pt = POINT::default();
                        let _ = GetCursorPos(&mut pt);
                        r.drag = Some((pt.x, r.state.width));
                        SetCapture(hwnd);
                    }
                });
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let release = with(|r| {
                    if r.drag.take().is_some() {
                        r.invalidate();
                        return true;
                    }
                    let (x, y) = logical(lparam, r.state.scale);
                    match r.hit(x, y) {
                        Some(Hit::Pick) => r.send("inspect-element", Value::Null),
                        Some(Hit::Reload) => r.send("reload", Value::Null),
                        Some(Hit::Close) => r.send("devtools-close", Value::Null),
                        _ => {}
                    }
                    false
                });
                if release {
                    let _ = ReleaseCapture();
                }
                LRESULT(0)
            }
            WM_LBUTTONDBLCLK => {
                with(|r| {
                    let (x, y) = logical(lparam, r.state.scale);
                    if r.hit(x, y) == Some(Hit::Grip) {
                        r.send("devtools-width", json!(450));
                    }
                });
                LRESULT(0)
            }
            WM_CAPTURECHANGED => {
                with(|r| {
                    if r.drag.take().is_some() {
                        r.invalidate();
                    }
                });
                LRESULT(0)
            }
            WM_SIZE => {
                with(|r| {
                    if let Some(rt) = &r.rt {
                        let w = (lparam.0 & 0xffff) as u32;
                        let h = ((lparam.0 >> 16) & 0xffff) as u32;
                        if rt.Resize(&D2D_SIZE_U { width: w.max(1), height: h.max(1) }).is_err() {
                            r.rt = None;
                        }
                    }
                    r.layout();
                });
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
    fn header_names_the_inspected_tab() {
        let s = json!({"activeId": 2, "preferences": {"uiLanguage": "pl"}, "tabs": [{"id": 2, "title": "Przepisy"}], "tools": {"inspector": {"open": true, "tabId": 2, "pending": false}}});
        assert_eq!(state_from(&s, 1.0, (1, 2, 3), 450.0).target, "Przepisy");
        let pending = json!({"activeId": 2, "preferences": {"uiLanguage": "pl"}, "tabs": [], "tools": {"inspector": {"pending": true}}});
        assert_eq!(state_from(&pending, 1.0, (1, 2, 3), 450.0).target, "Otwieranie…");
        assert_eq!(dragged_width(450.0, 1000, 900, 1.0), 550.0);
        assert_eq!(dragged_width(450.0, 1000, 1100, 2.0), 400.0);
    }
}
