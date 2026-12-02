//! Orbit 0.29 — native address bar suggestions. The list under the address
//! field is a popup window drawn by Rust with Direct2D instead of a web panel.
//!
//! The list never takes the keyboard: typing, the arrow keys, Enter and Esc
//! stay in the native address bar, which sends the same Orbit actions as
//! before (`omnibox-move`, `omnibox-pick`, `omnibox-close`). A click on a row
//! picks it on press, before the address bar could lose focus.

use crate::Event;
use crate::frame30::{build_path, rgb};
use crate::menu30::{PAD, rect, symbol, tr, wide};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::HashMap};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUNDSMALL, DwmSetWindowAttribute},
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

#[derive(Clone, Debug, PartialEq)]
pub struct SuggestRow {
    pub icon: &'static str,
    /// A short text mark instead of an icon (quick answers).
    pub glyph: String,
    pub title: String,
    pub sub: String,
    pub badge: String,
}

fn short_url(u: &str) -> String {
    let u = u.strip_prefix("https://").or_else(|| u.strip_prefix("http://")).unwrap_or(u);
    u.strip_prefix("www.").unwrap_or(u).to_string()
}

/// The address bar suggestions as rows, like the web list shows them.
pub fn rows(items: &[Value], lang: &str) -> Vec<SuggestRow> {
    items
        .iter()
        .map(|item| {
            let kind = item["kind"].as_str().unwrap_or("");
            let s = |k: &str| item[k].as_str().unwrap_or("").to_string();
            match kind {
                "suggest" => SuggestRow {
                    icon: "search",
                    glyph: String::new(),
                    title: s("title"),
                    sub: if s("sub").is_empty() { String::new() } else { format!("– {}", s("sub")) },
                    badge: String::new(),
                },
                "answer" => {
                    let glyph = match s("type").as_str() {
                        "time" => "◷",
                        "currency" => "¤",
                        "unit" => "⇄",
                        "percent" => "%",
                        _ => "=",
                    };
                    let title = if item["failed"].as_bool() == Some(true) {
                        tr(lang, "Nie udało się pobrać kursów walut.")
                    } else if s("type") == "time" && !s("city").is_empty() {
                        s("city")
                    } else {
                        s("title")
                    };
                    SuggestRow {
                        icon: "",
                        glyph: glyph.into(),
                        title,
                        sub: s("detail"),
                        badge: tr(lang, if item["copy"].as_bool() == Some(true) { "Kopiuj" } else { "Odpowiedź" }),
                    }
                }
                _ => {
                    let (icon, badge) = match kind {
                        "search" => ("search", "Szukaj"),
                        "url" => ("globe", "Otwórz"),
                        "tab" => ("grid", "Przełącz na kartę"),
                        "bookmark" => ("star", "Zakładka"),
                        _ => ("history", "Historia"),
                    };
                    let title = if kind == "search" || !s("title").is_empty() { s("title") } else { s("url") };
                    let sub = if kind == "search" { format!("{} {}", tr(lang, "Szukaj w"), s("engine")) } else { short_url(&s("url")) };
                    SuggestRow { icon, glyph: String::new(), title, sub, badge: tr(lang, badge) }
                }
            }
        })
        .collect()
}

const CLASS: windows::core::PCWSTR = w!("OrbitSuggest30");
const ROW: f32 = 46.0;

struct List {
    hwnd: HWND,
    proxy: EventLoopProxy<Event>,
    rows: Vec<SuggestRow>,
    selected: i64,
    hover: Option<usize>,
    tracking: bool,
    width: f32,
    scale: f32,
    dark: bool,
    accent: (u8, u8, u8),
    size: (i32, i32),
    factory: ID2D1Factory,
    rt: Option<ID2D1HwndRenderTarget>,
    stroke: Option<ID2D1StrokeStyle>,
    title_font: Option<IDWriteTextFormat>,
    sub_font: Option<IDWriteTextFormat>,
    badge_font: Option<IDWriteTextFormat>,
    glyph_font: Option<IDWriteTextFormat>,
    icons: HashMap<&'static str, Option<ID2D1PathGeometry>>,
}

thread_local! {
    static LIST: RefCell<Option<List>> = const { RefCell::new(None) };
}

pub struct Show {
    pub owner: HWND,
    pub proxy: EventLoopProxy<Event>,
    pub rows: Vec<SuggestRow>,
    pub selected: i64,
    /// Screen position (device pixels) of the list's top-left corner, and its width.
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub scale: f32,
    pub dark: bool,
    pub accent: (u8, u8, u8),
}

