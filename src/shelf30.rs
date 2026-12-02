//! Orbit 0.29 — the native download shelf at the bottom of the page. The web
//! shell drew it as `#download-shelf`; this child window shows the same three
//! latest downloads with their progress, cancels or reveals them, opens the
//! Downloads screen and hides itself, with the engine's download actions.

use crate::Event;
use crate::downloads30::{Row, bytes, rows};
use crate::frame30::{build_path, icon_source, rgb};
use crate::menu30::tr;
use crate::search30::{colors, text_format};
use serde_json::{Value, json};
use std::cell::RefCell;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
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
use winit::event_loop::EventLoopProxy;

const CLASS: windows::core::PCWSTR = w!("OrbitShelf30");

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShelfState {
    pub items: Vec<Row>,
    pub dark: bool,
    pub lang: String,
    pub scale: f32,
    pub accent: (u8, u8, u8),
}

pub fn state_from(s: &Value, scale: f32, accent: (u8, u8, u8)) -> ShelfState {
    ShelfState {
        items: rows(s).into_iter().take(3).collect(),
        dark: s["dark"].as_bool().unwrap_or(false) || s["incognito"].as_bool().unwrap_or(false),
        lang: s["preferences"]["uiLanguage"].as_str().unwrap_or("en").to_string(),
        scale,
        accent,
    }
}

/// The status line under a file name, as the web shelf wrote it.
pub fn detail(lang: &str, r: &Row) -> String {
    match r.status.as_str() {
        "completed" => format!("{} · {}", tr(lang, "Gotowe"), bytes(lang, r.received)),
        "progressing" if r.size > 0.0 => format!("{} {} {}", bytes(lang, r.received), tr(lang, "z"), bytes(lang, r.size)),
        "progressing" => bytes(lang, r.received),
        "cancelled" => tr(lang, "Anulowano"),
        _ => tr(lang, "Przerwano"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Label,
    Card(usize),
    Action(usize),
    Close,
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
    fn d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h }
    }
}

struct Shelf {
    hwnd: HWND,
    proxy: EventLoopProxy<Event>,
    factory: ID2D1Factory,
    name_font: Option<IDWriteTextFormat>,
    small_font: Option<IDWriteTextFormat>,
    mark_font: Option<IDWriteTextFormat>,
    rt: Option<ID2D1HwndRenderTarget>,
    download_icon: Option<ID2D1PathGeometry>,
    close_icon: Option<ID2D1PathGeometry>,
    state: ShelfState,
    hits: Vec<(R, Hit)>,
    hover: Option<Hit>,
    tracking: bool,
}

thread_local! {
    static SHELF: RefCell<Option<Shelf>> = const { RefCell::new(None) };
}

fn with<T: Default>(f: impl FnOnce(&mut Shelf) -> T) -> T {
    SHELF.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)).unwrap_or_default())
}

pub fn active() -> bool {
    SHELF.with(|s| s.borrow().is_some())
}

pub fn create(parent: HWND, proxy: EventLoopProxy<Event>) -> bool {
    if active() {
        return true;
    }
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return false };
        let class = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: module.into(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&class);
        let Ok(hwnd) = CreateWindowExW(WINDOW_EX_STYLE::default(), CLASS, w!("Orbit"), WS_CHILD | WS_CLIPSIBLINGS, 0, 0, 10, 10, Some(parent), None, Some(module.into()), None) else {
            return false;
        };
        let (Ok(factory), Ok(dwrite)) = (D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None), DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED)) else {
            let _ = DestroyWindow(hwnd);
            return false;
        };
        let shelf = Shelf {
            hwnd,
            proxy,
            name_font: text_format(&dwrite, 12.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING),
            small_font: text_format(&dwrite, 11.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING),
            mark_font: text_format(&dwrite, 15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER),
            download_icon: build_path(&factory, icon_source("download")),
            close_icon: build_path(&factory, "M6 6l12 12M18 6 6 18"),
            factory,
            rt: None,
            state: ShelfState { scale: 1.0, ..Default::default() },
            hits: Vec::new(),
            hover: None,
            tracking: false,
        };
        SHELF.with(|s| *s.borrow_mut() = Some(shelf));
        true
    }
}

