//! Orbit 0.22: a Chrome-like bookmarks bar (folders, overflow, right-click
//! management), Google suggestions in the address bar (also shown over open
//! settings pages), a more useful page context menu and installing
//! extensions with the Chrome Web Store "Add to Chrome" button.
use super::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use webview2_com::{ContextMenuRequestedEventHandler, CustomItemSelectedEventHandler, Microsoft::Web::WebView2::Win32::*};
use windows::core::{Interface, HSTRING, PWSTR};

/// Popup webview used for address suggestions while a full panel (settings,
/// extensions…) occupies the single panel slot.
pub const OMNI_ID: u64 = 2_000_022;
pub const BAR_FOLDER: &str = "Pasek zakładek";
/// Names other browsers (and older Orbit imports) used for the bar root.
const BAR_ALIASES: [&str; 16] = [
    "Pasek zakładek", "Bookmarks bar", "Bookmarks Bar", "Bookmarks Toolbar", "Bar", "Barra de marcadores",
    "Lesezeichenleiste", "Панель закладок", "Pasek ulubionych", "Favorites bar", "Favourites bar", "toolbar",
    "Barra dei preferiti", "Barre de favoris", "Personal Toolbar", "Lesezeichen-Symbolleiste",
];
const MAX_BAR: usize = 200;
const MAX_OPEN_ALL: usize = 20;

#[derive(Default)]
pub struct Extra22 {
    pub(crate) omni: Option<WebView>,
    omni_shown: bool,
    /// Local suggestions (tabs, bookmarks, history) before Google rows are merged in.
    local: Vec<Value>,
    remote: Vec<Value>,
    remote_query: String,
    cache: HashMap<String, Vec<Value>>,
    generation: Arc<AtomicU64>,
    menu: Option<Value>,
    menu_anchor: [f64; 4],
    ctx: Option<Value>,
    ctx_at: (f64, f64),
}

/// Bookmark folder path relative to the bar, or None for bookmarks outside it.
pub fn bar_path(folder: &str) -> Option<String> {
    let folder = folder.trim();
    if folder.is_empty() {
        return Some(String::new());
    }
    let (head, rest) = folder.split_once('/').unwrap_or((folder, ""));
    BAR_ALIASES.iter().any(|a| a.eq_ignore_ascii_case(head.trim())).then(|| rest.trim_matches('/').to_string())
}

fn link(b: &Value) -> Value {
    json!({"kind":"link","title":b["title"],"url":b["url"]})
}

/// Top level of the bar in bookmark order: links and folder buttons.
pub fn bar_entries(bookmarks: &[Value]) -> Vec<Value> {
    let mut out = Vec::new();
    let mut folders: HashMap<String, usize> = HashMap::new();
    for b in bookmarks {
        let Some(rel) = bar_path(b["folder"].as_str().unwrap_or("")) else { continue };
        if rel.is_empty() {
            if out.len() < MAX_BAR {
                out.push(link(b));
            }
            continue;
        }
        let top = rel.split('/').next().unwrap_or("").to_string();
        match folders.get(&top) {
            Some(&i) => {
                let n = out[i]["count"].as_u64().unwrap_or(0) + 1;
                out[i]["count"] = json!(n);
            }
            None if out.len() < MAX_BAR => {
                folders.insert(top.clone(), out.len());
                out.push(json!({"kind":"folder","title":top,"path":top,"count":1}));
            }
            None => {}
        }
    }
    out
}

/// Contents of one bar folder: subfolders first in order of appearance, then links.
pub fn folder_entries(bookmarks: &[Value], path: &str) -> Vec<Value> {
    let mut subs: Vec<Value> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut links = Vec::new();
    let prefix = format!("{path}/");
    for b in bookmarks {
        let Some(rel) = bar_path(b["folder"].as_str().unwrap_or("")) else { continue };
        if rel == path {
            links.push(link(b));
        } else if let Some(rest) = rel.strip_prefix(&prefix) {
            let name = rest.split('/').next().unwrap_or("").to_string();
            match seen.get(&name) {
                Some(&i) => {
                    let n = subs[i]["count"].as_u64().unwrap_or(0) + 1;
                    subs[i]["count"] = json!(n);
                }
                None => {
                    seen.insert(name.clone(), subs.len());
                    subs.push(json!({"kind":"folder","title":name,"path":format!("{path}/{name}"),"count":1}));
                }
            }
        }
    }
    subs.extend(links);
    subs.truncate(400);
    subs
}

fn in_folder(folder: &str, path: &str) -> bool {
    bar_path(folder).is_some_and(|rel| rel == path || rel.starts_with(&format!("{path}/")))
}

fn clean_name(s: &str) -> Option<String> {
    let s = s.trim().replace('/', "∕");
    (!s.is_empty() && s.chars().count() <= 80).then_some(s)
}

/* ---------------- Google suggestions ---------------- */

fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">")
}

/// Parses Google's `gws-wiz` answer: plain query suggestions plus rich rows
/// (title, description and a thumbnail) for people, songs, places…
pub fn parse_google(body: &str, query: &str) -> Vec<Value> {
    let body = body.trim_start_matches(")]}'").trim();
    let Ok(v) = serde_json::from_str::<Value>(body) else { return Vec::new() };
    let q = query.trim().to_lowercase();
    let mut out = Vec::new();
    for row in v[0].as_array().into_iter().flatten() {
        let Some(raw) = row[0].as_str() else { continue };
        let text = strip_tags(raw).trim().to_string();
        if text.is_empty() || text.chars().count() > 200 || text.to_lowercase() == q {
            continue;
        }
        let d = &row[3];
        let title = d["zh"].as_str().map(strip_tags).filter(|s| !s.is_empty()).unwrap_or_else(|| text.clone());
        let sub = d["zi"].as_str().map(strip_tags).unwrap_or_default();
        let img = d["zs"].as_str().filter(|u| u.starts_with("https://encrypted-tbn") && u.len() < 600).unwrap_or("");
        out.push(json!({"kind":"suggest","title":title.chars().take(160).collect::<String>(),"q":text,"url":text,
            "sub":sub.chars().take(160).collect::<String>(),"imgUrl":img,"rich":d["zh"].is_string()}));
        if out.len() >= 8 {
            break;
        }
    }
    out
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(4)))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .new_agent()
}

