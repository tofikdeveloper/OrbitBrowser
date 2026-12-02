//! Orbit 0.29 — native Bookmarks drawer (Ctrl+Shift+O, orbit://bookmarks). A
//! window drawn by Rust with Direct2D at the left of the page area, with a
//! native search field, instead of the web drawer.
//!
//! Bookmarks are grouped in folders that fold and unfold (searching shows
//! every match), open with a click, are removed with the bin, and the whole
//! set can be exported to an HTML file with the engine's own export.

use crate::Event;
use crate::bookmark30::display_folder;
use crate::frame30::{build_path, decode_bitmap, rgb};
use crate::menu30::{rect, symbol, tr, wide};
use crate::search30::{colorref, colors, text_format};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
};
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

/* -------------------------------------------------------------------- marks */

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub title: String,
    pub url: String,
    pub folder: String,
    pub icon: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// A folder header: stored path, how many bookmarks match, unfolded or not.
    Folder { name: String, count: usize, open: bool },
    Mark(usize),
}

/// The bookmarks with the favicons Orbit already keeps.
pub fn marks(state: &Value) -> Vec<Mark> {
    let icons = &state["favicons"];
    state["bookmarks"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|b| {
            let url = b["url"].as_str().unwrap_or("").to_string();
            let icon = crate::favicons::origin(&url).and_then(|o| icons[o.as_str()].as_str().map(str::to_string));
            Mark {
                title: b["title"].as_str().filter(|t| !t.trim().is_empty()).unwrap_or(&url).to_string(),
                folder: b["folder"].as_str().filter(|f| !f.is_empty()).unwrap_or("Pasek zakładek").to_string(),
                url,
                icon,
            }
        })
        .collect()
}

/// The list to draw: folders in the order they first appear, each followed
/// by its matching bookmarks unless folded. A search unfolds every folder.
pub fn items(marks: &[Mark], query: &str, folded: &HashSet<String>) -> Vec<Item> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let mut order: Vec<&str> = Vec::new();
    let mut groups: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, m) in marks.iter().enumerate() {
        let hay = format!("{} {}", m.title, m.url).to_lowercase();
        if !words.iter().all(|w| hay.contains(w.as_str())) {
            continue;
        }
        if !groups.contains_key(m.folder.as_str()) {
            order.push(&m.folder);
        }
        groups.entry(&m.folder).or_default().push(i);
    }
    let mut out = Vec::new();
    for name in order {
        let list = &groups[name];
        let open = !words.is_empty() || !folded.contains(name);
        out.push(Item::Folder { name: name.to_string(), count: list.len(), open });
        if open {
            out.extend(list.iter().map(|&i| Item::Mark(i)));
        }
    }
    out
}

/* ------------------------------------------------------------------ window */

const CLASS: PCWSTR = w!("OrbitBookmarks30");
const HEAD: f32 = 124.0;
const FOLDER_H: f32 = 42.0;
const ROW: f32 = 50.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Close,
    Export,
    Folder(usize),
    Row(usize),
    Remove(usize),
}

