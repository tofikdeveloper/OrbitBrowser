//! Orbit 0.29 — the native sidebar rail: Orbit's own pages, the social
//! shortcuts, the mini player of the tab that plays sound and the RAM/CPU
//! meter. It replaces the rail of the shell WebView and sends the same
//! actions (`rail-open`, `social-open`, `known-open`, `media-*`).

use crate::Event;
use crate::frame30::{build_path, decode_bitmap, rgb};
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

const CLASS: windows::core::PCWSTR = w!("OrbitRail30");
pub(crate) const BRAIN: &str = "M12 18V5a3 3 0 0 0-5.8-1A4 4 0 0 0 3 10a4 4 0 0 0 .6 7.3A4 4 0 0 0 12 20a4 4 0 0 0 8.4-2.7A4 4 0 0 0 21 10a4 4 0 0 0-3.2-6A3 3 0 0 0 12 5M8 7a4 4 0 0 1-1 4m10-4a4 4 0 0 0 1 4M7 15a4 4 0 0 1 5 3m5-3a4 4 0 0 0-5 3";

#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    Symbol(&'static str),
    Letter(String),
    Image(Option<String>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub look: Look,
    pub action: &'static str,
    pub value: Value,
    pub selected: bool,
    pub tip: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RailState {
    pub top: Vec<Item>,
    pub socials: Vec<Item>,
    /// The mini player: art, previous, play/pause, next, mute.
    pub media: Vec<Item>,
    pub ram: String,
    pub cpu: String,
    pub bottom: Vec<Item>,
    pub dark: bool,
    pub accent: (u8, u8, u8),
    pub scale: f32,
}

fn item(look: Look, tip: &str, action: &'static str, value: Value, selected: bool) -> Item {
    Item { look, action, value, selected, tip: tip.to_string() }
}

/// `open` is the Orbit page on screen (web or native), for the selection.
pub fn state_from(s: &Value, scale: f32, open: Option<&str>) -> RailState {
    let lang = s["preferences"]["uiLanguage"].as_str().unwrap_or("en");
    let t = |k: &str| crate::menu30::tr(lang, k);
    let page = |route: &str, icon: &'static str, tip: &str| item(Look::Symbol(icon), &t(tip), "rail-open", json!(format!("orbit://{route}")), open == Some(route));
    let social_active = s["social"]["activeId"].as_str();
    let top = vec![
        item(Look::Symbol("planet"), &t("Nowa karta Orbit"), "rail-open", json!("orbit://newtab"), false),
        page("control", "control", "Orbit Control"),
        item(Look::Symbol("brain"), "Orbit Known", "known-open", Value::Null, social_active == Some("known")),
    ];
    let mut top = top;
    top.push(page("bookmarks", "star", "Zakładki"));
    top.push(page("history", "history", "Historia"));
    top.push(page("notes", "note", "Notatki"));
    let mut socials: Vec<Item> = s["preferences"]["socialShortcuts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| {
            let id = x["id"].as_str()?;
            let name = x["name"].as_str().unwrap_or(id);
            let look = match x["icon"].as_str().unwrap_or("globe") {
                "messenger" => Look::Symbol("messenger"),
                "discord" => Look::Symbol("discord"),
                "whatsapp" => Look::Symbol("whatsapp"),
                "telegram" => Look::Symbol("telegram"),
                "spotify" => Look::Symbol("spotify"),
                _ => Look::Letter(name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "↗".into())),
            };
            Some(item(look, name, "social-open", json!(id), social_active == Some(id)))
        })
        .collect();
    socials.push(item(Look::Symbol("plus"), &t("Dodaj lub zmień skróty"), "rail-open", json!("orbit://control#socials"), false));
    let m = &s["x18"]["media"];
    let media = if m.is_object() {
        let playing = m["playing"].as_bool().unwrap_or(false);
        let muted = m["muted"].as_bool().unwrap_or(false);
        let icons = &s["favicons"];
        let art = m["favicon"].as_str().map(str::to_string).or_else(|| crate::favicons::origin(m["url"].as_str().unwrap_or("")).and_then(|o| icons[o.as_str()].as_str().map(str::to_string)));
        vec![
            item(Look::Image(art), m["title"].as_str().unwrap_or(""), "media-open", Value::Null, false),
            item(Look::Symbol("prev"), &t("Poprzedni utwór"), "media-prev", Value::Null, false),
            item(Look::Symbol(if playing { "pause" } else { "play" }), &t(if playing { "Wstrzymaj" } else { "Odtwórz" }), "media-toggle", Value::Null, false),
            item(Look::Symbol("next"), &t("Następny utwór"), "media-next", Value::Null, false),
            item(Look::Symbol(if muted { "mute" } else { "volume" }), &t(if muted { "Wyłącz wyciszenie" } else { "Wycisz kartę" }), "media-mute", Value::Null, false),
        ]
    } else {
        Vec::new()
    };
    let sample = &s["resources"]["sample"];
    let has = !sample["at"].is_null();
    RailState {
        top,
        socials,
        media,
        ram: if has { format!("{}", sample["workingSetMiB"].as_f64().unwrap_or(0.0).round()) } else { "—".into() },
        cpu: if has { format!("{:.0}%", sample["cpuPercent"].as_f64().unwrap_or(0.0)) } else { "—".into() },
        bottom: vec![page("appearance", "moon", "Szybka zmiana wyglądu"), page("settings", "settings", "Ustawienia")],
        dark: s["dark"].as_bool().unwrap_or(false) || s["incognito"].as_bool().unwrap_or(false),
        accent: crate::frame30::accent_of(s["preferences"]["accent"].as_str().unwrap_or("blue")),
        scale,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Top(usize),
    Social(usize),
    Media(usize),
    Resources,
    Bottom(usize),
}

