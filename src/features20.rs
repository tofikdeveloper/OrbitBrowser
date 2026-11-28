//! Orbit 0.20: memory control (per-tab RAM, soft limit, auto sleep, releasing
//! memory), screen time and daily site limits, form autofill protected with
//! Windows DPAPI, link preview (Shift+click / long press), an image context
//! menu with reverse image search, a custom look editor and a better split view.
use super::*;
use std::collections::{BTreeMap, HashMap};
use webview2_com::{
    ContextMenuRequestedEventHandler, CustomItemSelectedEventHandler, GetProcessExtendedInfosCompletedHandler,
    Microsoft::Web::WebView2::Win32::*, take_pwstr,
};
use windows::core::{HSTRING, Interface, PWSTR};

const MAX_LIMITS: usize = 200;
const MAX_PROFILES: usize = 12;
const TIME_DAYS: usize = 35;
pub const PEEK_ID: u64 = 2_000_000;

pub struct Peek {
    pub view: WebView,
    pub url: String,
    pub title: String,
}

pub struct Extra20 {
    // memory
    pub soft_limit: bool,
    pub soft_mib: u32,
    pub auto_minutes: u32,
    pub tab_mem: HashMap<u64, f64>,
    pub groups: Value,
    last_procs: Instant,
    release_queue: Vec<u64>,
    release_before: Option<(f64, Instant)>,
    pub released: Option<Value>,
    // screen time
    pub time: BTreeMap<String, BTreeMap<String, u64>>,
    pub limits: BTreeMap<String, u32>,
    extra_until: HashMap<String, Instant>,
    limited_shown: HashMap<u64, String>,
    last_time: Instant,
    time_dirty: u32,
    // autofill
    pub profiles: Vec<Value>,
    autofill_target: Option<(u64, String, (f64, f64))>,
    // link preview
    pub peek: Option<Peek>,
    peek_at: Option<Instant>,
    // look and split
    pub look: Value,
    pub split_vertical: bool,
}

impl Default for Extra20 {
    fn default() -> Self {
        Self {
            soft_limit: false,
            soft_mib: 2048,
            auto_minutes: 15,
            tab_mem: HashMap::new(),
            groups: Value::Null,
            last_procs: Instant::now() - Duration::from_secs(10),
            release_queue: Vec::new(),
            release_before: None,
            released: None,
            time: BTreeMap::new(),
            limits: BTreeMap::new(),
            extra_until: HashMap::new(),
            limited_shown: HashMap::new(),
            last_time: Instant::now(),
            time_dirty: 0,
            profiles: Vec::new(),
            autofill_target: None,
            peek: None,
            peek_at: None,
            look: Value::Null,
            split_vertical: false,
        }
    }
}

const PROFILE_FIELDS: [&str; 10] = [
    "label", "name", "email", "phone", "company", "street", "city", "postal", "region", "country",
];

pub fn clean_profile(v: &Value) -> Option<Value> {
    let mut out = serde_json::Map::new();
    for key in PROFILE_FIELDS {
        let s: String = v[key]
            .as_str()
            .unwrap_or("")
            .chars()
            .filter(|c| !c.is_control())
            .take(if key == "street" { 200 } else { 120 })
            .collect();
        out.insert(key.into(), json!(s.trim()));
    }
    let any = PROFILE_FIELDS[1..]
        .iter()
        .any(|k| !out[*k].as_str().unwrap_or("").is_empty());
    any.then_some(Value::Object(out))
}

pub fn clean_host(s: &str) -> Option<String> {
    let s = s.trim().trim_start_matches("https://").trim_start_matches("http://");
    let s = s.split(['/', '?', '#']).next()?.to_ascii_lowercase();
    let s = s.trim_start_matches("www.").to_string();
    let ok = !s.is_empty()
        && s.len() <= 253
        && s.contains('.')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    ok.then_some(s)
}

pub fn valid_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

pub fn clean_look(v: &Value) -> Value {
    let pick = |key: &str, choices: &[&str], default: &str| -> String {
        v[key].as_str().filter(|s| choices.contains(s)).unwrap_or(default).to_string()
    };
    let color = |key: &str| v[key].as_str().filter(|s| valid_hex(s)).map(|s| s.to_ascii_lowercase());
    json!({
        "enabled": v["enabled"].as_bool().unwrap_or(false),
        "accent": color("accent").unwrap_or("#4f7cff".into()),
        "base": color("base").unwrap_or("#20242d".into()),
        "radius": v["radius"].as_u64().unwrap_or(10).min(18),
        "tabs": pick("tabs", &["rounded", "pill", "square", "underline"], "rounded"),
        "address": pick("address", &["soft", "outline", "floating"], "soft"),
        "font": pick("font", &["system", "rounded", "serif", "mono"], "system"),
        "glass": v["glass"].as_bool().unwrap_or(false),
    })
}

pub(crate) fn today() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let t = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}

