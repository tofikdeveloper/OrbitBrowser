//! Orbit 0.29 — native Downloads screen (Ctrl+J, orbit://downloads). A window
//! drawn by Rust with Direct2D over the page area, instead of a web panel.
//!
//! It lists the downloads with their progress, cancels the running ones,
//! shows finished files in their folder, opens the downloads folder and
//! clears the finished entries, with the engine's own download actions.

use crate::Event;
use crate::frame30::{build_path, rgb};
use crate::menu30::{rect, symbol, tr, wide};
use crate::search30::{colors, text_format};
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
    core::{PCWSTR, w},
};
use windows_numerics::Matrix3x2;
use winit::event_loop::EventLoopProxy;

/* -------------------------------------------------------------------- rows */

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub status: String,
    pub received: f64,
    pub size: f64,
}

/// A size the way the web list writes it: "512 B", "1,5 MB" (Polish) or "1.5 MB".
pub fn bytes(lang: &str, size: f64) -> String {
    if !size.is_finite() || size <= 0.0 {
        return "0 B".into();
    }
    let index = ((size.ln() / 1024f64.ln()).floor() as i32).clamp(0, 3);
    let value = (size / 1024f64.powi(index) * 10.0).round() / 10.0;
    let mut text = if value.fract() == 0.0 { format!("{value:.0}") } else { format!("{value:.1}") };
    if lang != "en" {
        text = text.replace('.', ",");
    }
    format!("{text} {}", ["B", "KB", "MB", "GB"][index as usize])
}

fn host(url: &str) -> String {
    url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default()
}

/// The download list as rows, with the web list's status line.
pub fn rows(state: &Value) -> Vec<Row> {
    let lang = state["preferences"]["uiLanguage"].as_str().unwrap_or("en");
    state["downloads"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| {
            let status = d["status"].as_str().unwrap_or("interrupted").to_string();
            let label = match status.as_str() {
                "completed" => "Zapisano",
                "progressing" => "Pobieranie",
                "cancelled" => "Anulowano",
                _ => "Przerwano",
            };
            let received = d["received"].as_f64().unwrap_or(0.0);
            let size = d["size"].as_f64().unwrap_or(0.0);
            let mut subtitle = format!("{} · {}", tr(lang, label), bytes(lang, received));
            if size > 0.0 {
                subtitle.push_str(&format!(" / {}", bytes(lang, size)));
            }
            let h = host(d["url"].as_str().unwrap_or(""));
            if !h.is_empty() {
                subtitle.push_str(&format!(" · {h}"));
            }
            Row { id: d["id"].as_str().unwrap_or("").to_string(), name: d["name"].as_str().unwrap_or("").to_string(), subtitle, status, received, size }
        })
        .collect()
}

/* ------------------------------------------------------------------ window */

const CLASS: PCWSTR = w!("OrbitDownloads30");
const HEAD: f32 = 120.0;
const ROW: f32 = 68.0;
const GAP: f32 = 8.0;
const COL_MAX: f32 = 760.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Close,
    Folder,
    Clear,
    /// The row's button: cancel while downloading, show in folder when saved.
    Action(usize),
}

struct Page {
    hwnd: HWND,
    proxy: EventLoopProxy<Event>,
    lang: String,
    rows: Vec<Row>,
    scroll: f32,
    hover: Option<Hit>,
    tracking: bool,
    scale: f32,
    dark: bool,
    accent: (u8, u8, u8),
    factory: ID2D1Factory,
    rt: Option<ID2D1HwndRenderTarget>,
    stroke: Option<ID2D1StrokeStyle>,
    title_font: Option<IDWriteTextFormat>,
    name_font: Option<IDWriteTextFormat>,
    small_font: Option<IDWriteTextFormat>,
    button_font: Option<IDWriteTextFormat>,
    center_font: Option<IDWriteTextFormat>,
    small_center: Option<IDWriteTextFormat>,
    small_right: Option<IDWriteTextFormat>,
    icons: HashMap<&'static str, Option<ID2D1PathGeometry>>,
}

thread_local! {
    static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) };
}