fn fetch_google(query: &str, lang: &str) -> Option<Vec<Value>> {
    let q: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    let hl = if matches!(lang, "pl" | "en" | "es" | "ru" | "de") { lang } else { "en" };
    let url = format!("https://www.google.com/complete/search?client=gws-wiz&xssi=t&hl={hl}&q={q}");
    let mut r = agent().get(&url).header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36").call().ok()?;
    let bytes = r.body_mut().with_config().limit(256 * 1024).read_to_vec().ok()?;
    Some(parse_google(&String::from_utf8_lossy(&bytes), query))
}

fn fetch_image(url: &str) -> Option<String> {
    let mut r = agent().get(url).call().ok()?;
    let kind = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("image/jpeg").to_string();
    if !matches!(kind.as_str(), "image/jpeg" | "image/png" | "image/webp" | "image/gif") {
        return None;
    }
    let bytes = r.body_mut().with_config().limit(96 * 1024).read_to_vec().ok()?;
    use base64::Engine as _;
    Some(format!("data:{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

fn looks_like_address(q: &str) -> bool {
    let q = q.trim();
    q.contains("://") || q.starts_with("orbit:") || (!q.contains(' ') && (q.contains('.') || q.starts_with("localhost")))
}

/* ---------------- page context menu ---------------- */

fn tr22(lang: &str, key: &str) -> String {
    let pl = lang == "pl";
    let (en, pol, es, ru, de) = match key {
        "tab" => ("Open link in new tab", "Otwórz link w nowej karcie", "Abrir enlace en una pestaña nueva", "Открыть ссылку в новой вкладке", "Link in neuem Tab öffnen"),
        "split" => ("Open link in split view", "Otwórz link w podzielonym widoku", "Abrir enlace en vista dividida", "Открыть ссылку в разделённом виде", "Link in geteilter Ansicht öffnen"),
        "private" => ("Open link in private window", "Otwórz link w oknie prywatnym", "Abrir enlace en ventana privada", "Открыть ссылку в приватном окне", "Link im privaten Fenster öffnen"),
        "peek" => ("Preview link", "Podgląd linku", "Vista previa del enlace", "Предпросмотр ссылки", "Linkvorschau"),
        "mark" => ("Bookmark link", "Dodaj link do zakładek", "Añadir enlace a marcadores", "Добавить ссылку в закладки", "Link als Lesezeichen speichern"),
        "search" => ("Search for “{}”", "Szukaj „{}”", "Buscar «{}»", "Найти «{}»", "Nach „{}“ suchen"),
        "bookmark" => ("Bookmark this page", "Dodaj stronę do zakładek", "Añadir página a marcadores", "Добавить страницу в закладки", "Seite als Lesezeichen speichern"),
        "translate" => ("Translate page", "Przetłumacz stronę", "Traducir página", "Перевести страницу", "Seite übersetzen"),
        "reader" => ("Reader mode", "Tryb czytania", "Modo lectura", "Режим чтения", "Lesemodus"),
        "capture" => ("Screenshot", "Zrzut ekranu", "Captura de pantalla", "Снимок экрана", "Bildschirmfoto"),
        "duplicate" => ("Duplicate tab", "Duplikuj kartę", "Duplicar pestaña", "Дублировать вкладку", "Tab duplizieren"),
        "source" => ("View page source", "Pokaż źródło strony", "Ver código fuente", "Исходный код страницы", "Seitenquelltext anzeigen"),
        _ => ("", "", "", "", ""),
    };
    let s = if pl {
        pol
    } else {
        match lang {
            "es" => es,
            "ru" => ru,
            "de" => de,
            _ => en,
        }
    };
    s.to_string()
}

fn take(raw: PWSTR) -> String {
    if raw.is_null() {
        return String::new();
    }
    unsafe {
        let s = raw.to_string().unwrap_or_default();
        windows::Win32::System::Com::CoTaskMemFree(Some(raw.0 as _));
        s
    }
}

/// Extra entries for links, selected text and the page itself; drops native
/// entries that open separate windows or Edge-only features.
pub fn install_page_menu(view: &WebView, proxy: EventLoopProxy<Event>, lang: String) {
    unsafe {
        let Ok(core) = view.webview().cast::<ICoreWebView2_11>() else { return };
        let Ok(env) = view.environment().cast::<ICoreWebView2Environment9>() else { return };
        let _ = core.add_ContextMenuRequested(
            &ContextMenuRequestedEventHandler::create(Box::new(move |sender, args| {
                let Some(args) = args else { return Ok(()) };
                if sender.as_ref().is_some_and(|c| crate::features23::internal_source(c)) {
                    return Ok(()); // features23 trims the menu of Orbit's own pages
                }
                let items = args.MenuItems()?;
                let mut count = 0u32;
                items.Count(&mut count)?;
                let mut i = count;
                while i > 0 {
                    i -= 1;
                    if let Ok(item) = items.GetValueAtIndex(i) {
                        let mut name = PWSTR::null();
                        if item.Name(&mut name).is_ok() {
                            let name = take(name);
                            if matches!(name.as_str(), "openLinkInNewWindow" | "share" | "webCapture" | "openLinkInProfile" | "readAloud") {
                                let _ = items.RemoveValueAtIndex(i);
                            }
                        }
                    }
                }
                let target = args.ContextMenuTarget()?;
                let mut kind = COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND::default();
                target.Kind(&mut kind)?;
                let make = |label: &str, kind: COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND| env.CreateContextMenuItem(&HSTRING::from(label), None, kind);
                let command = |label: String, action: &'static str, value: Value| -> windows::core::Result<ICoreWebView2ContextMenuItem> {
                    let item = make(&label, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND)?;
                    let p = proxy.clone();
                    item.add_CustomItemSelected(
                        &CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
                            let _ = p.send_event(Event::ShortcutValue(action.into(), value.clone()));
                            Ok(())
                        })),
                        &mut 0,
                    )?;
                    Ok(item)
                };
                let mut add: Vec<ICoreWebView2ContextMenuItem> = Vec::new();
                // "Inspect" opens Orbit's own inspector on the clicked element
                items.Count(&mut count)?;
                for i in 0..count {
                    let Ok(item) = items.GetValueAtIndex(i) else { continue };
                    let mut name = PWSTR::null();
                    if item.Name(&mut name).is_ok() && take(name) == "inspectElement" {
                        let _ = items.RemoveValueAtIndex(i);
                        items.InsertValueAtIndex(i, &command(crate::features23::tr23(&lang, "inspect").to_string(), "inspect23", Value::Null)?)?;
                        break;
                    }
                }
                if kind == COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND_VIDEO {
                    items.InsertValueAtIndex(0, &command(crate::features23::tr23(&lang, "pip").to_string(), "pip23", Value::Null)?)?;
                    items.InsertValueAtIndex(1, &make("", COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR)?)?;
                }
                let mut has = windows::core::BOOL(0);
                target.HasLinkUri(&mut has)?;
                if has.as_bool() {
                    let mut raw = PWSTR::null();
                    target.LinkUri(&mut raw)?;
                    let url = take(raw);
                    if web_url(&url) && url.len() <= 4096 {
                        add.push(command(tr22(&lang, "tab"), "bm22-open", json!({"url":url,"mode":"background"}))?);
                        add.push(command(tr22(&lang, "peek"), "peek-link", json!(url))?);
                        add.push(command(tr22(&lang, "split"), "split-new", json!({"url":url,"side":"right"}))?);
                        add.push(command(tr22(&lang, "private"), "new-private", json!(url))?);
                        add.push(command(tr22(&lang, "mark"), "bm22-add-link", json!({"url":url}))?);
                    }
                }
                let mut sel = windows::core::BOOL(0);
                target.HasSelection(&mut sel)?;
                if sel.as_bool() && !has.as_bool() {
                    let mut raw = PWSTR::null();
                    target.SelectionText(&mut raw)?;
                    let text = take(raw).split_whitespace().collect::<Vec<_>>().join(" ");
                    if !text.is_empty() && text.chars().count() <= 300 {
                        let short: String = if text.chars().count() > 28 { text.chars().take(27).collect::<String>() + "…" } else { text.clone() };
                        add.push(command(tr22(&lang, "search").replace("{}", &short), "bm22-search", json!(text))?);
                    }
                }
                let mut editable = windows::core::BOOL(0);
                target.IsEditable(&mut editable)?;
                if kind == COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND_PAGE && !has.as_bool() && !sel.as_bool() && !editable.as_bool() {
                    add.push(command(tr22(&lang, "bookmark"), "bookmark", Value::Null)?);
                    add.push(command(tr22(&lang, "translate"), "translate-page", Value::Null)?);
                    add.push(command(tr22(&lang, "reader"), "reader", Value::Null)?);
                    add.push(command(tr22(&lang, "capture"), "capture-start", Value::Null)?);
                    add.push(command(tr22(&lang, "duplicate"), "duplicate-tab", Value::Null)?);
                    add.push(command(tr22(&lang, "source"), "view-source", Value::Null)?);
                    // page commands go after the native Back/Forward/Reload group
                    items.Count(&mut count)?;
                    let at = count.min(3);
                    let separator = make("", COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR)?;
                    items.InsertValueAtIndex(at, &separator)?;
                    for (n, item) in add.iter().enumerate() {
                        items.InsertValueAtIndex(at + 1 + n as u32, item)?;
                    }
                    return Ok(());
                }
                if !add.is_empty() {
                    for (n, item) in add.iter().enumerate() {
                        items.InsertValueAtIndex(n as u32, item)?;
                    }
                    let separator = make("", COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR)?;
                    items.InsertValueAtIndex(add.len() as u32, &separator)?;
                }
                Ok(())
            })),
            &mut 0,
        );
    }
}

