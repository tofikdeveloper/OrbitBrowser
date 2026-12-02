//! Orbit 0.29 — the native frame. The tab strip, the toolbar and the address
//! bar are drawn by Rust with Direct2D and DirectWrite in a child window that
//! sits above the page area, instead of being a web page in the shell WebView.
//!
//! The window lives on the UI thread. Clicks become ordinary Orbit actions
//! (`Event::ShortcutValue`), so the engine handles them exactly like the old
//! web toolbar did. Nothing here keeps a borrow of the frame while Windows can
//! call back into it (dragging the window, setting the edit text…).

use crate::Event;
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    time::Instant,
};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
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
use windows_numerics::{Matrix3x2, Vector2};
use wry::WebViewExtWindows;
use winit::event_loop::EventLoopProxy;

/* ------------------------------------------------------------------ state */

#[derive(Clone, Default, PartialEq, Debug)]
pub struct TabItem {
    pub id: u64,
    pub title: String,
    pub icon: Option<String>,
    pub internal: bool,
    pub loading: bool,
    pub pinned: bool,
    pub muted: bool,
    pub asleep: bool,
    pub group: Option<u64>,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct GroupItem {
    pub id: u64,
    pub name: String,
    pub color: (u8, u8, u8),
    pub collapsed: bool,
}

/// Tab group colors, as in the web tab strip.
pub(crate) fn group_color(name: &str) -> (u8, u8, u8) {
    match name {
        "violet" => (0xa3, 0x91, 0xda),
        "rose" => (0xd9, 0x87, 0xa3),
        "amber" => (0xd7, 0xac, 0x62),
        "green" => (0x73, 0xad, 0x8c),
        "cyan" => (0x63, 0xae, 0xbc),
        _ => (0x71, 0x99, 0xdc),
    }
}

/// One slot of the tab strip, in drawing order.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Slot {
    Tab(usize),
    Chip(usize),
    More(usize, usize),
}

/// The tab strip in the web strip's order: ungrouped tabs, then each group
/// as a chip followed by its tabs (a collapsed group shows only the active
/// tab and a "+N" button).
fn strip(tabs: &[TabItem], groups: &[GroupItem], active: u64) -> Vec<Slot> {
    let known = |g: Option<u64>| g.is_some_and(|g| groups.iter().any(|x| x.id == g));
    let mut out: Vec<Slot> = tabs.iter().enumerate().filter(|(_, t)| !known(t.group)).map(|(i, _)| Slot::Tab(i)).collect();
    for (gi, g) in groups.iter().enumerate() {
        let members: Vec<usize> = tabs.iter().enumerate().filter(|(_, t)| t.group == Some(g.id)).map(|(i, _)| i).collect();
        out.push(Slot::Chip(gi));
        let mut hidden = 0;
        for i in members {
            if g.collapsed && tabs[i].id != active {
                hidden += 1;
            } else {
                out.push(Slot::Tab(i));
            }
        }
        if g.collapsed && hidden > 0 {
            out.push(Slot::More(gi, hidden));
        }
    }
    out
}

fn chip_w(name: &str) -> f32 {
    (name.chars().count() as f32 * 7.2 + 36.0).clamp(44.0, 150.0)
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct FrameState {
    pub tabs: Vec<TabItem>,
    pub active: u64,
    pub url: String,
    pub shown: String,
    pub status: &'static str,
    pub can_back: bool,
    pub can_forward: bool,
    pub loading: bool,
    pub bookmarked: bool,
    pub can_bookmark: bool,
    pub dark: bool,
    pub accent: (u8, u8, u8),
    pub maximized: bool,
    pub protection: bool,
    pub page_dark: bool,
    pub downloading: bool,
    pub reading: Option<String>,
    pub omnibox_open: bool,
    pub omnibox_selected: i64,
    pub incognito: bool,
    pub groups: Vec<GroupItem>,
    /// Extensions pinned next to the address bar: (id, name, icon data URL).
    pub pinned_ext: Vec<(String, String, Option<String>)>,
    /// The active tab is an extension page in the Chrome Web Store.
    pub store: bool,
    /// Avatar of the current profile (no profile button in private windows).
    pub profile: Option<&'static str>,
    pub lang: String,
    pub tabs_h: f32,
    pub tool_h: f32,
    /// CSS pixels of the shell to the left of the frame (the sidebar).
    pub left: f32,
    /// Physical pixels per CSS pixel.
    pub scale: f32,
}

pub(crate) fn accent_of(name: &str) -> (u8, u8, u8) {
    match name {
        "violet" => (0x91, 0x6b, 0xce),
        "teal" => (0x3c, 0x9b, 0x93),
        "rose" => (0xc7, 0x77, 0x95),
        "amber" => (0xc9, 0x8a, 0x2b),
        _ => (0x5f, 0x7b, 0xd7),
    }
}

/// Builds the frame's state from the same JSON the web shell receives, so
/// both always agree on what is shown.
/// Pinned extensions that are installed and switched on, in pin order.
pub(crate) fn pinned_extensions(s: &Value) -> Vec<(String, String, Option<String>)> {
    if s["incognito"].as_bool().unwrap_or(false) {
        return Vec::new();
    }
    let items = s["extensions"]["items"].as_array();
    s["preferences"]["pinnedExtensions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| items?.iter().find(|e| e["id"] == *id && e["enabled"] == true))
        .take(8)
        .map(|e| {
            (
                e["id"].as_str().unwrap_or("").to_string(),
                e["name"].as_str().unwrap_or("").to_string(),
                e["icon"].as_str().filter(|i| i.starts_with("data:image/")).map(str::to_string),
            )
        })
        .collect()
}

/// An extension's page in the Chrome Web Store (the web toolbar's "Add to Orbit").
pub(crate) fn store_page(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://chromewebstore.google.com/").or_else(|| url.strip_prefix("https://chrome.google.com/")) else { return false };
    let path = rest.split(['?', '#']).next().unwrap_or("");
    path.split('/').any(|part| part.len() == 32 && part.bytes().all(|b| (b'a'..=b'p').contains(&b)))
}

/// The current profile's avatar as an icon name.
pub(crate) fn profile_avatar(s: &Value) -> Option<&'static str> {
    if s["incognito"].as_bool().unwrap_or(false) || s["profiles"].is_null() {
        return None;
    }
    let p = &s["profiles"];
    let avatar = p["items"].as_array()?.iter().find(|i| i["id"] == p["currentId"]).and_then(|i| i["avatar"].as_str()).unwrap_or("orbit");
    Some(avatar_icon(avatar))
}

pub(crate) fn avatar_icon(avatar: &str) -> &'static str {
    match avatar {
        "moon" => "moon",
        "star" => "star",
        "compass" => "compass",
        "leaf" => "leaf",
        "code" => "code",
        _ => "orbit",
    }
}