pub fn destroy() {
    if let Some(s) = SHELF.with(|s| s.borrow_mut().take()) {
        unsafe {
            let _ = DestroyWindow(s.hwnd);
        }
    }
}

/// Places the shelf (device pixels); a zero height hides it.
pub fn set_bounds(x: i32, y: i32, w: i32, h: i32) {
    let Some(hwnd) = SHELF.with(|s| s.borrow().as_ref().map(|s| s.hwnd)) else { return };
    unsafe {
        if w <= 0 || h <= 0 {
            let _ = ShowWindow(hwnd, SW_HIDE);
            return;
        }
        let _ = SetWindowPos(hwnd, Some(HWND_TOP), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    with(|s| {
        if let Some(rt) = &s.rt {
            if unsafe { rt.Resize(&D2D_SIZE_U { width: w as u32, height: h as u32 }) }.is_err() {
                s.rt = None;
            }
        }
        s.layout();
        unsafe {
            let _ = InvalidateRect(Some(s.hwnd), None, false);
        }
    });
}

pub fn update(state: ShelfState) {
    with(|s| {
        if s.state != state {
            s.state = state;
            s.layout();
            unsafe {
                let _ = InvalidateRect(Some(s.hwnd), None, false);
            }
        }
    });
}

/// For end-to-end tests: the shelf's window and what it shows (device pixels).
pub fn test_hits() -> Value {
    with(|s| {
        let k = s.state.scale.max(0.5);
        let visible = unsafe { IsWindowVisible(s.hwnd).as_bool() };
        let items: Vec<Value> = s
            .hits
            .iter()
            .map(|(r, h)| {
                let label = match h {
                    Hit::Label => "downloads".to_string(),
                    Hit::Close => "close".to_string(),
                    Hit::Card(i) => format!("card:{}", s.state.items[*i].name),
                    Hit::Action(i) => format!("{}:{}", if s.state.items[*i].status == "progressing" { "cancel" } else { "reveal" }, s.state.items[*i].name),
                };
                json!({"label": label, "at": [(r.x + r.w / 2.0) * k, (r.y + r.h / 2.0) * k]})
            })
            .collect();
        json!({"hwnd": s.hwnd.0 as usize, "visible": visible, "items": items})
    })
}

impl Shelf {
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
        let narrow = w < 1050.0;
        let mut hits = Vec::new();
        let label_w = if narrow { 30.0 } else { 86.0 };
        hits.push((R { x: 10.0, y: (h - 34.0) / 2.0, w: label_w, h: 34.0 }, Hit::Label));
        let close = R { x: w - 15.0 - 28.0, y: (h - 28.0) / 2.0, w: 28.0, h: 28.0 };
        let left = 10.0 + label_w + 10.0;
        let room = (close.x - 12.0 - left).max(0.0);
        let shown = self.state.items.len().min(if narrow { 2 } else { 3 });
        if shown > 0 {
            let gap = 10.0;
            let card_w = ((room - gap * (shown as f32 - 1.0)) / shown as f32).clamp(0.0, 300.0);
            for i in 0..shown {
                let r = R { x: left + i as f32 * (card_w + gap), y: (h - 52.0) / 2.0, w: card_w, h: 52.0 };
                hits.push((r, Hit::Card(i)));
                hits.push((R { x: r.x + r.w - 34.0, y: r.y + (r.h - 26.0) / 2.0, w: 26.0, h: 26.0 }, Hit::Action(i)));
            }
        }
        hits.push((close, Hit::Close));
        self.hits = hits;
    }

    /// The topmost hit at a point (actions win over their card).
    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| r.has(x, y)).map(|(_, h)| *h)
    }

    fn target(&mut self) -> Option<ID2D1HwndRenderTarget> {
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
        let rt = self.rt.clone()?;
        let dpi = 96.0 * self.state.scale.max(0.5);
        unsafe {
            rt.SetDpi(dpi, dpi);
        }
        Some(rt)
    }

    fn paint(&mut self) {
        let Some(rt) = self.target() else { return };
        let (w, _) = self.size();
        let [bg, field, hover, _sel, text, muted, line] = colors(self.state.dark);
        let (ar, ag, ab) = self.state.accent;
        let accent = rgb(ar, ag, ab);
        let lang = self.state.lang.clone();
        let narrow = w < 1050.0;
        unsafe {
            rt.BeginDraw();
            rt.Clear(Some(&bg));
            let brush = |c: D2D1_COLOR_F| rt.CreateSolidColorBrush(&c, None).ok();
            let (Some(field_b), Some(hover_b), Some(text_b), Some(muted_b), Some(line_b), Some(accent_b)) = (brush(field), brush(hover), brush(text), brush(muted), brush(line), brush(accent)) else {
                let _ = rt.EndDraw(None, None);
                return;
            };
            rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: 0.0, right: w, bottom: 1.0 }, &line_b);
            let draw = |s: &str, f: &Option<IDWriteTextFormat>, r: D2D_RECT_F, b: &ID2D1SolidColorBrush| {
                if let Some(f) = f {
                    let wide: Vec<u16> = s.encode_utf16().collect();
                    if !wide.is_empty() {
                        rt.DrawText(&wide, f, &r, b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                    }
                }
            };
            let glyph = |g: &Option<ID2D1PathGeometry>, x: f32, y: f32, size: f32, b: &ID2D1SolidColorBrush| {
                if let Some(g) = g {
                    let k = size / 24.0;
                    rt.SetTransform(&windows_numerics::Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: x, M32: y });
                    rt.DrawGeometry(g, b, 1.7 / k, None);
                    rt.SetTransform(&windows_numerics::Matrix3x2::identity());
                }
            };
            for (r, hit) in self.hits.clone() {
                let hovered = self.hover == Some(hit);
                match hit {
                    Hit::Label => {
                        if hovered {
                            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: 7.0, radiusY: 7.0 }, &hover_b);
                        }
                        glyph(&self.download_icon, r.x + 6.0, r.y + r.h / 2.0 - 9.0, 18.0, &muted_b);
                        if !narrow {
                            draw(&tr(&lang, "Pobrane"), &self.small_font, D2D_RECT_F { left: r.x + 30.0, top: r.y, right: r.x + r.w, bottom: r.y + r.h }, &muted_b);
                        }
                    }
                    Hit::Card(i) => {
                        let Some(item) = self.state.items.get(i) else { continue };
                        let rr = D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: 9.0, radiusY: 9.0 };
                        rt.FillRoundedRectangle(&rr, &field_b);
                        rt.DrawRoundedRectangle(&rr, &line_b, 1.0, None);
                        let done = item.status == "completed";
                        let mark = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: r.x + 24.0, Y: r.y + r.h / 2.0 }, radiusX: 13.0, radiusY: 13.0 };
                        rt.FillEllipse(&mark, &hover_b);
                        draw(if done { "✓" } else { "↓" }, &self.mark_font, D2D_RECT_F { left: r.x + 11.0, top: r.y, right: r.x + 37.0, bottom: r.y + r.h }, if done { &accent_b } else { &muted_b });
                        let tx = r.x + 46.0;
                        let tr_ = r.x + r.w - 40.0;
                        draw(&item.name, &self.name_font, D2D_RECT_F { left: tx, top: r.y + 7.0, right: tr_, bottom: r.y + 25.0 }, &text_b);
                        draw(&detail(&lang, item), &self.small_font, D2D_RECT_F { left: tx, top: r.y + 24.0, right: tr_, bottom: r.y + 40.0 }, &muted_b);
                        if item.status == "progressing" {
                            let bar = D2D_RECT_F { left: tx, top: r.y + 42.0, right: tr_, bottom: r.y + 44.0 };
                            rt.FillRectangle(&bar, &line_b);
                            if item.size > 0.0 {
                                let frac = (item.received / item.size).clamp(0.0, 1.0) as f32;
                                rt.FillRectangle(&D2D_RECT_F { right: tx + (tr_ - tx) * frac, ..bar }, &accent_b);
                            }
                        }
                    }
                    Hit::Action(i) => {
                        let Some(item) = self.state.items.get(i) else { continue };
                        if hovered {
                            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: 5.0, radiusY: 5.0 }, &hover_b);
                        }
                        let (mark, b) = if item.status == "progressing" { ("×", &muted_b) } else { ("↗", &muted_b) };
                        draw(mark, &self.mark_font, r.d2d(), if hovered { &text_b } else { b });
                    }
                    Hit::Close => {
                        if hovered {
                            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: 6.0, radiusY: 6.0 }, &hover_b);
                        }
                        glyph(&self.close_icon, r.x + 7.0, r.y + 7.0, 14.0, &muted_b);
                    }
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

    fn click(&self, hit: Hit) {
        match hit {
            Hit::Label => self.send("navigate", json!("orbit://downloads")),
            Hit::Close => self.send("downloads-hide", Value::Null),
            Hit::Action(i) => {
                if let Some(item) = self.state.items.get(i) {
                    let action = if item.status == "progressing" { "download-cancel" } else { "download-reveal" };
                    self.send(action, json!(item.id));
                }
            }
            Hit::Card(_) => {}
        }
    }

    /// Tooltip-free hint of what a hit does, for the window title (screen readers).
    fn title(&self, hit: Option<Hit>) -> String {
        let lang = &self.state.lang;
        match hit {
            Some(Hit::Label) => tr(lang, "Wszystkie pobrane"),
            Some(Hit::Close) => tr(lang, "Ukryj pasek pobierania"),
            Some(Hit::Action(i)) => match self.state.items.get(i) {
                Some(item) if item.status == "progressing" => tr(lang, "Anuluj pobieranie"),
                Some(_) => tr(lang, "Pokaż w folderze"),
                None => String::new(),
            },
            _ => tr(lang, "Pobieranie plików"),
        }
    }
}