#[derive(Clone, Copy, Debug, Default)]
struct R {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

struct Rail {
    hwnd: HWND,
    proxy: EventLoopProxy<Event>,
    factory: ID2D1Factory,
    small: Option<IDWriteTextFormat>,
    letter: Option<IDWriteTextFormat>,
    rt: Option<ID2D1HwndRenderTarget>,
    icons: HashMap<&'static str, Option<ID2D1PathGeometry>>,
    bitmaps: HashMap<String, Option<ID2D1Bitmap>>,
    state: RailState,
    hits: Vec<(R, Hit)>,
    dividers: Vec<f32>,
    hover: Option<Hit>,
    tracking: bool,
}

thread_local! {
    static RAIL: RefCell<Option<Rail>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut Rail) -> T) -> Option<T> {
    RAIL.with(|r| r.try_borrow_mut().ok().and_then(|mut r| r.as_mut().map(f)))
}

pub fn active() -> bool {
    RAIL.with(|r| r.try_borrow().map(|r| r.is_some()).unwrap_or(true))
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
        let format = |size: f32, weight| {
            dwrite.CreateTextFormat(w!("Segoe UI"), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("")).ok().inspect(|f| {
                let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            })
        };
        let rail = Rail {
            hwnd,
            proxy,
            factory,
            small: format(10.5, DWRITE_FONT_WEIGHT_SEMI_BOLD),
            letter: format(15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD),
            rt: None,
            icons: HashMap::new(),
            bitmaps: HashMap::new(),
            state: RailState { scale: 1.0, ..Default::default() },
            hits: Vec::new(),
            dividers: Vec::new(),
            hover: None,
            tracking: false,
        };
        RAIL.with(|r| *r.borrow_mut() = Some(rail));
        true
    }
}

pub fn destroy() {
    if let Some(rail) = RAIL.with(|r| r.try_borrow_mut().ok().and_then(|mut r| r.take())) {
        unsafe {
            let _ = DestroyWindow(rail.hwnd);
        }
    }
}