fn idle_seconds() -> u64 {
    use windows::Win32::{
        System::SystemInformation::GetTickCount,
        UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
    };
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        if GetLastInputInfo(&mut info).as_bool() {
            return (GetTickCount().wrapping_sub(info.dwTime) / 1000) as u64;
        }
    }
    0
}

pub(crate) fn dpapi(data: &[u8], protect: bool) -> Option<Vec<u8>> {
    use windows::Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
        },
    };
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let ok = if protect {
            CryptProtectData(&input, &HSTRING::from("Orbit autofill"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        } else {
            CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        };
        if ok.is_err() || output.pbData.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(output.pbData.cast())));
        Some(bytes)
    }
}

fn private_mib(pid: u32) -> f64 {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::{
            ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX},
            Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    };
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return 0.0 };
        let mut m = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
        let ok = GetProcessMemoryInfo(handle, (&mut m as *mut PROCESS_MEMORY_COUNTERS_EX).cast::<PROCESS_MEMORY_COUNTERS>(), m.cb).is_ok();
        let _ = CloseHandle(handle);
        if ok { m.PrivateUsage as f64 / 1048576.0 } else { 0.0 }
    }
}

/// Trims the working set of the browser engine's processes (pages come back
/// from the page file on demand). Returns how many processes were trimmed.
fn trim(pids: &[u32]) -> usize {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::{
            ProcessStatus::EmptyWorkingSet,
            Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SET_QUOTA},
        },
    };
    let mut n = 0;
    for &pid in pids {
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_INFORMATION, false, pid) {
                if EmptyWorkingSet(h).is_ok() {
                    n += 1;
                }
                let _ = CloseHandle(h);
            }
        }
    }
    n
}

fn tr(lang: &str, key: &str) -> &'static str {
    let pl = lang == "pl";
    let (en, pol, es, ru, de) = match key {
        "search" => ("Search with image", "Szukaj obrazem", "Buscar con imagen", "Искать по изображению", "Mit Bild suchen"),
        "open" => ("Open image in new tab", "Otwórz obraz w nowej karcie", "Abrir imagen en una pestaña nueva", "Открыть изображение в новой вкладке", "Bild in neuem Tab öffnen"),
        "peek" => ("Preview link", "Podgląd linku", "Vista previa del enlace", "Предпросмотр ссылки", "Linkvorschau"),
        _ => ("", "", "", "", ""),
    };
    if pl {
        return pol;
    }
    match lang {
        "es" => es,
        "ru" => ru,
        "de" => de,
        _ => en,
    }
}

/// Reverse image search providers. The image address is only sent when the
/// user picks one of these menu entries.
pub fn image_search_url(provider: &str, image: &str) -> Option<String> {
    if !web_url(image) || image.len() > 4096 {
        return None;
    }
    let q: String = url::form_urlencoded::byte_serialize(image.as_bytes()).collect();
    Some(match provider {
        "lens" => format!("https://lens.google.com/uploadbyurl?url={q}"),
        "bing" => format!("https://www.bing.com/images/search?view=detailv2&iss=sbi&q=imgurl:{q}"),
        "tineye" => format!("https://tineye.com/search?url={q}"),
        "yandex" => format!("https://yandex.com/images/search?rpt=imageview&url={q}"),
        _ => return None,
    })
}

/// Adds "Search with image" and "Open image in new tab" to the context menu of
/// images in web pages.
pub fn install_image_menu(view: &WebView, proxy: EventLoopProxy<Event>, lang: String) {
    unsafe {
        let Ok(core) = view.webview().cast::<ICoreWebView2_11>() else { return };
        let Ok(env) = view.environment().cast::<ICoreWebView2Environment9>() else { return };
        let _ = core.add_ContextMenuRequested(
            &ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let target = args.ContextMenuTarget()?;
                let mut kind = COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND::default();
                target.Kind(&mut kind)?;
                if kind != COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND_IMAGE {
                    return Ok(());
                }
                let mut has = windows::core::BOOL(0);
                target.HasSourceUri(&mut has)?;
                if !has.as_bool() {
                    return Ok(());
                }
                let mut raw = PWSTR::null();
                target.SourceUri(&mut raw)?;
                let src = take_pwstr(raw);
                if !web_url(&src) || src.len() > 4096 {
                    return Ok(());
                }
                let items = args.MenuItems()?;
                let make = |label: &str, kind: COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND| {
                    env.CreateContextMenuItem(&HSTRING::from(label), None, kind)
                };
                let menu = make(tr(&lang, "search"), COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SUBMENU)?;
                let children = menu.Children()?;
                for (i, (name, provider)) in [("Google Lens", "lens"), ("Bing", "bing"), ("TinEye", "tineye"), ("Yandex", "yandex")].into_iter().enumerate() {
                    let item = make(name, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND)?;
                    let (p, src) = (proxy.clone(), src.clone());
                    item.add_CustomItemSelected(
                        &CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
                            if let Some(url) = image_search_url(provider, &src) {
                                let _ = p.send_event(Event::Open(url));
                            }
                            Ok(())
                        })),
                        &mut 0,
                    )?;
                    children.InsertValueAtIndex(i as u32, &item)?;
                }
                let open = make(tr(&lang, "open"), COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND)?;
                let (p, s) = (proxy.clone(), src.clone());
                open.add_CustomItemSelected(
                    &CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
                        let _ = p.send_event(Event::Open(s.clone()));
                        Ok(())
                    })),
                    &mut 0,
                )?;
                let separator = make("", COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR)?;
                items.InsertValueAtIndex(0, &open)?;
                items.InsertValueAtIndex(1, &menu)?;
                items.InsertValueAtIndex(2, &separator)?;
                Ok(())
            })),
            &mut 0,
        );
    }
}