fn logical(lparam: LPARAM, scale: f32) -> (f32, f32) {
    let x = (lparam.0 & 0xffff) as i16 as f32;
    let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32;
    let k = scale.max(0.5);
    (x / k, y / k)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                with(|s| s.paint());
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_MOUSEMOVE => {
                with(|s| {
                    if !s.tracking {
                        let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut tme);
                        s.tracking = true;
                    }
                    let (x, y) = logical(lparam, s.state.scale);
                    let hit = s.hit(x, y).filter(|h| !matches!(h, Hit::Card(_)));
                    if hit != s.hover {
                        s.hover = hit;
                        let title: Vec<u16> = s.title(hit).encode_utf16().chain(Some(0)).collect();
                        let _ = SetWindowTextW(hwnd, windows::core::PCWSTR(title.as_ptr()));
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                with(|s| {
                    s.tracking = false;
                    if s.hover.take().is_some() {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                with(|s| {
                    let (x, y) = logical(lparam, s.state.scale);
                    if let Some(hit) = s.hit(x, y) {
                        s.click(hit);
                    }
                });
                LRESULT(0)
            }
            WM_SIZE => {
                with(|s| {
                    if let Some(rt) = &s.rt {
                        let w = (lparam.0 & 0xffff) as u32;
                        let h = ((lparam.0 >> 16) & 0xffff) as u32;
                        if rt.Resize(&D2D_SIZE_U { width: w.max(1), height: h.max(1) }).is_err() {
                            s.rt = None;
                        }
                    }
                    s.layout();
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

    fn row(status: &str, received: f64, size: f64) -> Row {
        Row { id: "1".into(), name: "raport.txt".into(), subtitle: String::new(), status: status.into(), received, size }
    }

    #[test]
    fn shelf_lines_follow_the_web_shelf() {
        assert_eq!(detail("pl", &row("completed", 2048.0, 2048.0)), "Gotowe · 2 KB");
        assert_eq!(detail("pl", &row("progressing", 1024.0, 4096.0)), "1 KB z 4 KB");
        assert_eq!(detail("pl", &row("progressing", 512.0, 0.0)), "512 B");
        assert_eq!(detail("pl", &row("cancelled", 0.0, 0.0)), "Anulowano");
        assert_eq!(detail("pl", &row("interrupted", 0.0, 0.0)), "Przerwano");
        let s = json!({"dark": true, "preferences": {"uiLanguage": "pl"}, "downloads": [
            {"id": "a", "name": "a", "status": "completed"}, {"id": "b", "name": "b", "status": "completed"},
            {"id": "c", "name": "c", "status": "completed"}, {"id": "d", "name": "d", "status": "completed"}]});
        let st = state_from(&s, 1.0, (1, 2, 3));
        assert_eq!(st.items.len(), 3);
        assert!(st.dark);
    }
}
