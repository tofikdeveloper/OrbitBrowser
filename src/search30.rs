//! Orbit 0.29 — native tab search (Ctrl+Shift+A and the tab strip's search
//! button). A popup window drawn by Rust with Direct2D, with a native text
//! field, instead of a web panel.
//!
//! Typing filters the open tabs by title and address; the arrow keys move the
//! selection, Enter switches to the tab, Delete (at the end of the text)
//! closes it, Esc or a click outside closes the search.

use crate::Event;
use crate::frame30::{build_path, rgb};
use crate::menu30::{rect, symbol, tr, wide};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute},
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::*,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{EM_GETSEL, EM_SETSEL, WM_MOUSELEAVE},
            Input::KeyboardAndMouse::*,
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, w},
};
use windows_numerics::Matrix3x2;
use winit::event_loop::EventLoopProxy;

/* ------------------------------------------------------------------- rows */

#[derive(Clone, Debug, PartialEq)]
pub struct TabRow {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub badges: Vec<String>,
    pub current: bool,
    pub internal: bool,
}

/// The open tabs as search rows, with the web list's badges.
pub fn rows(state: &Value) -> Vec<TabRow> {
    let lang = state["preferences"]["uiLanguage"].as_str().unwrap_or("en");
    let active = state["activeId"].as_u64();
    let playing = state["x18"]["media"]["playing"].as_bool().unwrap_or(false).then(|| state["x18"]["media"]["id"].as_u64()).flatten();
    state["tabs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let id = t["id"].as_u64()?;
            let url = t["url"].as_str().unwrap_or("").to_string();
            let flag = |k: &str| t[k].as_bool().unwrap_or(false);
            let mut badges = Vec::new();
            if playing == Some(id) {
                badges.push(tr(lang, "Odtwarza dźwięk"));
            }
            if flag("muted") {
                badges.push(tr(lang, "Wyciszona"));
            }
            if flag("pinned") {
                badges.push(tr(lang, "Przypięta"));
            }
            if flag("frozen") {
                badges.push(tr(lang, "Zamrożona"));
            } else if flag("discarded") || flag("sleeping") {
                badges.push(tr(lang, "Uśpiona"));
            }
            Some(TabRow {
                id,
                title: t["title"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or(&url).to_string(),
                internal: url.starts_with("orbit:"),
                url,
                badges,
                current: Some(id) == active,
            })
        })
        .collect()
}