impl Page {
    fn size(&self) -> (f32, f32) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        ((rc.right - rc.left) as f32 / self.scale, (rc.bottom - rc.top) as f32 / self.scale)
    }
    /// The centered column: (x, width).
    fn column(&self) -> (f32, f32) {
        let (w, _) = self.size();
        let cw = (w - 48.0).clamp(200.0, COL_MAX);
        (((w - cw) / 2.0).max(0.0), cw)
    }
    fn folder_button(&self) -> (f32, f32) {
        let (cx, cw) = self.column();
        let bw = tr(&self.lang, "Otwórz folder").chars().count() as f32 * 7.2 + 50.0;
        (cx + cw - bw, bw)
    }
    fn clear_button(&self) -> (f32, f32) {
        let (cx, cw) = self.column();
        let bw = tr(&self.lang, "Wyczyść zakończone z listy").chars().count() as f32 * 6.9 + 16.0;
        (cx + cw - bw, bw)
    }
    fn can_clear(&self) -> bool {
        self.rows.iter().any(|r| r.status != "progressing")
    }
    fn content_h(&self) -> f32 {
        HEAD + self.rows.len().max(1) as f32 * (ROW + GAP) + 60.0
    }
    fn max_scroll(&self) -> f32 {
        let (_, h) = self.size();
        (self.content_h() - h).max(0.0)
    }
    fn row_top(&self, i: usize) -> f32 {
        HEAD + i as f32 * (ROW + GAP) - self.scroll
    }
    fn has_action(r: &Row) -> bool {
        matches!(r.status.as_str(), "progressing" | "completed")
    }
    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        let (w, _) = self.size();
        if (12.0..48.0).contains(&y) && (w - 52.0..w - 16.0).contains(&x) {
            return Some(Hit::Close);
        }
        let (fx, fw) = self.folder_button();
        if (32.0..68.0).contains(&y) && (fx..fx + fw).contains(&x) {
            return Some(Hit::Folder);
        }
        let (bx, bw) = self.clear_button();
        if (78.0..106.0).contains(&y) && (bx..bx + bw).contains(&x) && self.can_clear() {
            return Some(Hit::Clear);
        }
        if y < HEAD - 8.0 {
            return None;
        }
        let (cx, cw) = self.column();
        let ax = cx + cw - 52.0;
        (0..self.rows.len()).find(|&i| {
            let top = self.row_top(i);
            Self::has_action(&self.rows[i]) && (top + 16.0..top + 52.0).contains(&y) && (ax..ax + 36.0).contains(&x)
        })
        .map(Hit::Action)
    }

    fn icon(&mut self, name: &'static str) -> Option<ID2D1PathGeometry> {
        if !self.icons.contains_key(name) {
            let src = match name {
                "download" | "close" => Some(crate::frame30::icon_source(name)),
                _ => symbol(name),
            };
            let geo = src.and_then(|d| build_path(&self.factory, d));
            self.icons.insert(name, geo);
        }
        self.icons.get(name).cloned().flatten()
    }

    fn paint(&mut self) {
        unsafe {
            let mut rc = RECT::default();
            let _ = GetClientRect(self.hwnd, &mut rc);
            let px = D2D_SIZE_U { width: (rc.right - rc.left).max(1) as u32, height: (rc.bottom - rc.top).max(1) as u32 };
            if self.rt.is_none() {
                let props = D2D1_RENDER_TARGET_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                    ..Default::default()
                };
                let hp = D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd: self.hwnd, pixelSize: px, presentOptions: D2D1_PRESENT_OPTIONS_NONE };
                self.rt = self.factory.CreateHwndRenderTarget(&props, &hp).ok();
            }
            let Some(rt) = self.rt.clone() else { return };
            let _ = rt.Resize(&px);
            rt.SetDpi(96.0 * self.scale, 96.0 * self.scale);
            let [card, page, hover, sel, text, muted, line] = colors(self.dark);
            let accent = rgb(self.accent.0, self.accent.1, self.accent.2);
            rt.BeginDraw();
            rt.Clear(Some(&page));
            let brush = |c| rt.CreateSolidColorBrush(&c, None).ok();
            let (Some(card_b), Some(page_b), Some(hover_b), Some(sel_b), Some(text_b), Some(muted_b), Some(line_b), Some(accent_b)) =
                (brush(card), brush(page), brush(hover), brush(sel), brush(text), brush(muted), brush(line), brush(accent))
            else {
                let _ = rt.EndDraw(None, None);
                return;
            };
            let draw = |s: &str, f: &Option<IDWriteTextFormat>, r: D2D_RECT_F, b: &ID2D1SolidColorBrush| {
                if let Some(f) = f {
                    rt.DrawText(&wide(s), f, &r, b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
            };
            let lang = self.lang.clone();
            let (w, h) = self.size();
            let (cx, cw) = self.column();
            let stroke = self.stroke.clone();
            let glyph = |s: &mut Self, name: &'static str, x: f32, y: f32, size: f32, b: &ID2D1SolidColorBrush| {
                if let Some(geo) = s.icon(name) {
                    rt.SetTransform(&(Matrix3x2::scale(size / 24.0, size / 24.0) * Matrix3x2::translation(x, y)));
                    rt.DrawGeometry(&geo, b, 1.8, stroke.as_ref());
                    rt.SetTransform(&Matrix3x2::identity());
                }
            };
            // rows (scroll under the header)
            if self.rows.is_empty() {
                let top = HEAD + 40.0;
                let circle = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: w / 2.0, Y: top + 28.0 }, radiusX: 28.0, radiusY: 28.0 };
                rt.FillEllipse(&circle, &card_b);
                glyph(self, "download", w / 2.0 - 12.0, top + 16.0, 24.0, &accent_b);
                draw(&tr(&lang, "Jeszcze nic tu nie wylądowało."), &self.center_font, rect(cx, top + 70.0, cw, 26.0), &text_b);
                draw(&tr(&lang, "Pobrane pliki i postęp pobierania pojawią się w tym miejscu."), &self.small_center, rect(cx, top + 98.0, cw, 20.0), &muted_b);
            }
            for i in 0..self.rows.len() {
                let top = self.row_top(i);
                if top > h || top + ROW < HEAD - 10.0 {
                    continue;
                }
                let r = self.rows[i].clone();
                let rr = D2D1_ROUNDED_RECT { rect: rect(cx, top, cw, ROW), radiusX: 12.0, radiusY: 12.0 };
                rt.FillRoundedRectangle(&rr, &card_b);
                let circle = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: cx + 34.0, Y: top + ROW / 2.0 }, radiusX: 18.0, radiusY: 18.0 };
                rt.FillEllipse(&circle, &sel_b);
                glyph(self, "download", cx + 25.0, top + ROW / 2.0 - 9.0, 18.0, if r.status == "completed" { &accent_b } else { &muted_b });
                let tw = cw - 64.0 - 64.0;
                let progressing = r.status == "progressing";
                let name_y = if progressing { top + 8.0 } else { top + 13.0 };
                draw(&r.name, &self.name_font, rect(cx + 64.0, name_y, tw, 22.0), &text_b);
                draw(&r.subtitle, &self.small_font, rect(cx + 64.0, name_y + 22.0, tw, 18.0), &muted_b);
                if progressing {
                    let track = D2D1_ROUNDED_RECT { rect: rect(cx + 64.0, top + 54.0, tw, 4.0), radiusX: 2.0, radiusY: 2.0 };
                    rt.FillRoundedRectangle(&track, &line_b);
                    let part = if r.size > 0.0 { (r.received / r.size).clamp(0.0, 1.0) as f32 } else { 0.3 };
                    let fill = D2D1_ROUNDED_RECT { rect: rect(cx + 64.0, top + 54.0, (tw * part).max(4.0), 4.0), radiusX: 2.0, radiusY: 2.0 };
                    rt.FillRoundedRectangle(&fill, &accent_b);
                }
                if Self::has_action(&r) {
                    let ax = cx + cw - 52.0;
                    if self.hover == Some(Hit::Action(i)) {
                        let rr = D2D1_ROUNDED_RECT { rect: rect(ax, top + 16.0, 36.0, 36.0), radiusX: 9.0, radiusY: 9.0 };
                        rt.FillRoundedRectangle(&rr, &hover_b);
                    }
                    let (name, size) = if progressing { ("close", 16.0) } else { ("folder", 18.0) };
                    glyph(self, name, ax + (36.0 - size) / 2.0, top + 16.0 + (36.0 - size) / 2.0, size, &muted_b);
                }
            }
            if !self.rows.is_empty() {
                let note_y = self.row_top(self.rows.len()) + 6.0;
                draw(&tr(&lang, "Wyczyszczenie listy nie usuwa plików z dysku."), &self.small_font, rect(cx, note_y, cw, 20.0), &muted_b);
            }
            // header
            rt.FillRectangle(&rect(0.0, 0.0, w, HEAD - 8.0), &page_b);
            draw(&tr(&lang, "Pobrane"), &self.title_font, rect(cx, 30.0, cw - 200.0, 40.0), &text_b);
            let (fx, fw) = self.folder_button();
            let rr = D2D1_ROUNDED_RECT { rect: rect(fx, 32.0, fw, 36.0), radiusX: 10.0, radiusY: 10.0 };
            rt.FillRoundedRectangle(&rr, if self.hover == Some(Hit::Folder) { &sel_b } else { &card_b });
            rt.DrawRoundedRectangle(&rr, &line_b, 1.0, None);
            glyph(self, "folder", fx + 14.0, 41.0, 18.0, &text_b);
            draw(&tr(&lang, "Otwórz folder"), &self.button_font, rect(fx + 40.0, 32.0, fw - 50.0, 36.0), &text_b);
            let count = tr(&lang, "{0} plików na liście").replace("{0}", &self.rows.len().to_string());
            draw(&count, &self.small_font, rect(cx, 78.0, cw / 2.0, 28.0), &muted_b);
            let (bx, bw) = self.clear_button();
            if self.hover == Some(Hit::Clear) {
                let rr = D2D1_ROUNDED_RECT { rect: rect(bx, 78.0, bw, 28.0), radiusX: 8.0, radiusY: 8.0 };
                rt.FillRoundedRectangle(&rr, &hover_b);
            }
            draw(&tr(&lang, "Wyczyść zakończone z listy"), &self.small_right, rect(bx, 78.0, bw - 8.0, 28.0), if self.can_clear() { &accent_b } else { &muted_b });
            if self.hover == Some(Hit::Close) {
                let rr = D2D1_ROUNDED_RECT { rect: rect(w - 52.0, 12.0, 36.0, 36.0), radiusX: 9.0, radiusY: 9.0 };
                rt.FillRoundedRectangle(&rr, &hover_b);
            }
            glyph(self, "close", w - 42.0, 22.0, 16.0, &muted_b);
            if rt.EndDraw(None, None).is_err() {
                // the surface was lost (a resize, a device change): draw again on a new one
                self.rt = None;
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
        }
    }
}

