//! Orbit 0.29 — native new tab page. A window drawn by Rust with Direct2D
//! over the page area while the active tab is orbit://newtab, instead of the
//! start page inside the shell WebView.
//!
//! It has the date, Orbit's mark, a search field, the shortcuts (open, edit,
//! move, remove, add), the getting-started tips, the corner widgets (clock,
//! weather, time on sites, blocked ads — dragged between corners) and the
//! Customize button, and draws the chosen wallpaper. Whenever an Orbit web
//! page, split view or a private window is on screen it steps aside and the
//! web start page underneath shows instead.

use crate::Event;
use crate::frame30::{build_path, decode_bitmap, rgb};
use crate::menu30::{rect, tr, wide};
use crate::search30::{colorref, colors, text_format};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::HashMap, sync::OnceLock};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Globalization::{GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS},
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
    core::{Interface, PCWSTR, w},
};
use windows_numerics::Matrix3x2;
use winit::event_loop::EventLoopProxy;

/* -------------------------------------------------------------------- data */

/// English source text of the web start page, translated through the
/// locale tables (Polish keys go through `tr` directly).
pub fn t(lang: &str, s: &str) -> String {
    static PL: OnceLock<HashMap<String, String>> = OnceLock::new();
    match s.strip_prefix('@') {
        Some(k) if lang == "pl" || lang.is_empty() => PL.get_or_init(|| crate::menu30::load_locale("pl")).get(k).cloned().unwrap_or_else(|| k.to_string()),
        Some(k) => tr(lang, k),
        None => tr(lang, s),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shortcut {
    pub id: String,
    pub title: String,
    pub url: String,
    pub icon: Option<String>,
}

/// The start shortcuts with the favicons Orbit already keeps.
pub fn shortcuts(state: &Value) -> Vec<Shortcut> {
    let icons = &state["favicons"];
    state["preferences"]["startShortcuts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| {
            let url = s["url"].as_str().unwrap_or("").to_string();
            let icon = crate::favicons::origin(&url).and_then(|o| icons[o.as_str()].as_str().map(str::to_string));
            Shortcut { id: s["id"].as_str().unwrap_or("").into(), title: s["title"].as_str().unwrap_or("").into(), url, icon }
        })
        .collect()
}

/// A shortcut address as the web dialog accepts it, or None.
pub fn shortcut_url(input: &str) -> Option<String> {
    let mut v = input.trim().to_string();
    let schemed = v.find(':').is_some_and(|i| {
        let s = &v[..i];
        !s.is_empty() && s.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && s.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
    });
    if !schemed {
        v = format!("https://{v}");
    }
    let u = url::Url::parse(&v).ok()?;
    let host = u.host_str()?;
    let ok = matches!(u.scheme(), "http" | "https") && u.username().is_empty() && u.password().is_none() && !["orbit.shell", "orbit.pages", "orbit.assets"].contains(&host) && u.as_str().len() <= 2048;
    ok.then(|| u.to_string())
}

/// How many shortcut columns fit in the hero column (as the web page counts).
pub fn columns(hero_w: f32) -> usize {
    (((hero_w - 25.0) / 107.0).floor() as i64).clamp(3, 8) as usize
}

/// The getting-started tips still to show.
pub fn tips(state: &Value) -> Vec<&'static str> {
    let p = &state["preferences"];
    if state["incognito"].as_bool() == Some(true) || p["setupComplete"].as_bool() != Some(true) || p["showTips"].as_bool() == Some(false) {
        return Vec::new();
    }
    let dismissed: Vec<&str> = p["dismissedTips"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    ["default-browser", "pin-taskbar"].into_iter().filter(|id| !dismissed.contains(id)).collect()
}

/// The widgets on screen: (id, corner), in the order they stack.
pub fn widgets(state: &Value) -> Vec<(String, String)> {
    let x = &state["x27"];
    x["widgets"]["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|i| i["on"].as_bool() == Some(true) && !(i["id"] == "time" && x["time"].is_null()))
        .filter_map(|i| Some((i["id"].as_str()?.to_string(), i["corner"].as_str().filter(|c| ["tl", "tr", "bl", "br"].contains(c))?.to_string())))
        .collect()
}

/// The widget list after moving one to a corner (shown, at the end of it).
pub fn moved(state: &Value, id: &str, corner: &str) -> Value {
    let mut items: Vec<Value> = state["x27"]["widgets"]["items"].as_array().cloned().unwrap_or_default();
    let Some(at) = items.iter().position(|i| i["id"] == id) else { return json!(items) };
    let mut me = items.remove(at);
    me["corner"] = json!(corner);
    me["on"] = json!(true);
    let after = items.iter().rposition(|i| i["corner"] == corner).map(|k| k + 1).unwrap_or(items.len());
    items.insert(after, me);
    json!(items)
}

/// "45 min", "2 h 5 min".
pub fn duration(sec: f64) -> String {
    let m = (sec.max(0.0) / 60.0).round() as i64;
    if m >= 60 { format!("{} h {} min", m / 60, m % 60) } else { format!("{m} min") }
}

/// A count with the language's thousands separator.
pub fn number(lang: &str, n: i64) -> String {
    let digits = n.abs().to_string();
    let sep = match lang {
        "en" => ",",
        "de" => ".",
        "es" if digits.len() > 4 => ".",
        "es" => "",
        _ => "\u{a0}",
    };
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push_str(sep);
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

pub fn weather_look(code: i64, day: bool) -> (&'static str, &'static str) {
    match code {
        0 => (if day { "☀️" } else { "🌙" }, "Bezchmurnie"),
        1 | 2 => (if day { "🌤️" } else { "☁️" }, "Przeważnie pogodnie"),
        3 => ("☁️", "Pochmurno"),
        45 | 48 => ("🌫️", "Mgła"),
        51..=57 => ("🌦️", "Mżawka"),
        61..=67 => ("🌧️", "Deszcz"),
        71..=77 => ("🌨️", "Śnieg"),
        80..=82 => ("🌦️", "Przelotny deszcz"),
        85 | 86 => ("🌨️", "Przelotny śnieg"),
        c if c >= 95 => ("⛈️", "Burza"),
        _ => ("🌡️", "Pogoda"),
    }
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// "wtorek, 1 grudnia" / "Tuesday, December 1".
pub fn date_text(lang: &str, ms: i64) -> String {
    let Some(st) = crate::history30::local(ms) else { return String::new() };
    let name: Vec<u16> = crate::history30::locale(lang).encode_utf16().chain([0]).collect();
    let pattern = match lang {
        "en" => "dddd, MMMM d",
        "de" => "dddd, d. MMMM",
        "es" => "dddd, d 'de' MMMM",
        _ => "dddd, d MMMM",
    };
    let format: Vec<u16> = pattern.encode_utf16().chain([0]).collect();
    let mut buf = [0u16; 128];
    let n = unsafe { GetDateFormatEx(PCWSTR(name.as_ptr()), Default::default(), Some(&st), PCWSTR(format.as_ptr()), Some(&mut buf), None) };
    String::from_utf16_lossy(&buf[..(n.max(1) - 1) as usize])
}

/// "07:41" / "7:41 AM".
pub fn clock_text(lang: &str, ms: i64) -> String {
    let Some(st) = crate::history30::local(ms) else { return String::new() };
    let name: Vec<u16> = crate::history30::locale(lang).encode_utf16().chain([0]).collect();
    let pattern: Option<Vec<u16>> = (lang != "en").then(|| "HH':'mm".encode_utf16().chain([0]).collect());
    let mut buf = [0u16; 64];
    let n = unsafe {
        match &pattern {
            Some(p) => GetTimeFormatEx(PCWSTR(name.as_ptr()), TIME_NOSECONDS, Some(&st), PCWSTR(p.as_ptr()), Some(&mut buf)),
            None => GetTimeFormatEx(PCWSTR(name.as_ptr()), TIME_NOSECONDS, Some(&st), None, Some(&mut buf)),
        }
    };
    String::from_utf16_lossy(&buf[..(n.max(1) - 1) as usize])
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// The values the page shows, cut from the full state.
fn compact(state: &Value) -> Value {
    let p = &state["preferences"];
    json!({
        "preferences": {
            "uiLanguage": p["uiLanguage"], "startShortcuts": p["startShortcuts"], "showShortcuts": p["showShortcuts"], "shortcutRows": p["shortcutRows"],
            "showTips": p["showTips"], "dismissedTips": p["dismissedTips"], "setupComplete": p["setupComplete"], "wallpaper": p["wallpaper"],
        },
        "favicons": shortcuts(state).iter().map(|s| s.icon.clone()).collect::<Vec<_>>(),
        "x27": state["x27"],
        "incognito": state["incognito"],
        "dark": state["dark"].as_bool().unwrap_or(false),
    })
}

/* ------------------------------------------------------------------ window */

const CLASS: PCWSTR = w!("OrbitNewTab30");
const WIDGET_W: f32 = 234.0;
const SLOT: f32 = 107.0;
const ROW_H: f32 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Search,
    Go,
    Shortcut(usize),
    More(usize),
    Add,
    MenuItem(usize),
    TipClose(usize),
    TipAction(usize),
    Widget(usize),
    WidgetAction(usize),
    Customize,
    DialogTitle,
    DialogUrl,
    Cancel,
    Save,
    GuideOk,
}

/// Where everything is (logical pixels in the window).
#[derive(Clone, Debug, Default)]
struct Layout {
    emblem: (f32, f32, f32, f32),
    word_y: f32,
    search: (f32, f32, f32, f32),
    tiles: Vec<(f32, f32)>,
    add: Option<(f32, f32)>,
    tips: Vec<(f32, f32, f32, f32)>,
    widgets: Vec<(f32, f32, f32, f32)>,
    customize: (f32, f32, f32, f32),
    content_h: f32,
}

enum Overlay {
    /// The shortcut menu: (shortcut index).
    Menu(usize),
    /// The add / edit dialog: (shortcut id being edited, error).
    Dialog(Option<String>, Option<String>),
    /// How to pin Orbit to the taskbar.
    Guide,
}

struct Drag {
    widget: usize,
    from: (f32, f32),
    at: (f32, f32),
    started: bool,
}

struct Page {
    hwnd: HWND,
    owner: HWND,
    search: HWND,
    title_edit: HWND,
    url_edit: HWND,
    proxy: EventLoopProxy<Event>,
    lang: String,
    data: Value,
    shortcuts: Vec<Shortcut>,
    tips: Vec<&'static str>,
    widgets: Vec<(String, String)>,
    overlay: Option<Overlay>,
    drag: Option<Drag>,
    scroll: f32,
    hover: Option<Hit>,
    tracking: bool,
    shown: bool,
    minute: String,
    scale: f32,
    dark: bool,
    accent: (u8, u8, u8),
    factory: ID2D1Factory,
    dw: Option<IDWriteFactory>,
    rt: Option<ID2D1HwndRenderTarget>,
    stroke: Option<ID2D1StrokeStyle>,
    fonts: HashMap<&'static str, Option<IDWriteTextFormat>>,
    icons: HashMap<&'static str, Option<ID2D1PathGeometry>>,
    bitmaps: HashMap<String, Option<ID2D1Bitmap>>,
    wallpaper: Option<(String, Option<ID2D1Bitmap>)>,
    edit_font: HFONT,
}

thread_local! {
    static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) };
}

/// Colors of the page: (text, muted, card, line, field).
struct Palette {
    text: D2D1_COLOR_F,
    muted: D2D1_COLOR_F,
    card: D2D1_COLOR_F,
    line: D2D1_COLOR_F,
    field: D2D1_COLOR_F,
}

fn alpha(mut c: D2D1_COLOR_F, a: f32) -> D2D1_COLOR_F {
    c.a = a;
    c
}

fn fonts(dw: &Option<IDWriteFactory>) -> HashMap<&'static str, Option<IDWriteTextFormat>> {
    let f = |size, weight, align| dw.as_ref().and_then(|d| text_format(d, size, weight, align));
    let wrap = |size, weight| {
        f(size, weight, DWRITE_TEXT_ALIGNMENT_LEADING).inspect(|f| unsafe {
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
        })
    };
    HashMap::from([
        ("word", f(50.0, DWRITE_FONT_WEIGHT_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("date", f(12.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_TRAILING)),
        ("tile", f(12.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER)),
        ("more", f(13.0, DWRITE_FONT_WEIGHT_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER)),
        ("menu", f(13.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("tip-title", f(13.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("tip", wrap(12.5, DWRITE_FONT_WEIGHT_NORMAL)),
        ("link", f(12.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("big", f(34.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("sub", f(12.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("label", f(11.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("split-n", f(15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("emoji", f(30.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER)),
        ("right", f(12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_TRAILING)),
        ("button", f(13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER)),
        ("dialog", f(17.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("field-label", f(12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("text", wrap(13.0, DWRITE_FONT_WEIGHT_NORMAL)),
    ])
}

/// A whole picture (wallpaper) as a bitmap, at most 2560 px wide.
fn decode_picture(rt: &ID2D1HwndRenderTarget, bytes: &[u8]) -> Option<ID2D1Bitmap> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.width() > 2560 { img.resize(2560, 2560, image::imageops::FilterType::Triangle) } else { img };
    let img = img.into_rgba8();
    let (w, h) = img.dimensions();
    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
    for p in img.pixels() {
        bgra.extend_from_slice(&[p[2], p[1], p[0], 255]);
    }
    unsafe {
        rt.CreateBitmap(
            D2D_SIZE_U { width: w, height: h },
            Some(bgra.as_ptr() as *const _),
            w * 4,
            &D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, dpiX: 96.0, dpiY: 96.0 },
        )
        .ok()
    }
}

fn wallpaper_bytes(name: &str) -> Option<Vec<u8>> {
    Some(match name {
        "orion" => include_bytes!("../ui/wallpapers/orion.jpg").to_vec(),
        "earth" => include_bytes!("../ui/wallpapers/earth.jpg").to_vec(),
        "galaxy" => include_bytes!("../ui/wallpapers/galaxy.jpg").to_vec(),
        "moon" => include_bytes!("../ui/wallpapers/moon.jpg").to_vec(),
        "custom" => crate::assets::image("wallpaper")?,
        _ => return None,
    })
}

impl Page {
    fn size(&self) -> (f32, f32) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        ((rc.right - rc.left) as f32 / self.scale, (rc.bottom - rc.top) as f32 / self.scale)
    }
    fn font(&self, name: &str) -> Option<IDWriteTextFormat> {
        self.fonts.get(name).cloned().flatten()
    }
    fn tx(&self, s: &str) -> String {
        t(&self.lang, s)
    }
    fn wallpaper_name(&self) -> String {
        self.data["preferences"]["wallpaper"].as_str().unwrap_or("none").to_string()
    }
    fn photo(&self) -> bool {
        matches!(self.wallpaper_name().as_str(), "orion" | "earth" | "galaxy" | "moon" | "custom")
    }
    fn palette(&self) -> Palette {
        let [card, page, _, _, text, muted, line] = colors(self.dark);
        match self.wallpaper_name().as_str() {
            "orion" | "earth" | "galaxy" | "moon" | "custom" => Palette {
                text: rgb(0xff, 0xff, 0xff),
                muted: rgb(0xe0, 0xe3, 0xeb),
                card: alpha(rgb(0x1c, 0x1e, 0x24), 0.62),
                line: alpha(rgb(0xff, 0xff, 0xff), 0.16),
                field: rgb(0x26, 0x28, 0x2f),
            },
            "sky" | "sand" | "lavender" => Palette {
                text: rgb(0x30, 0x36, 0x40),
                muted: rgb(0x4e, 0x58, 0x68),
                card: alpha(rgb(0xff, 0xff, 0xff), 0.79),
                line: alpha(rgb(0, 0, 0), 0.08),
                field: rgb(0xfb, 0xfc, 0xfd),
            },
            _ => Palette { text, muted, card, line, field: if self.dark { page } else { card } },
        }
    }
    fn background(&self) -> D2D1_COLOR_F {
        match self.wallpaper_name().as_str() {
            "sky" => rgb(0xb7, 0xd9, 0xf1),
            "sand" => rgb(0xe9, 0xdc, 0xc7),
            "lavender" => rgb(0xd3, 0xcc, 0xeb),
            "orion" | "earth" | "galaxy" | "moon" | "custom" => rgb(0x10, 0x12, 0x18),
            _ => colors(self.dark)[1],
        }
    }
    fn measure(&self, s: &str, font: &str, max: f32) -> (f32, f32) {
        let (Some(dw), Some(f)) = (self.dw.as_ref(), self.font(font)) else {
            return (s.chars().count() as f32 * 7.0, 18.0);
        };
        unsafe {
            dw.CreateTextLayout(&wide(s), &f, max.max(1.0), 10_000.0)
                .ok()
                .and_then(|l| {
                    let mut m = DWRITE_TEXT_METRICS::default();
                    l.GetMetrics(&mut m).ok().map(|_| (m.widthIncludingTrailingWhitespace, m.height))
                })
                .unwrap_or((0.0, 0.0))
        }
    }
    fn widgets_shown(&self) -> bool {
        self.size().0 >= 980.0
    }
    fn widget_h(&self, id: &str) -> f32 {
        let x = &self.data["x27"];
        match id {
            "clock" => 92.0,
            "blocked" => 150.0,
            "weather" if x["widgets"]["city"].is_null() => 122.0,
            "weather" if x["weather"]["temp"].is_null() => if x["weather"]["error"].as_bool() == Some(true) || x["weather"]["error"].is_string() { 122.0 } else { 84.0 },
            "weather" => 130.0,
            "time" => 100.0 + x["time"]["top"].as_array().map(|a| a.len()).unwrap_or(0) as f32 * 30.0,
            _ => 80.0,
        }
    }
    fn hero_w(&self) -> f32 {
        (self.size().0 - 48.0).clamp(280.0, 680.0)
    }

    fn layout(&self) -> Layout {
        let (w, h) = self.size();
        let mut l = Layout::default();
        let hw = self.hero_w();
        let p = &self.data["preferences"];
        let show_shortcuts = p["showShortcuts"].as_bool() != Some(false);
        let cols = columns(hw);
        let rows = p["shortcutRows"].as_u64().unwrap_or(2).clamp(1, 4) as usize;
        let max = (cols * rows).saturating_sub(1);
        let n = self.shortcuts.len().min(max);
        let can_add = self.shortcuts.len() < 32;
        let tiles = if show_shortcuts { n + can_add as usize } else { 0 };
        let grid_rows = tiles.div_ceil(cols);
        let tip_w = (w - 48.0).min(720.0);
        let tips = self.tips.len();
        let card_w = if tips > 0 { ((tip_w - 12.0 * (tips as f32 - 1.0)) / tips as f32).min(354.0) } else { 0.0 };
        let tip_h = self.tips.iter().map(|id| 92.0 + self.measure(&self.tx(Self::tip_text(id).1), "tip", card_w - 36.0).1).fold(0.0, f32::max);
        let total = 48.0 + 12.0 + 56.0 + 24.0 + 52.0 + if tiles > 0 { 44.0 + grid_rows as f32 * ROW_H } else { 0.0 } + if tips > 0 { 24.0 + tip_h } else { 0.0 };
        let top = ((h - total) / 2.0 - 16.0).max(64.0) - self.scroll;
        let cx = w / 2.0;
        l.emblem = (cx - 42.0, top, 84.0, 48.0);
        l.word_y = top + 60.0;
        let sw = hw.min(620.0);
        l.search = (cx - sw / 2.0, top + 140.0, sw, 52.0);
        let mut y = top + 192.0;
        if tiles > 0 {
            y += 44.0;
            for i in 0..tiles {
                let (r, c) = (i / cols, i % cols);
                let in_row = if r + 1 == grid_rows { tiles - r * cols } else { cols };
                let x = cx - in_row as f32 * SLOT / 2.0 + c as f32 * SLOT;
                if i < n {
                    l.tiles.push((x, y + r as f32 * ROW_H));
                } else {
                    l.add = Some((x, y + r as f32 * ROW_H));
                }
            }
            y += grid_rows as f32 * ROW_H;
        }
        if tips > 0 {
            y += 24.0;
            let row = card_w * tips as f32 + 12.0 * (tips as f32 - 1.0);
            for i in 0..tips {
                l.tips.push((cx - row / 2.0 + i as f32 * (card_w + 12.0), y, card_w, tip_h));
            }
            y += tip_h;
        }
        l.content_h = y + self.scroll + 40.0;
        let label = self.tx("Dostosuj");
        let bw = self.measure(&label, "button", 1000.0).0 + 58.0;
        l.customize = (w - 24.0 - bw, h - 24.0 - 38.0, bw, 38.0);
        if self.widgets_shown() {
            let mut stack: HashMap<&str, f32> = HashMap::new();
            for (id, corner) in &self.widgets {
                let wh = self.widget_h(id);
                let x = if corner.ends_with('l') { 24.0 } else { w - 24.0 - WIDGET_W };
                let used = stack.entry(corner.as_str()).or_insert(0.0);
                let y = if corner.starts_with('t') { 24.0 + *used } else { h - (if corner == "br" { 24.0 + 38.0 + 14.0 } else { 24.0 }) - *used - wh };
                *used += wh + 12.0;
                l.widgets.push((x, y, WIDGET_W, wh));
            }
        }
        l
    }
    fn max_scroll(&self) -> f32 {
        let (_, h) = self.size();
        (self.layout().content_h + self.scroll - h).max(0.0)
    }
    fn tip_text(id: &str) -> (&'static str, &'static str, &'static str) {
        if id == "default-browser" {
            ("@A new default", "@Open your links in Orbit. Choose your default browser in Windows.", "@Set as default")
        } else {
            ("@One click away", "@Pin Orbit to the taskbar so it is always easy to find.", "@Show me how")
        }
    }
    fn menu_box(&self, l: &Layout) -> Option<(f32, f32, f32)> {
        let Some(Overlay::Menu(i)) = self.overlay else { return None };
        let (x, y) = *l.tiles.get(i)?;
        let (w, h) = self.size();
        Some(((x + SLOT / 2.0 + 16.0).min(w - 214.0).max(8.0), (y + 30.0).min(h - 5.0 * 34.0 - 16.0).max(8.0), 206.0))
    }
    const MENU: [&'static str; 5] = ["Edytuj", "Przesuń w lewo", "Przesuń w prawo", "Otwórz w nowej karcie", "Usuń skrót"];
    /// The dialog card: (x, y, w, h).
    fn dialog_box(&self) -> (f32, f32, f32, f32) {
        let (w, h) = self.size();
        let dw = (w - 48.0).min(420.0);
        let dh = match self.overlay {
            Some(Overlay::Guide) => 250.0,
            _ => 300.0,
        };
        ((w - dw) / 2.0, ((h - dh) / 2.0).max(16.0), dw, dh)
    }
    fn dialog_fields(&self) -> [(f32, f32, f32); 2] {
        let (x, y, w, _) = self.dialog_box();
        [(x + 22.0, y + 86.0, w - 44.0), (x + 22.0, y + 160.0, w - 44.0)]
    }
    fn dialog_buttons(&self) -> [(Hit, f32, f32, f32); 2] {
        let (x, y, w, h) = self.dialog_box();
        let save = if matches!(self.overlay, Some(Overlay::Dialog(Some(_), _))) { "Zapisz" } else { "Dodaj" };
        let sw = self.measure(&self.tx(save), "button", 1000.0).0 + 36.0;
        let cw = self.measure(&self.tx("Anuluj"), "button", 1000.0).0 + 36.0;
        [(Hit::Save, x + w - 22.0 - sw, y + h - 58.0, sw), (Hit::Cancel, x + w - 22.0 - sw - 10.0 - cw, y + h - 58.0, cw)]
    }
    fn guide_button(&self) -> (f32, f32, f32) {
        let (x, y, w, h) = self.dialog_box();
        let bw = self.measure(&self.tx("@Got it"), "button", 1000.0).0 + 40.0;
        (x + w - 22.0 - bw, y + h - 58.0, bw)
    }

    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        let inside = |(bx, by, bw, bh): (f32, f32, f32, f32)| (bx..bx + bw).contains(&x) && (by..by + bh).contains(&y);
        let l = self.layout();
        match &self.overlay {
            Some(Overlay::Dialog(..)) => {
                let [a, b] = self.dialog_fields();
                if inside((a.0, a.1, a.2, 38.0)) {
                    return Some(Hit::DialogTitle);
                }
                if inside((b.0, b.1, b.2, 38.0)) {
                    return Some(Hit::DialogUrl);
                }
                return self.dialog_buttons().into_iter().find(|(_, bx, by, bw)| inside((*bx, *by, *bw, 38.0))).map(|(h, ..)| h);
            }
            Some(Overlay::Guide) => {
                let (bx, by, bw) = self.guide_button();
                return inside((bx, by, bw, 38.0)).then_some(Hit::GuideOk);
            }
            Some(Overlay::Menu(_)) => {
                if let Some((mx, my, mw)) = self.menu_box(&l) {
                    return (0..Self::MENU.len()).find(|k| inside((mx, my + 6.0 + *k as f32 * 34.0, mw, 34.0))).map(Hit::MenuItem);
                }
                return None;
            }
            None => {}
        }
        if inside(l.customize) {
            return Some(Hit::Customize);
        }
        for (i, r) in l.widgets.iter().enumerate() {
            if inside(*r) {
                if let Some(b) = self.widget_button(i, &l)
                    && inside(b)
                {
                    return Some(Hit::WidgetAction(i));
                }
                return Some(Hit::Widget(i));
            }
        }
        let (sx, sy, sw, _) = l.search;
        if inside((sx + sw - 46.0, sy + 8.0, 36.0, 36.0)) {
            return Some(Hit::Go);
        }
        if inside(l.search) {
            return Some(Hit::Search);
        }
        for (i, (tx, ty)) in l.tiles.iter().enumerate() {
            if inside((tx + SLOT / 2.0 + 14.0, *ty - 4.0, 24.0, 22.0)) && self.hover.is_some_and(|h| matches!(h, Hit::Shortcut(k) | Hit::More(k) if k == i)) {
                return Some(Hit::More(i));
            }
            if inside((*tx + 8.0, *ty, SLOT - 16.0, 90.0)) {
                return Some(Hit::Shortcut(i));
            }
        }
        if let Some((ax, ay)) = l.add
            && inside((ax + 8.0, ay, SLOT - 16.0, 90.0))
        {
            return Some(Hit::Add);
        }
        for (i, (tx, ty, tw, th)) in l.tips.iter().enumerate() {
            if inside((tx + tw - 36.0, ty + 10.0, 26.0, 26.0)) {
                return Some(Hit::TipClose(i));
            }
            let label = self.tx(Self::tip_text(self.tips[i]).2);
            let lw = self.measure(&label, "link", 1000.0).0;
            if inside((tx + 18.0, ty + th - 36.0, lw, 24.0)) {
                return Some(Hit::TipAction(i));
            }
        }
        None
    }
    /// A widget's own button (weather): (x, y, w, h).
    fn widget_button(&self, i: usize, l: &Layout) -> Option<(f32, f32, f32, f32)> {
        let (id, _) = self.widgets.get(i)?;
        let x = &self.data["x27"];
        if id != "weather" {
            return None;
        }
        let label = if x["widgets"]["city"].is_null() {
            "Wybierz miasto"
        } else if x["weather"]["temp"].is_null() && (x["weather"]["error"].as_bool() == Some(true) || x["weather"]["error"].is_string()) {
            "Spróbuj ponownie"
        } else {
            return None;
        };
        let (wx, wy, _, wh) = *l.widgets.get(i)?;
        let bw = self.measure(&self.tx(label), "button", 1000.0).0 + 28.0;
        Some((wx + 18.0, wy + wh - 18.0 - 30.0, bw, 30.0))
    }

    fn icon(&mut self, name: &'static str) -> Option<ID2D1PathGeometry> {
        if !self.icons.contains_key(name) {
            let src = match name {
                "ring" => "M367.014 43.4091C375.802 67.3832 304.328 115.627 207.374 151.165C110.42 186.703 24.6988 196.077 15.9113 172.103C7.12371 148.129 78.597 99.8849 175.551 64.347C272.506 28.8092 358.226 19.4349 367.014 43.4091Z",
                "search" => "M11 4a7 7 0 1 0 0 14a7 7 0 1 0 0-14ZM16 16l4.5 4.5",
                "arrow" => "M5 12h14M13 6l6 6-6 6",
                "globe" => "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18ZM3 12h18M12 3c5 5 5 13 0 18c-5-5-5-13 0-18Z",
                "settings" => "M4 7h10M18 7h2M4 17h4M12 17h8M14 4v6M8 14v6",
                "clock" => "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18ZM12 7v5l3 2",
                "weather" => "M7 18h10a4 4 0 0 0 .6-7.95A6 6 0 0 0 6.1 11 3.5 3.5 0 0 0 7 18z",
                "time" => "M5 3h14M5 21h14M7 3c0 5 10 5 10 9s-10 4-10 9M17 3c0 5-10 5-10 9",
                "blocked" => "M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6zM9 12l2 2 4-4",
                _ => crate::frame30::icon_source(name),
            };
            let geo = build_path(&self.factory, src);
            self.icons.insert(name, geo);
        }
        self.icons.get(name).cloned().flatten()
    }
    /// The planet with a gap where the ring's front arc passes over it.
    fn planet(&mut self) -> Option<ID2D1PathGeometry> {
        if !self.icons.contains_key("planet") {
            let geo = (|| unsafe {
                let ring = self.icon("ring")?;
                let f = &self.factory;
                let combine = |a: &ID2D1Geometry, b: &ID2D1Geometry, mode| -> Option<ID2D1PathGeometry> {
                    let out = f.CreatePathGeometry().ok()?;
                    let sink = out.Open().ok()?;
                    a.CombineWithGeometry(b, mode, None, 0.25, &sink).ok()?;
                    sink.Close().ok()?;
                    Some(out)
                };
                let wide_ring = f.CreatePathGeometry().ok()?;
                let sink = wide_ring.Open().ok()?;
                ring.Widen(36.0, None, None, 0.25, &sink).ok()?;
                sink.Close().ok()?;
                // the front of the ring lies below its long axis
                let front = build_path(f, "M-10 181.6L393 33.5L393 230L-10 230Z")?;
                let gap = combine(&wide_ring.cast().ok()?, &front.cast().ok()?, D2D1_COMBINE_MODE_INTERSECT)?;
                let ball = f.CreateEllipseGeometry(&D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: 191.0, Y: 101.3 }, radiusX: 101.3, radiusY: 101.3 }).ok()?;
                combine(&ball.cast().ok()?, &gap.cast().ok()?, D2D1_COMBINE_MODE_EXCLUDE)
            })();
            self.icons.insert("planet", geo);
        }
        self.icons.get("planet").cloned().flatten()
    }
    fn bitmap(&mut self, rt: &ID2D1HwndRenderTarget, uri: &str) -> Option<ID2D1Bitmap> {
        if !self.bitmaps.contains_key(uri) {
            let b = decode_bitmap(rt, uri);
            self.bitmaps.insert(uri.to_string(), b);
        }
        self.bitmaps.get(uri).cloned().flatten()
    }
    fn wallpaper_bitmap(&mut self, rt: &ID2D1HwndRenderTarget) -> Option<ID2D1Bitmap> {
        let name = self.wallpaper_name();
        let key = if name == "custom" { format!("custom:{}", crate::assets::image("wallpaper").map(|b| b.len()).unwrap_or(0)) } else { name.clone() };
        if self.wallpaper.as_ref().is_none_or(|(k, _)| *k != key) {
            let b = wallpaper_bytes(&name).and_then(|bytes| decode_picture(rt, &bytes));
            self.wallpaper = Some((key, b));
        }
        self.wallpaper.as_ref().and_then(|(_, b)| b.clone())
    }

    fn place_edits(&self) {
        let s = self.scale;
        let l = self.layout();
        let (_, h) = self.size();
        unsafe {
            let (sx, sy, sw, sh) = l.search;
            let search_ok = self.overlay.is_none() && sy >= 0.0 && sy + sh <= h;
            if search_ok {
                let _ = MoveWindow(self.search, ((sx + 48.0) * s) as i32, ((sy + 16.0) * s) as i32, ((sw - 48.0 - 56.0) * s) as i32, (20.0 * s) as i32, true);
            }
            let _ = ShowWindow(self.search, if search_ok { SW_SHOW } else { SW_HIDE });
            let dialog = matches!(self.overlay, Some(Overlay::Dialog(..)));
            for (edit, (fx, fy, fw)) in [self.title_edit, self.url_edit].into_iter().zip(self.dialog_fields()) {
                if dialog {
                    let _ = MoveWindow(edit, ((fx + 12.0) * s) as i32, ((fy + 9.0) * s) as i32, ((fw - 24.0) * s) as i32, (20.0 * s) as i32, true);
                }
                let _ = ShowWindow(edit, if dialog { SW_SHOW } else { SW_HIDE });
            }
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
                self.bitmaps.clear();
                self.wallpaper = None;
            }
            let Some(rt) = self.rt.clone() else { return };
            let _ = rt.Resize(&px);
            rt.SetDpi(96.0 * self.scale, 96.0 * self.scale);
            let (w, h) = self.size();
            let pal = self.palette();
            let [_, _, hover_c, sel_c, ..] = colors(self.dark);
            let accent = rgb(self.accent.0, self.accent.1, self.accent.2);
            rt.BeginDraw();
            rt.Clear(Some(&self.background()));
            // the wallpaper fills the page (cropped, centered) under a darker veil
            if self.photo()
                && let Some(bmp) = self.wallpaper_bitmap(&rt)
            {
                let size = bmp.GetSize();
                let k = (w / size.width).max(h / size.height);
                let (bw, bh) = (size.width * k, size.height * k);
                rt.DrawBitmap(&bmp, Some(&rect((w - bw) / 2.0, (h - bh) / 2.0, bw, bh)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                if let Ok(veil) = rt.CreateSolidColorBrush(&alpha(rgb(0, 0, 0), 0.3), None) {
                    rt.FillRectangle(&rect(0.0, 0.0, w, h), &veil);
                }
            }
            let brush = |c| rt.CreateSolidColorBrush(&c, None).ok();
            let (Some(text_b), Some(muted_b), Some(card_b), Some(line_b), Some(field_b), Some(accent_b), Some(white_b), Some(hover_b), Some(sel_b), Some(danger_b), Some(shade_b)) = (
                brush(pal.text),
                brush(pal.muted),
                brush(pal.card),
                brush(pal.line),
                brush(pal.field),
                brush(accent),
                brush(rgb(0xff, 0xff, 0xff)),
                brush(if self.photo() { alpha(rgb(0xff, 0xff, 0xff), 0.12) } else { hover_c }),
                brush(if self.photo() { alpha(rgb(0xff, 0xff, 0xff), 0.2) } else { sel_c }),
                brush(if self.dark || self.photo() { rgb(0xff, 0x7b, 0x72) } else { rgb(0xd1, 0x24, 0x2f) }),
                brush(alpha(rgb(0, 0, 0), if self.dark { 0.45 } else { 0.25 })),
            ) else {
                let _ = rt.EndDraw(None, None);
                return;
            };
            let draw = |s: &str, f: Option<IDWriteTextFormat>, r: D2D_RECT_F, b: &ID2D1SolidColorBrush| {
                if let Some(f) = f {
                    rt.DrawText(&wide(s), &f, &r, b, D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, DWRITE_MEASURING_MODE_NATURAL);
                }
            };
            let rounded = |x, y, w, h, r| D2D1_ROUNDED_RECT { rect: rect(x, y, w, h), radiusX: r, radiusY: r };
            let stroke = self.stroke.clone();
            let glyph = |s: &mut Self, name: &'static str, x: f32, y: f32, size: f32, b: &ID2D1SolidColorBrush, width: f32| {
                if let Some(geo) = s.icon(name) {
                    rt.SetTransform(&(Matrix3x2::scale(size / 24.0, size / 24.0) * Matrix3x2::translation(x, y)));
                    rt.DrawGeometry(&geo, b, width, stroke.as_ref());
                    rt.SetTransform(&Matrix3x2::identity());
                }
            };
            let lang = self.lang.clone();
            let l = self.layout();
            let hover = self.hover;

            // the date (when no widget sits in the top right corner)
            if !l.widgets.iter().zip(&self.widgets).any(|(_, (_, c))| c == "tr") {
                draw(&date_text(&lang, now_ms()), self.font("date"), rect(w - 324.0, 18.0, 300.0, 22.0), &muted_b);
            }

            // Orbit's mark: the planet, a gap in the page color, then the ring
            let (ex, ey, ew, _) = l.emblem;
            let k = ew / 383.0;
            if let (Some(ring), Some(planet)) = (self.icon("ring"), self.planet()) {
                rt.SetTransform(&(Matrix3x2::scale(k, k) * Matrix3x2::translation(ex, ey)));
                rt.FillGeometry(&planet, &text_b, None);
                rt.DrawGeometry(&ring, &text_b, 15.0, None);
                rt.SetTransform(&Matrix3x2::identity());
            }
            // the word mark, with the accent dot
            let word = "orbit";
            let (word_w, _) = self.measure(word, "word", 1000.0);
            let dot_w = self.measure(".", "word", 1000.0).0;
            let wx = w / 2.0 - (word_w + dot_w) / 2.0;
            draw(word, self.font("word"), rect(wx, l.word_y, word_w + 4.0, 60.0), &text_b);
            draw(".", self.font("word"), rect(wx + word_w, l.word_y, dot_w + 4.0, 60.0), &accent_b);

            // the search field
            let (sx, sy, sw, sh) = l.search;
            rt.FillRoundedRectangle(&rounded(sx, sy, sw, sh, 14.0), &field_b);
            let focused = GetFocus() == self.search;
            if self.overlay.is_some() && text_of(self.search).is_empty() {
                draw(&self.tx(cue(0)), self.font("menu"), rect(sx + 50.0, sy + 15.0, sw - 110.0, 22.0), &muted_b);
            }
            rt.DrawRoundedRectangle(&rounded(sx, sy, sw, sh, 14.0), if focused { &accent_b } else { &line_b }, if focused { 1.5 } else { 1.0 }, None);
            glyph(self, "search", sx + 18.0, sy + 16.0, 20.0, &muted_b, 1.8);
            let go_hot = hover == Some(Hit::Go);
            rt.FillRoundedRectangle(&rounded(sx + sw - 46.0, sy + 8.0, 36.0, 36.0, 10.0), if go_hot { &sel_b } else { &hover_b });
            glyph(self, "arrow", sx + sw - 37.0, sy + 17.0, 18.0, &accent_b, 1.8);

            // shortcuts
            let tiles = self.shortcuts.clone();
            for (i, (tx, ty)) in l.tiles.iter().enumerate() {
                let Some(s) = tiles.get(i) else { continue };
                let hot = matches!(hover, Some(Hit::Shortcut(k)) | Some(Hit::More(k)) if k == i) || matches!(self.overlay, Some(Overlay::Menu(k)) if k == i);
                let bx = tx + (SLOT - 58.0) / 2.0;
                if hot {
                    rt.FillRoundedRectangle(&rounded(tx + 6.0, *ty - 6.0, SLOT - 12.0, 96.0, 14.0), &hover_b);
                }
                rt.FillRoundedRectangle(&rounded(bx, *ty, 58.0, 58.0, 14.0), &card_b);
                rt.DrawRoundedRectangle(&rounded(bx, *ty, 58.0, 58.0, 14.0), &line_b, 1.0, None);
                let bmp = s.icon.as_deref().and_then(|u| self.bitmap(&rt, u));
                match bmp {
                    Some(b) => rt.DrawBitmap(&b, Some(&rect(bx + 16.0, ty + 16.0, 26.0, 26.0)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None),
                    None => glyph(self, "globe", bx + 17.0, ty + 17.0, 24.0, &muted_b, 1.6),
                }
                draw(&s.title, self.font("tile"), rect(*tx + 4.0, ty + 66.0, SLOT - 8.0, 20.0), &text_b);
                if hot {
                    let more_hot = hover == Some(Hit::More(i));
                    rt.FillRoundedRectangle(&rounded(tx + SLOT / 2.0 + 14.0, ty - 4.0, 24.0, 22.0, 7.0), if more_hot { &sel_b } else { &card_b });
                    draw("···", self.font("more"), rect(tx + SLOT / 2.0 + 14.0, ty - 6.0, 24.0, 22.0), &muted_b);
                }
            }
            if let Some((ax, ay)) = l.add {
                let bx = ax + (SLOT - 58.0) / 2.0;
                if hover == Some(Hit::Add) {
                    rt.FillRoundedRectangle(&rounded(ax + 6.0, ay - 6.0, SLOT - 12.0, 96.0, 14.0), &hover_b);
                }
                if let Ok(dash) = self.factory.CreateStrokeStyle(
                    &D2D1_STROKE_STYLE_PROPERTIES { dashStyle: D2D1_DASH_STYLE_DASH, dashCap: D2D1_CAP_STYLE_ROUND, ..Default::default() },
                    None,
                ) {
                    rt.DrawRoundedRectangle(&rounded(bx, ay, 58.0, 58.0, 14.0), &muted_b, 1.0, &dash);
                }
                glyph(self, "plus", bx + 19.0, ay + 19.0, 20.0, &text_b, 1.8);
                draw(&self.tx("Dodaj skrót"), self.font("tile"), rect(ax + 4.0, ay + 66.0, SLOT - 8.0, 20.0), &text_b);
            }

            // tips
            let tips = self.tips.clone();
            for (i, (tx, ty, tw, th)) in l.tips.iter().enumerate() {
                let (title, body, action) = Self::tip_text(tips[i]);
                rt.FillRoundedRectangle(&rounded(*tx, *ty, *tw, *th, 14.0), &card_b);
                rt.DrawRoundedRectangle(&rounded(*tx, *ty, *tw, *th, 14.0), &line_b, 1.0, None);
                draw(&self.tx(title), self.font("tip-title"), rect(tx + 18.0, ty + 16.0, tw - 60.0, 22.0), &text_b);
                draw(&self.tx(body), self.font("tip"), rect(tx + 18.0, ty + 46.0, tw - 36.0, th - 80.0), &muted_b);
                draw(&self.tx(action), self.font("link"), rect(tx + 18.0, ty + th - 36.0, tw - 36.0, 24.0), &accent_b);
                if hover == Some(Hit::TipClose(i)) {
                    rt.FillRoundedRectangle(&rounded(tx + tw - 36.0, ty + 10.0, 26.0, 26.0, 7.0), &hover_b);
                }
                glyph(self, "close", tx + tw - 29.0, ty + 17.0, 12.0, &text_b, 1.8);
            }

            // widgets
            let widgets = self.widgets.clone();
            let x27 = self.data["x27"].clone();
            for (i, (id, _)) in widgets.iter().enumerate() {
                let Some(&(mut wx, mut wy, ww, wh)) = l.widgets.get(i) else { continue };
                if let Some(d) = self.drag.as_ref().filter(|d| d.widget == i && d.started) {
                    wx += d.at.0 - d.from.0;
                    wy += d.at.1 - d.from.1;
                }
                rt.FillRoundedRectangle(&rounded(wx, wy, ww, wh, 16.0), &card_b);
                rt.DrawRoundedRectangle(&rounded(wx, wy, ww, wh, 16.0), &line_b, 1.0, None);
                let mut y = wy + 18.0;
                if id != "clock" {
                    let (icon, name): (&'static str, &str) = match id.as_str() {
                        "weather" => ("weather", "Pogoda"),
                        "time" => ("time", "Czas na stronach"),
                        _ => ("blocked", "Ochrona"),
                    };
                    glyph(self, icon, wx + 18.0, y + 1.0, 14.0, &muted_b, 2.0);
                    draw(&self.tx(name).to_uppercase(), self.font("label"), rect(wx + 38.0, y - 2.0, ww - 56.0, 20.0), &muted_b);
                    y += 26.0;
                }
                match id.as_str() {
                    "clock" => {
                        let now = now_ms();
                        draw(&clock_text(&lang, now), self.font("big"), rect(wx + 18.0, wy + 12.0, ww - 36.0, 44.0), &text_b);
                        draw(&capital(&date_text(&lang, now)), self.font("sub"), rect(wx + 18.0, wy + 58.0, ww - 36.0, 20.0), &muted_b);
                    }
                    "weather" => {
                        let wthr = &x27["weather"];
                        if x27["widgets"]["city"].is_null() {
                            draw(&self.tx("Wybierz miasto, aby zobaczyć pogodę."), self.font("sub"), rect(wx + 18.0, y, ww - 36.0, 20.0), &muted_b);
                        } else if wthr["temp"].is_null() {
                            let failed = wthr["error"].as_bool() == Some(true) || wthr["error"].is_string();
                            draw(&self.tx(if failed { "Nie udało się pobrać pogody." } else { "Pobieranie pogody…" }), self.font("sub"), rect(wx + 18.0, y, ww - 36.0, 20.0), &muted_b);
                        } else {
                            let f = x27["widgets"]["fahrenheit"].as_bool() == Some(true);
                            let temp = |c: &Value| c.as_f64().map(|c| format!("{}°", (if f { c * 9.0 / 5.0 + 32.0 } else { c }).round())).unwrap_or("–".into());
                            let (icon, desc) = weather_look(wthr["code"].as_i64().unwrap_or(-1), wthr["day"].as_bool() != Some(false));
                            draw(icon, self.font("emoji"), rect(wx + 14.0, y, 44.0, 44.0), &text_b);
                            draw(&temp(&wthr["temp"]), self.font("big"), rect(wx + 64.0, y - 4.0, ww - 80.0, 40.0), &text_b);
                            draw(x27["widgets"]["city"]["name"].as_str().unwrap_or(""), self.font("sub"), rect(wx + 64.0, y + 34.0, ww - 80.0, 18.0), &muted_b);
                            let mut line = self.tx(desc);
                            if !wthr["high"].is_null() && !wthr["low"].is_null() {
                                line.push_str(&format!(" · {} / {}", temp(&wthr["high"]), temp(&wthr["low"])));
                            }
                            draw(&line, self.font("sub"), rect(wx + 18.0, y + 60.0, ww - 36.0, 20.0), &muted_b);
                        }
                        if let Some((bx, by, bw, bh)) = self.widget_button(i, &l) {
                            let (dx, dy) = (wx - l.widgets[i].0, wy - l.widgets[i].1);
                            rt.FillRoundedRectangle(&rounded(bx + dx, by + dy, bw, bh, 9.0), if hover == Some(Hit::WidgetAction(i)) { &sel_b } else { &hover_b });
                            let label = if x27["widgets"]["city"].is_null() { "Wybierz miasto" } else { "Spróbuj ponownie" };
                            draw(&self.tx(label), self.font("button"), rect(bx + dx, by + dy, bw, bh), &text_b);
                        }
                    }
                    "time" => {
                        let tm = &x27["time"];
                        draw(&duration(tm["total"].as_f64().unwrap_or(0.0)), self.font("big"), rect(wx + 18.0, y - 6.0, ww - 36.0, 42.0), &text_b);
                        draw(&self.tx("dzisiaj w przeglądarce"), self.font("sub"), rect(wx + 18.0, y + 34.0, ww - 36.0, 18.0), &muted_b);
                        let top: Vec<Value> = tm["top"].as_array().cloned().unwrap_or_default();
                        let most = top.iter().filter_map(|h| h["seconds"].as_f64()).fold(1.0, f64::max);
                        for (k, host) in top.iter().enumerate() {
                            let ry = y + 60.0 + k as f32 * 30.0;
                            let secs = host["seconds"].as_f64().unwrap_or(0.0);
                            draw(host["host"].as_str().unwrap_or(""), self.font("sub"), rect(wx + 18.0, ry, ww - 110.0, 18.0), &text_b);
                            draw(&duration(secs), self.font("right"), rect(wx + 18.0, ry, ww - 36.0, 18.0), &muted_b);
                            rt.FillRoundedRectangle(&rounded(wx + 18.0, ry + 20.0, ww - 36.0, 4.0, 2.0), &line_b);
                            let part = ((secs / most) as f32).clamp(0.04, 1.0);
                            rt.FillRoundedRectangle(&rounded(wx + 18.0, ry + 20.0, (ww - 36.0) * part, 4.0, 2.0), &accent_b);
                        }
                    }
                    _ => {
                        let b = &x27["blocked"];
                        let n = |k: &str| b[k].as_i64().unwrap_or(0);
                        draw(&number(&lang, n("ads") + n("trackers")), self.font("big"), rect(wx + 18.0, y - 4.0, ww - 36.0, 42.0), &text_b);
                        draw(&self.tx("zablokowane dzisiaj"), self.font("sub"), rect(wx + 18.0, y + 36.0, ww - 36.0, 18.0), &muted_b);
                        for (k, (key, name)) in [("ads", "Reklamy"), ("trackers", "Trackery"), ("all", "Łącznie")].into_iter().enumerate() {
                            let cx = wx + 18.0 + k as f32 * ((ww - 36.0) / 3.0);
                            draw(&number(&lang, n(key)), self.font("split-n"), rect(cx, y + 62.0, 70.0, 20.0), &text_b);
                            draw(&self.tx(name), self.font("sub"), rect(cx, y + 84.0, 70.0, 18.0), &muted_b);
                        }
                    }
                }
            }

            // Customize
            let (bx, by, bw, bh) = l.customize;
            rt.FillRoundedRectangle(&rounded(bx, by, bw, bh, bh / 2.0), &accent_b);
            if hover == Some(Hit::Customize)
                && let Ok(lift) = rt.CreateSolidColorBrush(&alpha(rgb(0xff, 0xff, 0xff), 0.15), None)
            {
                rt.FillRoundedRectangle(&rounded(bx, by, bw, bh, bh / 2.0), &lift);
            }
            glyph(self, "settings", bx + 16.0, by + 11.0, 16.0, &white_b, 1.8);
            draw(&self.tx("Dostosuj"), self.font("button"), rect(bx + 30.0, by, bw - 40.0, bh), &white_b);

            // overlays
            let solid = colors(self.dark);
            let (dcard, dtext, dmuted, dline, dfield) = (solid[0], solid[4], solid[5], solid[6], solid[1]);
            match &self.overlay {
                Some(Overlay::Menu(_)) => {
                    if let Some((mx, my, mw)) = self.menu_box(&l) {
                        let mh = Self::MENU.len() as f32 * 34.0 + 12.0;
                        if let (Some(c), Some(t), Some(li)) = (brush(dcard), brush(dtext), brush(dline)) {
                            if let Ok(s) = rt.CreateSolidColorBrush(&alpha(rgb(0, 0, 0), if self.dark { 0.35 } else { 0.10 }), None) {
                                rt.FillRoundedRectangle(&rounded(mx, my + 3.0, mw, mh, 10.0), &s);
                            }
                            rt.FillRoundedRectangle(&rounded(mx, my, mw, mh, 10.0), &c);
                            rt.DrawRoundedRectangle(&rounded(mx, my, mw, mh, 10.0), &li, 1.0, None);
                            for (k, label) in Self::MENU.iter().enumerate() {
                                let iy = my + 6.0 + k as f32 * 34.0;
                                if hover == Some(Hit::MenuItem(k)) {
                                    if let Some(hb) = brush(colors(self.dark)[2]) {
                                        rt.FillRoundedRectangle(&rounded(mx + 6.0, iy, mw - 12.0, 34.0, 7.0), &hb);
                                    }
                                }
                                draw(&self.tx(label), self.font("menu"), rect(mx + 16.0, iy, mw - 28.0, 34.0), if k == 4 { &danger_b } else { &t });
                            }
                        }
                    }
                }
                Some(Overlay::Dialog(editing, error)) => {
                    rt.FillRectangle(&rect(0.0, 0.0, w, h), &shade_b);
                    let (x, y, dw, dh) = self.dialog_box();
                    if let (Some(c), Some(t), Some(m), Some(li), Some(f)) = (brush(dcard), brush(dtext), brush(dmuted), brush(dline), brush(dfield)) {
                        rt.FillRoundedRectangle(&rounded(x, y, dw, dh, 16.0), &c);
                        draw(&self.tx(if editing.is_some() { "Edytuj skrót" } else { "Nowy skrót" }), self.font("dialog"), rect(x + 22.0, y + 20.0, dw - 44.0, 28.0), &t);
                        for ((fx, fy, fw), (label, edit)) in self.dialog_fields().into_iter().zip([("Tytuł", self.title_edit), ("Adres URL", self.url_edit)]) {
                            draw(&self.tx(label), self.font("field-label"), rect(fx, fy - 24.0, fw, 20.0), &m);
                            let on = GetFocus() == edit;
                            rt.FillRoundedRectangle(&rounded(fx, fy, fw, 38.0, 10.0), &f);
                            rt.DrawRoundedRectangle(&rounded(fx, fy, fw, 38.0, 10.0), if on { &accent_b } else { &li }, if on { 1.5 } else { 1.0 }, None);
                        }
                        if let Some(e) = error {
                            let [_, (fx, fy, fw)] = self.dialog_fields();
                            draw(&self.tx(e), self.font("sub"), rect(fx, fy + 44.0, fw, 18.0), &danger_b);
                        }
                        for (hit, bx, by, bw) in self.dialog_buttons() {
                            let save = hit == Hit::Save;
                            if save {
                                rt.FillRoundedRectangle(&rounded(bx, by, bw, 38.0, 10.0), &accent_b);
                            } else {
                                rt.DrawRoundedRectangle(&rounded(bx, by, bw, 38.0, 10.0), &li, 1.0, None);
                                if hover == Some(hit)
                                    && let Some(hb) = brush(colors(self.dark)[2])
                                {
                                    rt.FillRoundedRectangle(&rounded(bx, by, bw, 38.0, 10.0), &hb);
                                }
                            }
                            let label = if save { if editing.is_some() { "Zapisz" } else { "Dodaj" } } else { "Anuluj" };
                            draw(&self.tx(label), self.font("button"), rect(bx, by, bw, 38.0), if save { &white_b } else { &t });
                        }
                    }
                }
                Some(Overlay::Guide) => {
                    rt.FillRectangle(&rect(0.0, 0.0, w, h), &shade_b);
                    let (x, y, dw, dh) = self.dialog_box();
                    if let (Some(c), Some(t), Some(m)) = (brush(dcard), brush(dtext), brush(dmuted)) {
                        rt.FillRoundedRectangle(&rounded(x, y, dw, dh, 16.0), &c);
                        draw(&self.tx("@Keep Orbit close"), self.font("dialog"), rect(x + 22.0, y + 22.0, dw - 44.0, 28.0), &t);
                        let one = self.tx("@With Orbit running, right-click its icon on the Windows taskbar and choose “Pin to taskbar”.");
                        let h1 = self.measure(&one, "text", dw - 44.0).1;
                        draw(&one, self.font("text"), rect(x + 22.0, y + 62.0, dw - 44.0, h1 + 4.0), &t);
                        draw(&self.tx("@Windows lets you choose which apps stay pinned."), self.font("text"), rect(x + 22.0, y + 72.0 + h1, dw - 44.0, 60.0), &m);
                        let (bx, by, bw) = self.guide_button();
                        rt.FillRoundedRectangle(&rounded(bx, by, bw, 38.0, 10.0), &accent_b);
                        draw(&self.tx("@Got it"), self.font("button"), rect(bx, by, bw, 38.0), &white_b);
                    }
                }
                None => {}
            }

            if rt.EndDraw(None, None).is_err() {
                self.rt = None;
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
        }
    }
}

/* -------------------------------------------------------------- lifecycle */

pub struct Open {
    pub owner: HWND,
    pub proxy: EventLoopProxy<Event>,
    pub state: Value,
    pub bounds: (i32, i32, i32, i32),
    pub scale: f32,
    pub accent: (u8, u8, u8),
}

pub fn is_open() -> bool {
    PAGE.with(|s| s.try_borrow().map(|s| s.is_some()).unwrap_or(true))
}

pub fn is_shown() -> bool {
    with(|p| p.shown).unwrap_or(false)
}

fn create(o: Open) {
    let scale = o.scale.max(0.5);
    let (x, y, w, h) = o.bounds;
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: module.into(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&class);
        let Ok(factory) = D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) else { return };
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW, CLASS, w!("Orbit new tab"), WS_POPUP | WS_CLIPCHILDREN, x, y, w.max(1), h.max(1), Some(o.owner), None, Some(module.into()), None) else {
            return;
        };
        let px = (14.0 * scale).round() as i32;
        let font = CreateFontW(-px, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, (DEFAULT_PITCH.0 | FF_SWISS.0) as u32, w!("Segoe UI"));
        let edit = |id: usize, limit: usize| {
            let e = CreateWindowExW(WINDOW_EX_STYLE::default(), w!("EDIT"), w!(""), WS_CHILD | WINDOW_STYLE(ES_AUTOHSCROLL as u32 | ES_LEFT as u32), 0, 0, 10, 10, Some(hwnd), None, Some(module.into()), None).unwrap_or_default();
            let _ = SetWindowSubclass(e, Some(edit_proc), 34, id);
            SendMessageW(e, 0x00C5 /* EM_LIMITTEXT */, Some(WPARAM(limit)), None);
            SendMessageW(e, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
            e
        };
        let search = edit(0, 2048);
        let title_edit = edit(1, 48);
        let url_edit = edit(2, 2048);
        let data = compact(&o.state);
        let dark = data["dark"].as_bool().unwrap_or(false);
        let lang = o.state["preferences"]["uiLanguage"].as_str().unwrap_or("en").to_string();
        let dw = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED).ok();
        let stroke = factory
            .CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, dashStyle: D2D1_DASH_STYLE_SOLID, dashOffset: 0.0 },
                None,
            )
            .ok();
        let page = Page {
            hwnd,
            owner: o.owner,
            search,
            title_edit,
            url_edit,
            proxy: o.proxy,
            lang,
            shortcuts: shortcuts(&o.state),
            tips: tips(&o.state),
            widgets: widgets(&o.state),
            data,
            overlay: None,
            drag: None,
            scroll: 0.0,
            hover: None,
            tracking: false,
            shown: false,
            minute: String::new(),
            scale,
            dark,
            accent: o.accent,
            factory,
            fonts: fonts(&dw),
            dw,
            rt: None,
            stroke,
            icons: HashMap::new(),
            bitmaps: HashMap::new(),
            wallpaper: None,
            edit_font: font,
        };
        page.place_edits();
        PAGE.with(|c| *c.borrow_mut() = Some(page));
    }
}

/// Shows the page over the page area (creating it the first time), or moves it.
pub fn show(o: Open) {
    if !is_open() {
        create(Open { state: o.state.clone(), ..o });
    }
    let (x, y, w, h) = o.bounds;
    let first = with(|p| {
        let first = !p.shown;
        p.shown = true;
        p.scale = o.scale.max(0.5);
        (first, p.hwnd)
    });
    let Some((first, hwnd)) = first else { return };
    unsafe {
        if first {
            // under the other native pages and menus that are already open
            let _ = SetWindowPos(hwnd, Some(HWND_BOTTOM), x, y, w.max(1), h.max(1), SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let _ = SetTimer(Some(hwnd), 1, 1000, None);
            sync(&o.state, o.accent);
        } else {
            let mut rc = RECT::default();
            let _ = GetWindowRect(hwnd, &mut rc);
            if (rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top) == (x, y, w.max(1), h.max(1)) {
                return;
            }
            let _ = SetWindowPos(hwnd, None, x, y, w.max(1), h.max(1), SWP_NOACTIVATE | SWP_NOZORDER);
        }
    }
    with(|p| {
        p.scroll = p.scroll.min(p.max_scroll());
        p.place_edits();
        unsafe {
            let _ = InvalidateRect(Some(p.hwnd), None, false);
        }
    });
    write_test();
}

/// Steps aside (the window stays, hidden, for the next new tab).
pub fn hide() {
    let out = with(|p| {
        if !p.shown {
            return None;
        }
        p.shown = false;
        p.overlay = None;
        p.drag = None;
        p.hover = None;
        Some((p.hwnd, p.owner))
    })
    .flatten();
    if let Some((hwnd, owner)) = out {
        unsafe {
            let _ = KillTimer(Some(hwnd), 1);
            if GetForegroundWindow() == hwnd {
                let _ = crate::foreground30(owner);
            }
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        write_test();
    }
}

pub fn close() {
    let taken = PAGE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.take()));
    if let Some(p) = taken {
        unsafe {
            if GetForegroundWindow() == p.hwnd {
                let _ = crate::foreground30(p.owner);
            }
            let _ = DestroyWindow(p.hwnd);
            let _ = DeleteObject(p.edit_font.into());
        }
        write_test();
    }
}

/// Keeps the page in step with the browser (called on every state change).
pub fn sync(state: &Value, accent: (u8, u8, u8)) {
    let changed = with(|p| {
        let next = compact(state);
        let lang = state["preferences"]["uiLanguage"].as_str().unwrap_or("en").to_string();
        if next == p.data && lang == p.lang && accent == p.accent {
            return false;
        }
        let dark = next["dark"].as_bool().unwrap_or(false);
        p.dark = dark;
        // the fields take the theme's and the wallpaper's colors
        unsafe {
            for e in [p.search, p.title_edit, p.url_edit] {
                let _ = InvalidateRect(Some(e), None, true);
            }
        }
        p.shortcuts = shortcuts(state);
        p.tips = tips(state);
        p.widgets = widgets(state);
        if matches!(p.overlay, Some(Overlay::Menu(i)) if i >= p.shortcuts.len()) {
            p.overlay = None;
        }
        p.data = next;
        p.lang = lang;
        p.accent = accent;
        p.scroll = p.scroll.min(p.max_scroll());
        p.place_edits();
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

fn repaint() {
    with(|p| {
        p.place_edits();
        unsafe {
            let _ = InvalidateRect(Some(p.hwnd), None, false);
        }
    });
    write_test();
}

fn text_of(edit: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(edit).max(0) as usize;
        let mut buf = vec![0u16; n + 1];
        let got = GetWindowTextW(edit, &mut buf).max(0) as usize;
        String::from_utf16_lossy(&buf[..got])
    }
}

fn set_text(edit: HWND, s: &str) {
    let text: Vec<u16> = s.encode_utf16().chain([0]).collect();
    unsafe {
        let _ = SetWindowTextW(edit, PCWSTR(text.as_ptr()));
    }
}

/// Puts the keyboard into one of the page's fields.
fn focus(edit: HWND) {
    let Some(hwnd) = with(|p| p.hwnd) else { return };
    unsafe {
        let _ = crate::foreground30(hwnd);
        let _ = SetFocus(Some(edit));
        SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
    }
    repaint();
}

/// Gives the keyboard back to the browser.
fn release() {
    if let Some((hwnd, owner)) = with(|p| (p.hwnd, p.owner)) {
        unsafe {
            if GetForegroundWindow() == hwnd {
                let _ = crate::foreground30(owner);
            }
        }
    }
}

fn search_now() {
    let Some((proxy, edit)) = with(|p| (p.proxy.clone(), p.search)) else { return };
    let q = text_of(edit);
    if q.trim().is_empty() {
        return;
    }
    set_text(edit, "");
    release();
    send(&proxy, "navigate", json!(q.trim()));
}

fn open_dialog(editing: Option<usize>) {
    let Some((title_edit, url_edit, item)) = with(|p| {
        let item = editing.and_then(|i| p.shortcuts.get(i).cloned());
        p.overlay = Some(Overlay::Dialog(item.as_ref().map(|s| s.id.clone()), None));
        p.hover = None;
        (p.title_edit, p.url_edit, item)
    }) else {
        return;
    };
    set_text(title_edit, item.as_ref().map(|s| s.title.as_str()).unwrap_or(""));
    set_text(url_edit, item.as_ref().map(|s| s.url.as_str()).unwrap_or(""));
    repaint();
    focus(title_edit);
}

fn close_overlay() {
    let was_dialog = with(|p| {
        let d = matches!(p.overlay, Some(Overlay::Dialog(..)));
        p.overlay = None;
        p.hover = None;
        d
    })
    .unwrap_or(false);
    if was_dialog {
        release();
    }
    repaint();
}

fn save_dialog() {
    let Some((proxy, title_edit, url_edit, editing, list)) = with(|p| {
        let editing = match &p.overlay {
            Some(Overlay::Dialog(e, _)) => e.clone(),
            _ => None,
        };
        (p.proxy.clone(), p.title_edit, p.url_edit, editing, p.data["preferences"]["startShortcuts"].as_array().cloned().unwrap_or_default())
    }) else {
        return;
    };
    let title = text_of(title_edit).trim().to_string();
    if title.is_empty() {
        focus(title_edit);
        return;
    }
    let Some(url) = shortcut_url(&text_of(url_edit)) else {
        with(|p| {
            if let Some(Overlay::Dialog(_, e)) = &mut p.overlay {
                *e = Some("Podaj poprawny adres HTTP lub HTTPS.".into());
            }
        });
        focus(url_edit);
        return;
    };
    let id = editing.clone().unwrap_or_else(|| format!("s{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let entry = json!({"id": id, "title": title, "url": url});
    let mut items = list;
    match &editing {
        Some(e) => {
            for i in items.iter_mut() {
                if i["id"] == e.as_str() {
                    *i = entry.clone();
                }
            }
        }
        None => items.push(entry),
    }
    send(&proxy, "preferences", json!({"startShortcuts": items}));
    close_overlay();
}

/// Runs what a click chose.
fn run(hit: Hit) {
    let Some((proxy, shortcuts, tips, widgets, data, overlay_menu)) = with(|p| {
        let menu = match p.overlay {
            Some(Overlay::Menu(i)) => Some(i),
            _ => None,
        };
        (p.proxy.clone(), p.shortcuts.clone(), p.tips.clone(), p.widgets.clone(), p.data.clone(), menu)
    }) else {
        return;
    };
    let list = || data["preferences"]["startShortcuts"].as_array().cloned().unwrap_or_default();
    match hit {
        Hit::Search => {
            if let Some(e) = with(|p| p.search) {
                focus(e);
            }
        }
        Hit::Go => search_now(),
        Hit::Shortcut(i) => {
            if let Some(s) = shortcuts.get(i) {
                send(&proxy, "navigate", json!(s.url));
            }
        }
        Hit::More(i) => {
            with(|p| p.overlay = Some(Overlay::Menu(i)));
        }
        Hit::Add => open_dialog(None),
        Hit::MenuItem(k) => {
            let Some(i) = overlay_menu else { return };
            with(|p| p.overlay = None);
            let Some(s) = shortcuts.get(i) else { return };
            match k {
                0 => open_dialog(Some(i)),
                1 | 2 => {
                    let mut items = list();
                    if let Some(at) = items.iter().position(|x| x["id"] == s.id.as_str()) {
                        let next = if k == 1 { at.checked_sub(1) } else { Some(at + 1).filter(|n| *n < items.len()) };
                        if let Some(n) = next {
                            let item = items.remove(at);
                            items.insert(n, item);
                            send(&proxy, "preferences", json!({"startShortcuts": items}));
                        }
                    }
                }
                3 => send(&proxy, "new-tab-url", json!(s.url)),
                _ => {
                    let items: Vec<Value> = list().into_iter().filter(|x| x["id"] != s.id.as_str()).collect();
                    send(&proxy, "preferences", json!({"startShortcuts": items}));
                }
            }
        }
        Hit::TipClose(i) => {
            if let Some(id) = tips.get(i) {
                send(&proxy, "tip-dismiss", json!(id));
            }
        }
        Hit::TipAction(i) => match tips.get(i) {
            Some(&"default-browser") => send(&proxy, "default-browser", Value::Null),
            Some(_) => {
                with(|p| p.overlay = Some(Overlay::Guide));
            }
            None => {}
        },
        Hit::WidgetAction(i) => {
            if widgets.get(i).is_some_and(|(id, _)| id == "weather") {
                let action = if data["x27"]["widgets"]["city"].is_null() { "appearance" } else { "weather27-refresh" };
                send(&proxy, action, Value::Null);
            }
        }
        Hit::Widget(_) => {}
        Hit::Customize => send(&proxy, "appearance", Value::Null),
        Hit::DialogTitle => {
            if let Some(e) = with(|p| p.title_edit) {
                focus(e);
            }
        }
        Hit::DialogUrl => {
            if let Some(e) = with(|p| p.url_edit) {
                focus(e);
            }
        }
        Hit::Cancel | Hit::GuideOk => close_overlay(),
        Hit::Save => save_dialog(),
    }
    repaint();
}

/// For end-to-end tests: the controls in device pixels, next to the test profile.
fn write_test() {
    let Some(dir) = std::env::var_os("ORBIT_TEST_DATA") else { return };
    let path = std::path::PathBuf::from(dir).join("newtab30.json");
    let data = PAGE.with(|s| {
        s.try_borrow().ok().and_then(|s| {
            s.as_ref().map(|p| {
                let sc = p.scale;
                let pt = |x: f32, y: f32| json!([x * sc, y * sc]);
                let l = p.layout();
                let tiles: Vec<Value> = l
                    .tiles
                    .iter()
                    .enumerate()
                    .map(|(i, (x, y))| {
                        let s = &p.shortcuts[i];
                        json!({"id": s.id, "title": s.title, "url": s.url, "at": pt(x + SLOT / 2.0, y + 29.0), "more": pt(x + SLOT / 2.0 + 26.0, y + 7.0)})
                    })
                    .collect();
                let tips: Vec<Value> = l
                    .tips
                    .iter()
                    .enumerate()
                    .map(|(i, (x, y, w, h))| json!({"id": p.tips[i], "close": pt(x + w - 23.0, y + 23.0), "action": pt(x + 40.0, y + h - 24.0)}))
                    .collect();
                let widgets: Vec<Value> = l.widgets.iter().zip(&p.widgets).map(|((x, y, w, h), (id, corner))| json!({"id": id, "corner": corner, "at": pt(x + w / 2.0, y + h / 2.0)})).collect();
                let mut hits = json!({"search": pt(l.search.0 + l.search.2 / 2.0, l.search.1 + 26.0), "go": pt(l.search.0 + l.search.2 - 28.0, l.search.1 + 26.0),
                    "customize": pt(l.customize.0 + l.customize.2 / 2.0, l.customize.1 + 19.0)});
                if let Some((ax, ay)) = l.add {
                    hits["add"] = pt(ax + SLOT / 2.0, ay + 29.0);
                }
                if let Some((mx, my, mw)) = p.menu_box(&l) {
                    hits["menu"] = (0..Page::MENU.len()).map(|k| pt(mx + mw / 2.0, my + 6.0 + k as f32 * 34.0 + 17.0)).collect();
                }
                let overlay = match &p.overlay {
                    Some(Overlay::Menu(_)) => json!("menu"),
                    Some(Overlay::Dialog(_, e)) => {
                        let [a, b] = p.dialog_fields();
                        hits["title"] = pt(a.0 + a.2 / 2.0, a.1 + 19.0);
                        hits["url"] = pt(b.0 + b.2 / 2.0, b.1 + 19.0);
                        for (h, x, y, w) in p.dialog_buttons() {
                            hits[if h == Hit::Save { "save" } else { "cancel" }] = pt(x + w / 2.0, y + 19.0);
                        }
                        json!({"dialog": true, "error": e.as_ref().map(|e| t(&p.lang, e))})
                    }
                    Some(Overlay::Guide) => {
                        let (x, y, w) = p.guide_button();
                        hits["ok"] = pt(x + w / 2.0, y + 19.0);
                        json!("guide")
                    }
                    None => Value::Null,
                };
                json!({"hwnd": p.hwnd.0 as usize, "visible": p.shown, "search": p.search.0 as usize, "titleEdit": p.title_edit.0 as usize, "urlEdit": p.url_edit.0 as usize,
                    "date": date_text(&p.lang, now_ms()), "wallpaper": p.wallpaper_name(), "dark": p.dark,
                    "tiles": tiles, "tips": tips, "widgets": widgets, "overlay": overlay, "hits": hits, "size": pt(p.size().0, p.size().1)})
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

fn cursor_hit(hwnd: HWND) -> Option<Hit> {
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
        let _ = ScreenToClient(hwnd, &mut pt);
    }
    with(|p| p.hit(pt.x as f32 / p.scale, pt.y as f32 / p.scale)).flatten()
}

fn cue(id: usize) -> &'static str {
    match id {
        0 => "Szukaj w internecie lub wpisz adres",
        1 => "Wpisz tytuł",
        _ => "Wpisz lub wklej adres",
    }
}

unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, data: usize) -> LRESULT {
    unsafe {
        match msg {
            WM_GETDLGCODE => LRESULT(DLGC_WANTALLKEYS as isize | DefSubclassProc(hwnd, msg, wparam, lparam).0),
            WM_CHAR if wparam.0 == 13 || wparam.0 == 27 || wparam.0 == 9 => LRESULT(0), // no beep
            WM_PAINT if GetWindowTextLengthW(hwnd) == 0 => {
                let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                if let Some((muted, lang)) = with(|d| (colorref(if hwnd == d.search { d.palette().muted } else { colors(d.dark)[5] }), d.lang.clone())) {
                    let _ = HideCaret(Some(hwnd));
                    let dc = GetDC(Some(hwnd));
                    let font = HFONT(SendMessageW(hwnd, WM_GETFONT, None, None).0 as *mut _);
                    let old = SelectObject(dc, font.into());
                    SetTextColor(dc, muted);
                    SetBkMode(dc, TRANSPARENT);
                    let mut text: Vec<u16> = t(&lang, cue(data)).encode_utf16().collect();
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    rc.left += 2;
                    if !text.is_empty() {
                        DrawTextW(dc, &mut text, &mut rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                    }
                    SelectObject(dc, old);
                    ReleaseDC(Some(hwnd), dc);
                    let _ = ShowCaret(Some(hwnd));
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
                        if data == 0 {
                            set_text(hwnd, "");
                            release();
                        } else {
                            close_overlay();
                        }
                        LRESULT(0)
                    }
                    VK_RETURN => {
                        if data == 0 {
                            search_now();
                        } else {
                            save_dialog();
                        }
                        LRESULT(0)
                    }
                    VK_TAB if data != 0 => {
                        if let Some((a, b)) = with(|p| (p.title_edit, p.url_edit)) {
                            focus(if data == 1 { b } else { a });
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
            WM_TIMER => {
                // the clock and the date move on
                let changed = with(|p| {
                    let minute = clock_text(&p.lang, now_ms());
                    let changed = minute != p.minute;
                    p.minute = minute;
                    if changed {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                    changed
                });
                if changed == Some(true) {
                    write_test();
                }
                LRESULT(0)
            }
            WM_CTLCOLOREDIT => {
                let edit = HWND(lparam.0 as *mut _);
                let c = with(|d| {
                    let solid = colors(d.dark);
                    if edit == d.search { (d.palette().text, d.palette().field) } else { (solid[4], solid[1]) }
                });
                match c {
                    Some((text, bg)) => {
                        let hdc = HDC(wparam.0 as *mut _);
                        SetTextColor(hdc, colorref(text));
                        SetBkColor(hdc, colorref(bg));
                        SetDCBrushColor(hdc, colorref(bg));
                        LRESULT(GetStockObject(DC_BRUSH).0 as isize)
                    }
                    None => DefWindowProcW(hwnd, msg, wparam, lparam),
                }
            }
            WM_MOUSEACTIVATE => {
                let typing = with(|p| matches!(p.overlay, Some(Overlay::Dialog(..)))).unwrap_or(false);
                let field = matches!(cursor_hit(hwnd), Some(Hit::Search | Hit::DialogTitle | Hit::DialogUrl));
                LRESULT((if field || typing { MA_ACTIVATE } else { MA_NOACTIVATE }) as isize)
            }
            WM_LBUTTONDOWN => {
                let (x, y) = at();
                with(|s| {
                    let (lx, ly) = (x / s.scale, y / s.scale);
                    if let Some(Hit::Widget(i)) = s.hit(lx, ly) {
                        s.drag = Some(Drag { widget: i, from: (lx, ly), at: (lx, ly), started: false });
                        let _ = SetCapture(hwnd);
                    }
                });
                LRESULT(0)
            }
            WM_MOUSEMOVE | WM_MOUSELEAVE => {
                let (x, y) = at();
                with(|s| {
                    if let Some(d) = s.drag.as_mut()
                        && msg == WM_MOUSEMOVE
                    {
                        d.at = (x / s.scale, y / s.scale);
                        if !d.started && ((d.at.0 - d.from.0).powi(2) + (d.at.1 - d.from.1).powi(2)).sqrt() >= 5.0 {
                            d.started = true;
                        }
                        let _ = InvalidateRect(Some(hwnd), None, false);
                        return;
                    }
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
                let cursor = with(|s| match s.hover {
                    Some(Hit::Search | Hit::DialogTitle | Hit::DialogUrl) => IDC_IBEAM,
                    Some(Hit::Widget(_)) => IDC_SIZEALL,
                    Some(_) => IDC_HAND,
                    None => IDC_ARROW,
                })
                .unwrap_or(IDC_ARROW);
                let _ = SetCursor(LoadCursorW(None, cursor).ok());
                LRESULT(1)
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) & 0xffff) as i16 as f32;
                with(|s| {
                    if s.overlay.is_none() {
                        s.scroll = (s.scroll - delta / 120.0 * 80.0).clamp(0.0, s.max_scroll());
                        s.hover = None;
                        s.place_edits();
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
                write_test();
                LRESULT(0)
            }
            WM_LBUTTONUP | WM_RBUTTONUP => {
                let (x, y) = at();
                // a widget let go somewhere: it moves to the nearest corner
                let dropped = with(|s| {
                    let d = s.drag.take()?;
                    let _ = ReleaseCapture();
                    if !d.started {
                        return None;
                    }
                    let (w, h) = s.size();
                    let (lx, ly) = (x / s.scale, y / s.scale);
                    let corner = format!("{}{}", if ly < h / 2.0 { 't' } else { 'b' }, if lx < w / 2.0 { 'l' } else { 'r' });
                    let id = s.widgets.get(d.widget)?.0.clone();
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    Some((s.proxy.clone(), id, corner, s.data.clone()))
                })
                .flatten();
                if let Some((proxy, id, corner, data)) = dropped {
                    let items = moved(&json!({"x27": data["x27"]}), &id, &corner);
                    send(&proxy, "widgets27", json!({"items": items}));
                    repaint();
                    return LRESULT(0);
                }
                let out = with(|s| (s.hit(x / s.scale, y / s.scale), s.overlay.is_some(), matches!(s.overlay, Some(Overlay::Menu(_)))));
                match (msg, out) {
                    (WM_RBUTTONUP, Some((Some(Hit::Shortcut(i) | Hit::More(i)), _, _))) => {
                        with(|s| s.overlay = Some(Overlay::Menu(i)));
                        repaint();
                    }
                    (WM_RBUTTONUP, _) => {}
                    (_, Some((Some(hit), _, _))) => run(hit),
                    (_, Some((None, true, menu))) => {
                        // a click beside the menu closes it; beside a dialog, too
                        let _ = menu;
                        close_overlay();
                    }
                    (_, Some((None, false, _))) => release(),
                    _ => {}
                }
                LRESULT(0)
            }
            WM_KEYDOWN if wparam.0 == VK_ESCAPE.0 as usize => {
                close_overlay();
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/* ------------------------------------------------------------------ engine */

impl crate::Engine {
    /// The page area in screen pixels, where tabs show their pages.
    fn newtab_bounds30(&self) -> (i32, i32, i32, i32) {
        use wry::WebViewExtWindows;
        let scale = self.window.scale_factor();
        let size = self.window.inner_size().to_logical::<f64>(scale);
        let x = self.rail() + self.panel_width() + self.download_edge();
        let y = self.height() + self.download_edge();
        let w = (size.width - x - self.download_edge() - self.inspector_width15()).max(1.0);
        let h = (size.height - y - self.shelf_height() - self.download_edge()).max(1.0);
        let root = unsafe { GetAncestor(self.chrome.hwnd(), GA_ROOT) };
        let mut p = POINT { x: (x * scale).round() as i32, y: (y * scale).round() as i32 };
        unsafe {
            let _ = ClientToScreen(root, &mut p);
        }
        (p.x, p.y, (w * scale).round() as i32, (h * scale).round() as i32)
    }

    /// Whether the native new tab page belongs on screen now.
    fn newtab_wanted30(&self) -> bool {
        self.menus30()
            && crate::frame30::active()
            && self.ready
            && self.store.preferences.setup_complete // the first-run guide is a web page
            && !self.extra.dragging
            && !self.extra.capture.selecting
            && !self.incognito
            && !self.extra.streamer
            && self.app_panel.is_none()
            && self.split_shown20().is_none()
            && !self.immersive23()
            && !self.window.is_minimized().unwrap_or(false)
            && self.active_tab().is_some_and(|t| t.url == "orbit://newtab" && t.view.is_none())
    }

    /// Shows, moves or hides the native new tab page (on every layout and state change).
    pub(crate) fn layout_newtab30(&self) {
        if !(self.menus30() && crate::frame30::active()) {
            // the web frame is back: free the native page altogether
            close();
            return;
        }
        if !self.newtab_wanted30() {
            hide();
            return;
        }
        let root = {
            use wry::WebViewExtWindows;
            unsafe { GetAncestor(self.chrome.hwnd(), GA_ROOT) }
        };
        show(Open {
            owner: root,
            proxy: self.proxy.clone(),
            state: if is_shown() { Value::Null } else { self.shell_state() },
            bounds: self.newtab_bounds30(),
            scale: (self.window.scale_factor() * self.css23()) as f32,
            accent: crate::frame30::accent_of(&self.store.preferences.accent),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_and_addresses_follow_the_web_page() {
        let state = json!({"favicons": {"https://www.youtube.com": "https://orbit.assets/memory/favicon-y?v=1"}, "preferences": {"startShortcuts": [
            {"id": "y", "title": "YouTube", "url": "https://www.youtube.com/"}, {"id": "g", "title": "GitHub", "url": "https://github.com/"}]}});
        let s = shortcuts(&state);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].icon.as_deref(), Some("https://orbit.assets/memory/favicon-y?v=1"));
        assert_eq!(s[1].icon, None);
        assert_eq!(shortcut_url("example.com").as_deref(), Some("https://example.com/"));
        assert_eq!(shortcut_url("http://intra.test/a").as_deref(), Some("http://intra.test/a"));
        assert_eq!(shortcut_url("javascript:alert(1)"), None);
        assert_eq!(shortcut_url("https://user:pw@example.com"), None);
        assert_eq!(shortcut_url("https://orbit.shell/index.html"), None);
        assert_eq!(columns(680.0), 6);
        assert_eq!(columns(200.0), 3);
        assert_eq!(columns(5000.0), 8);
    }

    #[test]
    fn tips_widgets_and_numbers() {
        let state = json!({"preferences": {"setupComplete": true, "showTips": true, "dismissedTips": ["pin-taskbar"]},
            "x27": {"time": null, "widgets": {"items": [{"id": "clock", "corner": "tl", "on": true}, {"id": "weather", "corner": "tr", "on": false},
                {"id": "time", "corner": "bl", "on": true}, {"id": "blocked", "corner": "br", "on": true}]}}});
        assert_eq!(tips(&state), vec!["default-browser"]);
        assert!(tips(&json!({"incognito": true, "preferences": {"setupComplete": true}})).is_empty());
        assert_eq!(widgets(&state), vec![("clock".to_string(), "tl".to_string()), ("blocked".to_string(), "br".to_string())]);
        let m = moved(&state, "clock", "br");
        let ids: Vec<&str> = m.as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["weather", "time", "blocked", "clock"]);
        assert_eq!(m[3]["corner"], "br");
        assert_eq!(duration(45.0 * 60.0), "45 min");
        assert_eq!(duration(125.0 * 60.0), "2 h 5 min");
        assert_eq!(number("en", 1234567), "1,234,567");
        assert_eq!(number("pl", 1234), "1\u{a0}234");
        assert_eq!(number("es", 1234), "1234");
        assert_eq!(weather_look(0, true).1, "Bezchmurnie");
        assert_eq!(t("pl", "@Show me how"), "Pokaż mi, jak to zrobić");
    }
}