/// Freeze/discard check: a page counts as having unsaved input only when the
/// user actually typed into it (scripts filling fields no longer block it).
pub const SAFE_CHECK: &str = "(()=>{try{if(document.pictureInPictureElement||window.documentPictureInPicture?.window)return false;if(document.querySelector('input[type=file]')?.files?.length)return false;const s=window.__orbitTyped20;if(!s)return true;if(s.frame)return false;return !Array.from(document.querySelectorAll('input,textarea,select')).some(e=>e.type==='checkbox'||e.type==='radio'?e.checked!==e.defaultChecked:e.tagName==='SELECT'?Array.from(e.options).some(o=>o.selected!==o.defaultSelected):!['button','submit','reset','hidden','file'].includes(e.type)&&(e.value!==e.defaultValue||(e.type==='password'&&e.value.length>0)))&&!Array.from(document.querySelectorAll('[contenteditable=true],[contenteditable=\"\"]')).some(e=>e.textContent.trim().length>0)}catch{return false}})()";

fn test_focus() -> bool {
    std::env::var_os("ORBIT_TEST_DATA").is_some() && std::env::var_os("ORBIT_TEST_FOCUS").is_some()
}

impl Engine {
    fn focused20(&self) -> bool {
        self.window.has_focus() || test_focus()
    }

    pub fn init20(&mut self) {
        if self.incognito {
            return;
        }
        let read = |name: &str| -> Value {
            std::fs::read(self.store.dir.join(format!("{name}.json")))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or(Value::Null)
        };
        let memory = read("memory20");
        self.x20.soft_limit = memory["softLimit"].as_bool().unwrap_or(false);
        self.x20.soft_mib = memory["softMiB"].as_u64().map(|n| n.clamp(512, 16384) as u32).unwrap_or(2048);
        self.x20.auto_minutes = memory["autoMinutes"].as_u64().filter(|n| [0, 5, 10, 15, 30, 60].contains(n)).unwrap_or(15) as u32;
        self.x20.split_vertical = memory["splitVertical"].as_bool().unwrap_or(false);
        if let Some(days) = read("site-time").as_object() {
            for (day, hosts) in days.iter().rev().take(TIME_DAYS) {
                if let Some(hosts) = hosts.as_object() {
                    let map = hosts.iter().take(2000).filter_map(|(h, s)| Some((h.clone(), s.as_u64()?))).collect();
                    self.x20.time.insert(day.clone(), map);
                }
            }
        }
        if let Some(limits) = read("time-limits").as_object() {
            for (host, minutes) in limits.iter().take(MAX_LIMITS) {
                if let (Some(h), Some(m)) = (clean_host(host), minutes.as_u64()) {
                    self.x20.limits.insert(h, m.clamp(1, 1440) as u32);
                }
            }
        }
        let look = read("look");
        if !look.is_null() {
            self.x20.look = clean_look(&look);
        } else {
            self.x20.look = clean_look(&json!({}));
        }
        if let Ok(bytes) = std::fs::read(self.store.dir.join("autofill.dat")) {
            if let Some(plain) = dpapi(&bytes, false) {
                if let Ok(Value::Array(list)) = serde_json::from_slice::<Value>(&plain) {
                    self.x20.profiles = list.iter().filter_map(clean_profile).take(MAX_PROFILES).collect();
                }
            }
        }
    }

    fn save_memory20(&self) {
        self.save(
            "memory20",
            &json!({"softLimit":self.x20.soft_limit,"softMiB":self.x20.soft_mib,"autoMinutes":self.x20.auto_minutes,"splitVertical":self.x20.split_vertical}),
        );
    }

    fn save_profiles20(&self) {
        if self.incognito {
            return;
        }
        let plain = serde_json::to_vec(&self.x20.profiles).unwrap_or_default();
        match dpapi(&plain, true) {
            Some(data) => {
                if std::fs::write(self.store.dir.join("autofill.dat"), data).is_err() {
                    self.notice("Nie udało się zapisać danych autouzupełniania.");
                }
            }
            None => self.notice("Windows nie zaszyfrował danych autouzupełniania."),
        }
    }