pub struct Open {
    pub owner: HWND,
    pub proxy: EventLoopProxy<Event>,
    pub state: Value,
    /// Screen rectangle (device pixels) of the page area.
    pub bounds: (i32, i32, i32, i32),
    pub scale: f32,
    pub dark: bool,
    pub accent: (u8, u8, u8),
}

pub fn is_open() -> bool {
    PAGE.with(|s| s.try_borrow().map(|s| s.is_some()).unwrap_or(true))
}

pub fn open(o: Open) {
    if is_open() {
        place(o.bounds, o.scale);
        sync(&o.state);
        return;
    }
    let scale = o.scale.max(0.5);
    let (x, y, w, h) = o.bounds;
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: module.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&class);
        let Ok(factory) = D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) else { return };
        // owned, never active: the browser window keeps the keyboard and its title bar
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, CLASS, w!("Orbit downloads"), WS_POPUP, x, y, w.max(1), h.max(1), Some(o.owner), None, Some(module.into()), None) else {
            return;
        };
        let lang = o.state["preferences"]["uiLanguage"].as_str().unwrap_or("en").to_string();
        let dw = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED).ok();
        let f = |size, weight, align| dw.as_ref().and_then(|d| text_format(d, size, weight, align));
        let stroke = factory
            .CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 10.0,
                    dashStyle: D2D1_DASH_STYLE_SOLID,
                    dashOffset: 0.0,
                },
                None,
            )
            .ok();
        let page = Page {
            hwnd,
            proxy: o.proxy,
            rows: rows(&o.state),
            scroll: 0.0,
            hover: None,
            tracking: false,
            scale,
            dark: o.dark,
            accent: o.accent,
            stroke,
            factory,
            rt: None,
            title_font: f(24.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING),
            name_font: f(14.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING),
            small_font: f(12.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING),
            button_font: f(13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING),
            center_font: f(16.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER),
            small_center: f(12.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER),
            small_right: f(12.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_TRAILING),
            icons: HashMap::new(),
            lang,
        };
        PAGE.with(|c| *c.borrow_mut() = Some(page));
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        write_test();
    }
}

