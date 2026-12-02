//! Orbit 0.29 — native bookmark editor (the star in the address bar and
//! "Edit" on a bookmark). A popup window drawn by Rust with Direct2D, with
//! native text fields, instead of the orbit://bookmark-edit web panel.
//!
//! It edits the name and folder of a bookmark (the folder field suggests the
//! existing folders), switches the "show this editor when adding" setting,
//! and saves, deletes or cancels with the engine's own bookmark actions.

use crate::Event;
use crate::frame30::{build_path, rgb};
use crate::menu30::{rect, symbol, tr, wide};
use crate::search30::{colorref, colors, short_url, text_format};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute},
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

/* ----------------------------------------------------------------- folders */

/// The two folders every profile has; they are stored under their Polish names.
const BUILT_IN: [&str; 2] = ["Pasek zakładek", "Pozostałe zakładki"];

/// A stored folder path as the user reads it ("Pasek zakładek/Gry" → "Bookmarks bar/Gry").
pub fn display_folder(lang: &str, folder: &str) -> String {
    for b in BUILT_IN {
        if folder == b {
            return tr(lang, b);
        }
        if let Some(rest) = folder.strip_prefix(b).filter(|r| r.starts_with('/')) {
            return format!("{}{rest}", tr(lang, b));
        }
    }
    folder.to_string()
}

/// What the user typed, back as a stored folder path.
pub fn stored_folder(lang: &str, text: &str) -> String {
    let text = text.trim();
    for b in BUILT_IN {
        let shown = tr(lang, b);
        if text.eq_ignore_ascii_case(&shown) {
            return b.to_string();
        }
        if let Some(rest) = text.strip_prefix(shown.as_str()).filter(|r| r.starts_with('/')) {
            return format!("{b}{rest}");
        }
    }
    text.to_string()
}

/// Indexes of the folders that match the typed text (all of them when it is
/// empty or names a folder exactly).
pub fn matching(folders: &[String], text: &str) -> Vec<usize> {
    let t = text.trim().to_lowercase();
    if t.is_empty() || folders.iter().any(|f| f.to_lowercase() == t) {
        return (0..folders.len()).collect();
    }
    folders.iter().enumerate().filter(|(_, f)| f.to_lowercase().contains(&t)).map(|(i, _)| i).collect()
}

/// The name and folder are required, like in the engine's own check.
pub fn valid(title: &str, folder: &str) -> bool {
    let (t, f) = (title.trim().chars().count(), folder.trim().chars().count());
    (1..=300).contains(&t) && (1..=80).contains(&f)
}

/* ------------------------------------------------------------------ layout */

const CLASS: PCWSTR = w!("OrbitBookmark30");
const WIDTH: f32 = 380.0;
const FIELD_H: f32 = 36.0;
const TITLE_Y: f32 = 92.0;
const FOLDER_Y: f32 = 158.0;
const LIST_Y: f32 = FOLDER_Y + FIELD_H + 4.0;
const LIST_ROW: f32 = 32.0;
const LIST_MAX: usize = 5;
const CHEVRON_W: f32 = 36.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Chevron,
    Folder(usize),
    Toggle,
    Delete,
    Cancel,
    Save,
}

struct Editor {
    hwnd: HWND,
    title_edit: HWND,
    folder_edit: HWND,
    proxy: EventLoopProxy<Event>,
    lang: String,
    url: String,
    existing: bool,
    /// Folders as shown to the user.
    folders: Vec<String>,
    shown: Vec<usize>,
    list_open: bool,
    list_sel: Option<usize>,
    list_scroll: usize,
    show_dialog: bool,
    error: bool,
    hover: Option<Hit>,
    tracking: bool,
    scale: f32,
    dark: bool,
    accent: (u8, u8, u8),
    factory: ID2D1Factory,
    rt: Option<ID2D1HwndRenderTarget>,
    stroke: Option<ID2D1StrokeStyle>,
    head_font: Option<IDWriteTextFormat>,
    text_font: Option<IDWriteTextFormat>,
    small_font: Option<IDWriteTextFormat>,
    button_font: Option<IDWriteTextFormat>,
    icons: HashMap<&'static str, Option<ID2D1PathGeometry>>,
    edit_font: HFONT,
    edit_brush: HBRUSH,
}