/// Runs inside web pages. On the Chrome Web Store it turns the store's own
/// "Add to Chrome" button into an Orbit install (with Orbit's permission
/// prompt). Only the address of the current store page is sent.
pub const STORE_SCRIPT: &str = r#"(()=>{if(location.hostname!=='chromewebstore.google.com'||window.__orbitStore22)return;window.__orbitStore22=1;
const id=()=>{const m=location.pathname.match(/\/detail\/(?:[^/]+\/)?([a-p]{32})/);return m&&m[1]};
const label={pl:'Dodaj do Orbit',es:'Añadir a Orbit',ru:'Добавить в Orbit',de:'Zu Orbit hinzufügen'}[(navigator.language||'en').slice(0,2)]||'Add to Orbit';
const isAdd=b=>{const t=(b.textContent||'').trim();return /chrome/i.test(t)&&t.length<40&&!/remove|usuń|quitar|удалить|entfernen/i.test(t)};
const fix=()=>{if(!id())return;for(const b of document.querySelectorAll('button')){if(b.dataset.orbit22||!isAdd(b))continue;b.dataset.orbit22='1';b.disabled=false;b.removeAttribute('disabled');b.removeAttribute('aria-disabled');const span=[...b.querySelectorAll('span')].find(s=>/chrome/i.test(s.textContent))||b;span.textContent=label;}};
addEventListener('click',e=>{const b=e.target.closest&&e.target.closest('button[data-orbit22]');if(!b||!e.isTrusted)return;e.preventDefault();e.stopImmediatePropagation();try{window.ipc.postMessage(JSON.stringify({type:'page22-store',value:location.href}))}catch{}},true);
let queued=0;const soon=()=>{if(!queued){queued=1;requestAnimationFrame(()=>{queued=0;fix();});}};new MutationObserver(soon).observe(document,{childList:true,subtree:true,characterData:true});addEventListener('DOMContentLoaded',fix);let n=0;const tick=setInterval(()=>{fix();if(++n>30)clearInterval(tick);},1000);})();"#;

impl Engine {
    pub fn state22(&self) -> Value {
        let menu = self.x22.menu.as_ref().map(|m| {
            let items = if let Some(from) = m["overflow"].as_u64() {
                bar_entries(&self.store.bookmarks).into_iter().skip(from as usize).collect()
            } else {
                folder_entries(&self.store.bookmarks, m["path"].as_str().unwrap_or(""))
            };
            json!({"path":m["path"],"overflow":m["overflow"],"items":items})
        });
        json!({"menu":menu,"ctx":self.x22.ctx,"barShown":self.store.preferences.show_bookmarks})
    }