struct Drawer {
    hwnd: HWND,
    edit: HWND,
    owner: HWND,
    proxy: EventLoopProxy<Event>,
    lang: String,
    marks: Vec<Mark>,
    items: Vec<Item>,
    folded: HashSet<String>,
    query: String,
    scroll: f32,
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
    /// Folded folders, kept while Orbit runs (like the web drawer).
    static FOLDED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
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
            Item::Folder { .. } => FOLDER_H,
            Item::Mark(_) => ROW,
        }
    }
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
        (HEAD + total + 56.0 - h).max(0.0)
    }
    fn export_button(&self) -> (f32, f32) {
        let (w, _) = self.size();
        let bw = tr(&self.lang, "Eksportuj do HTML").chars().count() as f32 * 7.0 + 44.0;
        (w - 56.0 - bw, bw)
    }
    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        let (w, _) = self.size();
        if (14.0..50.0).contains(&y) && (w - 50.0..w - 14.0).contains(&x) {
            return Some(Hit::Close);
        }
        let (bx, bw) = self.export_button();
        if (14.0..48.0).contains(&y) && (bx..bx + bw).contains(&x) && !self.marks.is_empty() {
            return Some(Hit::Export);
        }
        if y < HEAD || !(8.0..w - 8.0).contains(&x) {
            return None;
        }
        let tops = self.tops();
        self.items.iter().enumerate().find_map(|(i, it)| {
            let top = tops[i] - self.scroll;
            (top..top + Self::item_h(it)).contains(&y).then(|| match it {
                Item::Folder { .. } => Hit::Folder(i),
                Item::Mark(_) if x >= w - 52.0 => Hit::Remove(i),
                Item::Mark(_) => Hit::Row(i),
            })
        })
    }

    fn icon(&mut self, name: &'static str) -> Option<ID2D1PathGeometry> {
        if !self.icons.contains_key(name) {
            let src = match name {
                "close" | "star" | "search" | "download" => Some(crate::frame30::icon_source(name)),
                "chevron" => Some("M9 6l6 6-6 6"),
                "chevron-down" => Some("M6 9l6 6 6-6"),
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
        self.items = items(&self.marks, &self.query, &self.folded);
        self.scroll = self.scroll.min(self.max_scroll());
    }

    fn place_edit(&self) {
        let (w, _) = self.size();
        let s = self.scale;
        unsafe {
            let _ = MoveWindow(self.edit, (46.0 * s) as i32, (85.0 * s) as i32, ((w - 46.0 - 28.0) * s) as i32, (20.0 * s) as i32, true);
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
            let (Some(bg_b), Some(field_b), Some(hover_b), Some(sel_b), Some(text_b), Some(muted_b), Some(line_b), Some(accent_b)) =
                (brush(bg), brush(field), brush(hover), brush(sel), brush(text), brush(muted), brush(line), brush(accent))
            else {
                let _ = rt.EndDraw(None, None);
                return;
            };
            let draw = |s: &str, f: Option<IDWriteTextFormat>, r: D2D_RECT_F, b: &ID2D1SolidColorBrush| {
                if let Some(f) = f {
                    rt.DrawText(&wide(s), &f, &r, b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
            };
            let stroke = self.stroke.clone();
            let glyph = |s: &mut Self, name: &'static str, m: Matrix3x2, b: &ID2D1SolidColorBrush| {
                if let Some(geo) = s.icon(name) {
                    rt.SetTransform(&m);
                    rt.DrawGeometry(&geo, b, 1.8, stroke.as_ref());
                    rt.SetTransform(&Matrix3x2::identity());
                }
            };
            let at = |x: f32, y: f32, size: f32| Matrix3x2::scale(size / 24.0, size / 24.0) * Matrix3x2::translation(x, y);
            let lang = self.lang.clone();
            let (w, h) = self.size();
            // list
            if self.items.is_empty() {
                let searching = !self.query.trim().is_empty();
                let title = if searching { "Nie ma takiej zakładki." } else { "Miejsce na Twoje ulubione strony." };
                let circle = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: w / 2.0, Y: HEAD + 52.0 }, radiusX: 26.0, radiusY: 26.0 };
                rt.FillEllipse(&circle, &field_b);
                glyph(self, "star", at(w / 2.0 - 11.0, HEAD + 41.0, 22.0), &accent_b);
                draw(&tr(&lang, title), self.font("center"), rect(16.0, HEAD + 90.0, w - 32.0, 24.0), &text_b);
                draw(&tr(&lang, "Dodaj pierwszą zakładkę gwiazdką na pasku adresu."), self.font("wrap"), rect(24.0, HEAD + 116.0, w - 48.0, 60.0), &muted_b);
            }
            let tops = self.tops();
            for (i, it) in self.items.clone().iter().enumerate() {
                let top = tops[i] - self.scroll;
                if top > h || top + Self::item_h(it) < HEAD - 50.0 {
                    continue;
                }
                let lit = matches!(self.hover, Some(Hit::Row(j) | Hit::Remove(j) | Hit::Folder(j)) if j == i);
                match it {
                    Item::Folder { name, count, open } => {
                        if lit {
                            let rr = D2D1_ROUNDED_RECT { rect: rect(8.0, top + 3.0, w - 16.0, FOLDER_H - 6.0), radiusX: 9.0, radiusY: 9.0 };
                            rt.FillRoundedRectangle(&rr, &hover_b);
                        }
                        // the chevron points down when the folder is open
                        glyph(self, if *open { "chevron-down" } else { "chevron" }, at(16.0, top + 14.0, 14.0), &muted_b);
                        glyph(self, "folder", at(36.0, top + 12.0, 18.0), &accent_b);
                        draw(&display_folder(&lang, name), self.font("folder"), rect(62.0, top, w - 62.0 - 56.0, FOLDER_H), &text_b);
                        let badge = count.to_string();
                        let bw = badge.len() as f32 * 7.0 + 14.0;
                        let rr = D2D1_ROUNDED_RECT { rect: rect(w - 20.0 - bw, top + 11.0, bw, 20.0), radiusX: 10.0, radiusY: 10.0 };
                        rt.FillRoundedRectangle(&rr, &sel_b);
                        draw(&badge, self.font("badge"), rect(w - 20.0 - bw, top + 11.0, bw, 20.0), &muted_b);
                    }
                    Item::Mark(k) => {
                        let m = self.marks[*k].clone();
                        if lit {
                            let rr = D2D1_ROUNDED_RECT { rect: rect(8.0, top + 2.0, w - 16.0, ROW - 4.0), radiusX: 9.0, radiusY: 9.0 };
                            rt.FillRoundedRectangle(&rr, &hover_b);
                        }
                        match m.icon.as_deref().and_then(|u| self.bitmap(&rt, u)) {
                            Some(b) => rt.DrawBitmap(&b, Some(&rect(38.0, top + 17.0, 16.0, 16.0)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None),
                            None => glyph(self, "star", at(37.0, top + 16.0, 18.0), &muted_b),
                        }
                        let tw = w - 66.0 - if lit { 56.0 } else { 18.0 };
                        draw(&m.title, self.font("title"), rect(66.0, top + 6.0, tw, 20.0), &text_b);
                        let short = crate::search30::short_url(&m.url).to_string();
                        draw(&short, self.font("small"), rect(66.0, top + 26.0, tw, 17.0), &muted_b);
                        if lit {
                            if self.hover == Some(Hit::Remove(i)) {
                                let rr = D2D1_ROUNDED_RECT { rect: rect(w - 50.0, top + 9.0, 32.0, 32.0), radiusX: 8.0, radiusY: 8.0 };
                                rt.FillRoundedRectangle(&rr, &sel_b);
                            }
                            glyph(self, "trash", at(w - 43.0, top + 16.0, 18.0), &muted_b);
                        }
                    }
                }
            }
            if !self.items.is_empty() {
                let end = tops.last().copied().unwrap_or(HEAD) + self.items.last().map(Self::item_h).unwrap_or(0.0) - self.scroll + 10.0;
                draw(&tr(&lang, "Dodaj stronę do zakładek gwiazdką na pasku adresu lub skrótem Ctrl+D."), self.font("wrap_left"), rect(20.0, end, w - 40.0, 40.0), &muted_b);
            }
            // header
            rt.FillRectangle(&rect(0.0, 0.0, w, HEAD), &bg_b);
            draw(&tr(&lang, "Zakładki"), self.font("head"), rect(20.0, 14.0, w - 220.0, 34.0), &text_b);
            let count = tr(&lang, "{0} zakładek").replace("{0}", &self.marks.len().to_string());
            draw(&count, self.font("small"), rect(20.0, 48.0, w - 40.0, 18.0), &muted_b);
            if !self.marks.is_empty() {
                let (bx, bw) = self.export_button();
                let rr = D2D1_ROUNDED_RECT { rect: rect(bx, 14.0, bw, 34.0), radiusX: 9.0, radiusY: 9.0 };
                rt.FillRoundedRectangle(&rr, if self.hover == Some(Hit::Export) { &sel_b } else { &field_b });
                glyph(self, "download", at(bx + 11.0, 22.0, 17.0), &text_b);
                draw(&tr(&lang, "Eksportuj do HTML"), self.font("button"), rect(bx + 34.0, 14.0, bw - 38.0, 34.0), &text_b);
            }
            if self.hover == Some(Hit::Close) {
                let rr = D2D1_ROUNDED_RECT { rect: rect(w - 50.0, 14.0, 36.0, 36.0), radiusX: 9.0, radiusY: 9.0 };
                rt.FillRoundedRectangle(&rr, &hover_b);
            }
            glyph(self, "close", at(w - 40.0, 24.0, 16.0), &muted_b);
            let rr = D2D1_ROUNDED_RECT { rect: rect(14.0, 76.0, w - 28.0, 38.0), radiusX: 10.0, radiusY: 10.0 };
            rt.FillRoundedRectangle(&rr, &field_b);
            rt.DrawRoundedRectangle(&rr, if GetFocus() == self.edit { &accent_b } else { &line_b }, 1.2, None);
            glyph(self, "search", at(22.0, 86.0, 18.0), &muted_b);
            rt.DrawLine(windows_numerics::Vector2 { X: w - 0.5, Y: 0.0 }, windows_numerics::Vector2 { X: w - 0.5, Y: h }, &line_b, 1.0, None);
            if rt.EndDraw(None, None).is_err() {
                // the surface was lost (a resize, a device change): draw again on a new one
                self.rt = None;
                self.bitmaps.clear();
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
        }
    }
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

fn fonts(dw: &Option<IDWriteFactory>) -> HashMap<&'static str, Option<IDWriteTextFormat>> {
    let f = |size, weight, align| dw.as_ref().and_then(|d| text_format(d, size, weight, align));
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
        ("folder", f(13.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("badge", f(11.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER)),
        ("button", f(13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("center", f(15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER)),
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
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW, CLASS, w!("Orbit bookmarks"), WS_POPUP | WS_CLIPCHILDREN, x, y, w.max(1), h.max(1), Some(o.owner), None, Some(module.into()), None) else {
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
        let _ = SetWindowSubclass(edit, Some(edit_proc), 33, 0);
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
        let mut d = Drawer {
            hwnd,
            edit,
            owner: o.owner,
            proxy: o.proxy,
            marks: marks(&o.state),
            items: Vec::new(),
            folded: FOLDED.with(|f| f.borrow().clone()),
            query: String::new(),
            scroll: 0.0,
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
        CUE.with(|c| *c.borrow_mut() = tr(&lang, "Znajdź zakładkę…"));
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
        FOLDED.with(|f| *f.borrow_mut() = d.folded.clone());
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

/// Keeps the list in step with the bookmarks (called on every state change).
pub fn sync(state: &Value) {
    let changed = with(|d| {
        let next = marks(state);
        if next == d.marks {
            return false;
        }
        d.marks = next;
        d.refilter();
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

/// Runs what a click or key chose.
fn run(hit: Hit) {
    let Some((proxy, items, marks)) = with(|d| (d.proxy.clone(), d.items.clone(), d.marks.clone())) else { return };
    let mark = |i: usize| match items.get(i) {
        Some(Item::Mark(k)) => marks.get(*k).cloned(),
        _ => None,
    };
    match hit {
        Hit::Close => close(),
        Hit::Export => send(&proxy, "bookmarks-export", Value::Null),
        Hit::Folder(i) => {
            if let Some(Item::Folder { name, .. }) = items.get(i) {
                with(|d| {
                    // a search shows every folder unfolded
                    if d.query.trim().is_empty() {
                        if !d.folded.remove(name) {
                            d.folded.insert(name.clone());
                        }
                        d.refilter();
                        unsafe {
                            let _ = InvalidateRect(Some(d.hwnd), None, false);
                        }
                    }
                });
                write_test();
            }
        }
        Hit::Row(i) => {
            if let Some(m) = mark(i) {
                send(&proxy, "navigate", json!(m.url));
            }
        }
        Hit::Remove(i) => {
            if let Some(m) = mark(i) {
                send(&proxy, "bookmark-remove", json!(m.url));
            }
        }
    }
}

/// For end-to-end tests: the list in device pixels, next to the test profile.
fn write_test() {
    let Some(dir) = std::env::var_os("ORBIT_TEST_DATA") else { return };
    let path = std::path::PathBuf::from(dir).join("bookmarks30.json");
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
                            Item::Folder { name, count, open } => json!({"kind": "folder", "name": name, "count": count, "open": open, "x": 120.0 * sc, "y": y}),
                            Item::Mark(k) => {
                                let m = &d.marks[*k];
                                json!({"kind": "mark", "title": m.title, "url": m.url, "folder": m.folder, "x": 140.0 * sc, "y": y, "removeX": (w - 34.0) * sc})
                            }
                        }
                    })
                    .collect();
                let (bx, bw) = d.export_button();
                json!({"hwnd": d.hwnd.0 as usize, "edit": d.edit.0 as usize, "count": d.marks.len(),
                    "shown": d.items.iter().filter(|i| matches!(i, Item::Mark(_))).count(), "items": items,
                    "hits": {"close": [(w - 32.0) * sc, 32.0 * sc], "export": [(bx + bw / 2.0) * sc, 31.0 * sc]}})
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
                        let first = with(|d| d.items.iter().position(|i| matches!(i, Item::Mark(_)))).flatten();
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
                    d.scroll = (d.scroll - delta / 120.0 * ROW * 2.0).clamp(0.0, d.max_scroll());
                    let _ = InvalidateRect(Some(hwnd), None, false);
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
    fn bookmarks_bounds30(&self) -> (i32, i32, i32, i32) {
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

    /// Opens (or closes, when open) the native Bookmarks drawer when the
    /// native frame is on; returns false to let the web drawer open instead.
    pub(crate) fn bookmarks30(&mut self) -> bool {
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
            state: self.state_for("bookmarks"),
            bounds: self.bookmarks_bounds30(),
            scale: (self.window.scale_factor() * self.css23()) as f32,
            dark: self.dark() || self.incognito,
            accent: crate::frame30::accent_of(&self.store.preferences.accent),
        });
        true
    }

    /// Keeps the native Bookmarks drawer at the left of the page area.
    pub(crate) fn layout_bookmarks30(&self) {
        if is_open() {
            place(self.bookmarks_bounds30(), (self.window.scale_factor() * self.css23()) as f32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarks_fold_into_folders() {
        let state = json!({"favicons": {"https://news.test": "https://orbit.assets/memory/favicon-n?v=1"}, "bookmarks": [
            {"url": "https://news.test/", "title": "Wiadomości", "folder": "Pasek zakładek"},
            {"url": "https://praca.example.com/", "title": "", "folder": "Praca"},
            {"url": "https://mail.example.com/", "title": "Poczta"},
            {"url": "https://docs.example.com/", "title": "Dokumenty", "folder": "Praca"}
        ]});
        let m = marks(&state);
        assert_eq!(m[1].title, "https://praca.example.com/");
        assert_eq!(m[2].folder, "Pasek zakładek");
        assert!(m[0].icon.is_some() && m[1].icon.is_none());
        let mut folded = HashSet::new();
        let all = items(&m, "", &folded);
        assert_eq!(all[0], Item::Folder { name: "Pasek zakładek".into(), count: 2, open: true });
        assert_eq!(all[1..3], [Item::Mark(0), Item::Mark(2)]);
        assert_eq!(all[3], Item::Folder { name: "Praca".into(), count: 2, open: true });
        folded.insert("Praca".to_string());
        let some = items(&m, "", &folded);
        assert_eq!(some.len(), 4);
        assert_eq!(some[3], Item::Folder { name: "Praca".into(), count: 2, open: false });
        // a search unfolds and keeps only matches
        let found = items(&m, "DOKUMENTY", &folded);
        assert_eq!(found, vec![Item::Folder { name: "Praca".into(), count: 1, open: true }, Item::Mark(3)]);
        assert!(items(&m, "nic", &folded).is_empty());
    }
}
