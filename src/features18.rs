//! Orbit 0.18 (extended in 0.19): address bar suggestions, session restore, page QR code,
//! site permissions, notes, forced dark pages, media controls and
//! protection statistics.
use super::*;
use std::collections::{BTreeMap, HashSet};
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, GetNonDefaultPermissionSettingsCompletedHandler,
    Microsoft::Web::WebView2::Win32::*, SetPermissionStateCompletedHandler,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::core::{HSTRING, Interface, PWSTR};

const MAX_NOTES: usize = 300;
const MAX_NOTE_CHARS: usize = 20_000;

pub const PERMISSIONS: &[(&str, COREWEBVIEW2_PERMISSION_KIND)] = &[
    ("camera", COREWEBVIEW2_PERMISSION_KIND_CAMERA),
    ("microphone", COREWEBVIEW2_PERMISSION_KIND_MICROPHONE),
    ("geolocation", COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION),
    ("notifications", COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS),
    ("clipboard", COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ),
    ("downloads", COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS),
    ("autoplay", COREWEBVIEW2_PERMISSION_KIND_AUTOPLAY),
];

#[derive(Default)]
pub struct Extra18 {
    pub omnibox: Vec<Value>,
    pub omnibox_query: String,
    pub omnibox_selected: i64,
    pub anchor: [f64; 4],
    pub qr: Value,
    pub site: Value,
    pub notes: Vec<Value>,
    notes_loaded: bool,
    pub dark_sites: Vec<String>,
    pub media_tab: Option<u64>,
    pub media_playing: bool,
    pub session_offer: Option<Vec<Value>>,
    session_signature: String,
    stats_saved: Option<Instant>,
}

fn take(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let value = unsafe { p.to_string().unwrap_or_default() };
    unsafe { CoTaskMemFree(Some(p.0 as _)) };
    value
}

/// "YYYY-MM-DD" in UTC.
pub fn today() -> String {
    let days = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        / 86_400) as i64;
    date_from_days(days)
}
pub fn date_from_days(days: i64) -> String {
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02}", if m <= 2 { y + 1 } else { y }, m, d)
}
pub(crate) fn days_now() -> i64 {
    (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        / 86_400) as i64
}

pub fn site_host(url: &str) -> Option<String> {
    url::Url::parse(url)
        .ok()
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_lowercase()))
}
fn origin(url: &str) -> Option<String> {
    url::Url::parse(url)
        .ok()
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .map(|u| u.origin().ascii_serialization())
}
fn clean_text(text: &str, limit: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .take(limit)
        .collect()
}