    /// The native drop-down of a bookmarks bar folder (or the » overflow).
    /// `inside` is a folder opened from the menu itself: it replaces the menu.
    fn bookmark_menu30(&mut self, inside: bool) {
        let Some(m) = self.x22.menu.clone() else { return };
        let overflow = m["overflow"].as_u64();
        let path = m["path"].as_str().unwrap_or("").to_string();
        let items = match overflow {
            Some(from) => bar_entries(&self.store.bookmarks).into_iter().skip(from as usize).collect(),
            None => folder_entries(&self.store.bookmarks, &path),
        };
        let lang = self.store.preferences.ui_language.clone();
        let items = crate::menu30::bookmark_folder_items(&lang, &path, &items, overflow.is_some());
        if inside {
            crate::menu30::close();
            crate::menu30::forget_closed();
        }
        let k = self.css23();
        let [ax, ay, _, ah] = self.x22.menu_anchor;
        let (x, y) = self.screen30(ax / k, (ay + ah) / k + 2.0);
        self.menu_at30("bmfolder", items, x, y, 300.0);
    }

    pub fn bar22(&self) -> Value {
        if self.incognito || self.extra.streamer {
            return json!([]);
        }
        json!(bar_entries(&self.store.bookmarks))
    }

    pub fn layout22(&self, route: &str, w: f64, h: f64) -> Option<(f64, f64, f64, f64)> {
        match route {
            "bookmark-folder" => {
                let [ax, ay, _, ah] = self.x22.menu_anchor;
                let menu = self.x22.menu.as_ref();
                let n = menu
                    .map(|m| {
                        if let Some(from) = m["overflow"].as_u64() {
                            bar_entries(&self.store.bookmarks).len().saturating_sub(from as usize)
                        } else {
                            folder_entries(&self.store.bookmarks, m["path"].as_str().unwrap_or("")).len()
                        }
                    })
                    .unwrap_or(1)
                    .max(1);
                let nested = menu.and_then(|m| m["path"].as_str()).is_some_and(|p| p.contains('/'));
                let extra = 74.0 + if nested { 44.0 } else { 0.0 };
                let width = 300.0_f64.min(w - 8.0);
                let x = ax.clamp(4.0, (w - width - 4.0).max(4.0));
                let y = ay + ah + 2.0;
                Some((x, y, width, (16.0 + n as f64 * 34.0 + extra).min(h - y - 10.0).max(80.0)))
            }
            "bookmark-menu" => {
                let (x, y) = self.x22.ctx_at;
                let rows = match self.x22.ctx.as_ref().and_then(|c| c["kind"].as_str()) {
                    Some("link") => 12.0,
                    Some("folder") => 8.0,
                    _ => 4.0,
                };
                let height = 16.0 + rows * 34.0 + 18.0;
                let width = 290.0;
                Some((x.clamp(4.0, (w - width - 4.0).max(4.0)), y.clamp(4.0, (h - height - 4.0).max(4.0)), width, height.min(h - 8.0)))
            }
            _ => None,
        }
    }

    fn open_url22(&mut self, url: &str, mode: &str) {
        if !web_url(url) || url.len() > 8192 {
            return;
        }
        match mode {
            "current" => self.navigate(url),
            "tab" => self.new_tab(url.to_string()),
            "private" => self.open_private(Some(url)),
            _ => {
                let current = self.active;
                self.new_tab(url.to_string());
                self.select(current);
            }
        }
    }

    /* ----- omnibox overlay ----- */

    fn full_panel22(&self) -> bool {
        self.app_panel.as_ref().is_some_and(|p| !popup_route(&p.route))
    }

    fn omni_worth22(&self) -> bool {
        self.x18.omnibox.len() > 1 || self.x18.omnibox.iter().any(|i| i["kind"] == "url")
    }

    fn ensure_omni22(&mut self) -> bool {
        if self.x22.omni.is_some() {
            return true;
        }
        let p = self.proxy.clone();
        let paint = self.paint_script();
        let view = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_environment(self.chrome.environment())
            .with_profile_name("OrbitUI")
            .with_incognito(self.incognito)
            .with_https_scheme(true)
            .with_custom_protocol("orbit".into(), assets::response)
            .with_initialization_script(assets::BRIDGE)
            .with_initialization_script(&paint)
            .with_transparent(true)
            .with_visible(false)
            .with_focused(false)
            .with_devtools(false)
            .with_general_autofill_enabled(false)
            .with_permission_handler(|_| PermissionResponse::Deny)
            .with_navigation_handler(|url| trusted_origin(&url, false))
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_ipc_handler(move |request| {
                if request.body().len() <= 65536 {
                    if let Ok(body) = serde_json::from_str::<Value>(request.body()) {
                        let _ = p.send_event(Event::Ipc(OMNI_ID, request.uri().to_string(), body));
                    }
                }
            })
            .with_url("https://orbit.shell/panels/omnibox?panel=popup")
            .build_as_child(&self.window);
        match view {
            Ok(view) => {
                capture14::background(&view, true, self.dark());
                crate::features23::quiet_menu(&view);
                self.x22.omni = Some(view);
                true
            }
            Err(_) => false,
        }
    }

    pub fn omni_view22(&self) -> Option<&WebView> {
        self.x22.omni.as_ref()
    }

    pub fn layout_omni22(&self) {
        if self.x22.omni_shown && self.native_omni30() {
            self.omni30(&self.x18.omnibox, self.x18.omnibox_selected, self.x18.anchor);
            return;
        }
        let (Some(view), true) = (&self.x22.omni, self.x22.omni_shown) else { return };
        let logical = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
        if let Some((x, y, w, h)) = self.layout18("omnibox", logical.width, logical.height) {
            let _ = view.set_bounds(Rect {
                position: wry::dpi::LogicalPosition::new(x, y).into(),
                size: wry::dpi::LogicalSize::new(w, h).into(),
            });
            native::front(view);
        }
    }

    pub fn omni_front22(&self) {
        if let (Some(view), true) = (&self.x22.omni, self.x22.omni_shown) {
            native::front(view);
        }
    }

    /// Whether the address bar suggestions are open (as a panel, overlay or native list).
    pub(crate) fn omni_open22(&self) -> bool {
        self.x22.omni_shown || self.route_is("omnibox")
    }

