//! Orbit 0.29 — native menus. The main menu and the tab menu are popup
//! windows drawn by Rust with Direct2D, instead of web pages in a panel.
//!
//! A menu is an owned top-level window, so it floats above the WebView
//! content without any clipping tricks. Choosing an entry sends the same
//! Orbit actions the web menu sent (`Event::ShortcutValue`). The menu closes
//! when it loses activation (a click anywhere else), on Esc, or after a
//! choice. Labels come from the same translation table as the web interface,
//! and icons from the same SVG symbols.

use crate::Event;
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    sync::OnceLock,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUNDSMALL, DwmSetWindowAttribute},
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::*,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::WM_MOUSELEAVE,
            Input::KeyboardAndMouse::*,
            WindowsAndMessaging::*,
        },
    },
    core::w,
};
use windows_numerics::Matrix3x2;
use winit::event_loop::EventLoopProxy;

use crate::frame30::{accent_of, build_path, rgb};

/* ------------------------------------------------------------ translations */

thread_local! {
    static LOCALE: RefCell<(String, HashMap<String, String>)> = RefCell::new((String::new(), HashMap::new()));
}

pub(crate) fn load_locale(lang: &str) -> HashMap<String, String> {
    let Ok(text) = std::str::from_utf8(crate::assets::LOCALES16) else { return HashMap::new() };
    let (Some(a), Some(b)) = (text.find('{'), text.rfind('}')) else { return HashMap::new() };
    let mut all: HashMap<String, HashMap<String, String>> = serde_json::from_str(&text[a..=b]).unwrap_or_default();
    all.remove(lang).unwrap_or_default()
}

/// Translates Polish interface text, like the web interface's i18n does.
/// Only the current language's table is kept in memory.
pub fn tr(lang: &str, pl: &str) -> String {
    if lang == "pl" || lang.is_empty() {
        return pl.to_string();
    }
    LOCALE.with(|l| {
        let mut l = l.borrow_mut();
        if l.0 != lang {
            l.1 = load_locale(lang);
            l.0 = lang.to_string();
        }
        l.1.get(pl).cloned().unwrap_or_else(|| pl.to_string())
    })
}

/* ------------------------------------------------------------------- icons */

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let i = tag.find(&key)? + key.len();
    let j = tag[i..].find('"')? + i;
    Some(&tag[i..j])
}

fn num(tag: &str, name: &str) -> f32 {
    attr(tag, name).and_then(|v| v.parse().ok()).unwrap_or(0.0)
}

fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> String {
    format!("M{} {} a{rx} {ry} 0 1 0 {} 0 a{rx} {ry} 0 1 0 {} 0 Z ", cx - rx, cy, 2.0 * rx, -2.0 * rx)
}

/// Turns one SVG shape element into path data.
/// "m x y …" at the start of a path, made absolute: "M x y l …" (pairs after
/// the first point of a relative move are relative lines).
fn absolute_start(rest: &str) -> String {
    let b = rest.as_bytes();
    let mut i = 0;
    let mut numbers = 0;
    while i < b.len() && numbers < 2 {
        while i < b.len() && (b[i] == b' ' || b[i] == b',') {
            i += 1;
        }
        let start = i;
        if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
            i += 1;
        }
        let mut dot = false;
        while i < b.len() && (b[i].is_ascii_digit() || (b[i] == b'.' && !dot)) {
            dot |= b[i] == b'.';
            i += 1;
        }
        if i == start {
            break;
        }
        numbers += 1;
    }
    let (point, tail) = rest.split_at(i);
    let tail = tail.trim_start_matches([' ', ',']);
    if tail.is_empty() || tail.starts_with(|c: char| c.is_ascii_alphabetic()) {
        format!("M{point}{tail}")
    } else {
        format!("M{point}l{tail}")
    }
}

fn shape_path(tag: &str) -> Option<String> {
    let name = tag.trim_start_matches('<').split([' ', '/', '>']).next()?;
    Some(match name {
        // a path starts afresh: its first "m" is absolute even after other shapes
        "path" => {
            let d = attr(tag, "d")?;
            let d = d.trim_start();
            match d.strip_prefix('m') {
                Some(rest) => format!("{} ", absolute_start(rest)),
                None => format!("{d} "),
            }
        }
        "circle" => {
            let r = num(tag, "r");
            ellipse(num(tag, "cx"), num(tag, "cy"), r, r)
        }
        "ellipse" => ellipse(num(tag, "cx"), num(tag, "cy"), num(tag, "rx"), num(tag, "ry")),
        "rect" => {
            let (x, y, w, h) = (num(tag, "x"), num(tag, "y"), num(tag, "width"), num(tag, "height"));
            let r = num(tag, "rx").min(w / 2.0).min(h / 2.0);
            if r > 0.0 {
                format!(
                    "M{} {y} h{} a{r} {r} 0 0 1 {r} {r} v{} a{r} {r} 0 0 1 {} {r} h{} a{r} {r} 0 0 1 {} {} v{} a{r} {r} 0 0 1 {r} {} Z ",
                    x + r,
                    w - 2.0 * r,
                    h - 2.0 * r,
                    -r,
                    -(w - 2.0 * r),
                    -r,
                    -r,
                    -(h - 2.0 * r),
                    -r
                )
            } else {
                format!("M{x} {y} h{w} v{h} h{} Z ", -w)
            }
        }
        "line" => format!("M{} {} L{} {} ", num(tag, "x1"), num(tag, "y1"), num(tag, "x2"), num(tag, "y2")),
        "polyline" | "polygon" => {
            let pts = attr(tag, "points")?;
            let mut out = format!("M{pts} ");
            if name == "polygon" {
                out.push_str("Z ");
            }
            out
        }
        _ => return None,
    })
}

/// Orbit's icon symbols (`<symbol id="i-…">` in the interface), as path data.
pub(crate) fn symbol(name: &str) -> Option<&'static str> {
    static SYMBOLS: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
    SYMBOLS
        .get_or_init(|| {
            let mut map = HashMap::new();
            let html = String::from_utf8_lossy(crate::assets::INTERNAL_HTML);
            let mut rest = html.as_ref();
            while let Some(i) = rest.find("<symbol id=\"i-") {
                rest = &rest[i + 14..];
                let Some(q) = rest.find('"') else { break };
                let id = rest[..q].to_string();
                let Some(end) = rest.find("</symbol>") else { break };
                // only the 24×24 line icons; logos are drawn from the frame's own paths
                let open_tag = &rest[..rest.find('>').unwrap_or(0)];
                if !open_tag.contains("viewBox=\"0 0 24 24\"") {
                    rest = &rest[end..];
                    continue;
                }
                let body = &rest[..end];
                let mut d = String::new();
                for part in body.split('<').skip(1) {
                    if part.starts_with('/') {
                        continue;
                    }
                    if let Some(p) = shape_path(&format!("<{part}")) {
                        d.push_str(&p);
                    }
                }
                if !d.is_empty() {
                    map.entry(id).or_insert_with(|| &*Box::leak(d.into_boxed_str()));
                }
                rest = &rest[end..];
            }
            map
        })
        .get(name)
        .copied()
        .or_else(|| Some(crate::frame30::icon_source(name)).filter(|d| !d.is_empty()))
}

/* ------------------------------------------------------------------- items */

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Row,
    Zoom,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub icon: &'static str,
    pub label: String,
    pub key: &'static str,
    pub actions: Vec<(&'static str, Value)>,
    pub enabled: bool,
    pub divider: bool,
    pub kind: Kind,
}