pub fn state_from(s: &Value, scale: f32, left: f32) -> FrameState {
    let active = s["activeId"].as_u64().unwrap_or(0);
    let icons = &s["favicons"];
    let tabs: Vec<TabItem> = s["tabs"]
        .as_array()
        .map(|tabs| {
            tabs.iter()
                .map(|t| {
                    let url = t["url"].as_str().unwrap_or("");
                    let site = crate::favicons::origin(url);
                    let icon = t["favicon"]
                        .as_str()
                        .or_else(|| site.as_deref().and_then(|o| icons[o].as_str()))
                        .map(str::to_string);
                    TabItem {
                        id: t["id"].as_u64().unwrap_or(0),
                        title: t["title"].as_str().unwrap_or("").to_string(),
                        icon,
                        internal: url.starts_with("orbit:"),
                        loading: t["loading"].as_bool().unwrap_or(false),
                        pinned: t["pinned"].as_bool().unwrap_or(false),
                        muted: t["muted"].as_bool().unwrap_or(false),
                        asleep: t["sleeping"].as_bool().unwrap_or(false) || t["discarded"].as_bool().unwrap_or(false),
                        group: t["group"].as_u64(),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let tab = s["tabs"].as_array().and_then(|a| a.iter().find(|t| t["id"].as_u64() == Some(active)));
    let url = tab.and_then(|t| t["url"].as_str()).unwrap_or("").to_string();
    let verified = s["x29"]["verified"].as_bool().unwrap_or(false);
    let shown = if url.trim_end_matches('/') == "orbit://newtab" {
        String::new()
    } else {
        s["x29"]["shown"].as_str().map(str::to_string).unwrap_or_else(|| url.clone())
    };
    let status = if verified {
        "verified"
    } else if url.starts_with("orbit:") {
        "orbit"
    } else if url.is_empty() {
        "search"
    } else if url.starts_with("https:") {
        "lock"
    } else {
        "globe"
    };
    let reading = (|| {
        let r = &s["x29"]["reading"];
        if !s["x29"]["readingTime"].as_bool().unwrap_or(false) || r.is_null() {
            return None;
        }
        let progress = r["progress"].as_f64().unwrap_or(0.0);
        let minutes = r["minutes"].as_u64()?;
        let left = r["left"].as_f64().unwrap_or(0.0) as u64;
        Some(format!("{} min", if progress > 0.04 && left > 0 { left.max(1) } else { minutes }))
    })();
    let metrics = &s["experience"]["metrics"];
    let route = s["appPanel"]["route"].as_str().unwrap_or("");
    FrameState {
        tabs,
        active,
        loading: tab.and_then(|t| t["loading"].as_bool()).unwrap_or(false),
        can_bookmark: url.starts_with("http:") || url.starts_with("https:"),
        url,
        shown,
        status,
        can_back: s["canGoBack"].as_bool().unwrap_or(false),
        can_forward: s["canGoForward"].as_bool().unwrap_or(false),
        bookmarked: s["bookmarked"].as_bool().unwrap_or(false),
        dark: s["dark"].as_bool().unwrap_or(true),
        accent: accent_of(s["preferences"]["accent"].as_str().unwrap_or("blue")),
        maximized: s["maximized"].as_bool().unwrap_or(false),
        protection: s["protection"]["active"].as_bool().unwrap_or(false),
        page_dark: s["x18"]["pageDark"].as_bool().unwrap_or(false),
        downloading: s["downloading"].as_bool().unwrap_or(false),
        reading,
        omnibox_open: route == "omnibox" || s["omni30"].as_bool().unwrap_or(false),
        omnibox_selected: s["x18"]["omnibox"]["selected"].as_i64().unwrap_or(-1),
        incognito: s["incognito"].as_bool().unwrap_or(false),
        profile: profile_avatar(s),
        pinned_ext: pinned_extensions(s),
        store: store_page(tab.and_then(|t| t["url"].as_str()).unwrap_or("")),
        groups: s["tools"]["groups"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|g| {
                Some(GroupItem {
                    id: g["id"].as_u64()?,
                    name: g["name"].as_str().unwrap_or("").to_string(),
                    color: group_color(g["color"].as_str().unwrap_or("blue")),
                    collapsed: g["collapsed"].as_bool().unwrap_or(false),
                })
            })
            .collect(),
        lang: s["preferences"]["uiLanguage"].as_str().unwrap_or("en").to_string(),
        tabs_h: metrics["tabs"].as_f64().unwrap_or(44.0) as f32,
        tool_h: metrics["toolbar"].as_f64().unwrap_or(48.0) as f32,
        left,
        scale,
    }
}

/* ------------------------------------------------------------------ icons */

/// Orbit's own icons (24×24 SVG paths), drawn as Direct2D geometry.
pub(crate) fn icon_source(name: &str) -> &'static str {
    match name {
        "back" => "M14 6 8 12 14 18",
        "forward" => "M10 6 16 12 10 18",
        "reload" => "M20 11a8 8 0 1 0-2.3 6.6M20 4v7h-7",
        "close" => "M6 6 18 18M18 6 6 18",
        "plus" => "M12 5v14M5 12h14",
        "lock" => "M8 10h8a3 3 0 0 1 3 3v5a3 3 0 0 1-3 3H8a3 3 0 0 1-3-3v-5a3 3 0 0 1 3-3ZM8 10V7a4 4 0 0 1 8 0v3M12 14v3",
        "globe" => "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18ZM12 3a4 9 0 1 0 0 18a4 9 0 1 0 0-18ZM3 12h18",
        "star" => "m12 3 2.8 5.7 6.2.9-4.5 4.4 1.1 6.2-5.6-3-5.6 3 1.1-6.2L3 9.6l6.2-.9Z",
        "menu" => "M5 6h14M5 12h14M5 18h14",
        "puzzle" => "M8 3H3v5a3 3 0 1 1 0 6v7h7a3 3 0 1 1 6 0h5v-7a3 3 0 1 0 0-6V3h-7a3 3 0 1 1-6 0Z",
        "download" => "M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5",
        "shield" => "m12 3 8 3v6c0 5-8 9-8 9s-8-4-8-9V6ZM8 12l3 3 5-6",
        "min" => "M6 12h12",
        "max" => "M7 6h10a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1Z",
        "restore" => "M8 8h9a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H8a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1ZM10 5h9a1 1 0 0 1 1 1v9",
        "verified" => "m12 2.6 2.3 1.7 2.9-.1.9 2.7 2.4 1.7-.9 2.7.9 2.7-2.4 1.7-.9 2.7-2.9-.1L12 21.4l-2.3-1.7-2.9.1-.9-2.7-2.4-1.7.9-2.7-.9-2.7 2.4-1.7.9-2.7 2.9.1ZM8.5 12.2l2.4 2.3 4.6-4.8",
        "search" => "M10.8 4a6.8 6.8 0 1 0 0 13.6a6.8 6.8 0 1 0 0-13.6ZM16 16l5 5",
        "tabs" => "M5 7h10a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2ZM7 3h12a2 2 0 0 1 2 2v12",
        "qr" => "M5 4h4a1 1 0 0 1 1 1v4a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1ZM15 4h4a1 1 0 0 1 1 1v4a1 1 0 0 1-1 1h-4a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1ZM5 14h4a1 1 0 0 1 1 1v4a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1v-4a1 1 0 0 1 1-1ZM14 14h2v2h-2zM18 18h2v2h-2zM14 20h2M20 14v2",
        "contrast" => "M12 3.5a8.5 8.5 0 1 0 0 17a8.5 8.5 0 1 0 0-17ZM12 3.5v17",
        "settings" => "M4 7h3M12 7h8M4 17h9M19 17h1M9 4a3 3 0 1 0 0 6a3 3 0 1 0 0-6ZM16 14a3 3 0 1 0 0 6a3 3 0 1 0 0-6Z",
        "book" => "M4 5.5C6.5 4.5 9.5 4.6 12 6c2.5-1.4 5.5-1.5 8-.5v13c-2.5-1-5.5-.9-8 .5-2.5-1.4-5.5-1.5-8-.5ZM12 6v13",
        "volume-off" => "M4 9h4l5-4v14l-5-4H4ZM17 9l4 6M21 9l-4 6",
        "home" => "M4 11 12 4l8 7M6 9.5V20h12V9.5M10 20v-5h4v5",
        "moon" => "M20 15A9 9 0 0 1 9 4a9 9 0 1 0 11 11Z",
        "code" => "m8 6-6 6 6 6m8-12 6 6-6 6m-3-15-2 18",
        "compass" => "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18ZM15.8 8.2l-1.9 5.7-5.7 1.9 1.9-5.7Z",
        "leaf" => "M11 20A7 7 0 0 1 9.8 6.1C15.5 5 17 4.5 19 2c1 2 2 4.2 2 8 0 5.5-4.8 10-10 10ZM2 21c0-3 1.9-5.4 5.1-6",
        "orbit" => "M12 6.5a5.5 5.5 0 1 0 0 11a5.5 5.5 0 1 0 0-11ZM3.5 15.5c-1.2-2 3-5.4 8.6-7.6 5.6-2.2 10.3-2.6 10.9-.6",
        "eye" => "M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12ZM12 9a3 3 0 1 0 0 6a3 3 0 1 0 0-6Z",
        _ => "",
    }
}

/// A small SVG path parser (M L H V C S Q T A Z, absolute and relative).
pub(crate) fn build_path(factory: &ID2D1Factory, d: &str) -> Option<ID2D1PathGeometry> {
    unsafe {
        let geo = factory.CreatePathGeometry().ok()?;
        let sink = geo.Open().ok()?;
        let mut nums = Tokens::new(d);
        let (mut x, mut y) = (0f32, 0f32);
        let (mut sx, mut sy) = (0f32, 0f32);
        let mut open = false;
        let mut last = 'M';
        let mut ctrl: Option<(f32, f32)> = None;
        let v = |x: f32, y: f32| Vector2 { X: x, Y: y };
        while let Some(tok) = nums.next_command(last) {
            let rel = tok.is_ascii_lowercase();
            let c = tok.to_ascii_uppercase();
            let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
            match c {
                'M' => {
                    let (Some(nx), Some(ny)) = (nums.num(), nums.num()) else { break };
                    if open {
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    x = ox + nx;
                    y = oy + ny;
                    sx = x;
                    sy = y;
                    sink.BeginFigure(v(x, y), D2D1_FIGURE_BEGIN_FILLED);
                    open = true;
                    // following pairs are line-tos
                    last = if rel { 'l' } else { 'L' };
                    ctrl = None;
                    continue;
                }
                'L' => {
                    let (Some(nx), Some(ny)) = (nums.num(), nums.num()) else { break };
                    x = ox + nx;
                    y = oy + ny;
                    sink.AddLine(v(x, y));
                    ctrl = None;
                }
                'H' => {
                    let Some(nx) = nums.num() else { break };
                    x = if rel { x + nx } else { nx };
                    sink.AddLine(v(x, y));
                    ctrl = None;
                }
                'V' => {
                    let Some(ny) = nums.num() else { break };
                    y = if rel { y + ny } else { ny };
                    sink.AddLine(v(x, y));
                    ctrl = None;
                }
                'C' | 'S' => {
                    let (x1, y1) = if c == 'C' {
                        let (Some(a), Some(b)) = (nums.num(), nums.num()) else { break };
                        (ox + a, oy + b)
                    } else {
                        ctrl.map(|(cx, cy)| (2.0 * x - cx, 2.0 * y - cy)).unwrap_or((x, y))
                    };
                    let (Some(a), Some(b), Some(e), Some(f)) = (nums.num(), nums.num(), nums.num(), nums.num()) else { break };
                    let (x2, y2, x3, y3) = (ox + a, oy + b, ox + e, oy + f);
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(x1, y1), point2: v(x2, y2), point3: v(x3, y3) });
                    ctrl = Some((x2, y2));
                    x = x3;
                    y = y3;
                }
                'Q' | 'T' => {
                    let (x1, y1) = if c == 'Q' {
                        let (Some(a), Some(b)) = (nums.num(), nums.num()) else { break };
                        (ox + a, oy + b)
                    } else {
                        ctrl.map(|(cx, cy)| (2.0 * x - cx, 2.0 * y - cy)).unwrap_or((x, y))
                    };
                    let (Some(e), Some(f)) = (nums.num(), nums.num()) else { break };
                    sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: v(x1, y1), point2: v(ox + e, oy + f) });
                    ctrl = Some((x1, y1));
                    x = ox + e;
                    y = oy + f;
                }
                'A' => {
                    let (Some(rx), Some(ry), Some(rot), Some(large), Some(sweep), Some(nx), Some(ny)) =
                        (nums.num(), nums.num(), nums.num(), nums.flag(), nums.flag(), nums.num(), nums.num())
                    else {
                        break;
                    };
                    x = ox + nx;
                    y = oy + ny;
                    sink.AddArc(&D2D1_ARC_SEGMENT {
                        point: v(x, y),
                        size: D2D_SIZE_F { width: rx.abs(), height: ry.abs() },
                        rotationAngle: rot,
                        sweepDirection: if sweep { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
                        arcSize: if large { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                    });
                    ctrl = None;
                }
                'Z' => {
                    if open {
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        open = false;
                    }
                    x = sx;
                    y = sy;
                    ctrl = None;
                    last = 'M';
                    continue;
                }
                _ => break,
            }
            last = tok;
        }
        if open {
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
        }
        sink.Close().ok()?;
        Some(geo)
    }
}

struct Tokens<'a> {
    s: &'a [u8],
    i: usize,
}
impl<'a> Tokens<'a> {
    fn new(s: &'a str) -> Self {
        Self { s: s.as_bytes(), i: 0 }
    }
    fn skip(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b',' | b'\n' | b'\t') {
            self.i += 1;
        }
    }
    /// The next command letter, or the previous one again when numbers follow.
    fn next_command(&mut self, last: char) -> Option<char> {
        self.skip();
        let c = *self.s.get(self.i)? as char;
        if c.is_ascii_alphabetic() {
            self.i += 1;
            Some(c)
        } else {
            Some(last)
        }
    }
    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let c = *self.s.get(self.i)?;
        self.i += 1;
        Some(c == b'1')
    }
    fn num(&mut self) -> Option<f32> {
        self.skip();
        let start = self.i;
        let mut seen_dot = false;
        let mut seen_e = false;
        while self.i < self.s.len() {
            let c = self.s[self.i];
            let first = self.i == start;
            if c.is_ascii_digit() {
            } else if (c == b'-' || c == b'+') && (first || matches!(self.s[self.i - 1], b'e' | b'E')) {
            } else if c == b'.' && !seen_dot && !seen_e {
                seen_dot = true;
            } else if (c == b'e' || c == b'E') && !seen_e && !first {
                seen_e = true;
            } else {
                break;
            }
            self.i += 1;
        }
        std::str::from_utf8(&self.s[start..self.i]).ok()?.parse().ok()
    }
}

/* ------------------------------------------------------------------ frame */

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    Tab(u64),
    Close(u64),
    NewTab,
    TabSearch,
    Min,
    Max,
    CloseWindow,
    Back,
    Forward,
    Reload,
    Status,
    Address,
    Reading,
    Qr,
    Star,
    PageDark,
    Protection,
    Extensions,
    Downloads,
    Settings,
    Menu,
    Profile,
    Home,
    Pinned(u8),
    StoreInstall,
    Group(u64),
    GroupMore(u64),
    Drag,
}

#[derive(Clone, Copy, Default)]
struct R {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
impl R {
    fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    fn has(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
    fn d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h }
    }
    fn round(&self, r: f32) -> D2D1_ROUNDED_RECT {
        D2D1_ROUNDED_RECT { rect: self.d2d(), radiusX: r, radiusY: r }
    }
}