/// Indexes of the rows whose title and address contain every word of the query.
pub fn filter(rows: &[TabRow], query: &str) -> Vec<usize> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    rows.iter()
        .enumerate()
        .filter(|(_, r)| {
            let hay = format!("{} {}", r.title, r.url).to_lowercase();
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .map(|(i, _)| i)
        .collect()
}

pub(crate) fn short_url(u: &str) -> &str {
    let u = u.strip_prefix("https://").or_else(|| u.strip_prefix("http://")).unwrap_or(u);
    u.strip_prefix("www.").unwrap_or(u)
}

/* ----------------------------------------------------------------- window */

const CLASS: PCWSTR = w!("OrbitSearch30");
const HEAD: f32 = 84.0;
const ROW: f32 = 52.0;
const VISIBLE: usize = 9;
const CLOSE_W: f32 = 44.0;

struct Search {
    hwnd: HWND,
    edit: HWND,
    proxy: EventLoopProxy<Event>,
    lang: String,
    rows: Vec<TabRow>,
    shown: Vec<usize>,
    query: String,
    sel: usize,
    scroll: usize,
    hover: Option<(usize, bool)>,
    tracking: bool,
    width: f32,
    scale: f32,
    dark: bool,
    accent: (u8, u8, u8),
    factory: ID2D1Factory,
    rt: Option<ID2D1HwndRenderTarget>,
    stroke: Option<ID2D1StrokeStyle>,
    title_font: Option<IDWriteTextFormat>,
    sub_font: Option<IDWriteTextFormat>,
    badge_font: Option<IDWriteTextFormat>,
    icons: HashMap<&'static str, Option<ID2D1PathGeometry>>,
    edit_font: HFONT,
    edit_brush: HBRUSH,
}

thread_local! {
    static SEARCH: RefCell<Option<Search>> = const { RefCell::new(None) };
    static CLOSED: Cell<Option<Instant>> = const { Cell::new(None) };
    static CUE: RefCell<String> = const { RefCell::new(String::new()) };
}

fn height(shown: usize) -> f32 {
    HEAD + shown.clamp(1, VISIBLE) as f32 * ROW + 10.0
}

/// The row under a point (window pixels / scale) and whether it is the close button.
fn row_at(s: &Search, x: f32, y: f32) -> Option<(usize, bool)> {
    if y < HEAD {
        return None;
    }
    let k = ((y - HEAD) / ROW).floor() as usize;
    if k >= VISIBLE {
        return None;
    }
    let i = s.scroll + k;
    (i < s.shown.len()).then_some((i, x >= s.width - 12.0 - CLOSE_W))
}

pub(crate) fn colors(dark: bool) -> [D2D1_COLOR_F; 7] {
    // bg, field, hover, selected, text, muted, line
    if dark {
        [rgb(0x24, 0x26, 0x2b), rgb(0x1b, 0x1d, 0x21), rgb(0x2e, 0x31, 0x38), rgb(0x35, 0x39, 0x42), rgb(0xe6, 0xe9, 0xf0), rgb(0x8d, 0x94, 0xa1), rgb(0x3a, 0x3d, 0x45)]
    } else {
        [rgb(0xff, 0xff, 0xff), rgb(0xf0, 0xf2, 0xf6), rgb(0xf3, 0xf5, 0xf9), rgb(0xe6, 0xeb, 0xf4), rgb(0x27, 0x2c, 0x38), rgb(0x7c, 0x87, 0x9b), rgb(0xdd, 0xe1, 0xe8)]
    }
}

pub(crate) fn colorref(c: D2D1_COLOR_F) -> COLORREF {
    COLORREF((c.r * 255.0) as u32 | ((c.g * 255.0) as u32) << 8 | ((c.b * 255.0) as u32) << 16)
}

pub(crate) fn text_format(dw: &IDWriteFactory, size: f32, weight: DWRITE_FONT_WEIGHT, align: DWRITE_TEXT_ALIGNMENT) -> Option<IDWriteTextFormat> {
    unsafe {
        let f = dw.CreateTextFormat(w!("Segoe UI"), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("")).ok()?;
        let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        let _ = f.SetTextAlignment(align);
        if let Ok(sign) = dw.CreateEllipsisTrimmingSign(&f) {
            let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
            let _ = f.SetTrimming(&trimming, &sign);
        }
        Some(f)
    }
}

impl Search {
    fn icon(&mut self, name: &'static str) -> Option<ID2D1PathGeometry> {
        if !self.icons.contains_key(name) {
            // the frame's own drawing of these icons matches its look
            let src = if matches!(name, "search" | "orbit") { Some(crate::frame30::icon_source(name)) } else { symbol(name) };
            let geo = src.and_then(|d| build_path(&self.factory, d));
            self.icons.insert(name, geo);
        }
        self.icons.get(name).cloned().flatten()
    }

    fn refilter(&mut self) {
        let keep = self.shown.get(self.sel).map(|&i| self.rows[i].id);
        self.shown = filter(&self.rows, &self.query);
        self.sel = keep.and_then(|id| self.shown.iter().position(|&i| self.rows[i].id == id)).unwrap_or(0);
        self.keep_visible();
    }

    fn keep_visible(&mut self) {
        let n = self.shown.len();
        self.sel = self.sel.min(n.saturating_sub(1));
        if self.sel < self.scroll {
            self.scroll = self.sel;
        } else if self.sel >= self.scroll + VISIBLE {
            self.scroll = self.sel + 1 - VISIBLE;
        }
        self.scroll = self.scroll.min(n.saturating_sub(VISIBLE));
    }

    /// Resizes the window to the rows and places the text field.
    fn place(&self) {
        unsafe {
            let mut r = RECT::default();
            let _ = GetWindowRect(self.hwnd, &mut r);
            let h = (height(self.shown.len()) * self.scale).round() as i32;
            let _ = SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, h, SWP_NOACTIVATE | SWP_NOZORDER);
            let s = self.scale;
            let _ = MoveWindow(self.edit, (46.0 * s) as i32, (21.0 * s) as i32, ((self.width - 46.0 - 70.0) * s) as i32, (22.0 * s) as i32, true);
            let _ = InvalidateRect(Some(self.hwnd), None, false);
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
            rt.BeginDraw();
            rt.Clear(Some(&bg));
            let brush = |c| rt.CreateSolidColorBrush(&c, None).ok();
            let (Some(field_b), Some(hover_b), Some(sel_b), Some(text_b), Some(muted_b), Some(line_b), Some(accent_b)) =
                (brush(field), brush(hover), brush(sel), brush(text), brush(muted), brush(line), brush(accent))
            else {
                let _ = rt.EndDraw(None, None);
                return;
            };
            let w = self.width;
            let draw = |s: &str, f: &Option<IDWriteTextFormat>, r: D2D_RECT_F, b: &ID2D1SolidColorBrush| {
                if let Some(f) = f {
                    rt.DrawText(&wide(s), f, &r, b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
            };
            // search field
            let rr = D2D1_ROUNDED_RECT { rect: rect(12.0, 12.0, w - 24.0, 40.0), radiusX: 10.0, radiusY: 10.0 };
            rt.FillRoundedRectangle(&rr, &field_b);
            rt.DrawRoundedRectangle(&rr, &accent_b, 1.2, None);
            if let Some(geo) = self.icon("search") {
                rt.SetTransform(&(Matrix3x2::scale(18.0 / 24.0, 18.0 / 24.0) * Matrix3x2::translation(22.0, 23.0)));
                rt.DrawGeometry(&geo, &muted_b, 1.8, self.stroke.as_ref());
                rt.SetTransform(&Matrix3x2::identity());
            }
            let kbd = D2D1_ROUNDED_RECT { rect: rect(w - 62.0, 22.0, 38.0, 20.0), radiusX: 5.0, radiusY: 5.0 };
            rt.DrawRoundedRectangle(&kbd, &line_b, 1.0, None);
            draw("Esc", &self.badge_font, rect(w - 62.0, 22.0, 38.0, 20.0), &muted_b);
            let count = format!("{}: {}", tr(&self.lang, "Otwarte karty"), self.rows.len());
            draw(&count, &self.sub_font, rect(16.0, 58.0, w - 32.0, 22.0), &muted_b);
            // rows
            if self.shown.is_empty() {
                draw(&tr(&self.lang, "Brak pasujących kart."), &self.title_font, rect(16.0, HEAD, w - 32.0, ROW), &muted_b);
            }
            let end = (self.scroll + VISIBLE).min(self.shown.len());
            for k in self.scroll..end {
                let r = self.rows[self.shown[k]].clone();
                let top = HEAD + (k - self.scroll) as f32 * ROW;
                let selected = k == self.sel;
                let lit = self.hover.map(|h| h.0) == Some(k);
                if selected || lit {
                    let rr = D2D1_ROUNDED_RECT { rect: rect(8.0, top + 2.0, w - 16.0, ROW - 4.0), radiusX: 9.0, radiusY: 9.0 };
                    rt.FillRoundedRectangle(&rr, if selected { &sel_b } else { &hover_b });
                }
                if selected {
                    let rr = D2D1_ROUNDED_RECT { rect: rect(8.0, top + 14.0, 3.0, ROW - 28.0), radiusX: 1.5, radiusY: 1.5 };
                    rt.FillRoundedRectangle(&rr, &accent_b);
                }
                let name = if r.internal { "orbit" } else { "globe" };
                if let Some(geo) = self.icon(name) {
                    rt.SetTransform(&(Matrix3x2::scale(18.0 / 24.0, 18.0 / 24.0) * Matrix3x2::translation(22.0, top + (ROW - 18.0) / 2.0)));
                    rt.DrawGeometry(&geo, if r.internal { &accent_b } else { &muted_b }, 1.8, self.stroke.as_ref());
                    rt.SetTransform(&Matrix3x2::identity());
                }
                let mut badges = r.badges.clone();
                if r.current {
                    badges.push(tr(&self.lang, "Bieżąca"));
                }
                let badge = badges.join(" · ");
                let badge_w = if badge.is_empty() { 0.0 } else { (badge.chars().count() as f32 * 6.6 + 12.0).min(190.0) };
                let tw = (w - 54.0 - CLOSE_W - 16.0 - badge_w).max(60.0);
                draw(&r.title, &self.title_font, rect(54.0, top + 6.0, tw, 21.0), &text_b);
                draw(short_url(&r.url), &self.sub_font, rect(54.0, top + 26.0, tw, 18.0), &muted_b);
                if badge_w > 0.0 {
                    draw(&badge, &self.badge_font, rect(w - 12.0 - CLOSE_W - badge_w, top, badge_w, ROW), if r.current { &accent_b } else { &muted_b });
                }
                // close button
                let cx = w - 12.0 - CLOSE_W + 8.0;
                if self.hover == Some((k, true)) {
                    let rr = D2D1_ROUNDED_RECT { rect: rect(cx, top + 10.0, 32.0, 32.0), radiusX: 8.0, radiusY: 8.0 };
                    rt.FillRoundedRectangle(&rr, &hover_b);
                }
                if lit || selected {
                    if let Some(geo) = self.icon("close") {
                        rt.SetTransform(&(Matrix3x2::scale(14.0 / 24.0, 14.0 / 24.0) * Matrix3x2::translation(cx + 9.0, top + 19.0)));
                        rt.DrawGeometry(&geo, &muted_b, 1.9, self.stroke.as_ref());
                        rt.SetTransform(&Matrix3x2::identity());
                    }
                }
            }
            let h = (rc.bottom - rc.top) as f32 / self.scale;
            rt.DrawRectangle(&rect(0.5, 0.5, w - 1.0, h - 1.0), &line_b, 1.0, None);
            if rt.EndDraw(None, None).is_err() {
                self.rt = None;
            }
        }
    }
}

pub struct Open {
    pub owner: HWND,
    pub proxy: EventLoopProxy<Event>,
    pub state: Value,
    /// Screen position (device pixels) of the top-left corner, and the width.
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub scale: f32,
    pub dark: bool,
    pub accent: (u8, u8, u8),
}

pub fn is_open() -> bool {
    SEARCH.with(|s| s.try_borrow().map(|s| s.is_some()).unwrap_or(true))
}

/// True right after the search closed (a click on its button closes it first).
pub fn just_closed() -> bool {
    CLOSED.with(|c| c.get()).is_some_and(|t| t.elapsed() < Duration::from_millis(350))
}

pub fn open(o: Open) {
    if is_open() {
        return;
    }
    let scale = o.scale.max(0.5);
    let rows = rows(&o.state);
    let shown: Vec<usize> = (0..rows.len()).collect();
    let sel = rows.iter().position(|r| r.current).unwrap_or(0);
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class = WNDCLASSW {
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(wndproc),
            hInstance: module.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&class);
        let Ok(factory) = D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) else { return };
        let h = (height(shown.len()) * scale).round() as i32;
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW, CLASS, w!("Orbit tab search"), WS_POPUP | WS_CLIPCHILDREN, o.x, o.y, o.w, h, Some(o.owner), None, Some(module.into()), None) else {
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
        let _ = SetWindowSubclass(edit, Some(edit_proc), 30, 0);
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as _, std::mem::size_of_val(&corner) as u32);
        let px = (14.0 * scale).round() as i32;
        let font = CreateFontW(-px, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, (DEFAULT_PITCH.0 | FF_SWISS.0) as u32, w!("Segoe UI"));
        SendMessageW(edit, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        let lang = o.state["preferences"]["uiLanguage"].as_str().unwrap_or("en").to_string();
        let [_, field, ..] = colors(o.dark);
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
        let mut s = Search {
            hwnd,
            edit,
            proxy: o.proxy,
            lang,
            rows,
            shown,
            query: String::new(),
            sel,
            scroll: 0,
            hover: None,
            tracking: false,
            width: o.w as f32 / scale,
            scale,
            dark: o.dark,
            accent: o.accent,
            stroke,
            factory,
            rt: None,
            title_font: f(13.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING),
            sub_font: f(11.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING),
            badge_font: f(11.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER),
            icons: HashMap::new(),
            edit_font: font,
            edit_brush: CreateSolidBrush(colorref(field)),
        };
        s.keep_visible();
        s.place();
        SEARCH.with(|c| *c.borrow_mut() = Some(s));
        CUE.with(|c| *c.borrow_mut() = tr(&o.state["preferences"]["uiLanguage"].as_str().unwrap_or("en"), "Szukaj w otwartych kartach"));
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = InvalidateRect(Some(edit), None, true);
        let _ = crate::foreground30(hwnd);
        let _ = SetFocus(Some(edit));
        write_test();
    }
}