    pub(crate) fn push_omni22(&self) {
        if self.x22.omni_shown && self.native_omni30() {
            self.omni30(&self.x18.omnibox, self.x18.omnibox_selected, self.x18.anchor);
            return;
        }
        if let (Some(view), true) = (&self.x22.omni, self.x22.omni_shown) {
            let script = format!("window.__orbitEvent?.('state',{});", self.panel_state("omnibox"));
            let _ = view.evaluate_script(&script);
        }
    }

    fn hide_omni22(&mut self) {
        crate::suggest30::hide();
        if self.x22.omni_shown {
            self.x22.omni_shown = false;
            if let Some(view) = &self.x22.omni {
                let _ = view.set_visible(false);
            }
            // the native address bar reads omni30 to route arrows and Enter
            if self.native_omni30() {
                self.frame_state30(&self.shell_state());
            }
        }
    }

    /// Shows the suggestions where they fit: the normal popup, or the overlay
    /// above a full panel.
    fn show_omnibox22(&mut self) {
        if self.incognito || self.extra.streamer {
            return;
        }
        if !self.omni_worth22() {
            self.hide_omni22();
            if self.route_is("omnibox") {
                self.close_app();
            }
            return;
        }
        if self.native_omni30() {
            if self.route_is("omnibox") {
                self.close_app();
            }
            let opened = !self.x22.omni_shown;
            self.x22.omni_shown = true;
            self.push_omni22();
            if opened {
                // the native address bar reads omni30 to route arrows and Enter
                self.frame_state30(&self.shell_state());
            }
        } else if self.route_is("omnibox") {
            self.layout();
            self.push_panel_state();
        } else if self.full_panel22() {
            if !self.ensure_omni22() {
                return;
            }
            self.x22.omni_shown = true;
            if let Some(view) = &self.x22.omni {
                let _ = view.set_visible(true);
            }
            self.layout_omni22();
            self.push_omni22();
        } else if self.app_panel.as_ref().is_none_or(|p| popup_route(&p.route)) {
            self.open_app("orbit://omnibox", false);
        }
    }

    fn merge_omnibox22(&mut self) {
        let q = self.x18.omnibox_query.trim().to_lowercase();
        let mut head: Vec<Value> = self.x22.local.iter().filter(|i| matches!(i["kind"].as_str(), Some("answer" | "url" | "search"))).cloned().collect();
        let rest: Vec<Value> = self.x22.local.iter().filter(|i| !matches!(i["kind"].as_str(), Some("answer" | "url" | "search"))).cloned().collect();
        if self.x22.remote_query.trim().to_lowercase() == q && !q.is_empty() {
            let mut n = 0;
            for s in &self.x22.remote {
                if n >= 6 {
                    break;
                }
                if !head.iter().any(|h| h["title"].as_str().is_some_and(|t| t.eq_ignore_ascii_case(s["q"].as_str().unwrap_or("")))) {
                    head.push(s.clone());
                    n += 1;
                }
            }
        }
        head.extend(rest.into_iter().take(5));
        head.truncate(12);
        // Suggestions arriving late must not move the row the user already picked.
        let key = |i: &Value| (i["kind"].clone(), i["url"].clone(), i["title"].clone(), i["q"].clone());
        let picked = usize::try_from(self.x18.omnibox_selected).ok().and_then(|i| self.x18.omnibox.get(i)).map(key);
        self.x18.omnibox = head;
        if let Some(picked) = picked {
            self.x18.omnibox_selected = self.x18.omnibox.iter().position(|i| key(i) == picked).map_or(-1, |i| i as i64);
        } else if self.x18.omnibox_selected >= self.x18.omnibox.len() as i64 {
            self.x18.omnibox_selected = -1;
        }
    }

