//! Orbit 0.29 — native History drawer (Ctrl+H, orbit://history). A window
//! drawn by Rust with Direct2D at the left of the page area, with a native
//! search field, instead of the web drawer.
//!
//! The visits are grouped by day (dates and times in the interface language,
//! from Windows), filtered by every typed word, opened with a click, removed
//! one by one, or cleared after a confirmation.

use crate::Event;
use crate::frame30::{build_path, decode_bitmap, rgb};
use crate::menu30::{rect, symbol, tr, wide};
use crate::search30::{colorref, colors, text_format};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::HashMap};
use windows::{
    Win32::{
        Foundation::{FILETIME, HWND, LPARAM, LRESULT, RECT, SYSTEMTIME, WPARAM},
        Globalization::{DATE_LONGDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::*,
        },
        System::{
            LibraryLoader::GetModuleHandleW,
            Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
        },
        UI::{
            Controls::{EM_SETSEL, WM_MOUSELEAVE},
            Input::KeyboardAndMouse::*,
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, w},
};
use windows_numerics::Matrix3x2;
use winit::event_loop::EventLoopProxy;

/* ------------------------------------------------------------------- visits */

#[derive(Clone, Debug, PartialEq)]
pub struct Visit {
    pub id: Value,
    pub title: String,
    pub url: String,
    pub host: String,
    pub at: i64,
    pub icon: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Day(String),
    Visit(usize),
}

const LIMIT: usize = 500;

pub(crate) fn locale(lang: &str) -> &'static str {
    match lang {
        "pl" => "pl-PL",
        "es" => "es-ES",
        "ru" => "ru-RU",
        "de" => "de-DE",
        _ => "en-US",
    }
}

/// A moment (milliseconds since 1970) in the local time zone.
pub(crate) fn local(ms: i64) -> Option<SYSTEMTIME> {
    let t = (ms.max(0) as u64) * 10_000 + 116_444_736_000_000_000;
    let ft = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    unsafe {
        let mut utc = SYSTEMTIME::default();
        FileTimeToSystemTime(&ft, &mut utc).ok()?;
        let mut st = SYSTEMTIME::default();
        SystemTimeToTzSpecificLocalTime(None, &utc, &mut st).ok()?;
        Some(st)
    }
}

/// "poniedziałek, 1 grudnia 2026" / "Monday, December 1, 2026".
pub fn day_label(lang: &str, ms: i64) -> String {
    let Some(st) = local(ms) else { return String::new() };
    let name: Vec<u16> = locale(lang).encode_utf16().chain([0]).collect();
    let mut buf = [0u16; 128];
    let n = unsafe { GetDateFormatEx(PCWSTR(name.as_ptr()), DATE_LONGDATE, Some(&st), None, Some(&mut buf), None) };
    String::from_utf16_lossy(&buf[..(n.max(1) - 1) as usize])
}

/// "14:30" / "2:30 PM".
pub fn time_label(lang: &str, ms: i64) -> String {
    let Some(st) = local(ms) else { return String::new() };
    let name: Vec<u16> = locale(lang).encode_utf16().chain([0]).collect();
    let mut buf = [0u16; 64];
    let n = unsafe { GetTimeFormatEx(PCWSTR(name.as_ptr()), TIME_NOSECONDS, Some(&st), None, Some(&mut buf)) };
    String::from_utf16_lossy(&buf[..(n.max(1) - 1) as usize])
}

fn host(url: &str) -> String {
    url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default()
}

/// The history as visits (newest first, as the engine keeps it).
pub fn visits(state: &Value) -> Vec<Visit> {
    let icons = &state["favicons"];
    state["history"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| {
            let url = v["url"].as_str().unwrap_or("").to_string();
            let host = host(&url);
            let title = v["title"].as_str().filter(|t| !t.trim().is_empty()).map(str::to_string).unwrap_or_else(|| host.clone());
            let icon = crate::favicons::origin(&url).and_then(|o| icons[o.as_str()].as_str().map(str::to_string));
            Visit { id: v["id"].clone(), title, host, url, at: v["visitedAt"].as_i64().unwrap_or(0), icon }
        })
        .collect()
}

/// The list to draw: the visits matching every word of the query (at most
/// 500), each day starting with its date.
pub fn items(lang: &str, visits: &[Visit], query: &str) -> Vec<Item> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let mut out = Vec::new();
    let mut day = None;
    for (i, v) in visits
        .iter()
        .enumerate()
        .filter(|(_, v)| {
            let hay = format!("{} {}", v.title, v.url).to_lowercase();
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .take(LIMIT)
    {
        let label = day_label(lang, v.at);
        if day.as_ref() != Some(&label) {
            out.push(Item::Day(label.clone()));
            day = Some(label);
        }
        out.push(Item::Visit(i));
    }
    out
}

/* ------------------------------------------------------------------ window */

const CLASS: PCWSTR = w!("OrbitHistory30");
const HEAD: f32 = 124.0;
const DAY_H: f32 = 36.0;
const ROW: f32 = 50.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Close,
    Clear,
    Accept,
    Cancel,
    Row(usize),
    Remove(usize),
}