fn row(icon: &'static str, label: &str, key: &'static str, action: &'static str, value: Value) -> Item {
    Item { icon, label: label.into(), key, actions: vec![(action, value)], enabled: true, divider: false, kind: Kind::Row }
}

/// A bookmarks folder of the bar (or the bar's overflow): its folders and links.
pub fn bookmark_folder_items(lang: &str, path: &str, items: &[Value], overflow: bool) -> Vec<Item> {
    let mut out = Vec::new();
    if path.contains('/') {
        let parent = path.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
        let mut back = row("back", &parent.replace('/', " › "), "", "bm22-folder", json!({"path": parent}));
        back.divider = false;
        out.push(back);
    }
    let mut links = 0;
    for (i, item) in items.iter().enumerate() {
        let title = item["title"].as_str().filter(|t| !t.trim().is_empty()).or(item["url"].as_str()).unwrap_or("");
        let label: String = if title.chars().count() > 60 { title.chars().take(59).collect::<String>() + "…" } else { title.to_string() };
        let mut r = if item["kind"] == "folder" {
            row("folder", &format!("{label} ({})", item["count"].as_u64().unwrap_or(0)), "", "bm22-folder", json!({"path": item["path"]}))
        } else {
            links += 1;
            row("globe", &label, "", "bm22-open", json!({"url": item["url"], "mode": "current"}))
        };
        r.divider = i == 0 && path.contains('/');
        out.push(r);
    }
    if items.is_empty() {
        let mut none = row("folder", &tr(lang, "Ten folder jest pusty."), "", "app-close", Value::Null);
        none.enabled = false;
        out.push(none);
    }
    if links > 1 && !overflow {
        let mut all = row("tabs", &format!("{} ({})", tr(lang, "Otwórz wszystkie"), links.min(20)), "", "bm22-open-all", json!(path));
        all.divider = true;
        out.push(all);
    }
    out
}

/// The bookmarks bar's right-click menu. Renaming, a new folder and deleting
/// a folder ask in a small native page (`orbit://bookmark-menu#…`).
pub fn bookmark_ctx_items(lang: &str, ctx: &Value, bar_shown: bool) -> Vec<Item> {
    let mut out = Vec::new();
    let url = &ctx["url"];
    match ctx["kind"].as_str() {
        Some("link") => {
            out.push(row("tabs", &tr(lang, "Otwórz w nowej karcie"), "", "bm22-open", json!({"url": url, "mode": "tab"})));
            out.push(row("external", &tr(lang, "Otwórz w tle"), "", "bm22-open", json!({"url": url, "mode": "background"})));
            out.push(row("eye-off", &tr(lang, "Otwórz w oknie prywatnym"), "", "bm22-open", json!({"url": url, "mode": "private"})));
            let mut peek = row("eye", &tr(lang, "Podgląd linku"), "", "app-close", Value::Null);
            peek.actions.push(("peek-link", url.clone()));
            out.push(peek);
            let mut edit = row("settings", &tr(lang, "Edytuj…"), "", "bm22-edit", url.clone());
            edit.divider = true;
            out.push(edit);
            out.push(row("copy", &tr(lang, "Kopiuj adres"), "", "bm22-copy", url.clone()));
            out.push(row("close", &tr(lang, "Usuń"), "", "bm22-delete", url.clone()));
        }
        Some("folder") => {
            out.push(row("tabs", &format!("{} ({})", tr(lang, "Otwórz wszystkie"), ctx["count"].as_u64().unwrap_or(0).min(20)), "", "bm22-open-all", ctx["path"].clone()));
            out.push(row("settings", &tr(lang, "Zmień nazwę…"), "", "navigate", json!("orbit://bookmark-menu#rename")));
            out.push(row("close", &tr(lang, "Usuń folder"), "", "navigate", json!("orbit://bookmark-menu#delete")));
        }
        _ => {}
    }
    let first_tail = out.len();
    if ctx["canAdd"] == true {
        out.push(row("star", &tr(lang, "Dodaj tę stronę"), "", "bm22-add-page", Value::Null));
        out.push(row("folder", &tr(lang, "Dodaj tę stronę do nowego folderu…"), "", "navigate", json!("orbit://bookmark-menu#new")));
    }
    out.push(row(if bar_shown { "check" } else { "" }, &tr(lang, "Pokaż pasek zakładek"), "Ctrl+Shift+B", "bm22-toggle-bar", Value::Null));
    out.push(row("book", &tr(lang, "Menedżer zakładek"), "", "navigate", json!("orbit://bookmarks")));
    if first_tail > 0 {
        out[first_tail].divider = true;
    }
    out
}

/// The tabs of a tab group (the "+N" button of a collapsed group).
pub fn group_items(state: &Value, group: u64) -> Vec<Item> {
    let lang = state["preferences"]["uiLanguage"].as_str().unwrap_or("en");
    let Some(g) = state["tools"]["groups"].as_array().and_then(|a| a.iter().find(|g| g["id"] == group)) else { return Vec::new() };
    let active = &state["activeId"];
    let mut out: Vec<Item> = state["tabs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|t| t["group"] == group)
        .filter_map(|t| {
            let id = t["id"].as_u64()?;
            let title = t["title"].as_str().filter(|s| !s.trim().is_empty()).or(t["url"].as_str()).unwrap_or("");
            let label: String = if title.chars().count() > 60 { title.chars().take(59).collect::<String>() + "…" } else { title.to_string() };
            Some(row(if t["id"] == *active { "check" } else { "globe" }, &label, "", "group-preview-select", json!(id)))
        })
        .collect();
    let first = state["tabs"].as_array().and_then(|a| a.iter().find(|t| t["group"] == group)).map(|t| t["id"].clone()).unwrap_or(Value::Null);
    let mut tail = Vec::new();
    if g["collapsed"].as_bool().unwrap_or(false) {
        tail.push(row("tabs", &tr(lang, "Rozwiń grupę"), "", "group-preview-expand", Value::Null));
    }
    tail.push(row("settings", &tr(lang, "Edytuj"), "", "group-open", json!({"id": group, "tabId": first})));
    if let Some(t) = tail.first_mut() {
        t.divider = !out.is_empty();
    }
    out.extend(tail);
    out
}

/// The profile menu: switch to another profile, manage or create one.
/// `profiles` is {currentId, items: [{id, name, avatar}], error}.
pub fn profile_items(lang: &str, profiles: &Value) -> Vec<Item> {
    let current = &profiles["currentId"];
    let mut out: Vec<Item> = profiles["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let id = p["id"].as_str()?;
            let name = p["name"].as_str().filter(|n| !n.trim().is_empty()).unwrap_or(id);
            let icon = crate::frame30::avatar_icon(p["avatar"].as_str().unwrap_or("orbit"));
            Some(if p["id"] == *current {
                row(icon, &format!("{name} · {}", tr(lang, "Ten profil")), "", "navigate", json!("orbit://profiles"))
            } else {
                row(icon, name, "", "profile-open", json!(id))
            })
        })
        .collect();
    let mut manage = row("settings", &tr(lang, "Zarządzaj profilami"), "", "navigate", json!("orbit://profiles"));
    manage.divider = !out.is_empty();
    out.push(manage);
    out.push(row("plus", &tr(lang, "Utwórz profil"), "", "navigate", json!("orbit://profiles#new")));
    if let Some(err) = profiles["error"].as_str().filter(|e| !e.is_empty()) {
        let mut e = row("info", &tr(lang, err), "", "noop", Value::Null);
        e.enabled = false;
        out.push(e);
    }
    out
}

