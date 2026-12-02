//! Orbit 0.29 — the side drawers drawn natively: the header of a social panel
//! (title, reload, open in a tab, close) and all of Orbit Known around its
//! chat (wordmark, chat choice, welcome, ready-made prompts, page text to
//! review and insert). The chat or social site itself stays a WebView placed
//! inside this window; the right edge can be dragged to change the width.
//! It sends the same actions the shell's drawers sent.

use crate::Event;
use crate::frame30::{build_path, icon_source, rgb};
use crate::menu30::tr;
use crate::search30::{colorref, colors};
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

const CLASS: PCWSTR = w!("OrbitDrawer30");

pub const PROVIDERS: [(&str, &str, &str); 3] = [("chatgpt", "ChatGPT", "C"), ("claude", "Claude", "A"), ("gemini", "Gemini", "G")];
/// Ready-made prompts: (kind, chip label, instruction).
pub const PROMPTS: [(&str, &str, &str); 4] = [
    ("summary", "Podsumuj", "Podsumuj tę stronę w kilku zwięzłych punktach."),
    ("points", "Najważniejsze", "Wypisz najważniejsze informacje i wnioski z tej strony."),
    ("explain", "Wyjaśnij prościej", "Wyjaśnij treść tej strony prostym językiem, jak dla początkującego."),
    ("translate", "Przetłumacz", "Przetłumacz treść tej strony na język polski. Zachowaj układ akapitów."),
];
const ASK: &str = "Przeczytaj treść tej strony. Za chwilę zadam pytanie na jej temat.";

