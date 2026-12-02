//! Orbit 0.29 — the native bookmarks bar under the native frame: links with
//! their favicons, folders that open a drop-down, an overflow » button, a +
//! button and "All bookmarks". It replaces the bar of the shell WebView and
//! sends the same Orbit actions the web bar sent (`bm22-*`).

use crate::Event;
use crate::frame30::{build_path, decode_bitmap, icon_source, rgb};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::HashMap};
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

const CLASS: windows::core::PCWSTR = w!("OrbitBar30");

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub folder: bool,
    pub title: String,
    pub url: String,
    pub path: String,
    pub count: u64,
    pub icon: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BarState {
    pub entries: Vec<Entry>,
    pub can_add: bool,
    pub dark: bool,
    pub lang: String,
    pub scale: f32,
    /// CSS pixels from the window's left edge to the bar (the rail).
    pub left: f32,
    /// CSS pixels from the window's top edge to the bar.
    pub top: f32,
}

pub fn state_from(s: &Value, scale: f32, left: f32, top: f32) -> BarState {
    let icons = &s["favicons"];
    let entries = s["bar22"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| {
            let url = e["url"].as_str().unwrap_or("").to_string();
            let icon = crate::favicons::origin(&url).and_then(|o| icons[o.as_str()].as_str().map(str::to_string));
            Entry {
                folder: e["kind"] == "folder",
                title: e["title"].as_str().unwrap_or("").to_string(),
                path: e["path"].as_str().unwrap_or("").to_string(),
                count: e["count"].as_u64().unwrap_or(0),
                url,
                icon,
            }
        })
        .collect();
    BarState {
        entries,
        can_add: !s["incognito"].as_bool().unwrap_or(false),
        dark: s["dark"].as_bool().unwrap_or(false) || s["incognito"].as_bool().unwrap_or(false),
        lang: s["preferences"]["uiLanguage"].as_str().unwrap_or("en").to_string(),
        scale,
        left,
        top,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Item(usize),
    More,
    Add,
    All,
}

#[derive(Clone, Copy, Debug, Default)]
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

struct Bar {
    hwnd: HWND,
    proxy: EventLoopProxy<Event>,
    factory: ID2D1Factory,
    dwrite: IDWriteFactory,
    font: Option<IDWriteTextFormat>,
    rt: Option<ID2D1HwndRenderTarget>,
    icons: HashMap<&'static str, Option<ID2D1PathGeometry>>,
    bitmaps: HashMap<String, Option<ID2D1Bitmap>>,
    state: BarState,
    hits: Vec<(R, Hit)>,
    overflow: Option<usize>,
    hover: Option<Hit>,
    tracking: bool,
}

thread_local! {
    static BAR: RefCell<Option<Bar>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut Bar) -> T) -> Option<T> {
    BAR.with(|b| b.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

pub fn active() -> bool {
    BAR.with(|b| b.try_borrow().map(|b| b.is_some()).unwrap_or(true))
}

pub fn create(parent: HWND, proxy: EventLoopProxy<Event>) -> bool {
    if active() {
        return true;
    }
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return false };
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: module.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&class);
        let Ok(hwnd) = CreateWindowExW(WINDOW_EX_STYLE::default(), CLASS, w!("Orbit"), WS_CHILD | WS_CLIPSIBLINGS, 0, 0, 10, 10, Some(parent), None, Some(module.into()), None) else {
            return false;
        };
        let (Ok(factory), Ok(dwrite)) = (D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None), DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED)) else {
            let _ = DestroyWindow(hwnd);
            return false;
        };
        let font = dwrite.CreateTextFormat(w!("Segoe UI"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 12.5, w!("")).ok().inspect(|f| {
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            if let Ok(sign) = dwrite.CreateEllipsisTrimmingSign(f) {
                let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
                let _ = f.SetTrimming(&trimming, &sign);
            }
        });
        let bar = Bar {
            hwnd,
            proxy,
            factory,
            dwrite,
            font,
            rt: None,
            icons: HashMap::new(),
            bitmaps: HashMap::new(),
            state: BarState { scale: 1.0, ..Default::default() },
            hits: Vec::new(),
            overflow: None,
            hover: None,
            tracking: false,
        };
        BAR.with(|b| *b.borrow_mut() = Some(bar));
        true
    }
}

pub fn destroy() {
    if let Some(bar) = BAR.with(|b| b.try_borrow_mut().ok().and_then(|mut b| b.take())) {
        unsafe {
            let _ = DestroyWindow(bar.hwnd);
        }
    }
}