struct Drawer {
    hwnd: HWND,
    edit: HWND,
    owner: HWND,
    proxy: EventLoopProxy<Event>,
    lang: String,
    visits: Vec<Visit>,
    items: Vec<Item>,
    query: String,
    scroll: f32,
    confirm: bool,
    hover: Option<Hit>,
    tracking: bool,
    scale: f32,
    dark: bool,
    accent: (u8, u8, u8),
    factory: ID2D1Factory,
    rt: Option<ID2D1HwndRenderTarget>,
    stroke: Option<ID2D1StrokeStyle>,
    fonts: HashMap<&'static str, Option<IDWriteTextFormat>>,
    icons: HashMap<&'static str, Option<ID2D1PathGeometry>>,
    bitmaps: HashMap<String, Option<ID2D1Bitmap>>,
    edit_font: HFONT,
    edit_brush: HBRUSH,
}

thread_local! {
    static DRAWER: RefCell<Option<Drawer>> = const { RefCell::new(None) };
    static CUE: RefCell<String> = const { RefCell::new(String::new()) };
}

impl Drawer {
    fn size(&self) -> (f32, f32) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        ((rc.right - rc.left) as f32 / self.scale, (rc.bottom - rc.top) as f32 / self.scale)
    }
    fn item_h(item: &Item) -> f32 {
        match item {
            Item::Day(_) => DAY_H,
            Item::Visit(_) => ROW,
        }
    }
    /// Top of every item, before scrolling.
    fn tops(&self) -> Vec<f32> {
        let mut y = HEAD;
        self.items
            .iter()
            .map(|it| {
                let top = y;
                y += Self::item_h(it);
                top
            })
            .collect()
    }
    fn max_scroll(&self) -> f32 {
        let (_, h) = self.size();
        let total: f32 = self.items.iter().map(Self::item_h).sum();
        (HEAD + total + 16.0 - h).max(0.0)
    }
    fn clear_button(&self) -> (f32, f32) {
        let (w, _) = self.size();
        let bw = tr(&self.lang, "Wyczyść").chars().count() as f32 * 7.2 + 44.0;
        (w - 56.0 - bw, bw)
    }
    /// The confirmation card: (x, y, width, height).
    fn card(&self) -> (f32, f32, f32, f32) {
        let (w, h) = self.size();
        let cw = (w - 32.0).min(320.0);
        (((w - cw) / 2.0), (h / 2.0 - 110.0).max(60.0), cw, 196.0)
    }
    fn confirm_buttons(&self) -> [(Hit, f32, f32, f32); 2] {
        let (x, y, cw, ch) = self.card();
        let bw = (cw - 48.0) / 2.0;
        [(Hit::Cancel, x + 16.0, y + ch - 52.0, bw), (Hit::Accept, x + 32.0 + bw, y + ch - 52.0, bw)]
    }
    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        let (w, _) = self.size();
        if self.confirm {
            return self.confirm_buttons().into_iter().find(|(_, bx, by, bw)| (*bx..bx + bw).contains(&x) && (*by..by + 36.0).contains(&y)).map(|(h, ..)| h);
        }
        if (14.0..50.0).contains(&y) && (w - 50.0..w - 14.0).contains(&x) {
            return Some(Hit::Close);
        }
        let (bx, bw) = self.clear_button();
        if (14.0..50.0).contains(&y) && (bx..bx + bw).contains(&x) && !self.visits.is_empty() {
            return Some(Hit::Clear);
        }
        if y < HEAD {
            return None;
        }
        let tops = self.tops();
        for (i, it) in self.items.iter().enumerate() {
            let top = tops[i] - self.scroll;
            if let Item::Visit(_) = it {
                if (top..top + ROW).contains(&y) && (8.0..w - 8.0).contains(&x) {
                    return Some(if x >= w - 52.0 { Hit::Remove(i) } else { Hit::Row(i) });
                }
            }
        }
        None
    }

    fn icon(&mut self, name: &'static str) -> Option<ID2D1PathGeometry> {
        if !self.icons.contains_key(name) {
            let src = match name {
                "close" | "globe" | "search" => Some(crate::frame30::icon_source(name)),
                _ => symbol(name),
            };
            let geo = src.and_then(|d| build_path(&self.factory, d));
            self.icons.insert(name, geo);
        }
        self.icons.get(name).cloned().flatten()
    }

    fn bitmap(&mut self, rt: &ID2D1HwndRenderTarget, uri: &str) -> Option<ID2D1Bitmap> {
        if !self.bitmaps.contains_key(uri) {
            let b = decode_bitmap(rt, uri);
            self.bitmaps.insert(uri.to_string(), b);
        }
        self.bitmaps.get(uri).cloned().flatten()
    }

    fn font(&self, name: &str) -> Option<IDWriteTextFormat> {
        self.fonts.get(name).cloned().flatten()
    }

    fn refilter(&mut self) {
        self.items = items(&self.lang, &self.visits, &self.query);
        self.scroll = self.scroll.min(self.max_scroll());
    }

    fn place_edit(&self) {
        let (w, _) = self.size();
        let s = self.scale;
        unsafe {
            let _ = MoveWindow(self.edit, (46.0 * s) as i32, (85.0 * s) as i32, ((w - 46.0 - 28.0) * s) as i32, (20.0 * s) as i32, true);
            let _ = ShowWindow(self.edit, if self.confirm { SW_HIDE } else { SW_SHOW });
        }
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
            let [bg, field, hover, sel, text, muted, line] = colors(self.dark);
            let accent = rgb(self.accent.0, self.accent.1, self.accent.2);
            let danger = if self.dark { rgb(0xff, 0x7b, 0x72) } else { rgb(0xd1, 0x24, 0x2f) };
            let mut shade = rgb(0, 0, 0);
            shade.a = if self.dark { 0.45 } else { 0.25 };
            rt.BeginDraw();
            rt.Clear(Some(&bg));
            let brush = |c| rt.CreateSolidColorBrush(&c, None).ok();
            let (Some(bg_b), Some(field_b), Some(hover_b), Some(sel_b), Some(text_b), Some(muted_b), Some(line_b), Some(accent_b), Some(danger_b), Some(shade_b), Some(white_b)) = (
                brush(bg),
                brush(field),
                brush(hover),
                brush(sel),
                brush(text),
                brush(muted),
                brush(line),
                brush(accent),
                brush(danger),
                brush(shade),
                brush(rgb(255, 255, 255)),
            ) else {
                let _ = rt.EndDraw(None, None);
                return;
            };
            let draw = |s: &str, f: Option<IDWriteTextFormat>, r: D2D_RECT_F, b: &ID2D1SolidColorBrush| {
                if let Some(f) = f {
                    rt.DrawText(&wide(s), &f, &r, b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
            };
            let stroke = self.stroke.clone();
            let glyph = |s: &mut Self, name: &'static str, x: f32, y: f32, size: f32, b: &ID2D1SolidColorBrush| {
                if let Some(geo) = s.icon(name) {
                    rt.SetTransform(&(Matrix3x2::scale(size / 24.0, size / 24.0) * Matrix3x2::translation(x, y)));
                    rt.DrawGeometry(&geo, b, 1.8, stroke.as_ref());
                    rt.SetTransform(&Matrix3x2::identity());
                }
            };
            let lang = self.lang.clone();
            let (w, h) = self.size();
            // list
            if self.items.is_empty() {
                let (title, sub) = if self.query.trim().is_empty() {
                    ("Tu zacznie się Twoja historia.", "Odwiedzone strony pojawią się tutaj, gdy włączone jest zapisywanie historii.")
                } else {
                    ("Brak pasujących stron.", "Spróbuj innego hasła.")
                };
                let circle = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: w / 2.0, Y: HEAD + 52.0 }, radiusX: 26.0, radiusY: 26.0 };
                rt.FillEllipse(&circle, &field_b);
                glyph(self, "history", w / 2.0 - 11.0, HEAD + 41.0, 22.0, &accent_b);
                draw(&tr(&lang, title), self.font("center"), rect(16.0, HEAD + 90.0, w - 32.0, 24.0), &text_b);
                draw(&tr(&lang, sub), self.font("wrap"), rect(24.0, HEAD + 116.0, w - 48.0, 60.0), &muted_b);
            }
            let tops = self.tops();
            for (i, it) in self.items.clone().iter().enumerate() {
                let top = tops[i] - self.scroll;
                if top > h || top + Self::item_h(it) < HEAD - 40.0 {
                    continue;
                }
                match it {
                    Item::Day(label) => draw(label, self.font("day"), rect(20.0, top + 12.0, w - 40.0, 20.0), &muted_b),
                    Item::Visit(k) => {
                        let v = self.visits[*k].clone();
                        let lit = matches!(self.hover, Some(Hit::Row(j) | Hit::Remove(j)) if j == i);
                        if lit {
                            let rr = D2D1_ROUNDED_RECT { rect: rect(8.0, top + 2.0, w - 16.0, ROW - 4.0), radiusX: 9.0, radiusY: 9.0 };
                            rt.FillRoundedRectangle(&rr, &hover_b);
                        }
                        let bmp = v.icon.as_deref().and_then(|u| self.bitmap(&rt, u));
                        match bmp {
                            Some(b) => rt.DrawBitmap(&b, Some(&rect(20.0, top + 17.0, 16.0, 16.0)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None),
                            None => glyph(self, "globe", 19.0, top + 16.0, 18.0, &muted_b),
                        }
                        let time = time_label(&lang, v.at);
                        let tw = w - 52.0 - 16.0 - if lit { 44.0 } else { 0.0 } - 70.0;
                        draw(&v.title, self.font("title"), rect(48.0, top + 6.0, tw, 20.0), &text_b);
                        draw(&v.host, self.font("small"), rect(48.0, top + 26.0, tw, 17.0), &muted_b);
                        if lit {
                            if self.hover == Some(Hit::Remove(i)) {
                                let rr = D2D1_ROUNDED_RECT { rect: rect(w - 50.0, top + 9.0, 32.0, 32.0), radiusX: 8.0, radiusY: 8.0 };
                                rt.FillRoundedRectangle(&rr, &sel_b);
                            }
                            glyph(self, "close", w - 41.0, top + 18.0, 14.0, &muted_b);
                            draw(&time, self.font("time"), rect(w - 128.0, top, 72.0, ROW), &muted_b);
                        } else {
                            draw(&time, self.font("time"), rect(w - 92.0, top, 72.0, ROW), &muted_b);
                        }
                    }
                }
            }
            // header
            rt.FillRectangle(&rect(0.0, 0.0, w, HEAD), &bg_b);
            draw(&tr(&lang, "Historia"), self.font("head"), rect(20.0, 14.0, w - 200.0, 34.0), &text_b);
            let count = tr(&lang, "{0} zapisanych odwiedzin").replace("{0}", &self.visits.len().to_string());
            draw(&count, self.font("small"), rect(20.0, 48.0, w - 40.0, 18.0), &muted_b);
            if !self.visits.is_empty() {
                let (bx, bw) = self.clear_button();
                let rr = D2D1_ROUNDED_RECT { rect: rect(bx, 14.0, bw, 34.0), radiusX: 9.0, radiusY: 9.0 };
                rt.FillRoundedRectangle(&rr, if self.hover == Some(Hit::Clear) { &sel_b } else { &field_b });
                glyph(self, "trash", bx + 12.0, 22.0, 17.0, &text_b);
                draw(&tr(&lang, "Wyczyść"), self.font("button"), rect(bx + 34.0, 14.0, bw - 40.0, 34.0), &text_b);
            }
            if self.hover == Some(Hit::Close) {
                let rr = D2D1_ROUNDED_RECT { rect: rect(w - 50.0, 14.0, 36.0, 36.0), radiusX: 9.0, radiusY: 9.0 };
                rt.FillRoundedRectangle(&rr, &hover_b);
            }
            glyph(self, "close", w - 40.0, 24.0, 16.0, &muted_b);
            let rr = D2D1_ROUNDED_RECT { rect: rect(14.0, 76.0, w - 28.0, 38.0), radiusX: 10.0, radiusY: 10.0 };
            rt.FillRoundedRectangle(&rr, &field_b);
            rt.DrawRoundedRectangle(&rr, if GetFocus() == self.edit { &accent_b } else { &line_b }, 1.2, None);
            glyph(self, "search", 22.0, 86.0, 18.0, &muted_b);
            rt.DrawLine(D2D_POINT_2F_of(w - 0.5, 0.0), D2D_POINT_2F_of(w - 0.5, h), &line_b, 1.0, None);
            // confirmation
            if self.confirm {
                rt.FillRectangle(&rect(0.0, 0.0, w, h), &shade_b);
                let (x, y, cw, ch) = self.card();
                let rr = D2D1_ROUNDED_RECT { rect: rect(x, y, cw, ch), radiusX: 14.0, radiusY: 14.0 };
                rt.FillRoundedRectangle(&rr, &bg_b);
                rt.DrawRoundedRectangle(&rr, &line_b, 1.0, None);
                draw(&tr(&lang, "Wyczyścić historię?"), self.font("confirm"), rect(x + 18.0, y + 16.0, cw - 36.0, 26.0), &text_b);
                draw(
                    &tr(&lang, "Usuniemy listę odwiedzonych stron z tego urządzenia. Zakładki, ciasteczka i pobrane pliki pozostaną zachowane."),
                    self.font("wrap_left"),
                    rect(x + 18.0, y + 48.0, cw - 36.0, 80.0),
                    &muted_b,
                );
                for (hit, bx, by, bw) in self.confirm_buttons() {
                    let rr = D2D1_ROUNDED_RECT { rect: rect(bx, by, bw, 36.0), radiusX: 9.0, radiusY: 9.0 };
                    let lit = self.hover == Some(hit);
                    if hit == Hit::Accept {
                        rt.FillRoundedRectangle(&rr, &danger_b);
                        if lit {
                            rt.DrawRoundedRectangle(&rr, &text_b, 1.2, None);
                        }
                        draw(&tr(&lang, "Wyczyść historię"), self.font("button_c"), rect(bx, by, bw, 36.0), &white_b);
                    } else {
                        rt.FillRoundedRectangle(&rr, if lit { &sel_b } else { &field_b });
                        draw(&tr(&lang, "Anuluj"), self.font("button_c"), rect(bx, by, bw, 36.0), &text_b);
                    }
                }
            }
            if rt.EndDraw(None, None).is_err() {
                // the surface was lost (a resize, a device change): draw again on a new one
                self.rt = None;
                let _ = InvalidateRect(Some(self.hwnd), None, false);
                self.bitmaps.clear();
            }
        }
    }
}

