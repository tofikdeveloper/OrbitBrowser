//! Orbit 0.27: quick answers in the address bar, a volume mixer for tabs,
//! a highlighter that keeps marked text on pages, a privacy grade (A–F) for
//! every site, a mini game when the internet is gone, local achievements and
//! tabs that slide in when switched.
use super::*;
use crate::answers28::{self, Ask};
use std::collections::HashMap;

/// How long a tab slides in after switching.
const SLIDE_SECONDS: f64 = 0.22;
const SLIDE_PX: f64 = 42.0;
const MAX_HIGHLIGHTS: usize = 3000;
/// ECB rates are published once a working day.
const RATES_EVERY: Duration = Duration::from_secs(6 * 3600);
pub const COLORS: [&str; 4] = ["yellow", "green", "blue", "pink"];
/// The small window under the toolbar that announces a new achievement.
pub const ACH_ID: u64 = 2_000_028;
const TOAST_SECONDS: u64 = 6;

#[derive(Default)]
pub struct Extra28 {
    loaded: bool,
    rates: Option<(String, HashMap<String, f64>)>,
    rates_at: Option<Instant>,
    rates_fetching: bool,
    rates_failed: bool,
    volumes: HashMap<u64, u32>,
    highlights: Vec<Value>,
    /// What each tab's page reported about itself (third parties, fingerprinting).
    signals: HashMap<u64, Value>,
    /// Hosts that got an A this session (for the achievement).
    a_sites: std::collections::HashSet<String>,
    ach: Value,
    ach_dirty: bool,
    toast: Value,
    audio: Vec<u64>,
    audio_at: Option<Instant>,
    check_at: Option<Instant>,
    slide: Option<(Instant, f64)>,
    /// Tests read what would have been copied instead of touching the clipboard.
    copied: Option<String>,
    toast_view: Option<WebView>,
    toast_until: Option<Instant>,
}

/// The achievements: id, emoji, goal. Names and descriptions live in the UI.
pub const ACHIEVEMENTS: [(&str, &str, u64); 18] = [
    ("shield100", "🛡️", 100),
    ("shield1k", "🏰", 1_000),
    ("shield10k", "🚀", 10_000),
    ("tabs100", "🗂️", 100),
    ("tabs1k", "🌌", 1_000),
    ("explorer", "🧭", 100),
    ("collector", "⭐", 50),
    ("highlight1", "🖍️", 1),
    ("highlight50", "📚", 50),
    ("answer1", "🧮", 1),
    ("answer50", "🧠", 50),
    ("dj", "🎚️", 1),
    ("clean", "🌿", 1),
    ("pilot", "🛸", 100),
    ("ace", "☄️", 500),
    ("owl", "🦉", 1),
    ("streak7", "📅", 7),
    ("balance", "⚖️", 7),
];

/// A privacy grade from what a page did: trackers and ads it tried to load,
/// other companies it talked to, fingerprinting and an unencrypted connection.
pub fn grade(secure: bool, ads: u64, trackers: u64, third: u64, fingerprint: &[String]) -> Value {
    let mut score: i64 = 100;
    let mut reasons = Vec::new();
    if !secure {
        score -= 25;
        reasons.push(json!({"key":"http","n":1,"minus":25}));
    }
    if trackers > 0 {
        let m = (trackers as i64 * 5).min(35);
        score -= m;
        reasons.push(json!({"key":"trackers","n":trackers,"minus":m}));
    }
    if ads > 0 {
        let m = (ads as i64).min(10);
        score -= m;
        reasons.push(json!({"key":"ads","n":ads,"minus":m}));
    }
    if third > 3 {
        let m = ((third as i64 - 3) * 2).min(20);
        score -= m;
        reasons.push(json!({"key":"third","n":third,"minus":m}));
    }
    if !fingerprint.is_empty() {
        let m = (fingerprint.len() as i64 * 12).min(30);
        score -= m;
        reasons.push(json!({"key":"fingerprint","n":fingerprint.len(),"kinds":fingerprint,"minus":m}));
    }
    let score = score.clamp(0, 100);
    let letter = match score {
        90.. => "A",
        78..=89 => "B",
        65..=77 => "C",
        50..=64 => "D",
        35..=49 => "E",
        _ => "F",
    };
    json!({"letter":letter,"score":score,"reasons":reasons})
}