/// Ranked list for the address bar dropdown.
pub fn omnibox_items(
    query: &str,
    tabs: &[(u64, String, String)],
    bookmarks: &[Value],
    history: &[Value],
    engine: &str,
) -> Vec<Value> {
    let q = query.trim();
    if q.is_empty() || q.chars().count() > 300 {
        return Vec::new();
    }
    let needle = q.to_lowercase();
    let words: Vec<&str> = needle.split_whitespace().collect();
    let matches = |title: &str, url: &str| {
        let hay = format!("{} {}", title.to_lowercase(), url.to_lowercase());
        words.iter().all(|w| hay.contains(w))
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let looks_like_url = !q.contains(' ') && (q.contains('.') || q.starts_with("localhost"));
    if looks_like_url {
        let url = if q.contains("://") { q.to_string() } else { format!("https://{q}") };
        out.push(json!({"kind":"url","title":q,"url":url}));
        seen.insert(url);
    }
    let search = match engine {
        "google" => "Google",
        "bing" => "Bing",
        "brave" => "Brave Search",
        "ecosia" => "Ecosia",
        "startpage" => "Startpage",
        "yandex" => "Yandex",
        "custom" => "Orbit",
        _ => "DuckDuckGo",
    };
    out.push(json!({"kind":"search","title":q,"url":q,"engine":search}));
    for (id, title, url) in tabs {
        if out.len() >= 3 + usize::from(looks_like_url) {
            break;
        }
        if web_url(url) && matches(title, url) && seen.insert(url.clone()) {
            out.push(json!({"kind":"tab","title":title,"url":url,"tab":id}));
        }
    }
    let mut add = |items: &mut dyn Iterator<Item = &Value>, kind: &str, limit: usize| {
        let mut n = 0;
        for item in items {
            if n >= limit || out.len() >= 8 {
                break;
            }
            let (Some(url), title) = (item["url"].as_str(), item["title"].as_str().unwrap_or(""))
            else {
                continue;
            };
            if matches(title, url) && seen.insert(url.to_string()) {
                out.push(json!({"kind":kind,"title":title,"url":url}));
                n += 1;
            }
        }
    };
    add(&mut bookmarks.iter(), "bookmark", 3);
    add(&mut history.iter().take(5000), "history", 8);
    out
}

pub fn qr_matrix(text: &str) -> Option<Vec<String>> {
    let code = qrcode::QrCode::with_error_correction_level(text, qrcode::EcLevel::M).ok()?;
    let width = code.width();
    let colors = code.to_colors();
    Some(
        colors
            .chunks(width)
            .map(|row| {
                row.iter()
                    .map(|c| if *c == qrcode::Color::Dark { '1' } else { '0' })
                    .collect()
            })
            .collect(),
    )
}

pub fn stats_summary(days: &BTreeMap<String, [u64; 2]>, domains: &HashMap<String, u64>) -> Value {
    let now = days_now();
    let mut last = Vec::new();
    let (mut week, mut month, mut all, mut today_n) = (0u64, 0u64, 0u64, 0u64);
    let mut ads_all = 0u64;
    for v in days.values() {
        all += v[0] + v[1];
        ads_all += v[0];
    }
    for back in 0..30 {
        let key = date_from_days(now - back);
        let v = days.get(&key).copied().unwrap_or([0, 0]);
        if back == 0 {
            today_n = v[0] + v[1];
        }
        if back < 7 {
            week += v[0] + v[1];
        }
        month += v[0] + v[1];
        if back < 14 {
            last.push(json!({"day":key,"ads":v[0],"trackers":v[1]}));
        }
    }
    last.reverse();
    let mut top: Vec<(&String, &u64)> = domains.iter().collect();
    top.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    let top: Vec<Value> = top
        .into_iter()
        .take(10)
        .map(|(d, n)| json!({"domain":d,"count":n}))
        .collect();
    json!({"today":today_n,"week":week,"month":month,"all":all,"adsAll":ads_all,"trackersAll":all-ads_all,
        "days":last,"top":top,"savedMiB":(all as f64*30.0/1024.0*10.0).round()/10.0,"savedSeconds":all/20})
}

impl Engine {
    pub fn init18(&mut self) {
        if self.incognito {
            return;
        }
        let dir = self.store.dir.clone();
        let read = |name: &str| -> Value {
            std::fs::read(dir.join(format!("{name}.json")))
                .ok()
                .filter(|b| b.len() < 8 * 1024 * 1024)
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or(Value::Null)
        };
        self.x18.dark_sites = read("dark-sites")
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .take(2000)
                    .collect()
            })
            .unwrap_or_default();
        let stats = read("protection-stats");
        {
            let mut p = self.protection.borrow_mut();
            if let Some(days) = stats["days"].as_object() {
                for (k, v) in days.iter().take(400) {
                    p.stats_days
                        .insert(k.clone(), [v[0].as_u64().unwrap_or(0), v[1].as_u64().unwrap_or(0)]);
                }
            }
            if let Some(domains) = stats["domains"].as_object() {
                for (k, v) in domains.iter().take(3000) {
                    p.stats_domains.insert(k.clone(), v.as_u64().unwrap_or(0));
                }
            }
        }
        self.load_notes();
        let session = if crate::features23::secondary() { Value::Null } else { read("session") };
        let open: HashSet<String> = self.tabs.iter().map(|t| t.url.clone()).collect();
        let tabs: Vec<Value> = session["tabs"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|t| t["url"].as_str().is_some_and(|u| web_url(u) && !open.contains(u)))
                    .take(200)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        if !tabs.is_empty() {
            self.x18.session_offer = Some(tabs);
        }
    }

    pub fn state18(&self) -> Value {
        let active = self.active_tab();
        let host = active.and_then(|t| site_host(&t.url));
        let media = self.x18.media_tab.and_then(|id| self.tabs.iter().find(|t| t.id == id)).map(|t| {
            json!({"id":t.id,"title":if self.extra.streamer {"Media".to_string()} else {t.title.clone()},
                "url":if self.extra.streamer {String::new()} else {t.url.clone()},"favicon":if self.extra.streamer {None} else {t.favicon.clone()},
                "playing":self.x18.media_playing,"muted":t.muted,"active":t.id==self.active})
        });
        json!({
            "omnibox":{"items":if self.extra.streamer {vec![]} else {self.x18.omnibox.clone()},"selected":self.x18.omnibox_selected,"query":self.x18.omnibox_query},
            "qr":self.x18.qr,
            "site":self.x18.site,
            "darkAvailable":host.is_some(),
            "darkActive":host.as_ref().is_some_and(|h| self.x18.dark_sites.contains(h)),
            "media":media,
            "session":self.x18.session_offer.as_ref().filter(|_| !self.extra.streamer).map(|t| json!({"count":t.len()})),
        })
    }

    pub fn panel_state18(&self, route: &str, state: &mut Value) {
        if route == "notes" && !self.extra.streamer {
            state["x18"]["notes"] = json!(self.x18.notes);
        }
        if route == "stats" {
            let p = self.protection.borrow();
            state["x18"]["stats"] = stats_summary(&p.stats_days, &p.stats_domains);
        }
    }

    pub fn layout18(&self, route: &str, logical_width: f64, logical_height: f64) -> Option<(f64, f64, f64, f64)> {
        let [ax, ay, aw, ah] = self.x18.anchor;
        match route {
            "omnibox" => {
                let rows = self.x18.omnibox.len().max(1) as f64;
                let width = aw.max(320.0).min(logical_width - 8.0);
                let x = ax.clamp(4.0, (logical_width - width - 4.0).max(4.0));
                Some((x, ay + ah + 4.0, width, ((12.0 + rows * 42.0) * self.css23()).min(logical_height - ay - ah - 12.0).max(60.0)))
            }
            "site-info" | "qr" => {
                let width = if route == "qr" { 300.0 } else { 340.0 };
                let height: f64 = if route == "qr" { 400.0 } else { 470.0 };
                let x = if route == "qr" { ax + aw - width } else { ax };
                let x = x.clamp(4.0, (logical_width - width - 4.0).max(4.0));
                Some((x, ay + ah + 6.0, width, height.min(logical_height - ay - ah - 16.0).max(120.0)))
            }
            _ => None,
        }
    }

    pub(crate) fn anchor_from(&mut self, value: &Value) {
        let r = &value["rect"];
        let k = self.css23();
        let n = |i: usize| r[i].as_f64().unwrap_or(0.0).clamp(0.0, 10_000.0) * k;
        self.x18.anchor = [n(0), n(1), n(2), n(3)];
    }

    pub(crate) fn route_is(&self, route: &str) -> bool {
        self.app_panel.as_ref().is_some_and(|p| p.route == route) || crate::page30::route_open() == Some(route)
    }

    pub(crate) fn push_panel_state(&self) {
        self.cards_sync30();
        self.sync_page30();
        if let Some(panel) = &self.app_panel {
            let script = format!("window.__orbitEvent?.('state',{});", self.panel_state(&panel.route));
            Self::eval_safe(&panel.view, &script);
        }
    }

    fn active_web_view(&self) -> Option<(&WebView, String)> {
        self.active_tab()
            .filter(|t| web_url(&t.url))
            .and_then(|t| t.view.as_ref().map(|v| (v, t.url.clone())))
    }

    pub fn apply_dark18(&self, id: u64) {
        let Some(tab) = self.tabs.iter().find(|t| t.id == id) else { return };
        let Some(view) = &tab.view else { return };
        let on = site_host(&tab.url).is_some_and(|h| self.x18.dark_sites.contains(&h));
        let script = format!("window.__orbitPage19?.dark({on})");
        let _ = view.evaluate_script(&script);
    }

    /// Called every ~2 seconds from the resource sampler.
    pub fn tick18(&mut self) {
        if self.incognito {
            return;
        }
        // Media: remember the tab that played audio most recently.
        let mut changed = false;
        let playing_now = self
            .tabs
            .iter()
            .filter(|t| t.view.is_some() && !t.sleeping)
            .find(|t| native::audio_playing(t.view.as_ref().unwrap()))
            .map(|t| t.id);
        match playing_now {
            Some(id) => {
                if self.x18.media_tab != Some(id) || !self.x18.media_playing {
                    self.x18.media_tab = Some(id);
                    self.x18.media_playing = true;
                    changed = true;
                }
            }
            None => {
                if self.x18.media_playing {
                    self.x18.media_playing = false;
                    changed = true;
                }
                if let Some(id) = self.x18.media_tab {
                    if !self.tabs.iter().any(|t| t.id == id && t.view.is_some()) {
                        self.x18.media_tab = None;
                        changed = true;
                    }
                }
            }
        }
        // Media details (title, artist, cover, next/previous) from the page's Media Session.
        if let Some(view) = self.x18.media_tab.and_then(|id| self.tabs.iter().find(|t| t.id == id)).and_then(|t| t.view.as_ref()) {
            let p = self.proxy.clone();
            let id = self.x18.media_tab.unwrap_or(0);
            let _ = view.evaluate_script_with_callback("window.__orbitPage19?.media()||null", move |r| {
                let meta = serde_json::from_str::<Value>(&r).unwrap_or(Value::Null);
                let _ = p.send_event(Event::Feature19("media-meta".into(), json!({"id":id,"meta":meta})));
            });
        }
        // Session: once the user is browsing, the old offer is replaced.
        if self.x18.session_offer.is_some()
            && self.tabs.iter().any(|t| web_url(&t.url) && t.view.is_some())
            && !self.route_is("menu")
        {
            self.x18.session_offer = None;
            changed = true;
        }
        if self.x18.session_offer.is_none() {
            let tabs: Vec<Value> = self
                .tabs
                .iter()
                .filter(|t| web_url(&t.url))
                .take(200)
                .map(|t| json!({"url":t.url,"title":t.title.chars().take(200).collect::<String>(),"pinned":t.pinned}))
                .collect();
            let signature = serde_json::to_string(&tabs).unwrap_or_default();
            if signature != self.x18.session_signature {
                self.x18.session_signature = signature;
                self.save("session", &json!({"tabs":tabs,"savedAt":model::now()}));
            }
        }
        // Statistics: persist at most every 30 seconds.
        let dirty = self.protection.borrow().stats_dirty;
        if dirty && self.x18.stats_saved.is_none_or(|t| t.elapsed() > Duration::from_secs(30)) {
            let value = {
                let mut p = self.protection.borrow_mut();
                p.stats_dirty = false;
                let cutoff = date_from_days(days_now() - 400);
                p.stats_days.retain(|k, _| *k >= cutoff);
                if p.stats_domains.len() > 2000 {
                    let mut all: Vec<(String, u64)> = p.stats_domains.drain().collect();
                    all.sort_by(|a, b| b.1.cmp(&a.1));
                    all.truncate(1000);
                    p.stats_domains = all.into_iter().collect();
                }
                json!({"days":p.stats_days.iter().map(|(k,v)|(k.clone(),json!(v))).collect::<serde_json::Map<_,_>>(),"domains":p.stats_domains})
            };
            self.x18.stats_saved = Some(Instant::now());
            self.save("protection-stats", &value);
            if self.route_is("stats") {
                self.push_panel_state();
            }
        }
        if changed {
            self.broadcast();
        }
    }

    fn open_tab_lazy(&mut self, url: String, title: String, pinned: bool) {
        self.next += 1;
        self.tabs.push(Tab {
            id: self.next,
            title,
            url,
            loading: false,
            error: None,
            view: None,
            allow_internal: Rc::new(Cell::new(false)),
            last_active: Instant::now(),
            sleeping: false,
            suspend_pending: false,
            discarded: true,
            protected: false,
            form_protected: false,
            manual_sleep: false,
            frozen: false,
            thawing: false,
            freeze_pending: false,
            thumbnail: false,
            capture_pending: false,
            favicon: None,
            pinned,
            muted: false,
            group: None,
        });
    }

    fn load_notes(&mut self) {
        if self.x18.notes_loaded || self.incognito {
            return;
        }
        self.x18.notes_loaded = true;
        self.x18.notes = std::fs::read(self.store.dir.join("notes.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter(|n| n["id"].is_string() && n["text"].is_string())
            .take(MAX_NOTES)
            .collect();
    }

    pub(crate) fn site_info(&mut self) {
        let Some(url) = self.active_web_view().map(|(_, u)| u) else {
            self.x18.site = Value::Null;
            return;
        };
        let Some(origin) = origin(&url) else { return };
        let secure = url.starts_with("https://");
        self.x18.site = json!({"origin":origin,"host":site_host(&url),"secure":secure,"loading":true,
            "permissions":PERMISSIONS.iter().map(|(k,_)|(k.to_string(),json!("default"))).collect::<serde_json::Map<_,_>>(),
            "cookies":Value::Null,"blocked":self.protection.borrow().state(self.active,&url)["total"].clone()});
        let proxy = self.proxy.clone();
        let target = origin.clone();
        let Some((view, _)) = self.active_web_view() else { return };
        unsafe {
            let profile = view
                .webview()
                .cast::<ICoreWebView2_13>()
                .and_then(|c| c.Profile())
                .and_then(|p| p.cast::<ICoreWebView2Profile4>());
            let Ok(profile) = profile else {
                self.x18.site["loading"] = json!(false);
                self.x18.site["unsupported"] = json!(true);
                return;
            };
            let _ = profile.GetNonDefaultPermissionSettings(
                &GetNonDefaultPermissionSettingsCompletedHandler::create(Box::new(
                    move |result, collection| {
                        let mut found = serde_json::Map::new();
                        if let (Ok(()), Some(collection)) = (result, collection) {
                            let mut count = 0u32;
                            let _ = collection.Count(&mut count);
                            for i in 0..count.min(5000) {
                                let Ok(setting) = collection.GetValueAtIndex(i) else { continue };
                                let mut raw = PWSTR::null();
                                if setting.PermissionOrigin(&mut raw).is_err() {
                                    continue;
                                }
                                let o = take(raw);
                                if o.trim_end_matches('/') != target {
                                    continue;
                                }
                                let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                                let mut state = COREWEBVIEW2_PERMISSION_STATE::default();
                                let _ = setting.PermissionKind(&mut kind);
                                let _ = setting.PermissionState(&mut state);
                                if let Some((name, _)) = PERMISSIONS.iter().find(|(_, k)| *k == kind) {
                                    let s = if state == COREWEBVIEW2_PERMISSION_STATE_ALLOW {
                                        "allow"
                                    } else if state == COREWEBVIEW2_PERMISSION_STATE_DENY {
                                        "deny"
                                    } else {
                                        "default"
                                    };
                                    found.insert(name.to_string(), json!(s));
                                }
                            }
                        }
                        let _ = proxy.send_event(Event::Feature18(
                            "site-permissions".into(),
                            json!({"origin":target,"permissions":found}),
                        ));
                        Ok(())
                    },
                )),
            );
        }
    }

    pub fn event18(&mut self, kind: &str, value: Value) {
        match kind {
            "site-permissions" => {
                if self.x18.site["origin"] == value["origin"] {
                    if let Some(found) = value["permissions"].as_object() {
                        for (k, v) in found {
                            self.x18.site["permissions"][k] = v.clone();
                        }
                    }
                    self.x18.site["loading"] = json!(false);
                    self.push_panel_state();
                }
            }
            "site-cleared" => {
                if self.x18.site["origin"] == value["origin"] {
                    self.x18.site["cleared"] = json!(true);
                    self.push_panel_state();
                }
                self.notice(if value["ok"] == true {
                    "Usunięto dane tej witryny."
                } else {
                    "Nie udało się usunąć danych witryny."
                });
            }
            _ => {}
        }
    }

    pub fn action18(&mut self, action: &str, value: &Value) -> bool {
        match action {
            "omnibox" => {
                if self.incognito || self.extra.streamer {
                    return true;
                }
                let query = value["q"].as_str().unwrap_or("").chars().take(300).collect::<String>();
                self.anchor_from(value);
                let tabs: Vec<(u64, String, String)> = self
                    .tabs
                    .iter()
                    .filter(|t| t.id != self.active)
                    .map(|t| (t.id, t.title.clone(), t.url.clone()))
                    .collect();
                self.x18.omnibox = omnibox_items(
                    &query,
                    &tabs,
                    &self.store.bookmarks,
                    &self.store.history,
                    &self.store.preferences.search_engine,
                );
                if let Some(row) = self.answer28(&query) {
                    self.x18.omnibox.insert(0, row);
                }
                self.x18.omnibox_query = query;
                self.x18.omnibox_selected = -1;
                if self.x18.omnibox.len() <= 1 && !self.x18.omnibox.iter().any(|i| i["kind"] == "url") {
                    // Only "search for …" — not worth a popup.
                    if self.route_is("omnibox") {
                        self.close_app();
                    }
                } else if self.route_is("omnibox") {
                    self.layout();
                    self.push_panel_state();
                } else if !self.native_omni30() && self.app_panel.as_ref().is_none_or(|p| popup_route(&p.route)) {
                    self.open_app("orbit://omnibox", false);
                }
            }
            "omnibox-move" => {
                let len = self.x18.omnibox.len() as i64;
                if len > 0 && self.route_is("omnibox") {
                    let step = value.as_i64().unwrap_or(1).signum();
                    let next = self.x18.omnibox_selected + step;
                    self.x18.omnibox_selected = if next < -1 { len - 1 } else if next >= len { -1 } else { next };
                    self.push_panel_state();
                    let item = usize::try_from(self.x18.omnibox_selected)
                        .ok()
                        .and_then(|i| self.x18.omnibox.get(i))
                        .map(|i| if i["kind"] == "search" { i["title"].clone() } else { i["url"].clone() })
                        .unwrap_or(json!(self.x18.omnibox_query));
                    Self::eval_safe(&self.chrome, &format!("window.__orbitOmniboxPreview?.({item});"));
                    crate::frame30::preview(item.as_str().unwrap_or_default());
                }
            }
            "omnibox-pick" => {
                let index = value
                    .as_i64()
                    .filter(|i| *i >= 0)
                    .unwrap_or(self.x18.omnibox_selected);
                let item = usize::try_from(index).ok().and_then(|i| self.x18.omnibox.get(i)).cloned();
                self.x18.omnibox.clear();
                self.close_app();
                if let Some(item) = item {
                    if item["kind"] == "answer" {
                        self.pick_answer28(&item);
                    } else if let Some(id) = item["tab"].as_u64() {
                        self.action("select-tab", json!(id));
                    } else if let Some(url) = item["url"].as_str() {
                        self.navigate(url);
                    }
                    Self::eval_safe(&self.chrome, "document.querySelector('#address')?.blur();");
                }
            }
            "omnibox-close" => {
                self.x18.omnibox.clear();
                if self.route_is("omnibox") {
                    self.close_app();
                }
            }
            "session-restore" => {
                if let Some(tabs) = self.x18.session_offer.take() {
                    let replace_blank = self.tabs.len() == 1
                        && self.tabs[0].url == "orbit://newtab";
                    let mut first = None;
                    for t in tabs {
                        let Some(url) = t["url"].as_str().filter(|u| web_url(u)) else { continue };
                        if self.tabs.iter().any(|x| x.url == url) {
                            continue;
                        }
                        let title = t["title"].as_str().unwrap_or("Karta").chars().filter(|c| !c.is_control()).take(300).collect();
                        self.open_tab_lazy(url.to_string(), title, t["pinned"] == true);
                        first.get_or_insert(self.next);
                    }
                    if let Some(id) = first {
                        let blank = self.tabs.first().map(|t| t.id);
                        self.action("select-tab", json!(id));
                        if replace_blank {
                            if let Some(blank) = blank.filter(|b| *b != id) {
                                self.close_tab(blank);
                            }
                        }
                    }
                }
            }
            "session-dismiss" => {
                self.x18.session_offer = None;
            }
            "qr" if self.menus30() => {
                if !self.qr30(value) {
                    self.notice("Ta funkcja działa na otwartych stronach WWW.");
                }
            }
            "site-info" if self.menus30() => {
                if !self.site_info30(value) {
                    self.notice("Ta funkcja działa na otwartych stronach WWW.");
                }
            }
            "qr" => {
                if self.route_is("qr") {
                    self.close_app();
                    return true;
                }
                self.anchor_from(value);
                let url = self.active_tab().map(|t| t.url.clone()).filter(|u| web_url(u));
                match url.as_deref().and_then(|u| qr_matrix(u).map(|m| (u.to_string(), m))) {
                    Some((url, matrix)) if !self.extra.streamer => {
                        self.x18.qr = json!({"url":url,"matrix":matrix,"title":self.active_tab().map(|t|t.title.clone())});
                        self.open_app("orbit://qr", false);
                    }
                    _ => self.notice("Ta funkcja działa na otwartych stronach WWW."),
                }
            }
            "site-info" => {
                if self.route_is("site-info") {
                    self.close_app();
                    return true;
                }
                self.anchor_from(value);
                self.site_info();
                if self.x18.site.is_null() {
                    self.notice("Ta funkcja działa na otwartych stronach WWW.");
                } else {
                    self.open_app("orbit://site-info", false);
                }
            }
            "site-permission" => {
                let name = value["name"].as_str().unwrap_or("");
                let state = match value["state"].as_str().unwrap_or("") {
                    "allow" => COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                    "deny" => COREWEBVIEW2_PERMISSION_STATE_DENY,
                    _ => COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
                };
                let Some((_, kind)) = PERMISSIONS.iter().find(|(k, _)| *k == name) else { return true };
                let Some(origin) = self.x18.site["origin"].as_str().map(str::to_string) else { return true };
                if let Some((view, _)) = self.active_web_view() {
                    unsafe {
                        if let Ok(profile) = view
                            .webview()
                            .cast::<ICoreWebView2_13>()
                            .and_then(|c| c.Profile())
                            .and_then(|p| p.cast::<ICoreWebView2Profile4>())
                        {
                            let _ = profile.SetPermissionState(
                                *kind,
                                &HSTRING::from(origin.as_str()),
                                state,
                                &SetPermissionStateCompletedHandler::create(Box::new(|_| Ok(()))),
                            );
                        }
                    }
                }
                self.x18.site["permissions"][name] = json!(value["state"].as_str().unwrap_or("default"));
                self.push_panel_state();
            }
            "site-clear" => {
                let Some(origin) = self.x18.site["origin"].as_str().map(str::to_string) else { return true };
                if let Some((view, _)) = self.active_web_view() {
                    let proxy = self.proxy.clone();
                    let params = json!({"origin":origin,"storageTypes":"cookies,local_storage,indexeddb,websql,cache_storage,service_workers,file_systems"}).to_string();
                    let target = origin.clone();
                    unsafe {
                        let _ = view.webview().CallDevToolsProtocolMethod(
                            windows::core::w!("Storage.clearDataForOrigin"),
                            &HSTRING::from(params),
                            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, _| {
                                let _ = proxy.send_event(Event::Feature18(
                                    "site-cleared".into(),
                                    json!({"origin":target,"ok":result.is_ok()}),
                                ));
                                Ok(())
                            })),
                        );
                    }
                }
            }
            "page-dark" => {
                let Some(host) = self.active_tab().and_then(|t| site_host(&t.url)) else {
                    self.notice("Ta funkcja działa na otwartych stronach WWW.");
                    return true;
                };
                if let Some(i) = self.x18.dark_sites.iter().position(|h| *h == host) {
                    self.x18.dark_sites.remove(i);
                } else {
                    self.x18.dark_sites.insert(0, host);
                    self.x18.dark_sites.truncate(2000);
                }
                self.save("dark-sites", &self.x18.dark_sites);
                self.refresh_scripts19();
                let ids: Vec<u64> = self
                    .tabs
                    .iter()
                    .filter(|t| site_host(&t.url) == self.active_tab().and_then(|a| site_host(&a.url)))
                    .map(|t| t.id)
                    .collect();
                for id in ids {
                    self.apply_dark18(id);
                }
            }
            "media-toggle" | "media-mute" | "media-open" | "media-dismiss" => {
                let Some(id) = self.x18.media_tab.filter(|id| self.tabs.iter().any(|t| t.id == *id)) else {
                    self.x18.media_tab = None;
                    self.broadcast();
                    return true;
                };
                match action {
                    "media-open" => self.action("select-tab", json!(id)),
                    "media-dismiss" => {
                        self.x18.media_tab = None;
                        self.x18.media_playing = false;
                    }
                    "media-mute" => self.tab_command(&json!({"id":id,"command":"mute"})),
                    _ => {
                        if let Some(view) = self.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()) {
                            let pause = self.x18.media_playing;
                            let _ = view.evaluate_script(&format!(
                                "(()=>{{if(window.__orbitPage19)return window.__orbitPage19.mediaToggle({pause});const m=[...document.querySelectorAll('video,audio')];if({pause}){{m.forEach(x=>x.pause());}}else{{(m.find(x=>x.currentTime>0)||m[0])?.play()?.catch(()=>{{}});}}}})()"
                            ));
                            self.x18.media_playing = !pause;
                        }
                    }
                }
            }
            "notes-save" => {
                self.load_notes();
                let text = clean_text(value["text"].as_str().unwrap_or(""), MAX_NOTE_CHARS);
                let title = clean_text(value["title"].as_str().unwrap_or(""), 200).replace(|c: char| c == '\n' || c == '\t', " ");
                let id = value["id"].as_str().filter(|s| s.len() <= 64).map(str::to_string);
                let page = if value["withPage"] == true {
                    self.active_tab().filter(|t| web_url(&t.url)).map(|t| json!({"url":t.url,"title":t.title.chars().take(300).collect::<String>()}))
                } else {
                    None
                };
                match id.and_then(|id| self.x18.notes.iter().position(|n| n["id"] == id.as_str())) {
                    Some(i) => {
                        let note = &mut self.x18.notes[i];
                        note["text"] = json!(text);
                        note["title"] = json!(title);
                        if page.is_some() {
                            note["page"] = json!(page);
                        } else if value["unlink"] == true {
                            note["page"] = Value::Null;
                        }
                        note["updated"] = json!(model::now());
                    }
                    None => {
                        if self.x18.notes.len() >= MAX_NOTES {
                            self.notice("Osiągnięto limit 300 notatek.");
                            return true;
                        }
                        let title = if title.is_empty() && text.trim().is_empty() {
                            page.as_ref().and_then(|p| p["title"].as_str()).unwrap_or("").chars().take(200).collect()
                        } else {
                            title
                        };
                        let now = model::now();
                        self.x18.notes.insert(0, json!({"id":uuid::Uuid::new_v4().to_string(),"title":title,"text":text,"page":page,"pinned":false,"created":now,"updated":now}));
                    }
                }
                self.save("notes", &self.x18.notes);
                self.push_panel_state();
            }
            "notes-pin" => {
                self.load_notes();
                if let Some(note) = value.as_str().and_then(|id| self.x18.notes.iter_mut().find(|n| n["id"] == id)) {
                    note["pinned"] = json!(note["pinned"] != true);
                    self.save("notes", &self.x18.notes);
                }
                self.push_panel_state();
            }
            "notes-delete" => {
                self.load_notes();
                if let Some(id) = value.as_str() {
                    self.x18.notes.retain(|n| n["id"] != id);
                    self.save("notes", &self.x18.notes);
                }
                self.push_panel_state();
            }
            "stats-reset" => {
                {
                    let mut p = self.protection.borrow_mut();
                    p.stats_days.clear();
                    p.stats_domains.clear();
                    p.stats_dirty = true;
                }
                self.x18.stats_saved = None;
                self.tick18();
                self.push_panel_state();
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
    fn dates() {
        assert_eq!(date_from_days(0), "1970-01-01");
        assert_eq!(date_from_days(20_783), "2026-11-26");
        assert_eq!(date_from_days(11_016), "2000-02-29");
    }
    #[test]
    fn omnibox_ranks_sources() {
        let tabs = vec![(7, "Rust docs".to_string(), "https://doc.rust-lang.org/".to_string())];
        let bookmarks = vec![json!({"url":"https://www.rust-lang.org/","title":"Rust"})];
        let history = vec![
            json!({"url":"https://www.rust-lang.org/","title":"Rust"}),
            json!({"url":"https://crates.io/","title":"crates.io: Rust Package Registry"}),
        ];
        let items = omnibox_items("rust", &tabs, &bookmarks, &history, "google");
        let kinds: Vec<&str> = items.iter().map(|i| i["kind"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["search", "tab", "bookmark", "history"]);
        assert_eq!(items[0]["engine"], "Google");
        let items = omnibox_items("github.com", &[], &[], &[], "duckduckgo");
        assert_eq!(items[0]["url"], "https://github.com");
        assert!(omnibox_items("  ", &[], &[], &[], "google").is_empty());
    }
    #[test]
    fn qr_is_square() {
        let m = qr_matrix("https://example.com/").unwrap();
        assert!(m.len() >= 21 && m.iter().all(|r| r.len() == m.len()));
    }
    #[test]
    fn stats_totals() {
        let mut days = BTreeMap::new();
        days.insert(today(), [3, 2]);
        days.insert(date_from_days(days_now() - 10), [1, 1]);
        let mut domains = HashMap::new();
        domains.insert("ads.example".to_string(), 4);
        let s = stats_summary(&days, &domains);
        assert_eq!(s["today"], 5);
        assert_eq!(s["week"], 5);
        assert_eq!(s["month"], 7);
        assert_eq!(s["days"].as_array().unwrap().len(), 14);
        assert_eq!(s["top"][0]["domain"], "ads.example");
    }
}