thread_local! {
    static EDITOR: RefCell<Option<Editor>> = const { RefCell::new(None) };
    static CLOSED: Cell<Option<Instant>> = const { Cell::new(None) };
}

impl Editor {
    fn list_h(&self) -> f32 {
        if self.list_open && !self.shown.is_empty() { self.shown.len().min(LIST_MAX) as f32 * LIST_ROW + 8.0 } else { 0.0 }
    }
    fn toggle_y(&self) -> f32 {
        FOLDER_Y + FIELD_H + 14.0 + self.list_h()
    }
    fn buttons_y(&self) -> f32 {
        self.toggle_y() + 44.0
    }
    fn height(&self) -> f32 {
        self.buttons_y() + 34.0 + if self.error { 34.0 } else { 18.0 }
    }
    /// The buttons' rectangles: (hit, x, width).
    fn buttons(&self) -> Vec<(Hit, f32, f32)> {
        let mut out = vec![(Hit::Save, WIDTH - 18.0 - 96.0, 96.0), (Hit::Cancel, WIDTH - 18.0 - 96.0 - 8.0 - 92.0, 92.0)];
        if self.existing {
            out.push((Hit::Delete, 18.0, 84.0));
        }
        out
    }
    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        if (FOLDER_Y..FOLDER_Y + FIELD_H).contains(&y) && x >= WIDTH - 18.0 - CHEVRON_W && x < WIDTH - 18.0 {
            return Some(Hit::Chevron);
        }
        if self.list_h() > 0.0 && (LIST_Y + 4.0..LIST_Y + self.list_h() - 4.0).contains(&y) && (18.0..WIDTH - 18.0).contains(&x) {
            let k = ((y - LIST_Y - 4.0) / LIST_ROW) as usize + self.list_scroll;
            return (k < self.shown.len()).then_some(Hit::Folder(k));
        }
        let ty = self.toggle_y();
        if (ty..ty + 28.0).contains(&y) && (18.0..WIDTH - 18.0).contains(&x) {
            return Some(Hit::Toggle);
        }
        let by = self.buttons_y();
        if (by..by + 34.0).contains(&y) {
            return self.buttons().into_iter().find(|(_, bx, bw)| (*bx..bx + bw).contains(&x)).map(|(h, ..)| h);
        }
        None
    }

    fn icon(&mut self, name: &'static str) -> Option<ID2D1PathGeometry> {
        if !self.icons.contains_key(name) {
            let src = match name {
                "star" => Some(crate::frame30::icon_source("star")),
                "chevron" => Some("M6 9l6 6 6-6"),
                _ => symbol(name),
            };
            let geo = src.and_then(|d| build_path(&self.factory, d));
            self.icons.insert(name, geo);
        }
        self.icons.get(name).cloned().flatten()
    }

    fn text_of(edit: HWND) -> String {
        unsafe {
            let n = GetWindowTextLengthW(edit).max(0) as usize;
            let mut buf = vec![0u16; n + 1];
            let got = GetWindowTextW(edit, &mut buf).max(0) as usize;
            String::from_utf16_lossy(&buf[..got])
        }
    }

    fn refilter(&mut self) {
        self.shown = matching(&self.folders, &Self::text_of(self.folder_edit));
        self.list_scroll = 0;
        self.list_sel = None;
    }

    fn keep_visible(&mut self) {
        if let Some(sel) = self.list_sel {
            if sel < self.list_scroll {
                self.list_scroll = sel;
            } else if sel >= self.list_scroll + LIST_MAX {
                self.list_scroll = sel + 1 - LIST_MAX;
            }
        }
    }

    /// Resizes the window to its content and places the text fields.
    fn place(&self) {
        unsafe {
            let mut r = RECT::default();
            let _ = GetWindowRect(self.hwnd, &mut r);
            let s = self.scale;
            let h = (self.height() * s).round() as i32;
            let _ = SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, h, SWP_NOACTIVATE | SWP_NOZORDER);
            let inner = |y: f32, w: f32| ((30.0 * s) as i32, ((y + 8.0) * s) as i32, (w * s) as i32, (20.0 * s) as i32);
            let (x, y, w, h) = inner(TITLE_Y, WIDTH - 60.0);
            let _ = MoveWindow(self.title_edit, x, y, w, h, true);
            let (x, y, w, h) = inner(FOLDER_Y, WIDTH - 60.0 - CHEVRON_W);
            let _ = MoveWindow(self.folder_edit, x, y, w, h, true);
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
            let danger = if self.dark { rgb(0xff, 0x7b, 0x72) } else { rgb(0xd1, 0x24, 0x2f) };
            rt.BeginDraw();
            rt.Clear(Some(&bg));
            let brush = |c| rt.CreateSolidColorBrush(&c, None).ok();
            let (Some(field_b), Some(hover_b), Some(sel_b), Some(text_b), Some(muted_b), Some(line_b), Some(accent_b), Some(danger_b), Some(white_b)) =
                (brush(field), brush(hover), brush(sel), brush(text), brush(muted), brush(line), brush(accent), brush(danger), brush(rgb(255, 255, 255)))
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
            let w = WIDTH;
            // heading
            if let Some(geo) = self.icon("star") {
                rt.SetTransform(&(Matrix3x2::scale(20.0 / 24.0, 20.0 / 24.0) * Matrix3x2::translation(18.0, 19.0)));
                rt.FillGeometry(&geo, &accent_b, None);
                rt.SetTransform(&Matrix3x2::identity());
            }
            let heading = tr(&lang, if self.existing { "Edytuj zakładkę" } else { "Dodaj zakładkę" });
            draw(&heading, &self.head_font, rect(46.0, 14.0, w - 64.0, 30.0), &text_b);
            draw(short_url(&self.url), &self.small_font, rect(18.0, 46.0, w - 36.0, 18.0), &muted_b);
            // fields
            let field_box = |y: f32, label: &str, bad: bool, focused: bool| {
                draw(&tr(&lang, label), &self.small_font, rect(18.0, y - 22.0, w - 36.0, 18.0), &muted_b);
                let rr = D2D1_ROUNDED_RECT { rect: rect(18.0, y, w - 36.0, FIELD_H), radiusX: 9.0, radiusY: 9.0 };
                rt.FillRoundedRectangle(&rr, &field_b);
                let edge = if bad { &danger_b } else if focused { &accent_b } else { &line_b };
                rt.DrawRoundedRectangle(&rr, edge, if bad || focused { 1.4 } else { 1.0 }, None);
            };
            let focus = GetFocus();
            let title_empty = Self::text_of(self.title_edit).trim().is_empty();
            let folder_empty = Self::text_of(self.folder_edit).trim().is_empty();
            field_box(TITLE_Y, "Nazwa", self.error && title_empty, focus == self.title_edit);
            field_box(FOLDER_Y, "Folder", self.error && folder_empty, focus == self.folder_edit);
            let cx = w - 18.0 - CHEVRON_W;
            if self.hover == Some(Hit::Chevron) || self.list_open {
                let rr = D2D1_ROUNDED_RECT { rect: rect(cx + 4.0, FOLDER_Y + 4.0, CHEVRON_W - 8.0, FIELD_H - 8.0), radiusX: 7.0, radiusY: 7.0 };
                rt.FillRoundedRectangle(&rr, &sel_b);
            }
            if let Some(geo) = self.icon("chevron") {
                let flip = if self.list_open { Matrix3x2::scale(1.0, -1.0) * Matrix3x2::translation(0.0, 24.0) } else { Matrix3x2::identity() };
                rt.SetTransform(&(flip * Matrix3x2::scale(16.0 / 24.0, 16.0 / 24.0) * Matrix3x2::translation(cx + 10.0, FOLDER_Y + 10.0)));
                rt.DrawGeometry(&geo, &muted_b, 1.9, self.stroke.as_ref());
                rt.SetTransform(&Matrix3x2::identity());
            }
            // folder suggestions
            let lh = self.list_h();
            if lh > 0.0 {
                let rr = D2D1_ROUNDED_RECT { rect: rect(18.0, LIST_Y, w - 36.0, lh), radiusX: 9.0, radiusY: 9.0 };
                rt.FillRoundedRectangle(&rr, &field_b);
                rt.DrawRoundedRectangle(&rr, &line_b, 1.0, None);
                let end = (self.list_scroll + LIST_MAX).min(self.shown.len());
                for k in self.list_scroll..end {
                    let top = LIST_Y + 4.0 + (k - self.list_scroll) as f32 * LIST_ROW;
                    let lit = self.hover == Some(Hit::Folder(k)) || self.list_sel == Some(k);
                    if lit {
                        let rr = D2D1_ROUNDED_RECT { rect: rect(22.0, top, w - 44.0, LIST_ROW), radiusX: 7.0, radiusY: 7.0 };
                        rt.FillRoundedRectangle(&rr, if self.list_sel == Some(k) { &sel_b } else { &hover_b });
                    }
                    if let Some(geo) = self.icon("folder") {
                        rt.SetTransform(&(Matrix3x2::scale(16.0 / 24.0, 16.0 / 24.0) * Matrix3x2::translation(32.0, top + 8.0)));
                        rt.DrawGeometry(&geo, &muted_b, 1.8, self.stroke.as_ref());
                        rt.SetTransform(&Matrix3x2::identity());
                    }
                    let name = self.folders[self.shown[k]].clone();
                    draw(&name, &self.text_font, rect(58.0, top, w - 96.0, LIST_ROW), &text_b);
                }
            }
            // "show this editor when adding"
            let ty = self.toggle_y();
            if self.hover == Some(Hit::Toggle) {
                let rr = D2D1_ROUNDED_RECT { rect: rect(12.0, ty - 2.0, w - 24.0, 32.0), radiusX: 8.0, radiusY: 8.0 };
                rt.FillRoundedRectangle(&rr, &hover_b);
            }
            draw(&tr(&lang, "Pokazuj edytor podczas dodawania"), &self.text_font, rect(18.0, ty, w - 90.0, 28.0), &text_b);
            let sx = w - 18.0 - 38.0;
            let track = D2D1_ROUNDED_RECT { rect: rect(sx, ty + 4.0, 38.0, 20.0), radiusX: 10.0, radiusY: 10.0 };
            if self.show_dialog {
                rt.FillRoundedRectangle(&track, &accent_b);
            } else {
                rt.FillRoundedRectangle(&track, &line_b);
            }
            let knob = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: if self.show_dialog { sx + 28.0 } else { sx + 10.0 }, Y: ty + 14.0 }, radiusX: 7.0, radiusY: 7.0 };
            rt.FillEllipse(&knob, &white_b);
            // buttons
            let by = self.buttons_y();
            for (hit, bx, bw) in self.buttons() {
                let rr = D2D1_ROUNDED_RECT { rect: rect(bx, by, bw, 34.0), radiusX: 9.0, radiusY: 9.0 };
                let lit = self.hover == Some(hit);
                let (label, color) = match hit {
                    Hit::Save => {
                        rt.FillRoundedRectangle(&rr, &accent_b);
                        if lit {
                            rt.DrawRoundedRectangle(&rr, &text_b, 1.2, None);
                        }
                        ("Zapisz", &white_b)
                    }
                    Hit::Cancel => {
                        rt.FillRoundedRectangle(&rr, if lit { &sel_b } else { &field_b });
                        ("Anuluj", &text_b)
                    }
                    _ => {
                        if lit {
                            rt.FillRoundedRectangle(&rr, &hover_b);
                        }
                        ("Usuń", &danger_b)
                    }
                };
                draw(&tr(&lang, label), &self.button_font, rect(bx, by, bw, 34.0), color);
            }
            if self.error {
                draw(&tr(&lang, "Wpisz nazwę zakładki i folderu."), &self.small_font, rect(18.0, by + 42.0, w - 36.0, 16.0), &danger_b);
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
    pub lang: String,
    pub url: String,
    pub title: String,
    /// Stored folder path of the bookmark.
    pub folder: String,
    /// Stored folder paths to suggest.
    pub folders: Vec<String>,
    pub existing: bool,
    pub show_dialog: bool,
    /// Screen position (device pixels) of the top-right corner.
    pub right: i32,
    pub top: i32,
    pub scale: f32,
    pub dark: bool,
    pub accent: (u8, u8, u8),
}