    pub fn document_script20(&self) -> String {
        let config = json!({
            "autofill": !self.x20.profiles.is_empty() && !self.incognito,
            "peek": true,
            "lang": self.store.preferences.ui_language,
        });
        format!("({})({});", include_str!("../ui/page20.js"), config)
    }

    /// The split pair is kept while the user looks at other tabs; it is only
    /// shown when one of its tabs is active.
    pub fn split_shown20(&self) -> Option<[u64; 2]> {
        self.extra.split.filter(|p| p.contains(&self.active))
    }

    pub fn state20(&self) -> Value {
        let day = today();
        let today_map = self.x20.time.get(&day);
        let active_host = self.active_tab().and_then(|t| features18::site_host(&t.url));
        json!({
            "memory": {
                "softLimit": self.x20.soft_limit,
                "softMiB": self.x20.soft_mib,
                "autoMinutes": self.x20.auto_minutes,
                "hardLimit": self.store.preferences.ram_budget_enabled,
                "tabs": self.x20.tab_mem.iter().map(|(k, v)| (k.to_string(), json!((v * 10.0).round() / 10.0))).collect::<serde_json::Map<_, _>>(),
                "groups": self.x20.groups,
                "released": self.x20.released,
                "releasing": !self.x20.release_queue.is_empty() || self.x20.release_before.is_some(),
            },
            "split": {"pair": self.extra.split, "shown": self.split_shown20(), "vertical": self.x20.split_vertical},
            "look": self.x20.look,
            "autofillCount": self.x20.profiles.len(),
            "time": {
                "activeHost": active_host,
                "activeSeconds": active_host.as_ref().and_then(|h| today_map.and_then(|m| m.get(h))).copied().unwrap_or(0),
                "activeLimit": active_host.as_ref().and_then(|h| self.x20.limits.get(h)),
            },
            "peek": self.x20.peek.as_ref().map(|p| json!({"url":p.url,"title":p.title})),
        })
    }

    pub fn panel_state20(&self, route: &str, state: &mut Value) {
        if self.extra.streamer {
            return;
        }
        match route {
            "screen-time" => {
                let days: Vec<_> = self.x20.time.iter().rev().take(14).map(|(d, m)| json!({"day":d,"hosts":m})).collect();
                state["x20"]["screenTime"] = json!({"today": today(), "days": days, "limits": self.x20.limits});
            }
            "autofill" | "autofill-pick" | "settings" => {
                state["x20"]["profiles"] = json!(self.x20.profiles);
            }
            _ => {}
        }
    }

    pub fn layout20(&self, route: &str, w: f64, h: f64) -> Option<(f64, f64, f64, f64)> {
        match route {
            "peek" => {
                let x = self.rail();
                let y = self.base_height20();
                Some((x, y, (w - x).max(1.0), (h - y).max(1.0)))
            }
            "autofill-pick" => {
                let (_, _, (ax, ay)) = self.x20.autofill_target.clone()?;
                let height = (86.0 + self.x20.profiles.len().clamp(1, 6) as f64 * 58.0).min(h - 20.0);
                let x = ax.clamp(4.0, (w - 324.0).max(4.0));
                let y = if ay + height + 8.0 > h { (ay - height - 40.0).max(4.0) } else { ay };
                Some((x, y, 320.0, height))
            }
            _ => None,
        }
    }

    fn base_height20(&self) -> f64 {
        self.metrics16()["chrome"].as_f64().unwrap_or(124.)
    }

    pub fn peek_bounds20(&self) -> Option<(f64, f64, f64, f64)> {
        let panel = self.app_panel.as_ref().filter(|p| p.route == "peek")?;
        let _ = panel;
        let logical = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
        let (x, y, w, h) = self.layout20("peek", logical.width, logical.height)?;
        let cw = (w * 0.86).clamp(320.0, 1280.0).min(w - 24.0);
        let ch = (h - 40.0).max(200.0);
        let cx = x + (w - cw) / 2.0;
        let cy = y + 20.0;
        Some((cx, cy + 52.0, cw, (ch - 52.0).max(100.0)))
    }

    pub fn layout_peek20(&self) {
        if let (Some(peek), Some((x, y, w, h))) = (&self.x20.peek, self.peek_bounds20()) {
            let _ = peek.view.set_bounds(Rect {
                position: wry::dpi::LogicalPosition::new(x, y).into(),
                size: wry::dpi::LogicalSize::new(w, h).into(),
            });
            let _ = peek.view.set_visible(self.app_panel.as_ref().is_some_and(|p| p.ready));
            native::front(&peek.view);
        }
    }