struct Palette {
    title: D2D1_COLOR_F,
    bar: D2D1_COLOR_F,
    field: D2D1_COLOR_F,
    hover: D2D1_COLOR_F,
    text: D2D1_COLOR_F,
    muted: D2D1_COLOR_F,
    icon: D2D1_COLOR_F,
    line: D2D1_COLOR_F,
    accent: D2D1_COLOR_F,
}
pub(crate) fn rgb(r: u8, g: u8, b: u8) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: 1.0 }
}
fn alpha(mut c: D2D1_COLOR_F, a: f32) -> D2D1_COLOR_F {
    c.a = a;
    c
}
fn colorref(c: D2D1_COLOR_F) -> COLORREF {
    COLORREF((c.r * 255.0) as u32 | ((c.g * 255.0) as u32) << 8 | ((c.b * 255.0) as u32) << 16)
}
fn palette(s: &FrameState) -> Palette {
    let accent = rgb(s.accent.0, s.accent.1, s.accent.2);
    if s.dark || s.incognito {
        Palette {
            title: rgb(0x1b, 0x1d, 0x21),
            bar: rgb(0x24, 0x26, 0x2b),
            field: rgb(0x1b, 0x1d, 0x21),
            hover: rgb(0x31, 0x34, 0x3b),
            text: rgb(0xe6, 0xe9, 0xf0),
            muted: rgb(0x9a, 0xa1, 0xad),
            icon: rgb(0xc8, 0xcd, 0xd7),
            line: rgb(0x30, 0x33, 0x3a),
            accent,
        }
    } else {
        Palette {
            title: rgb(0xe8, 0xeb, 0xf1),
            bar: rgb(0xff, 0xff, 0xff),
            field: rgb(0xf0, 0xf2, 0xf6),
            hover: rgb(0xe1, 0xe5, 0xed),
            text: rgb(0x27, 0x2c, 0x38),
            muted: rgb(0x7c, 0x87, 0x9b),
            icon: rgb(0x4a, 0x52, 0x63),
            line: rgb(0xdd, 0xe1, 0xe8),
            accent,
        }
    }
}

struct Frame {
    hwnd: HWND,
    edit: HWND,
    proxy: EventLoopProxy<Event>,
    factory: ID2D1Factory,
    _dwrite: IDWriteFactory,
    rt: Option<ID2D1HwndRenderTarget>,
    stroke: Option<ID2D1StrokeStyle>,
    tab_font: Option<IDWriteTextFormat>,
    small_font: Option<IDWriteTextFormat>,
    field_font: Option<IDWriteTextFormat>,
    center_font: Option<IDWriteTextFormat>,
    icons: HashMap<&'static str, Option<ID2D1PathGeometry>>,
    bitmaps: HashMap<String, Option<ID2D1Bitmap>>,
    state: FrameState,
    hits: Vec<(R, Hit)>,
    tab_rects: Vec<(u64, R)>,
    address: R,
    hover: Option<Hit>,
    tracking: bool,
    preview_for: Option<u64>,
    preview_shown: bool,
    drag: Option<Drag>,
    last_tab: u64,
    last_url: String,
    edit_font: HFONT,
    edit_font_px: i32,
    spinner: bool,
    started: Instant,
}

struct Drag {
    id: u64,
    from_x: f32,
    x: f32,
    moving: bool,
}

thread_local! {
    static FRAME: RefCell<Option<Frame>> = const { RefCell::new(None) };
    /// State that arrived while the frame was busy; applied on the next paint.
    static PENDING: RefCell<Option<FrameState>> = const { RefCell::new(None) };
    /// The edit control's colours: read while Windows paints it, which can
    /// happen while the frame itself is borrowed.
    static EDIT_COLORS: Cell<(u32, u32, isize)> = const { Cell::new((0, 0, 0)) };
    /// True while Orbit itself changes the address text (no suggestions then).
    static SETTING_TEXT: Cell<bool> = const { Cell::new(false) };
    static FRAME_HOLE: Cell<Option<(i32, i32, i32, i32)>> = const { Cell::new(None) };
    static RAIL_HOLE: Cell<Option<(i32, i32, i32, i32)>> = const { Cell::new(None) };
    static SHELF_HOLE: Cell<Option<(i32, i32, i32, i32)>> = const { Cell::new(None) };
    static DRAWER_HOLE: Cell<Option<(i32, i32, i32, i32)>> = const { Cell::new(None) };
    #[allow(clippy::type_complexity)]
    static SHELL_REGION: Cell<Option<(i32, i32, [Option<(i32, i32, i32, i32)>; 5])>> = const { Cell::new(None) };
}

const CLASS: PCWSTR = w!("OrbitFrame30");
const TIMER_PREVIEW: usize = 30;
const TIMER_SPIN: usize = 31;
const TIMER_SUGGEST: usize = 32;

/// The frame's own words, in the interface language.
fn text(lang: &str, key: &str) -> &'static str {
    let (en, pl, es, ru, de) = match key {
        "tab" => ("New tab", "Nowa karta", "Nueva pestaña", "Новая вкладка", "Neuer Tab"),
        "group" => ("Tab group", "Grupa kart", "Grupo de pestañas", "Группа вкладок", "Tabgruppe"),
        "address" => (
            "Search or enter a website address",
            "Wyszukaj lub wpisz adres strony",
            "Busque o ingrese la dirección de un sitio web",
            "Найдите или введите адрес веб-сайта",
            "Website-Adresse suchen oder eingeben",
        ),
        _ => ("", "", "", "", ""),
    };
    match lang {
        "pl" => pl,
        "es" => es,
        "ru" => ru,
        "de" => de,
        _ => en,
    }
}

fn send(proxy: &EventLoopProxy<Event>, action: &str, value: Value) {
    let _ = proxy.send_event(Event::ShortcutValue(action.into(), value));
}

/// Things done after the frame borrow is released.
enum After {
    None,
    DragWindow(HWND),
    FocusEdit(bool),
}

pub fn active() -> bool {
    FRAME.with(|f| f.try_borrow().map(|f| f.is_some()).unwrap_or(true))
}

pub fn create(parent: HWND, proxy: EventLoopProxy<Event>) -> bool {
    if active() {
        return true;
    }
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return false };
        let class = WNDCLASSW {
            style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: module.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&class);
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS,
            w!("Orbit"),
            WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            10,
            10,
            Some(parent),
            None,
            Some(module.into()),
            None,
        ) else {
            return false;
        };
        let edit = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("EDIT"),
            w!(""),
            WS_CHILD | WINDOW_STYLE(ES_AUTOHSCROLL as u32 | ES_LEFT as u32),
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
        let _ = SetWindowSubclass(edit, Some(edit_proc), 1, 0);
        let Ok(factory) = D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) else {
            let _ = DestroyWindow(hwnd);
            return false;
        };
        let Ok(dwrite) = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) else {
            let _ = DestroyWindow(hwnd);
            return false;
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
        let font = |size: f32, weight: DWRITE_FONT_WEIGHT| -> Option<IDWriteTextFormat> {
            let f = dwrite
                .CreateTextFormat(w!("Segoe UI"), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!(""))
                .ok()?;
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            if let Ok(sign) = dwrite.CreateEllipsisTrimmingSign(&f) {
                let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
                let _ = f.SetTrimming(&trimming, &sign);
            }
            Some(f)
        };
        let frame = Frame {
            hwnd,
            edit,
            proxy,
            tab_font: font(12.5, DWRITE_FONT_WEIGHT_NORMAL),
            small_font: font(11.5, DWRITE_FONT_WEIGHT_SEMI_BOLD),
            field_font: font(14.0, DWRITE_FONT_WEIGHT_NORMAL),
            center_font: font(12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD).inspect(|f| {
                let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
            }),
            factory,
            _dwrite: dwrite,
            rt: None,
            stroke,
            icons: HashMap::new(),
            bitmaps: HashMap::new(),
            state: FrameState { scale: 1.0, tabs_h: 44.0, tool_h: 48.0, dark: true, ..Default::default() },
            hits: Vec::new(),
            tab_rects: Vec::new(),
            address: R::default(),
            hover: None,
            tracking: false,
            preview_for: None,
            preview_shown: false,
            drag: None,
            last_tab: 0,
            last_url: String::new(),
            edit_font: HFONT::default(),
            edit_font_px: 0,
            spinner: false,
            started: Instant::now(),
        };
        FRAME.with(|f| *f.borrow_mut() = Some(frame));
        true
    }
}

pub fn destroy() {
    FRAME_HOLE.with(|c| c.set(None));
    let taken = FRAME.with(|f| f.try_borrow_mut().ok().and_then(|mut f| f.take()));
    if let Some(frame) = taken {
        unsafe {
            if !frame.edit_font.is_invalid() {
                let _ = DeleteObject(frame.edit_font.into());
            }
            let _ = DestroyWindow(frame.hwnd);
        }
    }
}

/// Turns a favicon (an orbit.assets/memory address or a data: URL) into a
/// Direct2D bitmap of at most 64 pixels.
pub(crate) fn decode_bitmap(rt: &ID2D1HwndRenderTarget, uri: &str) -> Option<ID2D1Bitmap> {
    let bytes = if let Some(data) = uri.strip_prefix("data:") {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD.decode(data.split_once(";base64,")?.1).ok()?
    } else {
        let key = uri.split("/memory/").nth(1)?.split('?').next()?;
        crate::assets::image(key)?
    };
    let img = image::load_from_memory(&bytes).ok()?.into_rgba8();
    let img = if img.width() > 64 || img.height() > 64 { image::imageops::thumbnail(&img, 32, 32) } else { img };
    let (w, h) = img.dimensions();
    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
    for p in img.pixels() {
        let a = p[3] as u32;
        bgra.extend_from_slice(&[(p[2] as u32 * a / 255) as u8, (p[1] as u32 * a / 255) as u8, (p[0] as u32 * a / 255) as u8, p[3]]);
    }
    unsafe {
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
        .ok()
    }
}

/// Places the frame (physical pixels, relative to the main window) and keeps
/// it just above the shell, below every page and popup.
pub fn set_bounds(x: i32, y: i32, w: i32, h: i32, shell: HWND) {
    let hwnd = FRAME.with(|f| f.try_borrow().ok().and_then(|f| f.as_ref().map(|f| f.hwnd)));
    let Some(hwnd) = hwnd else { return };
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_BOTTOM), x, y, w.max(1), h.max(1), SWP_NOACTIVATE);
        let _ = SetWindowPos(shell, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
    }
    FRAME.with(|f| {
        if let Ok(mut f) = f.try_borrow_mut() {
            if let Some(f) = f.as_mut() {
                f.resize();
                f.place_edit();
            }
        }
    });
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

pub fn update(state: FrameState) {
    let applied = FRAME.with(|f| match f.try_borrow_mut() {
        Ok(mut f) => {
            if let Some(f) = f.as_mut() {
                f.apply(state.clone());
            }
            true
        }
        Err(_) => false,
    });
    if !applied {
        PENDING.with(|p| *p.borrow_mut() = Some(state));
    }
}

/// Moves the keyboard into the address bar and selects it (Ctrl+L, new tab…).
pub fn focus_address() {
    let edit = FRAME.with(|f| f.try_borrow().ok().and_then(|f| f.as_ref().map(|f| f.edit)));
    if let Some(edit) = edit {
        unsafe {
            let _ = ShowWindow(edit, SW_SHOW);
            let _ = SetFocus(Some(edit));
            SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
        FRAME.with(|f| {
            if let Ok(f) = f.try_borrow() {
                if let Some(f) = f.as_ref() {
                    unsafe {
                        let _ = InvalidateRect(Some(f.hwnd), None, false);
                    }
                }
            }
        });
    }
}

/// The suggestion list moved its selection: show that row in the field.
pub fn preview(text: &str) {
    let edit = FRAME.with(|f| f.try_borrow().ok().and_then(|f| f.as_ref().map(|f| f.edit)));
    if let Some(edit) = edit {
        unsafe {
            if GetFocus() == edit {
                set_text(edit, text);
                let n = text.encode_utf16().count() as isize;
                SendMessageW(edit, EM_SETSEL, Some(WPARAM(n as usize)), Some(LPARAM(n)));
            }
        }
    }
}

fn set_text(edit: HWND, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    SETTING_TEXT.with(|s| s.set(true));
    unsafe {
        let _ = SetWindowTextW(edit, PCWSTR(wide.as_ptr()));
    }
    SETTING_TEXT.with(|s| s.set(false));
}

fn get_text(edit: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(edit).max(0) as usize;
        let mut buf = vec![0u16; n + 1];
        let got = GetWindowTextW(edit, &mut buf).max(0) as usize;
        String::from_utf16_lossy(&buf[..got])
    }
}