    fn request_suggest22(&mut self) {
        let q = self.x18.omnibox_query.trim().to_string();
        if !self.store.preferences.search_suggest || self.incognito || self.extra.streamer || q.is_empty() || q.chars().count() > 120 || looks_like_address(&q) {
            return;
        }
        if let Some(hit) = self.x22.cache.get(&q.to_lowercase()).cloned() {
            self.x22.remote = hit;
            self.x22.remote_query = q;
            self.merge_omnibox22();
            return;
        }
        let generation = self.x22.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let counter = self.x22.generation.clone();
        let proxy = self.proxy.clone();
        let lang = self.store.preferences.ui_language.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(70));
            if counter.load(Ordering::SeqCst) != generation {
                return;
            }
            let Some(items) = fetch_google(&q, &lang) else { return };
            let _ = proxy.send_event(Event::Feature20("suggest22".into(), json!({"q":q,"items":items})));
            let mut images = serde_json::Map::new();
            for (i, item) in items.iter().enumerate().take(6) {
                if counter.load(Ordering::SeqCst) != generation {
                    return;
                }
                if let Some(data) = item["imgUrl"].as_str().filter(|u| !u.is_empty()).and_then(fetch_image) {
                    images.insert(i.to_string(), json!(data));
                }
            }
            if !images.is_empty() {
                let _ = proxy.send_event(Event::Feature20("suggest22-img".into(), json!({"q":q,"images":images})));
            }
        });
    }

    pub fn event22(&mut self, kind: &str, value: Value) {
        match kind {
            "suggest22" | "suggest22-img" => {
                let q = value["q"].as_str().unwrap_or("").to_string();
                let key = q.to_lowercase();
                if kind == "suggest22" {
                    let items: Vec<Value> = value["items"].as_array().cloned().unwrap_or_default();
                    if self.x22.cache.len() > 300 {
                        self.x22.cache.clear();
                    }
                    self.x22.cache.insert(key.clone(), items);
                } else if let (Some(list), Some(images)) = (self.x22.cache.get_mut(&key), value["images"].as_object()) {
                    for (i, data) in images {
                        if let Some(item) = i.parse::<usize>().ok().and_then(|i| list.get_mut(i)) {
                            item["img"] = data.clone();
                        }
                    }
                }
                if self.x18.omnibox_query.trim().to_lowercase() != key || self.x18.omnibox_query.trim().is_empty() {
                    return;
                }
                let open = self.route_is("omnibox") || self.x22.omni_shown;
                if self.x18.omnibox.is_empty() && !open {
                    return; // the address bar was left meanwhile
                }
                self.x22.remote = self.x22.cache.get(&key).cloned().unwrap_or_default();
                self.x22.remote_query = q;
                self.merge_omnibox22();
                self.show_omnibox22();
            }
            other => self.event23(other, value),
        }
    }

    pub fn tick22(&mut self) {
        if self.x22.omni_shown && ((!self.full_panel22() && !self.native_omni30()) || self.x18.omnibox.is_empty()) {
            self.hide_omni22();
        }
    }

    /// Untrusted messages from web pages.
    pub fn page_message22(&mut self, sender: u64, body: &Value) -> bool {
        if body["type"] != "page22-store" {
            return false;
        }
        let Some(tab) = self.tabs.iter().find(|t| t.id == sender) else { return true };
        if sender != self.active || self.incognito {
            return true;
        }
        let url = tab.url.clone();
        let host_ok = url::Url::parse(&url).ok().is_some_and(|u| u.scheme() == "https" && u.host_str() == Some("chromewebstore.google.com"));
        if host_ok && store::extension_id(&url).is_some() {
            self.action("extension-store", json!(url));
            self.open_app("orbit://extensions", false);
        }
        true
    }

    fn bookmark_folder_rename22(&mut self, path: &str, name: &str) {
        let Some(name) = clean_name(name) else {
            self.notice("Wpisz nazwę folderu.");
            return;
        };
        let parent = path.rsplit_once('/').map(|(p, _)| p.to_string());
        let target = match parent {
            Some(p) => format!("{p}/{name}"),
            None => name,
        };
        for b in &mut self.store.bookmarks {
            let folder = b["folder"].as_str().unwrap_or("").to_string();
            if in_folder(&folder, path) {
                let rel = bar_path(&folder).unwrap_or_default();
                let rest = rel.strip_prefix(path).unwrap_or("");
                b["folder"] = json!(format!("{BAR_FOLDER}/{target}{rest}"));
            }
        }
        self.save("bookmarks", &self.store.bookmarks);
    }

    pub fn action22(&mut self, action: &str, value: &Value) -> bool {
        match action {
            "omnibox" => {
                self.action18(action, value);
                self.x22.local = self.x18.omnibox.clone();
                self.x22.remote.clear();
                let q = self.x18.omnibox_query.clone();
                if let Some(hit) = self.x22.cache.get(&q.trim().to_lowercase()).cloned() {
                    self.x22.remote = hit;
                    self.x22.remote_query = q;
                }
                self.merge_omnibox22();
                self.show_omnibox22();
                self.request_suggest22();
                return true;
            }
            "omnibox-move" => {
                self.action18(action, value);
                if self.x22.omni_shown {
                    let len = self.x18.omnibox.len() as i64;
                    if len > 0 && !self.route_is("omnibox") {
                        let step = value.as_i64().unwrap_or(1).signum();
                        let next = self.x18.omnibox_selected + step;
                        self.x18.omnibox_selected = if next < -1 { len - 1 } else if next >= len { -1 } else { next };
                        let item = usize::try_from(self.x18.omnibox_selected)
                            .ok()
                            .and_then(|i| self.x18.omnibox.get(i))
                            .map(|i| if i["kind"] == "search" { i["title"].clone() } else { i["url"].clone() })
                            .unwrap_or(json!(self.x18.omnibox_query));
                        Self::eval_safe(&self.chrome, &format!("window.__orbitOmniboxPreview?.({item});"));
                        crate::frame30::preview(item.as_str().unwrap_or_default());
                    }
                    self.push_omni22();
                }
                return true;
            }
            "omnibox-pick" | "omnibox-close" => {
                let shown = self.x22.omni_shown;
                if shown && action == "omnibox-pick" {
                    // the overlay is not the panel: pick without closing settings
                    let index = value.as_i64().filter(|i| *i >= 0).unwrap_or(self.x18.omnibox_selected);
                    let item = usize::try_from(index).ok().and_then(|i| self.x18.omnibox.get(i)).cloned();
                    self.x18.omnibox.clear();
                    self.hide_omni22();
                    if let Some(item) = item {
                        self.close_app();
                        if item["kind"] == "answer" {
                            self.pick_answer28(&item);
                        } else if let Some(id) = item["tab"].as_u64() {
                            self.action("select-tab", json!(id));
                        } else if let Some(url) = item["url"].as_str() {
                            self.navigate(url);
                        }
                        Self::eval_safe(&self.chrome, "document.querySelector('#address')?.blur();");
                    }
                    return true;
                }
                self.action18(action, value);
                self.x22.generation.fetch_add(1, Ordering::SeqCst);
                self.hide_omni22();
                return true;
            }
            "bm22-folder" | "bm22-overflow" => {
                if let Some(r) = value["rect"].as_array() {
                    let k = self.css23();
                    let n = |i: usize| r.get(i).and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 10_000.0) * k;
                    self.x22.menu_anchor = [n(0), n(1), n(2), n(3)];
                }
                self.x22.menu = Some(if action == "bm22-overflow" {
                    json!({"path":"","overflow":value["from"].as_u64().unwrap_or(0)})
                } else {
                    json!({"path":value["path"].as_str().unwrap_or("").chars().take(400).collect::<String>()})
                });
                if crate::bar30::active() {
                    self.bookmark_menu30(value.get("rect").is_none());
                    return true;
                }
                if self.route_is("bookmark-folder") {
                    self.layout();
                    self.push_panel_state();
                } else {
                    self.open_app("orbit://bookmark-folder", false);
                }
            }
            "bm22-menu" => {
                if self.incognito {
                    return true;
                }
                let at = &value["at"];
                let k = self.css23();
                self.x22.ctx_at = (at[0].as_f64().unwrap_or(0.0) * k, at[1].as_f64().unwrap_or(0.0) * k);
                let kind = value["kind"].as_str().unwrap_or("bar");
                let mut ctx = json!({"kind":kind});
                if kind == "link" {
                    let url = value["url"].as_str().unwrap_or("");
                    let Some(b) = self.store.bookmarks.iter().find(|b| b["url"] == url) else { return true };
                    ctx["url"] = b["url"].clone();
                    ctx["title"] = b["title"].clone();
                } else if kind == "folder" {
                    let path = value["path"].as_str().unwrap_or("");
                    ctx["path"] = json!(path);
                    ctx["title"] = json!(path.rsplit('/').next().unwrap_or(path));
                    ctx["count"] = json!(self.store.bookmarks.iter().filter(|b| in_folder(b["folder"].as_str().unwrap_or(""), path)).count());
                }
                let page = self.active_tab().map(|t| t.url.clone()).unwrap_or_default();
                ctx["canAdd"] = json!(web_url(&page) && !native_internal(&page) && !self.store.bookmarks.iter().any(|b| b["url"] == page));
                self.x22.ctx = Some(ctx);
                if crate::bar30::active() {
                    let lang = self.store.preferences.ui_language.clone();
                    let items = crate::menu30::bookmark_ctx_items(&lang, self.x22.ctx.as_ref().unwrap_or(&Value::Null), self.store.preferences.show_bookmarks);
                    let (x, y) = self.screen30(at[0].as_f64().unwrap_or(0.0), at[1].as_f64().unwrap_or(0.0));
                    self.menu_at30("bmctx", items, x, y, 280.0);
                    return true;
                }
                self.open_app("orbit://bookmark-menu", false);
            }
            "bm22-open" => {
                let url = value["url"].as_str().unwrap_or("").to_string();
                let mode = value["mode"].as_str().unwrap_or("current").to_string();
                if self.route_is("bookmark-folder") || self.route_is("bookmark-menu") {
                    self.close_app();
                }
                self.open_url22(&url, &mode);
            }
            "bm22-open-all" => {
                let path = value.as_str().unwrap_or("").to_string();
                let urls: Vec<String> = self
                    .store
                    .bookmarks
                    .iter()
                    .filter(|b| in_folder(b["folder"].as_str().unwrap_or(""), &path))
                    .filter_map(|b| b["url"].as_str().map(String::from))
                    .take(MAX_OPEN_ALL)
                    .collect();
                self.close_app();
                let current = self.active;
                for url in urls {
                    if web_url(&url) {
                        self.new_tab(url);
                    }
                }
                self.select(current);
            }
            "bm22-edit" => {
                let url = value.as_str().unwrap_or("");
                let Some(b) = self.store.bookmarks.iter().find(|b| b["url"] == url).cloned() else { return true };
                self.close_app();
                self.bookmark_editor = Some(json!({"session":uuid::Uuid::new_v4().to_string(),"url":b["url"],"title":b["title"],"folder":b["folder"].as_str().filter(|f| !f.is_empty()).unwrap_or(BAR_FOLDER),"existing":true}));
                if !self.bookmark_editor30() {
                    self.open_app("orbit://bookmark-edit", false);
                }
            }
            "bm22-delete" => {
                self.store.bookmarks.retain(|b| b["url"] != *value);
                self.save("bookmarks", &self.store.bookmarks);
                self.close_app();
            }
            "bm22-copy" => {
                if let Some(url) = value.as_str() {
                    if features11::clipboard(&self.chrome, url).is_ok() {
                        self.notice("Skopiowano adres.");
                    }
                }
                self.close_app();
            }
            "bm22-folder-rename" => {
                let path = value["path"].as_str().unwrap_or("").to_string();
                self.bookmark_folder_rename22(&path, value["name"].as_str().unwrap_or(""));
                self.close_app();
            }
            "bm22-folder-delete" => {
                let path = value.as_str().unwrap_or("").to_string();
                if !path.is_empty() {
                    self.store.bookmarks.retain(|b| !in_folder(b["folder"].as_str().unwrap_or(""), &path));
                    self.save("bookmarks", &self.store.bookmarks);
                }
                self.close_app();
            }
            "bm22-folder-new" => {
                // A folder exists through its bookmarks: start it with the current page.
                let page = self.active_tab().filter(|t| web_url(&t.url) && !native_internal(&t.url)).map(|t| (t.url.clone(), t.title.clone()));
                let Some(name) = clean_name(value.as_str().unwrap_or("")) else {
                    self.notice("Wpisz nazwę folderu.");
                    return true;
                };
                self.close_app();
                let Some((url, title)) = page else {
                    self.notice("Otwórz stronę, którą chcesz dodać do nowego folderu.");
                    return true;
                };
                self.store.bookmarks.retain(|b| b["url"] != url.as_str());
                self.store.bookmarks.push(json!({"url":url,"title":title,"folder":format!("{BAR_FOLDER}/{name}"),"createdAt":now()}));
                self.save("bookmarks", &self.store.bookmarks);
            }
            "bm22-add-page" | "bm22-add-link" => {
                if self.incognito {
                    return true;
                }
                let (url, title) = if action == "bm22-add-link" {
                    let url = value["url"].as_str().unwrap_or("").to_string();
                    let title = url::Url::parse(&url).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())).unwrap_or_default();
                    (url, title)
                } else {
                    match self.active_tab() {
                        Some(t) => (t.url.clone(), t.title.clone()),
                        None => return true,
                    }
                };
                self.close_app();
                if !web_url(&url) || native_internal(&url) {
                    return true;
                }
                if self.store.bookmarks.iter().any(|b| b["url"] == url.as_str()) {
                    self.notice("Ta strona jest już w zakładkach.");
                } else if self.store.bookmarks.len() < 5000 {
                    self.store.bookmarks.push(json!({"url":url,"title":if title.is_empty() {url.clone()} else {title},"folder":BAR_FOLDER,"createdAt":now()}));
                    self.save("bookmarks", &self.store.bookmarks);
                }
            }
            "bm22-toggle-bar" => {
                let show = !self.store.preferences.show_bookmarks;
                self.close_app();
                self.action("preferences", json!({"showBookmarks":show}));
                return true;
            }
            "bm22-search" => {
                let text = value.as_str().unwrap_or("").trim().to_string();
                if !text.is_empty() {
                    if let Some(url) = resolve(&text, &self.store.preferences.search_engine) {
                        self.new_tab(url);
                    }
                }
            }
            _ => return false,
        }
        self.broadcast();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bar_keeps_folders_and_order() {
        let b = vec![
            json!({"url":"https://a.com/","title":"A","folder":"Bookmarks bar"}),
            json!({"url":"https://g1.com/","title":"G1","folder":"Pasek zakładek/Gry"}),
            json!({"url":"https://b.com/","title":"B","folder":""}),
            json!({"url":"https://g2.com/","title":"G2","folder":"Pasek zakładek/Gry/Stare"}),
            json!({"url":"https://o.com/","title":"O","folder":"Inne zakładki"}),
        ];
        let bar = bar_entries(&b);
        assert_eq!(bar.len(), 3);
        assert_eq!(bar[0]["title"], "A");
        assert_eq!(bar[1]["kind"], "folder");
        assert_eq!(bar[1]["count"], 2);
        assert_eq!(bar[2]["title"], "B");
        let gry = folder_entries(&b, "Gry");
        assert_eq!(gry[0]["kind"], "folder");
        assert_eq!(gry[0]["path"], "Gry/Stare");
        assert_eq!(gry[1]["title"], "G1");
        assert!(bar_path("Inne zakładki").is_none());
    }
    #[test]
    fn google_suggestions_are_parsed() {
        let body = r#")]}'
[[["kocham cie polsko",46,[512,433],{"zs":"https://encrypted-tbn0.gstatic.com/images?q=x","zi":"Program telewizyjny","zh":"Kocham Cię, Polsko!"}],["kocham<b> czapki</b>",0,[512]],["kocham",0,[512]]],{}]"#;
        let s = parse_google(body, "kocham");
        assert_eq!(s.len(), 2);
        assert_eq!(s[0]["title"], "Kocham Cię, Polsko!");
        assert_eq!(s[0]["sub"], "Program telewizyjny");
        assert_eq!(s[1]["q"], "kocham czapki");
        assert!(looks_like_address("example.com"));
        assert!(!looks_like_address("kocham cię"));
    }
}