pub fn close() {
    let taken = SEARCH.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.take()));
    if let Some(s) = taken {
        CLOSED.with(|c| c.set(Some(Instant::now())));
        unsafe {
            let _ = DestroyWindow(s.hwnd);
            let _ = DeleteObject(s.edit_font.into());
            let _ = DeleteObject(s.edit_brush.into());
        }
        write_test();
    }
}

/// Keeps the list in step with the tabs (called on every state change).
pub fn sync(state: &Value) {
    let hwnd = SEARCH.with(|s| {
        let mut s = s.try_borrow_mut().ok()?;
        let s = s.as_mut()?;
        let next = rows(state);
        if next == s.rows {
            return None;
        }
        s.rows = next;
        s.refilter();
        s.place();
        Some(s.hwnd)
    });
    if hwnd.is_some() {
        write_test();
    }
}

fn send(proxy: &EventLoopProxy<Event>, action: &str, value: Value) {
    let _ = proxy.send_event(Event::ShortcutValue(action.into(), value));
}

/// Switches to the selected tab, or closes it; returns what was sent.
fn act(pick: bool) {
    let out = SEARCH.with(|s| {
        let s = s.try_borrow().ok()?;
        let s = s.as_ref()?;
        let row = &s.rows[*s.shown.get(s.sel)?];
        Some((s.proxy.clone(), row.id))
    });
    if let Some((proxy, id)) = out {
        if pick {
            send(&proxy, "tab-search-pick", json!(id));
            close();
        } else {
            send(&proxy, "close-tab", json!(id));
        }
    }
}