    fn open_peek20(&mut self, url: &str) {
        if !web_url(url) || native_internal(url) || url.len() > 8192 {
            return;
        }
        self.x20.peek = None;
        let p = self.proxy.clone();
        let p2 = self.proxy.clone();
        let p3 = self.proxy.clone();
        let background = if self.dark() { (23, 27, 36, 255) } else { (255, 255, 255, 255) };
        let result = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_environment(self.chrome.environment())
            .with_profile_name("OrbitWeb")
            .with_incognito(self.incognito)
            .with_https_scheme(true)
            .with_visible(false)
            .with_autoplay(false)
            .with_general_autofill_enabled(false)
            .with_permission_handler(|_| PermissionResponse::Deny)
            .with_initialization_script("addEventListener('keydown',e=>{if(e.key==='Escape'&&e.isTrusted){try{window.ipc.postMessage(JSON.stringify({type:'peek-close'}))}catch{}}},true);")
            .with_ipc_handler(move |request| {
                if request.body().contains("peek-close") {
                    let _ = p.send_event(Event::Feature20("peek-close".into(), Value::Null));
                }
            })
            .with_navigation_handler(move |url| web_url(&url) && !native_internal(&url))
            .with_document_title_changed_handler(move |title| {
                let _ = p2.send_event(Event::Feature20("peek-title".into(), json!(title)));
            })
            .with_new_window_req_handler(move |url, _| {
                if web_url(&url) && !native_internal(&url) {
                    let _ = p3.send_event(Event::Open(url));
                }
                NewWindowResponse::Deny
            })
            .with_background_color(background)
            .with_url(url)
            .build_as_child(&self.window);
        match result {
            Ok(view) => {
                let _ = view.set_theme(self.website_theme16());
                let _ = protection::install(&view, PEEK_ID, self.protection.clone(), self.proxy.clone());
                self.x20.peek = Some(Peek { view, url: url.to_string(), title: url.to_string() });
                self.open_app("orbit://peek", false);
                self.layout_peek20();
            }
            Err(e) => self.notice(&format!("Nie można otworzyć podglądu: {e}")),
        }
    }

    pub fn close_peek20(&mut self) {
        self.x20.peek = None;
        if self.app_panel.as_ref().is_some_and(|p| p.route == "peek") {
            self.close_app();
        }
    }

    /// Messages from page20.js inside web pages (untrusted).
    pub fn page_message20(&mut self, sender: u64, body: &Value) -> bool {
        let kind = body["type"].as_str().unwrap_or("");
        if !kind.starts_with("page20-") {
            return false;
        }
        let Some(tab) = self.tabs.iter().find(|t| t.id == sender) else { return true };
        if sender != self.active && !self.split_shown20().is_some_and(|p| p.contains(&sender)) {
            return true;
        }
        let url = tab.url.clone();
        let host = features18::site_host(&url);
        match kind {
            "page20-peek" => {
                if self.x20.peek_at.is_some_and(|t| t.elapsed() < Duration::from_millis(1200)) || !self.focused20() {
                    return true;
                }
                self.x20.peek_at = Some(Instant::now());
                if let Some(link) = body["value"].as_str() {
                    let link = link.to_string();
                    self.open_peek20(&link);
                }
            }
            "page20-autofill" if !self.x20.profiles.is_empty() && !self.incognito => {
                let r = &body["value"];
                let (Some(x), Some(y)) = (r["x"].as_f64(), r["bottom"].as_f64()) else { return true };
                let Some(view) = &tab.view else { return true };
                let mut rect = windows::Win32::Foundation::RECT::default();
                unsafe {
                    let _ = view.controller().Bounds(&mut rect);
                }
                let scale = self.window.scale_factor();
                let ax = rect.left as f64 / scale + x.clamp(0.0, 10000.0);
                let ay = rect.top as f64 / scale + y.clamp(0.0, 10000.0) + 6.0;
                self.x20.autofill_target = Some((sender, url, (ax, ay)));
                self.open_app("orbit://autofill-pick", false);
            }
            "page20-time-extra" => {
                if let Some(h) = host {
                    self.x20.extra_until.insert(h, Instant::now() + Duration::from_secs(5 * 60));
                    self.x20.limited_shown.remove(&sender);
                }
            }
            "page20-time-close" => {
                self.action("close-tab", json!(sender));
            }
            _ => {}
        }
        true
    }

    pub fn event20(&mut self, kind: &str, value: Value) {
        match kind {
            "procs" => self.apply_procs20(&value),
            "heap" => {
                if let (Some(id), Some(mib)) = (value["id"].as_u64(), value["mib"].as_f64()) {
                    self.x20.tab_mem.insert(id, mib);
                }
            }
            "peek-close" => self.close_peek20(),
            "peek-title" => {
                if let Some(peek) = &mut self.x20.peek {
                    peek.title = value.as_str().unwrap_or("").chars().take(300).collect();
                    if let Ok(url) = peek.view.url() {
                        peek.url = url;
                    }
                }
                self.broadcast();
            }
            other => self.event21(other, value),
        }
    }