pub fn is_open() -> bool {
    EDITOR.with(|s| s.try_borrow().map(|s| s.is_some()).unwrap_or(true))
}

/// True right after the editor closed (a click on the star closes it first).
pub fn just_closed() -> bool {
    CLOSED.with(|c| c.get()).is_some_and(|t| t.elapsed() < Duration::from_millis(350))
}

fn make_edit(parent: HWND, module: windows::Win32::Foundation::HINSTANCE, text: &str, font: HFONT) -> HWND {
    unsafe {
        let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let edit = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("EDIT"),
            PCWSTR(text.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32 | ES_LEFT as u32),
            0,
            0,
            10,
            10,
            Some(parent),
            None,
            Some(module),
            None,
        )
        .unwrap_or_default();
        let _ = SetWindowSubclass(edit, Some(edit_proc), 31, 0);
        SendMessageW(edit, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        SendMessageW(edit, 0x00C5, Some(WPARAM(300)), None); // EM_LIMITTEXT
        edit
    }
}

pub fn open(o: Open) {
    if is_open() {
        return;
    }
    let scale = o.scale.max(0.5);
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
        let w = (WIDTH * scale).round() as i32;
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW, CLASS, w!("Orbit bookmark"), WS_POPUP | WS_CLIPCHILDREN, o.right - w, o.top, w, (300.0 * scale) as i32, Some(o.owner), None, Some(module.into()), None) else {
            return;
        };
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as _, std::mem::size_of_val(&corner) as u32);
        let px = (14.0 * scale).round() as i32;
        let font = CreateFontW(-px, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, (DEFAULT_PITCH.0 | FF_SWISS.0) as u32, w!("Segoe UI"));
        let title_edit = make_edit(hwnd, module.into(), &o.title, font);
        let folder_edit = make_edit(hwnd, module.into(), &display_folder(&o.lang, &o.folder), font);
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
        let mut folders: Vec<String> = Vec::new();
        for f in &o.folders {
            let shown = display_folder(&o.lang, f);
            if !folders.contains(&shown) {
                folders.push(shown);
            }
        }
        let s = Editor {
            hwnd,
            title_edit,
            folder_edit,
            proxy: o.proxy,
            url: o.url,
            existing: o.existing,
            shown: (0..folders.len()).collect(),
            folders,
            list_open: false,
            list_sel: None,
            list_scroll: 0,
            show_dialog: o.show_dialog,
            error: false,
            hover: None,
            tracking: false,
            scale,
            dark: o.dark,
            accent: o.accent,
            stroke,
            factory,
            rt: None,
            head_font: f(15.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING),
            text_font: f(13.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING),
            small_font: f(12.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING),
            button_font: f(13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER),
            icons: HashMap::new(),
            edit_font: font,
            edit_brush: CreateSolidBrush(colorref(field)),
            lang: o.lang,
        };
        s.place();
        EDITOR.with(|c| *c.borrow_mut() = Some(s));
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = crate::foreground30(hwnd);
        let _ = SetFocus(Some(title_edit));
        SendMessageW(title_edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        let _ = InvalidateRect(Some(title_edit), None, true);
        let _ = InvalidateRect(Some(folder_edit), None, true);
        write_test();
    }
}