/// The text Orbit Known types into the chat, as the web drawer composed it.
pub fn compose(lang: &str, kind: &str, ctx: &Value) -> String {
    let instruction = PROMPTS.iter().find(|p| p.0 == kind).map(|p| p.2).unwrap_or(ASK);
    format!(
        "{} {}\n\n{}: {}\n{}: {}\n\n---\n{}\n---",
        tr(lang, instruction),
        tr(lang, "Odpowiadaj po polsku."),
        tr(lang, "Tytuł"),
        ctx["title"].as_str().unwrap_or(""),
        tr(lang, "Adres"),
        ctx["url"].as_str().unwrap_or(""),
        ctx["text"].as_str().unwrap_or("")
    )
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Kind {
    #[default]
    None,
    Social { title: String, loading: bool, error: Option<String> },
    Known { provider: String, preferred: String, error: Option<String>, pending: bool, context: Option<Value>, feedback: Option<String>, page_context: bool },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawerState {
    pub kind: Kind,
    pub dark: bool,
    pub lang: String,
    pub scale: f32,
    pub accent: (u8, u8, u8),
    /// Width of the drawer in CSS pixels (what the width action takes).
    pub css_width: f64,
    /// Space reserved for the header and (Known) the footer, logical px.
    pub header: f32,
    pub footer: f32,
}

/// What the drawer shows for the shell state `s`.
pub fn state_from(s: &Value, scale: f32, accent: (u8, u8, u8), footer: f32) -> DrawerState {
    let p = &s["preferences"];
    let id = s["social"]["activeId"].as_str().unwrap_or("");
    let panel = s["social"]["panels"].as_array().and_then(|a| a.iter().find(|x| x["id"] == id));
    let error = panel.and_then(|x| x["error"].as_str()).map(str::to_string);
    let known = id == "known" || id.starts_with("known-");
    let kind = if id.is_empty() {
        Kind::None
    } else if known {
        if p["aiEnabled"] == false || s["incognito"] == true {
            Kind::None
        } else {
            Kind::Known {
                provider: id.strip_prefix("known-").unwrap_or("").to_string(),
                preferred: p["aiProvider"].as_str().unwrap_or("").to_string(),
                error,
                pending: s["known"]["pending"] == true,
                context: s["known"]["context"].as_object().map(|o| Value::Object(o.clone())),
                feedback: s["known"]["feedback"].as_str().map(str::to_string),
                page_context: p["aiPageContext"] != false,
            }
        }
    } else if let Some(panel) = panel {
        let name = p["socialShortcuts"].as_array().and_then(|a| a.iter().find(|x| x["id"] == id)).and_then(|x| x["name"].as_str()).filter(|n| !n.is_empty());
        Kind::Social { title: name.or(panel["title"].as_str()).unwrap_or("").to_string(), loading: panel["loading"] == true, error }
    } else {
        Kind::None
    };
    let header = match kind {
        Kind::Known { .. } => 100.0,
        _ => 48.0,
    };
    DrawerState {
        footer: if matches!(kind, Kind::Known { .. }) { footer } else { 0.0 },
        kind,
        dark: s["dark"] == true || s["incognito"] == true,
        lang: p["uiLanguage"].as_str().unwrap_or("en").to_string(),
        scale,
        accent,
        css_width: s["social"]["width"].as_f64().unwrap_or(400.0),
        header,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Reload,
    NewTab,
    Close,
    Retry,
    Provider(usize),
    Welcome(usize),
    Chip(usize),
    Attach,
    Clear,
    Insert,
    Grip,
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
    fn d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h }
    }
}

struct Fonts {
    title: Option<IDWriteTextFormat>,
    bold: Option<IDWriteTextFormat>,
    small: Option<IDWriteTextFormat>,
    center: Option<IDWriteTextFormat>,
    center_big: Option<IDWriteTextFormat>,
    wrap: Option<IDWriteTextFormat>,
    wrap_center: Option<IDWriteTextFormat>,
}

struct Drawer {
    hwnd: HWND,
    edit: HWND,
    font: HFONT,
    proxy: EventLoopProxy<Event>,
    factory: ID2D1Factory,
    dwrite: IDWriteFactory,
    fonts: Fonts,
    rt: Option<ID2D1HwndRenderTarget>,
    icons: HashMap<&'static str, Option<ID2D1PathGeometry>>,
    state: DrawerState,
    hits: Vec<(R, Hit)>,
    /// Where the review field and its label go (logical px).
    edit_at: Option<R>,
    label_at: Option<R>,
    hover: Option<Hit>,
    tracking: bool,
    /// Dragging the right edge: (screen x at the start, width at the start).
    drag: Option<(i32, f64)>,
    /// A prompt waiting for the page text, and the text last put in the field.
    pending: Option<&'static str>,
    signature: String,
}

thread_local! {
    static DRAWER: RefCell<Option<Drawer>> = const { RefCell::new(None) };
}

fn with<T: Default>(f: impl FnOnce(&mut Drawer) -> T) -> T {
    DRAWER.with(|d| d.try_borrow_mut().ok().and_then(|mut d| d.as_mut().map(f)).unwrap_or_default())
}

pub fn active() -> bool {
    DRAWER.with(|d| d.borrow().is_some())
}

fn format(dw: &IDWriteFactory, size: f32, weight: DWRITE_FONT_WEIGHT, align: DWRITE_TEXT_ALIGNMENT, wrap: bool) -> Option<IDWriteTextFormat> {
    unsafe {
        let f = dw.CreateTextFormat(w!("Segoe UI"), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("")).ok()?;
        let _ = f.SetTextAlignment(align);
        if wrap {
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
        } else {
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            if let Ok(sign) = dw.CreateEllipsisTrimmingSign(&f) {
                let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
                let _ = f.SetTrimming(&trimming, &sign);
            }
        }
        Some(f)
    }
}

pub fn create(parent: HWND, proxy: EventLoopProxy<Event>) -> bool {
    if active() {
        return true;
    }
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return false };
        let class = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(wndproc), hInstance: module.into(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&class);
        let Ok(hwnd) = CreateWindowExW(WINDOW_EX_STYLE::default(), CLASS, w!("Orbit"), WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN, 0, 0, 10, 10, Some(parent), None, Some(module.into()), None) else {
            return false;
        };
        let (Ok(factory), Ok(dwrite)) = (D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None), DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED)) else {
            let _ = DestroyWindow(hwnd);
            return false;
        };
        let style = WS_CHILD | WS_VSCROLL | WINDOW_STYLE(ES_LEFT as u32 | ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | ES_WANTRETURN as u32);
        let edit = CreateWindowExW(WINDOW_EX_STYLE::default(), w!("EDIT"), w!(""), style, 0, 0, 10, 10, Some(hwnd), None, Some(module.into()), None).unwrap_or_default();
        SendMessageW(edit, 0x00C5 /* EM_LIMITTEXT */, Some(WPARAM(200_000)), None);
        let fonts = Fonts {
            title: format(&dwrite, 15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING, false),
            bold: format(&dwrite, 13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING, false),
            small: format(&dwrite, 12.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING, false),
            center: format(&dwrite, 12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, false),
            center_big: format(&dwrite, 22.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, false),
            wrap: format(&dwrite, 12.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING, true),
            wrap_center: format(&dwrite, 13.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER, true),
        };
        let drawer = Drawer {
            hwnd,
            edit,
            font: HFONT::default(),
            proxy,
            factory,
            dwrite,
            fonts,
            rt: None,
            icons: HashMap::new(),
            state: DrawerState { scale: 1.0, ..Default::default() },
            hits: Vec::new(),
            edit_at: None,
            label_at: None,
            hover: None,
            tracking: false,
            drag: None,
            pending: None,
            signature: String::new(),
        };
        DRAWER.with(|d| *d.borrow_mut() = Some(drawer));
        true
    }
}

pub fn destroy() {
    if let Some(d) = DRAWER.with(|d| d.borrow_mut().take()) {
        unsafe {
            let _ = DestroyWindow(d.hwnd);
            if !d.font.is_invalid() {
                let _ = DeleteObject(d.font.into());
            }
        }
    }
}