/// Follows the page area when the window moves or resizes.
pub fn place(bounds: (i32, i32, i32, i32), scale: f32) {
    let hwnd = with(|p| {
        p.scale = scale.max(0.5);
        p.hwnd
    });
    if let Some(hwnd) = hwnd {
        let (x, y, w, h) = bounds;
        unsafe {
            let _ = SetWindowPos(hwnd, None, x, y, w.max(1), h.max(1), SWP_NOACTIVATE | SWP_NOZORDER);
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
        with(|p| p.scroll = p.scroll.min(p.max_scroll()));
        write_test();
    }
}

pub fn close() {
    let taken = PAGE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.take()));
    if let Some(p) = taken {
        unsafe {
            let _ = DestroyWindow(p.hwnd);
        }
        write_test();
    }
}

/// Keeps the list in step with the downloads (called on every state change).
pub fn sync(state: &Value) {
    let changed = with(|p| {
        let next = rows(state);
        if next == p.rows {
            return false;
        }
        p.rows = next;
        p.scroll = p.scroll.min(p.max_scroll());
        unsafe {
            let _ = InvalidateRect(Some(p.hwnd), None, false);
        }
        true
    });
    if changed == Some(true) {
        write_test();
    }
}

fn with<R>(f: impl FnOnce(&mut Page) -> R) -> Option<R> {
    PAGE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

fn send(proxy: &EventLoopProxy<Event>, action: &str, value: Value) {
    let _ = proxy.send_event(Event::ShortcutValue(action.into(), value));
}

/// For end-to-end tests: the controls in device pixels, next to the test profile.
fn write_test() {
    let Some(dir) = std::env::var_os("ORBIT_TEST_DATA") else { return };
    let path = std::path::PathBuf::from(dir).join("downloads30.json");
    let data = PAGE.with(|s| {
        s.try_borrow().ok().and_then(|s| {
            s.as_ref().map(|p| {
                let sc = p.scale;
                let (w, _) = p.size();
                let (cx, cw) = p.column();
                let (fx, fw) = p.folder_button();
                let (bx, bw) = p.clear_button();
                let rows: Vec<Value> = p
                    .rows
                    .iter()
                    .enumerate()
                    .map(|(i, r)| {
                        let y = (p.row_top(i) + ROW / 2.0) * sc;
                        json!({"id": r.id, "name": r.name, "subtitle": r.subtitle, "status": r.status,
                            "action": Page::has_action(r), "actionX": (cx + cw - 34.0) * sc, "y": y})
                    })
                    .collect();
                json!({"hwnd": p.hwnd.0 as usize, "count": p.rows.len(), "clearEnabled": p.can_clear(), "rows": rows,
                    "hits": {"close": [(w - 34.0) * sc, 30.0 * sc], "folder": [(fx + fw / 2.0) * sc, 50.0 * sc], "clear": [(bx + bw / 2.0) * sc, 92.0 * sc]}})
            })
        })
    });
    match data {
        Some(d) => {
            let _ = std::fs::write(path, d.to_string());
        }
        None => {
            let _ = std::fs::remove_file(path);
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        let at = || {
            let x = (lparam.0 & 0xffff) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32;
            (x, y)
        };
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                // Windows can ask for a paint while the state is busy (moving
                // the text field): then paint again right after.
                let busy = match PAGE.with(|s| s.try_borrow().map(|s| s.as_ref().is_some_and(|s| s.hwnd == hwnd))) {
                    Err(_) => true,
                    Ok(true) => with(|s| s.paint()).is_none(),
                    Ok(false) => false,
                };
                let _ = EndPaint(hwnd, &ps);
                if busy {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_MOUSEMOVE | WM_MOUSELEAVE => {
                let (x, y) = at();
                with(|s| {
                    let hover = if msg == WM_MOUSELEAVE {
                        s.tracking = false;
                        None
                    } else {
                        if !s.tracking {
                            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                            let _ = TrackMouseEvent(&mut t);
                            s.tracking = true;
                        }
                        s.hit(x / s.scale, y / s.scale)
                    };
                    if hover != s.hover {
                        s.hover = hover;
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
                LRESULT(0)
            }
            WM_SETCURSOR => {
                let hand = with(|s| s.hover.is_some()).unwrap_or(false);
                let _ = SetCursor(LoadCursorW(None, if hand { IDC_HAND } else { IDC_ARROW }).ok());
                LRESULT(1)
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) & 0xffff) as i16 as f32;
                with(|s| {
                    s.scroll = (s.scroll - delta / 120.0 * 3.0 * (ROW + GAP) / 2.0).clamp(0.0, s.max_scroll());
                    let _ = InvalidateRect(Some(hwnd), None, false);
                });
                write_test();
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let (x, y) = at();
                let out = with(|s| s.hit(x / s.scale, y / s.scale).map(|h| (h, s.proxy.clone(), s.rows.clone()))).flatten();
                if let Some((hit, proxy, rows)) = out {
                    match hit {
                        Hit::Close => send(&proxy, "app-close", Value::Null),
                        Hit::Folder => send(&proxy, "downloads-folder", Value::Null),
                        Hit::Clear => send(&proxy, "downloads-clear", Value::Null),
                        Hit::Action(i) => {
                            if let Some(r) = rows.get(i) {
                                let action = if r.status == "progressing" { "download-cancel" } else { "download-reveal" };
                                send(&proxy, action, json!(r.id));
                            }
                        }
                    }
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/* ------------------------------------------------------------------ engine */

impl crate::Engine {
    /// The page area in screen pixels, where the web Downloads panel would be.
    pub(crate) fn downloads_bounds30(&self) -> (i32, i32, i32, i32) {
        use wry::WebViewExtWindows;
        let scale = self.window.scale_factor();
        let size = self.window.inner_size().to_logical::<f64>(scale);
        let (x, y) = (self.rail(), self.height());
        let w = (size.width - x - self.download_edge()).max(1.0);
        let h = (size.height - y - self.shelf_height() - self.download_edge()).max(1.0);
        let root = unsafe { GetAncestor(self.chrome.hwnd(), GA_ROOT) };
        let mut p = windows::Win32::Foundation::POINT { x: (x * scale).round() as i32, y: (y * scale).round() as i32 };
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(root, &mut p);
        }
        (p.x, p.y, (w * scale).round() as i32, (h * scale).round() as i32)
    }

    /// Opens the native Downloads screen when the native frame is on; returns
    /// false to let the web panel open instead.
    pub(crate) fn downloads30(&mut self) -> bool {
        if !self.menus30() || !crate::frame30::active() {
            return false;
        }
        self.close_app();
        crate::panel30::close();
        let root = {
            use wry::WebViewExtWindows;
            unsafe { GetAncestor(self.chrome.hwnd(), GA_ROOT) }
        };
        open(Open {
            owner: root,
            proxy: self.proxy.clone(),
            state: self.shell_state(),
            bounds: self.downloads_bounds30(),
            scale: (self.window.scale_factor() * self.css23()) as f32,
            dark: self.dark() || self.incognito,
            accent: crate::frame30::accent_of(&self.store.preferences.accent),
        });
        true
    }

    /// Keeps the native Downloads screen over the page area.
    pub(crate) fn layout_downloads30(&self) {
        if is_open() {
            place(self.downloads_bounds30(), (self.window.scale_factor() * self.css23()) as f32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downloads_read_like_the_web_list() {
        assert_eq!(bytes("pl", 0.0), "0 B");
        assert_eq!(bytes("pl", 512.0), "512 B");
        assert_eq!(bytes("pl", 1536.0), "1,5 KB");
        assert_eq!(bytes("en", 1536.0), "1.5 KB");
        assert_eq!(bytes("en", 3.0 * 1024.0 * 1024.0), "3 MB");
        let state = json!({"preferences": {"uiLanguage": "pl"}, "downloads": [
            {"id": "a", "name": "raport.pdf", "url": "https://files.example.com/raport.pdf", "status": "completed", "received": 2048, "size": 2048},
            {"id": "b", "name": "film.mp4", "url": "http://127.0.0.1:8080/film.mp4", "status": "progressing", "received": 512, "size": 0},
            {"id": "c", "name": "x.zip", "url": "", "status": "weird"}
        ]});
        let r = rows(&state);
        assert_eq!(r[0].subtitle, "Zapisano · 2 KB / 2 KB · files.example.com");
        assert_eq!(r[1].subtitle, "Pobieranie · 512 B · 127.0.0.1");
        assert_eq!(r[2].subtitle, "Przerwano · 0 B");
        assert!(Page::has_action(&r[0]) && Page::has_action(&r[1]) && !Page::has_action(&r[2]));
    }
}