    fn request_procs20(&mut self) {
        // JS heap of every live tab (WebView2 cannot map renderer processes to tabs reliably)
        let live: Vec<u64> = self.tabs.iter().filter(|t| t.view.is_some()).map(|t| t.id).collect();
        self.x20.tab_mem.retain(|id, _| live.contains(id));
        for tab in &self.tabs {
            let Some(view) = &tab.view else { continue };
            if tab.sleeping || tab.suspend_pending {
                continue;
            }
            let proxy = self.proxy.clone();
            let id = tab.id;
            let _ = view.evaluate_script_with_callback(
                "(()=>{try{const m=performance.memory;return m?Math.round(m.usedJSHeapSize/104857.6)/10+document.getElementsByTagName('*').length*0.0006:0}catch{return 0}})()",
                move |r| {
                    if let Ok(mib) = r.parse::<f64>() {
                        let _ = proxy.send_event(Event::Feature20("heap".into(), json!({"id":id,"mib":mib})));
                    }
                },
            );
        }
        let proxy = self.proxy.clone();
        unsafe {
            let Ok(env) = self.chrome.environment().cast::<ICoreWebView2Environment13>() else { return };
            let _ = env.GetProcessExtendedInfos(&GetProcessExtendedInfosCompletedHandler::create(Box::new(
                move |_, list| {
                    let Some(list) = list else { return Ok(()) };
                    let mut count = 0;
                    list.Count(&mut count)?;
                    let mut procs = Vec::new();
                    for i in 0..count.min(200) {
                        let info = list.GetValueAtIndex(i)?.ProcessInfo()?;
                        let (mut pid, mut kind) = (0i32, COREWEBVIEW2_PROCESS_KIND::default());
                        info.ProcessId(&mut pid)?;
                        info.Kind(&mut kind)?;
                        procs.push(json!({"pid":pid,"kind":kind.0}));
                    }
                    let _ = proxy.send_event(Event::Feature20("procs".into(), json!({"procs":procs})));
                    Ok(())
                },
            )));
        }
    }

    fn apply_procs20(&mut self, value: &Value) {
        let (mut pages, mut engine) = (0.0, 0.0);
        for p in value["procs"].as_array().into_iter().flatten() {
            let mib = private_mib(p["pid"].as_u64().unwrap_or(0) as u32);
            if p["kind"].as_i64() == Some(COREWEBVIEW2_PROCESS_KIND_RENDERER.0 as i64) {
                pages += mib;
            } else {
                engine += mib;
            }
        }
        let orbit = private_mib(std::process::id());
        self.x20.groups = json!({"pages":pages.round(),"engine":engine.round(),"orbit":orbit.round()});
    }

    fn eligible_release20(&self) -> Vec<u64> {
        let shown = self.split_shown20();
        let mut list: Vec<&Tab> = self
            .tabs
            .iter()
            .filter(|t| {
                t.id != self.active
                    && !shown.is_some_and(|p| p.contains(&t.id))
                    && !self.extra.inspector.has(t.id)
                    && !t.pinned
                    && !t.protected
                    && !t.loading
                    && !t.discarded
                    && !t.frozen
                    && t.view.is_some()
            })
            .filter(|t| !native::audio_playing(t.view.as_ref().unwrap()))
            .collect();
        list.sort_by_key(|t| t.last_active);
        list.iter().map(|t| t.id).collect()
    }

    pub fn tick20(&mut self) {
        // per-tab memory every 3 s
        if self.x20.last_procs.elapsed() >= Duration::from_secs(3) {
            self.x20.last_procs = Instant::now();
            self.request_procs20();
        }
        // releasing memory one tab at a time
        if !self.discard_pending {
            if let Some(id) = self.x20.release_queue.pop() {
                self.request_discard(id, false);
            } else if let Some((before, at)) = self.x20.release_before {
                if at.elapsed() > Duration::from_secs(3) {
                    let mut pids = self.monitor.engine_pids.clone();
                    pids.push(std::process::id());
                    trim(&pids);
                    let after = self.monitor.sample.private_mi_b;
                    self.x20.release_before = None;
                    self.x20.released = Some(json!({"freed":(before - after).max(0.0).round(),"at":now()}));
                    self.broadcast();
                }
            }
        }
        // soft RAM limit
        if self.x20.soft_limit
            && !self.discard_pending
            && self.x20.release_queue.is_empty()
            && self.monitor.sample.private_mi_b > self.x20.soft_mib as f64
        {
            if let Some(id) = self.eligible_release20().first().copied() {
                self.request_discard(id, false);
            }
        }
        self.time_tick20();
    }