/// Closes the editor; `cancel` tells the engine to drop the draft.
pub fn close(cancel: bool) {
    let taken = EDITOR.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.take()));
    if let Some(s) = taken {
        CLOSED.with(|c| c.set(Some(Instant::now())));
        if cancel {
            send(&s.proxy, "bookmark30-cancel", Value::Null);
        }
        unsafe {
            let _ = DestroyWindow(s.hwnd);
            let _ = DeleteObject(s.edit_font.into());
            let _ = DeleteObject(s.edit_brush.into());
        }
        write_test();
    }
}

fn send(proxy: &EventLoopProxy<Event>, action: &str, value: Value) {
    let _ = proxy.send_event(Event::ShortcutValue(action.into(), value));
}

fn with<R>(f: impl FnOnce(&mut Editor) -> R) -> Option<R> {
    EDITOR.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

/// Saves when both fields are filled in; otherwise marks the empty ones.
fn save() {
    let out = with(|s| {
        let title = Editor::text_of(s.title_edit).trim().to_string();
        let folder = stored_folder(&s.lang, &Editor::text_of(s.folder_edit));
        if valid(&title, &folder) {
            Some((s.proxy.clone(), json!({"title": title, "folder": folder, "showDialog": s.show_dialog})))
        } else {
            s.error = true;
            s.place();
            None
        }
    })
    .flatten();
    if let Some((proxy, value)) = out {
        send(&proxy, "bookmark-save", value);
        close(false);
    } else {
        write_test();
    }
}

fn delete() {
    if let Some(proxy) = with(|s| s.existing.then(|| s.proxy.clone())).flatten() {
        send(&proxy, "bookmark-delete", Value::Null);
        close(false);
    }
}

/// Puts a suggested folder into the folder field.
fn pick(k: usize) {
    with(|s| {
        if let Some(&i) = s.shown.get(k) {
            let text: Vec<u16> = s.folders[i].encode_utf16().chain([0]).collect();
            unsafe {
                let _ = SetWindowTextW(s.folder_edit, PCWSTR(text.as_ptr()));
                let _ = SetFocus(Some(s.folder_edit));
                SendMessageW(s.folder_edit, EM_SETSEL, Some(WPARAM(text.len() - 1)), Some(LPARAM(text.len() as isize - 1)));
            }
            s.list_open = false;
            s.list_sel = None;
            s.place();
        }
    });
    write_test();
}

fn set_list(open: bool) {
    with(|s| {
        if open {
            s.shown = (0..s.folders.len()).collect();
            s.list_scroll = 0;
            s.list_sel = None;
        }
        s.list_open = open;
        s.place();
    });
    write_test();
}

/// For end-to-end tests: the controls in device pixels, next to the test profile.
fn write_test() {
    let Some(dir) = std::env::var_os("ORBIT_TEST_DATA") else { return };
    let path = std::path::PathBuf::from(dir).join("bookmark30.json");
    let data = EDITOR.with(|s| {
        s.try_borrow().ok().and_then(|s| {
            s.as_ref().map(|s| {
                let sc = s.scale;
                let pt = |x: f32, y: f32| json!([x * sc, y * sc]);
                let mut hits = serde_json::Map::new();
                for (hit, bx, bw) in s.buttons() {
                    hits.insert(format!("{hit:?}").to_lowercase(), pt(bx + bw / 2.0, s.buttons_y() + 17.0));
                }
                hits.insert("toggle".into(), pt(WIDTH - 40.0, s.toggle_y() + 14.0));
                hits.insert("chevron".into(), pt(WIDTH - 18.0 - CHEVRON_W / 2.0, FOLDER_Y + FIELD_H / 2.0));
                let rows: Vec<Value> = if s.list_h() > 0.0 {
                    (s.list_scroll..(s.list_scroll + LIST_MAX).min(s.shown.len()))
                        .map(|k| {
                            let y = LIST_Y + 4.0 + (k - s.list_scroll) as f32 * LIST_ROW + LIST_ROW / 2.0;
                            json!({"name": s.folders[s.shown[k]], "x": 120.0 * sc, "y": y * sc})
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                json!({"hwnd": s.hwnd.0 as usize, "title": s.title_edit.0 as usize, "folder": s.folder_edit.0 as usize,
                    "existing": s.existing, "showDialog": s.show_dialog, "error": s.error, "listOpen": s.list_open,
                    "hits": hits, "rows": rows})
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
            WM_CHAR if matches!(wparam.0, 9 | 13 | 27) => LRESULT(0), // no beep
            WM_SETFOCUS | WM_KILLFOCUS => {
                // the focused field gets the accent outline
                let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                if let Some(parent) = with(|s| s.hwnd) {
                    let _ = InvalidateRect(Some(parent), None, false);
                }
                r
            }
            WM_KEYDOWN => {
                let key = VIRTUAL_KEY(wparam.0 as u16);
                let in_folder = with(|s| s.folder_edit == hwnd).unwrap_or(false);
                match key {
                    VK_TAB => {
                        with(|s| {
                            let next = if hwnd == s.title_edit { s.folder_edit } else { s.title_edit };
                            let _ = SetFocus(Some(next));
                            SendMessageW(next, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                        });
                        LRESULT(0)
                    }
                    VK_DOWN | VK_UP if in_folder => {
                        let opened = with(|s| s.list_open).unwrap_or(false);
                        if !opened {
                            set_list(true);
                        } else {
                            with(|s| {
                                let n = s.shown.len();
                                if n > 0 {
                                    s.list_sel = Some(match (s.list_sel, key) {
                                        (None, VK_DOWN) => 0,
                                        (None, _) => n - 1,
                                        (Some(i), VK_DOWN) => (i + 1) % n,
                                        (Some(i), _) => (i + n - 1) % n,
                                    });
                                    s.keep_visible();
                                    let _ = InvalidateRect(Some(s.hwnd), None, false);
                                }
                            });
                            write_test();
                        }
                        LRESULT(0)
                    }
                    VK_RETURN => {
                        let chosen = with(|s| if s.list_open { s.list_sel } else { None }).flatten();
                        match chosen {
                            Some(k) => pick(k),
                            None => save(),
                        }
                        LRESULT(0)
                    }
                    VK_ESCAPE => {
                        if with(|s| s.list_open).unwrap_or(false) {
                            set_list(false);
                        } else {
                            close(true);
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
        let mine = || EDITOR.with(|s| s.try_borrow().ok().and_then(|s| s.as_ref().map(|s| s.hwnd == hwnd))).unwrap_or(false);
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
                let busy = match EDITOR.with(|s| s.try_borrow().map(|s| s.as_ref().is_some_and(|s| s.hwnd == hwnd))) {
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
                    let from = HWND(lparam.0 as *mut _);
                    with(|s| {
                        s.error = false;
                        if from == s.folder_edit && GetFocus() == s.folder_edit {
                            // typing suggests the matching folders
                            s.refilter();
                            s.list_open = !s.shown.is_empty() && s.shown.len() < s.folders.len();
                        }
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
                    close(true);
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
                        s.hit(x / s.scale, y / s.scale)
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
                    if s.list_open {
                        let max = s.shown.len().saturating_sub(LIST_MAX);
                        s.list_scroll = if delta < 0 { (s.list_scroll + 1).min(max) } else { s.list_scroll.saturating_sub(1) };
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
                write_test();
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let (x, y) = at();
                let hit = with(|s| s.hit(x / s.scale, y / s.scale)).flatten();
                match hit {
                    Some(Hit::Chevron) => set_list(!with(|s| s.list_open).unwrap_or(false)),
                    Some(Hit::Folder(k)) => pick(k),
                    Some(Hit::Toggle) => {
                        with(|s| {
                            s.show_dialog = !s.show_dialog;
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        });
                        write_test();
                    }
                    Some(Hit::Save) => save(),
                    Some(Hit::Cancel) => close(true),
                    Some(Hit::Delete) => delete(),
                    None => {}
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/* ------------------------------------------------------------------ engine */

impl crate::Engine {
    /// Shows the bookmark draft in the native editor when the native frame is
    /// on; returns false to let the web editor open instead.
    pub(crate) fn bookmark_editor30(&mut self) -> bool {
        if !self.menus30() || !crate::frame30::active() {
            return false;
        }
        if is_open() {
            close(true);
            return true;
        }
        if just_closed() {
            // the star was clicked to close the editor
            self.bookmark_editor = None;
            return true;
        }
        let Some(draft) = self.bookmark_editor.clone() else { return true };
        self.close_app();
        crate::panel30::close();
        let root = {
            use wry::WebViewExtWindows;
            unsafe { GetAncestor(self.chrome.hwnd(), GA_ROOT) }
        };
        let scale = self.window.scale_factor() * self.css23();
        let metrics = self.metrics16();
        let logical_w = self.window.inner_size().width as f64 / scale;
        let top = metrics["tabs"].as_f64().unwrap_or(44.0) + metrics["toolbar"].as_f64().unwrap_or(48.0);
        let mut p = POINT { x: ((logical_w - 8.0) * scale).round() as i32, y: (top * scale).round() as i32 };
        unsafe {
            let _ = ClientToScreen(root, &mut p);
        }
        open(Open {
            owner: root,
            proxy: self.proxy.clone(),
            lang: self.store.preferences.ui_language.clone(),
            url: draft["url"].as_str().unwrap_or("").to_string(),
            title: draft["title"].as_str().unwrap_or("").to_string(),
            folder: draft["folder"].as_str().unwrap_or(BUILT_IN[0]).to_string(),
            folders: self.bookmark_folders(),
            existing: draft["existing"].as_bool().unwrap_or(false),
            show_dialog: self.store.preferences.bookmark_dialog,
            right: p.x,
            top: p.y,
            scale: scale as f32,
            dark: self.dark() || self.incognito,
            accent: crate::frame30::accent_of(&self.store.preferences.accent),
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_shown_translated_and_stored_in_polish() {
        assert_eq!(display_folder("en", "Pasek zakładek"), tr("en", "Pasek zakładek"));
        assert_eq!(display_folder("en", "Pasek zakładek/Gry"), format!("{}/Gry", tr("en", "Pasek zakładek")));
        assert_eq!(display_folder("en", "Praca"), "Praca");
        assert_eq!(stored_folder("en", &format!(" {} ", tr("en", "Pozostałe zakładki"))), "Pozostałe zakładki");
        assert_eq!(stored_folder("en", &format!("{}/Gry", tr("en", "Pasek zakładek"))), "Pasek zakładek/Gry");
        assert_eq!(stored_folder("pl", "Praca "), "Praca");
        let folders: Vec<String> = ["Bookmarks bar", "Other bookmarks", "Praca", "Pasek/Gry"].map(String::from).to_vec();
        assert_eq!(matching(&folders, ""), vec![0, 1, 2, 3]);
        assert_eq!(matching(&folders, "praca"), vec![0, 1, 2, 3]);
        assert_eq!(matching(&folders, "bookm"), vec![0, 1]);
        assert!(matching(&folders, "zzz").is_empty());
        assert!(valid("Orbit", "Praca"));
        assert!(!valid("  ", "Praca"));
        assert!(!valid("Orbit", ""));
        assert!(!valid(&"x".repeat(301), "Praca"));
    }
}
