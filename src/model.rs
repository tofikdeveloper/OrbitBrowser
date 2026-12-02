use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use url::Url;

pub const PAGES: &[(&str, &str)] = &[
    ("welcome", "Welcome to Orbit"),
    ("omnibox", "Podpowiedzi"),
    ("bookmark-folder", "Folder zakładek"),
    ("bookmark-menu", "Menu zakładek"),
    ("nav-history", "Historia karty"), ("permission23", "Uprawnienia strony"), ("prompt25", "Pytanie strony"), ("passwords", "Hasła"), ("phone", "Połącz telefon"),
    ("tab-search", "Szukaj w kartach"),
    ("devkit", "Narzędzia twórcy"),
    ("source", "Źródło strony"),
    ("address-menu", "Pasek adresu"),
    ("qr", "Kod QR strony"),
    ("site-info", "Informacje o witrynie"),
    ("notes", "Notatki"),
    ("highlights", "Zakreślenia"),
    ("mixer", "Mikser dźwięku"),
    ("achievements", "Osiągnięcia"),
    ("wrapped", "Orbit Wrapped"),
    ("emails", "Maskowane e-maile"),
    ("peek", "Podgląd linku"),
    ("autofill-pick", "Wypełnij formularz"),
    ("autofill", "Adresy i autouzupełnianie"),
    ("screen-time", "Czas na stronach"),
    ("stats", "Statystyki ochrony"),
    ("updates", "Orbit updates"),
    ("profile-menu", "Profile Orbit"),
    ("profiles", "Profile Orbit"),
    ("themes", "Motywy"),
    ("group-list", "Karty w grupie"),
    ("bookmark-edit", "Edytuj zakładkę"),
    ("tab-preview", "Podgląd karty"),
    ("tab-context", "Menu karty"),
    ("appearance", "Wygląd"),
    ("extension-heading", "Panel rozszerzenia"),
    ("menu", "Menu Orbit"),
    ("extension-menu", "Rozszerzenia"),
    ("import", "Import danych"),
    ("protection", "Ochrona"),
    ("control", "Orbit Control"),
    ("extensions", "Rozszerzenia"),
    ("tools", "Narzędzia Orbit"),
    ("split-picker", "Podzielony widok"),
    ("group-edit", "Grupa kart"),
    ("translate", "Tłumacz stronę"),
    ("capture-select", "Zrzut ekranu"),
    ("capture-editor", "Edytor zrzutu"),
    ("capture-toast", "Zrzut gotowy"),
    ("newtab", "Nowa karta"),
    ("settings", "Ustawienia"),
    ("history", "Historia"),
    ("downloads", "Pobrane"),
    ("bookmarks", "Zakładki"),
    ("about", "O przeglądarce"),
    ("urls", "Strony Orbit"),
];
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub fn web_url(s: &str) -> bool {
    Url::parse(s).is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some())
}
/// A local file (file:///C:/... or file://server/share/...).
pub fn local_file(s: &str) -> bool {
    Url::parse(s).is_ok_and(|u| u.scheme() == "file" && u.to_file_path().is_ok())
}
/// "C:\folder\file.pdf", "C:/x.html", "\\server\share\a.txt" or file:// → file URL.
pub fn file_url(input: &str) -> Option<String> {
    let s = input.trim().trim_matches('"');
    if s.to_ascii_lowercase().starts_with("file:") {
        return Url::parse(s).ok().filter(|u| u.scheme() == "file").map(|u| u.to_string());
    }
    let b = s.as_bytes();
    let drive = b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/');
    if drive || s.starts_with("\\\\") {
        return Url::from_file_path(s.replace('/', "\\")).ok().map(|u| u.to_string());
    }
    None
}
pub fn native_internal(s: &str) -> bool {
    Url::parse(s).is_ok_and(|u| {
        u.scheme() == "https"
            && u.port().is_none()
            && u.username().is_empty()
            && matches!(
                u.host_str(),
                Some("orbit.pages" | "orbit.shell" | "orbit.assets")
            )
    })
}
pub fn trusted_origin(s: &str, shell: bool) -> bool {
    Url::parse(s).is_ok_and(|u| {
        u.scheme() == "https"
            && u.port().is_none()
            && u.username().is_empty()
            && u.password().is_none()
            && u.host_str() == Some("orbit.shell")
            && if shell {
                u.path() == "/index.html"
            } else {
                u.path().starts_with("/panels/")
            }
    })
}
pub fn native_url(s: &str) -> String {
    if let Some(page) = s.strip_prefix("orbit://") {
        format!("https://orbit.shell/panels/{page}")
    } else {
        s.to_string()
    }
}
pub fn logical_url(s: &str) -> String {
    if let Some(page) = s
        .strip_prefix("https://orbit.shell/panels/")
        .or_else(|| s.strip_prefix("https://orbit.pages/"))
    {
        format!("orbit://{}", page.trim_end_matches('/'))
    } else {
        s.to_string()
    }
}
pub fn title_for(s: &str) -> String {
    if let Some(page) = s.strip_prefix("orbit://") {
        PAGES
            .iter()
            .find(|(p, _)| *p == page.split('#').next().unwrap_or(page))
            .map(|(_, t)| t.to_string())
            .unwrap_or("Nieznana strona".into())
    } else {
        Url::parse(s)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or("Nowa karta".into())
    }
}
pub fn resolve(input: &str, engine: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() || s.len() > 8192 {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("orbit://") || lower.starts_with("chrome://") {
        let parsed = Url::parse(&format!("orbit://{}", s.split_once("://")?.1)).ok()?;
        if !parsed.username().is_empty() || parsed.password().is_some() || parsed.port().is_some() {
            return None;
        }
        let host = match parsed.host_str()? {
            "version" => "about",
            "corner" | "gx-control" => "control",
            "chrome-urls" | "pages" => "urls",
            other => other,
        };
        let path = if parsed.path() == "/" {
            ""
        } else {
            parsed.path()
        };
        return Some(format!(
            "orbit://{host}{path}{}{}",
            parsed.query().map(|q| format!("?{q}")).unwrap_or_default(),
            parsed
                .fragment()
                .map(|q| format!("#{q}"))
                .unwrap_or_default()
        ));
    }
    if let Some(file) = file_url(s) {
        return Some(file);
    }
    if let Some(repo) = crate::features29::repo_alias(s) {
        return Some(repo);
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let u = Url::parse(s).ok()?;
        return (web_url(s) && !native_internal(s)).then(|| u.to_string());
    }
    let host = s.split(['/', '?', '#']).next().unwrap_or("");
    let local = host == "localhost"
        || host.starts_with("localhost:")
        || host.starts_with("127.")
        || host.starts_with("[::1]");
    if !s.contains(char::is_whitespace) && (host.contains('.') || local || host.starts_with('[')) {
        let url = format!("{}://{s}", if local { "http" } else { "https" });
        if let Ok(u) = Url::parse(&url) {
            if u.username().is_empty() && u.password().is_none() && !native_internal(&url) {
                return Some(u.to_string());
            }
        }
    }
    if s.split_once(':').is_some_and(|(p, _)| {
        p.chars()
            .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
    }) {
        return None;
    }
    // keywords: "yt kot", "w Kraków", "gh wry"...
    if let Some((word, rest)) = s.split_once(' ') {
        let rest = rest.trim();
        if !rest.is_empty() {
            if let Some(template) = keyword_template(&word.to_ascii_lowercase()) {
                return Some(fill_template(&template, rest));
            }
        }
    }
    let custom = custom_search();
    let template = match engine {
        "custom" if !custom.is_empty() => custom,
        other => engine_template(other).to_string(),
    };
    Some(fill_template(&template, s))
}
static CUSTOM_SEARCH: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());
static WIKI_LANG: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());
pub fn set_custom_search(t: &str) {
    if let Ok(mut g) = CUSTOM_SEARCH.write() {
        *g = t.to_string();
    }
}
pub fn set_wiki_lang(lang: &str) {
    if let Ok(mut g) = WIKI_LANG.write() {
        *g = if ["pl", "en", "es", "ru", "de"].contains(&lang) { lang.to_string() } else { "en".into() };
    }
}
fn custom_search() -> String {
    CUSTOM_SEARCH.read().map(|g| g.clone()).unwrap_or_default()
}
pub fn engine_template(engine: &str) -> &'static str {
    match engine {
        "google" => "https://www.google.com/search?q=%s",
        "bing" => "https://www.bing.com/search?q=%s",
        "brave" => "https://search.brave.com/search?q=%s",
        "ecosia" => "https://www.ecosia.org/search?q=%s",
        "startpage" => "https://www.startpage.com/do/search?q=%s",
        "yandex" => "https://yandex.com/search/?text=%s",
        _ => "https://duckduckgo.com/?q=%s",
    }
}
pub fn keyword_template(word: &str) -> Option<String> {
    let wiki = WIKI_LANG.read().map(|g| g.clone()).unwrap_or_default();
    let wiki = if wiki.is_empty() { "en".to_string() } else { wiki };
    Some(match word {
        "g" => engine_template("google").into(),
        "b" => engine_template("bing").into(),
        "d" | "ddg" => engine_template("duckduckgo").into(),
        "br" => engine_template("brave").into(),
        "yt" => "https://www.youtube.com/results?search_query=%s".into(),
        "wiki" => format!("https://{wiki}.wikipedia.org/w/index.php?search=%s"),
        "gh" => "https://github.com/search?q=%s".into(),
        "maps" => "https://www.google.com/maps/search/%s".into(),
        "tr" => "https://translate.google.com/?sl=auto&text=%s".into(),
        _ => return None,
    })
}
pub fn valid_search_template(t: &str) -> bool {
    t.len() <= 1024
        && t.matches("%s").count() == 1
        && t.starts_with("https://")
        && Url::parse(&t.replace("%s", "x")).is_ok_and(|u| u.host_str().is_some() && u.username().is_empty() && u.password().is_none())
}
fn fill_template(t: &str, q: &str) -> String {
    let enc: String = url::form_urlencoded::byte_serialize(q.as_bytes()).collect();
    t.replace("%s", &enc)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    pub ui_language: String,
    pub setup_complete: bool,
    pub sounds_enabled: bool,
    pub show_tips: bool,
    pub dismissed_tips: Vec<String>,
    pub website_theme: String,
    pub ui_density: String,
    pub brand_icon: String,
    pub capture_shortcut: String,
    pub mouse_gestures: bool,
    pub tabs_layout: String,
    pub picture_in_picture: bool,
    pub pip_keep_playing: bool,
    pub spellcheck: bool,
    pub ai_enabled: bool,
    pub ai_page_context: bool,
    pub ai_provider: String,
    pub bookmark_dialog: bool,
    pub browser_color: String,
    pub browser_theme: String,
    pub wallpaper: String,
    pub show_shortcuts: bool,
    pub shortcut_rows: u8,
    pub start_shortcuts: Vec<StartShortcut>,
    pub pinned_extensions: Vec<String>,
    pub block_ads: bool,
    pub block_trackers: bool,
    pub protection_exceptions: Vec<String>,
    pub theme: String,
    pub accent: String,
    pub animations: bool,
    pub hardware_acceleration: bool,
    /// Orbit 0.29: tabs, toolbar and address bar drawn natively (not as a web page).
    pub native_frame: bool,
    pub link_previews: bool,
    pub reading_time: bool,
    pub masked_emails: bool,
    pub show_bookmarks: bool,
    pub search_engine: String,
    pub custom_search: String,
    pub save_passwords: bool,
    pub remember_zoom: bool,
    pub search_suggest: bool,
    pub startup: String,
    pub ask_download: bool,
    pub startup_animation: bool,
    pub home_page: String,
    pub zoom: u16,
    pub remember_history: bool,
    pub sleeping_tabs: bool,
    pub sidebar_visible: bool,
    pub ram_budget_enabled: bool,
    pub ram_budget_mi_b: u32,
    pub cpu_limit_enabled: bool,
    pub cpu_limit_percent: u32,
    pub social_shortcuts: Vec<SocialShortcut>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialShortcut {
    pub id: String,
    pub name: String,
    pub url: String,
    pub icon: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartShortcut {
    pub id: String,
    pub title: String,
    pub url: String,
}
fn default_start_shortcuts() -> Vec<StartShortcut> {
    [
        ("youtube", "YouTube", "https://www.youtube.com/"),
        ("github", "GitHub", "https://github.com/"),
        ("wikipedia", "Wikipedia", "https://pl.wikipedia.org/"),
        ("reddit", "Reddit", "https://www.reddit.com/"),
    ]
    .into_iter()
    .map(|(id, title, url)| StartShortcut {
        id: id.into(),
        title: title.into(),
        url: url.into(),
    })
    .collect()
}
pub fn default_socials() -> Vec<SocialShortcut> {
    [
        (
            "messenger",
            "Messenger",
            "https://www.facebook.com/messages/",
        ),
        ("discord", "Discord", "https://discord.com/app"),
        ("whatsapp", "WhatsApp", "https://web.whatsapp.com/"),
        ("telegram", "Telegram", "https://web.telegram.org/k/"),
        ("spotify", "Spotify", "https://open.spotify.com/"),
    ]
    .into_iter()
    .map(|(id, name, url)| SocialShortcut {
        id: id.into(),
        name: name.into(),
        url: url.into(),
        icon: id.into(),
    })
    .collect()
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            ui_language: "en".into(),
            setup_complete: false,
            sounds_enabled: true,
            show_tips: true,
            dismissed_tips: vec![],
            website_theme: "system".into(),
            ui_density: "auto".into(),
            brand_icon: "auto".into(),
            capture_shortcut: "Shift+S".into(),
            mouse_gestures: true,
            tabs_layout: "horizontal".into(),
            picture_in_picture: true,
            pip_keep_playing: true,
            spellcheck: true,
            ai_enabled: true,
            ai_page_context: true,
            ai_provider: "chatgpt".into(),
            bookmark_dialog: true,
            browser_color: "neutral".into(),
            browser_theme: "custom".into(),
            wallpaper: "none".into(),
            show_shortcuts: true,
            shortcut_rows: 2,
            start_shortcuts: default_start_shortcuts(),
            pinned_extensions: Vec::new(),
            block_ads: true,
            block_trackers: true,
            protection_exceptions: Vec::new(),
            theme: "light".into(),
            accent: "blue".into(),
            animations: true,
            hardware_acceleration: true,
            native_frame: true,
            link_previews: true,
            reading_time: true,
            masked_emails: true,
            show_bookmarks: true,
            search_engine: "duckduckgo".into(),
            custom_search: String::new(),
            save_passwords: true,
            remember_zoom: true,
            search_suggest: true,
            startup: "ask".into(),
            ask_download: false,
            startup_animation: true,
            home_page: "orbit://newtab".into(),
            zoom: 100,
            remember_history: true,
            sleeping_tabs: true,
            sidebar_visible: true,
            ram_budget_enabled: false,
            ram_budget_mi_b: 1024,
            cpu_limit_enabled: false,
            cpu_limit_percent: 50,
            social_shortcuts: default_socials(),
        }
    }
}
impl Preferences {
    pub fn patch(&mut self, patch: &Value) {
        for (key, choices) in [
            ("uiLanguage", &["en", "pl", "es", "ru", "de"][..]),
            ("websiteTheme", &["system", "light", "dark"][..]),
            ("uiDensity", &["auto", "standard", "compact", "touch"][..]),
            ("brandIcon", &["auto", "blue", "light", "dark"][..]),
            ("startup", &["ask", "restore", "newtab"][..]),
        ] {
            if let Some(v) = patch[key].as_str().filter(|v| choices.contains(v)) {
                match key {
                    "uiLanguage" => self.ui_language = v.into(),
                    "websiteTheme" => self.website_theme = v.into(),
                    "uiDensity" => self.ui_density = v.into(),
                    "startup" => self.startup = v.into(),
                    _ => self.brand_icon = v.into(),
                }
            }
        }
        if let Some(v) = patch["setupComplete"].as_bool() {
            self.setup_complete = v;
        }
        if let Some(v) = patch["soundsEnabled"].as_bool() {
            self.sounds_enabled = v;
        }
        if let Some(v) = patch["showTips"].as_bool() {
            self.show_tips = v;
        }
        if let Some(v) = patch["dismissedTips"].as_array() {
            self.dismissed_tips = v
                .iter()
                .filter_map(Value::as_str)
                .filter(|v| ["default-browser", "pin-taskbar"].contains(v))
                .take(2)
                .map(str::to_owned)
                .collect();
        }

        if let Some(id) = patch["browserTheme"]
            .as_str()
            .filter(|id| crate::themes15::valid(id))
        {
            self.browser_theme = id.into();
        } else if patch.get("browserColor").is_some()
            || patch.get("accent").is_some()
            || patch.get("theme").is_some()
        {
            self.browser_theme = "custom".into();
        }
        if let Some(s) = patch["captureShortcut"]
            .as_str()
            .filter(|s| ["Shift+S", "Ctrl+Shift+S", "Alt+Shift+S"].contains(s))
        {
            self.capture_shortcut = s.into();
        }
        if let Some(b) = patch["mouseGestures"].as_bool() {
            self.mouse_gestures = b;
        }
        if let Some(s) = patch["tabsLayout"]
            .as_str()
            .filter(|s| ["horizontal", "vertical"].contains(s))
        {
            self.tabs_layout = s.into();
        }
        if let Some(s) = patch["aiProvider"]
            .as_str()
            .filter(|s| ["chatgpt", "claude", "gemini"].contains(s))
        {
            self.ai_provider = s.into();
        }
        for (key, target) in [
            ("pictureInPicture", &mut self.picture_in_picture),
            ("pipKeepPlaying", &mut self.pip_keep_playing),
            ("spellcheck", &mut self.spellcheck),
            ("aiEnabled", &mut self.ai_enabled),
            ("aiPageContext", &mut self.ai_page_context),
            ("bookmarkDialog", &mut self.bookmark_dialog),
        ] {
            if let Some(b) = patch[key].as_bool() {
                *target = b;
            }
        }

        if let Some(s) = patch["browserColor"]
            .as_str()
            .filter(|s| ["neutral", "indigo", "plum", "forest", "copper", "ocean"].contains(s))
        {
            self.browser_color = s.into();
        }
        if let Some(s) = patch["wallpaper"].as_str().filter(|s| {
            [
                "none", "sky", "sand", "lavender", "orion", "earth", "galaxy", "moon", "custom",
            ]
            .contains(s)
        }) {
            self.wallpaper = s.into();
        }
        if let Some(b) = patch["showShortcuts"].as_bool() {
            self.show_shortcuts = b;
        }
        if let Some(n) = patch["shortcutRows"]
            .as_u64()
            .filter(|n| (1..=4).contains(n))
        {
            self.shortcut_rows = n as u8;
        }
        if let Some(list) = patch["startShortcuts"].as_array().filter(|v| v.len() <= 32) {
            let mut ids = std::collections::HashSet::new();
            self.start_shortcuts = list
                .iter()
                .filter_map(|v| {
                    let id = v["id"].as_str()?;
                    let title = v["title"].as_str()?.trim();
                    let url = v["url"].as_str()?;
                    let parsed = Url::parse(url).ok()?;
                    if id.is_empty()
                        || id.len() > 48
                        || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                        || !ids.insert(id.to_string())
                        || title.is_empty()
                        || url.len() > 2048
                        || !web_url(url)
                        || native_internal(url)
                        || !parsed.username().is_empty()
                        || parsed.password().is_some()
                    {
                        return None;
                    }
                    Some(StartShortcut {
                        id: id.into(),
                        title: title.chars().take(48).collect(),
                        url: parsed.into(),
                    })
                })
                .collect();
        }
        if let Some(list) = patch["pinnedExtensions"]
            .as_array()
            .filter(|l| l.len() <= 12)
        {
            self.pinned_extensions = list
                .iter()
                .filter_map(Value::as_str)
                .filter(|s| s.len() == 32 && s.bytes().all(|b| (b'a'..=b'p').contains(&b)))
                .map(str::to_string)
                .collect();
            self.pinned_extensions.dedup();
        }
        if let Some(value) = patch["blockAds"].as_bool() {
            self.block_ads = value;
        }
        if let Some(value) = patch["blockTrackers"].as_bool() {
            self.block_trackers = value;
        }
        if let Some(values) = patch["protectionExceptions"]
            .as_array()
            .filter(|v| v.len() <= 200)
        {
            self.protection_exceptions = values
                .iter()
                .filter_map(|v| v.as_str())
                .filter(|s| {
                    s.len() < 254
                        && !s.contains(['/', '@'])
                        && url::Url::parse(&format!("https://{s}"))
                            .ok()
                            .is_some_and(|u| u.host_str() == Some(*s) && u.port().is_none())
                })
                .map(str::to_string)
                .collect();
        }
        for (key, choices) in [
            ("theme", &["light", "dark", "system"][..]),
            ("accent", &["blue", "violet", "teal", "rose", "amber"][..]),
            ("searchEngine", &["duckduckgo", "google", "bing", "brave", "ecosia", "startpage", "yandex", "custom"][..]),
        ] {
            if let Some(s) = patch[key].as_str().filter(|v| choices.contains(v)) {
                match key {
                    "theme" => self.theme = s.into(),
                    "accent" => self.accent = s.into(),
                    _ => self.search_engine = s.into(),
                }
            }
        }
        for key in [
            "animations",
            "showBookmarks",
            "rememberHistory",
            "sleepingTabs",
            "sidebarVisible",
            "ramBudgetEnabled",
            "cpuLimitEnabled",
            "savePasswords",
            "rememberZoom",
            "searchSuggest",
            "askDownload",
            "startupAnimation",
            "hardwareAcceleration",
            "nativeFrame",
            "linkPreviews",
            "readingTime",
            "maskedEmails",
        ] {
            if let Some(b) = patch[key].as_bool() {
                match key {
                    "animations" => self.animations = b,
                    "showBookmarks" => self.show_bookmarks = b,
                    "rememberHistory" => self.remember_history = b,
                    "sleepingTabs" => self.sleeping_tabs = b,
                    "sidebarVisible" => self.sidebar_visible = b,
                    "ramBudgetEnabled" => self.ram_budget_enabled = b,
                    "savePasswords" => self.save_passwords = b,
                    "rememberZoom" => self.remember_zoom = b,
                    "searchSuggest" => self.search_suggest = b,
                    "askDownload" => self.ask_download = b,
                    "startupAnimation" => self.startup_animation = b,
                    "hardwareAcceleration" => self.hardware_acceleration = b,
                    "nativeFrame" => self.native_frame = b,
                    "linkPreviews" => self.link_previews = b,
                    "readingTime" => self.reading_time = b,
                    "maskedEmails" => self.masked_emails = b,
                    _ => self.cpu_limit_enabled = b,
                }
            }
        }
        if let Some(t) = patch["customSearch"].as_str() {
            let t = t.trim();
            if t.is_empty() || valid_search_template(t) {
                self.custom_search = t.to_string();
                set_custom_search(&self.custom_search);
            }
        }
        if self.search_engine == "custom" && self.custom_search.is_empty() {
            self.search_engine = "duckduckgo".into();
        }
        if let Some(z) = patch["zoom"]
            .as_u64()
            .filter(|z| [80, 90, 100, 110, 125, 150].contains(z))
        {
            self.zoom = z as u16;
        }
        if let Some(n) = patch["ramBudgetMiB"]
            .as_u64()
            .filter(|n| (512..=16384).contains(n) && n % 128 == 0)
        {
            self.ram_budget_mi_b = n as u32;
        }
        if let Some(n) = patch["cpuLimitPercent"]
            .as_u64()
            .filter(|n| (1..=100).contains(n))
        {
            self.cpu_limit_percent = n as u32;
        }
        if let Some(list) = patch["socialShortcuts"]
            .as_array()
            .filter(|list| list.len() <= 8)
        {
            let mut valid = Vec::new();
            for item in list {
                let (Some(id), Some(name), Some(address)) = (
                    item["id"].as_str(),
                    item["name"].as_str(),
                    item["url"].as_str(),
                ) else {
                    continue;
                };
                if id.is_empty()
                    || id.len() > 48
                    || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                    || name.trim().is_empty()
                {
                    continue;
                }
                let Ok(url) = Url::parse(address) else {
                    continue;
                };
                if address.len() > 2048
                    || !web_url(address)
                    || native_internal(address)
                    || !url.username().is_empty()
                    || url.password().is_some()
                {
                    continue;
                }
                if url.scheme() != "https"
                    && !matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
                {
                    continue;
                }
                if valid.iter().any(|s: &SocialShortcut| s.id == id) {
                    continue;
                }
                let icon = item["icon"]
                    .as_str()
                    .filter(|s| {
                        ["messenger", "discord", "whatsapp", "telegram", "spotify", "globe"].contains(s)
                    })
                    .unwrap_or("globe");
                valid.push(SocialShortcut {
                    id: id.into(),
                    name: name.trim().chars().take(24).collect(),
                    url: url.into(),
                    icon: icon.into(),
                });
            }
            self.social_shortcuts = valid;
        }
        if let Some(s) = patch["homePage"].as_str().filter(|s| s.len() <= 2048) {
            if let Some(u) = resolve(s, &self.search_engine) {
                if web_url(&u) || PAGES.iter().any(|(p, _)| u == format!("orbit://{p}")) {
                    self.home_page = u;
                }
            }
        }
    }
}
pub struct Store {
    pub dir: PathBuf,
    pub preferences: Preferences,
    pub bookmarks: Vec<Value>,
    pub history: Vec<Value>,
    pub downloads: Vec<Value>,
}
impl Store {
    pub fn read(dir: PathBuf) -> Self {
        let read = |name: &str| -> Value {
            fs::read(dir.join(format!("{name}.json")))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or(Value::Null)
        };
        let mut preferences = Preferences::default();
        let saved = read("preferences");
        preferences.patch(&saved);
        // Existing profiles predate the first-run flag; preserve their completed setup.
        if saved.is_object() && saved.get("setupComplete").is_none() {
            preferences.setup_complete = true;
        }
        // First run: start in the Windows display language when Orbit speaks it.
        if !saved.is_object() && std::env::var_os("ORBIT_TEST_DATA").is_none() {
            if let Some(lang) = system_language() {
                preferences.patch(&json!({"uiLanguage":lang}));
            }
        }
        if std::env::var_os("ORBIT_TEST_DATA").is_some() {
            if std::env::var_os("ORBIT_TEST_SKIP_SETUP").is_some() {
                preferences.setup_complete = true;
            }
            if let Ok(locale) = std::env::var("ORBIT_TEST_UI_LANGUAGE") {
                preferences.patch(&json!({"uiLanguage":locale}));
            }
            if std::env::var_os("ORBIT_TEST_MUTED").is_some() {
                preferences.sounds_enabled = false;
            }
        }
        let list = |name: &str, limit: usize| {
            read(name)
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .take(limit)
                .collect::<Vec<_>>()
        };
        let bookmarks = list("bookmarks", 5000)
            .into_iter()
            .filter(|v| v["url"].as_str().is_some_and(web_url) && v["title"].is_string())
            .collect();
        let history = list("history", 10000)
            .into_iter()
            .filter(|v| v["url"].as_str().is_some_and(web_url) && v["id"].is_string())
            .collect();
        let downloads = list("downloads", 200)
            .into_iter()
            .filter(|v| v["id"].is_string() && v["path"].is_string())
            .map(|mut v| {
                if v["status"] == "progressing" {
                    v["status"] = json!("interrupted");
                }
                v
            })
            .collect();
        Self {
            dir,
            preferences,
            bookmarks,
            history,
            downloads,
        }
    }
    pub fn save(&self, name: &str, value: &impl Serialize) -> std::io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let target = self.dir.join(format!("{name}.json"));
        let tmp = self.dir.join(format!("{name}.json.tmp"));
        fs::write(&tmp, serde_json::to_vec_pretty(value)?)?;
        fs::rename(tmp, target)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn personal_preferences_reject_unsafe_shortcuts_and_wallpapers() {
        let mut p = Preferences::default();
        p.patch(&json!({"browserColor":"forest","wallpaper":"orion","shortcutRows":3,"startShortcuts":[{"id":"good","title":"Example","url":"https://example.com/"},{"id":"bad","title":"Bad","url":"javascript:alert(1)"},{"id":"private","title":"Credentials","url":"https://user:secret@example.com/"},{"id":"internal","title":"Native","url":"https://orbit.shell/index.html"}]}));
        assert_eq!(p.start_shortcuts.len(), 1);
        assert_eq!(p.browser_color, "forest");
        assert_eq!(p.wallpaper, "orion");
        assert_eq!(p.shortcut_rows, 3);
        p.patch(
            &json!({"browserColor":"#000","wallpaper":"file:///private.png","shortcutRows":99}),
        );
        assert_eq!(p.wallpaper, "orion");
        assert_eq!(p.shortcut_rows, 3);
    }
    #[test]
    fn address_and_aliases() {
        assert_eq!(
            resolve("orbit://corner", "duckduckgo").unwrap(),
            "orbit://control"
        );
        assert_eq!(
            resolve("chrome://settings/", "duckduckgo").unwrap(),
            "orbit://settings"
        );
        assert_eq!(
            resolve("chrome://version", "duckduckgo").unwrap(),
            "orbit://about"
        );
        assert_eq!(
            resolve("localhost:3000/a", "duckduckgo").unwrap(),
            "http://localhost:3000/a"
        );
        assert_eq!(
            resolve("example.com", "duckduckgo").unwrap(),
            "https://example.com/"
        );
        assert!(
            resolve("koty i psy", "google")
                .unwrap()
                .contains("q=koty+i+psy")
        );
    }
    #[test]
    fn rejects_unsafe_urls() {
        for s in [
            "javascript:alert(1)",
            "data:text/html,hello",
            "orbit://user:pass@settings",
            "https://orbit.shell/index.html",
        ] {
            assert!(resolve(s, "duckduckgo").is_none(), "{s}");
        }
        assert!(!trusted_origin(
            "https://orbit.pages.evil.com/settings",
            false
        ));
        assert!(!trusted_origin("https://orbit.pages:444/settings", false));
    }
    #[test]
    fn preferences_validate() {
        let mut p = Preferences::default();
        p.patch(&json!({"theme":"dark","zoom":125,"animations":false,"accent":"teal"}));
        assert_eq!(p.zoom, 125);
        assert!(!p.animations);
        p.patch(&json!({"theme":"evil","zoom":999,"homePage":"javascript:alert(1)"}));
        assert_eq!(p.theme, "dark");
        assert_eq!(p.home_page, "orbit://newtab");
    }
    #[test]
    fn resource_preferences_and_social_urls_are_validated() {
        let mut p = Preferences::default();
        p.patch(&json!({"ramBudgetEnabled":true,"ramBudgetMiB":512,"cpuLimitEnabled":true,"cpuLimitPercent":5,"sidebarVisible":false}));
        assert_eq!(p.ram_budget_mi_b, 512);
        assert_eq!(p.cpu_limit_percent, 5);
        assert!(p.cpu_limit_enabled);
        assert!(!p.sidebar_visible);
        p.patch(&json!({"ramBudgetMiB":12,"cpuLimitPercent":0}));
        assert_eq!(p.ram_budget_mi_b, 512);
        assert_eq!(p.cpu_limit_percent, 5);
        p.patch(&json!({"socialShortcuts":[{"id":"bad","name":"Unsafe","url":"javascript:alert(1)"},{"id":"native","name":"Internal","url":"https://orbit.pages/control"},{"id":"http","name":"Unencrypted","url":"http://example.com/"},{"id":"good","name":"Discord","url":"https://discord.com/app","icon":"discord"}]}));
        assert_eq!(p.social_shortcuts.len(), 1);
        assert_eq!(p.social_shortcuts[0].id, "good");
        let value = serde_json::to_value(p).unwrap();
        assert_eq!(value["ramBudgetMiB"], 512);
        assert_eq!(value["cpuLimitPercent"], 5);
    }
    #[test]
    fn shared_ui_origin_keeps_shell_and_panel_roles_separate() {
        assert!(trusted_origin("https://orbit.shell/index.html", true));
        assert!(trusted_origin(
            "https://orbit.shell/panels/settings?panel=1",
            false
        ));
        for (url, shell) in [
            ("https://orbit.shell/panels/settings", true),
            ("https://orbit.shell/index.html", false),
            ("https://orbit.shell/panels-evil/settings", false),
            ("https://orbit.shell/panels/../index.html", false),
            ("https://:secret@orbit.shell/panels/settings", false),
            ("https://orbit.shell:444/panels/settings", false),
            ("https://orbit.shell.evil/panels/settings", false),
        ] {
            assert!(!trusted_origin(url, shell), "{url}");
        }
    }
    #[test]
    fn experience_preferences_are_validated() {
        let mut p = Preferences::default();
        assert_eq!(p.ui_language, "en");
        assert!(!p.setup_complete);
        p.patch(&json!({"uiLanguage":"de","websiteTheme":"dark","uiDensity":"touch","brandIcon":"blue","soundsEnabled":false,"dismissedTips":["pin-taskbar","unsafe"]}));
        assert_eq!(p.ui_language, "de");
        assert_eq!(p.website_theme, "dark");
        assert_eq!(p.ui_density, "touch");
        assert_eq!(p.brand_icon, "blue");
        assert!(!p.sounds_enabled);
        assert_eq!(p.dismissed_tips, vec!["pin-taskbar"]);
        p.patch(&json!({"uiLanguage":"javascript:bad","websiteTheme":"sepia","uiDensity":"giant","brandIcon":"file:///bad"}));
        assert_eq!(p.ui_language, "de");
        assert_eq!(p.website_theme, "dark");
        assert_eq!(p.ui_density, "touch");
        assert_eq!(p.brand_icon, "blue");
    }
    #[test]
    fn native_roundtrip() {
        let logical = "orbit://settings#appearance";
        assert_eq!(logical_url(&native_url(logical)), logical);
    }
}

/// The Windows display language as one of Orbit's interface languages.
pub fn system_language() -> Option<&'static str> {
    let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3ff;
    match id {
        0x15 => Some("pl"),
        0x0a => Some("es"),
        0x19 => Some("ru"),
        0x07 => Some("de"),
        0x09 => Some("en"),
        _ => None,
    }
}