/// A highlight as saved: only text and where it sits, never page markup.
pub fn clean_highlight(v: &Value, url: &str, title: &str) -> Option<Value> {
    let text = |k: &str, n: usize| -> String { v[k].as_str().unwrap_or("").chars().filter(|c| !c.is_control() || *c == '\n').take(n).collect() };
    let body = text("text", 2000);
    if body.trim().chars().count() < 2 {
        return None;
    }
    let id: String = v["id"].as_str().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(40).collect();
    if id.len() < 6 {
        return None;
    }
    let color = v["color"].as_str().filter(|c| COLORS.contains(c)).unwrap_or("yellow");
    Some(json!({
        "id": id, "url": page_key(url), "host": features18::site_host(url).unwrap_or_default(),
        "title": title.chars().take(200).collect::<String>(), "text": body, "prefix": text("prefix", 64), "suffix": text("suffix", 64),
        "color": color, "at": now_ms(),
    }))
}

/// Highlights belong to the page without its #fragment.
pub fn page_key(url: &str) -> String {
    url.split('#').next().unwrap_or(url).to_string()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn local_hour() -> u32 {
    unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }.wHour as u32
}

fn rates_url() -> String {
    if std::env::var_os("ORBIT_TEST_DATA").is_some() {
        if let Ok(url) = std::env::var("ORBIT_TEST_RATES") {
            if url::Url::parse(&url).is_ok_and(|u| u.scheme() == "http" && u.host_str() == Some("127.0.0.1")) {
                return url;
            }
        }
    }
    "https://api.frankfurter.app/latest".into()
}

impl Engine {
    fn load28(&mut self) {
        if self.x28.loaded {
            return;
        }
        self.x28.loaded = true;
        let read = |name: &str| -> Value { std::fs::read(self.store.dir.join(format!("{name}.json"))).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() };
        if let Some(parsed) = answers28::parse_rates(&read("rates")) {
            self.x28.rates = Some(parsed);
        }
        self.x28.highlights = read("highlights").as_array().cloned().unwrap_or_default().into_iter().filter(|h| h["id"].is_string() && h["text"].is_string() && h["url"].is_string()).take(MAX_HIGHLIGHTS).collect();
        let mut ach = read("achievements");
        if !ach["unlocked"].is_object() {
            ach["unlocked"] = json!({});
        }
        if !ach["counters"].is_object() {
            ach["counters"] = json!({});
        }
        if !ach["days"].is_array() {
            ach["days"] = json!([]);
        }
        self.x28.ach = ach;
    }

    fn counter28(&self, key: &str) -> u64 {
        self.x28.ach["counters"][key].as_u64().unwrap_or(0)
    }

    pub(crate) fn bump28(&mut self, key: &str, by: u64) {
        if self.incognito {
            return;
        }
        self.load28();
        let n = self.counter28(key) + by;
        self.x28.ach["counters"][key] = json!(n);
        self.x28.ach_dirty = true;
    }

    /* ---------------- quick answers ---------------- */

    fn lang28(&self) -> String {
        let l: String = self.store.preferences.ui_language.chars().take(2).collect();
        if l.is_empty() { "en".into() } else { l }
    }

    /// The answer row for the address bar, if the query is something Orbit can work out.
    pub(crate) fn answer28(&mut self, query: &str) -> Option<Value> {
        self.load28();
        let lang = self.lang28();
        let ask = answers28::ask(query, &lang)?;
        if matches!(ask, Ask::Currency { .. }) {
            let stale = self.x28.rates_at.is_none_or(|t| t.elapsed() >= RATES_EVERY);
            if stale {
                self.fetch_rates28();
            }
            if self.x28.rates.is_none() && self.x28.rates_failed {
                let mut row = answers28::row(&ask, &lang, None);
                row["pending"] = json!(false);
                row["failed"] = json!(true);
                row["url"] = json!(query);
                return Some(row);
            }
        }
        let mut row = answers28::row(&ask, &lang, self.x28.rates.as_ref());
        row["url"] = json!(query);
        Some(row)
    }