    fn time_tick20(&mut self) {
        let elapsed = self.x20.last_time.elapsed();
        if elapsed < Duration::from_secs(1) {
            return;
        }
        self.x20.last_time = Instant::now();
        if self.incognito || self.extra.streamer {
            return;
        }
        let secs = elapsed.as_secs().min(5);
        let focused = self.focused20();
        let ids: Vec<u64> = self.split_shown20().map(|p| p.to_vec()).unwrap_or_else(|| vec![self.active]);
        let day = today();
        let mut counted = Vec::new();
        for id in ids {
            let Some(tab) = self.tabs.iter().find(|t| t.id == id) else { continue };
            let Some(host) = features18::site_host(&tab.url) else { continue };
            let audible = tab.view.as_ref().is_some_and(native::audio_playing);
            if !(focused && (test_focus() || idle_seconds() < 120)) && !audible {
                continue;
            }
            if counted.contains(&host) {
                continue;
            }
            counted.push(host.clone());
            let entry = self.x20.time.entry(day.clone()).or_default();
            if entry.len() < 2000 || entry.contains_key(&host) {
                *entry.entry(host.clone()).or_default() += secs;
            }
            self.x20.time_dirty += 1;
            // daily limit
            if let Some(limit) = self.x20.limits.get(&host).copied() {
                let used = entry.get(&host).copied().unwrap_or(0);
                let extra = self.x20.extra_until.get(&host).is_some_and(|t| *t > Instant::now());
                if used >= limit as u64 * 60 && !extra && self.x20.limited_shown.get(&id) != Some(&host) {
                    self.x20.limited_shown.insert(id, host.clone());
                    if let Some(view) = &tab.view {
                        let _ = view.evaluate_script(&format!(
                            "window.__orbitPage20?.limit({})",
                            json!({"host":host,"minutes":limit})
                        ));
                    }
                }
            }
        }
        while self.x20.time.len() > TIME_DAYS {
            let first = self.x20.time.keys().next().cloned().unwrap();
            self.x20.time.remove(&first);
        }
        if self.x20.time_dirty >= 30 {
            self.x20.time_dirty = 0;
            self.save("site-time", &self.x20.time);
        }
    }

    pub fn flush20(&mut self) {
        if self.x20.time_dirty > 0 {
            self.save("site-time", &self.x20.time);
        }
    }

    fn fill20(&mut self, index: usize) {
        let Some((tab_id, url, _)) = self.x20.autofill_target.take() else { return };
        let Some(profile) = self.x20.profiles.get(index).cloned() else { return };
        self.close_app();
        if let Some(tab) = self.tabs.iter().find(|t| t.id == tab_id && t.url == url) {
            if let Some(view) = &tab.view {
                let _ = view.focus();
                let _ = view.evaluate_script(&format!("window.__orbitPage20?.fill({profile})"));
            }
        }
    }