/// Places the rail (device pixels in the parent); a zero width hides it.
pub fn set_bounds(x: i32, y: i32, w: i32, h: i32) {
    let Some(hwnd) = with(|r| r.hwnd) else { return };
    unsafe {
        if w <= 0 || h <= 0 {
            let _ = ShowWindow(hwnd, SW_HIDE);
            return;
        }
        let _ = SetWindowPos(hwnd, Some(HWND_TOP), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    with(|r| {
        if let Some(rt) = &r.rt {
            if unsafe { rt.Resize(&D2D_SIZE_U { width: w as u32, height: h as u32 }) }.is_err() {
                r.rt = None;
                r.bitmaps.clear();
            }
        }
        r.place();
    });
    invalidate();
}

pub fn update(state: RailState) {
    let changed = with(|r| {
        if r.state == state {
            return false;
        }
        r.state = state;
        r.place();
        true
    });
    if changed == Some(true) {
        invalidate();
    }
}

fn invalidate() {
    if let Some(hwnd) = with(|r| r.hwnd) {
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

impl Rail {
    fn size(&self) -> (f32, f32) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        let k = self.state.scale.max(0.5);
        ((rc.right - rc.left) as f32 / k, (rc.bottom - rc.top) as f32 / k)
    }

    /// Buttons from the top; the mini player, the meter and the settings from the bottom.
    fn place(&mut self) {
        let (w, h) = self.size();
        let b = 40.0_f32.min(w - 8.0);
        let x = (w - b) / 2.0;
        let mut hits = Vec::new();
        let mut dividers = Vec::new();
        // bottom block first, so the socials know where to stop
        let mut bottom = h - 8.0;
        for i in (0..self.state.bottom.len()).rev() {
            bottom -= b + 4.0;
            hits.push((R { x, y: bottom, w: b, h: b }, Hit::Bottom(i)));
        }
        bottom -= 9.0;
        dividers.push(bottom + 4.0);
        bottom -= 70.0;
        hits.push((R { x: 6.0, y: bottom, w: w - 12.0, h: 66.0 }, Hit::Resources));
        if !self.state.media.is_empty() {
            let mh = 34.0 + (self.state.media.len() - 1) as f32 * 28.0;
            bottom -= mh + 8.0;
            let mut y = bottom;
            for i in 0..self.state.media.len() {
                let size = if i == 0 { 32.0 } else { 26.0 };
                hits.push((R { x: (w - size) / 2.0, y, w: size, h: size }, Hit::Media(i)));
                y += size + 2.0;
            }
        }
        let mut y = 8.0;
        for i in 0..self.state.top.len() {
            hits.push((R { x, y, w: b, h: b }, Hit::Top(i)));
            y += b + 6.0;
            if i == 2 || i + 1 == self.state.top.len() {
                dividers.push(y + 2.0);
                y += 10.0;
            }
        }
        for i in 0..self.state.socials.len() {
            let last = i + 1 == self.state.socials.len();
            if y + b > bottom - 6.0 && !last {
                continue; // no room: the + button stays
            }
            hits.push((R { x, y, w: b, h: b }, Hit::Social(i)));
            y += b + 6.0;
        }
        self.hits = hits;
        self.dividers = dividers;
    }

    fn item(&self, h: Hit) -> Option<&Item> {
        match h {
            Hit::Top(i) => self.state.top.get(i),
            Hit::Social(i) => self.state.socials.get(i),
            Hit::Media(i) => self.state.media.get(i),
            Hit::Bottom(i) => self.state.bottom.get(i),
            Hit::Resources => None,
        }
    }

    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits.iter().find(|(r, _)| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h).map(|(_, h)| *h)
    }

    fn icon(&mut self, name: &'static str) -> Option<ID2D1PathGeometry> {
        if !self.icons.contains_key(name) {
            let src = match name {
                "brain" => Some(BRAIN),
                // Orbit's mark: a planet with its ring
                "planet" => Some("M12 6.8a5.2 5.2 0 1 0 0 10.4a5.2 5.2 0 1 0 0-10.4ZM21.5 7.6C22.4 9.4 18.8 12.8 13.5 15.3C8.3 17.7 3.3 18.2 2.5 16.4C1.6 14.6 5.2 11.2 10.5 8.7C15.7 6.3 20.7 5.8 21.5 7.6Z"),
                _ => crate::menu30::symbol(name),
            };
            let geo = src.and_then(|d| build_path(&self.factory, d));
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
        let Some(rt) = self.target() else { return };
        let (w, h) = self.size();
        let (bg, hover, text, muted, line, icon_c) = if self.state.dark {
            (rgb(0x1b, 0x1d, 0x21), rgb(0x31, 0x34, 0x3b), rgb(0xe6, 0xe9, 0xf0), rgb(0x9a, 0xa1, 0xad), rgb(0x30, 0x33, 0x3a), rgb(0xc8, 0xcd, 0xd7))
        } else {
            (rgb(0xf3, 0xf5, 0xf9), rgb(0xe1, 0xe5, 0xed), rgb(0x27, 0x2c, 0x38), rgb(0x7c, 0x87, 0x9b), rgb(0xdd, 0xe1, 0xe8), rgb(0x4a, 0x52, 0x63))
        };
        let a = self.state.accent;
        let accent = rgb(a.0, a.1, a.2);
        unsafe {
            rt.BeginDraw();
            rt.Clear(Some(&bg));
            let brush = |c: D2D1_COLOR_F| rt.CreateSolidColorBrush(&c, None).ok();
            let (Some(hover_b), Some(text_b), Some(muted_b), Some(line_b), Some(icon_b), Some(accent_b), Some(soft_b), Some(card_b)) = (
                brush(hover),
                brush(text),
                brush(muted),
                brush(line),
                brush(icon_c),
                brush(accent),
                brush(D2D1_COLOR_F { a: 0.16, ..accent }),
                brush(if self.state.dark { rgb(0x24, 0x26, 0x2b) } else { rgb(0xff, 0xff, 0xff) }),
            ) else {
                let _ = rt.EndDraw(None, None);
                return;
            };
            rt.FillRectangle(&D2D_RECT_F { left: w - 1.0, top: 0.0, right: w, bottom: h }, &line_b);
            for y in self.dividers.clone() {
                rt.FillRectangle(&D2D_RECT_F { left: 14.0, top: y, right: w - 14.0, bottom: y + 1.0 }, &line_b);
            }
            let text_at = |s: &str, f: &Option<IDWriteTextFormat>, r: D2D_RECT_F, b: &ID2D1SolidColorBrush| {
                if let Some(f) = f {
                    let wide: Vec<u16> = s.encode_utf16().collect();
                    if !wide.is_empty() {
                        rt.DrawText(&wide, f, &r, b, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                    }
                }
            };
            for (r, hit) in self.hits.clone() {
                let rect = D2D_RECT_F { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h };
                if hit == Hit::Resources {
                    let rr = D2D1_ROUNDED_RECT { rect, radiusX: 10.0, radiusY: 10.0 };
                    rt.FillRoundedRectangle(&rr, if self.hover == Some(hit) { &hover_b } else { &card_b });
                    rt.DrawRoundedRectangle(&rr, &line_b, 1.0, None);
                    let ram = self.state.ram.clone();
                    let cpu = self.state.cpu.clone();
                    text_at("RAM", &self.small, D2D_RECT_F { top: r.y + 4.0, bottom: r.y + 18.0, ..rect }, &muted_b);
                    text_at(&ram, &self.small, D2D_RECT_F { top: r.y + 16.0, bottom: r.y + 32.0, ..rect }, &accent_b);
                    text_at("CPU", &self.small, D2D_RECT_F { top: r.y + 34.0, bottom: r.y + 48.0, ..rect }, &muted_b);
                    text_at(&cpu, &self.small, D2D_RECT_F { top: r.y + 46.0, bottom: r.y + 62.0, ..rect }, &accent_b);
                    continue;
                }
                let Some(it) = self.item(hit).cloned() else { continue };
                let rr = D2D1_ROUNDED_RECT { rect, radiusX: 10.0, radiusY: 10.0 };
                if it.selected {
                    rt.FillRoundedRectangle(&rr, &soft_b);
                } else if self.hover == Some(hit) {
                    rt.FillRoundedRectangle(&rr, &hover_b);
                }
                let fg = if it.selected { &accent_b } else { &icon_b };
                match &it.look {
                    Look::Symbol(name) => {
                        if let Some(g) = self.icon(name) {
                            let size = if r.w < 30.0 { 16.0 } else { 20.0 };
                            let k = size / 24.0;
                            rt.SetTransform(&windows_numerics::Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: r.x + (r.w - size) / 2.0, M32: r.y + (r.h - size) / 2.0 });
                            rt.DrawGeometry(&g, fg, 1.7 / k, None);
                            rt.SetTransform(&windows_numerics::Matrix3x2::identity());
                        }
                    }
                    Look::Letter(l) => text_at(l, &self.letter, rect, fg),
                    Look::Image(uri) => {
                        let bmp = uri.as_ref().and_then(|u| {
                            if !self.bitmaps.contains_key(u) {
                                let b = decode_bitmap(&rt, u);
                                self.bitmaps.insert(u.clone(), b);
                            }
                            self.bitmaps.get(u).cloned().flatten()
                        });
                        rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: 8.0, radiusY: 8.0 }, &soft_b);
                        if let Some(b) = bmp {
                            rt.DrawBitmap(&b, Some(&D2D_RECT_F { left: r.x + 6.0, top: r.y + 6.0, right: r.x + r.w - 6.0, bottom: r.y + r.h - 6.0 }), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                        }
                    }
                }
            }
            let _ = text_b;
            if rt.EndDraw(None, None).is_err() {
                self.rt = None;
            }
        }
    }
}

fn mouse(msg: u32, lparam: LPARAM) {
    let out = with(|r| {
        let k = r.state.scale.max(0.5);
        let (x, y) = ((lparam.0 & 0xffff) as i16 as f32 / k, ((lparam.0 >> 16) & 0xffff) as i16 as f32 / k);
        match msg {
            WM_MOUSEMOVE | WM_MOUSELEAVE => {
                if msg == WM_MOUSEMOVE && !r.tracking {
                    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: r.hwnd, dwHoverTime: 0 };
                    unsafe {
                        let _ = TrackMouseEvent(&mut t);
                    }
                    r.tracking = true;
                }
                if msg == WM_MOUSELEAVE {
                    r.tracking = false;
                }
                let hover = if msg == WM_MOUSELEAVE { None } else { r.hit(x, y) };
                if hover != r.hover {
                    r.hover = hover;
                    unsafe {
                        let _ = InvalidateRect(Some(r.hwnd), None, false);
                    }
                }
                None
            }
            WM_LBUTTONUP => match r.hit(x, y)? {
                Hit::Resources => Some((r.proxy.clone(), "rail-open", json!("orbit://control"))),
                h => r.item(h).map(|it| (r.proxy.clone(), it.action, it.value.clone())),
            },
            WM_MBUTTONUP if matches!(r.hit(x, y), Some(Hit::Media(0))) => Some((r.proxy.clone(), "media-dismiss", Value::Null)),
            _ => None,
        }
    });
    if let Some(Some((proxy, a, v))) = out {
        let _ = proxy.send_event(Event::ShortcutValue(a.into(), v));
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(hwnd, &mut ps);
                with(|r| r.paint());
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
            WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONUP | WM_MBUTTONUP => {
                mouse(msg, lparam);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/// For end-to-end tests: each button's tip, action and center in device pixels.
pub fn test_hits() -> Value {
    with(|r| {
        let k = r.state.scale.max(0.5);
        let items: Vec<Value> = r
            .hits
            .iter()
            .map(|(rect, h)| {
                let (tip, action, selected) = match r.item(*h) {
                    Some(it) => (it.tip.clone(), it.action, it.selected),
                    None => (format!("RAM {} CPU {}", r.state.ram, r.state.cpu), "rail-open", false),
                };
                json!({"tip": tip, "action": action, "selected": selected, "at": [(rect.x + rect.w / 2.0) * k, (rect.y + rect.h / 2.0) * k]})
            })
            .collect();
        json!({"hwnd": r.hwnd.0 as usize, "items": items})
    })
    .unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rail_matches_the_web_rail() {
        let s = json!({"preferences": {"uiLanguage": "pl", "socialShortcuts": [{"id": "m", "name": "Messenger", "icon": "messenger"}, {"id": "w", "name": "Wiki", "icon": "globe"}]},
            "social": {"activeId": "w"}, "resources": {"sample": {"at": 1, "workingSetMiB": 512.4, "cpuPercent": 3.2}},
            "x18": {"media": {"title": "Radio", "playing": true, "muted": false, "url": "https://radio.test"}}});
        let r = state_from(&s, 1.0, Some("history"));
        assert!(r.top.iter().any(|i| i.selected && i.value == json!("orbit://history")));
        assert_eq!(r.socials[1].look, Look::Letter("W".into()));
        assert!(r.socials[1].selected);
        assert_eq!(r.socials.last().unwrap().value, json!("orbit://control#socials"));
        assert_eq!((r.ram.as_str(), r.cpu.as_str()), ("512", "3%"));
        assert_eq!(r.media[2].look, Look::Symbol("pause"));
        for name in ["control", "star", "history", "note", "plus", "messenger", "prev", "pause", "next", "volume", "moon", "settings"] {
            assert!(crate::menu30::symbol(name).is_some(), "{name}");
        }
        let quiet = state_from(&json!({}), 1.0, None);
        assert!(quiet.media.is_empty() && quiet.ram == "—");
    }
}