/// The back/forward list of the active tab (right click on Back or Forward).
/// `nav` is {dir, items: [{id, url, title}]}.
pub fn nav_items(lang: &str, nav: &Value) -> Vec<Item> {
    let mut out: Vec<Item> = nav["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let id = e["id"].as_i64()?;
            let title = e["title"].as_str().filter(|t| !t.trim().is_empty()).or(e["url"].as_str())?;
            let label: String = if title.chars().count() > 70 { title.chars().take(69).collect::<String>() + "…" } else { title.to_string() };
            Some(row("globe", &label, "", "nav23-go", json!(id)))
        })
        .collect();
    let mut all = row("history", &tr(lang, "Pokaż pełną historię"), "", "navigate", json!("orbit://history"));
    all.divider = !out.is_empty();
    out.push(all);
    out
}

/// The main menu, in the same order and with the same actions as the web menu.
pub fn main_items(state: &Value) -> Vec<Item> {
    let lang = state["preferences"]["uiLanguage"].as_str().unwrap_or("en");
    let incognito = state["incognito"].as_bool().unwrap_or(false);
    let url = state["tabs"]
        .as_array()
        .and_then(|t| t.iter().find(|t| t["id"] == state["activeId"]))
        .and_then(|t| t["url"].as_str())
        .unwrap_or("");
    let web = url.starts_with("http:") || url.starts_with("https:");
    let nav = |icon, label, page: &str| row(icon, label, "", "navigate", json!(page));
    let none = Value::Null;
    // (item, hidden in incognito windows, starts a group)
    let all: Vec<(Item, bool, bool)> = vec![
        (row("orbit", "Profile Orbit", "", "profile-menu", none.clone()), true, false),
        (row("eye", "Nowa karta Incognito", "Ctrl+Shift+N", "new-private", none.clone()), true, true),
        (row("grid", "Nowa karta", "Ctrl+T", "new-tab", none.clone()), false, false),
        (row("history", "Przywróć zamkniętą kartę", "Ctrl+Shift+T", "reopen-tab", none.clone()), false, false),
        (row("tabs", "Nowe okno", "Ctrl+N", "new-window", none.clone()), false, false),
        (row("folder", "Otwórz plik…", "Ctrl+O", "open-file", none.clone()), false, false),
        (Item { key: "Ctrl+H", ..nav("history", "Historia", "orbit://history") }, true, true),
        (Item { key: "Ctrl+Shift+O", ..nav("star", "Zakładki", "orbit://bookmarks") }, true, false),
        (row("star", "Pokaż / ukryj pasek zakładek", "Ctrl+Shift+B", "bm22-toggle-bar", none.clone()), false, false),
        (Item { key: "Ctrl+J", ..nav("download", "Pobrane", "orbit://downloads") }, false, false),
        (nav("puzzle", "Rozszerzenia", "orbit://extensions"), true, false),
        (nav("arrow", "Importuj dane", "orbit://import"), true, false),
        (row("chat", "Orbit Known", "", "known-open", none.clone()), true, true),
        (Item { actions: vec![("app-close", Value::Null), ("pip", Value::Null)], enabled: web, ..row("external", "Obraz w obrazie", "", "pip", none.clone()) }, false, false),
        (row("search", "Znajdź na stronie", "Ctrl+F", "find", none.clone()), false, false),
        (row("book", "Tryb czytania", "F9", "reader", none.clone()), false, false),
        (row("copy", "Kopiuj adres strony", "", "copy-url", none.clone()), false, false),
        (nav("edit", "Zakreślenia", "orbit://highlights"), false, true),
        (nav("sparkle", "Osiągnięcia", "orbit://achievements"), false, false),
        (nav("wrapped29", "Orbit Wrapped", "orbit://wrapped"), false, false),
        (nav("mail29", "Maskowane e-maile", "orbit://emails"), false, false),
        (nav("qr", "Połącz telefon", "orbit://phone"), false, false),
        (row("tabs", "Szukaj w kartach", "Ctrl+Shift+A", "tab-search", none.clone()), false, true),
        (row("split", "Podzielony widok", "", "split-picker", none.clone()), false, false),
        (row("camera", "Zrzut ekranu", "", "capture-start", none.clone()), false, false),
        (row("globe", "Tłumacz stronę", "", "translate-menu", none.clone()), false, false),
        (row("eye-off", "Tryb streamera", "", "streamer", none.clone()), false, false),
        (row("printer", "Drukuj…", "Ctrl+P", "print", none.clone()), false, false),
        (row("download", "Zapisz stronę jako…", "Ctrl+S", "save-page", none.clone()), false, false),
        (row("pipette", "Narzędzia twórcy", "", "devkit", none.clone()), false, true),
        (row("eye-off", "Ukryj element na stronie", "", "hide-element", none.clone()), false, false),
        (row("code", "Źródło strony", "Ctrl+U", "view-source", none.clone()), false, false),
        (row("code", "Narzędzia deweloperskie", "F12", "devtools", none.clone()), false, false),
        (row("pipette", "Zbadaj element", "", "inspect-element", none.clone()), false, false),
        (row("cursor", "Narzędzia i gesty", "", "tools", none.clone()), false, false),
        (nav("chart", "Statystyki ochrony", "orbit://stats"), false, false),
        (Item { kind: Kind::Zoom, actions: vec![], ..row("", "Powiększenie", "", "", none.clone()) }, false, true),
        (nav("control", "Orbit Control", "orbit://control"), false, true),
        (Item { key: "Ctrl+,", ..nav("settings", "Ustawienia", "orbit://settings") }, false, false),
        (nav("reload", "Aktualizacje Orbit", "orbit://updates"), false, false),
        (nav("info", "O przeglądarce", "orbit://about"), false, false),
        (row("close", "Zakończ", "", "close", none), false, true),
    ];
    let mut out = Vec::new();
    let mut group = false;
    for (mut item, normal_only, starts) in all {
        group |= starts;
        if normal_only && incognito {
            continue;
        }
        item.divider = group && !out.is_empty();
        group = false;
        item.label = tr(lang, &item.label);
        out.push(item);
    }
    out
}