/* ---------------- real browser icons for the import page ---------------- */

fn browser_exe(name: &str) -> Option<std::path::PathBuf> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::*;
    let (exe, local, program): (&str, &[&str], &[&str]) = match name {
        "Chrome" => ("chrome.exe", &[r"Google\Chrome\Application\chrome.exe"], &[r"Google\Chrome\Application\chrome.exe"]),
        "Edge" => ("msedge.exe", &[], &[r"Microsoft\Edge\Application\msedge.exe"]),
        "Brave" => ("brave.exe", &[r"BraveSoftware\Brave-Browser\Application\brave.exe"], &[r"BraveSoftware\Brave-Browser\Application\brave.exe"]),
        "Firefox" => ("firefox.exe", &[r"Mozilla Firefox\firefox.exe"], &[r"Mozilla Firefox\firefox.exe"]),
        "Opera" => ("opera.exe", &[r"Programs\Opera\launcher.exe", r"Programs\Opera\opera.exe"], &[]),
        "Opera GX" => ("opera_gx.exe", &[r"Programs\Opera GX\launcher.exe", r"Programs\Opera GX\opera.exe"], &[]),
        "Vivaldi" => ("vivaldi.exe", &[r"Vivaldi\Application\vivaldi.exe"], &[r"Vivaldi\Application\vivaldi.exe"]),
        "Chromium" => ("chromium.exe", &[r"Chromium\Application\chrome.exe"], &[]),
        "Yandex" => ("browser.exe", &[r"Yandex\YandexBrowser\Application\browser.exe"], &[]),
        _ => return None,
    };
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let key = HSTRING::from(format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe}"));
        let mut buf = [0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let ok = unsafe { RegGetValueW(root, &key, PCWSTR::null(), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut len)) };
        if ok.is_ok() {
            let n = (len as usize / 2).saturating_sub(1).min(buf.len());
            let path = std::path::PathBuf::from(String::from_utf16_lossy(&buf[..n]).trim_matches('"'));
            if path.is_file() {
                return Some(path);
            }
        }
    }
    let env = |v: &str| std::env::var_os(v).map(std::path::PathBuf::from);
    for (base, list) in [(env("LOCALAPPDATA"), local), (env("ProgramFiles"), program), (env("ProgramFiles(x86)"), program)] {
        let Some(base) = base else { continue };
        for rel in list {
            let path = base.join(rel);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

fn icon_png(path: &std::path::Path) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::UI::Shell::SHDefExtractIconW;
    use windows::Win32::UI::WindowsAndMessaging::*;
    const SIZE: i32 = 64;
    let wide = HSTRING::from(path.as_os_str());
    unsafe {
        let mut icon = HICON::default();
        SHDefExtractIconW(PCWSTR(wide.as_ptr()), 0, 0, Some(&mut icon), None, SIZE as u32).ok().ok()?;
        if icon.is_invalid() {
            return None;
        }
        let mut info = ICONINFO::default();
        let got = GetIconInfo(icon, &mut info);
        let mut pixels = vec![0u8; (SIZE * SIZE * 4) as usize];
        let mut ok = false;
        if got.is_ok() && !info.hbmColor.is_invalid() {
            let dc = CreateCompatibleDC(None);
            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = SIZE;
            bmi.bmiHeader.biHeight = -SIZE;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB.0;
            ok = GetDIBits(dc, info.hbmColor, 0, SIZE as u32, Some(pixels.as_mut_ptr() as *mut _), &mut bmi, DIB_RGB_COLORS) == SIZE;
            let _ = DeleteDC(dc);
        }
        if !info.hbmColor.is_invalid() {
            let _ = DeleteObject(info.hbmColor.into());
        }
        if !info.hbmMask.is_invalid() {
            let _ = DeleteObject(info.hbmMask.into());
        }
        let _ = DestroyIcon(icon);
        if !ok || pixels.chunks(4).all(|p| p[3] == 0) {
            return None;
        }
        for p in pixels.chunks_mut(4) {
            p.swap(0, 2);
        }
        let img = image::RgbaImage::from_raw(SIZE as u32, SIZE as u32, pixels)?;
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).ok()?;
        use base64::Engine as _;
        Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(out.into_inner())))
    }
}

thread_local! {
    static ICONS: std::cell::RefCell<HashMap<String, Option<String>>> = Default::default();
}

/// The browser's own icon taken from its installed program (None when it
/// cannot be found, e.g. a portable copy).
pub fn browser_icon(name: &str) -> Option<String> {
    if std::env::var_os("ORBIT_TEST_IMPORT_ROOT").is_some() && std::env::var_os("ORBIT_TEST_REAL_ICONS").is_none() {
        return None;
    }
    ICONS.with(|c| {
        c.borrow_mut()
            .entry(name.to_string())
            .or_insert_with(|| browser_exe(name).and_then(|p| icon_png(&p)))
            .clone()
    })
}