impl Frame {
    fn resize(&mut self) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        let size = D2D_SIZE_U { width: (rc.right - rc.left).max(1) as u32, height: (rc.bottom - rc.top).max(1) as u32 };
        if let Some(rt) = &self.rt {
            unsafe {
                if rt.Resize(&size).is_err() {
                    self.rt = None;
                    self.bitmaps.clear();
                }
            }
        }
    }

    fn target(&mut self) -> Option<ID2D1HwndRenderTarget> {
        if self.rt.is_none() {
            let mut rc = RECT::default();
            unsafe {
                let _ = GetClientRect(self.hwnd, &mut rc);
                let props = D2D1_RENDER_TARGET_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                    ..Default::default()
                };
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

    fn apply(&mut self, state: FrameState) {
        if state == self.state {
            return;
        }
        let tab_changed = state.active != self.last_tab;
        let url_changed = state.url != self.last_url;
        let focused = unsafe { GetFocus() == self.edit };
        let scale_changed = (state.scale - self.state.scale).abs() > 0.001;
        let colors_changed = state.dark != self.state.dark || state.incognito != self.state.incognito;
        self.state = state;
        if tab_changed || (url_changed && !focused) {
            set_text(self.edit, &self.state.shown);
        } else if url_changed && focused && !self.state.omnibox_open {
            // a page navigated by itself while the field had focus
            set_text(self.edit, &self.state.shown);
        }
        self.last_tab = self.state.active;
        self.last_url = self.state.url.clone();
        if scale_changed || colors_changed || self.edit_font.is_invalid() {
            self.style_edit();
        }
        let spin = self.state.tabs.iter().any(|t| t.loading);
        if spin != self.spinner {
            self.spinner = spin;
            unsafe {
                if spin {
                    SetTimer(Some(self.hwnd), TIMER_SPIN, 33, None);
                } else {
                    let _ = KillTimer(Some(self.hwnd), TIMER_SPIN);
                }
            }
        }
        self.layout();
        self.place_edit();
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn style_edit(&mut self) {
        let p = palette(&self.state);
        let px = (14.0 * self.state.scale).round() as i32;
        unsafe {
            if px != self.edit_font_px || self.edit_font.is_invalid() {
                let font = CreateFontW(
                    -px,
                    0,
                    0,
                    0,
                    FW_NORMAL.0 as i32,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    OUT_DEFAULT_PRECIS,
                    CLIP_DEFAULT_PRECIS,
                    CLEARTYPE_QUALITY,
                    (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
                    w!("Segoe UI"),
                );
                SendMessageW(self.edit, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
                if !self.edit_font.is_invalid() {
                    let _ = DeleteObject(self.edit_font.into());
                }
                self.edit_font = font;
                self.edit_font_px = px;
            }
            let old = EDIT_COLORS.with(|c| c.get()).2;
            let brush = CreateSolidBrush(colorref(p.field));
            EDIT_COLORS.with(|c| c.set((colorref(p.text).0, colorref(p.field).0, brush.0 as isize)));
            if old != 0 {
                let _ = DeleteObject(HGDIOBJ(old as *mut _));
            }
            let _ = InvalidateRect(Some(self.edit), None, true);
        }
    }

    fn place_edit(&self) {
        let s = self.state.scale;
        let a = self.address;
        let left = a.x + 38.0;
        let right = a.x + a.w - self.field_buttons_width() - 6.0;
        let h = (self.edit_font_px as f32 * 1.45).ceil();
        let y = a.y * s + (a.h * s - h) / 2.0;
        unsafe {
            let _ = SetWindowPos(
                self.edit,
                None,
                (left * s).round() as i32,
                y.round() as i32,
                ((right - left) * s).max(10.0).round() as i32,
                h as i32,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            // The edit is only shown while typing or when it has text; an
            // empty, unfocused field shows Orbit's own placeholder instead.
            let focused = GetFocus() == self.edit;
            let show = focused || GetWindowTextLengthW(self.edit) > 0;
            let _ = ShowWindow(self.edit, if show { SW_SHOWNA } else { SW_HIDE });
        }
    }

    fn field_buttons_width(&self) -> f32 {
        let mut w = 64.0; // QR + star
        if self.state.reading.is_some() {
            w += 64.0;
        }
        w
    }

    /// Lays out every clickable part in CSS pixels.
    fn layout(&mut self) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        let s = self.state.scale.max(0.5);
        let width = (rc.right - rc.left) as f32 / s;
        let th = self.state.tabs_h;
        let bh = self.state.tool_h;
        self.hits.clear();
        self.tab_rects.clear();
        // window buttons
        let wb = 46.0;
        let controls = width - wb * 3.0;
        self.hits.push((R::new(controls, 0.0, wb, th), Hit::Min));
        self.hits.push((R::new(controls + wb, 0.0, wb, th), Hit::Max));
        self.hits.push((R::new(controls + 2.0 * wb, 0.0, wb, th), Hit::CloseWindow));
        // tabs
        let tab_h = (th - 12.0).max(24.0);
        let ty = (th - tab_h) / 2.0 + 1.0;
        let room = (controls - 8.0 - 92.0 - 8.0).max(60.0);
        let slots = strip(&self.state.tabs, &self.state.groups, self.state.active);
        let pinned_w = 40.0;
        let more_w = 34.0;
        let (mut pinned, mut normal, mut fixed) = (0.0, 0.0, 0.0);
        for slot in &slots {
            match *slot {
                Slot::Tab(i) if self.state.tabs[i].pinned => pinned += 1.0,
                Slot::Tab(_) => normal += 1.0,
                Slot::Chip(g) => fixed += chip_w(&self.state.groups[g].name) + 4.0,
                Slot::More(..) => fixed += more_w + 4.0,
            }
        }
        let tab_w = if normal > 0.0 { ((room - fixed - pinned * (pinned_w + 4.0)) / normal - 4.0).clamp(44.0, 214.0) } else { 214.0 };
        let mut x = 8.0;
        for slot in slots {
            let t = match slot {
                Slot::Tab(i) => &self.state.tabs[i],
                Slot::Chip(g) => {
                    let g = &self.state.groups[g];
                    let w = chip_w(&g.name);
                    self.hits.push((R::new(x, ty + 2.0, w, tab_h - 4.0), Hit::Group(g.id)));
                    x += w + 4.0;
                    if x > room {
                        break;
                    }
                    continue;
                }
                Slot::More(g, _) => {
                    self.hits.push((R::new(x, ty + 2.0, more_w, tab_h - 4.0), Hit::GroupMore(self.state.groups[g].id)));
                    x += more_w + 4.0;
                    if x > room {
                        break;
                    }
                    continue;
                }
            };
            let w = if t.pinned { pinned_w } else { tab_w };
            let r = R::new(x, ty, w, tab_h);
            self.tab_rects.push((t.id, r));
            if !t.pinned && (t.id == self.state.active || w >= 96.0) {
                self.hits.push((R::new(x + w - 28.0, ty + (tab_h - 22.0) / 2.0, 22.0, 22.0), Hit::Close(t.id)));
            }
            self.hits.push((r, Hit::Tab(t.id)));
            x += w + 4.0;
            if x > room {
                break;
            }
        }
        self.hits.push((R::new(x + 2.0, ty, tab_h, tab_h), Hit::NewTab));
        self.hits.push((R::new(x + 6.0 + tab_h, ty, tab_h, tab_h), Hit::TabSearch));
        self.hits.push((R::new(0.0, 0.0, controls, th), Hit::Drag));
        // toolbar
        let by = th + (bh - 32.0) / 2.0;
        let mut bx = 10.0;
        for hit in [Hit::Back, Hit::Forward, Hit::Reload, Hit::Home] {
            self.hits.push((R::new(bx, by, 32.0, 32.0), hit));
            bx += 32.0;
        }
        let mut right_buttons = vec![Hit::Menu];
        if self.state.profile.is_some() {
            right_buttons.push(Hit::Profile);
        }
        right_buttons.extend([Hit::Settings, Hit::Downloads, Hit::Extensions]);
        right_buttons.extend((0..self.state.pinned_ext.len()).map(|i| Hit::Pinned(i as u8)));
        right_buttons.extend([Hit::Protection, Hit::PageDark]);
        let mut rx = width - 10.0;
        for hit in right_buttons {
            rx -= 36.0;
            self.hits.push((R::new(rx, by, 32.0, 32.0), hit));
        }
        if self.state.store {
            let w = (crate::menu30::tr(&self.state.lang, "Dodaj do Orbit").chars().count() as f32 * 7.4 + 26.0).max(96.0);
            rx -= w + 6.0;
            self.hits.push((R::new(rx, by + 2.0, w, 28.0), Hit::StoreInstall));
        }
        let field_h = (bh - 14.0).max(26.0);
        let a = R::new(bx + 8.0, th + (bh - field_h) / 2.0, (rx - 10.0 - (bx + 8.0)).max(120.0), field_h);
        self.address = a;
        let mut fx = a.x + a.w - 4.0;
        for hit in [Hit::Star, Hit::Qr] {
            fx -= 30.0;
            self.hits.push((R::new(fx, a.y + (a.h - 28.0) / 2.0, 28.0, 28.0), hit));
        }
        if self.state.reading.is_some() {
            fx -= 62.0;
            self.hits.push((R::new(fx, a.y + (a.h - 24.0) / 2.0, 58.0, 24.0), Hit::Reading));
        }
        self.hits.push((R::new(a.x + 4.0, a.y + (a.h - 28.0) / 2.0, 28.0, 28.0), Hit::Status));
        self.hits.push((a, Hit::Address));
        self.write_test_hits(s);
    }

    /// End-to-end tests click the frame with window messages; with a test
    /// profile the clickable parts are written next to it in device pixels.
    fn write_test_hits(&self, s: f32) {
        let Some(dir) = std::env::var_os("ORBIT_TEST_DATA") else { return };
        let hits: Vec<Value> = self
            .hits
            .iter()
            .map(|(r, h)| json!({"hit": format!("{h:?}"), "x": r.x * s, "y": r.y * s, "w": r.w * s, "h": r.h * s}))
            .collect();
        let _ = std::fs::write(std::path::PathBuf::from(dir).join("frame30-hits.json"), json!({"hits": hits, "hwnd": self.hwnd.0 as usize, "edit": self.edit.0 as usize}).to_string());
    }

    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        // close buttons are listed before their tab, so the first match wins
        self.hits.iter().find(|(r, _)| r.has(x, y)).map(|(_, h)| *h)
    }

    fn icon(&mut self, name: &'static str) -> Option<ID2D1PathGeometry> {
        if !self.icons.contains_key(name) {
            let geo = build_path(&self.factory, icon_source(name));
            self.icons.insert(name, geo);
        }
        self.icons.get(name).cloned().flatten()
    }

    fn bitmap(&mut self, rt: &ID2D1HwndRenderTarget, uri: &str) -> Option<ID2D1Bitmap> {
        if let Some(b) = self.bitmaps.get(uri) {
            return b.clone();
        }
        let made = decode_bitmap(rt, uri);
        if self.bitmaps.len() > 200 {
            self.bitmaps.clear();
        }
        self.bitmaps.insert(uri.to_string(), made.clone());
        made
    }

    fn paint(&mut self) {
        if let Some(pending) = PENDING.with(|p| p.borrow_mut().take()) {
            self.apply(pending);
        }
        let Some(rt) = self.target() else { return };
        let p = palette(&self.state);
        let th = self.state.tabs_h;
        unsafe {
            rt.BeginDraw();
            rt.SetTransform(&Matrix3x2::identity());
            rt.Clear(Some(&p.bar));
            let brush = |c: D2D1_COLOR_F| rt.CreateSolidColorBrush(&c, None).ok();
            let (Some(title_b), Some(bar_b), Some(field_b), Some(hover_b), Some(text_b), Some(muted_b), Some(icon_b), Some(line_b), Some(accent_b)) =
                (brush(p.title), brush(p.bar), brush(p.field), brush(p.hover), brush(p.text), brush(p.muted), brush(p.icon), brush(p.line), brush(p.accent))
            else {
                let _ = rt.EndDraw(None, None);
                return;
            };
            let mut rc = RECT::default();
            let _ = GetClientRect(self.hwnd, &mut rc);
            let s = self.state.scale.max(0.5);
            let width = (rc.right - rc.left) as f32 / s;
            // tab strip
            rt.FillRectangle(&R::new(0.0, 0.0, width, th).d2d(), &title_b);
            let hover = self.hover;
            let tab_rects = self.tab_rects.clone();
            let tabs = self.state.tabs.clone();
            let elapsed = self.started.elapsed().as_secs_f32();
            for (id, r) in &tab_rects {
                let Some(t) = tabs.iter().find(|t| t.id == *id) else { continue };
                let mut r = *r;
                if let Some(d) = self.drag.as_ref().filter(|d| d.id == *id && d.moving) {
                    r.x += d.x - d.from_x;
                }
                let active = *id == self.state.active;
                let hovered = matches!(hover, Some(Hit::Tab(h)) | Some(Hit::Close(h)) if h == *id);
                if active {
                    rt.FillRoundedRectangle(&r.round(8.0), &bar_b);
                } else if hovered {
                    rt.FillRoundedRectangle(&r.round(8.0), &hover_b);
                }
                if let Some(g) = t.group.and_then(|g| self.state.groups.iter().find(|x| x.id == g)) {
                    if let Ok(gb) = rt.CreateSolidColorBrush(&rgb(g.color.0, g.color.1, g.color.2), None) {
                        rt.FillRoundedRectangle(&R::new(r.x + 8.0, r.y + r.h - 3.0, (r.w - 16.0).max(4.0), 2.5).round(1.25), &gb);
                    }
                }
                // favicon / spinner
                let ix = if t.pinned { r.x + (r.w - 16.0) / 2.0 } else { r.x + 10.0 };
                let iy = r.y + (r.h - 16.0) / 2.0;
                if t.loading {
                    self.spinner_at(&rt, ix + 8.0, iy + 8.0, elapsed, &accent_b);
                } else if let Some(bmp) = t.icon.as_deref().and_then(|u| self.bitmap(&rt, u)) {
                    rt.DrawBitmap(&bmp, Some(&R::new(ix, iy, 16.0, 16.0).d2d()), if t.asleep { 0.55 } else { 1.0 }, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                } else {
                    let name = if t.internal { if self.state.incognito { "eye" } else { "orbit" } } else { "globe" };
                    self.draw_icon(&rt, name, ix, iy, 16.0, if t.internal { &accent_b } else { &muted_b });
                }
                if !t.pinned {
                    let has_close = self.hits.iter().any(|(_, h)| *h == Hit::Close(*id));
                    let mut tx = ix + 24.0;
                    if t.muted {
                        self.draw_icon(&rt, "volume-off", tx, iy + 1.0, 14.0, &muted_b);
                        tx += 18.0;
                    }
                    let tr = R::new(tx, r.y, (r.x + r.w - tx - if has_close { 30.0 } else { 8.0 }).max(0.0), r.h);
                    if let Some(font) = &self.tab_font {
                        let title: Vec<u16> = if t.title.is_empty() { text(&self.state.lang, "tab").encode_utf16().collect() } else { t.title.encode_utf16().collect() };
                        let b = if active { &text_b } else { &muted_b };
                        rt.DrawText(&title, font, &tr.d2d(), b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                    }
                    if has_close {
                        let cr = self.hits.iter().find(|(_, h)| *h == Hit::Close(*id)).map(|(r, _)| *r).unwrap_or_default();
                        if hover == Some(Hit::Close(*id)) {
                            rt.FillRoundedRectangle(&cr.round(6.0), &hover_b);
                        }
                        self.draw_icon(&rt, "close", cr.x + 4.0, cr.y + 4.0, 14.0, &muted_b);
                    }
                }
            }
            // tab group chips and "+N" buttons
            for (r, h) in self.hits.clone() {
                let (g, more) = match h {
                    Hit::Group(id) => (self.state.groups.iter().find(|g| g.id == id).cloned(), None),
                    Hit::GroupMore(id) => {
                        let n = self.state.tabs.iter().filter(|t| t.group == Some(id) && t.id != self.state.active).count();
                        (self.state.groups.iter().find(|g| g.id == id).cloned(), Some(n))
                    }
                    _ => continue,
                };
                let Some(g) = g else { continue };
                let c = rgb(g.color.0, g.color.1, g.color.2);
                let solid = g.collapsed && more.is_none();
                let fill = D2D1_COLOR_F { a: if solid { 1.0 } else if hover == Some(h) { 0.34 } else { 0.22 }, ..c };
                if let (Ok(fb), Ok(cb), Ok(wb)) = (rt.CreateSolidColorBrush(&fill, None), rt.CreateSolidColorBrush(&c, None), rt.CreateSolidColorBrush(&rgb(255, 255, 255), None)) {
                    rt.FillRoundedRectangle(&r.round(8.0), &fb);
                    let label = match more {
                        Some(n) => format!("+{n}"),
                        None => if g.name.is_empty() { text(&self.state.lang, "group").to_string() } else { g.name.clone() },
                    };
                    if let Some(font) = &self.tab_font {
                        let w: Vec<u16> = label.encode_utf16().collect();
                        let tr = R::new(r.x + 10.0, r.y, (r.w - 14.0).max(0.0), r.h);
                        rt.DrawText(&w, font, &tr.d2d(), if solid { &wb } else if self.state.dark { &text_b } else { &cb }, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                    }
                }
            }
            for (r, h) in self.hits.clone() {
                let (name, danger) = match h {
                    Hit::NewTab => ("plus", false),
                    Hit::TabSearch => ("tabs", false),
                    Hit::Min => ("min", false),
                    Hit::Max => (if self.state.maximized { "restore" } else { "max" }, false),
                    Hit::CloseWindow => ("close", true),
                    _ => continue,
                };
                if hover == Some(h) {
                    if danger {
                        if let Ok(red) = rt.CreateSolidColorBrush(&rgb(0xc4, 0x2b, 0x1c), None) {
                            rt.FillRectangle(&r.d2d(), &red);
                        }
                    } else if matches!(h, Hit::Min | Hit::Max) {
                        rt.FillRectangle(&r.d2d(), &hover_b);
                    } else {
                        rt.FillRoundedRectangle(&r.round(8.0), &hover_b);
                    }
                }
                let size = if matches!(h, Hit::Min | Hit::Max | Hit::CloseWindow) { 14.0 } else { 18.0 };
                let white = if danger && hover == Some(h) { rt.CreateSolidColorBrush(&rgb(255, 255, 255), None).ok() } else { None };
                self.draw_icon(&rt, name, r.x + (r.w - size) / 2.0, r.y + (r.h - size) / 2.0, size, white.as_ref().unwrap_or(&icon_b));
            }
            // toolbar
            rt.FillRectangle(&R::new(0.0, th, width, self.state.tool_h).d2d(), &bar_b);
            let a = self.address;
            rt.FillRoundedRectangle(&a.round(10.0), &field_b);
            let focused = GetFocus() == self.edit;
            if focused {
                if let Ok(ring) = rt.CreateSolidColorBrush(&alpha(p.accent, 0.8), None) {
                    rt.DrawRoundedRectangle(&a.round(10.0), &ring, 1.5, None);
                }
            }
            for (r, h) in self.hits.clone() {
                let enabled = match h {
                    Hit::Back => self.state.can_back,
                    Hit::Forward => self.state.can_forward,
                    Hit::Reload => !self.state.url.is_empty(),
                    Hit::Star => self.state.can_bookmark,
                    _ => true,
                };
                let name: &'static str = match h {
                    Hit::Back => "back",
                    Hit::Forward => "forward",
                    Hit::Reload => if self.state.loading { "close" } else { "reload" },
                    Hit::Qr => "qr",
                    Hit::Star => "star",
                    Hit::PageDark => "contrast",
                    Hit::Protection => "shield",
                    Hit::Extensions => "puzzle",
                    Hit::Downloads => "download",
                    Hit::Settings => "settings",
                    Hit::Menu => "menu",
                    Hit::Profile => self.state.profile.unwrap_or("orbit"),
                    Hit::Home => "home",
                    Hit::Pinned(i) => {
                        if hover == Some(h) {
                            rt.FillRoundedRectangle(&r.round(8.0), &hover_b);
                        }
                        let icon = self.state.pinned_ext.get(i as usize).and_then(|p| p.2.clone());
                        match icon.and_then(|u| self.bitmap(&rt, &u)) {
                            Some(bmp) => rt.DrawBitmap(&bmp, Some(&R::new(r.x + 7.0, r.y + 7.0, 18.0, 18.0).d2d()), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None),
                            None => self.draw_icon(&rt, "puzzle", r.x + 7.0, r.y + 7.0, 18.0, &icon_b),
                        }
                        continue;
                    }
                    Hit::StoreInstall => {
                        rt.FillRoundedRectangle(&r.round(14.0), &accent_b);
                        if hover == Some(h) {
                            if let Ok(sheen) = rt.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 0.14 }, None) {
                                rt.FillRoundedRectangle(&r.round(14.0), &sheen);
                            }
                        }
                        if let (Some(font), Ok(wb)) = (&self.center_font, rt.CreateSolidColorBrush(&rgb(255, 255, 255), None)) {
                            let label: Vec<u16> = crate::menu30::tr(&self.state.lang, "Dodaj do Orbit").encode_utf16().collect();
                            rt.DrawText(&label, font, &r.d2d(), &wb, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                        }
                        continue;
                    }
                    Hit::Status => self.state.status,
                    _ => continue,
                };
                if hover == Some(h) && enabled && h != Hit::Status {
                    rt.FillRoundedRectangle(&r.round(8.0), &hover_b);
                }
                let tint = match h {
                    Hit::Star if self.state.bookmarked => &accent_b,
                    Hit::Protection if self.state.protection => &accent_b,
                    Hit::PageDark if self.state.page_dark => &accent_b,
                    Hit::Downloads if self.state.downloading => &accent_b,
                    Hit::Status if self.state.status == "verified" => &accent_b,
                    Hit::Status => &muted_b,
                    _ if !enabled => &line_b,
                    _ => &icon_b,
                };
                let size = if h == Hit::Status { 16.0 } else { 18.0 };
                if h == Hit::Star && self.state.bookmarked {
                    if let Some(g) = self.icon("star") {
                        let m = Matrix3x2::scale(size / 24.0, size / 24.0) * Matrix3x2::translation(r.x + (r.w - size) / 2.0, r.y + (r.h - size) / 2.0);
                        rt.SetTransform(&m);
                        rt.FillGeometry(&g, &accent_b, None);
                        rt.SetTransform(&Matrix3x2::identity());
                    }
                }
                self.draw_icon(&rt, name, r.x + (r.w - size) / 2.0, r.y + (r.h - size) / 2.0, size, tint);
            }
            if let (Some(text), Some((r, _))) = (self.state.reading.clone(), self.hits.iter().find(|(_, h)| *h == Hit::Reading).copied()) {
                if let Ok(chip) = rt.CreateSolidColorBrush(&alpha(p.accent, 0.16), None) {
                    rt.FillRoundedRectangle(&r.round(12.0), &chip);
                }
                self.draw_icon(&rt, "book", r.x + 8.0, r.y + 5.0, 14.0, &accent_b);
                if let Some(font) = &self.small_font {
                    let t: Vec<u16> = text.encode_utf16().collect();
                    rt.DrawText(&t, font, &R::new(r.x + 26.0, r.y, r.w - 28.0, r.h).d2d(), &accent_b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
            }
            if !focused && GetWindowTextLengthW(self.edit) == 0 {
                if let Some(font) = &self.field_font {
                    let t: Vec<u16> = text(&self.state.lang, "address").encode_utf16().collect();
                    rt.DrawText(&t, font, &R::new(a.x + 38.0, a.y, a.w - 120.0, a.h).d2d(), &muted_b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
            }
            // the line under the frame
            rt.FillRectangle(&R::new(0.0, th + self.state.tool_h - 1.0, width, 1.0).d2d(), &line_b);
            let _ = title_b;
            let end = rt.EndDraw(None, None);
            if end.is_err() {
                self.rt = None;
                self.bitmaps.clear();
            }
        }
    }

    fn draw_icon(&mut self, rt: &ID2D1HwndRenderTarget, name: &'static str, x: f32, y: f32, size: f32, brush: &ID2D1SolidColorBrush) {
        let Some(geo) = self.icon(name) else { return };
        unsafe {
            let m = Matrix3x2::scale(size / 24.0, size / 24.0) * Matrix3x2::translation(x, y);
            rt.SetTransform(&m);
            rt.DrawGeometry(&geo, brush, 1.8, self.stroke.as_ref());
            rt.SetTransform(&Matrix3x2::identity());
        }
    }

    fn spinner_at(&self, rt: &ID2D1HwndRenderTarget, cx: f32, cy: f32, t: f32, brush: &ID2D1SolidColorBrush) {
        unsafe {
            let Ok(geo) = self.factory.CreatePathGeometry() else { return };
            let Ok(sink) = geo.Open() else { return };
            let a0 = t * 6.0;
            let r = 6.0;
            let p = |a: f32| Vector2 { X: cx + r * a.cos(), Y: cy + r * a.sin() };
            sink.BeginFigure(p(a0), D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: p(a0 + 4.2),
                size: D2D_SIZE_F { width: r, height: r },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_LARGE,
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            let _ = sink.Close();
            rt.DrawGeometry(&geo, brush, 2.0, self.stroke.as_ref());
        }
    }

    fn css_point(&self, lparam: LPARAM) -> (f32, f32) {
        let x = (lparam.0 & 0xffff) as i16 as f32;
        let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32;
        let s = self.state.scale.max(0.5);
        (x / s, y / s)
    }

    fn click(&mut self, hit: Hit) -> After {
        let p = &self.proxy;
        match hit {
            Hit::Status => {
                let r = self.hits.iter().find(|(_, h)| *h == Hit::Status).map(|(r, _)| *r).unwrap_or_default();
                send(p, "site-info", json!({"x": self.state.left + r.x - 6.0, "y": r.y + r.h + 10.0}))
            }
            Hit::Tab(_) | Hit::Drag | Hit::Address => {}
            Hit::Close(id) => send(p, "close-tab", json!(id)),
            Hit::NewTab => send(p, "new-tab", Value::Null),
            Hit::TabSearch => send(p, "tab-search", Value::Null),
            Hit::Min => send(p, "minimize", Value::Null),
            Hit::Max => send(p, "maximize", Value::Null),
            Hit::CloseWindow => send(p, "close", Value::Null),
            Hit::Back => send(p, "back", Value::Null),
            Hit::Forward => send(p, "forward", Value::Null),
            Hit::Reload => send(p, "reload", Value::Null),
            Hit::Home => send(p, "home", Value::Null),
            Hit::Pinned(i) => {
                if let Some((id, _, _)) = self.state.pinned_ext.get(i as usize) {
                    send(p, "extension-open", json!(id));
                }
            }
            Hit::StoreInstall => {
                // as the web button: open the extensions page and hand it the store address
                send(p, "navigate", json!("orbit://extensions"));
                send(p, "extension-store", json!(self.state.url));
            }
            Hit::Reading => {}
            Hit::Qr => {
                let r = self.hits.iter().find(|(_, h)| *h == Hit::Qr).map(|(r, _)| *r).unwrap_or_default();
                send(p, "qr", json!({"x": self.state.left + r.x + r.w, "y": r.y + r.h + 4.0}))
            }
            Hit::Star => send(p, "bookmark", Value::Null),
            Hit::PageDark => send(p, "page-dark", Value::Null),
            Hit::Protection => {
                let r = self.hits.iter().find(|(_, h)| *h == Hit::Protection).map(|(r, _)| *r).unwrap_or_default();
                send(p, "protection", json!({"x": self.state.left + r.x + r.w, "y": r.y + r.h + 4.0}))
            }
            Hit::Extensions => {
                let r = self.hits.iter().find(|(_, h)| *h == Hit::Extensions).map(|(r, _)| *r).unwrap_or_default();
                send(p, "extensions-menu", json!({"x": self.state.left + r.x + r.w, "y": r.y + r.h + 4.0}))
            }
            Hit::Profile => {
                let r = self.hits.iter().find(|(_, h)| *h == Hit::Profile).map(|(r, _)| *r).unwrap_or_default();
                send(p, "profile-menu", json!({"x": self.state.left + r.x + r.w, "y": r.y + r.h + 4.0}))
            }
            Hit::Group(id) => send(p, "group-toggle", json!(id)),
            Hit::GroupMore(id) => {
                let r = self.hits.iter().find(|(_, h)| *h == Hit::GroupMore(id)).map(|(r, _)| *r).unwrap_or_default();
                send(p, "group-preview", json!({"id": id, "x": self.state.left + r.x, "y": r.y + r.h + 7.0}))
            }
            Hit::Downloads => send(p, "navigate", json!("orbit://downloads")),
            Hit::Settings => send(p, "navigate", json!("orbit://settings")),
            Hit::Menu => {
                // the native menu opens under the button, aligned to its right edge
                let r = self.hits.iter().find(|(_, h)| *h == Hit::Menu).map(|(r, _)| *r).unwrap_or_default();
                send(p, "menu", json!({"x": self.state.left + r.x + r.w, "y": r.y + r.h + 4.0}))
            }
        }
        After::None
    }

    fn mouse_down(&mut self, x: f32, y: f32) -> After {
        self.cancel_preview();
        let Some(hit) = self.hit(x, y) else { return After::None };
        // the address field keeps focus while the frame is clicked, so the
        // suggestions close here instead of on focus loss
        if self.state.omnibox_open && !matches!(hit, Hit::Address | Hit::Status) {
            send(&self.proxy, "omnibox-close", Value::Null);
        }
        match hit {
            Hit::Tab(id) => {
                send(&self.proxy, "select-tab", json!(id));
                self.drag = Some(Drag { id, from_x: x, x, moving: false });
                unsafe {
                    SetCapture(self.hwnd);
                }
                After::None
            }
            Hit::Drag => After::DragWindow(unsafe { GetAncestor(self.hwnd, GA_ROOT) }),
            Hit::Address | Hit::Status => After::FocusEdit(true),
            _ => After::None,
        }
    }

    fn mouse_up(&mut self, x: f32, y: f32) -> After {
        unsafe {
            let _ = ReleaseCapture();
        }
        if let Some(d) = self.drag.take() {
            if d.moving {
                // drop: before the first tab whose middle is right of the cursor
                let before = self
                    .tab_rects
                    .iter()
                    .filter(|(id, _)| *id != d.id)
                    .find(|(_, r)| x < r.x + r.w / 2.0)
                    .map(|(id, _)| *id);
                send(&self.proxy, "tab-move", json!({"id": d.id, "before": before}));
                unsafe {
                    let _ = InvalidateRect(Some(self.hwnd), None, false);
                }
            }
            return After::None;
        }
        match self.hit(x, y) {
            Some(h) if !matches!(h, Hit::Tab(_)) => self.click(h),
            _ => After::None,
        }
    }

    fn mouse_move(&mut self, x: f32, y: f32) {
        if !self.tracking {
            let mut t = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            unsafe {
                let _ = TrackMouseEvent(&mut t);
            }
            self.tracking = true;
        }
        if let Some(d) = self.drag.as_mut() {
            d.x = x;
            if (d.x - d.from_x).abs() > 6.0 {
                d.moving = true;
            }
            unsafe {
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
            return;
        }
        let hit = self.hit(x, y);
        if hit != self.hover {
            self.hover = hit;
            unsafe {
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
            match hit {
                Some(Hit::Tab(id)) | Some(Hit::Close(id)) => {
                    if self.preview_for != Some(id) {
                        self.preview_for = Some(id);
                        unsafe {
                            SetTimer(Some(self.hwnd), TIMER_PREVIEW, if self.preview_shown { 120 } else { 650 }, None);
                        }
                    }
                }
                _ => self.cancel_preview(),
            }
        }
        let cursor = if matches!(hit, Some(Hit::Address)) { IDC_IBEAM } else { IDC_ARROW };
        unsafe {
            if let Ok(c) = LoadCursorW(None, cursor) {
                SetCursor(Some(c));
            }
        }
    }

    fn cancel_preview(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_PREVIEW);
        }
        self.preview_for = None;
        if self.preview_shown {
            self.preview_shown = false;
            send(&self.proxy, "tab-preview-hide", Value::Null);
        }
    }

    fn show_preview(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_PREVIEW);
        }
        let Some(id) = self.preview_for else { return };
        let Some((_, r)) = self.tab_rects.iter().find(|(t, _)| *t == id) else { return };
        self.preview_shown = true;
        send(&self.proxy, "tab-preview", json!({"id": id, "x": self.state.left + r.x, "y": r.y + r.h + 6.0}));
    }

    fn suggest(&self) {
        let text = get_text(self.edit);
        let a = self.address;
        if text.trim().is_empty() {
            if self.state.omnibox_open {
                send(&self.proxy, "omnibox-close", Value::Null);
            }
            return;
        }
        // the dropdown is placed like the web address bar's: shell CSS pixels
        send(&self.proxy, "omnibox", json!({"q": text, "rect": [self.state.left + a.x, a.y, a.w, a.h]}));
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                FRAME.with(|f| {
                    if let Ok(mut f) = f.try_borrow_mut() {
                        if let Some(f) = f.as_mut() {
                            f.paint();
                        }
                    }
                });
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_SIZE => {
                FRAME.with(|f| {
                    if let Ok(mut f) = f.try_borrow_mut() {
                        if let Some(f) = f.as_mut() {
                            f.resize();
                            f.layout();
                            f.place_edit();
                        }
                    }
                });
                LRESULT(0)
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_MBUTTONUP | WM_RBUTTONUP | WM_MOUSELEAVE | WM_TIMER => {
                let after = FRAME.with(|f| {
                    let Ok(mut f) = f.try_borrow_mut() else { return After::None };
                    let Some(f) = f.as_mut() else { return After::None };
                    let (x, y) = f.css_point(lparam);
                    match msg {
                        WM_MOUSEMOVE => {
                            f.mouse_move(x, y);
                            After::None
                        }
                        WM_LBUTTONDOWN => f.mouse_down(x, y),
                        WM_LBUTTONUP => f.mouse_up(x, y),
                        WM_LBUTTONDBLCLK => {
                            if matches!(f.hit(x, y), Some(Hit::Drag)) {
                                send(&f.proxy, "maximize", Value::Null);
                            } else if let Some(h) = f.hit(x, y).filter(|h| !matches!(h, Hit::Tab(_) | Hit::Address | Hit::Status)) {
                                return f.click(h);
                            }
                            After::None
                        }
                        WM_MBUTTONUP => {
                            if let Some(Hit::Tab(id) | Hit::Close(id)) = f.hit(x, y) {
                                f.cancel_preview();
                                send(&f.proxy, "close-tab", json!(id));
                            }
                            After::None
                        }
                        WM_RBUTTONUP => {
                            match f.hit(x, y) {
                                Some(Hit::Tab(id) | Hit::Close(id)) => {
                                    f.cancel_preview();
                                    send(&f.proxy, "tab-context", json!({"id": id, "x": f.state.left + x, "y": y}));
                                }
                                Some(Hit::Group(id)) => {
                                    // right click edits the group (name and color)
                                    let first = f.state.tabs.iter().find(|t| t.group == Some(id)).map(|t| t.id).unwrap_or(f.state.active);
                                    send(&f.proxy, "group-open", json!({"id": id, "tabId": first}));
                                }
                                Some(h @ (Hit::Back | Hit::Forward)) => {
                                    // right click lists the pages behind the button
                                    if let Some((r, _)) = f.hits.iter().find(|(_, k)| *k == h) {
                                        let dir = if h == Hit::Back { "back" } else { "forward" };
                                        send(&f.proxy, "nav23", json!({"dir": dir, "x": f.state.left + r.x, "y": r.y + r.h + 4.0}));
                                    }
                                }
                                _ => {}
                            }
                            After::None
                        }
                        WM_MOUSELEAVE => {
                            f.tracking = false;
                            f.hover = None;
                            f.cancel_preview();
                            let _ = InvalidateRect(Some(hwnd), None, false);
                            After::None
                        }
                        _ => {
                            match wparam.0 {
                                TIMER_PREVIEW => f.show_preview(),
                                TIMER_SPIN => {
                                    let _ = InvalidateRect(Some(hwnd), None, false);
                                }
                                TIMER_SUGGEST => {
                                    let _ = KillTimer(Some(hwnd), TIMER_SUGGEST);
                                    f.suggest();
                                }
                                _ => {}
                            }
                            After::None
                        }
                    }
                });
                run_after(after);
                LRESULT(0)
            }
            WM_SETCURSOR => {
                // the frame chooses its own cursor in WM_MOUSEMOVE
                if (lparam.0 & 0xffff) as u32 == HTCLIENT && HWND(wparam.0 as *mut _) == hwnd {
                    return LRESULT(1);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_CTLCOLOREDIT => {
                let (text, bg, brush) = EDIT_COLORS.with(|c| c.get());
                let hdc = HDC(wparam.0 as *mut _);
                SetTextColor(hdc, COLORREF(text));
                SetBkColor(hdc, COLORREF(bg));
                LRESULT(brush)
            }
            WM_COMMAND => {
                let code = ((wparam.0 >> 16) & 0xffff) as u32;
                if code == EN_CHANGE && !SETTING_TEXT.with(|s| s.get()) {
                    SetTimer(Some(hwnd), TIMER_SUGGEST, 45, None);
                }
                if code == EN_SETFOCUS || code == EN_KILLFOCUS {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    if code == EN_KILLFOCUS {
                        FRAME.with(|f| {
                            if let Ok(f) = f.try_borrow() {
                                if let Some(f) = f.as_ref() {
                                    // the dropdown closes when focus leaves the field
                                    if f.state.omnibox_open {
                                        send(&f.proxy, "omnibox-close", Value::Null);
                                    }
                                    // restore what the page shows
                                    if GetWindowTextLengthW(f.edit) == 0 || f.state.shown.is_empty() {
                                        set_text(f.edit, &f.state.shown);
                                    }
                                    f.place_edit();
                                }
                            }
                        });
                    }
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn run_after(after: After) {
    match after {
        After::None => {}
        After::DragWindow(root) => unsafe {
            let _ = ReleaseCapture();
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            SendMessageW(root, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(((pt.y as isize) << 16) | (pt.x as isize & 0xffff))));
        },
        After::FocusEdit(select) => {
            let edit = FRAME.with(|f| f.try_borrow().ok().and_then(|f| f.as_ref().map(|f| f.edit)));
            if let Some(edit) = edit {
                unsafe {
                    let _ = ShowWindow(edit, SW_SHOW);
                    if GetFocus() != edit {
                        let _ = SetFocus(Some(edit));
                        if select {
                            SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                        }
                    }
                }
            }
        }
    }
}

unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    unsafe {
        match msg {
            WM_LBUTTONDOWN if GetFocus() != hwnd => {
                // first click selects the whole address, like other browsers
                let _ = SetFocus(Some(hwnd));
                SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                LRESULT(0)
            }
            WM_GETDLGCODE => LRESULT(DLGC_WANTALLKEYS as isize | DefSubclassProc(hwnd, msg, wparam, lparam).0),
            WM_CHAR if wparam.0 == 13 || wparam.0 == 27 || wparam.0 == 1 => LRESULT(0), // no beep
            WM_KEYDOWN => {
                let key = VIRTUAL_KEY(wparam.0 as u16);
                let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
                let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
                let handled = FRAME.with(|f| {
                    let Ok(f) = f.try_borrow() else { return false };
                    let Some(f) = f.as_ref() else { return false };
                    let p = &f.proxy;
                    if matches!(key, VK_RETURN | VK_ESCAPE) {
                        // a pending suggestion request would reopen the list after leaving
                        let _ = KillTimer(Some(f.hwnd), TIMER_SUGGEST);
                    }
                    match key {
                        VK_RETURN => {
                            if f.state.omnibox_open && f.state.omnibox_selected >= 0 {
                                send(p, "omnibox-pick", json!(-1));
                            } else {
                                if f.state.omnibox_open {
                                    send(p, "omnibox-close", Value::Null);
                                }
                                send(p, "navigate", json!(get_text(hwnd)));
                            }
                            true
                        }
                        VK_ESCAPE => {
                            if f.state.omnibox_open {
                                send(p, "omnibox-close", Value::Null);
                            }
                            set_text(hwnd, &f.state.shown);
                            SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                            true
                        }
                        VK_UP | VK_DOWN if f.state.omnibox_open => {
                            send(p, "omnibox-move", json!(if key == VK_DOWN { 1 } else { -1 }));
                            true
                        }
                        // browser shortcuts still work while typing an address
                        _ if ctrl && key == VIRTUAL_KEY(b'A' as u16) => {
                            SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                            true
                        }
                        _ if ctrl && key == VIRTUAL_KEY(b'L' as u16) => {
                            SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                            true
                        }
                        _ if ctrl && key == VIRTUAL_KEY(b'T' as u16) => {
                            send(p, "new-tab", Value::Null);
                            true
                        }
                        _ if ctrl && key == VIRTUAL_KEY(b'W' as u16) => {
                            send(p, "close-tab", json!(f.state.active));
                            true
                        }
                        _ if ctrl && key == VK_TAB => {
                            let tabs = &f.state.tabs;
                            if let Some(i) = tabs.iter().position(|t| t.id == f.state.active) {
                                let n = tabs.len();
                                let next = if shift { (i + n - 1) % n } else { (i + 1) % n };
                                send(p, "select-tab", json!(tabs[next].id));
                            }
                            true
                        }
                        VK_F5 => {
                            send(p, "reload", Value::Null);
                            true
                        }
                        _ => false,
                    }
                });
                if handled { LRESULT(0) } else { DefSubclassProc(hwnd, msg, wparam, lparam) }
            }
            WM_SETFOCUS => {
                let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                r
            }
            _ => DefSubclassProc(hwnd, msg, wparam, lparam),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_extras_follow_the_state() {
        assert!(store_page("https://chromewebstore.google.com/detail/ublock-origin-lite/ddkjiahejlhfcafbddmgiahcphecmpfh?hl=pl"));
        assert!(store_page("https://chrome.google.com/webstore/detail/x/ddkjiahejlhfcafbddmgiahcphecmpfh"));
        assert!(!store_page("https://chromewebstore.google.com/category/extensions"));
        assert!(!store_page("https://example.com/ddkjiahejlhfcafbddmgiahcphecmpfh"));
        let s = json!({"preferences": {"pinnedExtensions": ["b", "a", "gone"]},
            "extensions": {"items": [{"id": "a", "name": "A", "enabled": true, "icon": "data:image/png;base64,AA"}, {"id": "b", "name": "B", "enabled": false}]}});
        assert_eq!(pinned_extensions(&s), vec![("a".to_string(), "A".to_string(), Some("data:image/png;base64,AA".to_string()))]);
        assert!(pinned_extensions(&json!({"incognito": true, "preferences": {"pinnedExtensions": ["a"]}, "extensions": s["extensions"].clone()})).is_empty());
    }

    #[test]
    fn groups_order_the_strip() {
        let tab = |id, group| TabItem { id, group, ..Default::default() };
        let tabs = vec![tab(1, Some(5)), tab(2, None), tab(3, Some(5)), tab(4, Some(6)), tab(5, Some(99))];
        let g = |id, collapsed| GroupItem { id, collapsed, ..Default::default() };
        // ungrouped (and unknown-group) tabs first, then each group's chip and tabs
        assert_eq!(strip(&tabs, &[g(5, false), g(6, false)], 2), vec![Slot::Tab(1), Slot::Tab(4), Slot::Chip(0), Slot::Tab(0), Slot::Tab(2), Slot::Chip(1), Slot::Tab(3)]);
        // a collapsed group keeps the active tab and counts the rest
        assert_eq!(strip(&tabs, &[g(5, true)], 3), vec![Slot::Tab(1), Slot::Tab(3), Slot::Tab(4), Slot::Chip(0), Slot::Tab(2), Slot::More(0, 1)]);
        let s = json!({"activeId": 1, "tabs": [{"id": 1, "group": 5}], "tools": {"groups": [{"id": 5, "name": "Dom", "color": "green", "collapsed": true}]}});
        let f = state_from(&s, 1.0, 0.0);
        assert_eq!(f.tabs[0].group, Some(5));
        assert_eq!(f.groups, vec![GroupItem { id: 5, name: "Dom".into(), color: group_color("green"), collapsed: true }]);
    }

    #[test]
    fn svg_numbers_are_read_like_browsers() {
        let mut t = Tokens::new("m14 6-6 6 6 6M2.5.5-1e1");
        assert_eq!(t.next_command('M'), Some('m'));
        assert_eq!((t.num(), t.num()), (Some(14.0), Some(6.0)));
        assert_eq!((t.num(), t.num()), (Some(-6.0), Some(6.0)));
        assert_eq!((t.num(), t.num()), (Some(6.0), Some(6.0)));
        assert_eq!(t.next_command('l'), Some('M'));
        assert_eq!((t.num(), t.num(), t.num()), (Some(2.5), Some(0.5), Some(-10.0)));
    }

    #[test]
    fn every_icon_is_valid_path_data() {
        for name in ["back", "forward", "reload", "close", "plus", "lock", "globe", "star", "menu", "puzzle", "download", "shield", "min", "max", "restore", "verified", "search", "tabs", "qr", "contrast", "settings", "book", "volume-off", "orbit", "eye"] {
            let d = icon_source(name);
            assert!(!d.is_empty(), "{name}");
            let mut t = Tokens::new(d);
            let mut last = 'M';
            let mut count = 0;
            while let Some(c) = t.next_command(last) {
                let need = match c.to_ascii_uppercase() {
                    'M' | 'L' | 'T' => 2,
                    'H' | 'V' => 1,
                    'C' => 6,
                    'S' | 'Q' => 4,
                    'A' => 7,
                    'Z' => 0,
                    other => panic!("{name}: command {other}"),
                };
                for _ in 0..need {
                    assert!(t.num().is_some() || c.to_ascii_uppercase() == 'A', "{name}: numbers after {c}");
                }
                last = c;
                count += 1;
                assert!(count < 200, "{name}: endless path");
            }
        }
    }

    #[test]
    fn state_follows_the_shell_state() {
        let s = json!({
            "activeId": 2,
            "tabs": [{"id": 1, "title": "A", "url": "https://a.example/", "loading": false}, {"id": 2, "title": "Repo", "url": "https://github.com/tofikdeveloper/OrbitBrowser", "loading": true, "pinned": true}],
            "x29": {"verified": true, "shown": "repo.orbit", "readingTime": true, "reading": {"minutes": 6, "left": 2, "progress": 0.5}},
            "canGoBack": true, "dark": false, "preferences": {"accent": "teal"},
            "experience": {"metrics": {"tabs": 36, "toolbar": 40}},
            "appPanel": {"route": "omnibox"}, "x18": {"omnibox": {"selected": 1}}
        });
        let f = state_from(&s, 1.25, 56.0);
        assert_eq!(f.shown, "repo.orbit");
        assert_eq!(f.status, "verified");
        assert_eq!(f.reading.as_deref(), Some("2 min"));
        assert!(f.loading && f.can_back && !f.can_forward && !f.dark);
        assert_eq!(f.accent, (0x3c, 0x9b, 0x93));
        assert_eq!((f.tabs_h, f.tool_h), (36.0, 40.0));
        assert!(f.omnibox_open);
        assert_eq!(f.omnibox_selected, 1);
        assert!(f.tabs[1].pinned);
        let n = state_from(&json!({"activeId": 1, "tabs": [{"id": 1, "url": "orbit://newtab", "title": "Nowa karta"}]}), 1.0, 0.0);
        assert_eq!(n.shown, "");
        assert_eq!(n.status, "orbit");
    }
}

/* ------------------------------------------------------------- engine glue */

impl crate::Engine {
    /// Whether this window draws its frame natively.
    fn wants_frame30(&self) -> bool {
        self.store.preferences.native_frame && self.store.preferences.tabs_layout != "vertical"
    }

    /// Creates or removes the native frame to match the settings.
    pub(crate) fn frame_sync30(&mut self) {
        let want = self.wants_frame30();
        if want && !active() {
            let root = unsafe { GetAncestor(self.chrome.hwnd(), GA_ROOT) };
            if create(root, self.proxy.clone()) {
                crate::bar30::create(root, self.proxy.clone());
                crate::rail30::create(root, self.proxy.clone());
                crate::backdrop30::create(root, self.proxy.clone());
                crate::shelf30::create(root, self.proxy.clone());
                crate::drawer30::create(root, self.proxy.clone());
                crate::devrail30::create(root, self.proxy.clone());
                self.layout_frame30();
                self.frame_state30(&self.shell_state());
            }
        } else if !want && active() {
            destroy();
            crate::bar30::destroy();
            crate::rail30::destroy();
            crate::backdrop30::destroy();
            crate::shelf30::destroy();
            crate::drawer30::destroy();
            crate::devrail30::destroy();
            SHELF_HOLE.with(|c| c.set(None));
            DRAWER_HOLE.with(|c| c.set(None));
            RAIL_HOLE.with(|c| c.set(None));
            self.apply_shell_region30();
        }
    }

    pub(crate) fn layout_frame30(&self) {
        if !active() {
            return;
        }
        let scale = self.window.scale_factor();
        let size = self.window.inner_size();
        let css = self.css23();
        let metrics = self.metrics16();
        let height = (metrics["tabs"].as_f64().unwrap_or(44.0) + metrics["toolbar"].as_f64().unwrap_or(48.0)) * css * scale;
        let x = (self.rail() * scale).round() as i32;
        let fullscreen = self.window.fullscreen().is_some();
        let w = if fullscreen { 0 } else { size.width as i32 - x };
        let h = if fullscreen { 0 } else { height.round() as i32 };
        set_bounds(x, 0, w, h, self.chrome.hwnd());
        // the bookmarks bar sits right under the toolbar
        let bar = if fullscreen || !self.store.preferences.show_bookmarks || self.immersive23() {
            0
        } else {
            (metrics["bookmarks"].as_f64().unwrap_or(32.0) * css * scale).round() as i32
        };
        crate::bar30::set_bounds(x, h, w, bar);
        // the sidebar rail down the left edge
        let rail = if fullscreen || !self.store.preferences.sidebar_visible || self.immersive23() {
            0
        } else {
            (metrics["rail"].as_f64().unwrap_or(56.0) * css * scale).round() as i32
        };
        crate::rail30::set_bounds(0, 0, rail, size.height as i32);
        // the download shelf along the bottom, right of the rail
        let shelf = if fullscreen || self.immersive23() { 0 } else { (self.shelf_height() * scale).round() as i32 };
        let sy = size.height as i32 - shelf;
        crate::shelf30::set_bounds(rail, sy, size.width as i32 - rail, shelf);
        SHELF_HOLE.with(|c| c.set((shelf > 0).then_some((rail, sy, size.width as i32, size.height as i32))));
        // the side drawer (social panel or Orbit Known) right of the rail
        let drawer = !fullscreen && !self.immersive23() && self.active_social.is_some();
        let (dx, dy) = (rail, (self.height() * scale).round() as i32);
        let (dw, dh) = if drawer { ((self.panel_width() * scale).round() as i32, sy - dy) } else { (0, 0) };
        crate::drawer30::set_bounds(dx, dy, dw, dh);
        DRAWER_HOLE.with(|c| c.set((dw > 0 && dh > 0).then_some((dx, dy, dx + dw, dy + dh))));
        // the docked developer tools' header and edge
        let tools = if fullscreen { 0.0 } else { self.inspector_width15() };
        if tools > 0.0 {
            let edge = self.download_edge();
            let ty = ((self.height() + edge) * scale).round() as i32;
            let tx = ((size.width as f64 / scale - tools) * scale).round() as i32;
            crate::devrail30::set_bounds(tx, ty, ((tools - edge) * scale).round() as i32, sy - ty - (edge * scale).round() as i32);
        } else {
            crate::devrail30::set_bounds(0, 0, 0, 0);
        }
        // the window's own background, seen at the page's edge while the shell rests
        let grip = if self.window.is_maximized() || fullscreen { 0 } else { (self.download_edge() * scale).round().max(4.0) as i32 };
        let dark = self.dark() || self.incognito;
        crate::backdrop30::place(size.width as i32, size.height as i32, if dark { (0x24, 0x26, 0x2b) } else { (0xff, 0xff, 0xff) }, grip, true);
        RAIL_HOLE.with(|c| c.set((rail > 0).then_some((0, 0, rail, size.height as i32))));
        self.write_bar30();
        FRAME_HOLE.with(|c| c.set((w > 0 && h > 0).then_some((x, 0, x + w, h + bar))));
        self.apply_shell_region30();
    }

    /// The shell WebView is drawn by the compositor above ordinary child
    /// windows, so it gets openings where the native frame and a docked
    /// inspector are.
    pub(crate) fn apply_shell_region30(&self) {
        let size = self.window.inner_size();
        let (w, h) = (size.width as i32, size.height as i32);
        let frame = if active() { FRAME_HOLE.with(|c| c.get()) } else { None };
        let rail = if active() { RAIL_HOLE.with(|c| c.get()) } else { None };
        let shelf = if active() { SHELF_HOLE.with(|c| c.get()) } else { None };
        let drawer = if active() { DRAWER_HOLE.with(|c| c.get()) } else { None };
        let inspector = self.extra.inspector.clipped.get().map(|(_, _, x, y, r, b)| (x, y, r, b));
        let holes = [frame, inspector, rail, shelf, drawer];
        let key = (w, h, holes);
        if SHELL_REGION.with(|c| c.get()) == Some(key) {
            return;
        }
        SHELL_REGION.with(|c| c.set(Some(key)));
        unsafe {
            if holes.iter().all(Option::is_none) {
                SetWindowRgn(self.chrome.hwnd(), None, true);
                return;
            }
            let full = CreateRectRgn(0, 0, w, h);
            if full.is_invalid() {
                return;
            }
            for (x, y, r, b) in holes.into_iter().flatten() {
                let hole = CreateRectRgn(x, y, r, b);
                if !hole.is_invalid() {
                    CombineRgn(Some(full), Some(full), Some(hole), RGN_DIFF);
                    let _ = DeleteObject(hole.into());
                }
            }
            if SetWindowRgn(self.chrome.hwnd(), Some(full), true) == 0 {
                let _ = DeleteObject(full.into());
            }
        }
    }

    pub(crate) fn frame_state30(&self, state: &Value) {
        if !active() {
            return;
        }
        let css = self.css23();
        let scale = (self.window.scale_factor() * css) as f32;
        update(state_from(state, scale, (self.rail() / css) as f32));
        let metrics = self.metrics16();
        let top = (metrics["tabs"].as_f64().unwrap_or(44.0) + metrics["toolbar"].as_f64().unwrap_or(48.0)) as f32;
        crate::bar30::update(crate::bar30::state_from(state, scale, (self.rail() / css) as f32, top));
        crate::rail30::update(crate::rail30::state_from(state, scale, self.open_route30(state).as_deref()));
        crate::shelf30::update(crate::shelf30::state_from(state, self.window.scale_factor() as f32, accent_of(&self.store.preferences.accent)));
        crate::devrail30::update(crate::devrail30::state_from(state, self.window.scale_factor() as f32, accent_of(&self.store.preferences.accent), self.inspector_width15()));
        crate::drawer30::update(crate::drawer30::state_from(state, self.window.scale_factor() as f32, accent_of(&self.store.preferences.accent), self.known_footer() as f32));
        self.write_bar30();
    }

    /// The Orbit page on screen, web or native (the rail marks its button).
    fn open_route30(&self, state: &Value) -> Option<String> {
        if crate::settings30::is_open() {
            return Some("settings".into());
        }
        if crate::history30::is_open() {
            return Some("history".into());
        }
        if crate::bookmarks30::is_open() {
            return Some("bookmarks".into());
        }
        if crate::downloads30::is_open() {
            return Some("downloads".into());
        }
        crate::page30::route_open().map(str::to_string).or_else(|| state["appPanel"]["route"].as_str().map(str::to_string))
    }

    /// For end-to-end tests: the native bookmarks bar's and rail's parts.
    fn write_bar30(&self) {
        if let Some(dir) = std::env::var_os("ORBIT_TEST_DATA") {
            let dir = std::path::PathBuf::from(dir);
            let _ = std::fs::write(dir.join("bar30.json"), crate::bar30::test_hits().to_string());
            let _ = std::fs::write(dir.join("rail30.json"), crate::rail30::test_hits().to_string());
            let _ = std::fs::write(dir.join("shelf30.json"), crate::shelf30::test_hits().to_string());
            let _ = std::fs::write(dir.join("drawer30.json"), crate::drawer30::test_hits().to_string());
            let _ = std::fs::write(dir.join("devrail30.json"), crate::devrail30::test_hits().to_string());
        }
    }
}