    pub fn action20(&mut self, action: &str, value: &Value) -> bool {
        match action {
            "memory-settings" => {
                if let Some(b) = value["softLimit"].as_bool() {
                    self.x20.soft_limit = b;
                }
                if let Some(n) = value["softMiB"].as_u64() {
                    self.x20.soft_mib = (n.clamp(512, 16384) as u32 / 128) * 128;
                }
                if let Some(n) = value["autoMinutes"].as_u64().filter(|n| [0, 5, 10, 15, 30, 60].contains(n)) {
                    self.x20.auto_minutes = n as u32;
                }
                if let Some(b) = value["hardLimit"].as_bool() {
                    self.store.preferences.ram_budget_enabled = b;
                }
                // the Windows hard cap sits above the soft limit as a safety net
                self.store.preferences.ram_budget_mi_b = (self.x20.soft_mib + 1024).min(16384);
                let prefs = self.store.preferences.clone();
                self.save("preferences", &prefs);
                self.monitor.apply_ram(prefs.ram_budget_enabled, prefs.ram_budget_mi_b);
                self.save_memory20();
            }
            "memory-release" => {
                let list = self.eligible_release20();
                for tab in &self.tabs {
                    if tab.id != self.active {
                        if let Some(view) = &tab.view {
                            let _ = view.set_memory_usage_level(MemoryUsageLevel::Low);
                        }
                    }
                }
                if let Some(panel) = &self.idle_panel {
                    let _ = panel.view.set_memory_usage_level(MemoryUsageLevel::Low);
                }
                self.x20.release_queue = list.into_iter().rev().collect();
                self.x20.release_before = Some((self.monitor.sample.private_mi_b, Instant::now()));
                self.x20.released = None;
            }
            "freeze-tab-force" => {
                if let Some(id) = value.as_u64() {
                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                        tab.form_protected = false;
                    }
                    if id == self.active {
                        self.freeze_tab(id);
                    } else {
                        let url = self.tabs.iter().find(|t| t.id == id).map(|t| t.url.clone()).unwrap_or_default();
                        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id && t.view.is_some() && !t.frozen) {
                            tab.freeze_pending = true;
                            if let Some(view) = &tab.view {
                                native::resume(view);
                            }
                            assets::copy_image(&format!("tab-{id}"), format!("frozen-{id}"));
                            self.freeze_checked(id, &url, true);
                        }
                    }
                }
            }
            "split-orientation" => {
                self.x20.split_vertical = value.as_bool().unwrap_or(!self.x20.split_vertical);
                self.save_memory20();
                self.layout();
            }
            "split-close-side" => {
                if let Some(pair) = self.extra.split {
                    let keep = if value.as_u64() == Some(0) { pair[1] } else { pair[0] };
                    self.extra.split = None;
                    self.select(keep);
                    self.layout();
                }
            }
            "split-new" => {
                let Some(text) = value["url"].as_str().filter(|s| !s.trim().is_empty()) else { return true };
                let side = value["side"].as_str().unwrap_or("right").to_string();
                if let Some(v) = value["vertical"].as_bool() {
                    self.x20.split_vertical = v;
                    self.save_memory20();
                }
                let base = self.context_tab;
                let Some(url) = resolve(text, &self.store.preferences.search_engine).filter(|u| web_url(u)) else {
                    self.notice("Wpisz adres strony internetowej.");
                    return true;
                };
                self.new_tab(url);
                let other = self.active;
                self.context_tab = base;
                self.create_split(other, &side);
            }
            "split-pick" => {
                if let Some(v) = value["vertical"].as_bool() {
                    self.x20.split_vertical = v;
                    self.save_memory20();
                }
                let id = value["id"].as_u64().unwrap_or(0);
                let side = value["side"].as_str().unwrap_or("right").to_string();
                self.create_split(id, &side);
            }
            "time-limit" => {
                let Some(host) = value["host"].as_str().and_then(clean_host) else {
                    self.notice("Wpisz poprawną domenę, np. youtube.com.");
                    return true;
                };
                match value["minutes"].as_u64() {
                    Some(m) if m > 0 => {
                        if self.x20.limits.len() >= MAX_LIMITS && !self.x20.limits.contains_key(&host) {
                            return true;
                        }
                        self.x20.limits.insert(host.clone(), m.clamp(1, 1440) as u32);
                    }
                    _ => {
                        self.x20.limits.remove(&host);
                    }
                }
                self.x20.limited_shown.retain(|_, h| *h != host);
                self.save("time-limits", &self.x20.limits);
            }
            "time-reset" => {
                self.x20.time.clear();
                self.x20.time_dirty = 0;
                self.save("site-time", &self.x20.time);
            }
            "autofill-save" => {
                let Some(profile) = clean_profile(value) else {
                    self.notice("Uzupełnij przynajmniej jedno pole.");
                    return true;
                };
                match value["index"].as_u64().map(|i| i as usize) {
                    Some(i) if i < self.x20.profiles.len() => self.x20.profiles[i] = profile,
                    _ if self.x20.profiles.len() < MAX_PROFILES => self.x20.profiles.push(profile),
                    _ => {
                        self.notice("Możesz zapisać najwyżej 12 profili.");
                        return true;
                    }
                }
                self.save_profiles20();
                self.refresh_scripts19();
            }
            "autofill-delete" => {
                if let Some(i) = value.as_u64().map(|i| i as usize).filter(|i| *i < self.x20.profiles.len()) {
                    self.x20.profiles.remove(i);
                    self.save_profiles20();
                    self.refresh_scripts19();
                }
            }
            "autofill-fill" => {
                if let Some(i) = value.as_u64() {
                    self.fill20(i as usize);
                }
            }
            "peek-open-tab" | "peek-open-background" => {
                if let Some(peek) = self.x20.peek.take() {
                    let url = peek.view.url().unwrap_or(peek.url);
                    drop(peek.view);
                    self.close_app();
                    if action == "peek-open-tab" {
                        self.new_tab(url);
                    } else {
                        let current = self.active;
                        self.new_tab(url);
                        self.select(current);
                    }
                }
            }
            "peek-close" => self.close_peek20(),
            "peek-link" => {
                if let Some(url) = value.as_str() {
                    let url = url.to_string();
                    self.open_peek20(&url);
                }
            }
            "look" => {
                self.x20.look = clean_look(value);
                self.save("look", &self.x20.look);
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
    fn hosts_and_colors_are_validated() {
        assert_eq!(clean_host("https://www.YouTube.com/watch?v=1").as_deref(), Some("youtube.com"));
        assert_eq!(clean_host("localhost"), None);
        assert_eq!(clean_host("evil.com\"><script>"), None);
        assert!(valid_hex("#a1b2c3"));
        assert!(!valid_hex("red"));
        assert!(!valid_hex("#12345g"));
        let look = clean_look(&json!({"accent":"javascript:x","tabs":"weird","radius":99}));
        assert_eq!(look["accent"], "#4f7cff");
        assert_eq!(look["tabs"], "rounded");
        assert_eq!(look["radius"], 18);
    }
    #[test]
    fn profiles_are_trimmed_and_empty_ones_rejected() {
        assert!(clean_profile(&json!({"label":"Dom"})).is_none());
        let p = clean_profile(&json!({"name":" Jan\u{0} Kowalski ","email":"jan@example.com","evil":"x"})).unwrap();
        assert_eq!(p["name"], "Jan Kowalski");
        assert!(p.get("evil").is_none());
    }
    #[test]
    fn image_search_only_for_web_images() {
        assert!(image_search_url("lens", "https://example.com/a.png").unwrap().contains("lens.google.com"));
        assert!(image_search_url("lens", "data:image/png;base64,AAA").is_none());
        assert!(image_search_url("other", "https://example.com/a.png").is_none());
    }
}