/// Places the drawer (device pixels); an empty size hides it.
pub fn set_bounds(x: i32, y: i32, w: i32, h: i32) {
    let Some(hwnd) = DRAWER.with(|d| d.borrow().as_ref().map(|d| d.hwnd)) else { return };
    unsafe {
        if w <= 0 || h <= 0 {
            let _ = ShowWindow(hwnd, SW_HIDE);
            return;
        }
        let _ = SetWindowPos(hwnd, Some(HWND_TOP), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    with(|d| {
        if let Some(rt) = &d.rt {
            if unsafe { rt.Resize(&D2D_SIZE_U { width: w as u32, height: h as u32 }) }.is_err() {
                d.rt = None;
            }
        }
        d.layout();
        d.invalidate();
    });
}

pub fn update(state: DrawerState) {
    let mut send: Option<(EventLoopProxy<Event>, String)> = None;
    with(|d| {
        if d.state.scale != state.scale {
            d.rebuild_font(state.scale);
        }
        // the page text arrived: put it in the field, and into the chat if a prompt waits for it
        if let Kind::Known { context, .. } = &state.kind {
            match context {
                Some(ctx) => {
                    let sig = ctx.to_string();
                    if sig != d.signature {
                        d.signature = sig;
                        let kind = d.pending.take();
                        let text = compose(&state.lang, kind.unwrap_or("ask"), ctx);
                        d.set_edit(&text);
                        if kind.is_some() {
                            send = Some((d.proxy.clone(), text));
                        }
                    }
                }
                None => d.signature.clear(),
            }
        } else {
            d.pending = None;
            d.signature.clear();
        }
        if d.state != state {
            d.state = state;
            d.layout();
            d.invalidate();
        }
    });
    if let Some((proxy, text)) = send {
        let _ = proxy.send_event(Event::ShortcutValue("known-insert".into(), json!(text)));
    }
}

/// For end-to-end tests: what the drawer shows and where (device pixels).
pub fn test_hits() -> Value {
    with(|d| {
        let k = d.state.scale.max(0.5);
        let visible = unsafe { IsWindowVisible(d.hwnd).as_bool() };
        let items: Vec<Value> = d
            .hits
            .iter()
            .map(|(r, h)| {
                let label = match h {
                    Hit::Provider(i) => format!("provider:{}", PROVIDERS[*i].0),
                    Hit::Welcome(i) => format!("welcome:{}", PROVIDERS[*i].0),
                    Hit::Chip(i) => format!("chip:{}", PROMPTS[*i].0),
                    other => format!("{other:?}").to_lowercase(),
                };
                json!({"label": label, "at": [(r.x + r.w / 2.0) * k, (r.y + r.h / 2.0) * k], "enabled": d.enabled(*h)})
            })
            .collect();
        let kind = match &d.state.kind {
            Kind::None => "none",
            Kind::Social { .. } => "social",
            Kind::Known { .. } => "known",
        };
        let title = match &d.state.kind {
            Kind::Social { title, .. } => title.clone(),
            _ => String::new(),
        };
        let edit_shown = unsafe { IsWindowVisible(d.edit).as_bool() };
        json!({"hwnd": d.hwnd.0 as usize, "visible": visible, "kind": kind, "title": title, "items": items, "text": if edit_shown { d.edit_text() } else { String::new() }, "edit": d.edit.0 as usize})
    })
}

impl Drawer {
    fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn rebuild_font(&mut self, scale: f32) {
        unsafe {
            let px = (13.0 * scale.max(0.5)).round() as i32;
            let font = CreateFontW(-px, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, (DEFAULT_PITCH.0 | FF_SWISS.0) as u32, w!("Segoe UI"));
            SendMessageW(self.edit, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
            if !self.font.is_invalid() {
                let _ = DeleteObject(self.font.into());
            }
            self.font = font;
        }
    }

    fn set_edit(&self, text: &str) {
        // the edit control wants Windows line breaks
        let wide: Vec<u16> = text.replace("\r\n", "\n").replace('\n', "\r\n").encode_utf16().chain(Some(0)).collect();
        unsafe {
            let _ = SetWindowTextW(self.edit, PCWSTR(wide.as_ptr()));
        }
    }

    fn edit_text(&self) -> String {
        unsafe {
            let n = GetWindowTextLengthW(self.edit).max(0) as usize;
            let mut buf = vec![0u16; n + 1];
            let got = GetWindowTextW(self.edit, &mut buf).max(0) as usize;
            String::from_utf16_lossy(&buf[..got]).replace("\r\n", "\n")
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

    fn measure(&self, text: &str, font: &Option<IDWriteTextFormat>) -> f32 {
        let Some(f) = font else { return text.chars().count() as f32 * 7.0 };
        let wide: Vec<u16> = text.encode_utf16().collect();
        let Ok(layout) = (unsafe { self.dwrite.CreateTextLayout(&wide, f, 2000.0, 40.0) }) else { return 0.0 };
        let mut m = DWRITE_TEXT_METRICS::default();
        let _ = unsafe { layout.GetMetrics(&mut m) };
        m.widthIncludingTrailingWhitespace.ceil()
    }

    fn enabled(&self, hit: Hit) -> bool {
        match (&self.state.kind, hit) {
            (Kind::Known { page_context, pending, .. }, Hit::Chip(_) | Hit::Attach) => *page_context && !*pending,
            _ => true,
        }
    }

    fn layout(&mut self) {
        let (w, h) = self.size();
        let lang = self.state.lang.clone();
        let mut hits = Vec::new();
        self.edit_at = None;
        self.label_at = None;
        let grip = R { x: w - 8.0, y: 0.0, w: 8.0, h };
        let inner = w - 8.0;
        match self.state.kind.clone() {
            Kind::None => {}
            Kind::Social { error, .. } => {
                let mut x = inner - 12.0 - 30.0;
                for hit in [Hit::Close, Hit::NewTab, Hit::Reload] {
                    hits.push((R { x, y: 9.0, w: 30.0, h: 30.0 }, hit));
                    x -= 34.0;
                }
                if error.is_some() {
                    let bw = self.measure(&tr(&lang, "Spróbuj ponownie"), &self.fonts.center) + 36.0;
                    hits.push((R { x: (inner - bw) / 2.0, y: 48.0 + (h - 48.0) / 2.0 + 24.0, w: bw, h: 34.0 }, Hit::Retry));
                }
            }
            Kind::Known { provider, error, context, .. } => {
                hits.push((R { x: inner - 12.0 - 30.0, y: 11.0, w: 30.0, h: 30.0 }, Hit::Close));
                let mut x = 16.0 + self.measure(&tr(&lang, "Twój czat"), &self.fonts.small) + 12.0;
                for (i, p) in PROVIDERS.iter().enumerate() {
                    let pw = self.measure(p.1, &self.fonts.center) + 22.0;
                    hits.push((R { x, y: 60.0, w: pw, h: 28.0 }, Hit::Provider(i)));
                    x += pw + 6.0;
                }
                let footer_top = h - self.state.footer;
                // the body: welcome without a chosen chat, or the error
                if provider.is_empty() {
                    let bw = (inner - 48.0).min(300.0);
                    let (top, first) = welcome_top(footer_top);
                    for i in 0..PROVIDERS.len() {
                        hits.push((R { x: (inner - bw) / 2.0, y: top + first + i as f32 * 52.0, w: bw, h: 44.0 }, Hit::Welcome(i)));
                    }
                } else if error.is_some() {
                    let bw = self.measure(&tr(&lang, "Spróbuj ponownie"), &self.fonts.center) + 36.0;
                    hits.push((R { x: (inner - bw) / 2.0, y: 100.0 + (footer_top - 100.0) / 2.0 + 16.0, w: bw, h: 34.0 }, Hit::Retry));
                }
                // the footer: prompts, page text, review
                let mut x = 14.0;
                let mut y = footer_top + 12.0;
                for (i, p) in PROMPTS.iter().enumerate() {
                    let cw = self.measure(&tr(&lang, p.1), &self.fonts.center) + 24.0;
                    if x + cw > inner - 14.0 && x > 14.0 {
                        x = 14.0;
                        y += 34.0;
                    }
                    hits.push((R { x, y, w: cw, h: 28.0 }, Hit::Chip(i)));
                    x += cw + 6.0;
                }
                y += 28.0 + 10.0;
                let aw = self.measure(&tr(&lang, "Odczytywanie…"), &self.fonts.center).max(self.measure(&tr(&lang, "Dodaj treść strony"), &self.fonts.center)) + 46.0;
                hits.push((R { x: 14.0, y, w: aw, h: 34.0 }, Hit::Attach));
                if let Kind::Known { pending, .. } = &self.state.kind {
                    if context.is_some() || *pending {
                        hits.push((R { x: 14.0 + aw + 8.0, y: y + 2.0, w: 30.0, h: 30.0 }, Hit::Clear));
                    }
                }
                y += 34.0;
                if context.is_some() {
                    self.label_at = Some(R { x: 14.0, y: y + 6.0, w: inner - 28.0, h: 18.0 });
                    self.edit_at = Some(R { x: 14.0, y: y + 26.0, w: inner - 28.0, h: 84.0 });
                    let iw = self.measure(&format!("{} →", tr(&lang, "Wstaw do czatu")), &self.fonts.center) + 32.0;
                    hits.push((R { x: 14.0, y: y + 116.0, w: iw, h: 32.0 }, Hit::Insert));
                }
            }
        }
        if !matches!(self.state.kind, Kind::None) {
            hits.push((grip, Hit::Grip));
        }
        self.hits = hits;
        // the review field is a real edit control
        let k = self.state.scale.max(0.5);
        unsafe {
            match self.edit_at {
                Some(r) => {
                    let _ = SetWindowPos(self.edit, None, ((r.x + 8.0) * k) as i32, ((r.y + 6.0) * k) as i32, ((r.w - 16.0) * k) as i32, ((r.h - 12.0) * k) as i32, SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                }
                None => {
                    let _ = ShowWindow(self.edit, SW_HIDE);
                }
            }
        }
    }

    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits.iter().find(|(r, _)| r.has(x, y)).map(|(_, h)| *h)
    }

    fn icon(&mut self, name: &'static str) -> Option<ID2D1PathGeometry> {
        if !self.icons.contains_key(name) {
            let src = match name {
                "brain" => Some(crate::rail30::BRAIN),
                "reload" | "close" | "plus" => Some(icon_source(name)),
                _ => crate::menu30::symbol(name),
            };
            let geo = src.and_then(|s| build_path(&self.factory, s));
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
        let inner = w - 8.0;
        let [bg, field, hover, selected, text, muted, line] = colors(self.state.dark);
        let (ar, ag, ab) = self.state.accent;
        let accent = rgb(ar, ag, ab);
        let lang = self.state.lang.clone();
        let state = self.state.clone();
        let hits = self.hits.clone();
        let mut glyphs: Vec<(&'static str, f32, f32, f32, bool)> = Vec::new();
        unsafe {
            rt.BeginDraw();
            rt.Clear(Some(&bg));
            let brush = |c: D2D1_COLOR_F| rt.CreateSolidColorBrush(&c, None).ok();
            let (Some(field_b), Some(hover_b), Some(sel_b), Some(text_b), Some(muted_b), Some(line_b), Some(accent_b), Some(white_b)) =
                (brush(field), brush(hover), brush(selected), brush(text), brush(muted), brush(line), brush(accent), brush(rgb(255, 255, 255)))
            else {
                let _ = rt.EndDraw(None, None);
                return;
            };
            let draw = |s: &str, f: &Option<IDWriteTextFormat>, r: D2D_RECT_F, b: &ID2D1SolidColorBrush| {
                if let Some(f) = f {
                    let wide: Vec<u16> = s.encode_utf16().collect();
                    if !wide.is_empty() {
                        rt.DrawText(&wide, f, &r, b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                    }
                }
            };
            let pill = |r: &R, radius: f32, b: &ID2D1SolidColorBrush| rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius }, b);
            let outline = |r: &R, radius: f32, b: &ID2D1SolidColorBrush| rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius }, b, 1.0, None);
            // the drawer's right edge
            rt.FillRectangle(&D2D_RECT_F { left: inner + 3.0, top: 0.0, right: inner + 4.0, bottom: h }, if matches!(self.hover, Some(Hit::Grip)) || self.drag.is_some() { &accent_b } else { &line_b });
            let header = state.header;
            rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: header - 1.0, right: inner, bottom: header }, &line_b);
            match &state.kind {
                Kind::None => {}
                Kind::Social { title, loading, error } => {
                    let right = hits.iter().filter(|(_, k)| matches!(k, Hit::Reload)).map(|(r, _)| r.x).next().unwrap_or(inner);
                    draw(title, &self.fonts.bold, D2D_RECT_F { left: 16.0, top: 0.0, right: right - 8.0, bottom: 48.0 }, &text_b);
                    for (r, k) in &hits {
                        let name = match k {
                            Hit::Reload => "reload",
                            Hit::NewTab => "external",
                            Hit::Close => "close",
                            _ => continue,
                        };
                        if self.hover == Some(*k) {
                            pill(r, 7.0, &hover_b);
                        }
                        glyphs.push((name, r.x + 7.0, r.y + 7.0, 16.0, *k == Hit::Reload && *loading));
                    }
                    if let Some(e) = error {
                        let mid = 48.0 + (h - 48.0) / 2.0;
                        draw(&tr(&lang, "Nie udało się otworzyć panelu."), &self.fonts.wrap_center, D2D_RECT_F { left: 20.0, top: mid - 34.0, right: inner - 20.0, bottom: mid - 14.0 }, &text_b);
                        draw(e, &self.fonts.wrap_center, D2D_RECT_F { left: 20.0, top: mid - 12.0, right: inner - 20.0, bottom: mid + 20.0 }, &muted_b);
                    }
                }
                Kind::Known { provider, preferred, error, pending, context, feedback, page_context } => {
                    glyphs.push(("brain", 16.0, 15.0, 22.0, true));
                    draw("Orbit Known", &self.fonts.title, D2D_RECT_F { left: 46.0, top: 0.0, right: inner - 50.0, bottom: 52.0 }, &text_b);
                    rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: 52.0, right: inner, bottom: 53.0 }, &line_b);
                    draw(&tr(&lang, "Twój czat"), &self.fonts.small, D2D_RECT_F { left: 16.0, top: 60.0, right: 120.0, bottom: 88.0 }, &muted_b);
                    let footer_top = h - state.footer;
                    rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: footer_top, right: inner, bottom: footer_top + 1.0 }, &line_b);
                    if provider.is_empty() {
                        let (top, first) = welcome_top(footer_top);
                        // without room, the emblem goes first
                        let t = if first < 170.0 { top - 84.0 } else { top };
                        if first >= 170.0 {
                            let c = windows_numerics::Vector2 { X: inner / 2.0, Y: top + 46.0 };
                            rt.FillEllipse(&D2D1_ELLIPSE { point: c, radiusX: 30.0, radiusY: 30.0 }, &sel_b);
                            glyphs.push(("brain", inner / 2.0 - 16.0, top + 30.0, 32.0, true));
                        }
                        draw("Orbit Known", &self.fonts.center_big, D2D_RECT_F { left: 0.0, top: t + 84.0, right: inner, bottom: t + 116.0 }, &text_b);
                        draw(&format!("{}\n{}", tr(&lang, "Twoje pomysły."), tr(&lang, "Twój ulubiony czat.")), &self.fonts.wrap_center, D2D_RECT_F { left: 16.0, top: t + 120.0, right: inner - 16.0, bottom: t + 164.0 }, &muted_b);
                        let last = hits.iter().filter(|(_, k)| matches!(k, Hit::Welcome(_))).map(|(r, _)| r.y + r.h).fold(0.0, f32::max);
                        if last + 52.0 <= footer_top {
                            draw(&tr(&lang, "Zaloguj się na stronie wybranego dostawcy, aby wrócić do swoich rozmów."), &self.fonts.wrap_center, D2D_RECT_F { left: 24.0, top: last + 12.0, right: inner - 24.0, bottom: footer_top - 4.0 }, &muted_b);
                        }
                    } else if error.is_some() {
                        let mid = 100.0 + (footer_top - 100.0) / 2.0;
                        draw(&tr(&lang, "Nie udało się otworzyć czatu."), &self.fonts.wrap_center, D2D_RECT_F { left: 20.0, top: mid - 22.0, right: inner - 20.0, bottom: mid + 4.0 }, &text_b);
                    }
                    for (r, k) in &hits {
                        let hovered = self.hover == Some(*k);
                        let enabled = *page_context && !*pending;
                        match k {
                            Hit::Close => {
                                if hovered {
                                    pill(r, 7.0, &hover_b);
                                }
                                glyphs.push(("close", r.x + 7.0, r.y + 7.0, 16.0, false));
                            }
                            Hit::Provider(i) => {
                                let on = provider == PROVIDERS[*i].0;
                                pill(r, 14.0, if on { &accent_b } else if hovered { &hover_b } else { &field_b });
                                draw(PROVIDERS[*i].1, &self.fonts.center, r.d2d(), if on { &white_b } else { &text_b });
                                if !on && preferred == PROVIDERS[*i].0 {
                                    rt.FillEllipse(&D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: r.x + r.w - 7.0, Y: r.y + 7.0 }, radiusX: 3.0, radiusY: 3.0 }, &accent_b);
                                }
                            }
                            Hit::Welcome(i) => {
                                pill(r, 10.0, if hovered { &hover_b } else { &field_b });
                                outline(r, 10.0, &line_b);
                                let c = windows_numerics::Vector2 { X: r.x + 24.0, Y: r.y + r.h / 2.0 };
                                rt.FillEllipse(&D2D1_ELLIPSE { point: c, radiusX: 13.0, radiusY: 13.0 }, &accent_b);
                                draw(PROVIDERS[*i].2, &self.fonts.center, D2D_RECT_F { left: r.x + 11.0, top: r.y, right: r.x + 37.0, bottom: r.y + r.h }, &white_b);
                                draw(PROVIDERS[*i].1, &self.fonts.bold, D2D_RECT_F { left: r.x + 48.0, top: r.y, right: r.x + r.w - 30.0, bottom: r.y + r.h }, &text_b);
                                draw("→", &self.fonts.center, D2D_RECT_F { left: r.x + r.w - 30.0, top: r.y, right: r.x + r.w - 8.0, bottom: r.y + r.h }, &muted_b);
                            }
                            Hit::Retry => {
                                pill(r, 8.0, if hovered { &sel_b } else { &field_b });
                                outline(r, 8.0, &line_b);
                                draw(&tr(&lang, "Spróbuj ponownie"), &self.fonts.center, r.d2d(), &text_b);
                            }
                            Hit::Chip(i) => {
                                pill(r, 14.0, if hovered && enabled { &sel_b } else { &field_b });
                                outline(r, 14.0, &line_b);
                                draw(&tr(&lang, PROMPTS[*i].1), &self.fonts.center, r.d2d(), if enabled { &text_b } else { &muted_b });
                            }
                            Hit::Attach => {
                                pill(r, 8.0, if hovered && enabled { &sel_b } else { &field_b });
                                outline(r, 8.0, &line_b);
                                glyphs.push(("plus", r.x + 12.0, r.y + 9.0, 16.0, false));
                                let label = if *pending { tr(&lang, "Odczytywanie…") } else { tr(&lang, "Dodaj treść strony") };
                                draw(&label, &self.fonts.center, D2D_RECT_F { left: r.x + 30.0, top: r.y, right: r.x + r.w - 8.0, bottom: r.y + r.h }, if enabled { &text_b } else { &muted_b });
                            }
                            Hit::Clear => {
                                if hovered {
                                    pill(r, 7.0, &hover_b);
                                }
                                glyphs.push(("close", r.x + 7.0, r.y + 7.0, 16.0, false));
                            }
                            Hit::Insert => {
                                pill(r, 8.0, &accent_b);
                                draw(&format!("{} →", tr(&lang, "Wstaw do czatu")), &self.fonts.center, r.d2d(), &white_b);
                            }
                            _ => {}
                        }
                    }
                    if let (Some(l), Some(e)) = (self.label_at, self.edit_at) {
                        draw(&tr(&lang, "Treść do przekazania"), &self.fonts.small, l.d2d(), &muted_b);
                        pill(&e, 8.0, &field_b);
                        outline(&e, 8.0, &line_b);
                    }
                    let note = feedback.clone().unwrap_or_else(|| {
                        tr(
                            &lang,
                            if !*page_context {
                                "Dostęp do treści stron jest wyłączony w ustawieniach SI."
                            } else if context.is_some() {
                                "Tekst trafia do pola czatu. Wyślesz go sam."
                            } else {
                                "Treść strony dołączasz samodzielnie. Nic nie jest wysyłane automatycznie."
                            },
                        )
                    });
                    let below = hits.iter().filter(|(_, k)| matches!(k, Hit::Attach | Hit::Insert)).map(|(r, _)| r.y + r.h).fold(footer_top, f32::max);
                    draw(&note, &self.fonts.wrap, D2D_RECT_F { left: 14.0, top: below + 8.0, right: inner - 14.0, bottom: h - 4.0 }, &muted_b);
                }
            }
            for (name, x, y, size, strong) in glyphs {
                if let Some(g) = self.icon(name) {
                    let k = size / 24.0;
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

    fn click(&mut self, hit: Hit) {
        if !self.enabled(hit) {
            return;
        }
        let lang = self.state.lang.clone();
        match hit {
            Hit::Reload | Hit::Retry => self.send("social-reload", Value::Null),
            Hit::NewTab => self.send("social-new-tab", Value::Null),
            Hit::Close => self.send("social-close", Value::Null),
            Hit::Provider(i) | Hit::Welcome(i) => self.send("known-provider", json!(PROVIDERS[i].0)),
            Hit::Chip(i) => {
                let kind = PROMPTS[i].0;
                match &self.state.kind {
                    Kind::Known { context: Some(ctx), .. } => {
                        let text = compose(&lang, kind, ctx);
                        self.set_edit(&text);
                        self.send("known-insert", json!(text));
                    }
                    _ => {
                        self.pending = Some(kind);
                        self.send("known-attach", Value::Null);
                    }
                }
            }
            Hit::Attach => {
                self.pending = Some("ask");
                self.signature.clear();
                self.send("known-attach", Value::Null);
            }
            Hit::Clear => {
                self.pending = None;
                self.send("known-clear", Value::Null);
            }
            Hit::Insert => {
                let text = self.edit_text();
                if !text.trim().is_empty() {
                    self.send("known-insert", json!(text));
                }
            }
            Hit::Grip => {}
        }
    }
}

/// Where the welcome starts and how far down its first button is: the full
/// welcome (emblem, title, buttons, hint) is 330 px tall, the compact one 246.
fn welcome_top(footer_top: f32) -> (f32, f32) {
    let room = footer_top - 100.0;
    if room >= 340.0 { (100.0 + (room - 330.0) / 2.0, 170.0) } else { (100.0 + ((room - 246.0) / 2.0).max(8.0), 86.0) }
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
                with(|d| d.paint());
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_SETCURSOR if (lparam.0 & 0xffff) as u32 == HTCLIENT => {
                let grip = with(|d| d.hover == Some(Hit::Grip) || d.drag.is_some());
                SetCursor(LoadCursorW(None, if grip { IDC_SIZEWE } else { IDC_ARROW }).ok());
                LRESULT(1)
            }
            WM_MOUSEMOVE => {
                let width = with(|d| {
                    if !d.tracking {
                        let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut tme);
                        d.tracking = true;
                    }
                    if let Some((start_x, start_w)) = d.drag {
                        let mut pt = windows::Win32::Foundation::POINT::default();
                        let _ = GetCursorPos(&mut pt);
                        // the width action takes CSS pixels; screen pixels are device pixels
                        let css_per_device = d.state.css_width as f32 / d.size().0.max(1.0) / d.state.scale.max(0.5);
                        return Some(start_w + ((pt.x - start_x) as f32 * css_per_device) as f64);
                    }
                    let (x, y) = logical(lparam, d.state.scale);
                    let hit = d.hit(x, y);
                    if hit != d.hover {
                        d.hover = hit;
                        d.invalidate();
                    }
                    None
                });
                if let Some(w) = width {
                    with(|d| d.send("social-width23", json!({"w": w})));
                }
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                with(|d| {
                    d.tracking = false;
                    if d.drag.is_none() && d.hover.take().is_some() {
                        d.invalidate();
                    }
                });
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                with(|d| {
                    let (x, y) = logical(lparam, d.state.scale);
                    if d.hit(x, y) == Some(Hit::Grip) {
                        let mut pt = windows::Win32::Foundation::POINT::default();
                        let _ = GetCursorPos(&mut pt);
                        d.drag = Some((pt.x, d.state.css_width));
                        SetCapture(hwnd);
                    }
                });
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let done = with(|d| {
                    if let Some((start_x, start_w)) = d.drag.take() {
                        let mut pt = windows::Win32::Foundation::POINT::default();
                        let _ = GetCursorPos(&mut pt);
                        let css_per_device = d.state.css_width as f32 / d.size().0.max(1.0) / d.state.scale.max(0.5);
                        d.invalidate();
                        return Some(start_w + ((pt.x - start_x) as f32 * css_per_device) as f64);
                    }
                    let (x, y) = logical(lparam, d.state.scale);
                    if let Some(hit) = d.hit(x, y) {
                        d.click(hit);
                    }
                    None
                });
                if let Some(w) = done {
                    let _ = ReleaseCapture();
                    with(|d| d.send("social-width23", json!({"w": w, "done": true})));
                }
                LRESULT(0)
            }
            WM_LBUTTONDBLCLK => {
                with(|d| {
                    let (x, y) = logical(lparam, d.state.scale);
                    if d.hit(x, y) == Some(Hit::Grip) {
                        d.send("social-width23", json!({"w": 860, "done": true}));
                    }
                });
                LRESULT(0)
            }
            WM_CAPTURECHANGED => {
                with(|d| {
                    if d.drag.take().is_some() {
                        d.invalidate();
                    }
                });
                LRESULT(0)
            }
            WM_CTLCOLOREDIT => {
                let dark = with(|d| Some(d.state.dark)).unwrap_or(false);
                let c = colors(dark);
                let hdc = HDC(wparam.0 as *mut _);
                SetTextColor(hdc, colorref(c[4]));
                SetBkColor(hdc, colorref(c[1]));
                SetDCBrushColor(hdc, colorref(c[1]));
                LRESULT(GetStockObject(DC_BRUSH).0 as isize)
            }
            WM_SIZE => {
                with(|d| {
                    if let Some(rt) = &d.rt {
                        let w = (lparam.0 & 0xffff) as u32;
                        let h = ((lparam.0 >> 16) & 0xffff) as u32;
                        if rt.Resize(&D2D_SIZE_U { width: w.max(1), height: h.max(1) }).is_err() {
                            d.rt = None;
                        }
                    }
                    d.layout();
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
    fn drawers_follow_the_shell_state() {
        let mut s = json!({"dark": false, "incognito": false, "preferences": {"uiLanguage": "pl", "aiEnabled": true, "aiProvider": "claude", "aiPageContext": true,
            "socialShortcuts": [{"id": "s1", "name": "Czat"}]},
            "social": {"activeId": "s1", "width": 420, "panels": [{"id": "s1", "title": "Strona", "loading": false, "error": null}]},
            "known": {"pending": false, "context": null, "feedback": null}});
        let st = state_from(&s, 1.0, (1, 2, 3), 184.0);
        assert_eq!(st.kind, Kind::Social { title: "Czat".into(), loading: false, error: None });
        assert_eq!((st.header, st.footer, st.css_width), (48.0, 0.0, 420.0));
        s["social"]["activeId"] = json!("known");
        let st = state_from(&s, 1.0, (1, 2, 3), 184.0);
        assert!(matches!(&st.kind, Kind::Known { provider, preferred, .. } if provider.is_empty() && preferred == "claude"));
        assert_eq!((st.header, st.footer), (100.0, 184.0));
        s["preferences"]["aiEnabled"] = json!(false);
        assert_eq!(state_from(&s, 1.0, (1, 2, 3), 184.0).kind, Kind::None);
        s["social"]["activeId"] = Value::Null;
        assert_eq!(state_from(&s, 1.0, (1, 2, 3), 184.0).kind, Kind::None);
    }

    #[test]
    fn known_prompts_carry_the_page() {
        let ctx = json!({"title": "Przepisy", "url": "https://a.test/", "text": "Treść"});
        let text = compose("pl", "summary", &ctx);
        assert!(text.starts_with("Podsumuj tę stronę w kilku zwięzłych punktach. Odpowiadaj po polsku."));
        assert!(text.contains("Tytuł: Przepisy\nAdres: https://a.test/\n\n---\nTreść\n---"));
        assert!(compose("pl", "other", &ctx).starts_with("Przeczytaj treść tej strony."));
    }
}