/// The tab menu, with the same commands and rules as the web tab menu.
pub fn tab_items(state: &Value, id: u64) -> Vec<Item> {
    let lang = state["preferences"]["uiLanguage"].as_str().unwrap_or("en");
    let tabs = state["tabs"].as_array().cloned().unwrap_or_default();
    let Some(index) = tabs.iter().position(|t| t["id"].as_u64() == Some(id)) else { return Vec::new() };
    let t = &tabs[index];
    let b = |k: &str| t[k].as_bool().unwrap_or(false);
    let url = t["url"].as_str().unwrap_or("");
    let internal = url.starts_with("orbit:");
    let incognito = state["incognito"].as_bool().unwrap_or(false);
    let can_restore = state["canRestoreTab"].as_bool().unwrap_or(false);
    let commands: [(&str, &str, &'static str); 17] = [
        ("split", "Otwórz w podzielonym widoku", "split"),
        ("group", "Dodaj do grupy kart", "tabs"),
        ("private", "Otwórz w Incognito", "eye-off"),
        ("window", "Przenieś do nowego okna", "external"),
        ("new-right", "Nowa karta po prawej", "plus"),
        ("reload", "Odśwież kartę", "reload"),
        ("duplicate", "Duplikuj kartę", "copy"),
        ("pin", "Przypnij kartę", "pin"),
        ("mute", "Wycisz kartę", "mute"),
        ("freeze", "Zamroź stronę", "snow"),
        ("bookmark", "Dodaj do zakładek", "star"),
        ("move-left", "Przesuń w lewo", "back"),
        ("move-right", "Przesuń w prawo", "arrow"),
        ("close", "Zamknij kartę", "close"),
        ("close-right", "Zamknij karty po prawej", ""),
        ("close-others", "Zamknij pozostałe karty", ""),
        ("restore", "Przywróć zamkniętą kartę", "history"),
    ];
    let mut out = Vec::new();
    for (command, label, icon) in commands {
        if incognito && matches!(command, "bookmark" | "private") {
            continue;
        }
        let (mut command, mut label, mut icon) = (command, label, icon);
        if command == "pin" && b("pinned") {
            label = "Odepnij kartę";
        }
        if command == "mute" && b("muted") {
            label = "Włącz dźwięk karty";
            icon = "volume";
        }
        if command == "freeze" && b("frozen") {
            command = "thaw";
            label = "Odmroź stronę";
        }
        let enabled = !((command == "freeze" && (b("loading") || b("freezePending") || b("protected") || internal))
            || ((command == "bookmark" || command == "window") && internal)
            || (command == "restore" && !can_restore)
            || (command == "move-left" && index == 0)
            || (command == "move-right" && index + 1 == tabs.len()));
        out.push(Item {
            icon,
            label: tr(lang, label),
            key: "",
            actions: vec![("tab-command", json!({"id": id, "command": command}))],
            enabled,
            divider: matches!(command, "pin" | "bookmark" | "close" | "restore"),
            kind: Kind::Row,
        });
    }
    out
}

/* ------------------------------------------------------------------ window */

const CLASS: windows::core::PCWSTR = w!("OrbitMenu30");
pub(crate) const PAD: f32 = 6.0;
const ROW: f32 = 32.0;
const ZOOM_ROW: f32 = 38.0;
const GAP: f32 = 9.0;

struct Menu {
    hwnd: HWND,
    proxy: EventLoopProxy<Event>,
    kind: &'static str,
    items: Vec<Item>,
    tops: Vec<f32>,
    content_h: f32,
    width: f32,
    view_h: f32,
    scroll: f32,
    scale: f32,
    dark: bool,
    accent: (u8, u8, u8),
    zoom: i64,
    hover: Option<usize>,
    part: Option<u8>,
    tracking: bool,
    factory: ID2D1Factory,
    rt: Option<ID2D1HwndRenderTarget>,
    stroke: Option<ID2D1StrokeStyle>,
    font: Option<IDWriteTextFormat>,
    key_font: Option<IDWriteTextFormat>,
    icons: HashMap<&'static str, Option<ID2D1PathGeometry>>,
}

thread_local! {
    static MENU: RefCell<Option<Menu>> = const { RefCell::new(None) };
    static CLOSED: Cell<Option<(&'static str, Instant)>> = const { Cell::new(None) };
}

fn item_h(item: &Item) -> f32 {
    if item.kind == Kind::Zoom { ZOOM_ROW } else { ROW }
}

fn layout(items: &[Item]) -> (Vec<f32>, f32) {
    let mut y = PAD;
    let mut tops = Vec::with_capacity(items.len());
    for item in items {
        if item.divider {
            y += GAP;
        }
        tops.push(y);
        y += item_h(item);
    }
    (tops, y + PAD)
}

/// The zoom row's buttons: minus, value (reset), plus, full screen.
fn zoom_parts(width: f32, top: f32) -> [(f32, f32, f32, f32); 4] {
    let y = top + (ZOOM_ROW - 28.0) / 2.0;
    let right = width - 12.0;
    let fs = (right - 28.0, y, 28.0, 28.0);
    let plus = (fs.0 - 34.0, y, 28.0, 28.0);
    let value = (plus.0 - 54.0, y, 52.0, 28.0);
    let minus = (value.0 - 30.0, y, 28.0, 28.0);
    [minus, value, plus, fs]
}

fn inside(r: (f32, f32, f32, f32), x: f32, y: f32) -> bool {
    x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3
}

pub(crate) fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

impl Menu {
    fn hit(&self, x: f32, y: f32) -> Option<(usize, Option<u8>)> {
        let y = y + self.scroll;
        let i = self.tops.iter().enumerate().rev().find(|(i, top)| y >= **top && y < **top + item_h(&self.items[*i]))?.0;
        let item = &self.items[i];
        if item.kind == Kind::Zoom {
            let part = zoom_parts(self.width, self.tops[i]).iter().position(|r| inside(*r, x, y)).map(|p| p as u8);
            return Some((i, part));
        }
        Some((i, None))
    }

    fn selectable(&self, i: usize) -> bool {
        self.items.get(i).is_some_and(|it| it.enabled && it.kind == Kind::Row)
    }

    fn move_hover(&mut self, step: isize) {
        let n = self.items.len() as isize;
        if n == 0 {
            return;
        }
        let mut i = self.hover.map(|h| h as isize).unwrap_or(if step > 0 { -1 } else { n });
        for _ in 0..n {
            i = (i + step).rem_euclid(n);
            if self.selectable(i as usize) {
                self.hover = Some(i as usize);
                self.part = None;
                self.reveal(i as usize);
                return;
            }
        }
    }

    fn reveal(&mut self, i: usize) {
        let top = self.tops[i];
        let bottom = top + item_h(&self.items[i]);
        if top - PAD < self.scroll {
            self.scroll = (top - PAD).max(0.0);
        } else if bottom + PAD > self.scroll + self.view_h {
            self.scroll = bottom + PAD - self.view_h;
        }
    }

    /// What choosing the hovered entry does: (actions, close the menu).
    fn choose(&self) -> Option<(Vec<(&'static str, Value)>, bool)> {
        let i = self.hover?;
        let item = &self.items[i];
        if !item.enabled {
            return None;
        }
        if item.kind == Kind::Zoom {
            let action = match self.part? {
                0 => "zoom-out",
                1 => "zoom-reset",
                2 => "zoom-in",
                _ => return Some((vec![("fullscreen", Value::Null)], true)),
            };
            return Some((vec![(action, Value::Null)], false));
        }
        Some((item.actions.clone(), true))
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
                let hp = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd: self.hwnd,
                    pixelSize: D2D_SIZE_U { width: (rc.right - rc.left).max(1) as u32, height: (rc.bottom - rc.top).max(1) as u32 },
                    presentOptions: D2D1_PRESENT_OPTIONS_NONE,
                };
                self.rt = self.factory.CreateHwndRenderTarget(&props, &hp).ok();
            }
        }
        let rt = self.rt.clone()?;
        let dpi = 96.0 * self.scale;
        unsafe { rt.SetDpi(dpi, dpi) };
        Some(rt)
    }

    fn icon(&mut self, name: &'static str) -> Option<ID2D1PathGeometry> {
        if name.is_empty() {
            return None;
        }
        if !self.icons.contains_key(name) {
            let geo = symbol(name).and_then(|d| build_path(&self.factory, d));
            self.icons.insert(name, geo);
        }
        self.icons.get(name).cloned().flatten()
    }

    fn paint(&mut self) {
        let Some(rt) = self.target() else { return };
        let (bg, hover, text, muted, line) = if self.dark {
            (rgb(0x24, 0x26, 0x2b), rgb(0x33, 0x36, 0x3e), rgb(0xe6, 0xe9, 0xf0), rgb(0x8d, 0x94, 0xa1), rgb(0x3a, 0x3d, 0x45))
        } else {
            (rgb(0xff, 0xff, 0xff), rgb(0xec, 0xef, 0xf5), rgb(0x27, 0x2c, 0x38), rgb(0x86, 0x8f, 0xa1), rgb(0xdd, 0xe1, 0xe8))
        };
        let accent = rgb(self.accent.0, self.accent.1, self.accent.2);
        unsafe {
            rt.BeginDraw();
            rt.Clear(Some(&bg));
            let brush = |c| rt.CreateSolidColorBrush(&c, None).ok();
            let (Some(text_b), Some(muted_b), Some(hover_b), Some(line_b), Some(accent_b)) = (brush(text), brush(muted), brush(hover), brush(line), brush(accent)) else {
                let _ = rt.EndDraw(None, None);
                return;
            };
            rt.SetTransform(&Matrix3x2::translation(0.0, -self.scroll));
            let items = self.items.clone();
            for (i, item) in items.iter().enumerate() {
                let top = self.tops[i];
                if top + item_h(item) < self.scroll || top > self.scroll + self.view_h {
                    continue;
                }
                if item.divider {
                    rt.FillRectangle(&rect(12.0, top - GAP / 2.0 - 0.5, self.width - 24.0, 1.0), &line_b);
                }
                let fg = if item.enabled { &text_b } else { &muted_b };
                if item.kind == Kind::Zoom {
                    if let Some(f) = &self.font {
                        rt.DrawText(&wide(&item.label), f, &rect(42.0, top, zoom_parts(self.width, top)[0].0 - 48.0, ZOOM_ROW), &text_b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                    }
                    let parts = zoom_parts(self.width, top);
                    for (p, r) in parts.iter().enumerate() {
                        if self.hover == Some(i) && self.part == Some(p as u8) {
                            let rr = D2D1_ROUNDED_RECT { rect: rect(r.0, r.1, r.2, r.3), radiusX: 6.0, radiusY: 6.0 };
                            rt.FillRoundedRectangle(&rr, &hover_b);
                        }
                        let label = match p {
                            0 => "−".to_string(),
                            1 => format!("{}%", self.zoom),
                            2 => "+".to_string(),
                            _ => "⛶".to_string(),
                        };
                        if let Some(f) = &self.key_font {
                            let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                            rt.DrawText(&wide(&label), f, &rect(r.0, r.1, r.2, r.3), if p == 1 { &accent_b } else { &text_b }, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                            let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING);
                        }
                    }
                    continue;
                }
                if self.hover == Some(i) && item.enabled {
                    let rr = D2D1_ROUNDED_RECT { rect: rect(PAD, top, self.width - 2.0 * PAD, ROW), radiusX: 7.0, radiusY: 7.0 };
                    rt.FillRoundedRectangle(&rr, &hover_b);
                }
                if let Some(geo) = self.icon(item.icon) {
                    let size = 16.0;
                    let m = Matrix3x2::scale(size / 24.0, size / 24.0) * Matrix3x2::translation(15.0, top + (ROW - size) / 2.0 - self.scroll);
                    rt.SetTransform(&m);
                    rt.DrawGeometry(&geo, if item.enabled { &text_b } else { &muted_b }, 1.9, self.stroke.as_ref());
                    rt.SetTransform(&Matrix3x2::translation(0.0, -self.scroll));
                }
                let key_w = if item.key.is_empty() { 0.0 } else { 96.0 };
                if let Some(f) = &self.font {
                    rt.DrawText(&wide(&item.label), f, &rect(42.0, top, self.width - 54.0 - key_w, ROW), fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
                if !item.key.is_empty() {
                    if let Some(f) = &self.key_font {
                        rt.DrawText(&wide(item.key), f, &rect(self.width - 14.0 - key_w, top, key_w, ROW), &muted_b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                    }
                }
            }
            rt.SetTransform(&Matrix3x2::identity());
            // scroll hint and border
            if self.content_h > self.view_h + 1.0 {
                let frac = self.view_h / self.content_h;
                let h = (self.view_h * frac).max(24.0);
                let y = (self.view_h - h) * (self.scroll / (self.content_h - self.view_h));
                let rr = D2D1_ROUNDED_RECT { rect: rect(self.width - 5.0, y + 2.0, 3.0, h - 4.0), radiusX: 1.5, radiusY: 1.5 };
                rt.FillRoundedRectangle(&rr, &line_b);
            }
            rt.DrawRectangle(&rect(0.5, 0.5, self.width - 1.0, self.view_h - 1.0), &line_b, 1.0, None);
            if rt.EndDraw(None, None).is_err() {
                self.rt = None;
            }
        }
    }
}

pub fn is_open() -> bool {
    MENU.with(|m| m.try_borrow().map(|m| m.is_some()).unwrap_or(true))
}

/// Whether a menu of this kind closed a moment ago — a click on the button
/// that opened it closes it (by taking activation) and must not reopen it.
/// A menu that replaces itself (a folder opened inside the folder menu) may open again at once.
pub fn forget_closed() {
    CLOSED.with(|c| c.set(None));
}

fn just_closed(kind: &str) -> bool {
    CLOSED.with(|c| c.get()).is_some_and(|(k, t)| k == kind && t.elapsed() < Duration::from_millis(350))
}

pub struct Open<'a> {
    pub owner: HWND,
    pub proxy: EventLoopProxy<Event>,
    pub kind: &'static str,
    pub items: Vec<Item>,
    /// Screen position in device pixels: the anchor point.
    pub x: i32,
    pub y: i32,
    /// Grow to the left of the anchor (the main menu sits at the right edge).
    pub align_right: bool,
    pub width: f32,
    pub scale: f32,
    pub state: &'a Value,
}

/// Opens a menu; an open menu of the same kind closes instead.
pub fn open(o: Open) -> bool {
    let same = MENU.with(|m| m.try_borrow().ok().and_then(|m| m.as_ref().map(|m| m.kind == o.kind)));
    if same.is_some() {
        close();
        if same == Some(true) {
            return false;
        }
    }
    if just_closed(o.kind) || o.items.is_empty() {
        return false;
    }
    unsafe {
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
        let (tops, content_h) = layout(&o.items);
        let scale = o.scale.max(0.5);
        // fit the screen the anchor is on
        let monitor = MonitorFromPoint(POINT { x: o.x, y: o.y }, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut info);
        let work = info.rcWork;
        let w_px = (o.width * scale).round() as i32;
        let max_h = (work.bottom - work.top - 16).max(100);
        let mut h_px = ((content_h * scale).round() as i32).min(max_h);
        let mut x = if o.align_right { o.x - w_px } else { o.x };
        x = x.clamp(work.left + 4, (work.right - w_px - 4).max(work.left));
        let mut y = o.y;
        if y + h_px > work.bottom - 8 {
            // open upwards when there is more room above
            if o.y - work.top > work.bottom - o.y {
                y = (o.y - h_px).max(work.top + 8);
                h_px = h_px.min(o.y - work.top - 8);
            } else {
                h_px = work.bottom - 8 - y;
            }
        }
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            CLASS,
            w!("Orbit menu"),
            WS_POPUP,
            x,
            y,
            w_px,
            h_px,
            Some(o.owner),
            None,
            Some(module.into()),
            None,
        ) else {
            return false;
        };
        let corner = DWMWCP_ROUNDSMALL;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as _, std::mem::size_of_val(&corner) as u32);
        let Ok(factory) = D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) else {
            let _ = DestroyWindow(hwnd);
            return false;
        };
        let dwrite = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED).ok();
        let font = |size: f32, align: DWRITE_TEXT_ALIGNMENT| -> Option<IDWriteTextFormat> {
            let dw = dwrite.as_ref()?;
            let f = dw.CreateTextFormat(w!("Segoe UI"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("")).ok()?;
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = f.SetTextAlignment(align);
            if let Ok(sign) = dw.CreateEllipsisTrimmingSign(&f) {
                let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
                let _ = f.SetTrimming(&trimming, &sign);
            }
            Some(f)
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
        let s = o.state;
        let menu = Menu {
            hwnd,
            proxy: o.proxy,
            kind: o.kind,
            items: o.items,
            tops,
            content_h,
            width: o.width,
            view_h: h_px as f32 / scale,
            scroll: 0.0,
            scale,
            dark: s["dark"].as_bool().unwrap_or(true) || s["incognito"].as_bool().unwrap_or(false),
            accent: accent_of(s["preferences"]["accent"].as_str().unwrap_or("blue")),
            zoom: s["zoom"].as_i64().unwrap_or(100),
            hover: None,
            part: None,
            tracking: false,
            factory,
            rt: None,
            stroke,
            font: font(13.0, DWRITE_TEXT_ALIGNMENT_LEADING),
            key_font: font(11.5, DWRITE_TEXT_ALIGNMENT_TRAILING),
            icons: HashMap::new(),
        };
        write_test_rows(Some(&menu));
        MENU.with(|m| *m.borrow_mut() = Some(menu));
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = crate::foreground30(hwnd);
        let _ = SetFocus(Some(hwnd));
        true
    }
}

/// End-to-end tests click menus with window messages; with a test profile
/// the open menu's rows are written next to it in device pixels.
fn write_test_rows(menu: Option<&Menu>) {
    let Some(dir) = std::env::var_os("ORBIT_TEST_DATA") else { return };
    let path = std::path::PathBuf::from(dir).join("menu30.json");
    let Some(m) = menu else {
        let _ = std::fs::remove_file(path);
        return;
    };
    let rows: Vec<Value> = m
        .items
        .iter()
        .zip(&m.tops)
        .map(|(i, top)| json!({"label": i.label, "enabled": i.enabled, "y": (top + item_h(i) / 2.0) * m.scale, "x": 60.0 * m.scale, "zoom": i.kind == Kind::Zoom}))
        .collect();
    let _ = std::fs::write(path, json!({"kind": m.kind, "hwnd": m.hwnd.0 as usize, "rows": rows}).to_string());
}

/// Closes the open menu, if any.
pub fn close() {
    let taken = MENU.with(|m| m.try_borrow_mut().ok().and_then(|mut m| m.take()));
    if let Some(menu) = taken {
        CLOSED.with(|c| c.set(Some((menu.kind, Instant::now()))));
        write_test_rows(None);
        unsafe {
            let _ = DestroyWindow(menu.hwnd);
        }
    }
}

/// Keeps the zoom row in step with the page.
pub fn sync(state: &Value) {
    let hwnd = MENU.with(|m| {
        let mut m = m.try_borrow_mut().ok()?;
        let menu = m.as_mut()?;
        let zoom = state["zoom"].as_i64()?;
        (zoom != menu.zoom).then(|| {
            menu.zoom = zoom;
            menu.hwnd
        })
    });
    if let Some(hwnd) = hwnd {
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

thread_local! {
    /// Where the back/forward list opens (screen pixels).
    static NAV_AT: std::cell::Cell<Option<(i32, i32)>> = const { std::cell::Cell::new(None) };
}

/// For tests: the open menu's kind and labels.
pub fn snapshot() -> Option<(String, Vec<String>, isize)> {
    MENU.with(|m| m.try_borrow().ok().and_then(|m| m.as_ref().map(|m| (m.kind.to_string(), m.items.iter().map(|i| i.label.clone()).collect(), m.hwnd.0 as isize))))
}

fn send_all(proxy: &EventLoopProxy<Event>, actions: Vec<(&'static str, Value)>) {
    for (action, value) in actions {
        let _ = proxy.send_event(Event::ShortcutValue(action.into(), value));
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        let pos = || {
            let x = (lparam.0 & 0xffff) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32;
            (x, y)
        };
        // run one step with the menu borrowed; anything that can call back
        // into this window procedure happens after the borrow ends
        let with = |f: &mut dyn FnMut(&mut Menu) -> Option<(Vec<(&'static str, Value)>, bool)>| -> Option<(EventLoopProxy<Event>, Vec<(&'static str, Value)>, bool)> {
            MENU.with(|m| {
                let mut m = m.try_borrow_mut().ok()?;
                let menu = m.as_mut().filter(|m| m.hwnd == hwnd)?;
                let (actions, close) = f(menu)?;
                Some((menu.proxy.clone(), actions, close))
            })
        };
        let finish = |r: Option<(EventLoopProxy<Event>, Vec<(&'static str, Value)>, bool)>| {
            if let Some((proxy, actions, shut)) = r {
                if shut {
                    close();
                }
                send_all(&proxy, actions);
            }
        };
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                with(&mut |m| {
                    m.paint();
                    None
                });
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_MOUSEACTIVATE => LRESULT(MA_ACTIVATE as isize),
            WM_MOUSEMOVE => {
                let (x, y) = pos();
                with(&mut |m| {
                    if !m.tracking {
                        let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut t);
                        m.tracking = true;
                    }
                    let s = m.scale;
                    let hit = m.hit(x / s, y / s);
                    let (hover, part) = (hit.map(|h| h.0), hit.and_then(|h| h.1));
                    if (hover, part) != (m.hover, m.part) {
                        m.hover = hover;
                        m.part = part;
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                    None
                });
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                with(&mut |m| {
                    m.tracking = false;
                    m.hover = None;
                    m.part = None;
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    None
                });
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let (x, y) = pos();
                let r = with(&mut |m| {
                    let s = m.scale;
                    let hit = m.hit(x / s, y / s)?;
                    m.hover = Some(hit.0);
                    m.part = hit.1;
                    m.choose()
                });
                finish(r);
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) & 0xffff) as i16 as f32;
                with(&mut |m| {
                    let max = (m.content_h - m.view_h).max(0.0);
                    m.scroll = (m.scroll - delta / 120.0 * ROW * 2.0).clamp(0.0, max);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    None
                });
                LRESULT(0)
            }
            WM_KEYDOWN => {
                let key = VIRTUAL_KEY(wparam.0 as u16);
                let r = with(&mut |m| {
                    match key {
                        VK_DOWN => m.move_hover(1),
                        VK_UP => m.move_hover(-1),
                        VK_HOME => {
                            m.hover = None;
                            m.move_hover(1)
                        }
                        VK_END => {
                            m.hover = None;
                            m.move_hover(-1)
                        }
                        VK_RETURN | VK_SPACE => return m.choose(),
                        VK_ESCAPE | VK_MENU => return Some((vec![], true)),
                        _ => return None,
                    }
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    None
                });
                finish(r);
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
                let mine = MENU.with(|m| m.try_borrow().ok().and_then(|m| m.as_ref().map(|m| m.hwnd == hwnd))).unwrap_or(false);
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
    /// Native menus come with the native frame setting.
    pub(crate) fn menus30(&self) -> bool {
        self.store.preferences.native_frame
    }

    pub(crate) fn root30(&self) -> HWND {
        use wry::WebViewExtWindows;
        unsafe { GetAncestor(self.chrome.hwnd(), GA_ROOT) }
    }

    /// A point given in interface pixels (relative to the window), on screen.
    pub(crate) fn screen30(&self, x: f64, y: f64) -> (i32, i32) {
        let s = self.window.scale_factor() * self.css23();
        let mut p = POINT { x: (x * s).round() as i32, y: (y * s).round() as i32 };
        unsafe {
            let _ = ClientToScreen(self.root30(), &mut p);
        }
        (p.x, p.y)
    }

    fn scale30(&self) -> f32 {
        (self.window.scale_factor() * self.css23()) as f32
    }

    pub(crate) fn main_menu30(&mut self, value: &Value) {
        if is_open() && snapshot().is_some_and(|s| s.0 == "main") {
            close();
            return;
        }
        self.close_app();
        let (x, y) = match (value["x"].as_f64(), value["y"].as_f64()) {
            (Some(x), Some(y)) => self.screen30(x, y),
            _ => {
                let metrics = self.metrics16();
                let width = self.window.inner_size().width as f64 / (self.window.scale_factor() * self.css23());
                self.screen30(width - 8.0, metrics["tabs"].as_f64().unwrap_or(44.0) + metrics["toolbar"].as_f64().unwrap_or(48.0))
            }
        };
        let state = self.shell_state();
        open(Open {
            owner: self.root30(),
            proxy: self.proxy.clone(),
            kind: "main",
            items: main_items(&state),
            x,
            y,
            align_right: true,
            width: 300.0,
            scale: self.scale30(),
            state: &state,
        });
    }

    /// The tabs of a collapsed group, under its "+N" button.
    pub(crate) fn group_menu30(&mut self, value: &Value) {
        let Some(id) = value["id"].as_u64() else { return };
        if is_open() && snapshot().is_some_and(|s| s.0 == "group") {
            close();
            return;
        }
        self.close_app();
        let (x, y) = self.screen30(value["x"].as_f64().unwrap_or(60.0), value["y"].as_f64().unwrap_or(44.0));
        let state = self.shell_state();
        open(Open {
            owner: self.root30(),
            proxy: self.proxy.clone(),
            kind: "group",
            items: group_items(&state, id),
            x,
            y,
            align_right: false,
            width: 280.0,
            scale: self.scale30(),
            state: &state,
        });
    }

    /// Opens a menu of `items` at a screen point (device pixels).
    pub(crate) fn menu_at30(&mut self, kind: &'static str, items: Vec<Item>, x: i32, y: i32, width: f32) {
        let state = self.shell_state();
        open(Open { owner: self.root30(), proxy: self.proxy.clone(), kind, items, x, y, align_right: false, width, scale: self.scale30(), state: &state });
    }

    /// The profile menu under the frame's profile button.
    pub(crate) fn profile_menu30(&mut self, value: &Value) {
        if is_open() && snapshot().is_some_and(|s| s.0 == "profile") {
            close();
            return;
        }
        self.close_app();
        let (x, y) = match (value["x"].as_f64(), value["y"].as_f64()) {
            (Some(x), Some(y)) => self.screen30(x, y),
            _ => {
                let metrics = self.metrics16();
                let width = self.window.inner_size().width as f64 / (self.window.scale_factor() * self.css23());
                self.screen30(width - 8.0, metrics["tabs"].as_f64().unwrap_or(44.0) + metrics["toolbar"].as_f64().unwrap_or(48.0))
            }
        };
        let state = self.shell_state();
        open(Open {
            owner: self.root30(),
            proxy: self.proxy.clone(),
            kind: "profile",
            items: profile_items(&self.store.preferences.ui_language, &state["profiles"]),
            x,
            y,
            align_right: true,
            width: 280.0,
            scale: self.scale30(),
            state: &state,
        });
    }

    /// Opens the back/forward list under the button that was right-clicked.
    pub(crate) fn nav_menu30(&mut self, nav: &Value) {
        let Some((x, y)) = NAV_AT.with(|c| c.get()) else { return };
        self.close_app();
        let state = self.shell_state();
        open(Open {
            owner: self.root30(),
            proxy: self.proxy.clone(),
            kind: "nav",
            items: nav_items(&self.store.preferences.ui_language, nav),
            x,
            y,
            align_right: false,
            width: 320.0,
            scale: self.scale30(),
            state: &state,
        });
    }

    /// Remembers where the back/forward list should open, from the frame's anchor.
    pub(crate) fn nav_anchor30(&self, value: &Value) {
        let at = match (value["x"].as_f64(), value["y"].as_f64()) {
            (Some(x), Some(y)) => Some(self.screen30(x, y)),
            _ => None,
        };
        NAV_AT.with(|c| c.set(at));
    }

    pub(crate) fn tab_menu30(&mut self, value: &Value) {
        let id = value["id"].as_u64().unwrap_or(self.active);
        if !self.tabs.iter().any(|t| t.id == id) {
            return;
        }
        self.close_app();
        self.context_tab = id;
        let (x, y) = self.screen30(value["x"].as_f64().unwrap_or(70.0), value["y"].as_f64().unwrap_or(44.0));
        let state = self.shell_state();
        open(Open {
            owner: self.root30(),
            proxy: self.proxy.clone(),
            kind: "tab",
            items: tab_items(&state, id),
            x,
            y,
            align_right: false,
            width: 264.0,
            scale: self.scale30(),
            state: &state,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_list_shows_member_tabs() {
        let s = json!({"activeId": 2, "preferences": {"uiLanguage": "pl"},
            "tools": {"groups": [{"id": 7, "name": "Praca", "color": "rose", "collapsed": true}]},
            "tabs": [{"id": 1, "title": "Poza", "url": "https://a.test/"}, {"id": 2, "title": "Poczta", "url": "https://b.test/", "group": 7}, {"id": 3, "title": "", "url": "https://c.test/", "group": 7}]});
        let items = group_items(&s, 7);
        assert_eq!(items.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(), vec!["Poczta", "https://c.test/", "Rozwiń grupę", "Edytuj"]);
        assert_eq!((items[0].icon, items[1].icon), ("check", "globe"));
        assert_eq!(items[1].actions[0], ("group-preview-select", json!(3)));
        assert_eq!(items[3].actions[0], ("group-open", json!({"id": 7, "tabId": 2})));
        assert!(items[2].divider);
        assert!(group_items(&s, 99).is_empty());
    }

    #[test]
    fn profile_menu_switches_profiles() {
        let p = json!({"currentId": "a", "items": [{"id": "a", "name": "Dom", "avatar": "leaf"}, {"id": "b", "name": "Praca", "avatar": "nope"}], "error": null});
        let items = profile_items("pl", &p);
        assert_eq!(items.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(), vec!["Dom · Ten profil", "Praca", "Zarządzaj profilami", "Utwórz profil"]);
        assert_eq!((items[0].icon, items[1].icon), ("leaf", "orbit"));
        assert_eq!(items[1].actions[0], ("profile-open", json!("b")));
        assert!(items[2].divider);
        assert_eq!(profile_items("de", &p)[3].label, "Profil erstellen");
        assert!(symbol("compass").is_some() && symbol("leaf").is_some());
    }

    #[test]
    fn nav_list_goes_to_entries() {
        let nav = json!({"dir": "back", "items": [{"id": 4, "url": "https://a.test/", "title": "A"}, {"id": 2, "url": "https://b.test/", "title": ""}]});
        let items = nav_items("en", &nav);
        assert_eq!(items.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(), vec!["A", "https://b.test/", "Show full history"]);
        assert_eq!(items[0].actions[0], ("nav23-go", json!(4)));
        assert!(items[2].divider && !items[0].divider);
        assert_eq!(nav_items("pl", &json!({})).len(), 1);
    }

    fn state(lang: &str, incognito: bool) -> Value {
        json!({
            "activeId": 2,
            "incognito": incognito,
            "canRestoreTab": false,
            "preferences": {"uiLanguage": lang},
            "tabs": [
                {"id": 1, "url": "orbit://newtab", "title": "Nowa karta"},
                {"id": 2, "url": "https://example.com/", "title": "Example", "pinned": true, "muted": true},
                {"id": 3, "url": "https://example.org/", "title": "Org", "frozen": true}
            ]
        })
    }

    #[test]
    fn relative_starts_become_absolute() {
        assert_eq!(absolute_start("12 3 2.8 5.7Z"), "M12 3l2.8 5.7Z");
        assert_eq!(absolute_start("6 13 5-5 3 3Z"), "M6 13l5-5 3 3Z");
        assert_eq!(absolute_start("3 3 18 18"), "M3 3l18 18");
        assert_eq!(absolute_start("-1.5.5h2"), "M-1.5.5h2");
    }

    #[test]
    fn every_menu_icon_is_an_orbit_symbol() {
        let mut items = main_items(&state("pl", false));
        for id in [1, 2, 3] {
            items.extend(tab_items(&state("pl", false), id));
        }
        let folder = [json!({"kind": "folder", "title": "Praca", "path": "Praca/Dział", "count": 2}), json!({"kind": "link", "title": "A", "url": "https://a.test"}), json!({"kind": "link", "title": "B", "url": "https://b.test"})];
        items.extend(bookmark_folder_items("pl", "Praca", &folder, false));
        items.extend(bookmark_folder_items("pl", "Praca/Dział", &[], false));
        for kind in ["link", "folder", "bar"] {
            items.extend(bookmark_ctx_items("pl", &json!({"kind": kind, "url": "https://a.test", "path": "Praca", "count": 2, "canAdd": true}), true));
        }
        for item in items {
            if item.kind == Kind::Row && !item.icon.is_empty() {
                let d = symbol(item.icon).unwrap_or_else(|| panic!("no symbol i-{}", item.icon));
                assert!(d.trim_start().starts_with(['M', 'm']), "{}: {d}", item.icon);
                assert!(d.chars().all(|c| c.is_ascii_alphanumeric() || " .,-".contains(c)), "{}: {d}", item.icon);
            }
        }
    }

    #[test]
    fn shapes_become_path_data() {
        assert_eq!(shape_path(r#"<path d="M1 2h3"/>"#).unwrap(), "M1 2h3 ");
        assert_eq!(shape_path(r#"<circle cx="12" cy="12" r="3"/>"#).unwrap(), "M9 12 a3 3 0 1 0 6 0 a3 3 0 1 0 -6 0 Z ");
        assert_eq!(shape_path(r#"<rect x="3" y="4" width="18" height="16"/>"#).unwrap(), "M3 4 h18 v16 h-18 Z ");
        assert!(shape_path(r#"<rect x="3" y="4" width="18" height="16" rx="2"/>"#).unwrap().contains("a2 2 0 0 1 2 2"));
        assert_eq!(shape_path(r#"<line x1="1" y1="2" x2="3" y2="4"/>"#).unwrap(), "M1 2 L3 4 ");
    }

    #[test]
    fn main_menu_is_translated_and_grouped() {
        let pl = main_items(&state("pl", false));
        let en = main_items(&state("en", false));
        assert_eq!(pl.len(), en.len());
        let find = |items: &[Item], action: &str| items.iter().find(|i| i.actions.iter().any(|a| a.0 == action)).cloned().unwrap();
        assert_eq!(find(&pl, "new-tab").label, "Nowa karta");
        assert_eq!(find(&en, "new-tab").label, "New tab");
        assert_eq!(find(&en, "close").label, "Exit");
        // every label has an English translation
        for (p, e) in pl.iter().zip(&en) {
            if !["Orbit Known", "Orbit Wrapped", "Orbit Control"].contains(&p.label.as_str()) {
                assert_ne!(p.label, e.label, "untranslated: {}", p.label);
            }
        }
        assert!(!pl[0].divider);
        assert!(find(&pl, "close").divider);
        assert_eq!(pl.iter().filter(|i| i.kind == Kind::Zoom).count(), 1);
        assert!(find(&pl, "pip").enabled, "picture in picture on a web page");
    }

    #[test]
    fn incognito_menu_hides_personal_entries() {
        let items = main_items(&state("pl", true));
        for action in ["profile-menu", "new-private", "known-open"] {
            assert!(!items.iter().any(|i| i.actions.first().is_some_and(|a| a.0 == action)), "{action}");
        }
        assert!(!items.iter().any(|i| i.actions.first().is_some_and(|a| a.1 == json!("orbit://history"))));
        let tab = tab_items(&state("pl", true), 2);
        assert!(!tab.iter().any(|i| i.actions[0].1["command"] == "bookmark" || i.actions[0].1["command"] == "private"));
    }

    #[test]
    fn tab_menu_follows_the_tab() {
        let s = state("pl", false);
        let cmd = |items: &[Item], c: &str| items.iter().find(|i| i.actions[0].1["command"] == c).cloned();
        let first = tab_items(&s, 1);
        assert!(!cmd(&first, "move-left").unwrap().enabled);
        assert!(!cmd(&first, "freeze").unwrap().enabled, "orbit pages cannot freeze");
        assert!(!cmd(&first, "bookmark").unwrap().enabled);
        assert!(!cmd(&first, "restore").unwrap().enabled);
        let second = tab_items(&s, 2);
        assert_eq!(cmd(&second, "pin").unwrap().label, "Odepnij kartę");
        assert_eq!(cmd(&second, "mute").unwrap().label, "Włącz dźwięk karty");
        assert_eq!(cmd(&second, "close").unwrap().actions[0].1, json!({"id": 2, "command": "close"}));
        let third = tab_items(&s, 3);
        assert!(cmd(&third, "thaw").is_some() && cmd(&third, "freeze").is_none());
        assert!(!cmd(&third, "move-right").unwrap().enabled);
        assert!(tab_items(&s, 99).is_empty());
    }

    #[test]
    fn zoom_row_buttons_and_hits() {
        let items = main_items(&state("pl", false));
        let (tops, h) = layout(&items);
        assert!(h > tops[tops.len() - 1]);
        let z = items.iter().position(|i| i.kind == Kind::Zoom).unwrap();
        let parts = zoom_parts(288.0, tops[z]);
        for w in parts.windows(2) {
            assert!(w[0].0 + w[0].2 <= w[1].0, "zoom buttons overlap");
        }
        assert!(parts[0].0 > 120.0, "room for the label");
    }
}