/// Places the bar (device pixels in the parent); a zero size hides it.
pub fn set_bounds(x: i32, y: i32, w: i32, h: i32) {
    let Some(hwnd) = with(|b| b.hwnd) else { return };
    unsafe {
        if w <= 0 || h <= 0 {
            let _ = ShowWindow(hwnd, SW_HIDE);
            return;
        }
        let _ = SetWindowPos(hwnd, Some(HWND_TOP), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    with(|b| {
        if let Some(rt) = &b.rt {
            let size = D2D_SIZE_U { width: w as u32, height: h as u32 };
            if unsafe { rt.Resize(&size) }.is_err() {
                b.rt = None;
                b.bitmaps.clear();
            }
        }
        b.place();
    });
    invalidate();
}

pub fn update(state: BarState) {
    let changed = with(|b| {
        if b.state == state {
            return false;
        }
        b.state = state;
        b.place();
        true
    });
    if changed == Some(true) {
        invalidate();
    }
}

fn invalidate() {
    if let Some(hwnd) = with(|b| b.hwnd) {
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

/// The bar's labels, translated.
fn tr(lang: &str, s: &str) -> String {
    crate::menu30::tr(lang, s)
}

impl Bar {
    fn size(&self) -> (f32, f32) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        let k = self.state.scale.max(0.5);
        ((rc.right - rc.left) as f32 / k, (rc.bottom - rc.top) as f32 / k)
    }

    fn text_w(&self, text: &str) -> f32 {
        let Some(font) = &self.font else { return text.chars().count() as f32 * 7.0 };
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let Ok(layout) = self.dwrite.CreateTextLayout(&wide, font, 1000.0, 40.0) else { return 0.0 };
            let mut m = DWRITE_TEXT_METRICS::default();
            let _ = layout.GetMetrics(&mut m);
            m.widthIncludingTrailingWhitespace
        }
    }

    fn item_w(&self, e: &Entry) -> f32 {
        let title = if e.title.is_empty() { &e.url } else { &e.title };
        (self.text_w(title).min(160.0) + 38.0).max(48.0)
    }

    /// Lays the bar out: items from the left, then », + and "All bookmarks" on the right.
    fn place(&mut self) {
        let (w, h) = self.size();
        let lang = self.state.lang.clone();
        let mut hits = Vec::new();
        let all_w = self.text_w(&tr(&lang, "Wszystkie zakładki")) + 40.0;
        let mut right = w - 8.0 - all_w;
        hits.push((R { x: right, y: 3.0, w: all_w, h: h - 6.0 }, Hit::All));
        right -= 9.0; // the divider
        if self.state.can_add {
            right -= 30.0;
            hits.push((R { x: right, y: 3.0, w: 28.0, h: h - 6.0 }, Hit::Add));
        }
        let limit = right - 4.0;
        let mut x = 8.0;
        self.overflow = None;
        for (i, e) in self.state.entries.iter().enumerate() {
            let iw = self.item_w(e);
            if x + iw > limit - 30.0 && (x + iw > limit || i + 1 < self.state.entries.len()) {
                self.overflow = Some(i);
                hits.push((R { x, y: 3.0, w: 26.0, h: h - 6.0 }, Hit::More));
                break;
            }
            hits.push((R { x, y: 3.0, w: iw, h: h - 6.0 }, Hit::Item(i)));
            x += iw + 2.0;
        }
        self.hits = hits;
    }

    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits.iter().find(|(r, _)| r.has(x, y)).map(|(_, h)| *h)
    }

    fn rect_of(&self, h: Hit) -> Option<R> {
        self.hits.iter().find(|(_, k)| *k == h).map(|(r, _)| *r)
    }

    fn icon(&mut self, name: &'static str) -> Option<ID2D1PathGeometry> {
        if !self.icons.contains_key(name) {
            let src = match name {
                "folder" => "M3 6a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z",
                "more" => "M6 7l5 5-5 5M13 7l5 5-5 5",
                _ => icon_source(name),
            };
            let geo = build_path(&self.factory, src);
            self.icons.insert(name, geo);
        }
        self.icons.get(name).cloned().flatten()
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
                self.bitmaps.clear();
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
        self.place();
        let Some(rt) = self.target() else { return };
        let (w, h) = self.size();
        let dark = self.state.dark;
        let (bg, hover, text, muted, line, icon_c) = if dark {
            (rgb(0x24, 0x26, 0x2b), rgb(0x31, 0x34, 0x3b), rgb(0xe6, 0xe9, 0xf0), rgb(0x9a, 0xa1, 0xad), rgb(0x30, 0x33, 0x3a), rgb(0xc8, 0xcd, 0xd7))
        } else {
            (rgb(0xff, 0xff, 0xff), rgb(0xe1, 0xe5, 0xed), rgb(0x27, 0x2c, 0x38), rgb(0x7c, 0x87, 0x9b), rgb(0xdd, 0xe1, 0xe8), rgb(0x4a, 0x52, 0x63))
        };
        let lang = self.state.lang.clone();
        unsafe {
            rt.BeginDraw();
            rt.Clear(Some(&bg));
            let brush = |c: D2D1_COLOR_F| rt.CreateSolidColorBrush(&c, None).ok();
            let (Some(hover_b), Some(text_b), Some(muted_b), Some(line_b), Some(icon_b)) = (brush(hover), brush(text), brush(muted), brush(line), brush(icon_c)) else {
                let _ = rt.EndDraw(None, None);
                return;
            };
            rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: h - 1.0, right: w, bottom: h }, &line_b);
            let font = self.font.clone();
            let draw = |s: &str, r: D2D_RECT_F, b: &ID2D1SolidColorBrush| {
                if let Some(f) = &font {
                    let wide: Vec<u16> = s.encode_utf16().collect();
                    if !wide.is_empty() {
                        rt.DrawText(&wide, f, &r, b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                    }
                }
            };
            let hits = self.hits.clone();
            for (r, hit) in &hits {
                if self.hover == Some(*hit) {
                    let rr = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h }, radiusX: 6.0, radiusY: 6.0 };
                    rt.FillRoundedRectangle(&rr, &hover_b);
                }
                let cy = r.y + r.h / 2.0;
                let glyph = |s: &mut Self, name: &'static str, x: f32| {
                    if let Some(g) = s.icon(name) {
                        let k = 16.0 / 24.0;
                        rt.SetTransform(&windows_numerics::Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: x, M32: cy - 8.0 });
                        rt.DrawGeometry(&g, &icon_b, 1.6 / k, None);
                        rt.SetTransform(&windows_numerics::Matrix3x2::identity());
                    }
                };
                match hit {
                    Hit::Item(i) => {
                        let e = self.state.entries[*i].clone();
                        if e.folder {
                            glyph(self, "folder", r.x + 8.0);
                        } else {
                            let bmp = e.icon.as_ref().and_then(|uri| {
                                if !self.bitmaps.contains_key(uri) {
                                    let b = decode_bitmap(&rt, uri);
                                    self.bitmaps.insert(uri.clone(), b);
                                }
                                self.bitmaps.get(uri).cloned().flatten()
                            });
                            match bmp {
                                Some(b) => rt.DrawBitmap(&b, Some(&D2D_RECT_F { left: r.x + 8.0, top: cy - 8.0, right: r.x + 24.0, bottom: cy + 8.0 }), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None),
                                None => glyph(self, "globe", r.x + 8.0),
                            }
                        }
                        let title = if e.title.is_empty() { e.url.as_str() } else { e.title.as_str() };
                        draw(title, D2D_RECT_F { left: r.x + 30.0, top: r.y, right: r.x + r.w - 6.0, bottom: r.y + r.h }, &text_b);
                    }
                    Hit::More => glyph(self, "more", r.x + 5.0),
                    Hit::Add => glyph(self, "plus", r.x + 6.0),
                    Hit::All => {
                        rt.FillRectangle(&D2D_RECT_F { left: r.x - 5.0, top: r.y + 5.0, right: r.x - 4.0, bottom: r.y + r.h - 5.0 }, &line_b);
                        glyph(self, "folder", r.x + 8.0);
                        draw(&tr(&lang, "Wszystkie zakładki"), D2D_RECT_F { left: r.x + 30.0, top: r.y, right: r.x + r.w, bottom: r.y + r.h }, &text_b);
                    }
                }
            }
            if self.state.entries.is_empty() {
                let right = hits.iter().filter(|(_, k)| matches!(k, Hit::Add | Hit::All)).map(|(r, _)| r.x).fold(w, f32::min);
                draw(&tr(&lang, "Zakładki pojawią się tutaj. Kliknij ☆ albo +, aby dodać stronę."), D2D_RECT_F { left: 16.0, top: 0.0, right: right - 8.0, bottom: h }, &muted_b);
            }
            if rt.EndDraw(None, None).is_err() {
                self.rt = None;
            }
        }
    }

    /// Shell (CSS) coordinates of a rect of the bar.
    fn shell_rect(&self, r: R) -> Value {
        json!([self.state.left + r.x, self.state.top + r.y, r.w, r.h])
    }
}