fn text_format(dw: &IDWriteFactory, size: f32, weight: DWRITE_FONT_WEIGHT, align: DWRITE_TEXT_ALIGNMENT) -> Option<IDWriteTextFormat> {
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

fn round_stroke(factory: &ID2D1Factory) -> Option<ID2D1StrokeStyle> {
    unsafe {
        factory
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
            .ok()
    }
}

fn height_px(rows: usize, scale: f32) -> i32 {
    ((rows as f32 * ROW + 2.0 * PAD) * scale).round() as i32
}

fn row_at(rows: usize, y: f32) -> Option<usize> {
    let i = ((y - PAD) / ROW).floor();
    (i >= 0.0 && (i as usize) < rows).then_some(i as usize)
}

impl List {
    fn paint(&mut self) {
        unsafe {
            let px = D2D_SIZE_U { width: self.size.0.max(1) as u32, height: self.size.1.max(1) as u32 };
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
            let dpi = 96.0 * self.scale;
            rt.SetDpi(dpi, dpi);
            let (bg, hover, sel, text, muted, line) = if self.dark {
                (rgb(0x24, 0x26, 0x2b), rgb(0x2e, 0x31, 0x38), rgb(0x35, 0x39, 0x42), rgb(0xe6, 0xe9, 0xf0), rgb(0x8d, 0x94, 0xa1), rgb(0x3a, 0x3d, 0x45))
            } else {
                (rgb(0xff, 0xff, 0xff), rgb(0xf3, 0xf5, 0xf9), rgb(0xe6, 0xeb, 0xf4), rgb(0x27, 0x2c, 0x38), rgb(0x7c, 0x87, 0x9b), rgb(0xdd, 0xe1, 0xe8))
            };
            let accent = rgb(self.accent.0, self.accent.1, self.accent.2);
            rt.BeginDraw();
            rt.Clear(Some(&bg));
            let brush = |c| rt.CreateSolidColorBrush(&c, None).ok();
            let (Some(text_b), Some(muted_b), Some(hover_b), Some(sel_b), Some(line_b), Some(accent_b)) =
                (brush(text), brush(muted), brush(hover), brush(sel), brush(line), brush(accent))
            else {
                let _ = rt.EndDraw(None, None);
                return;
            };
            let w = self.width;
            let rows = self.rows.clone();
            for (i, r) in rows.iter().enumerate() {
                let top = PAD + i as f32 * ROW;
                let selected = self.selected == i as i64;
                let lit = selected || self.hover == Some(i);
                if lit {
                    let rr = D2D1_ROUNDED_RECT { rect: rect(PAD, top, w - 2.0 * PAD, ROW), radiusX: 8.0, radiusY: 8.0 };
                    rt.FillRoundedRectangle(&rr, if selected { &sel_b } else { &hover_b });
                }
                if selected {
                    let rr = D2D1_ROUNDED_RECT { rect: rect(PAD, top + 11.0, 3.0, ROW - 22.0), radiusX: 1.5, radiusY: 1.5 };
                    rt.FillRoundedRectangle(&rr, &accent_b);
                }
                if !r.icon.is_empty() {
                    if !self.icons.contains_key(r.icon) {
                        let geo = symbol(r.icon).and_then(|d| build_path(&self.factory, d));
                        self.icons.insert(r.icon, geo);
                    }
                    if let Some(Some(geo)) = self.icons.get(r.icon) {
                        let size = 18.0;
                        rt.SetTransform(&(Matrix3x2::scale(size / 24.0, size / 24.0) * Matrix3x2::translation(18.0, top + (ROW - size) / 2.0)));
                        rt.DrawGeometry(geo, &muted_b, 1.8, self.stroke.as_ref());
                        rt.SetTransform(&Matrix3x2::identity());
                    }
                } else if let Some(f) = &self.glyph_font {
                    rt.DrawText(&wide(&r.glyph), f, &rect(12.0, top, 30.0, ROW), &accent_b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
                let badge_w = if r.badge.is_empty() { 0.0 } else { 130.0 };
                let text_w = (w - 50.0 - 16.0 - if lit { badge_w } else { 0.0 }).max(40.0);
                let two = !r.sub.is_empty();
                if let Some(f) = &self.title_font {
                    let (y, h) = if two { (top + 5.0, 20.0) } else { (top, ROW) };
                    rt.DrawText(&wide(&r.title), f, &rect(50.0, y, text_w, h), &text_b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
                if two {
                    if let Some(f) = &self.sub_font {
                        rt.DrawText(&wide(&r.sub), f, &rect(50.0, top + 24.0, text_w, 17.0), &muted_b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                    }
                }
                if badge_w > 0.0 && lit {
                    if let Some(f) = &self.badge_font {
                        rt.DrawText(&wide(&r.badge), f, &rect(w - 16.0 - badge_w, top, badge_w, ROW), &muted_b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                    }
                }
            }
            let h = self.size.1 as f32 / self.scale;
            rt.DrawRectangle(&rect(0.5, 0.5, w - 1.0, h - 1.0), &line_b, 1.0, None);
            if rt.EndDraw(None, None).is_err() {
                self.rt = None;
            }
        }
    }
}

/// Shows or updates the suggestions under the address field.
pub fn show(o: Show) {
    if o.rows.is_empty() {
        hide();
        return;
    }
    let scale = o.scale.max(0.5);
    let size = (o.w, height_px(o.rows.len(), scale));
    let existing = LIST.with(|l| {
        let mut l = l.try_borrow_mut().ok()?;
        let list = l.as_mut()?;
        list.rows = o.rows.clone();
        list.selected = o.selected;
        list.scale = scale;
        list.width = o.w as f32 / scale;
        list.dark = o.dark;
        list.accent = o.accent;
        list.size = size;
        if list.hover.is_some_and(|h| h >= list.rows.len()) {
            list.hover = None;
        }
        Some(list.hwnd)
    });
    unsafe {
        if let Some(hwnd) = existing {
            let _ = SetWindowPos(hwnd, None, o.x, o.y, size.0, size.1, SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW);
            let _ = InvalidateRect(Some(hwnd), None, false);
            write_test_rows();
            return;
        }
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class = WNDCLASSW {
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(wndproc),
            hInstance: module.into(),
            hCursor: LoadCursorW(None, IDC_HAND).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&class);
        let Ok(factory) = D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) else { return };
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS,
            w!("Orbit suggestions"),
            WS_POPUP,
            o.x,
            o.y,
            size.0,
            size.1,
            Some(o.owner),
            None,
            Some(module.into()),
            None,
        ) else {
            return;
        };
        let corner = DWMWCP_ROUNDSMALL;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as _, std::mem::size_of_val(&corner) as u32);
        let dw = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED).ok();
        let f = |size, weight, align| dw.as_ref().and_then(|d| text_format(d, size, weight, align));
        let list = List {
            hwnd,
            proxy: o.proxy,
            rows: o.rows,
            selected: o.selected,
            hover: None,
            tracking: false,
            width: o.w as f32 / scale,
            scale,
            dark: o.dark,
            accent: o.accent,
            size,
            stroke: round_stroke(&factory),
            factory,
            rt: None,
            title_font: f(13.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING),
            sub_font: f(11.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING),
            badge_font: f(11.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_TRAILING),
            glyph_font: f(16.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER),
            icons: HashMap::new(),
        };
        LIST.with(|l| *l.borrow_mut() = Some(list));
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        write_test_rows();
    }
}

pub fn hide() {
    let taken = LIST.with(|l| l.try_borrow_mut().ok().and_then(|mut l| l.take()));
    if let Some(list) = taken {
        unsafe {
            let _ = DestroyWindow(list.hwnd);
        }
        write_test_rows();
    }
}

/// For end-to-end tests: the list's rows in device pixels, next to the test profile.
fn write_test_rows() {
    let Some(dir) = std::env::var_os("ORBIT_TEST_DATA") else { return };
    let path = std::path::PathBuf::from(dir).join("suggest30.json");
    let data = LIST.with(|l| {
        l.try_borrow().ok().and_then(|l| {
            l.as_ref().map(|list| {
                let rows: Vec<Value> = list
                    .rows
                    .iter()
                    .enumerate()
                    .map(|(i, r)| json!({"title": r.title, "sub": r.sub, "badge": r.badge, "x": 60.0 * list.scale, "y": (PAD + (i as f32 + 0.5) * ROW) * list.scale}))
                    .collect();
                json!({"hwnd": list.hwnd.0 as usize, "selected": list.selected, "rows": rows})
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
        let y_px = ((lparam.0 >> 16) & 0xffff) as i16 as f32;
        match msg {
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                LIST.with(|l| {
                    if let Ok(mut l) = l.try_borrow_mut() {
                        if let Some(list) = l.as_mut().filter(|list| list.hwnd == hwnd) {
                            list.paint();
                        }
                    }
                });
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_MOUSEMOVE | WM_MOUSELEAVE => {
                LIST.with(|l| {
                    if let Ok(mut l) = l.try_borrow_mut() {
                        if let Some(list) = l.as_mut().filter(|list| list.hwnd == hwnd) {
                            let hover = if msg == WM_MOUSELEAVE {
                                list.tracking = false;
                                None
                            } else {
                                if !list.tracking {
                                    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                                    let _ = TrackMouseEvent(&mut t);
                                    list.tracking = true;
                                }
                                row_at(list.rows.len(), y_px / list.scale)
                            };
                            if hover != list.hover {
                                list.hover = hover;
                                let _ = InvalidateRect(Some(hwnd), None, false);
                            }
                        }
                    }
                });
                LRESULT(0)
            }
            // pick on press, like the web list, before the address bar can lose focus
            WM_LBUTTONDOWN => {
                let pick = LIST.with(|l| {
                    let l = l.try_borrow().ok()?;
                    let list = l.as_ref().filter(|list| list.hwnd == hwnd)?;
                    Some((list.proxy.clone(), row_at(list.rows.len(), y_px / list.scale)?))
                });
                if let Some((proxy, i)) = pick {
                    let _ = proxy.send_event(Event::ShortcutValue("omnibox-pick".into(), json!(i)));
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/* ------------------------------------------------------------------ engine */

impl crate::Engine {
    /// The suggestions are native when the address bar is.
    pub(crate) fn native_omni30(&self) -> bool {
        self.menus30() && crate::frame30::active()
    }

    /// Shows the current suggestions under the address field (`anchor` is
    /// the field in interface pixels, times the interface zoom).
    pub(crate) fn omni30(&self, items: &[Value], selected: i64, anchor: [f64; 4]) {
        let sf = self.window.scale_factor();
        let root = {
            use wry::WebViewExtWindows;
            unsafe { GetAncestor(self.chrome.hwnd(), GA_ROOT) }
        };
        let mut p = POINT { x: (anchor[0] * sf).round() as i32, y: ((anchor[1] + anchor[3] + 4.0) * sf).round() as i32 };
        unsafe {
            let _ = ClientToScreen(root, &mut p);
        }
        show(Show {
            owner: root,
            proxy: self.proxy.clone(),
            rows: rows(items, &self.store.preferences.ui_language),
            selected,
            x: p.x,
            y: p.y,
            w: (anchor[2] * sf).round().max(240.0) as i32,
            scale: (sf * self.css23()) as f32,
            dark: self.dark() || self.incognito,
            accent: crate::frame30::accent_of(&self.store.preferences.accent),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions_become_rows() {
        let items = vec![
            json!({"kind": "url", "title": "example.com", "url": "https://example.com"}),
            json!({"kind": "search", "title": "komety", "url": "komety", "engine": "DuckDuckGo"}),
            json!({"kind": "suggest", "title": "komety 2026", "q": "komety 2026", "url": "komety 2026"}),
            json!({"kind": "history", "title": "", "url": "https://www.orbit.test/page"}),
            json!({"kind": "answer", "type": "math", "title": "4", "detail": "2 + 2", "copy": true}),
            json!({"kind": "tab", "title": "Poczta", "url": "https://mail.test/", "tab": 4}),
        ];
        let r = rows(&items, "pl");
        assert_eq!((r[0].icon, r[0].sub.as_str()), ("globe", "example.com"));
        assert_eq!(r[1].sub, "Szukaj w DuckDuckGo");
        assert_eq!((r[2].icon, r[2].badge.as_str()), ("search", ""));
        assert_eq!(r[3].title, "https://www.orbit.test/page");
        assert_eq!(r[3].sub, "orbit.test/page");
        assert_eq!((r[4].glyph.as_str(), r[4].badge.as_str()), ("=", "Kopiuj"));
        assert_eq!(r[5].badge, "Przełącz na kartę");
        let en = rows(&items, "en");
        assert_eq!(en[0].badge, "Open");
        assert!(en[1].sub.ends_with("DuckDuckGo") && !en[1].sub.starts_with("Szukaj"));
    }

    #[test]
    fn rows_are_hit_by_their_middle() {
        assert_eq!(row_at(3, PAD + ROW * 0.5), Some(0));
        assert_eq!(row_at(3, PAD + ROW * 2.5), Some(2));
        assert_eq!(row_at(3, PAD + ROW * 3.5), None);
        assert_eq!(row_at(3, 1.0), None);
        assert_eq!(height_px(2, 1.5), ((2.0 * ROW + 2.0 * PAD) * 1.5f32).round() as i32);
    }
}