    fn fetch_rates28(&mut self) {
        if self.x28.rates_fetching || self.incognito {
            return;
        }
        self.x28.rates_fetching = true;
        self.x28.rates_at = Some(Instant::now());
        let url = rates_url();
        let proxy = self.proxy.clone();
        let _ = std::thread::Builder::new().name("orbit-rates".into()).spawn(move || {
            let answer = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(10)))
                .tls_config(ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
                .build()
                .new_agent()
                .get(&url)
                .header("User-Agent", concat!("Orbit/", env!("CARGO_PKG_VERSION")))
                .call()
                .ok()
                .and_then(|mut r| r.body_mut().with_config().limit(64 * 1024).read_to_vec().ok())
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
            let _ = proxy.send_event(Event::Feature20("rates28".into(), answer.unwrap_or(Value::Null)));
        });
    }

    /// Puts a fresh answer row in place of the old one (rates arrived).
    fn refresh_answer28(&mut self) {
        let Some(i) = self.x18.omnibox.iter().position(|r| r["kind"] == "answer") else { return };
        let q = self.x18.omnibox_query.clone();
        if let Some(row) = self.answer28(&q) {
            self.x18.omnibox[i] = row;
            self.push_panel_state();
            self.push_omni22();
        }
    }

    /// Picking an answer copies it.
    pub(crate) fn pick_answer28(&mut self, item: &Value) {
        self.bump28("answers", 1);
        let copy = item["copy"].as_str().map(str::to_string).or_else(|| item["timeText"].as_str().map(str::to_string));
        if let Some(text) = copy {
            let copied = if std::env::var_os("ORBIT_TEST_DATA").is_some() {
                self.x28.copied = Some(text.clone());
                true
            } else {
                crate::features11::clipboard(&self.chrome, &text).is_ok()
            };
            if copied {
                let msg = match self.lang28().as_str() {
                    "pl" => format!("Skopiowano: {text}"),
                    "es" => format!("Copiado: {text}"),
                    "ru" => format!("Скопировано: {text}"),
                    "de" => format!("Kopiert: {text}"),
                    _ => format!("Copied: {text}"),
                };
                self.notice(&msg);
            }
        }
    }

    /* ---------------- volume mixer ---------------- */

    pub(crate) fn volume28(&self, id: u64) -> u32 {
        self.x28.volumes.get(&id).copied().unwrap_or(100)
    }

    fn apply_volume28(&self, id: u64) {
        let v = self.volume28(id);
        if let Some(view) = self.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()) {
            let _ = view.evaluate_script(&format!("window.__orbitVolume28&&window.__orbitVolume28({});", v as f64 / 100.0));
        }
    }

    fn audio_tabs28(&self) -> Vec<Value> {
        self.tabs
            .iter()
            .filter(|t| t.view.is_some() && (self.x28.audio.contains(&t.id) || self.volume28(t.id) != 100 || t.muted))
            .map(|t| {
                json!({"id":t.id,"title":if self.extra.streamer {String::new()} else {t.title.clone()},"url":if self.extra.streamer {String::new()} else {t.url.clone()},
                    "playing":self.x28.audio.contains(&t.id),"volume":self.volume28(t.id),"muted":t.muted,"active":t.id==self.active})
            })
            .collect()
    }

    /* ---------------- privacy grade ---------------- */

    pub(crate) fn grade28(&self, id: u64) -> Value {
        let Some(tab) = self.tabs.iter().find(|t| t.id == id) else { return Value::Null };
        if !web_url(&tab.url) || tab.loading && !self.x28.signals.contains_key(&id) {
            return Value::Null;
        }
        let p = self.protection.borrow().state(id, &tab.url);
        let s = self.x28.signals.get(&id).cloned().unwrap_or_default();
        let blocked_hosts = p["hosts"].as_array().map_or(0, |h| h.len()) as u64;
        let third = s["third"].as_u64().unwrap_or(0).max(blocked_hosts);
        let kinds: Vec<String> = s["fp"].as_array().into_iter().flatten().filter_map(|k| k.as_str()).filter(|k| ["canvas", "webgl", "audio"].contains(k)).map(str::to_string).collect();
        let mut g = grade(tab.url.starts_with("https://"), p["ads"].as_u64().unwrap_or(0), p["trackers"].as_u64().unwrap_or(0), third, &kinds);
        g["host"] = json!(features18::site_host(&tab.url));
        g["paused"] = p["paused"].clone();
        g
    }

    /* ---------------- tab slide ---------------- */

    /// Starts sliding the new tab in from the side it sits on.
    pub(crate) fn begin_slide28(&mut self, from: u64, to: u64) {
        if from == to || !self.store.preferences.animations || self.split_shown20().is_some() {
            return;
        }
        let a = self.tabs.iter().position(|t| t.id == from);
        let b = self.tabs.iter().position(|t| t.id == to);
        let (Some(a), Some(b)) = (a, b) else { return };
        self.x28.slide = Some((Instant::now(), if b > a { 1.0 } else { -1.0 }));
        let dir = if b > a { "right" } else { "left" };
        Self::eval_safe(&self.chrome, &format!("window.__orbitSlide28?.('{dir}');"));
    }

    pub fn sliding28(&self) -> bool {
        self.x28.slide.is_some_and(|(t, _)| t.elapsed().as_secs_f64() < SLIDE_SECONDS + 0.05)
    }

    /// The horizontal offset of the active page while it slides in.
    pub fn slide_offset28(&self) -> f64 {
        let Some((t, dir)) = self.x28.slide else { return 0.0 };
        let p = (t.elapsed().as_secs_f64() / SLIDE_SECONDS).min(1.0);
        dir * SLIDE_PX * (1.0 - p).powi(3)
    }

    /* ---------------- achievements ---------------- */

    fn progress28(&self) -> Vec<(&'static str, u64)> {
        let p = self.protection.borrow();
        let blocked: u64 = p.stats_days.values().map(|v| v[0] + v[1]).sum::<u64>() + self.counter28("blockedBefore");
        drop(p);
        let hosts: std::collections::HashSet<String> = self.store.history.iter().filter_map(|h| h["url"].as_str().and_then(features18::site_host)).collect();
        let streak = {
            let days: Vec<String> = self.x28.ach["days"].as_array().into_iter().flatten().filter_map(|d| d.as_str().map(str::to_string)).collect();
            let today = features18::days_now();
            (0..60).take_while(|k| days.contains(&features18::date_from_days(today - k))).count() as u64
        };
        let balance = {
            // seven days in a row, before today, each used but under three hours
            let today = features18::days_now();
            (1..=30)
                .take_while(|k| {
                    self.x20.time.get(&features18::date_from_days(today - k)).is_some_and(|m| {
                        let total: u64 = m.values().sum();
                        (600..3 * 3600).contains(&total)
                    })
                })
                .count() as u64
        };
        ACHIEVEMENTS
            .iter()
            .map(|(id, _, _)| {
                let v = match *id {
                    "shield100" | "shield1k" | "shield10k" => blocked,
                    "tabs100" | "tabs1k" => self.counter28("tabs"),
                    "explorer" => hosts.len() as u64,
                    "collector" => self.store.bookmarks.len() as u64,
                    "highlight1" | "highlight50" => self.counter28("highlights"),
                    "answer1" | "answer50" => self.counter28("answers"),
                    "dj" => self.counter28("volume"),
                    "clean" => self.counter28("aSites"),
                    "pilot" | "ace" => self.counter28("gameBest"),
                    "owl" => self.counter28("owl"),
                    "streak7" => streak,
                    _ => balance,
                };
                (*id, v)
            })
            .collect()
    }

    fn check28(&mut self) {
        if self.incognito || !self.store.preferences.setup_complete {
            return;
        }
        self.load28();
        let today = features18::date_from_days(features18::days_now());
        let days = self.x28.ach["days"].as_array_mut().expect("days");
        if !days.iter().any(|d| d == &json!(today)) {
            days.push(json!(today));
            let n = days.len();
            if n > 60 {
                days.drain(..n - 60);
            }
            self.x28.ach_dirty = true;
        }
        if (0..4).contains(&local_hour()) && self.counter28("owl") == 0 && self.tabs.iter().any(|t| web_url(&t.url)) {
            self.bump28("owl", 1);
        }
        let mut fresh = Vec::new();
        for ((id, value), (_, emoji, goal)) in self.progress28().into_iter().zip(ACHIEVEMENTS.iter()) {
            if value >= *goal && self.x28.ach["unlocked"][id].is_null() {
                self.x28.ach["unlocked"][id] = json!(now_ms());
                fresh.push((id, *emoji));
            }
        }
        if let Some((id, emoji)) = fresh.last() {
            self.x28.ach_dirty = true;
            self.x28.toast = json!({"id":id,"emoji":emoji,"at":now_ms(),"more":fresh.len()-1});
            self.show_toast28();
        }
        if self.x28.ach_dirty {
            self.x28.ach_dirty = false;
            self.save("achievements", &self.x28.ach);
        }
    }

    /// Highlights made between two times (for Orbit Wrapped).
    pub(crate) fn x28_highlights_between(&self, from: u64, to: u64) -> usize {
        self.x28.highlights.iter().filter(|h| h["at"].as_u64().is_some_and(|t| t >= from && t < to)).count()
    }

    /// Achievements unlocked between two times (for Orbit Wrapped).
    pub(crate) fn x28_unlocked_between(&self, from: u64, to: u64) -> Vec<Value> {
        let Some(map) = self.x28.ach["unlocked"].as_object() else { return vec![] };
        ACHIEVEMENTS
            .iter()
            .filter_map(|(id, emoji, _)| map.get(*id).and_then(Value::as_u64).filter(|t| *t >= from && *t < to).map(|t| json!({"id": id, "emoji": emoji, "at": t})))
            .collect()
    }

    fn achievements_state28(&self) -> Value {
        let list: Vec<Value> = self
            .progress28()
            .into_iter()
            .zip(ACHIEVEMENTS.iter())
            .map(|((id, value), (_, emoji, goal))| json!({"id":id,"emoji":emoji,"goal":goal,"value":value.min(*goal),"at":self.x28.ach["unlocked"][id]}))
            .collect();
        json!({"items":list,"unlocked":self.x28.ach["unlocked"].as_object().map_or(0,|o|o.len()),"total":ACHIEVEMENTS.len()})
    }

    /* ---------------- achievement toast under the toolbar ---------------- */

    fn ensure_toast28(&mut self) -> bool {
        if self.x28.toast_view.is_some() {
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
                        let _ = p.send_event(Event::Ipc(ACH_ID, request.uri().to_string(), body));
                    }
                }
            })
            .with_url("https://orbit.shell/panels/achievement-toast?panel=popup")
            .build_as_child(&self.window);
        match view {
            Ok(view) => {
                crate::capture14::background(&view, true, self.dark());
                crate::features23::quiet_menu(&view);
                self.x28.toast_view = Some(view);
                true
            }
            Err(_) => false,
        }
    }

    fn show_toast28(&mut self) {
        if self.menus30() && crate::frame30::active() {
            self.x28.toast_until = Some(Instant::now() + Duration::from_secs(TOAST_SECONDS));
            let toast = self.x28.toast.clone();
            self.toast30(&toast);
            return;
        }
        if !self.ensure_toast28() {
            return;
        }
        self.x28.toast_until = Some(Instant::now() + Duration::from_secs(TOAST_SECONDS));
        if let Some(view) = &self.x28.toast_view {
            let _ = view.set_visible(true);
        }
        self.layout_toast28();
        self.push_toast28();
    }

    fn hide_toast28(&mut self) {
        self.x28.toast_until = None;
        self.x28.toast = Value::Null;
        if crate::panel30::open_kind() == Some(crate::panel30::TOAST) {
            crate::panel30::close();
        }
        if let Some(view) = &self.x28.toast_view {
            let _ = view.set_visible(false);
        }
    }

    pub fn toast_view28(&self) -> Option<&WebView> {
        self.x28.toast_view.as_ref()
    }

    pub fn push_toast28(&self) {
        if let (Some(view), true) = (&self.x28.toast_view, self.x28.toast_until.is_some()) {
            let _ = view.evaluate_script(&format!("window.__orbitEvent?.('state',{});", self.panel_state("achievement-toast")));
        }
    }

    /// Under the toolbar, at the right edge, above the page and any panel.
    pub fn layout_toast28(&self) {
        let (Some(view), true) = (&self.x28.toast_view, self.x28.toast_until.is_some()) else { return };
        let logical = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
        let k = self.css23();
        let (w, h) = (344.0 * k, 72.0 * k);
        let x = (logical.width - w - 12.0 - self.inspector_width15()).max(4.0);
        let _ = view.set_bounds(Rect {
            position: wry::dpi::LogicalPosition::new(x, self.height() + 10.0).into(),
            size: wry::dpi::LogicalSize::new(w, h).into(),
        });
        native::front(view);
    }

    /* ---------------- engine hooks ---------------- */

    pub fn tick28(&mut self) {
        if self.sliding28() {
            self.layout_pages();
        } else if self.x28.slide.take().is_some() {
            self.layout_pages();
        }
        if self.x28.audio_at.is_none_or(|t| t.elapsed() >= Duration::from_millis(900)) {
            self.x28.audio_at = Some(Instant::now());
            let playing: Vec<u64> = self.tabs.iter().filter(|t| t.view.as_ref().is_some_and(native::audio_playing)).map(|t| t.id).collect();
            if playing != self.x28.audio {
                self.x28.audio = playing;
                self.broadcast();
                if self.route_is("mixer") {
                    self.push_panel_state();
                }
            }
        }
        if self.x28.toast_until.is_some_and(|t| Instant::now() >= t) {
            self.hide_toast28();
        }
        if self.x28.check_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(5)) {
            self.x28.check_at = Some(Instant::now());
            self.check28();
        }
    }

    pub fn state28(&self, scope: &str) -> Value {
        let mut s = json!({
            "audio": self.audio_tabs28(),
            "grade": self.grade28(self.active),
            "toast": self.x28.toast,
            "game": {"best": self.counter28("gameBest"), "plays": self.counter28("gamePlays")},
            "highlightCount": self.x28.highlights.len(),
            "copied": self.x28.copied,
        });
        if matches!(scope, "highlights" | "all") && !self.extra.streamer {
            let mut list = self.x28.highlights.clone();
            list.reverse();
            s["highlights"] = json!(list);
        }
        if matches!(scope, "achievements" | "all") {
            s["achievements"] = self.achievements_state28();
        }
        s
    }

    pub fn layout28(&self, route: &str, w: f64, h: f64) -> Option<(f64, f64, f64, f64)> {
        if route != "mixer" {
            return None;
        }
        let rows = self.audio_tabs28().len().max(1) as f64;
        let width = 340.0_f64.min(w - 8.0);
        let [ax, ay, aw, ah] = self.x18.anchor;
        let x = (ax + aw - width).clamp(4.0, (w - width - 4.0).max(4.0));
        Some((x, ay + ah + 6.0, width, ((118.0 + rows * 80.0) * self.css23()).min(h - ay - ah - 16.0).max(120.0)))
    }

    pub fn event28(&mut self, kind: &str, value: &Value) -> bool {
        match kind {
            "rates28" => {
                self.x28.rates_fetching = false;
                match answers28::parse_rates(value) {
                    Some(parsed) => {
                        self.x28.rates = Some(parsed);
                        self.x28.rates_failed = false;
                        self.save("rates", value);
                    }
                    None => self.x28.rates_failed = true,
                }
                self.refresh_answer28();
            }
            _ => return false,
        }
        true
    }

    /// Messages from the page script (highlighter, volume, privacy signals).
    pub fn page_message28(&mut self, sender: u64, body: &Value) -> bool {
        let kind = body["type"].as_str().unwrap_or("");
        if !kind.starts_with("page28-") {
            return false;
        }
        let Some((url, title)) = self.tabs.iter().find(|t| t.id == sender).map(|t| (t.url.clone(), t.title.clone())) else { return true };
        if !web_url(&url) {
            return true;
        }
        self.load28();
        let key = page_key(&url);
        let v = &body["value"];
        match kind {
            "page28-hello" => {
                let marks: Vec<&Value> = if self.incognito { vec![] } else { self.x28.highlights.iter().filter(|h| h["url"] == json!(key)).collect() };
                let script = format!("window.__orbit28&&window.__orbit28.init({});", json!({"highlights": marks}));
                if let Some(view) = self.tabs.iter().find(|t| t.id == sender).and_then(|t| t.view.as_ref()) {
                    let _ = view.evaluate_script(&script);
                }
                self.apply_volume28(sender);
            }
            "page28-hl-add" if !self.incognito => {
                if let Some(h) = clean_highlight(v, &url, &title) {
                    if !self.x28.highlights.iter().any(|x| x["id"] == h["id"]) {
                        self.x28.highlights.push(h);
                        if self.x28.highlights.len() > MAX_HIGHLIGHTS {
                            self.x28.highlights.remove(0);
                        }
                        self.save("highlights", &self.x28.highlights);
                        self.bump28("highlights", 1);
                        self.x28.check_at = None;
                        self.push_panel_state();
                    }
                }
            }
            "page28-hl-remove" => {
                let id = v["id"].as_str().unwrap_or("");
                let before = self.x28.highlights.len();
                self.x28.highlights.retain(|h| !(h["id"] == id && h["url"] == json!(key)));
                if self.x28.highlights.len() != before {
                    self.save("highlights", &self.x28.highlights);
                    self.push_panel_state();
                }
            }
            "page28-hl-color" => {
                let id = v["id"].as_str().unwrap_or("");
                if let Some(color) = v["color"].as_str().filter(|c| COLORS.contains(c)) {
                    if let Some(h) = self.x28.highlights.iter_mut().find(|h| h["id"] == id && h["url"] == json!(key)) {
                        h["color"] = json!(color);
                        self.save("highlights", &self.x28.highlights);
                        self.push_panel_state();
                    }
                }
            }
            "page28-privacy" => {
                let third = v["third"].as_u64().unwrap_or(0).min(500);
                let fp: Vec<Value> = v["fp"].as_array().into_iter().flatten().filter(|k| k.as_str().is_some_and(|k| ["canvas", "webgl", "audio"].contains(&k))).take(3).cloned().collect();
                self.x28.signals.insert(sender, json!({"third": third, "fp": fp}));
                if let Some(g) = Some(self.grade28(sender)).filter(|g| g["letter"] == "A") {
                    if let Some(host) = g["host"].as_str() {
                        if self.x28.a_sites.insert(host.to_string()) && self.counter28("aSites") == 0 {
                            self.bump28("aSites", 1);
                        }
                    }
                }
                if sender == self.active {
                    self.broadcast();
                }
            }
            _ => {}
        }
        true
    }

    /// A page starts over: its old privacy signals no longer apply.
    pub fn loading28(&mut self, id: u64) {
        self.x28.signals.remove(&id);
    }

    pub fn closed28(&mut self, id: u64) {
        self.x28.signals.remove(&id);
        self.x28.volumes.remove(&id);
    }

    pub fn new_tab28(&mut self) {
        self.bump28("tabs", 1);
    }

    pub fn document_script28(&self) -> String {
        let lang = self.lang28();
        let config = json!({"lang": lang, "highlighter": !self.incognito && !self.extra.streamer, "test": std::env::var_os("ORBIT_TEST_DATA").is_some()});
        format!("({})({});", include_str!("../ui/page28.js"), config)
    }

    pub fn action28(&mut self, action: &str, value: &Value) -> bool {
        match action {
            "mixer28" => {
                if self.route_is("mixer") {
                    self.close_app();
                } else {
                    self.anchor_from(value);
                    self.open_app("orbit://mixer", false);
                }
                return true;
            }
            "volume28" => {
                let Some(id) = value["id"].as_u64().filter(|id| self.tabs.iter().any(|t| t.id == *id)) else { return true };
                let v = value["volume"].as_f64().unwrap_or(100.0).clamp(0.0, 100.0).round() as u32;
                if v == 100 {
                    self.x28.volumes.remove(&id);
                } else {
                    self.x28.volumes.insert(id, v);
                }
                self.apply_volume28(id);
                if self.counter28("volume") == 0 {
                    self.bump28("volume", 1);
                    self.x28.check_at = None;
                }
            }
            "mixer28-mute" => {
                if let Some(id) = value.as_u64() {
                    self.tab_command(&json!({"id": id, "command": "mute"}));
                }
            }
            "mixer28-select" => {
                if let Some(id) = value.as_u64() {
                    self.close_app();
                    self.select(id);
                }
                return true;
            }
            "highlight28-open" => {
                let Some(url) = value.as_str().filter(|u| web_url(u)) else { return true };
                let url = url.to_string();
                self.close_app();
                if let Some(id) = self.tabs.iter().find(|t| page_key(&t.url) == page_key(&url)).map(|t| t.id) {
                    self.select(id);
                } else {
                    self.new_tab(url);
                }
                return true;
            }
            "highlight28-delete" => {
                let id = value.as_str().unwrap_or("").to_string();
                let gone: Vec<Value> = self.x28.highlights.iter().filter(|h| h["id"] == json!(id)).cloned().collect();
                self.x28.highlights.retain(|h| h["id"] != json!(id));
                self.save("highlights", &self.x28.highlights);
                for h in gone {
                    for tab in self.tabs.iter().filter(|t| page_key(&t.url) == h["url"].as_str().unwrap_or("")) {
                        if let Some(view) = &tab.view {
                            let _ = view.evaluate_script(&format!("window.__orbit28&&window.__orbit28.remove({});", json!(id)));
                        }
                    }
                }
            }
            "game28" => {
                let score = value["score"].as_u64().unwrap_or(0).min(1_000_000);
                self.bump28("gamePlays", 1);
                if score > self.counter28("gameBest") && !self.incognito {
                    self.x28.ach["counters"]["gameBest"] = json!(score);
                    self.x28.ach_dirty = true;
                }
                self.x28.check_at = None;
            }
            "achievements28-seen" => {
                self.hide_toast28();
                return true;
            }
            "achievements28-open" => {
                self.hide_toast28();
                self.navigate("orbit://achievements");
                return true;
            }
            _ => return false,
        }
        self.broadcast();
        self.push_panel_state();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grades_follow_what_pages_do() {
        assert_eq!(grade(true, 0, 0, 2, &[])["letter"], "A");
        assert_eq!(grade(true, 2, 2, 6, &[])["letter"], "B");
        assert_eq!(grade(false, 0, 0, 0, &[])["letter"], "C");
        let bad = grade(false, 30, 20, 40, &["canvas".into(), "webgl".into(), "audio".into()]);
        assert_eq!(bad["letter"], "F");
        assert_eq!(bad["score"], 0);
        let g = grade(true, 0, 3, 3, &["canvas".into()]);
        assert_eq!(g["score"], 73);
        assert_eq!(g["letter"], "C");
        assert_eq!(g["reasons"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn highlights_are_cleaned() {
        let h = clean_highlight(&json!({"id":"abc123","text":"Ważne\u{0007} zdanie","color":"evil","prefix":"x".repeat(300)}), "https://example.com/a#part", "Tytuł").unwrap();
        assert_eq!(h["text"], "Ważne zdanie");
        assert_eq!(h["color"], "yellow");
        assert_eq!(h["url"], "https://example.com/a");
        assert_eq!(h["host"], "example.com");
        assert_eq!(h["prefix"].as_str().unwrap().len(), 64);
        assert!(clean_highlight(&json!({"id":"abc123","text":" "}), "https://e.com", "").is_none());
        assert!(clean_highlight(&json!({"id":"<>","text":"tekst"}), "https://e.com", "").is_none());
    }
}