fn with<R>(f: impl FnOnce(&mut Search) -> R) -> Option<R> {
    SEARCH.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

/// For end-to-end tests: the rows in device pixels, next to the test profile.
fn write_test() {
    let Some(dir) = std::env::var_os("ORBIT_TEST_DATA") else { return };
    let path = std::path::PathBuf::from(dir).join("search30.json");
    let data = SEARCH.with(|s| {
        s.try_borrow().ok().and_then(|s| {
            s.as_ref().map(|s| {
                let end = (s.scroll + VISIBLE).min(s.shown.len());
                let rows: Vec<Value> = (s.scroll..end)
                    .map(|k| {
                        let r = &s.rows[s.shown[k]];
                        let y = (HEAD + (k - s.scroll) as f32 * ROW + ROW / 2.0) * s.scale;
                        json!({"id": r.id, "title": r.title, "current": r.current, "x": 120.0 * s.scale, "y": y, "closeX": (s.width - 12.0 - CLOSE_W / 2.0) * s.scale})
                    })
                    .collect();
                json!({"hwnd": s.hwnd.0 as usize, "edit": s.edit.0 as usize, "selected": s.sel, "count": s.rows.len(), "rows": rows})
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
                let muted = with(|s| colorref(colors(s.dark)[5]));
                if let Some(muted) = muted {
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
                // repaint so the hint goes away or comes back
                let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                let _ = InvalidateRect(Some(hwnd), None, true);
                r
            }
            WM_KEYDOWN => {
                let key = VIRTUAL_KEY(wparam.0 as u16);
                match key {
                    VK_DOWN | VK_UP | VK_NEXT | VK_PRIOR => {
                        with(|s| {
                            let n = s.shown.len();
                            if n > 0 {
                                s.sel = match key {
                                    VK_DOWN => (s.sel + 1) % n,
                                    VK_UP => (s.sel + n - 1) % n,
                                    VK_NEXT => (s.sel + VISIBLE).min(n - 1),
                                    _ => s.sel.saturating_sub(VISIBLE),
                                };
                                s.keep_visible();
                                let _ = InvalidateRect(Some(s.hwnd), None, false);
                            }
                        });
                        write_test();
                        LRESULT(0)
                    }
                    VK_RETURN => {
                        act(true);
                        LRESULT(0)
                    }
                    VK_ESCAPE => {
                        close();
                        LRESULT(0)
                    }
                    VK_DELETE => {
                        // Delete at the end of the text closes the selected tab
                        let mut end = 0u32;
                        SendMessageW(hwnd, EM_GETSEL, None, Some(LPARAM(&mut end as *mut u32 as isize)));
                        if end as i32 >= GetWindowTextLengthW(hwnd) {
                            act(false);
                            LRESULT(0)
                        } else {
                            DefSubclassProc(hwnd, msg, wparam, lparam)
                        }
                    }
                    _ if GetKeyState(VK_CONTROL.0 as i32) < 0 && key == VIRTUAL_KEY(b'A' as u16) => {
                        if GetKeyState(VK_SHIFT.0 as i32) < 0 {
                            close();
                        } else {
                            SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                        }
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
        let mine = || SEARCH.with(|s| s.try_borrow().ok().and_then(|s| s.as_ref().map(|s| s.hwnd == hwnd))).unwrap_or(false);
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
                let busy = match SEARCH.with(|s| s.try_borrow().map(|s| s.as_ref().is_some_and(|s| s.hwnd == hwnd))) {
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
            WM_CTLCOLOREDIT => {
                let colors = with(|s| {
                    let [_, field, _, _, text, ..] = colors(s.dark);
                    (colorref(text), colorref(field), s.edit_brush)
                });
                match colors {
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
                let code = ((wparam.0 >> 16) & 0xffff) as u32;
                if code == EN_CHANGE {
                    with(|s| {
                        let n = GetWindowTextLengthW(s.edit).max(0) as usize;
                        let mut buf = vec![0u16; n + 1];
                        let got = GetWindowTextW(s.edit, &mut buf).max(0) as usize;
                        s.query = String::from_utf16_lossy(&buf[..got]);
                        s.sel = 0;
                        s.scroll = 0;
                        s.shown = filter(&s.rows, &s.query);
                        s.place();
                    });
                    write_test();
                }
                LRESULT(0)
            }
            WM_ACTIVATE => {
                if (wparam.0 & 0xffff) as u32 == WA_INACTIVE {
                    // close after this message, not inside it
                    let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                if mine() {
                    close();
                } else {
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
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
                        row_at(s, x / s.scale, y / s.scale)
                    };
                    if hover != s.hover {
                        s.hover = hover;
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) & 0xffff) as i16;
                with(|s| {
                    let max = s.shown.len().saturating_sub(VISIBLE);
                    s.scroll = if delta < 0 { (s.scroll + 1).min(max) } else { s.scroll.saturating_sub(1) };
                    let _ = InvalidateRect(Some(hwnd), None, false);
                });
                write_test();
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let (x, y) = at();
                let hit = with(|s| {
                    let hit = row_at(s, x / s.scale, y / s.scale);
                    if let Some((i, _)) = hit {
                        s.sel = i;
                    }
                    hit
                })
                .flatten();
                if let Some((_, close_it)) = hit {
                    act(!close_it);
                }
                write_test();
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                with(|s| {
                    let _ = SetFocus(Some(s.edit));
                });
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/* ------------------------------------------------------------------ engine */

impl crate::Engine {
    /// Opens or closes the native tab search, centered under the toolbar.
    pub(crate) fn tab_search30(&mut self) {
        if is_open() {
            close();
            return;
        }
        if just_closed() {
            return;
        }
        self.close_app();
        let root = {
            use wry::WebViewExtWindows;
            unsafe { GetAncestor(self.chrome.hwnd(), GA_ROOT) }
        };
        let scale = self.window.scale_factor() * self.css23();
        let size = self.window.inner_size();
        let logical_w = size.width as f64 / scale;
        let width = 600.0_f64.min(logical_w - 24.0).max(280.0);
        let mut p = POINT { x: (((logical_w - width) / 2.0) * scale).round() as i32, y: (56.0 * scale).round() as i32 };
        unsafe {
            let _ = ClientToScreen(root, &mut p);
        }
        open(Open {
            owner: root,
            proxy: self.proxy.clone(),
            state: self.shell_state(),
            x: p.x,
            y: p.y,
            w: (width * scale).round() as i32,
            scale: scale as f32,
            dark: self.dark() || self.incognito,
            accent: crate::frame30::accent_of(&self.store.preferences.accent),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_are_filtered_by_every_word() {
        let state = json!({"activeId": 2, "preferences": {"uiLanguage": "pl"}, "x18": {"media": {"playing": true, "id": 3}},
            "tabs": [
                {"id": 1, "title": "Poczta — Skrzynka", "url": "https://mail.example.com/inbox", "pinned": true},
                {"id": 2, "title": "", "url": "https://www.news.test/a"},
                {"id": 3, "title": "Muzyka", "url": "https://music.test/", "muted": true, "sleeping": true}
            ]});
        let r = rows(&state);
        assert_eq!(r[0].badges, vec!["Przypięta"]);
        assert_eq!(r[1].title, "https://www.news.test/a");
        assert!(r[1].current);
        assert_eq!(r[2].badges, vec!["Odtwarza dźwięk", "Wyciszona", "Uśpiona"]);
        assert_eq!(filter(&r, ""), vec![0, 1, 2]);
        assert_eq!(filter(&r, "POCZTA inbox"), vec![0]);
        assert_eq!(filter(&r, "test"), vec![1, 2]);
        assert!(filter(&r, "poczta muzyka").is_empty());
        assert_eq!(short_url("https://www.news.test/a"), "news.test/a");
        assert_eq!(height(0), height(1));
        assert_eq!(height(20), HEAD + VISIBLE as f32 * ROW + 10.0);
    }
}
