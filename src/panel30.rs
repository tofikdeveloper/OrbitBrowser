//! Orbit 0.29 — native cards: the tab hover preview and the protection
//! popup, drawn by Rust with Direct2D instead of web panels.
//!
//! A card is a column of simple blocks (heading, big number, wrapped text,
//! image, meter, switch, button, list). Its content is rebuilt from the
//! engine's state whenever that changes, so it stays live like the web
//! panels did. Switches and buttons send ordinary Orbit actions.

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
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute},
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::*,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};
use windows_numerics::Matrix3x2;
use winit::event_loop::EventLoopProxy;

/* ------------------------------------------------------------------ blocks */

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading { icon: &'static str, title: String, sub: String },
    Big { text: String, caption: String, color: Option<(u8, u8, u8)> },
    Text { text: String, muted: bool, bold: bool, wrap: bool },
    Image { key: Option<String>, placeholder: String },
    Meter { fraction: f32, color: (u8, u8, u8) },
    Stats(Vec<(String, String, bool)>),
    Switch { label: String, sub: String, on: bool, actions: Vec<(&'static str, Value)> },
    Button { label: String, primary: bool, enabled: bool, actions: Vec<(&'static str, Value)>, close: bool },
    List(Vec<(String, String)>),
    Gap(f32),
    /// An extension: open its panel, pin it to the toolbar, switch it on or off.
    Extension { id: String, name: String, caption: String, icon: Option<String>, enabled: bool, pinned: bool, busy: bool, open: Vec<(&'static str, Value)> },
    /// A QR code: rows of '1' (dark) and '0' (light) modules.
    Qr(Vec<String>),
    /// A label with a segmented choice, e.g. a site permission: ask, allow, block.
    Choice { label: String, selected: usize, options: Vec<String>, enabled: bool, actions: Vec<Vec<(&'static str, Value)>> },
}

const SEG_W: f32 = 58.0;
/// The kind of the achievement toast: clickable without taking focus.
pub const TOAST: &str = "toast";
const QR_SIDE: f32 = 232.0;

const W_PAD: f32 = 16.0;

fn grade_color(letter: &str) -> (u8, u8, u8) {
    match letter {
        "A" => (0x1f, 0xb3, 0x6b),
        "B" => (0x7c, 0xc2, 0x44),
        "C" => (0xe7, 0xb4, 0x16),
        "D" => (0xf0, 0x8a, 0x24),
        "E" => (0xe5, 0x53, 0x2d),
        "F" => (0xd3, 0x2f, 0x4f),
        _ => (0x8a, 0x8f, 0x98),
    }
}

fn grade_text(letter: &str) -> &'static str {
    match letter {
        "A" => "Bardzo dobra prywatność",
        "B" => "Dobra prywatność",
        "C" => "Przeciętna prywatność",
        "D" => "Słaba prywatność",
        "E" => "Zła prywatność",
        "F" => "Bardzo zła prywatność",
        _ => "",
    }
}

fn reason(lang: &str, r: &Value) -> String {
    let key = r["key"].as_str().unwrap_or("");
    let base = match key {
        "http" => "Połączenie nie jest szyfrowane",
        "trackers" => "Trackery: {n}",
        "ads" => "Reklamy: {n}",
        "third" => "Inne firmy na stronie: {n}",
        "fingerprint" => "Próby rozpoznania urządzenia: {n}",
        other => other,
    };
    let mut text = tr(lang, base).replace("{n}", &r["n"].as_u64().unwrap_or(0).to_string());
    if key == "fingerprint" {
        let kinds: Vec<String> = r["kinds"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|k| k.as_str())
            .map(|k| tr(lang, match k { "canvas" => "obraz", "webgl" => "karta graficzna", "audio" => "dźwięk", o => o }))
            .collect();
        if !kinds.is_empty() {
            text.push_str(&format!(" ({})", kinds.join(", ")));
        }
    }
    text
}

/// The protection popup for the active page, as in the web panel.
/// `p` is the engine's protection state, `grade` its privacy grade.
pub fn protection_blocks(lang: &str, p: &Value, grade: &Value) -> Vec<Block> {
    let t = |s: &str| tr(lang, s);
    let host = p["host"].as_str().unwrap_or("");
    let ads = p["ads"].as_u64().unwrap_or(0);
    let trackers = p["trackers"].as_u64().unwrap_or(0);
    let paused = p["paused"].as_bool().unwrap_or(false);
    let mut out = vec![Block::Heading {
        icon: "shield",
        title: t("Ochrona Orbit"),
        sub: if host.is_empty() { t("Nowa karta") } else { host.to_string() },
    }];
    if let Some(letter) = grade["letter"].as_str() {
        let color = grade_color(letter);
        out.push(Block::Big { text: letter.to_string(), caption: format!("{}: {letter} · {}", t("Ocena prywatności"), t(grade_text(letter))), color: Some(color) });
        out.push(Block::Meter { fraction: (grade["score"].as_f64().unwrap_or(0.0) / 100.0).clamp(0.0, 1.0) as f32, color });
        let reasons: Vec<(String, String)> = grade["reasons"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| (reason(lang, r), format!("−{}", r["minus"].as_u64().unwrap_or(0))))
            .collect();
        if reasons.is_empty() {
            out.push(Block::List(vec![(t("Strona nie próbowała Cię śledzić."), String::new())]));
        } else {
            out.push(Block::List(reasons));
        }
        let tried = grade["reasons"].as_array().is_some_and(|r| r.iter().any(|r| r["key"] == "trackers" || r["key"] == "ads"));
        if tried && grade["paused"].as_bool() != Some(true) {
            out.push(Block::Text { text: t("Orbit zablokował reklamy i trackery — ocena pokazuje, czego próbowała strona."), muted: true, bold: false, wrap: true });
        }
        out.push(Block::Gap(6.0));
    }
    out.push(Block::Big { text: (ads + trackers).to_string(), caption: t("zablokowanych żądań na tej stronie"), color: None });
    out.push(Block::Text {
        text: if paused {
            t("Ochrona wstrzymana dla tej witryny.")
        } else {
            format!("{} · {}", t("Reklamy: {n}").replace("{n}", &ads.to_string()), t("Trackery: {n}").replace("{n}", &trackers.to_string()))
        },
        muted: true,
        bold: false,
        wrap: false,
    });
    out.push(Block::Gap(4.0));
    let ads_on = p["adsEnabled"].as_bool().unwrap_or(true);
    let trackers_on = p["trackersEnabled"].as_bool().unwrap_or(true);
    out.push(Block::Switch { label: t("Blokowanie reklam"), sub: t("Filtry EasyList"), on: ads_on, actions: vec![("preferences", json!({"blockAds": !ads_on}))] });
    out.push(Block::Switch { label: t("Blokowanie trackerów"), sub: t("Filtry EasyPrivacy"), on: trackers_on, actions: vec![("preferences", json!({"blockTrackers": !trackers_on}))] });
    out.push(Block::Button {
        label: t(if paused { "Wznów ochronę tej witryny" } else { "Wstrzymaj na tej witrynie" }),
        primary: false,
        enabled: !host.is_empty(),
        actions: vec![("protection-site", Value::Null)],
        close: false,
    });
    let hosts: Vec<(String, String)> = p["hosts"].as_array().into_iter().flatten().filter_map(|h| h.as_str()).take(8).map(|h| (h.to_string(), String::new())).collect();
    if !hosts.is_empty() {
        out.push(Block::List(hosts));
    }
    out.push(Block::Button { label: t("Odśwież stronę"), primary: true, enabled: true, actions: vec![("reload", Value::Null)], close: true });
    out.push(Block::Text { text: t("Ochrona działa lokalnie. Zmiana ustawień dotyczy kolejnych żądań; odśwież stronę, aby zobaczyć efekt."), muted: true, bold: false, wrap: true });
    out
}

/// The extensions popup under the puzzle button, as in the web menu.
/// `state` is the engine's extensions state, `pinned` the pinned ids.
pub fn extension_blocks(lang: &str, state: &Value, pinned: &[String]) -> Vec<Block> {
    let t = |s: &str| tr(lang, s);
    let manage = vec![("navigate", json!("orbit://extensions"))];
    let items = state["items"].as_array().cloned().unwrap_or_default();
    let busy = state["busy"].as_bool().unwrap_or(false);
    let mut out = vec![Block::Heading { icon: "puzzle", title: t("Rozszerzenia"), sub: String::new() }];
    if items.is_empty() {
        out.push(Block::Text { text: t("Dodatki do Twojego Orbit"), muted: false, bold: true, wrap: false });
        out.push(Block::Text { text: t("Dodaj rozszerzenia ze sklepu Chrome, a potem przypnij ulubione obok paska adresu."), muted: true, bold: false, wrap: true });
        out.push(Block::Gap(4.0));
        out.push(Block::Button { label: t("Dodaj rozszerzenie"), primary: true, enabled: true, actions: manage, close: true });
        return out;
    }
    for item in &items {
        let id = item["id"].as_str().unwrap_or("").to_string();
        if id.is_empty() {
            continue;
        }
        let enabled = item["enabled"].as_bool().unwrap_or(false);
        let popup = item["popup"].as_str().is_some_and(|s| !s.is_empty());
        let options = item["options"].as_str().is_some_and(|s| !s.is_empty());
        let caption = t(if !enabled {
            "Wyłączone"
        } else if popup {
            "Otwórz panel dodatku"
        } else if options {
            "Otwórz opcje"
        } else {
            "Działa na stronach"
        });
        let open = if popup {
            vec![("extension-open", json!(id))]
        } else if options {
            vec![("extension-options", json!(id))]
        } else {
            manage.clone()
        };
        out.push(Block::Extension {
            name: item["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(&id).to_string(),
            caption,
            icon: item["icon"].as_str().filter(|i| i.starts_with("data:image/")).map(str::to_string),
            enabled,
            pinned: pinned.iter().any(|p| *p == id),
            busy,
            open,
            id,
        });
    }
    if let Some(err) = state["error"].as_str().filter(|e| !e.is_empty()) {
        out.push(Block::Text { text: err.to_string(), muted: true, bold: false, wrap: true });
    }
    out.push(Block::Gap(4.0));
    out.push(Block::Button { label: t("Zarządzaj rozszerzeniami"), primary: false, enabled: true, actions: manage, close: true });
    out
}

/// The QR popup for the active page. `q` is {url, matrix, title}.
pub fn qr_blocks(lang: &str, q: &Value) -> Vec<Block> {
    let t = |s: &str| tr(lang, s);
    let url = q["url"].as_str().unwrap_or("");
    let rows: Vec<String> = q["matrix"].as_array().into_iter().flatten().filter_map(|r| r.as_str().map(str::to_string)).collect();
    let shown = url.trim_start_matches("https://").trim_start_matches("http://");
    vec![
        Block::Heading { icon: "qr", title: t("Kod QR strony"), sub: q["title"].as_str().unwrap_or("").to_string() },
        Block::Qr(rows),
        Block::Text { text: shown.to_string(), muted: false, bold: true, wrap: false },
        Block::Text { text: t("Zeskanuj aparatem telefonu, aby otworzyć tę stronę."), muted: true, bold: false, wrap: true },
        Block::Gap(2.0),
        Block::Button { label: t("Kopiuj adres"), primary: false, enabled: true, actions: vec![("copy-url", Value::Null)], close: true },
    ]
}

const PERMS: &[(&str, &str)] = &[
    ("camera", "Kamera"),
    ("microphone", "Mikrofon"),
    ("geolocation", "Lokalizacja"),
    ("notifications", "Powiadomienia"),
    ("clipboard", "Odczyt schowka"),
    ("downloads", "Automatyczne pobieranie"),
    ("autoplay", "Autoodtwarzanie"),
];

/// The site information popup under the address bar's lock.
/// `site` is the engine's site state, `hidden` how many page elements the user hid.
pub fn site_blocks(lang: &str, site: &Value, hidden: usize, verified: bool) -> Vec<Block> {
    let t = |s: &str| tr(lang, s);
    let secure = site["secure"].as_bool().unwrap_or(false);
    let unsupported = site["unsupported"].as_bool().unwrap_or(false);
    let mut out = vec![Block::Heading {
        icon: if verified { "verified" } else if secure { "lock" } else { "globe" },
        title: if verified { "repo.orbit".to_string() } else { site["host"].as_str().unwrap_or("").to_string() },
        sub: if secure { t("Połączenie jest szyfrowane (HTTPS).") } else { String::new() },
    }];
    if verified {
        out.push(Block::Text { text: t("Zweryfikowana strona"), muted: false, bold: true, wrap: false });
        out.push(Block::Text { text: t("Ta strona jest oficjalnym repozytorium Orbit - została ona zweryfikowana przez TeamOrbit"), muted: true, bold: false, wrap: true });
    }
    if !secure {
        out.push(Block::Text { text: t("Połączenie nie jest szyfrowane. Nie wpisuj tu haseł ani danych kart."), muted: false, bold: false, wrap: true });
    }
    out.push(Block::Gap(4.0));
    out.push(Block::Text { text: t("Uprawnienia"), muted: false, bold: true, wrap: false });
    let states = ["default", "allow", "deny"];
    for (key, label) in PERMS {
        let current = site["permissions"][*key].as_str().unwrap_or("default");
        out.push(Block::Choice {
            label: t(label),
            selected: states.iter().position(|s| *s == current).unwrap_or(0),
            options: ["Pytaj", "Zezwalaj", "Blokuj"].iter().map(|o| t(o)).collect(),
            enabled: !unsupported,
            actions: states.iter().map(|s| vec![("site-permission", json!({"name": key, "state": s}))]).collect(),
        });
    }
    if unsupported {
        out.push(Block::Text { text: t("Ta wersja WebView2 nie pozwala zmieniać uprawnień."), muted: true, bold: false, wrap: true });
    } else if site["loading"].as_bool().unwrap_or(false) {
        out.push(Block::Text { text: t("Wczytywanie uprawnień…"), muted: true, bold: false, wrap: false });
    }
    out.push(Block::Gap(6.0));
    let cleared = site["cleared"].as_bool().unwrap_or(false);
    out.push(Block::Button {
        label: t(if cleared { "Dane usunięte" } else { "Usuń ciasteczka i dane witryny" }),
        primary: false,
        enabled: !cleared,
        actions: vec![("site-clear", Value::Null)],
        close: false,
    });
    out.push(Block::Text {
        text: if hidden > 0 { format!("{}: {hidden}", t("Ukryte elementy")) } else { t("Brak ukrytych elementów") },
        muted: true,
        bold: false,
        wrap: false,
    });
    out.push(Block::Button { label: t("Ukryj element"), primary: false, enabled: true, actions: vec![("hide-element", Value::Null)], close: true });
    if hidden > 0 {
        out.push(Block::Button { label: t("Przywróć"), primary: false, enabled: true, actions: vec![("hidden-clear", Value::Null)], close: false });
    }
    out.push(Block::Button { label: t("Ochrona przed reklamami i trackerami"), primary: false, enabled: true, actions: vec![("protection", Value::Null)], close: false });
    out
}

fn size_text(lang: &str, mib: f64) -> String {
    let dec = if lang == "en" { "." } else { "," };
    if mib >= 1024.0 {
        format!("{} GB", format!("{:.1}", mib / 1024.0).replace('.', dec))
    } else {
        format!("{} MB", mib.round() as i64)
    }
}

/// The tab hover card, as in the web preview.
pub fn preview_blocks(lang: &str, tab: &Value, usage: &Value) -> Vec<Block> {
    let t = |s: &str| tr(lang, s);
    let b = |k: &str| tab[k].as_bool().unwrap_or(false);
    let id = tab["id"].as_u64().unwrap_or(0);
    let frozen = b("frozen");
    let thumb = b("thumbnail") || frozen;
    let status = if frozen {
        t("Zamrożona · widok strony zwolniony")
    } else if b("sleeping") {
        t("Uśpiona")
    } else if b("loading") {
        t("Ładowanie…")
    } else if thumb {
        t("Zapisany podgląd")
    } else {
        t("Podgląd pojawi się po otwarciu strony")
    };
    let mut out = vec![
        Block::Text { text: tab["title"].as_str().unwrap_or("").to_string(), muted: false, bold: true, wrap: false },
        Block::Text { text: tab["url"].as_str().unwrap_or("").to_string(), muted: true, bold: false, wrap: false },
        Block::Gap(6.0),
        Block::Image { key: thumb.then(|| format!("{}-{id}", if frozen { "frozen" } else { "tab" })), placeholder: status.clone() },
        Block::Text { text: status, muted: true, bold: false, wrap: false },
    ];
    if usage.is_object() && usage.get("asleep").is_none() {
        let ram = usage["ramMiB"].as_f64().filter(|r| *r >= 0.0);
        let cpu = usage["cpu"].as_f64();
        let dec = if lang == "en" { "." } else { "," };
        out.push(Block::Stats(vec![
            (t("Pamięć"), ram.map(|r| size_text(lang, r)).unwrap_or("—".into()), ram.is_some_and(|r| r > 1024.0)),
            (t("Procesor"), cpu.map(|c| format!("{}%", format!("{c:.1}").trim_end_matches(".0").replace('.', dec))).unwrap_or("…".into()), cpu.is_some_and(|c| c > 25.0)),
        ]));
    }
    out
}

/* ------------------------------------------------------------------ window */

const CLASS: windows::core::PCWSTR = w!("OrbitCard30");

struct Fonts {
    title: Option<IDWriteTextFormat>,
    body: Option<IDWriteTextFormat>,
    small: Option<IDWriteTextFormat>,
    big: Option<IDWriteTextFormat>,
    bold: Option<IDWriteTextFormat>,
    right: Option<IDWriteTextFormat>,
    center: Option<IDWriteTextFormat>,
    center_small: Option<IDWriteTextFormat>,
}

struct Card {
    hwnd: HWND,
    proxy: EventLoopProxy<Event>,
    kind: &'static str,
    interactive: bool,
    blocks: Vec<Block>,
    /// Each block's top and height, in interface pixels.
    spans: Vec<(f32, f32)>,
    width: f32,
    height: f32,
    scale: f32,
    dark: bool,
    accent: (u8, u8, u8),
    hover: Option<(usize, u8)>,
    tracking: bool,
    anchor: (i32, i32, bool),
    dwrite: Option<IDWriteFactory>,
    factory: ID2D1Factory,
    rt: Option<ID2D1HwndRenderTarget>,
    stroke: Option<ID2D1StrokeStyle>,
    fonts: Fonts,
    icons: HashMap<&'static str, Option<ID2D1PathGeometry>>,
    images: HashMap<String, Option<(ID2D1Bitmap, f32, f32)>>,
}

thread_local! {
    static CARD: RefCell<Option<Card>> = const { RefCell::new(None) };
    static CLOSED: Cell<Option<(&'static str, Instant)>> = const { Cell::new(None) };
}

fn format(dw: &IDWriteFactory, size: f32, weight: DWRITE_FONT_WEIGHT, align: DWRITE_TEXT_ALIGNMENT, wrap: bool) -> Option<IDWriteTextFormat> {
    unsafe {
        let f = dw.CreateTextFormat(w!("Segoe UI"), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("")).ok()?;
        let _ = f.SetWordWrapping(if wrap { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP });
        let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        let _ = f.SetTextAlignment(align);
        if !wrap {
            if let Ok(sign) = dw.CreateEllipsisTrimmingSign(&f) {
                let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
                let _ = f.SetTrimming(&trimming, &sign);
            }
        }
        Some(f)
    }
}

impl Card {
    fn wrapped_height(&self, text: &str, width: f32) -> f32 {
        let (Some(dw), Some(f)) = (&self.dwrite, &self.fonts.small) else { return 18.0 };
        unsafe {
            let wrap = format(dw, 12.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING, true);
            let f = wrap.as_ref().unwrap_or(f);
            let Ok(layout) = dw.CreateTextLayout(&wide(text), f, width, 1000.0) else { return 18.0 };
            let mut m = DWRITE_TEXT_METRICS::default();
            if layout.GetMetrics(&mut m).is_ok() { m.height.ceil() + 4.0 } else { 18.0 }
        }
    }

    fn block_height(&self, b: &Block) -> f32 {
        let inner = self.width - 2.0 * W_PAD;
        match b {
            Block::Heading { .. } => 44.0,
            Block::Big { .. } => 52.0,
            Block::Text { wrap: true, text, .. } => self.wrapped_height(text, inner),
            Block::Text { bold: true, .. } => 22.0,
            Block::Text { .. } => 20.0,
            Block::Image { .. } => (inner * 9.0 / 16.0).round() + 8.0,
            Block::Meter { .. } => 12.0,
            Block::Stats(_) => 26.0,
            Block::Switch { .. } => 46.0,
            Block::Button { .. } => 44.0,
            Block::List(items) => items.len() as f32 * 20.0 + 6.0,
            Block::Gap(g) => *g,
            Block::Extension { .. } => 52.0,
            Block::Qr(_) => QR_SIDE.min(inner) + 16.0,
            Block::Choice { .. } => 38.0,
        }
    }

    fn relayout(&mut self) {
        let mut y = 12.0;
        let heights: Vec<f32> = self.blocks.iter().map(|b| self.block_height(b)).collect();
        self.spans = heights
            .iter()
            .map(|h| {
                let s = (y, *h);
                y += h;
                s
            })
            .collect();
        self.height = y + 12.0;
    }

    fn clickable(&self, i: usize) -> bool {
        matches!(self.blocks.get(i), Some(Block::Switch { .. }) | Some(Block::Button { enabled: true, .. }) | Some(Block::Extension { .. }) | Some(Block::Choice { enabled: true, .. }))
    }

    /// The block under the pointer and, for an extension row, which part:
    /// 0 opens it, 1 pins it, 2 switches it on or off.
    fn hit(&self, x: f32, y: f32) -> Option<(usize, u8)> {
        let i = self.spans.iter().position(|(top, h)| y >= *top && y < top + h).filter(|i| self.clickable(*i))?;
        if let Block::Extension { enabled, busy, .. } = &self.blocks[i] {
            let right = self.width - W_PAD;
            let zone = if x >= right - 44.0 {
                2
            } else if x >= right - 44.0 - 36.0 {
                1
            } else {
                0
            };
            return match zone {
                2 if *busy => None,
                0 if !*enabled => None,
                z => Some((i, z)),
            };
        }
        if let Block::Choice { options, .. } = &self.blocks[i] {
            let left = self.width - W_PAD - SEG_W * options.len() as f32;
            if x < left {
                return None;
            }
            return Some((i, (((x - left) / SEG_W) as usize).min(options.len().saturating_sub(1)) as u8));
        }
        Some((i, 0))
    }

    /// What clicking a part does: (actions, close the card).
    fn actions_at(&self, i: usize, zone: u8) -> Option<(Vec<(&'static str, Value)>, bool)> {
        match self.blocks.get(i)? {
            Block::Switch { actions, .. } => Some((actions.clone(), false)),
            Block::Button { actions, close, .. } => Some((actions.clone(), *close)),
            Block::Extension { id, enabled, open, .. } => Some(match zone {
                0 => (open.clone(), true),
                1 => (vec![("extension-pin", json!(id))], false),
                _ => (vec![("extension-enable", json!({"id": id, "enabled": !enabled}))], false),
            }),
            Block::Choice { actions, selected, .. } if zone as usize != *selected => Some((actions.get(zone as usize)?.clone(), false)),
            _ => None,
        }
    }

    fn place(&self) -> (i32, i32, i32, i32) {
        let w = (self.width * self.scale).round() as i32;
        let h = (self.height * self.scale).round() as i32;
        let (ax, ay, right) = self.anchor;
        unsafe {
            let monitor = MonitorFromPoint(POINT { x: ax, y: ay }, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(monitor, &mut info);
            let work = info.rcWork;
            let x = (if right { ax - w } else { ax }).clamp(work.left + 4, (work.right - w - 4).max(work.left));
            let h = h.min(work.bottom - ay - 8).max(60);
            (x, ay, w, h)
        }
    }

    fn icon(&mut self, name: &'static str) -> Option<ID2D1PathGeometry> {
        if !self.icons.contains_key(name) {
            let geo = symbol(name).and_then(|d| build_path(&self.factory, d));
            self.icons.insert(name, geo);
        }
        self.icons.get(name).cloned().flatten()
    }

    fn bitmap(&mut self, rt: &ID2D1HwndRenderTarget, key: &str) -> Option<(ID2D1Bitmap, f32, f32)> {
        if let Some(b) = self.images.get(key) {
            return b.clone();
        }
        let made = (|| {
            let bytes = if let Some(data) = key.strip_prefix("data:") {
                use base64::Engine as _;
                base64::engine::general_purpose::STANDARD.decode(data.split_once(";base64,")?.1).ok()?
            } else {
                crate::assets::image(key)?
            };
            let img = image::load_from_memory(&bytes).ok()?.into_rgba8();
            let img = if img.width() > 640 { image::imageops::thumbnail(&img, 640, 640 * img.height() / img.width().max(1)) } else { img };
            let (w, h) = img.dimensions();
            let mut bgra = Vec::with_capacity((w * h * 4) as usize);
            for p in img.pixels() {
                let a = p[3] as u32;
                bgra.extend_from_slice(&[(p[2] as u32 * a / 255) as u8, (p[1] as u32 * a / 255) as u8, (p[0] as u32 * a / 255) as u8, p[3]]);
            }
            let bmp = unsafe {
                rt.CreateBitmap(
                    D2D_SIZE_U { width: w, height: h },
                    Some(bgra.as_ptr() as *const _),
                    w * 4,
                    &D2D1_BITMAP_PROPERTIES {
                        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                        dpiX: 96.0,
                        dpiY: 96.0,
                    },
                )
                .ok()?
            };
            Some((bmp, w as f32, h as f32))
        })();
        if self.images.len() > 64 {
            self.images.clear();
        }
        self.images.insert(key.to_string(), made.clone());
        made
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
                self.images.clear();
            }
            let Some(rt) = self.rt.clone() else { return };
            let _ = rt.Resize(&px);
            let dpi = 96.0 * self.scale;
            rt.SetDpi(dpi, dpi);
            let (bg, soft, hover, text, muted, line) = if self.dark {
                (rgb(0x24, 0x26, 0x2b), rgb(0x1b, 0x1d, 0x21), rgb(0x33, 0x36, 0x3e), rgb(0xe6, 0xe9, 0xf0), rgb(0x8d, 0x94, 0xa1), rgb(0x3a, 0x3d, 0x45))
            } else {
                (rgb(0xff, 0xff, 0xff), rgb(0xf0, 0xf2, 0xf6), rgb(0xe6, 0xea, 0xf1), rgb(0x27, 0x2c, 0x38), rgb(0x7c, 0x87, 0x9b), rgb(0xdd, 0xe1, 0xe8))
            };
            let accent = rgb(self.accent.0, self.accent.1, self.accent.2);
            let white = rgb(0xff, 0xff, 0xff);
            rt.BeginDraw();
            rt.Clear(Some(&bg));
            let brush = |c| rt.CreateSolidColorBrush(&c, None).ok();
            let (Some(text_b), Some(muted_b), Some(soft_b), Some(hover_b), Some(line_b), Some(accent_b), Some(white_b)) =
                (brush(text), brush(muted), brush(soft), brush(hover), brush(line), brush(accent), brush(white))
            else {
                let _ = rt.EndDraw(None, None);
                return;
            };
            let inner = self.width - 2.0 * W_PAD;
            let draw = |s: &str, f: &Option<IDWriteTextFormat>, r: D2D_RECT_F, b: &ID2D1SolidColorBrush| {
                if let Some(f) = f {
                    rt.DrawText(&wide(s), f, &r, b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
            };
            let blocks = self.blocks.clone();
            for (i, b) in blocks.iter().enumerate() {
                let (top, h) = self.spans[i];
                let lit = self.hover.map(|h| h.0) == Some(i);
                let zone = self.hover.filter(|h| h.0 == i).map(|h| h.1);
                match b {
                    Block::Heading { icon, title, sub } => {
                        let rr = D2D1_ROUNDED_RECT { rect: rect(W_PAD, top + 4.0, 36.0, 36.0), radiusX: 10.0, radiusY: 10.0 };
                        rt.FillRoundedRectangle(&rr, &soft_b);
                        if let Some(geo) = self.icon(icon) {
                            rt.SetTransform(&(Matrix3x2::scale(20.0 / 24.0, 20.0 / 24.0) * Matrix3x2::translation(W_PAD + 8.0, top + 12.0)));
                            rt.DrawGeometry(&geo, &accent_b, 1.9, self.stroke.as_ref());
                            rt.SetTransform(&Matrix3x2::identity());
                        }
                        draw(title, &self.fonts.title, rect(W_PAD + 48.0, top + 2.0, inner - 48.0, 22.0), &text_b);
                        draw(sub, &self.fonts.small, rect(W_PAD + 48.0, top + 22.0, inner - 48.0, 18.0), &muted_b);
                    }
                    Block::Big { text, caption, color } => {
                        let c = color.map(|c| rgb(c.0, c.1, c.2));
                        let cb = c.and_then(brush);
                        let big_w = if color.is_some() { 44.0 } else { 20.0 * text.chars().count() as f32 + 6.0 };
                        if let Some(cb) = &cb {
                            let rr = D2D1_ROUNDED_RECT { rect: rect(W_PAD, top + 6.0, 40.0, 40.0), radiusX: 12.0, radiusY: 12.0 };
                            rt.FillRoundedRectangle(&rr, cb);
                            draw(text, &self.fonts.center, rect(W_PAD, top + 6.0, 40.0, 40.0), &white_b);
                        } else {
                            draw(text, &self.fonts.big, rect(W_PAD, top, big_w, h), &text_b);
                        }
                        let cx = W_PAD + big_w + 6.0;
                        let cw = inner - big_w - 6.0;
                        if let Some((head, tail)) = caption.split_once(" · ") {
                            draw(head, &self.fonts.bold, rect(cx, top + 7.0, cw, 20.0), &text_b);
                            draw(tail, &self.fonts.small, rect(cx, top + 26.0, cw, 18.0), &muted_b);
                        } else {
                            draw(caption, &self.fonts.body, rect(cx, top, cw, h), &muted_b);
                        }
                    }
                    Block::Text { text, muted, bold, wrap } => {
                        let f = if *wrap {
                            self.dwrite.as_ref().and_then(|dw| format(dw, 12.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING, true))
                        } else if *bold {
                            self.fonts.bold.clone()
                        } else if *muted {
                            self.fonts.small.clone()
                        } else {
                            self.fonts.body.clone()
                        };
                        draw(text, &f, rect(W_PAD, top, inner, h), if *muted { &muted_b } else { &text_b });
                    }
                    Block::Image { key, placeholder } => {
                        let r = rect(W_PAD, top + 2.0, inner, h - 8.0);
                        let rr = D2D1_ROUNDED_RECT { rect: r, radiusX: 8.0, radiusY: 8.0 };
                        rt.FillRoundedRectangle(&rr, &soft_b);
                        let bmp = key.as_deref().and_then(|k| self.bitmap(&rt, k));
                        if let Some((bmp, bw, bh)) = bmp {
                            // cover the box, keeping the picture's proportions
                            let (rw, rh) = (r.right - r.left, r.bottom - r.top);
                            let s = (rw / bw).max(rh / bh);
                            let (sw, sh) = (rw / s, rh / s);
                            let src = D2D_RECT_F { left: (bw - sw) / 2.0, top: 0.0, right: (bw + sw) / 2.0, bottom: sh };
                            rt.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                            rt.DrawBitmap(&bmp, Some(&r), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&src));
                            rt.PopAxisAlignedClip();
                        } else {
                            draw(placeholder, &self.fonts.center_small, r, &muted_b);
                        }
                    }
                    Block::Meter { fraction, color } => {
                        let rr = D2D1_ROUNDED_RECT { rect: rect(W_PAD, top + 3.0, inner, 6.0), radiusX: 3.0, radiusY: 3.0 };
                        rt.FillRoundedRectangle(&rr, &soft_b);
                        if let Some(cb) = brush(rgb(color.0, color.1, color.2)) {
                            let rr = D2D1_ROUNDED_RECT { rect: rect(W_PAD, top + 3.0, inner * fraction.max(0.04), 6.0), radiusX: 3.0, radiusY: 3.0 };
                            rt.FillRoundedRectangle(&rr, &cb);
                        }
                    }
                    Block::Stats(items) => {
                        let col = inner / items.len().max(1) as f32;
                        for (k, (label, value, warn)) in items.iter().enumerate() {
                            let x = W_PAD + k as f32 * col;
                            draw(label, &self.fonts.small, rect(x, top, col * 0.55, h), &muted_b);
                            let warn_b = warn.then(|| brush(rgb(0xe5, 0x53, 0x2d))).flatten();
                            draw(value, &self.fonts.bold, rect(x + col * 0.5, top, col * 0.5 - 8.0, h), warn_b.as_ref().unwrap_or(&text_b));
                        }
                    }
                    Block::Switch { label, sub, on, .. } => {
                        if lit {
                            let rr = D2D1_ROUNDED_RECT { rect: rect(W_PAD - 8.0, top + 2.0, inner + 16.0, h - 4.0), radiusX: 8.0, radiusY: 8.0 };
                            rt.FillRoundedRectangle(&rr, &hover_b);
                        }
                        draw(label, &self.fonts.body, rect(W_PAD, top + 4.0, inner - 56.0, 20.0), &text_b);
                        draw(sub, &self.fonts.small, rect(W_PAD, top + 23.0, inner - 56.0, 17.0), &muted_b);
                        let sx = W_PAD + inner - 40.0;
                        let track = D2D1_ROUNDED_RECT { rect: rect(sx, top + 13.0, 40.0, 22.0), radiusX: 11.0, radiusY: 11.0 };
                        rt.FillRoundedRectangle(&track, if *on { &accent_b } else { &line_b });
                        let knob = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: if *on { sx + 29.0 } else { sx + 11.0 }, Y: top + 24.0 }, radiusX: 8.0, radiusY: 8.0 };
                        rt.FillEllipse(&knob, &white_b);
                    }
                    Block::Button { label, primary, enabled, .. } => {
                        let r = rect(W_PAD, top + 5.0, inner, h - 10.0);
                        let rr = D2D1_ROUNDED_RECT { rect: r, radiusX: 9.0, radiusY: 9.0 };
                        if *primary {
                            rt.FillRoundedRectangle(&rr, &accent_b);
                            if lit {
                                if let Some(sheen) = brush(windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 0.12 }) {
                                    rt.FillRoundedRectangle(&rr, &sheen);
                                }
                            }
                            draw(label, &self.fonts.center, r, &white_b);
                        } else {
                            rt.FillRoundedRectangle(&rr, if lit && *enabled { &hover_b } else { &soft_b });
                            draw(label, &self.fonts.center, r, if *enabled { &text_b } else { &muted_b });
                        }
                    }
                    Block::List(items) => {
                        for (k, (left, right)) in items.iter().enumerate() {
                            let y = top + 3.0 + k as f32 * 20.0;
                            draw(left, &self.fonts.small, rect(W_PAD, y, inner - 40.0, 20.0), &text_b);
                            draw(right, &self.fonts.right, rect(W_PAD + inner - 40.0, y, 40.0, 20.0), &muted_b);
                        }
                    }
                    Block::Gap(_) => {}
                    Block::Qr(rows) => {
                        let side = QR_SIDE.min(inner);
                        let x0 = W_PAD + (inner - side) / 2.0;
                        let y0 = top + 8.0;
                        let rr = D2D1_ROUNDED_RECT { rect: rect(x0, y0, side, side), radiusX: 10.0, radiusY: 10.0 };
                        rt.FillRoundedRectangle(&rr, &white_b);
                        let n = rows.len().max(1) as f32;
                        let quiet = 3.0;
                        let m = (side / (n + quiet * 2.0)).floor().max(1.0);
                        let off = (side - m * n) / 2.0;
                        if let Some(ink) = brush(rgb(0x11, 0x11, 0x11)) {
                            for (ry, row) in rows.iter().enumerate() {
                                for (rx, c) in row.chars().enumerate() {
                                    if c == '1' {
                                        rt.FillRectangle(&rect(x0 + off + rx as f32 * m, y0 + off + ry as f32 * m, m, m), &ink);
                                    }
                                }
                            }
                        }
                    }
                    Block::Choice { label, selected, options, enabled, .. } => {
                        let segs = options.len() as f32;
                        let left = self.width - W_PAD - SEG_W * segs;
                        draw(label, &self.fonts.body, rect(W_PAD, top, left - W_PAD - 6.0, h), if *enabled { &text_b } else { &muted_b });
                        let track = D2D1_ROUNDED_RECT { rect: rect(left, top + 5.0, SEG_W * segs, h - 10.0), radiusX: 8.0, radiusY: 8.0 };
                        rt.FillRoundedRectangle(&track, &soft_b);
                        for (k, o) in options.iter().enumerate() {
                            let r = rect(left + k as f32 * SEG_W + 2.0, top + 7.0, SEG_W - 4.0, h - 14.0);
                            let rr = D2D1_ROUNDED_RECT { rect: r, radiusX: 6.0, radiusY: 6.0 };
                            if k == *selected {
                                rt.FillRoundedRectangle(&rr, if *enabled { &accent_b } else { &line_b });
                            } else if zone == Some(k as u8) && *enabled {
                                rt.FillRoundedRectangle(&rr, &hover_b);
                            }
                            draw(o, &self.fonts.center_small, r, if k == *selected && *enabled { &white_b } else if *enabled { &text_b } else { &muted_b });
                        }
                    }
                    Block::Extension { name, caption, icon, enabled, pinned, busy, .. } => {
                        let right = self.width - W_PAD;
                        if zone == Some(0) {
                            let rr = D2D1_ROUNDED_RECT { rect: rect(W_PAD - 8.0, top + 2.0, inner - 72.0, h - 4.0), radiusX: 8.0, radiusY: 8.0 };
                            rt.FillRoundedRectangle(&rr, &hover_b);
                        }
                        let ib = rect(W_PAD, top + 12.0, 28.0, 28.0);
                        let bmp = icon.as_deref().and_then(|k| self.bitmap(&rt, k));
                        if let Some((bmp, _, _)) = bmp {
                            rt.DrawBitmap(&bmp, Some(&ib), if *enabled { 1.0 } else { 0.45 }, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                        } else {
                            let rr = D2D1_ROUNDED_RECT { rect: ib, radiusX: 7.0, radiusY: 7.0 };
                            rt.FillRoundedRectangle(&rr, &soft_b);
                            if let Some(geo) = self.icon("puzzle") {
                                rt.SetTransform(&(Matrix3x2::scale(16.0 / 24.0, 16.0 / 24.0) * Matrix3x2::translation(W_PAD + 6.0, top + 18.0)));
                                rt.DrawGeometry(&geo, &muted_b, 1.8, self.stroke.as_ref());
                                rt.SetTransform(&Matrix3x2::identity());
                            }
                        }
                        let tw = inner - 40.0 - 84.0;
                        draw(name, &self.fonts.bold, rect(W_PAD + 40.0, top + 8.0, tw, 20.0), if *enabled { &text_b } else { &muted_b });
                        draw(caption, &self.fonts.small, rect(W_PAD + 40.0, top + 27.0, tw, 17.0), &muted_b);
                        // pin
                        let px = right - 44.0 - 34.0;
                        if zone == Some(1) {
                            let rr = D2D1_ROUNDED_RECT { rect: rect(px, top + 10.0, 32.0, 32.0), radiusX: 8.0, radiusY: 8.0 };
                            rt.FillRoundedRectangle(&rr, &hover_b);
                        }
                        if let Some(geo) = self.icon("pin") {
                            rt.SetTransform(&(Matrix3x2::scale(18.0 / 24.0, 18.0 / 24.0) * Matrix3x2::translation(px + 7.0, top + 17.0)));
                            if *pinned {
                                rt.FillGeometry(&geo, &accent_b, None);
                            }
                            rt.DrawGeometry(&geo, if *pinned { &accent_b } else { &muted_b }, 1.8, self.stroke.as_ref());
                            rt.SetTransform(&Matrix3x2::identity());
                        }
                        // on/off
                        let sx = right - 36.0;
                        let track = D2D1_ROUNDED_RECT { rect: rect(sx, top + 16.0, 36.0, 20.0), radiusX: 10.0, radiusY: 10.0 };
                        rt.FillRoundedRectangle(&track, if *enabled && !busy { &accent_b } else { &line_b });
                        let knob = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: if *enabled { sx + 26.0 } else { sx + 10.0 }, Y: top + 26.0 }, radiusX: 7.0, radiusY: 7.0 };
                        rt.FillEllipse(&knob, &white_b);
                    }
                }
            }
            let hh = px.height as f32 / self.scale;
            rt.DrawRectangle(&rect(0.5, 0.5, self.width - 1.0, hh - 1.0), &line_b, 1.0, None);
            if rt.EndDraw(None, None).is_err() {
                self.rt = None;
            }
        }
    }
}

thread_local! {
    /// Where the hover card and the protection popup are anchored on screen.
    static PREVIEW_AT: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
    static PROTECTION_AT: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
    static EXTENSIONS_AT: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
    static QR_AT: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
    static SITE_AT: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
}

pub fn open_kind() -> Option<&'static str> {
    CARD.with(|c| c.try_borrow().ok().and_then(|c| c.as_ref().map(|c| c.kind)))
}

fn just_closed(kind: &str) -> bool {
    CLOSED.with(|c| c.get()).is_some_and(|(k, t)| k == kind && t.elapsed() < Duration::from_millis(350))
}

pub struct Open {
    pub owner: HWND,
    pub proxy: EventLoopProxy<Event>,
    pub kind: &'static str,
    /// Interactive cards take the keyboard and close when focus leaves;
    /// the hover preview never takes focus.
    pub interactive: bool,
    pub blocks: Vec<Block>,
    pub x: i32,
    pub y: i32,
    pub align_right: bool,
    pub width: f32,
    pub scale: f32,
    pub dark: bool,
    pub accent: (u8, u8, u8),
}

/// Opens a card, or refreshes the open card of the same kind in place.
pub fn open(o: Open) -> bool {
    if o.interactive && open_kind() != Some(o.kind) && just_closed(o.kind) {
        return false;
    }
    if open_kind().is_some_and(|k| k != o.kind) {
        close();
    }
    let refreshed = CARD.with(|c| {
        let mut c = c.try_borrow_mut().ok()?;
        let card = c.as_mut()?;
        card.blocks = o.blocks.clone();
        card.anchor = (o.x, o.y, o.align_right);
        card.scale = o.scale.max(0.5);
        card.dark = o.dark;
        card.relayout();
        if card.hover.is_some_and(|h| !card.clickable(h.0)) {
            card.hover = None;
        }
        Some((card.hwnd, card.place()))
    });
    unsafe {
        if let Some((hwnd, (x, y, w, h))) = refreshed {
            let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
            let _ = InvalidateRect(Some(hwnd), None, false);
            write_test_card();
            return true;
        }
        let Ok(module) = GetModuleHandleW(None) else { return false };
        let class = WNDCLASSW {
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(wndproc),
            hInstance: module.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&class);
        let Ok(factory) = D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) else { return false };
        // a toast takes clicks but never the keyboard; other passive cards let clicks through
        let ex = if o.interactive {
            WS_EX_TOOLWINDOW
        } else if o.kind == TOAST {
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE
        } else {
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT
        };
        let Ok(hwnd) = CreateWindowExW(ex, CLASS, w!("Orbit"), WS_POPUP, o.x, o.y, 10, 10, Some(o.owner), None, Some(module.into()), None) else {
            return false;
        };
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as _, std::mem::size_of_val(&corner) as u32);
        let dwrite = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED).ok();
        let f = |size, weight, align| dwrite.as_ref().and_then(|d| format(d, size, weight, align, false));
        let fonts = Fonts {
            title: f(15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING),
            body: f(13.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING),
            small: f(12.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING),
            big: f(30.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING),
            bold: f(13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING),
            right: f(12.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_TRAILING),
            center: f(13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER),
            center_small: f(12.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER),
        };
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
        let mut card = Card {
            hwnd,
            proxy: o.proxy,
            kind: o.kind,
            interactive: o.interactive,
            blocks: o.blocks,
            spans: Vec::new(),
            width: o.width,
            height: 100.0,
            scale: o.scale.max(0.5),
            dark: o.dark,
            accent: o.accent,
            hover: None,
            tracking: false,
            anchor: (o.x, o.y, o.align_right),
            dwrite,
            factory,
            rt: None,
            stroke,
            fonts,
            icons: HashMap::new(),
            images: HashMap::new(),
        };
        card.relayout();
        let (x, y, w, h) = card.place();
        let interactive = card.interactive;
        CARD.with(|c| *c.borrow_mut() = Some(card));
        let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
        if interactive {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = crate::foreground30(hwnd);
            let _ = SetFocus(Some(hwnd));
        } else {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        write_test_card();
        true
    }
}

pub fn close() {
    let taken = CARD.with(|c| c.try_borrow_mut().ok().and_then(|mut c| c.take()));
    if let Some(card) = taken {
        CLOSED.with(|c| c.set(Some((card.kind, Instant::now()))));
        unsafe {
            let _ = DestroyWindow(card.hwnd);
        }
        write_test_card();
    }
}

/// For end-to-end tests: the open card's clickable blocks in device pixels.
fn write_test_card() {
    let Some(dir) = std::env::var_os("ORBIT_TEST_DATA") else { return };
    let path = std::path::PathBuf::from(dir).join("card30.json");
    let data = CARD.with(|c| {
        c.try_borrow().ok().and_then(|c| {
            c.as_ref().map(|card| {
                let blocks: Vec<Value> = card
                    .blocks
                    .iter()
                    .zip(&card.spans)
                    .map(|(b, (top, h))| {
                        let (kind, label, on) = match b {
                            Block::Heading { title, sub, .. } => ("heading", format!("{title} | {sub}"), None),
                            Block::Big { text, caption, .. } => ("big", format!("{text} | {caption}"), None),
                            Block::Text { text, .. } => ("text", text.clone(), None),
                            Block::Image { key, .. } => ("image", key.clone().unwrap_or_default(), None),
                            Block::Meter { fraction, .. } => ("meter", fraction.to_string(), None),
                            Block::Stats(items) => ("stats", items.iter().map(|i| format!("{}: {}", i.0, i.1)).collect::<Vec<_>>().join(" | "), None),
                            Block::Switch { label, on, .. } => ("switch", label.clone(), Some(*on)),
                            Block::Button { label, enabled, .. } => ("button", label.clone(), Some(*enabled)),
                            Block::List(items) => ("list", items.iter().map(|i| i.0.clone()).collect::<Vec<_>>().join(" | "), None),
                            Block::Gap(_) => ("gap", String::new(), None),
                            Block::Extension { name, enabled, pinned, .. } => ("extension", format!("{name}{}", if *pinned { " (pinned)" } else { "" }), Some(*enabled)),
                            Block::Qr(rows) => ("qr", rows.len().to_string(), None),
                            Block::Choice { label, enabled, .. } => ("choice", label.clone(), Some(*enabled)),
                        };
                        let (selected, segs) = match b {
                            Block::Choice { selected, options, .. } => {
                                let left = card.width - W_PAD - SEG_W * options.len() as f32;
                                (json!(selected), json!((0..options.len()).map(|k| (left + (k as f32 + 0.5) * SEG_W) * card.scale).collect::<Vec<_>>()))
                            }
                            _ => (Value::Null, Value::Null),
                        };
                        let right = card.width - W_PAD;
                        json!({"kind": kind, "label": label, "on": on, "x": card.width / 2.0 * card.scale, "y": (top + h / 2.0) * card.scale,
                            "pinX": (right - 44.0 - 18.0) * card.scale, "switchX": (right - 18.0) * card.scale, "openX": (W_PAD + 60.0) * card.scale, "selected": selected, "segX": segs})
                    })
                    .collect();
                json!({"kind": card.kind, "hwnd": card.hwnd.0 as usize, "blocks": blocks})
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
        let x_px = (lparam.0 & 0xffff) as i16 as f32;
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                CARD.with(|c| {
                    if let Ok(mut c) = c.try_borrow_mut() {
                        if let Some(card) = c.as_mut().filter(|c| c.hwnd == hwnd) {
                            card.paint();
                        }
                    }
                });
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_MOUSEACTIVATE => {
                let interactive = CARD.with(|c| c.try_borrow().ok().and_then(|c| c.as_ref().map(|c| c.interactive))).unwrap_or(false);
                LRESULT(if interactive { MA_ACTIVATE } else { MA_NOACTIVATE } as isize)
            }
            WM_MOUSEMOVE | 0x02A3 /* WM_MOUSELEAVE */ => {
                CARD.with(|c| {
                    if let Ok(mut c) = c.try_borrow_mut() {
                        if let Some(card) = c.as_mut().filter(|c| c.hwnd == hwnd && (c.interactive || c.kind == TOAST)) {
                            let hover = if msg == 0x02A3 {
                                card.tracking = false;
                                None
                            } else {
                                if !card.tracking {
                                    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                                    let _ = TrackMouseEvent(&mut t);
                                    card.tracking = true;
                                }
                                card.hit(x_px / card.scale, y_px / card.scale)
                            };
                            if hover != card.hover {
                                card.hover = hover;
                                let _ = InvalidateRect(Some(hwnd), None, false);
                            }
                        }
                    }
                });
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let chosen = CARD.with(|c| {
                    let c = c.try_borrow().ok()?;
                    let card = c.as_ref().filter(|c| c.hwnd == hwnd && (c.interactive || c.kind == TOAST))?;
                    let (i, zone) = card.hit(x_px / card.scale, y_px / card.scale)?;
                    let (actions, shut) = card.actions_at(i, zone)?;
                    Some((card.proxy.clone(), actions, shut))
                });
                if let Some((proxy, actions, shut)) = chosen {
                    if shut {
                        close();
                    }
                    for (a, v) in actions {
                        let _ = proxy.send_event(Event::ShortcutValue(a.into(), v));
                    }
                }
                LRESULT(0)
            }
            WM_KEYDOWN => {
                if VIRTUAL_KEY(wparam.0 as u16) == VK_ESCAPE {
                    close();
                }
                LRESULT(0)
            }
            WM_ACTIVATE => {
                if (wparam.0 & 0xffff) as u32 == WA_INACTIVE {
                    let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let mine = CARD.with(|c| c.try_borrow().ok().and_then(|c| c.as_ref().map(|c| c.hwnd == hwnd))).unwrap_or(false);
                if mine {
                    close();
                } else {
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/* ------------------------------------------------------------------ engine */

impl crate::Engine {
    fn card_root30(&self) -> HWND {
        use wry::WebViewExtWindows;
        unsafe { GetAncestor(self.chrome.hwnd(), GA_ROOT) }
    }

    fn card_screen30(&self, x: f64, y: f64) -> (i32, i32) {
        let s = self.window.scale_factor() * self.css23();
        let mut p = POINT { x: (x * s).round() as i32, y: (y * s).round() as i32 };
        unsafe {
            let _ = ClientToScreen(self.card_root30(), &mut p);
        }
        (p.x, p.y)
    }

    fn card_open30(&self, kind: &'static str, interactive: bool, blocks: Vec<Block>, at: (i32, i32), align_right: bool, width: f32) {
        open(Open {
            owner: self.card_root30(),
            proxy: self.proxy.clone(),
            kind,
            interactive,
            blocks,
            x: at.0,
            y: at.1,
            align_right,
            width,
            scale: (self.window.scale_factor() * self.css23()) as f32,
            dark: self.dark() || self.incognito,
            accent: crate::frame30::accent_of(&self.store.preferences.accent),
        });
    }

    /// Hover card for a tab of the native tab strip.
    pub(crate) fn tab_preview30(&mut self, value: &Value) {
        let id = value["id"].as_u64().unwrap_or(self.active);
        if !self.tabs.iter().any(|t| t.id == id) || crate::menu30::is_open() {
            return;
        }
        self.context_tab = id;
        self.capture_tab(id, false);
        self.tab_preview29();
        let at = self.card_screen30(value["x"].as_f64().unwrap_or(70.0), value["y"].as_f64().unwrap_or(44.0));
        PREVIEW_AT.with(|c| c.set(Some(at)));
        self.preview_refresh30();
    }

    fn preview_refresh30(&self) {
        let Some(at) = PREVIEW_AT.with(|c| c.get()) else { return };
        let Some(t) = self.tabs.iter().find(|t| t.id == self.context_tab) else {
            close();
            return;
        };
        let tab = json!({"id": t.id, "title": t.title, "url": t.url, "thumbnail": t.thumbnail, "frozen": t.frozen, "loading": t.loading, "sleeping": t.view.is_none() && !t.frozen});
        let blocks = preview_blocks(&self.store.preferences.ui_language, &tab, &self.usage29(t.id));
        self.card_open30("preview", false, blocks, at, false, 300.0);
    }

    pub(crate) fn tab_preview_hide30(&self) {
        if open_kind() == Some("preview") {
            close();
        }
        PREVIEW_AT.with(|c| c.set(None));
    }

    /// The achievement toast under the toolbar at the right edge.
    pub(crate) fn toast30(&self, toast: &Value) -> bool {
        if open_kind().is_some_and(|k| k != TOAST) {
            return false; // never cover a card the user opened
        }
        let lang = self.store.preferences.ui_language.clone();
        let (name, about) = crate::pages30::achievement(toast["id"].as_str().unwrap_or(""));
        let more = toast["more"].as_u64().unwrap_or(0);
        let mut heading = tr(&lang, "Nowe osiągnięcie");
        if more > 0 {
            heading = format!("{heading} (+{more})");
        }
        let blocks = vec![
            Block::Text { text: heading, muted: true, bold: false, wrap: false },
            Block::Text { text: format!("{}  {}", toast["emoji"].as_str().unwrap_or("🏆"), tr(&lang, name)), muted: false, bold: true, wrap: true },
            Block::Text { text: tr(&lang, about), muted: true, bold: false, wrap: true },
            Block::Button { label: tr(&lang, "Zobacz osiągnięcia"), primary: true, enabled: true, actions: vec![("achievements28-open", Value::Null)], close: true },
            Block::Button { label: tr(&lang, "Zamknij"), primary: false, enabled: true, actions: vec![("achievements28-seen", Value::Null)], close: true },
        ];
        let logical = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
        let width = logical.width / self.css23() - 12.0 - self.inspector_width15() / self.css23();
        let at = self.card_screen30(width, self.height() / self.css23() + 10.0);
        self.card_open30(TOAST, false, blocks, at, true, 320.0);
        true
    }

    /// The protection popup under the shield button.
    pub(crate) fn protection30(&mut self, value: &Value) {
        if open_kind() == Some("protection") {
            close();
            return;
        }
        if just_closed("protection") {
            return;
        }
        self.close_app();
        let (x, y) = match (value["x"].as_f64(), value["y"].as_f64()) {
            (Some(x), Some(y)) => self.card_screen30(x, y),
            _ => {
                let metrics = self.metrics16();
                let width = self.window.inner_size().width as f64 / (self.window.scale_factor() * self.css23());
                self.card_screen30(width - 8.0, metrics["tabs"].as_f64().unwrap_or(44.0) + metrics["toolbar"].as_f64().unwrap_or(48.0))
            }
        };
        PROTECTION_AT.with(|c| c.set(Some((x, y))));
        self.protection_refresh30();
    }

    fn protection_refresh30(&self) {
        let Some(at) = PROTECTION_AT.with(|c| c.get()) else { return };
        let url = self.active_tab().map(|t| t.url.clone()).unwrap_or_default();
        let p = self.protection.borrow().state(self.active, &url);
        let grade = self.grade28(self.active);
        let blocks = protection_blocks(&self.store.preferences.ui_language, &p, &grade);
        self.card_open30("protection", true, blocks, at, true, 340.0);
    }

    /// The extensions popup under the puzzle button.
    pub(crate) fn extensions_menu30(&mut self, value: &Value) {
        if open_kind() == Some("extensions") {
            close();
            return;
        }
        if just_closed("extensions") {
            return;
        }
        self.close_app();
        self.prepare_extensions();
        let (x, y) = match (value["x"].as_f64(), value["y"].as_f64()) {
            (Some(x), Some(y)) => self.card_screen30(x, y),
            _ => {
                let metrics = self.metrics16();
                let width = self.window.inner_size().width as f64 / (self.window.scale_factor() * self.css23());
                self.card_screen30(width - 8.0, metrics["tabs"].as_f64().unwrap_or(44.0) + metrics["toolbar"].as_f64().unwrap_or(48.0))
            }
        };
        EXTENSIONS_AT.with(|c| c.set(Some((x, y))));
        self.extensions_refresh30();
    }

    fn extensions_refresh30(&self) {
        let Some(at) = EXTENSIONS_AT.with(|c| c.get()) else { return };
        let blocks = extension_blocks(&self.store.preferences.ui_language, &self.extensions.state(), &self.store.preferences.pinned_extensions);
        self.card_open30("extensions", true, blocks, at, true, 340.0);
    }

    /// The QR popup under the address bar's QR button. Returns false when
    /// there is no web page to show a code for.
    pub(crate) fn qr30(&mut self, value: &Value) -> bool {
        if open_kind() == Some("qr") {
            close();
            return true;
        }
        if just_closed("qr") {
            return true;
        }
        let url = self.active_tab().map(|t| t.url.clone()).filter(|u| crate::web_url(u));
        let Some((url, matrix)) = url.as_deref().and_then(|u| crate::features18::qr_matrix(u).map(|m| (u.to_string(), m))) else { return false };
        if self.extra.streamer {
            return false;
        }
        self.close_app();
        self.x18.qr = json!({"url": url, "matrix": matrix, "title": self.active_tab().map(|t| t.title.clone())});
        let at = self.card_anchor30(value);
        QR_AT.with(|c| c.set(Some(at)));
        self.qr_refresh30();
        true
    }

    fn qr_refresh30(&self) {
        let Some(at) = QR_AT.with(|c| c.get()) else { return };
        self.card_open30("qr", true, qr_blocks(&self.store.preferences.ui_language, &self.x18.qr), at, true, 300.0);
    }

    /// The site information popup under the lock. Returns false when there
    /// is no web page.
    pub(crate) fn site_info30(&mut self, value: &Value) -> bool {
        if open_kind() == Some("site") {
            close();
            return true;
        }
        if just_closed("site") {
            return true;
        }
        self.site_info();
        if self.x18.site.is_null() {
            return false;
        }
        self.close_app();
        let at = self.card_anchor30(value);
        SITE_AT.with(|c| c.set(Some(at)));
        self.site_refresh30();
        true
    }

    fn site_refresh30(&self) {
        let Some(at) = SITE_AT.with(|c| c.get()) else { return };
        let url = self.active_tab().map(|t| t.url.clone()).unwrap_or_default();
        let hidden = self.state19()["hiddenCount"].as_u64().unwrap_or(0) as usize;
        let blocks = site_blocks(&self.store.preferences.ui_language, &self.x18.site, hidden, crate::features29::verified(&url));
        self.card_open30("site", true, blocks, at, false, 340.0);
    }

    /// Screen point for a card from the frame's anchor {x, y}, or under the toolbar's right end.
    fn card_anchor30(&self, value: &Value) -> (i32, i32) {
        match (value["x"].as_f64(), value["y"].as_f64()) {
            (Some(x), Some(y)) => self.card_screen30(x, y),
            _ => {
                let metrics = self.metrics16();
                let width = self.window.inner_size().width as f64 / (self.window.scale_factor() * self.css23());
                self.card_screen30(width - 8.0, metrics["tabs"].as_f64().unwrap_or(44.0) + metrics["toolbar"].as_f64().unwrap_or(48.0))
            }
        }
    }

    /// Keeps an open card in step with the browser (called on every state change).
    pub(crate) fn cards_sync30(&self) {
        match open_kind() {
            Some("qr") => self.qr_refresh30(),
            Some("site") => self.site_refresh30(),
            Some("preview") => self.preview_refresh30(),
            Some("protection") => self.protection_refresh30(),
            Some("extensions") => self.extensions_refresh30(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protection_card_follows_the_page() {
        let p = json!({"host": "news.test", "ads": 3, "trackers": 2, "paused": false, "hosts": ["ads.test", "track.test"], "adsEnabled": true, "trackersEnabled": false});
        let grade = json!({"letter": "C", "score": 62, "paused": false, "reasons": [{"key": "trackers", "n": 2, "minus": 10}, {"key": "fingerprint", "n": 1, "minus": 8, "kinds": ["canvas"]}]});
        let b = protection_blocks("pl", &p, &grade);
        assert!(matches!(&b[0], Block::Heading { sub, .. } if sub == "news.test"));
        assert!(b.iter().any(|x| matches!(x, Block::Big { text, color: Some(_), .. } if text == "C")));
        assert!(b.iter().any(|x| matches!(x, Block::Big { text, color: None, .. } if text == "5")));
        assert!(b.iter().any(|x| matches!(x, Block::List(l) if l[1].0 == "Próby rozpoznania urządzenia: 1 (obraz)" && l[0].1 == "−10")));
        let switches: Vec<_> = b.iter().filter_map(|x| if let Block::Switch { on, actions, .. } = x { Some((*on, actions[0].1.clone())) } else { None }).collect();
        assert_eq!(switches, vec![(true, json!({"blockAds": false})), (false, json!({"blockTrackers": true}))]);
        assert!(b.iter().any(|x| matches!(x, Block::Button { label, enabled: true, .. } if label == "Wstrzymaj na tej witrynie")));
        assert!(b.iter().any(|x| matches!(x, Block::List(l) if l.len() == 2 && l[0].0 == "ads.test")));
        // paused, no grade, no host
        let p = json!({"host": null, "ads": 0, "trackers": 0, "paused": true});
        let b = protection_blocks("en", &p, &Value::Null);
        assert!(matches!(&b[0], Block::Heading { sub, .. } if sub == "New tab"));
        assert!(!b.iter().any(|x| matches!(x, Block::Meter { .. })));
        assert!(b.iter().any(|x| matches!(x, Block::Button { enabled: false, .. })));
    }

    #[test]
    fn extensions_card_lists_and_controls() {
        let empty = extension_blocks("pl", &json!({"items": []}), &[]);
        assert!(empty.iter().any(|x| matches!(x, Block::Button { label, actions, close: true, .. } if label == "Dodaj rozszerzenie" && actions[0].1 == "orbit://extensions")));
        let state = json!({"busy": false, "error": null, "items": [
            {"id": "aaa", "name": "Notatnik", "enabled": true, "popup": "popup.html", "icon": "data:image/png;base64,AAAA"},
            {"id": "bbb", "name": "Opcje", "enabled": true, "options": "options.html"},
            {"id": "ccc", "name": "Uśpiony", "enabled": false}
        ]});
        let b = extension_blocks("pl", &state, &["bbb".to_string()]);
        let rows: Vec<_> = b.iter().filter_map(|x| if let Block::Extension { id, caption, pinned, open, icon, .. } = x { Some((id.clone(), caption.clone(), *pinned, open[0].0, icon.is_some())) } else { None }).collect();
        assert_eq!(rows, vec![
            ("aaa".into(), "Otwórz panel dodatku".into(), false, "extension-open", true),
            ("bbb".into(), "Otwórz opcje".into(), true, "extension-options", false),
            ("ccc".into(), "Wyłączone".into(), false, "navigate", false),
        ]);
        assert!(b.iter().any(|x| matches!(x, Block::Button { label, .. } if label == "Zarządzaj rozszerzeniami")));
        let en = extension_blocks("en", &state, &[]);
        assert!(matches!(&en[0], Block::Heading { title, .. } if title == "Extensions"));
    }

    #[test]
    fn site_and_qr_cards() {
        let site = json!({"host": "kot.test", "secure": false, "loading": false, "permissions": {"camera": "deny", "geolocation": "allow"}});
        let b = site_blocks("pl", &site, 2, false);
        assert!(matches!(&b[0], Block::Heading { icon: "globe", title, .. } if title == "kot.test"));
        assert!(b.iter().any(|x| matches!(x, Block::Text { text, .. } if text.starts_with("Połączenie nie jest szyfrowane"))));
        let choices: Vec<_> = b.iter().filter_map(|x| if let Block::Choice { label, selected, .. } = x { Some((label.clone(), *selected)) } else { None }).collect();
        assert_eq!(choices.len(), 7);
        assert_eq!(choices[0], ("Kamera".to_string(), 2));
        assert_eq!(choices[1], ("Mikrofon".to_string(), 0));
        assert_eq!(choices[2], ("Lokalizacja".to_string(), 1));
        let Some(Block::Choice { actions, options, .. }) = b.iter().find(|x| matches!(x, Block::Choice { .. })) else { panic!() };
        assert_eq!(options, &vec!["Pytaj".to_string(), "Zezwalaj".into(), "Blokuj".into()]);
        assert_eq!(actions[1][0], ("site-permission", json!({"name": "camera", "state": "allow"})));
        assert!(b.iter().any(|x| matches!(x, Block::Text { text, .. } if text == "Ukryte elementy: 2")));
        assert!(b.iter().any(|x| matches!(x, Block::Button { label, .. } if label == "Przywróć")));
        let locked = site_blocks("en", &json!({"host": "a.test", "secure": true, "unsupported": true}), 0, true);
        assert!(matches!(&locked[0], Block::Heading { icon: "verified", title, .. } if title == "repo.orbit"));
        assert!(locked.iter().all(|x| !matches!(x, Block::Choice { enabled: true, .. })));
        assert!(!locked.iter().any(|x| matches!(x, Block::Button { actions, .. } if actions[0].0 == "hidden-clear")));
        let q = qr_blocks("pl", &json!({"url": "https://kot.test/a", "matrix": ["101", "010", "101"], "title": "Koty"}));
        assert!(matches!(&q[1], Block::Qr(rows) if rows.len() == 3));
        assert!(q.iter().any(|x| matches!(x, Block::Text { text, .. } if text == "kot.test/a")));
    }

    #[test]
    fn preview_card_shows_the_tab() {
        let tab = json!({"id": 7, "title": "Komety", "url": "https://komety.test/", "thumbnail": true});
        let b = preview_blocks("pl", &tab, &json!({"ramMiB": 1536.0, "cpu": 12.5}));
        assert!(matches!(&b[0], Block::Text { text, bold: true, .. } if text == "Komety"));
        assert!(b.iter().any(|x| matches!(x, Block::Image { key: Some(k), .. } if k == "tab-7")));
        assert!(b.iter().any(|x| matches!(x, Block::Stats(s) if s[0].1 == "1,5 GB" && s[0].2 && s[1].1 == "12,5%" && !s[1].2)));
        let frozen = json!({"id": 8, "title": "Zimno", "url": "https://zimno.test/", "frozen": true});
        let b = preview_blocks("en", &frozen, &json!({"asleep": true}));
        assert!(b.iter().any(|x| matches!(x, Block::Image { key: Some(k), .. } if k == "frozen-8")));
        assert!(!b.iter().any(|x| matches!(x, Block::Stats(_))));
        let fresh = preview_blocks("pl", &json!({"id": 9, "title": "", "url": "orbit://newtab"}), &Value::Null);
        assert!(fresh.iter().any(|x| matches!(x, Block::Image { key: None, placeholder } if placeholder == "Podgląd pojawi się po otwarciu strony")));
    }
}