fn send(proxy: &EventLoopProxy<Event>, action: &str, value: Value) {
    let _ = proxy.send_event(Event::ShortcutValue(action.into(), value));
}

fn mouse(msg: u32, wparam: WPARAM, lparam: LPARAM) {
    let out = with(|b| {
        let k = b.state.scale.max(0.5);
        let (x, y) = ((lparam.0 & 0xffff) as i16 as f32 / k, ((lparam.0 >> 16) & 0xffff) as i16 as f32 / k);
        match msg {
            WM_MOUSEMOVE | WM_MOUSELEAVE => {
                if msg == WM_MOUSEMOVE && !b.tracking {
                    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: b.hwnd, dwHoverTime: 0 };
                    unsafe {
                        let _ = TrackMouseEvent(&mut t);
                    }
                    b.tracking = true;
                }
                if msg == WM_MOUSELEAVE {
                    b.tracking = false;
                }
                let hover = if msg == WM_MOUSELEAVE { None } else { b.hit(x, y) };
                if hover != b.hover {
                    b.hover = hover;
                    unsafe {
                        let _ = InvalidateRect(Some(b.hwnd), None, false);
                    }
                }
                None
            }
            WM_LBUTTONUP | WM_MBUTTONUP => {
                let hit = b.hit(x, y)?;
                let ctrl = wparam.0 & 0x0008 != 0; // MK_CONTROL
                let shift = wparam.0 & 0x0004 != 0; // MK_SHIFT
                Some(match hit {
                    Hit::Item(i) => {
                        let e = &b.state.entries[i];
                        if e.folder {
                            if msg == WM_MBUTTONUP {
                                ("bm22-open-all", json!(e.path))
                            } else {
                                ("bm22-folder", json!({"path": e.path, "rect": b.shell_rect(b.rect_of(hit)?)}))
                            }
                        } else {
                            let mode = if msg == WM_MBUTTONUP || ctrl { "background" } else if shift { "tab" } else { "current" };
                            ("bm22-open", json!({"url": e.url, "mode": mode}))
                        }
                    }
                    Hit::More => ("bm22-overflow", json!({"from": b.overflow.unwrap_or(0), "rect": b.shell_rect(b.rect_of(hit)?)})),
                    Hit::Add => ("bm22-add-page", Value::Null),
                    Hit::All => ("navigate", json!("orbit://bookmarks")),
                })
                .map(|(a, v)| (b.proxy.clone(), a, v))
            }
            WM_RBUTTONUP => {
                let at = json!([b.state.left + x, b.state.top + y]);
                let v = match b.hit(x, y) {
                    Some(Hit::Item(i)) => {
                        let e = &b.state.entries[i];
                        json!({"at": at, "kind": if e.folder { "folder" } else { "link" }, "url": e.url, "path": e.path})
                    }
                    _ => json!({"at": at, "kind": "bar"}),
                };
                Some((b.proxy.clone(), "bm22-menu", v))
            }
            _ => None,
        }
    });
    if let Some(Some((proxy, a, v))) = out {
        send(&proxy, a, v);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(hwnd, &mut ps);
                with(|b| b.paint());
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_SIZE => {
                // the drawing surface follows the window
                let (w, h) = ((lparam.0 & 0xffff) as u32, ((lparam.0 >> 16) & 0xffff) as u32);
                with(|x| {
                    if let Some(rt) = &x.rt {
                        if rt.Resize(&D2D_SIZE_U { width: w.max(1), height: h.max(1) }).is_err() {
                            x.rt = None;
                            x.bitmaps.clear();
                        }
                    }
                    x.place();
                });
                LRESULT(0)
            }
            WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONUP | WM_MBUTTONUP | WM_RBUTTONUP => {
                mouse(msg, wparam, lparam);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/// For end-to-end tests: where each part of the bar is, in device pixels.
pub fn test_hits() -> Value {
    with(|b| {
        let k = b.state.scale.max(0.5);
        let items: Vec<Value> = b
            .hits
            .iter()
            .map(|(r, h)| {
                let label = match h {
                    Hit::Item(i) => b.state.entries[*i].title.clone(),
                    Hit::More => "»".into(),
                    Hit::Add => "+".into(),
                    Hit::All => "all".into(),
                };
                json!({"label": label, "at": [(r.x + r.w / 2.0) * k, (r.y + r.h / 2.0) * k]})
            })
            .collect();
        json!({"hwnd": b.hwnd.0 as usize, "items": items})
    })
    .unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_reads_the_web_bar_entries() {
        let s = json!({"bar22": [{"kind": "link", "title": "Poczta", "url": "https://mail.test/"}, {"kind": "folder", "title": "Praca", "path": "Praca", "count": 3}],
            "favicons": {"https://mail.test": "data:image/png;base64,AA"}, "incognito": true, "preferences": {"uiLanguage": "pl"}});
        let b = state_from(&s, 1.25, 56.0, 92.0);
        assert_eq!(b.entries.len(), 2);
        assert_eq!(b.entries[0].icon.as_deref(), Some("data:image/png;base64,AA"));
        assert!(b.entries[1].folder && b.entries[1].count == 3 && b.entries[1].path == "Praca");
        assert!(!b.can_add && b.dark);
    }
}