#[allow(non_snake_case)]
fn D2D_POINT_2F_of(x: f32, y: f32) -> windows_numerics::Vector2 {
    windows_numerics::Vector2 { X: x, Y: y }
}

pub struct Open {
    pub owner: HWND,
    pub proxy: EventLoopProxy<Event>,
    pub state: Value,
    /// Screen rectangle (device pixels) of the drawer.
    pub bounds: (i32, i32, i32, i32),
    pub scale: f32,
    pub dark: bool,
    pub accent: (u8, u8, u8),
}

pub fn is_open() -> bool {
    DRAWER.with(|s| s.try_borrow().map(|s| s.is_some()).unwrap_or(true))
}

fn fonts(lang_independent: &Option<IDWriteFactory>) -> HashMap<&'static str, Option<IDWriteTextFormat>> {
    let f = |size, weight, align| lang_independent.as_ref().and_then(|d| text_format(d, size, weight, align));
    let wrap = |align| {
        let f = f(12.5, DWRITE_FONT_WEIGHT_NORMAL, align);
        if let Some(f) = &f {
            unsafe {
                let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
                let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
            }
        }
        f
    };
    HashMap::from([
        ("head", f(22.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("title", f(13.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("small", f(12.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("day", f(12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("time", f(12.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_TRAILING)),
        ("button", f(13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("button_c", f(13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER)),
        ("center", f(15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER)),
        ("confirm", f(16.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("wrap", wrap(DWRITE_TEXT_ALIGNMENT_CENTER)),
        ("wrap_left", wrap(DWRITE_TEXT_ALIGNMENT_LEADING)),
    ])
}

pub fn open(o: Open) {
    if is_open() {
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
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW, CLASS, w!("Orbit history"), WS_POPUP | WS_CLIPCHILDREN, x, y, w.max(1), h.max(1), Some(o.owner), None, Some(module.into()), None) else {
            return;
        };
        let edit = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("EDIT"),
            w!(""),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32 | ES_LEFT as u32),
            0,
            0,
            10,
            10,
            Some(hwnd),
            None,
            Some(module.into()),
            None,
        )
        .unwrap_or_default();
        let _ = SetWindowSubclass(edit, Some(edit_proc), 32, 0);
        let px = (14.0 * scale).round() as i32;
        let font = CreateFontW(-px, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, (DEFAULT_PITCH.0 | FF_SWISS.0) as u32, w!("Segoe UI"));
        SendMessageW(edit, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        let lang = o.state["preferences"]["uiLanguage"].as_str().unwrap_or("en").to_string();
        let [_, field, ..] = colors(o.dark);
        let dw = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED).ok();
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
        let visits = visits(&o.state);
        let mut d = Drawer {
            hwnd,
            edit,
            owner: o.owner,
            proxy: o.proxy,
            items: Vec::new(),
            visits,
            query: String::new(),
            scroll: 0.0,
            confirm: false,
            hover: None,
            tracking: false,
            scale,
            dark: o.dark,
            accent: o.accent,
            stroke,
            factory,
            rt: None,
            fonts: fonts(&dw),
            icons: HashMap::new(),
            bitmaps: HashMap::new(),
            edit_font: font,
            edit_brush: CreateSolidBrush(colorref(field)),
            lang: lang.clone(),
        };
        d.refilter();
        d.place_edit();
        DRAWER.with(|c| *c.borrow_mut() = Some(d));
        CUE.with(|c| *c.borrow_mut() = tr(&lang, "Szukaj w historii…"));
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = crate::foreground30(hwnd);
        let _ = SetFocus(Some(edit));
        let _ = InvalidateRect(Some(edit), None, true);
        write_test();
    }
}

/// Follows the page area when the window moves or resizes.
pub fn place(bounds: (i32, i32, i32, i32), scale: f32) {
    let hwnd = with(|d| {
        d.scale = scale.max(0.5);
        d.hwnd
    });
    if let Some(hwnd) = hwnd {
        let (x, y, w, h) = bounds;
        unsafe {
            let _ = SetWindowPos(hwnd, None, x, y, w.max(1), h.max(1), SWP_NOACTIVATE | SWP_NOZORDER);
        }
        with(|d| {
            d.scroll = d.scroll.min(d.max_scroll());
            d.place_edit();
            unsafe {
                let _ = InvalidateRect(Some(d.hwnd), None, false);
            }
        });
        write_test();
    }
}

pub fn close() {
    let taken = DRAWER.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.take()));
    if let Some(d) = taken {
        unsafe {
            if GetForegroundWindow() == d.hwnd {
                let _ = crate::foreground30(d.owner);
            }
            let _ = DestroyWindow(d.hwnd);
            let _ = DeleteObject(d.edit_font.into());
            let _ = DeleteObject(d.edit_brush.into());
        }
        write_test();
    }
}

/// Keeps the list in step with the history (called on every state change).
pub fn sync(state: &Value) {
    let changed = with(|d| {
        let next = visits(state);
        if next == d.visits {
            return false;
        }
        d.visits = next;
        d.refilter();
        if d.visits.is_empty() {
            d.confirm = false;
            d.place_edit();
        }
        unsafe {
            let _ = InvalidateRect(Some(d.hwnd), None, false);
        }
        true
    });
    if changed == Some(true) {
        write_test();
    }
}

fn with<R>(f: impl FnOnce(&mut Drawer) -> R) -> Option<R> {
    DRAWER.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

fn send(proxy: &EventLoopProxy<Event>, action: &str, value: Value) {
    let _ = proxy.send_event(Event::ShortcutValue(action.into(), value));
}

fn set_confirm(on: bool) {
    with(|d| {
        d.confirm = on;
        d.hover = None;
        d.place_edit();
        unsafe {
            let _ = SetFocus(Some(if on { d.hwnd } else { d.edit }));
            let _ = InvalidateRect(Some(d.hwnd), None, false);
        }
    });
    write_test();
}

/// Runs what a click or key chose.
fn run(hit: Hit) {
    let Some((proxy, items, visits)) = with(|d| (d.proxy.clone(), d.items.clone(), d.visits.clone())) else { return };
    let visit = |i: usize| match items.get(i) {
        Some(Item::Visit(k)) => visits.get(*k).cloned(),
        _ => None,
    };
    match hit {
        Hit::Close => close(),
        Hit::Clear => set_confirm(true),
        Hit::Cancel => set_confirm(false),
        Hit::Accept => {
            send(&proxy, "history-clear", Value::Null);
            set_confirm(false);
        }
        Hit::Row(i) => {
            if let Some(v) = visit(i) {
                send(&proxy, "navigate", json!(v.url));
            }
        }
        Hit::Remove(i) => {
            if let Some(v) = visit(i) {
                send(&proxy, "history-remove", v.id);
            }
        }
    }
}

/// For end-to-end tests: the list in device pixels, next to the test profile.
fn write_test() {
    let Some(dir) = std::env::var_os("ORBIT_TEST_DATA") else { return };
    let path = std::path::PathBuf::from(dir).join("history30.json");
    let data = DRAWER.with(|s| {
        s.try_borrow().ok().and_then(|s| {
            s.as_ref().map(|d| {
                let sc = d.scale;
                let (w, h) = d.size();
                let tops = d.tops();
                let items: Vec<Value> = d
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(i, it)| {
                        let top = tops[*i] - d.scroll;
                        top >= HEAD && top + Drawer::item_h(it) <= h
                    })
                    .map(|(i, it)| {
                        let y = (tops[i] - d.scroll + Drawer::item_h(it) / 2.0) * sc;
                        match it {
                            Item::Day(label) => json!({"kind": "day", "text": label, "y": y}),
                            Item::Visit(k) => {
                                let v = &d.visits[*k];
                                json!({"kind": "visit", "title": v.title, "url": v.url, "id": v.id, "x": 120.0 * sc, "y": y, "removeX": (w - 34.0) * sc})
                            }
                        }
                    })
                    .collect();
                let (bx, bw) = d.clear_button();
                let mut hits = json!({"close": [(w - 32.0) * sc, 32.0 * sc], "clear": [(bx + bw / 2.0) * sc, 31.0 * sc]});
                for (hit, x, y, bw) in d.confirm_buttons() {
                    hits[if hit == Hit::Accept { "accept" } else { "cancel" }] = json!([(x + bw / 2.0) * sc, (y + 18.0) * sc]);
                }
                json!({"hwnd": d.hwnd.0 as usize, "edit": d.edit.0 as usize, "count": d.visits.len(), "shown": d.items.iter().filter(|i| matches!(i, Item::Visit(_))).count(),
                    "confirm": d.confirm, "items": items, "hits": hits})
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

unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    unsafe {
        match msg {
            WM_GETDLGCODE => LRESULT(DLGC_WANTALLKEYS as isize | DefSubclassProc(hwnd, msg, wparam, lparam).0),
            WM_CHAR if wparam.0 == 13 || wparam.0 == 27 => LRESULT(0), // no beep
            WM_PAINT if GetWindowTextLengthW(hwnd) == 0 => {
                // the hint in the empty field
                let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                if let Some(muted) = with(|d| colorref(colors(d.dark)[5])) {
                    let dc = GetDC(Some(hwnd));
                    let font = HFONT(SendMessageW(hwnd, WM_GETFONT, None, None).0 as *mut _);
                    let old = SelectObject(dc, font.into());
                    SetTextColor(dc, muted);
                    SetBkMode(dc, TRANSPARENT);
                    let mut text: Vec<u16> = CUE.with(|c| c.borrow().encode_utf16().collect());
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    rc.left += 2;
                    if !text.is_empty() {
                        DrawTextW(dc, &mut text, &mut rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                    }
                    SelectObject(dc, old);
                    ReleaseDC(Some(hwnd), dc);
                }
                r
            }
            WM_CHAR | WM_KEYUP => {
                let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                let _ = InvalidateRect(Some(hwnd), None, true);
                r
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                if let Some(parent) = with(|d| d.hwnd) {
                    let _ = InvalidateRect(Some(parent), None, false);
                }
                r
            }
            WM_KEYDOWN => {
                let key = VIRTUAL_KEY(wparam.0 as u16);
                match key {
                    VK_ESCAPE => {
                        close();
                        LRESULT(0)
                    }
                    VK_RETURN => {
                        // Enter opens the first match
                        let first = with(|d| d.items.iter().position(|i| matches!(i, Item::Visit(_)))).flatten();
                        if let Some(i) = first {
                            run(Hit::Row(i));
                        }
                        LRESULT(0)
                    }
                    _ if GetKeyState(VK_CONTROL.0 as i32) < 0 && key == VIRTUAL_KEY(b'A' as u16) => {
                        SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                        LRESULT(0)
                    }
                    _ => DefSubclassProc(hwnd, msg, wparam, lparam),
                }
            }
            _ => DefSubclassProc(hwnd, msg, wparam, lparam),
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
                let busy = match DRAWER.with(|s| s.try_borrow().map(|s| s.as_ref().is_some_and(|s| s.hwnd == hwnd))) {
                    Err(_) => true,
                    Ok(true) => with(|d| d.paint()).is_none(),
                    Ok(false) => false,
                };
                let _ = EndPaint(hwnd, &ps);
                if busy {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_CTLCOLOREDIT => {
                let c = with(|d| {
                    let [_, field, _, _, text, ..] = colors(d.dark);
                    (colorref(text), colorref(field), d.edit_brush)
                });
                match c {
                    Some((text, bg, brush)) => {
                        let hdc = HDC(wparam.0 as *mut _);
                        SetTextColor(hdc, text);
                        SetBkColor(hdc, bg);
                        LRESULT(brush.0 as isize)
                    }
                    None => DefWindowProcW(hwnd, msg, wparam, lparam),
                }
            }
            WM_COMMAND => {
                if ((wparam.0 >> 16) & 0xffff) as u32 == EN_CHANGE {
                    with(|d| {
                        let n = GetWindowTextLengthW(d.edit).max(0) as usize;
                        let mut buf = vec![0u16; n + 1];
                        let got = GetWindowTextW(d.edit, &mut buf).max(0) as usize;
                        d.query = String::from_utf16_lossy(&buf[..got]);
                        d.scroll = 0.0;
                        d.refilter();
                        let _ = InvalidateRect(Some(d.hwnd), None, false);
                    });
                    write_test();
                }
                LRESULT(0)
            }
            WM_KEYDOWN if wparam.0 == VK_ESCAPE.0 as usize => {
                // Esc on the confirmation (the field is hidden then)
                set_confirm(false);
                LRESULT(0)
            }
            WM_MOUSEMOVE | WM_MOUSELEAVE => {
                let (x, y) = at();
                with(|d| {
                    let hover = if msg == WM_MOUSELEAVE {
                        d.tracking = false;
                        None
                    } else {
                        if !d.tracking {
                            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                            let _ = TrackMouseEvent(&mut t);
                            d.tracking = true;
                        }
                        d.hit(x / d.scale, y / d.scale)
                    };
                    if hover != d.hover {
                        d.hover = hover;
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
                LRESULT(0)
            }
            WM_SETCURSOR if (lparam.0 & 0xffff) as u32 == HTCLIENT => {
                let hand = with(|d| d.hover.is_some()).unwrap_or(false);
                let _ = SetCursor(LoadCursorW(None, if hand { IDC_HAND } else { IDC_ARROW }).ok());
                LRESULT(1)
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) & 0xffff) as i16 as f32;
                with(|d| {
                    if !d.confirm {
                        d.scroll = (d.scroll - delta / 120.0 * ROW * 2.0).clamp(0.0, d.max_scroll());
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
                write_test();
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let (x, y) = at();
                if let Some(hit) = with(|d| d.hit(x / d.scale, y / d.scale)).flatten() {
                    run(hit);
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/* ------------------------------------------------------------------ engine */

impl crate::Engine {
    /// The drawer's place: the left of the page area, as wide as the web drawer.
    pub(crate) fn history_bounds30(&self) -> (i32, i32, i32, i32) {
        use wry::WebViewExtWindows;
        let scale = self.window.scale_factor();
        let size = self.window.inner_size().to_logical::<f64>(scale);
        let (x, y) = (self.rail(), self.height());
        let w = (size.width - x - 300.0).clamp(280.0, 360.0);
        let h = (size.height - y - self.shelf_height() - self.download_edge()).max(1.0);
        let root = unsafe { GetAncestor(self.chrome.hwnd(), GA_ROOT) };
        let mut p = windows::Win32::Foundation::POINT { x: (x * scale).round() as i32, y: (y * scale).round() as i32 };
        unsafe {
            let _ = ClientToScreen(root, &mut p);
        }
        (p.x, p.y, (w * scale).round() as i32, (h * scale).round() as i32)
    }

    /// Opens (or closes, when open) the native History drawer when the native
    /// frame is on; returns false to let the web drawer open instead.
    pub(crate) fn history30(&mut self) -> bool {
        if !self.menus30() || !crate::frame30::active() {
            return false;
        }
        if is_open() {
            close();
            return true;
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
            state: self.state_for("history"),
            bounds: self.history_bounds30(),
            scale: (self.window.scale_factor() * self.css23()) as f32,
            dark: self.dark() || self.incognito,
            accent: crate::frame30::accent_of(&self.store.preferences.accent),
        });
        true
    }

    /// Keeps the native History drawer at the left of the page area.
    pub(crate) fn layout_history30(&self) {
        if is_open() {
            place(self.history_bounds30(), (self.window.scale_factor() * self.css23()) as f32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visits_are_grouped_by_day_and_filtered() {
        let day = 86_400_000;
        let noon = 1_796_126_400_000; // 2026-12-01 12:00 UTC
        let state = json!({"favicons": {"https://news.test": "https://orbit.assets/memory/favicon-x?v=1"}, "history": [
            {"id": 3, "url": "https://news.test/a", "title": "Wiadomości dnia", "visitedAt": noon},
            {"id": 2, "url": "https://mail.example.com/", "title": "", "visitedAt": noon - 60_000},
            {"id": 1, "url": "https://news.test/b", "title": "Pogoda", "visitedAt": noon - 2 * day}
        ]});
        let v = visits(&state);
        assert_eq!(v[1].title, "mail.example.com");
        assert_eq!(v[0].icon.as_deref(), Some("https://orbit.assets/memory/favicon-x?v=1"));
        assert_eq!(v[1].icon, None);
        let all = items("pl", &v, "");
        assert!(matches!(&all[0], Item::Day(d) if d.contains("2026")));
        assert_eq!(all.iter().filter(|i| matches!(i, Item::Day(_))).count(), 2);
        assert_eq!(all.len(), 5);
        let some = items("pl", &v, "NEWS pogoda");
        assert_eq!(some.len(), 2);
        assert_eq!(some[1], Item::Visit(2));
        assert!(items("pl", &v, "nic-takiego").is_empty());
        assert!(day_label("pl", noon).contains("grudnia"), "{}", day_label("pl", noon));
        assert!(day_label("en", noon).contains("December"));
        assert!(time_label("pl", noon).contains(':'));
    }
}
