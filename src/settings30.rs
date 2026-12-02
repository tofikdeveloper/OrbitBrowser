//! Orbit 0.29 — native Settings (orbit://settings). A window drawn by Rust with
//! Direct2D over the page area, instead of the web Settings page.
//!
//! The categories and rows come from one schema: switches, choice lists,
//! segmented choices, buttons and text fields, each bound to a preference (or
//! a memory / capture setting) and changed with the engine's own actions. The
//! few rich sections (passwords, custom look, clearing data, time limits…)
//! open the web Settings at that section ("orbit://settings?web#…").

use crate::Event;
use crate::frame30::{build_path, rgb};
use crate::menu30::{load_locale, rect, tr, wide};
use crate::search30::{colorref, colors, text_format};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::OnceLock,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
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
use windows_numerics::Matrix3x2;
use winit::event_loop::EventLoopProxy;

/* ------------------------------------------------------------------ schema */

/// Where a row's value lives and how it is changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Src {
    /// `state.preferences[key]`, changed with `preferences`.
    Pref(&'static str),
    /// `state.x20.memory.softLimit`, changed with `memory-settings`.
    SoftLimit,
    /// `state.x20.memory.autoMinutes`, changed with `memory-settings`.
    AutoMinutes,
    /// `state.x25.copyCaptures` (on unless false), changed with `x25-preferences`.
    CopyCaptures,
}

/// A button that asks first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    History,
    Reset,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// A subsection title between cards.
    Heading,
    Switch(Src),
    /// A drop-down list: (value, label).
    Choice(Src, &'static [(&'static str, &'static str)]),
    /// Side-by-side choices: (value, label).
    Segment(Src, &'static [(&'static str, &'static str)]),
    /// (label, action, confirmation)
    Button(&'static str, &'static str, Option<Ask>),
    /// A text field with a Save button.
    Text(Src, &'static str),
    /// Opens the web Settings at a section: (label, section).
    Link(&'static str, &'static str),
    /// Text only.
    Info,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    pub kind: Kind,
    /// A second, smaller button left of the control: (label, action).
    pub extra: Option<(&'static str, &'static str)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Category {
    pub id: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub rows: Vec<Row>,
}

const ENGINES: &[(&str, &str)] = &[
    ("duckduckgo", "DuckDuckGo"),
    ("google", "Google"),
    ("bing", "Bing"),
    ("brave", "Brave Search"),
    ("ecosia", "Ecosia"),
    ("startpage", "Startpage"),
    ("yandex", "Yandex"),
    ("custom", "Własna wyszukiwarka"),
];
const STARTUP: &[(&str, &str)] = &[("ask", "Zapytaj, czy przywrócić karty"), ("restore", "Przywróć poprzednie karty"), ("newtab", "Otwórz nową kartę")];
const LANGUAGES: &[(&str, &str)] = &[("en", "English (US)"), ("pl", "Polski"), ("es", "Español"), ("ru", "Русский"), ("de", "Deutsch")];
const THEMES: &[(&str, &str)] = &[("system", "@System"), ("light", "@Light"), ("dark", "@Dark")];
const LAYOUTS: &[(&str, &str)] = &[("horizontal", "Karty na górze"), ("vertical", "Karty z boku")];
const ZOOMS: &[(&str, &str)] = &[("80", "80%"), ("90", "90%"), ("100", "100%"), ("110", "110%"), ("125", "125%"), ("150", "150%")];
const SLEEP: &[(&str, &str)] = &[("0", "Nigdy"), ("5", "5 min"), ("10", "10 min"), ("15", "15 min"), ("30", "30 min"), ("60", "60 min")];
const PROVIDERS: &[(&str, &str)] = &[("chatgpt", "ChatGPT"), ("claude", "Claude"), ("gemini", "Gemini")];

fn row(id: &'static str, title: &'static str, desc: &'static str, kind: Kind) -> Row {
    Row { id, title, desc, kind, extra: None }
}
fn switch(key: &'static str, title: &'static str, desc: &'static str) -> Row {
    row(key, title, desc, Kind::Switch(Src::Pref(key)))
}
fn heading(title: &'static str) -> Row {
    row("", title, "", Kind::Heading)
}
fn link(id: &'static str, title: &'static str, desc: &'static str, section: &'static str) -> Row {
    row(id, title, desc, Kind::Link("Otwórz", section))
}

/// Every category of the native Settings, in the web page's order.
pub fn categories() -> Vec<Category> {
    let cat = |id, group, label, rows| Category { id, group, label, rows };
    vec![
        cat("general", "Podstawowe", "Strona startowa", vec![
            row("homePage", "Strona startowa", "Adres otwierany przyciskiem domu. Nowa karta zawsze otwiera stronę Orbit.", Kind::Text(Src::Pref("homePage"), "https://")),
            switch("bookmarkDialog", "Edytor zakładek", "Pokaż nazwę i folder przed zapisaniem nowej zakładki."),
            heading("@Make Orbit feel at home"),
            row("default-browser", "@Set as default", "@Choose your browser for links, or keep it on the Windows taskbar.", Kind::Button("@Set as default", "default-browser", None)),
            switch("showTips", "@Getting-started tips", "@Show helpful tips on new tabs."),
            row("setup-open", "@Run setup again", "", Kind::Button("@Run setup again", "setup-open", None)),
        ]),
        cat("browsing", "Podstawowe", "Wyszukiwanie", vec![
            row("searchEngine", "Domyślna wyszukiwarka", "Wyszukiwanie z paska adresu i nowej karty.", Kind::Choice(Src::Pref("searchEngine"), ENGINES)),
            row("customSearch", "Adres własnej wyszukiwarki", "Wklej adres wyników z %s w miejscu zapytania, np. https://szukaj.example/?q=%s", Kind::Text(Src::Pref("customSearch"), "https://szukaj.example/?q=%s")),
            row("startup", "Po uruchomieniu", "Co Orbit ma zrobić z kartami z poprzedniej sesji.", Kind::Choice(Src::Pref("startup"), STARTUP)),
            switch("askDownload", "Pytaj, gdzie zapisać plik", "Przed każdym pobieraniem pokaż okno wyboru folderu i nazwy pliku."),
            switch("startupAnimation", "Animacja przy uruchomieniu", "Napis Orbit pojawia się na pulpicie podczas startu przeglądarki."),
            switch("searchSuggest", "Podpowiedzi wyszukiwania Google", "Podczas pisania na pasku adresu pokazuj podpowiedzi z Google, tak jak w Chrome. Wpisywany tekst jest wysyłany do Google."),
            row("keywords", "Skróty wyszukiwania", "yt YouTube · wiki Wikipedia · gh GitHub · maps · tr · g Google · b Bing · d DuckDuckGo", Kind::Info),
            switch("linkPreviews", "Podgląd linków", "Przytrzymaj kursor nad linkiem, aby zobaczyć tytuł, obrazek i opis strony."),
            switch("readingTime", "Czas czytania", "Szacowany czas czytania artykułów w pasku adresu i pasek postępu na górze strony."),
            switch("maskedEmails", "Maskowane e-maile", "Przy rejestracji Orbit podpowiada alias Twojego adresu albo adres jednorazowy."),
            Row {
                extra: Some(("Uruchom ponownie", "restart29")),
                ..switch("hardwareAcceleration", "Akceleracja sprzętowa", "Używaj karty graficznej, gdy to możliwe. Wyłącz, jeśli strony migają albo udostępniany film (np. na Discordzie) jest czarny. Zmiana działa po ponownym uruchomieniu.")
            },
            switch("nativeFrame", "Natywna ramka okna", "Karty, pasek adresu, przyciski i menu rysuje Orbit w Rust zamiast strony internetowej. Szybsza reakcja i mniej błędów interfejsu."),
        ]),
        cat("appearance", "Podstawowe", "Wygląd", vec![
            row("theme", "@Browser theme", "@Colors apply to your toolbar, menus and browser pages.", Kind::Segment(Src::Pref("theme"), THEMES)),
            row("websiteTheme", "@Website appearance", "@Some websites adjust their colors to your preferred color scheme.", Kind::Segment(Src::Pref("websiteTheme"), THEMES)),
            link("look", "Własny wygląd", "Kolory, kształt kart, pasek adresu i czcionka. Zmiany widać od razu.", "appearance"),
            Row { extra: Some(("@Preview sound", "sound-preview")), ..switch("soundsEnabled", "@Interface sounds", "@Quiet, local sounds for opening and closing tabs.") },
            switch("animations", "@Animations", "@Soft transitions that respect reduced motion."),
        ]),
        cat("languages-settings", "Podstawowe", "@Languages", vec![row("uiLanguage", "@Browser language", "", Kind::Choice(Src::Pref("uiLanguage"), LANGUAGES))]),
        cat("privacy", "Prywatność", "Prywatność i dane", vec![
            switch("savePasswords", "Proponuj zapisywanie haseł", "Po zalogowaniu Orbit zapyta, czy zapamiętać hasło, i wypełni je przy następnej wizycie. Hasła są szyfrowane w profilu Windows."),
            link("passwords", "Zapisane hasła", "Przeglądaj, kopiuj, edytuj i usuwaj hasła zapisane w Orbit.", "privacy"),
            row("externalClear", "Otwieranie aplikacji", "Strony, którym pozwolono otwierać aplikacje (np. Zoom, Spotify) bez pytania.", Kind::Button("Zapomnij zgody", "x25-external-clear", None)),
            switch("blockAds", "Blokowanie reklam", "Filtry EasyList blokują żądania reklamowe."),
            switch("blockTrackers", "Blokowanie trackerów", "Filtry EasyPrivacy ograniczają śledzenie."),
            switch("rememberHistory", "Zapamiętuj historię", "Zapisuj odwiedzane strony na tym urządzeniu."),
            row("historyClear", "Historia przeglądania", "Usuń listę odwiedzonych stron. Zakładki i pliki zostaną zachowane.", Kind::Button("Wyczyść historię", "history-clear", Some(Ask::History))),
            link("clearData", "Wyczyść dane przeglądania", "Wybierz zakres czasu i rodzaj danych. Skrót: Ctrl+Shift+Delete.", "privacy"),
            row("reset", "Przywróć ustawienia domyślne", "", Kind::Button("Przywróć", "preferences-reset", Some(Ask::Reset))),
        ]),
        cat("autofill20", "Prywatność", "Adresy i autouzupełnianie", vec![link("addresses", "Zapisane adresy", "", "autofill20")]),
        cat("memory20", "Wydajność", "Pamięć i wydajność", vec![
            row("autoMinutes", "Usypiaj karty w tle", "Nieużywane karty zwalniają pamięć. Karty z dźwiękiem i przypięte zostają aktywne.", Kind::Choice(Src::AutoMinutes, SLEEP)),
            row("softLimit", "Limit pamięci", "Po przekroczeniu Orbit zwalnia najdawniej używane karty.", Kind::Switch(Src::SoftLimit)),
            link("control", "Orbit Control", "", "memory20"),
        ]),
        cat("tabs-settings", "Wydajność", "Karty i przeglądanie", vec![
            row("tabsLayout", "Układ przeglądarki", "Wybierz miejsce dla swoich kart.", Kind::Segment(Src::Pref("tabsLayout"), LAYOUTS)),
            switch("sleepingTabs", "Usypiaj nieaktywne karty", "Po 2 minutach w tle. Karty odtwarzające dźwięk pozostają aktywne."),
            row("zoom", "Domyślne powiększenie", "Wygodny rozmiar na otwieranych stronach.", Kind::Choice(Src::Pref("zoom"), ZOOMS)),
            Row { extra: Some(("Wyczyść", "zoom-sites-clear")), ..switch("rememberZoom", "Pamiętaj powiększenie stron", "Każda witryna zachowuje własne powiększenie (Ctrl + kółko myszy).") },
            heading("Multimedia"),
            switch("pictureInPicture", "Obraz w obrazie", "Oglądaj film w osobnym, małym oknie. Przycisk pojawia się po wskazaniu wideo."),
            switch("pipKeepPlaying", "Odtwarzaj po zmianie karty", "Pozostaw okno Obraz w obrazie otwarte podczas przeglądania innych kart."),
            switch("spellcheck", "Sprawdzanie pisowni", "Sprawdzaj tekst podczas pisania na stronach. Korekty i języki są dostępne w menu pod prawym przyciskiem myszy."),
            row("copyCaptures", "Kopiuj zrzuty do schowka", "Każdy nowy zrzut ekranu od razu trafia do schowka — wystarczy Ctrl+V.", Kind::Switch(Src::CopyCaptures)),
        ]),
        cat("time20", "Wydajność", "Czas na stronach", vec![link("time", "Dzisiaj w przeglądarce", "Ustaw dzienne limity dla wybranych stron.", "time20")]),
        cat("downloads-settings", "Dane i system", "Pobieranie", vec![
            row("downloadsInfo", "Pobrane pliki", "Podczas pobierania zobaczysz postęp na dolnym pasku i delikatną poświatę strony.", Kind::Info),
            row("downloadsFolder", "Folder pobierania", "Pliki zapisują się w systemowym folderze Pobrane.", Kind::Button("Otwórz folder", "downloads-folder", None)),
        ]),
        cat("import-settings", "Dane i system", "Import danych", vec![link("import", "Przenieś zakładki i historię", "Z Chrome, Edge, Brave, Opery lub Firefoksa. Możesz też wczytać zakładki z pliku HTML.", "import-settings")]),
        cat("updates-settings", "Dane i system", "Aktualizacje Orbit", vec![link("updates", "Aktualizacje Orbit", "", "updates-settings")]),
        cat("ai-settings", "Dane i system", "Sterowanie SI", vec![
            switch("aiEnabled", "Orbit Known", "Pokaż czat i funkcje SI w przeglądarce. Wyłączenie ukrywa przyciski i zamyka otwarte czaty."),
            row("aiProvider", "Twój dostawca", "Logujesz się bezpośrednio na jego stronie.", Kind::Choice(Src::Pref("aiProvider"), PROVIDERS)),
            switch("aiPageContext", "Dołączanie treści stron", "Pozwól na odczyt widocznego tekstu dopiero po kliknięciu „Dodaj treść strony”. Pola formularzy są pomijane."),
            row("knownOpen", "Otwórz Orbit Known", "", Kind::Button("Otwórz Orbit Known", "known-open", None)),
        ]),
    ]
}

/// Translates schema text: Polish keys, or English keys marked with "@"
/// (the web Settings written in English first).
pub fn t(lang: &str, s: &str) -> String {
    static PL: OnceLock<HashMap<String, String>> = OnceLock::new();
    match s.strip_prefix('@') {
        Some(k) if lang == "pl" || lang.is_empty() => PL.get_or_init(|| load_locale("pl")).get(k).cloned().unwrap_or_else(|| k.to_string()),
        Some(k) => tr(lang, k),
        None => tr(lang, s),
    }
}

/// The values the page shows, cut from the full state.
pub fn compact(state: &Value) -> Value {
    json!({
        "preferences": state["preferences"],
        "memory": state["x20"]["memory"].as_object().map(|m| json!({"softLimit": m.get("softLimit"), "autoMinutes": m.get("autoMinutes")})),
        "copyCaptures": state["x25"]["copyCaptures"],
        "zoomSites": state["x21"]["zoomSites"],
        "dark": state["dark"].as_bool().unwrap_or(false) || state["incognito"].as_bool().unwrap_or(false),
    })
}

/// A row's current value from the compact state.
pub fn value(c: &Value, src: Src) -> Value {
    match src {
        Src::Pref(k) => c["preferences"][k].clone(),
        Src::SoftLimit => json!(c["memory"]["softLimit"].as_bool().unwrap_or(false)),
        Src::AutoMinutes => c["memory"]["autoMinutes"].clone(),
        Src::CopyCaptures => json!(c["copyCaptures"].as_bool() != Some(false)),
    }
}

/// A value as the choice lists spell it ("100", "duckduckgo").
pub fn as_choice(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.as_f64().map(|f| format!("{}", f as i64)).unwrap_or_default(),
        _ => String::new(),
    }
}

fn obj(k: &str, v: Value) -> Value {
    let mut m = serde_json::Map::new();
    m.insert(k.to_string(), v);
    Value::Object(m)
}

/// The action that sets a row to a new value.
pub fn change(src: Src, v: &str) -> (&'static str, Value) {
    let number = || v.parse::<i64>().map(Value::from).unwrap_or(Value::Null);
    let flag = || json!(v == "true");
    match src {
        Src::Pref("zoom") => ("preferences", json!({"zoom": number()})),
        Src::Pref(k) if matches!(k, "searchEngine" | "startup" | "uiLanguage" | "theme" | "websiteTheme" | "tabsLayout" | "aiProvider" | "homePage" | "customSearch") => {
            ("preferences", obj(k, json!(v)))
        }
        Src::Pref(k) => ("preferences", obj(k, flag())),
        Src::SoftLimit => ("memory-settings", json!({"softLimit": flag()})),
        Src::AutoMinutes => ("memory-settings", json!({"autoMinutes": number()})),
        Src::CopyCaptures => ("x25-preferences", json!({"copyCaptures": flag()})),
    }
}

/// The home page as the web form saves it, or None when it is not allowed.
pub fn home_url(input: &str) -> Option<String> {
    let mut url = input.trim().to_string();
    let has_scheme = url.find("://").is_some_and(|i| {
        let s = &url[..i];
        !s.is_empty() && s.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && s.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
    });
    if !has_scheme {
        url = format!("https://{url}");
    }
    let parsed = url::Url::parse(&url).ok()?;
    match parsed.scheme() {
        "http" | "https" => parsed.host_str().filter(|h| !h.is_empty()).map(|_| url),
        "orbit" => {
            let page = parsed.host_str().unwrap_or("");
            crate::model::PAGES.iter().any(|(p, _)| *p == page).then_some(url)
        }
        _ => None,
    }
}

/// A custom search address: https://…, no spaces, exactly one %s.
pub fn search_template(input: &str) -> Option<String> {
    let v = input.trim();
    (v.starts_with("https://") && v.len() > 8 && !v.chars().any(char::is_whitespace) && v.matches("%s").count() == 1).then(|| v.to_string())
}

/* ------------------------------------------------------------------ window */

const CLASS: PCWSTR = w!("OrbitSettings30");
const NAV_W: f32 = 252.0;
const NAV_TOP: f32 = 78.0;
const HEAD: f32 = 84.0;
const COL_MAX: f32 = 760.0;
const FIELD_GAP: f32 = 46.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Close,
    Nav(usize),
    /// The control of a laid-out row (index into `geo`).
    Control(usize),
    Segment(usize, usize),
    Extra(usize),
    Field(usize),
    Save(usize),
    /// An entry of the open choice list.
    Entry(usize),
    Accept,
    Cancel,
}

/// A laid-out row: its index in the category, top (unscrolled) and height.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Geo {
    row: usize,
    top: f32,
    h: f32,
    desc_h: f32,
}

enum NavItem {
    Group(&'static str),
    Cat(usize),
}

struct Page {
    hwnd: HWND,
    edit: HWND,
    owner: HWND,
    proxy: EventLoopProxy<Event>,
    lang: String,
    cats: Vec<Category>,
    current: usize,
    values: Value,
    geo: Vec<Geo>,
    content_h: f32,
    scroll: f32,
    nav_scroll: f32,
    hover: Option<Hit>,
    tracking: bool,
    /// The open choice list (index into `geo`).
    menu: Option<usize>,
    /// The confirmation being asked: (row index into `geo`, kind).
    confirm: Option<(usize, Ask)>,
    /// The text row being edited (index into `geo`).
    editing: Option<usize>,
    /// A bad entry: (row id, message).
    error: Option<(&'static str, String)>,
    /// "Own search engine" was chosen and its address is still missing.
    custom_pending: bool,
    scale: f32,
    dark: bool,
    accent: (u8, u8, u8),
    factory: ID2D1Factory,
    dw: Option<IDWriteFactory>,
    rt: Option<ID2D1HwndRenderTarget>,
    stroke: Option<ID2D1StrokeStyle>,
    fonts: HashMap<&'static str, Option<IDWriteTextFormat>>,
    icons: HashMap<&'static str, Option<ID2D1PathGeometry>>,
    edit_font: HFONT,
    edit_brush: HBRUSH,
}

thread_local! {
    static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) };
}

fn fonts(dw: &Option<IDWriteFactory>) -> HashMap<&'static str, Option<IDWriteTextFormat>> {
    let f = |size, weight, align| dw.as_ref().and_then(|d| text_format(d, size, weight, align));
    let wrap = |size| {
        f(size, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING).inspect(|f| unsafe {
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
        })
    };
    HashMap::from([
        ("title", f(24.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("brand", f(20.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("group", f(11.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("nav", f(13.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("nav-on", f(13.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("heading", f(15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("row", f(14.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("desc", wrap(12.5)),
        ("value", f(13.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("button", f(13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER)),
        ("segment", f(13.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER)),
        ("confirm", f(16.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("error", f(12.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)),
    ])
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
    /// The content column: (x, width).
    fn column(&self) -> (f32, f32) {
        let (w, _) = self.size();
        let free = w - NAV_W;
        let cw = (free - 64.0).clamp(240.0, COL_MAX);
        (NAV_W + ((free - cw) / 2.0).max(24.0).min(48.0), cw)
    }
    /// Text size (width, height) in a font, wrapped at `max` when it wraps.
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
    fn button_w(&self, label: &str) -> f32 {
        self.measure(&self.tx(label), "button", 10_000.0).0 + 32.0
    }
    fn segment_ws(&self, options: &[(&str, &str)]) -> Vec<f32> {
        options.iter().map(|(_, l)| self.measure(&self.tx(l), "segment", 10_000.0).0 + 28.0).collect()
    }
    fn extra_label(&self, r: &Row) -> Option<String> {
        let (label, action) = r.extra?;
        if action == "zoom-sites-clear" {
            let n = self.values["zoomSites"].as_u64().unwrap_or(0);
            return (n > 0).then(|| format!("{} ({n})", self.tx(label)));
        }
        Some(self.tx(label))
    }
    /// Width of a row's controls at its right.
    fn control_w(&self, r: &Row) -> f32 {
        let main = match &r.kind {
            Kind::Switch(_) => 44.0,
            Kind::Choice(..) => 220.0,
            Kind::Segment(_, o) => self.segment_ws(o).iter().sum::<f32>() + 8.0,
            Kind::Button(l, ..) => self.button_w(l),
            Kind::Link(l, _) => self.button_w(l) + 14.0,
            _ => 0.0,
        };
        main + self.extra_label(r).map(|l| self.measure(&l, "button", 10_000.0).0 + 32.0 + 10.0).unwrap_or(0.0)
    }
    fn visible(&self, r: &Row) -> bool {
        match r.id {
            "customSearch" => self.custom_pending || self.values["preferences"]["searchEngine"] == "custom",
            _ => true,
        }
    }
    fn rows(&self) -> &[Row] {
        &self.cats[self.current].rows
    }

    fn relayout(&mut self) {
        let (_, cw) = self.column();
        let mut geo = Vec::new();
        let mut y = HEAD + 4.0;
        for (i, r) in self.rows().iter().enumerate() {
            if !self.visible(r) {
                continue;
            }
            if r.kind == Kind::Heading {
                y += if geo.is_empty() { 0.0 } else { 18.0 };
                geo.push(Geo { row: i, top: y, h: 34.0, desc_h: 0.0 });
                y += 34.0;
                continue;
            }
            let text = matches!(r.kind, Kind::Text(..));
            let tw = if text { cw - 32.0 } else { cw - 32.0 - self.control_w(r) - 20.0 };
            let desc_h = if r.desc.is_empty() { 0.0 } else { self.measure(&self.tx(r.desc), "desc", tw).1 };
            let mut h = 16.0 + 20.0 + if desc_h > 0.0 { 4.0 + desc_h } else { 0.0 } + 16.0;
            h = h.max(62.0);
            if text {
                h += FIELD_GAP;
                if self.error.as_ref().is_some_and(|(id, _)| *id == r.id) {
                    h += 20.0;
                }
            }
            geo.push(Geo { row: i, top: y, h, desc_h });
            y += h;
        }
        self.content_h = y + 48.0;
        self.geo = geo;
        self.scroll = self.scroll.clamp(0.0, self.max_scroll());
        self.nav_scroll = self.nav_scroll.clamp(0.0, self.max_nav_scroll());
        self.place_edit();
    }
    fn max_scroll(&self) -> f32 {
        let (_, h) = self.size();
        (self.content_h - h).max(0.0)
    }

    fn nav(&self) -> Vec<(NavItem, f32, f32)> {
        let mut out = Vec::new();
        let mut y = NAV_TOP;
        let mut group = "";
        for (i, c) in self.cats.iter().enumerate() {
            if c.group != group {
                group = c.group;
                if i > 0 {
                    y += 10.0;
                }
                out.push((NavItem::Group(c.group), y, 26.0));
                y += 26.0;
            }
            out.push((NavItem::Cat(i), y, 36.0));
            y += 36.0;
        }
        out
    }
    fn max_nav_scroll(&self) -> f32 {
        let (_, h) = self.size();
        let bottom = self.nav().last().map(|(_, y, ih)| y + ih + 16.0).unwrap_or(0.0);
        (bottom - h).max(0.0)
    }

    /// The row's main control, scrolled: (x, y, w, h).
    fn control(&self, gi: usize) -> Option<(f32, f32, f32, f32)> {
        let g = self.geo.get(gi)?;
        let r = &self.rows()[g.row];
        let (cx, cw) = self.column();
        let top = g.top - self.scroll;
        let right = cx + cw - 16.0;
        let mid = top + (16.0 + 20.0 + if g.desc_h > 0.0 { 4.0 + g.desc_h } else { 0.0 } + 16.0).max(62.0) / 2.0;
        match &r.kind {
            Kind::Switch(_) => Some((right - 40.0, mid - 11.0, 40.0, 22.0)),
            Kind::Choice(..) => Some((right - 220.0, mid - 17.0, 220.0, 34.0)),
            Kind::Segment(_, o) => {
                let w = self.segment_ws(o).iter().sum::<f32>() + 8.0;
                Some((right - w, mid - 18.0, w, 36.0))
            }
            Kind::Button(l, ..) => {
                let w = self.button_w(l);
                Some((right - w, mid - 17.0, w, 34.0))
            }
            Kind::Link(l, _) => {
                let w = self.button_w(l) + 14.0;
                Some((right - w, mid - 17.0, w, 34.0))
            }
            _ => None,
        }
    }
    fn segments(&self, gi: usize) -> Vec<(f32, f32)> {
        let Some((x, ..)) = self.control(gi) else { return Vec::new() };
        let Kind::Segment(_, o) = &self.rows()[self.geo[gi].row].kind else { return Vec::new() };
        let mut left = x + 4.0;
        self.segment_ws(o)
            .into_iter()
            .map(|w| {
                let s = (left, w);
                left += w;
                s
            })
            .collect()
    }
    fn extra(&self, gi: usize) -> Option<(f32, f32, f32, f32)> {
        let label = self.extra_label(&self.rows()[self.geo.get(gi)?.row])?;
        let (x, y, _, h) = self.control(gi)?;
        let w = self.measure(&label, "button", 10_000.0).0 + 32.0;
        Some((x - 10.0 - w, y + (h - 34.0) / 2.0, w, 34.0))
    }
    /// The text field and its Save button: (x, y, w) — both 36 high.
    fn field(&self, gi: usize) -> Option<((f32, f32, f32), (f32, f32, f32))> {
        let g = self.geo.get(gi)?;
        if !matches!(self.rows()[g.row].kind, Kind::Text(..)) {
            return None;
        }
        let (cx, cw) = self.column();
        let y = g.top - self.scroll + 16.0 + 20.0 + if g.desc_h > 0.0 { 4.0 + g.desc_h } else { 0.0 } + 10.0;
        let save = self.button_w("Zapisz").max(96.0);
        Some(((cx + 16.0, y, cw - 32.0 - save - 10.0), (cx + cw - 16.0 - save, y, save)))
    }
    /// The open choice list: (x, y, w, item height, entries).
    fn menu_box(&self) -> Option<(f32, f32, f32, f32, usize)> {
        let gi = self.menu?;
        let (x, y, w, h) = self.control(gi)?;
        let Kind::Choice(_, o) = &self.rows()[self.geo[gi].row].kind else { return None };
        let ih = 34.0;
        let total = o.len() as f32 * ih + 8.0;
        let (_, wh) = self.size();
        let top = if y + h + 4.0 + total > wh - 8.0 && y - 4.0 - total > HEAD { y - 4.0 - total } else { y + h + 4.0 };
        Some((x, top, w, ih, o.len()))
    }
    /// The confirmation card: (x, y, w, h).
    fn confirm_box(&self) -> (f32, f32, f32, f32) {
        let (w, h) = self.size();
        let cw = (w - 48.0).min(440.0);
        (((w - cw) / 2.0).max(0.0), (h / 2.0 - 100.0).max(20.0), cw, 190.0)
    }
    fn confirm_buttons(&self) -> [(Hit, f32, f32, f32); 2] {
        let (x, y, w, h) = self.confirm_box();
        let accept = match self.confirm.map(|c| c.1) {
            Some(Ask::History) => "Wyczyść historię",
            _ => "Przywróć",
        };
        let aw = self.button_w(accept);
        let cw = self.button_w("Anuluj");
        [(Hit::Accept, x + w - 20.0 - aw, y + h - 56.0, aw), (Hit::Cancel, x + w - 20.0 - aw - 10.0 - cw, y + h - 56.0, cw)]
    }

    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        let inside = |(bx, by, bw, bh): (f32, f32, f32, f32)| (bx..bx + bw).contains(&x) && (by..by + bh).contains(&y);
        if self.confirm.is_some() {
            return self.confirm_buttons().into_iter().find(|(_, bx, by, bw)| inside((*bx, *by, *bw, 36.0))).map(|(h, ..)| h);
        }
        if let Some((mx, my, mw, ih, n)) = self.menu_box() {
            return (0..n).find(|i| inside((mx, my + 4.0 + *i as f32 * ih, mw, ih))).map(Hit::Entry);
        }
        let (w, _) = self.size();
        if inside((w - 52.0, 12.0, 36.0, 36.0)) {
            return Some(Hit::Close);
        }
        if x < NAV_W {
            return self.nav().into_iter().find_map(|(item, top, ih)| match item {
                NavItem::Cat(i) if inside((12.0, top - self.nav_scroll, NAV_W - 24.0, ih)) => Some(Hit::Nav(i)),
                _ => None,
            });
        }
        if y < HEAD {
            return None;
        }
        for gi in 0..self.geo.len() {
            if let Some((fx, fy, fw)) = self.field(gi).map(|f| f.0)
                && inside((fx, fy, fw, 36.0))
            {
                return Some(Hit::Field(gi));
            }
            if let Some((sx, sy, sw)) = self.field(gi).map(|f| f.1)
                && inside((sx, sy, sw, 36.0))
            {
                return Some(Hit::Save(gi));
            }
            if let Some(e) = self.extra(gi)
                && inside(e)
            {
                return Some(Hit::Extra(gi));
            }
            if let Some((cx, cy, cw, ch)) = self.control(gi) {
                let slack = if ch < 30.0 { 8.0 } else { 0.0 };
                if inside((cx - slack, cy - slack, cw + 2.0 * slack, ch + 2.0 * slack)) {
                    if matches!(self.rows()[self.geo[gi].row].kind, Kind::Segment(..)) {
                        return self.segments(gi).into_iter().position(|(sx, sw)| (sx..sx + sw).contains(&x)).map(|s| Hit::Segment(gi, s));
                    }
                    return Some(Hit::Control(gi));
                }
            }
        }
        None
    }

    fn icon(&mut self, name: &'static str) -> Option<ID2D1PathGeometry> {
        if !self.icons.contains_key(name) {
            let src = match name {
                "chevron-down" => "M7 10l5 5 5-5",
                "chevron-right" => "M10 7l5 5-5 5",
                "check" => "M5 12.5l4.5 4.5L19 7.5",
                _ => crate::frame30::icon_source(name),
            };
            let geo = build_path(&self.factory, src);
            self.icons.insert(name, geo);
        }
        self.icons.get(name).cloned().flatten()
    }

    fn place_edit(&self) {
        let s = self.scale;
        let (_, h) = self.size();
        let spot = self.editing.and_then(|gi| self.field(gi)).map(|f| f.0).filter(|(_, y, _)| *y >= HEAD && y + 36.0 <= h);
        unsafe {
            match spot {
                Some((x, y, w)) if self.confirm.is_none() && self.menu.is_none() => {
                    let _ = MoveWindow(self.edit, ((x + 12.0) * s) as i32, ((y + 8.0) * s) as i32, ((w - 24.0) * s) as i32, (20.0 * s) as i32, true);
                    let _ = ShowWindow(self.edit, SW_SHOW);
                }
                _ => {
                    let _ = ShowWindow(self.edit, SW_HIDE);
                }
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
            }
            let Some(rt) = self.rt.clone() else { return };
            let _ = rt.Resize(&px);
            rt.SetDpi(96.0 * self.scale, 96.0 * self.scale);
            let [card, page, hover, sel, text, muted, line] = colors(self.dark);
            let accent = rgb(self.accent.0, self.accent.1, self.accent.2);
            let danger = if self.dark { rgb(0xff, 0x7b, 0x72) } else { rgb(0xd1, 0x24, 0x2f) };
            let mut shade = rgb(0, 0, 0);
            shade.a = if self.dark { 0.45 } else { 0.25 };
            rt.BeginDraw();
            rt.Clear(Some(&page));
            let brush = |c| rt.CreateSolidColorBrush(&c, None).ok();
            let (Some(card_b), Some(page_b), Some(hover_b), Some(sel_b), Some(text_b), Some(muted_b), Some(line_b), Some(accent_b), Some(danger_b), Some(shade_b), Some(white_b)) = (
                brush(card),
                brush(page),
                brush(hover),
                brush(sel),
                brush(text),
                brush(muted),
                brush(line),
                brush(accent),
                brush(danger),
                brush(shade),
                brush(rgb(0xff, 0xff, 0xff)),
            ) else {
                let _ = rt.EndDraw(None, None);
                return;
            };
            let draw = |s: &str, f: Option<IDWriteTextFormat>, r: D2D_RECT_F, b: &ID2D1SolidColorBrush| {
                if let Some(f) = f {
                    rt.DrawText(&wide(s), &f, &r, b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
            };
            let rounded = |x, y, w, h, r| D2D1_ROUNDED_RECT { rect: rect(x, y, w, h), radiusX: r, radiusY: r };
            let stroke = self.stroke.clone();
            let glyph = |s: &mut Self, name: &'static str, x: f32, y: f32, size: f32, b: &ID2D1SolidColorBrush| {
                if let Some(geo) = s.icon(name) {
                    rt.SetTransform(&(Matrix3x2::scale(size / 24.0, size / 24.0) * Matrix3x2::translation(x, y)));
                    rt.DrawGeometry(&geo, b, 1.8, stroke.as_ref());
                    rt.SetTransform(&Matrix3x2::identity());
                }
            };
            let (w, h) = self.size();
            let (cx, cw) = self.column();
            let is_hover = |s: &Self, hit: Hit| s.hover == Some(hit);

            // rows
            let geo = self.geo.clone();
            let mut card_top: Option<f32> = None;
            for (gi, g) in geo.iter().enumerate() {
                let r = self.rows()[g.row].clone();
                let top = g.top - self.scroll;
                let last_in_card = geo.get(gi + 1).is_none_or(|n| self.rows()[n.row].kind == Kind::Heading);
                if r.kind == Kind::Heading {
                    if top + g.h > HEAD - 10.0 && top < h {
                        draw(&self.tx(r.title), self.font("heading"), rect(cx + 4.0, top + 6.0, cw - 8.0, 26.0), &text_b);
                    }
                    continue;
                }
                let start = *card_top.get_or_insert(top);
                if last_in_card {
                    // the card behind this run of rows, then the rows over it
                    let end = top + g.h;
                    card_top = None;
                    if end > HEAD - 12.0 && start < h {
                        rt.FillRoundedRectangle(&rounded(cx, start, cw, end - start, 12.0), &card_b);
                        rt.DrawRoundedRectangle(&rounded(cx, start, cw, end - start, 12.0), &line_b, 1.0, None);
                    }
                    let first = geo[..=gi].iter().rposition(|x| self.rows()[x.row].kind == Kind::Heading).map(|p| p + 1).unwrap_or(0);
                    for (k, g2) in geo.iter().enumerate().take(gi + 1).skip(first) {
                        self.paint_row(&rt, k, *g2, k > first, &draw, &glyph, [&card_b, &page_b, &hover_b, &sel_b, &text_b, &muted_b, &line_b, &accent_b, &danger_b, &white_b], &is_hover);
                    }
                }
            }

            // header of the content
            rt.FillRectangle(&rect(NAV_W, 0.0, w - NAV_W, HEAD - 6.0), &page_b);
            let title = self.tx(self.cats[self.current].label);
            draw(&title, self.font("title"), rect(cx, 24.0, cw - 60.0, 40.0), &text_b);
            if is_hover(self, Hit::Close) {
                rt.FillRoundedRectangle(&rounded(w - 52.0, 12.0, 36.0, 36.0, 9.0), &hover_b);
            }
            glyph(self, "close", w - 42.0, 22.0, 16.0, &muted_b);

            // navigation
            rt.FillRectangle(&rect(0.0, 0.0, NAV_W, h), &card_b);
            rt.FillRectangle(&rect(NAV_W - 1.0, 0.0, 1.0, h), &line_b);
            for (item, top, ih) in self.nav() {
                let top = top - self.nav_scroll;
                if top + ih < NAV_TOP - 10.0 || top > h {
                    continue;
                }
                match item {
                    NavItem::Group(label) => draw(&self.tx(label).to_uppercase(), self.font("group"), rect(26.0, top + 6.0, NAV_W - 40.0, 20.0), &muted_b),
                    NavItem::Cat(i) => {
                        let on = i == self.current;
                        if on || is_hover(self, Hit::Nav(i)) {
                            rt.FillRoundedRectangle(&rounded(12.0, top + 2.0, NAV_W - 24.0, ih - 4.0, 9.0), if on { &sel_b } else { &hover_b });
                        }
                        if on {
                            rt.FillRoundedRectangle(&rounded(12.0, top + 10.0, 3.0, ih - 20.0, 1.5), &accent_b);
                        }
                        let label = self.tx(self.cats[i].label);
                        draw(&label, self.font(if on { "nav-on" } else { "nav" }), rect(26.0, top, NAV_W - 48.0, ih), &text_b);
                    }
                }
            }
            rt.FillRectangle(&rect(0.0, 0.0, NAV_W - 1.0, NAV_TOP - 8.0), &card_b);
            draw(&self.tx("Ustawienia"), self.font("brand"), rect(26.0, 24.0, NAV_W - 40.0, 32.0), &text_b);

            // the open choice list
            if let (Some(gi), Some((mx, my, mw, ih, n))) = (self.menu, self.menu_box()) {
                let r = self.rows()[self.geo[gi].row].clone();
                if let Kind::Choice(src, options) = r.kind {
                    let now = as_choice(&value(&self.values, src));
                    let total = n as f32 * ih + 8.0;
                    let mut soft = rgb(0, 0, 0);
                    soft.a = if self.dark { 0.35 } else { 0.10 };
                    if let Ok(s) = rt.CreateSolidColorBrush(&soft, None) {
                        rt.FillRoundedRectangle(&rounded(mx, my + 3.0, mw, total, 10.0), &s);
                    }
                    rt.FillRoundedRectangle(&rounded(mx, my, mw, total, 10.0), &card_b);
                    rt.DrawRoundedRectangle(&rounded(mx, my, mw, total, 10.0), &line_b, 1.0, None);
                    for (i, (v, label)) in options.iter().enumerate() {
                        let y = my + 4.0 + i as f32 * ih;
                        if is_hover(self, Hit::Entry(i)) {
                            rt.FillRoundedRectangle(&rounded(mx + 4.0, y, mw - 8.0, ih, 7.0), &hover_b);
                        }
                        if *v == now {
                            glyph(self, "check", mx + 12.0, y + 9.0, 16.0, &accent_b);
                        }
                        draw(&self.tx(label), self.font("value"), rect(mx + 36.0, y, mw - 46.0, ih), &text_b);
                    }
                }
            }

            // confirmation
            if let Some((_, ask)) = self.confirm {
                rt.FillRectangle(&rect(0.0, 0.0, w, h), &shade_b);
                let (x, y, bw, bh) = self.confirm_box();
                rt.FillRoundedRectangle(&rounded(x, y, bw, bh, 14.0), &card_b);
                let (title, desc) = match ask {
                    Ask::History => ("Wyczyścić historię?", "Usuniemy listę odwiedzonych stron z tego urządzenia. Zakładki, ciasteczka i pobrane pliki pozostaną zachowane."),
                    Ask::Reset => ("Wrócić do ustawień domyślnych?", "Przywrócimy jasny motyw, niebieski akcent i domyślne opcje przeglądania. Twoje zakładki, historia i pliki pozostaną zachowane."),
                };
                draw(&self.tx(title), self.font("confirm"), rect(x + 20.0, y + 18.0, bw - 40.0, 26.0), &text_b);
                draw(&self.tx(desc), self.font("desc"), rect(x + 20.0, y + 52.0, bw - 40.0, 70.0), &muted_b);
                for (hit, bx, by, bwid) in self.confirm_buttons() {
                    let accept = hit == Hit::Accept;
                    let fill = if accept { if ask == Ask::History { &danger_b } else { &accent_b } } else if is_hover(self, hit) { &sel_b } else { &card_b };
                    rt.FillRoundedRectangle(&rounded(bx, by, bwid, 36.0, 10.0), fill);
                    if !accept {
                        rt.DrawRoundedRectangle(&rounded(bx, by, bwid, 36.0, 10.0), &line_b, 1.0, None);
                    }
                    let label = if accept { if ask == Ask::History { "Wyczyść historię" } else { "Przywróć" } } else { "Anuluj" };
                    draw(&self.tx(label), self.font("button"), rect(bx, by, bwid, 36.0), if accept { &white_b } else { &text_b });
                }
            }

            if rt.EndDraw(None, None).is_err() {
                // the surface was lost (a resize, a device change): draw again on a new one
                self.rt = None;
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_row(
        &mut self,
        rt: &ID2D1HwndRenderTarget,
        gi: usize,
        g: Geo,
        divider: bool,
        draw: &dyn Fn(&str, Option<IDWriteTextFormat>, D2D_RECT_F, &ID2D1SolidColorBrush),
        glyph: &dyn Fn(&mut Self, &'static str, f32, f32, f32, &ID2D1SolidColorBrush),
        b: [&ID2D1SolidColorBrush; 10],
        is_hover: &dyn Fn(&Self, Hit) -> bool,
    ) {
        let [card_b, page_b, hover_b, sel_b, text_b, muted_b, line_b, accent_b, danger_b, white_b] = b;
        let (_, h) = self.size();
        let (cx, cw) = self.column();
        let top = g.top - self.scroll;
        if top > h || top + g.h < HEAD - 12.0 {
            return;
        }
        let r = self.rows()[g.row].clone();
        let rounded = |x, y, w, h, r| D2D1_ROUNDED_RECT { rect: rect(x, y, w, h), radiusX: r, radiusY: r };
        unsafe {
            if divider {
                rt.FillRectangle(&rect(cx + 16.0, top, cw - 32.0, 1.0), line_b);
            }
            let text = matches!(r.kind, Kind::Text(..));
            let tw = if text { cw - 32.0 } else { cw - 32.0 - self.control_w(&r) - 20.0 };
            let head_h = (16.0 + 20.0 + if g.desc_h > 0.0 { 4.0 + g.desc_h } else { 0.0 } + 16.0).max(62.0);
            let block = 20.0 + if g.desc_h > 0.0 { 4.0 + g.desc_h } else { 0.0 };
            let ty = if text { top + 16.0 } else { top + (head_h - block) / 2.0 };
            draw(&self.tx(r.title), self.font("row"), rect(cx + 16.0, ty, tw, 20.0), text_b);
            if g.desc_h > 0.0 {
                draw(&self.tx(r.desc), self.font("desc"), rect(cx + 16.0, ty + 24.0, tw, g.desc_h + 2.0), muted_b);
            }
            // a button-like box
            let button = |x: f32, y: f32, w: f32, label: &str, hot: bool| {
                rt.FillRoundedRectangle(&rounded(x, y, w, 34.0, 10.0), if hot { sel_b } else { card_b });
                rt.DrawRoundedRectangle(&rounded(x, y, w, 34.0, 10.0), line_b, 1.0, None);
                draw(label, self.font("button"), rect(x, y, w, 34.0), text_b);
            };
            if let (Some(label), Some((ex, ey, ew, _))) = (self.extra_label(&r), self.extra(gi)) {
                button(ex, ey, ew, &label, is_hover(self, Hit::Extra(gi)));
            }
            let ctl = self.control(gi);
            match r.kind.clone() {
                Kind::Switch(src) => {
                    let Some((x, y, w, hh)) = ctl else { return };
                    let on = value(&self.values, src).as_bool().unwrap_or(false);
                    rt.FillRoundedRectangle(&rounded(x, y, w, hh, hh / 2.0), if on { accent_b } else { line_b });
                    if is_hover(self, Hit::Control(gi)) && !on {
                        rt.DrawRoundedRectangle(&rounded(x, y, w, hh, hh / 2.0), muted_b, 1.0, None);
                    }
                    let knob = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: if on { x + w - 11.0 } else { x + 11.0 }, Y: y + hh / 2.0 }, radiusX: 8.0, radiusY: 8.0 };
                    rt.FillEllipse(&knob, white_b);
                }
                Kind::Choice(src, options) => {
                    let Some((x, y, w, hh)) = ctl else { return };
                    let now = as_choice(&value(&self.values, src));
                    let label = options.iter().find(|(v, _)| *v == now).map(|(_, l)| self.tx(l)).unwrap_or(now);
                    let hot = is_hover(self, Hit::Control(gi)) || self.menu == Some(gi);
                    rt.FillRoundedRectangle(&rounded(x, y, w, hh, 10.0), if hot { sel_b } else { card_b });
                    rt.DrawRoundedRectangle(&rounded(x, y, w, hh, 10.0), if self.menu == Some(gi) { accent_b } else { line_b }, 1.0, None);
                    draw(&label, self.font("value"), rect(x + 12.0, y, w - 40.0, hh), text_b);
                    glyph(self, "chevron-down", x + w - 28.0, y + (hh - 16.0) / 2.0, 16.0, muted_b);
                }
                Kind::Segment(src, options) => {
                    let Some((x, y, w, hh)) = ctl else { return };
                    let now = as_choice(&value(&self.values, src));
                    rt.FillRoundedRectangle(&rounded(x, y, w, hh, 10.0), page_b);
                    for (i, (sx, sw)) in self.segments(gi).into_iter().enumerate() {
                        let on = options[i].0 == now;
                        if on {
                            rt.FillRoundedRectangle(&rounded(sx, y + 4.0, sw, hh - 8.0, 7.0), card_b);
                            rt.DrawRoundedRectangle(&rounded(sx, y + 4.0, sw, hh - 8.0, 7.0), line_b, 1.0, None);
                        } else if is_hover(self, Hit::Segment(gi, i)) {
                            rt.FillRoundedRectangle(&rounded(sx, y + 4.0, sw, hh - 8.0, 7.0), hover_b);
                        }
                        draw(&self.tx(options[i].1), self.font(if on { "button" } else { "segment" }), rect(sx, y + 4.0, sw, hh - 8.0), if on { text_b } else { muted_b });
                    }
                }
                Kind::Button(label, _, ask) => {
                    let Some((x, y, w, _)) = ctl else { return };
                    let hot = is_hover(self, Hit::Control(gi));
                    rt.FillRoundedRectangle(&rounded(x, y, w, 34.0, 10.0), if hot { sel_b } else { card_b });
                    rt.DrawRoundedRectangle(&rounded(x, y, w, 34.0, 10.0), line_b, 1.0, None);
                    draw(&self.tx(label), self.font("button"), rect(x, y, w, 34.0), if ask == Some(Ask::History) { danger_b } else { text_b });
                }
                Kind::Link(label, _) => {
                    let Some((x, y, w, _)) = ctl else { return };
                    let hot = is_hover(self, Hit::Control(gi));
                    rt.FillRoundedRectangle(&rounded(x, y, w, 34.0, 10.0), if hot { sel_b } else { card_b });
                    rt.DrawRoundedRectangle(&rounded(x, y, w, 34.0, 10.0), line_b, 1.0, None);
                    draw(&self.tx(label), self.font("button"), rect(x, y, w - 14.0, 34.0), text_b);
                    glyph(self, "chevron-right", x + w - 30.0, y + 9.0, 16.0, muted_b);
                }
                Kind::Text(src, placeholder) => {
                    let Some(((fx, fy, fw), (sx, sy, sw))) = self.field(gi) else { return };
                    let editing = self.editing == Some(gi);
                    rt.FillRoundedRectangle(&rounded(fx, fy, fw, 36.0, 10.0), page_b);
                    rt.DrawRoundedRectangle(&rounded(fx, fy, fw, 36.0, 10.0), if editing { accent_b } else if is_hover(self, Hit::Field(gi)) { muted_b } else { line_b }, if editing { 1.5 } else { 1.0 }, None);
                    if !editing {
                        let v = value(&self.values, src).as_str().unwrap_or("").to_string();
                        let (shown, b) = if v.is_empty() { (placeholder.to_string(), muted_b) } else { (v, text_b) };
                        draw(&shown, self.font("value"), rect(fx + 12.0, fy, fw - 24.0, 36.0), b);
                    }
                    let hot = is_hover(self, Hit::Save(gi));
                    rt.FillRoundedRectangle(&rounded(sx, sy, sw, 36.0, 10.0), accent_b);
                    if hot {
                        let mut lift = rgb(0xff, 0xff, 0xff);
                        lift.a = 0.15;
                        if let Ok(l) = rt.CreateSolidColorBrush(&lift, None) {
                            rt.FillRoundedRectangle(&rounded(sx, sy, sw, 36.0, 10.0), &l);
                        }
                    }
                    draw(&self.tx("Zapisz"), self.font("button"), rect(sx, sy, sw, 36.0), white_b);
                    if let Some((_, msg)) = self.error.as_ref().filter(|(id, _)| *id == r.id) {
                        draw(&self.tx(msg), self.font("error"), rect(fx, fy + 40.0, cw - 32.0, 18.0), danger_b);
                    }
                }
                Kind::Heading | Kind::Info => {}
            }
        }
    }
}

pub struct Open {
    pub owner: HWND,
    pub proxy: EventLoopProxy<Event>,
    pub state: Value,
    pub section: Option<String>,
    /// Screen rectangle (device pixels) of the page area.
    pub bounds: (i32, i32, i32, i32),
    pub scale: f32,
    pub accent: (u8, u8, u8),
}

pub fn is_open() -> bool {
    PAGE.with(|s| s.try_borrow().map(|s| s.is_some()).unwrap_or(true))
}

static CUE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

pub fn open(o: Open) {
    if is_open() {
        place(o.bounds, o.scale);
        sync(&o.state, o.accent);
        if let Some(s) = o.section {
            select(&s);
        }
        return;
    }
    let scale = o.scale.max(0.5);
    let (x, y, w, h) = o.bounds;
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: module.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&class);
        let Ok(factory) = D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) else { return };
        // owned, and only activated while a text field is being typed in
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW, CLASS, w!("Orbit settings"), WS_POPUP | WS_CLIPCHILDREN, x, y, w.max(1), h.max(1), Some(o.owner), None, Some(module.into()), None) else {
            return;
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
        let _ = SetWindowSubclass(edit, Some(edit_proc), 33, 0);
        SendMessageW(edit, 0x00C5 /* EM_LIMITTEXT */, Some(WPARAM(2048)), None);
        let px = (14.0 * scale).round() as i32;
        let font = CreateFontW(-px, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, (DEFAULT_PITCH.0 | FF_SWISS.0) as u32, w!("Segoe UI"));
        SendMessageW(edit, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        let values = compact(&o.state);
        let dark = values["dark"].as_bool().unwrap_or(false);
        let lang = o.state["preferences"]["uiLanguage"].as_str().unwrap_or("en").to_string();
        let dw = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED).ok();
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
        let cats = categories();
        let current = o.section.as_deref().and_then(|s| cats.iter().position(|c| c.id == s)).unwrap_or(0);
        let mut page = Page {
            hwnd,
            edit,
            owner: o.owner,
            proxy: o.proxy,
            lang,
            cats,
            current,
            values,
            geo: Vec::new(),
            content_h: 0.0,
            scroll: 0.0,
            nav_scroll: 0.0,
            hover: None,
            tracking: false,
            menu: None,
            confirm: None,
            editing: None,
            error: None,
            custom_pending: false,
            scale,
            dark,
            accent: o.accent,
            factory,
            fonts: fonts(&dw),
            dw,
            rt: None,
            stroke,
            icons: HashMap::new(),
            edit_font: font,
            edit_brush: CreateSolidBrush(colorref(colors(dark)[1])),
        };
        page.relayout();
        PAGE.with(|c| *c.borrow_mut() = Some(page));
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        write_test();
    }
}

/// Follows the page area when the window moves or resizes.
pub fn place(bounds: (i32, i32, i32, i32), scale: f32) {
    let hwnd = with(|p| {
        p.scale = scale.max(0.5);
        p.hwnd
    });
    if let Some(hwnd) = hwnd {
        let (x, y, w, h) = bounds;
        unsafe {
            let _ = SetWindowPos(hwnd, None, x, y, w.max(1), h.max(1), SWP_NOACTIVATE | SWP_NOZORDER);
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
        with(|p| p.relayout());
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
            let _ = DeleteObject(p.edit_brush.into());
        }
        write_test();
    }
}

/// Shows a category by its id (the web page's section ids).
pub fn select(id: &str) {
    with(|p| {
        if let Some(i) = p.cats.iter().position(|c| c.id == id) {
            p.go(i);
        }
    });
    write_test();
}

/// Keeps the values in step with the browser (called on every state change).
pub fn sync(state: &Value, accent: (u8, u8, u8)) {
    let changed = with(|p| {
        let next = compact(state);
        let lang = state["preferences"]["uiLanguage"].as_str().unwrap_or("en").to_string();
        if next == p.values && lang == p.lang && accent == p.accent {
            return false;
        }
        let dark = next["dark"].as_bool().unwrap_or(false);
        if dark != p.dark {
            p.dark = dark;
            unsafe {
                let _ = DeleteObject(p.edit_brush.into());
                p.edit_brush = CreateSolidBrush(colorref(colors(dark)[1]));
                let _ = InvalidateRect(Some(p.edit), None, true);
            }
        }
        if next["preferences"]["searchEngine"] == "custom" {
            p.custom_pending = false;
        }
        p.values = next;
        p.lang = lang;
        p.accent = accent;
        p.relayout();
        unsafe {
            let _ = InvalidateRect(Some(p.hwnd), None, false);
        }
        true
    });
    if changed == Some(true) {
        write_test();
    }
}

impl Page {
    fn go(&mut self, i: usize) {
        if i != self.current {
            self.current = i;
            self.scroll = 0.0;
        }
        self.menu = None;
        self.confirm = None;
        self.editing = None;
        self.error = None;
        self.relayout();
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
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
        p.place_edit();
        unsafe {
            let _ = InvalidateRect(Some(p.hwnd), None, false);
        }
    });
    write_test();
}

/// Starts typing in a text row.
fn begin_edit(gi: usize) {
    let Some((hwnd, edit, current)) = with(|p| {
        p.menu = None;
        p.editing = Some(gi);
        let r = &p.rows()[p.geo[gi].row];
        let v = match r.kind {
            Kind::Text(src, _) => value(&p.values, src).as_str().unwrap_or("").to_string(),
            _ => String::new(),
        };
        if let Kind::Text(_, placeholder) = r.kind {
            *CUE.lock().unwrap_or_else(|e| e.into_inner()) = placeholder.to_string();
        }
        (p.hwnd, p.edit, v)
    }) else {
        return;
    };
    unsafe {
        let text: Vec<u16> = current.encode_utf16().chain([0]).collect();
        let _ = SetWindowTextW(edit, PCWSTR(text.as_ptr()));
        repaint();
        let _ = crate::foreground30(hwnd);
        let _ = SetFocus(Some(edit));
        SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
    }
}

fn end_edit() {
    let back = with(|p| {
        let was = p.editing.take().is_some();
        p.error = None;
        if p.custom_pending {
            p.custom_pending = false;
        }
        p.relayout();
        (was, p.hwnd, p.owner)
    });
    if let Some((true, hwnd, owner)) = back {
        unsafe {
            if GetForegroundWindow() == hwnd {
                let _ = crate::foreground30(owner);
            }
        }
    }
    repaint();
}

/// Saves the text row being edited, or shows why it can't be saved.
fn save(gi: usize) {
    let Some((proxy, edit, row, editing)) = with(|p| (p.proxy.clone(), p.edit, p.geo.get(gi).map(|g| p.rows()[g.row].clone()), p.editing)) else { return };
    let Some(row) = row else { return };
    let Kind::Text(Src::Pref(key), _) = row.kind else { return };
    let input = if editing == Some(gi) {
        unsafe {
            let n = GetWindowTextLengthW(edit).max(0) as usize;
            let mut buf = vec![0u16; n + 1];
            let got = GetWindowTextW(edit, &mut buf).max(0) as usize;
            String::from_utf16_lossy(&buf[..got])
        }
    } else {
        // Save without typing: keep what is there (but check it)
        with(|p| value(&p.values, Src::Pref(key)).as_str().unwrap_or("").to_string()).unwrap_or_default()
    };
    let (ok, payload, message) = match key {
        "customSearch" => {
            let v = search_template(&input);
            (v.is_some(), json!({"customSearch": v, "searchEngine": "custom"}), "Adres musi zaczynać się od https:// i zawierać %s.")
        }
        _ => {
            let v = home_url(&input);
            (v.is_some(), json!({"homePage": v}), "Wpisz adres HTTP, HTTPS lub np. orbit://newtab.")
        }
    };
    if ok {
        send(&proxy, "preferences", payload);
        end_edit();
    } else {
        with(|p| {
            p.error = Some((row.id, message.to_string()));
            p.relayout();
        });
        repaint();
        if editing != Some(gi) {
            begin_edit(gi);
        }
    }
}

/// Runs what a click chose.
fn run(hit: Hit) {
    let Some((proxy, rows, geo, menu, confirm, editing)) = with(|p| (p.proxy.clone(), p.rows().to_vec(), p.geo.clone(), p.menu, p.confirm, p.editing)) else { return };
    let row = |gi: usize| geo.get(gi).map(|g| rows[g.row].clone());
    // a click anywhere else ends typing (without saving)
    if editing.is_some() && !matches!(hit, Hit::Field(_) | Hit::Save(_)) {
        end_edit();
    }
    match hit {
        Hit::Close => send(&proxy, "app-close", Value::Null),
        Hit::Nav(i) => {
            with(|p| p.go(i));
        }
        Hit::Entry(i) => {
            let Some(gi) = menu else { return };
            with(|p| p.menu = None);
            if let Some(Row { kind: Kind::Choice(src, options), .. }) = row(gi)
                && let Some((v, _)) = options.get(i)
            {
                let custom_missing = src == Src::Pref("searchEngine") && *v == "custom" && with(|p| p.values["preferences"]["customSearch"].as_str().unwrap_or("").is_empty()).unwrap_or(true);
                if custom_missing {
                    // ask for the address first, like the web page
                    with(|p| {
                        p.custom_pending = true;
                        p.relayout();
                    });
                    if let Some(ci) = with(|p| p.geo.iter().position(|g| p.rows()[g.row].id == "customSearch")).flatten() {
                        begin_edit(ci);
                    }
                } else {
                    let (action, value) = change(src, v);
                    send(&proxy, action, value);
                }
            }
        }
        Hit::Control(gi) => match row(gi).map(|r| r.kind) {
            Some(Kind::Switch(src)) => {
                let on = with(|p| value(&p.values, src).as_bool().unwrap_or(false)).unwrap_or(false);
                let (action, value) = change(src, if on { "false" } else { "true" });
                send(&proxy, action, value);
            }
            Some(Kind::Choice(..)) => {
                with(|p| p.menu = if menu == Some(gi) { None } else { Some(gi) });
            }
            Some(Kind::Button(_, action, ask)) => match ask {
                Some(ask) => {
                    with(|p| p.confirm = Some((gi, ask)));
                }
                None if action == "x25-external-clear" => send(&proxy, "x25-preferences", json!({"externalClear": true})),
                None => send(&proxy, action, Value::Null),
            },
            Some(Kind::Link(_, section)) => send(&proxy, "navigate", json!(format!("orbit://settings?web#{section}"))),
            _ => {}
        },
        Hit::Segment(gi, i) => {
            if let Some(Row { kind: Kind::Segment(src, options), .. }) = row(gi)
                && let Some((v, _)) = options.get(i)
            {
                let (action, value) = change(src, v);
                send(&proxy, action, value);
            }
        }
        Hit::Extra(gi) => {
            if let Some((_, action)) = row(gi).and_then(|r| r.extra) {
                send(&proxy, action, Value::Null);
            }
        }
        Hit::Field(gi) => {
            if editing != Some(gi) {
                begin_edit(gi);
            }
        }
        Hit::Save(gi) => save(gi),
        Hit::Accept => {
            with(|p| p.confirm = None);
            if let Some((gi, _)) = confirm
                && let Some(Row { kind: Kind::Button(_, action, _), .. }) = row(gi)
            {
                send(&proxy, action, Value::Null);
            }
        }
        Hit::Cancel => {
            with(|p| p.confirm = None);
        }
    }
    repaint();
}

/// For end-to-end tests: the controls in device pixels, next to the test profile.
fn write_test() {
    let Some(dir) = std::env::var_os("ORBIT_TEST_DATA") else { return };
    let path = std::path::PathBuf::from(dir).join("settings30.json");
    let data = PAGE.with(|s| {
        s.try_borrow().ok().and_then(|s| {
            s.as_ref().map(|p| {
                let sc = p.scale;
                let (w, h) = p.size();
                let pt = |x: f32, y: f32| json!([x * sc, y * sc]);
                let nav: Vec<Value> = p
                    .nav()
                    .into_iter()
                    .filter_map(|(item, top, ih)| match item {
                        NavItem::Cat(i) => Some(json!({"id": p.cats[i].id, "label": t(&p.lang, p.cats[i].label), "at": pt(NAV_W / 2.0, top - p.nav_scroll + ih / 2.0)})),
                        _ => None,
                    })
                    .collect();
                let rows: Vec<Value> = p
                    .geo
                    .iter()
                    .enumerate()
                    .map(|(gi, g)| {
                        let r = &p.rows()[g.row];
                        let top = g.top - p.scroll;
                        let mut o = json!({"id": r.id, "title": t(&p.lang, r.title), "visible": top >= HEAD - 4.0 && top + g.h <= h + 1.0});
                        o["kind"] = json!(match &r.kind {
                            Kind::Heading => "heading",
                            Kind::Switch(_) => "switch",
                            Kind::Choice(..) => "choice",
                            Kind::Segment(..) => "segment",
                            Kind::Button(..) => "button",
                            Kind::Text(..) => "text",
                            Kind::Link(..) => "link",
                            Kind::Info => "info",
                        });
                        match &r.kind {
                            Kind::Switch(src) | Kind::Choice(src, _) | Kind::Segment(src, _) | Kind::Text(src, _) => o["value"] = value(&p.values, *src),
                            _ => {}
                        }
                        if let Some((x, y, cw, ch)) = p.control(gi) {
                            o["at"] = pt(x + cw / 2.0, y + ch / 2.0);
                        }
                        if let Kind::Segment(_, options) = &r.kind {
                            o["segments"] = p.segments(gi).into_iter().zip(options.iter()).map(|((sx, sw), (v, _))| json!({"value": v, "at": pt(sx + sw / 2.0, p.control(gi).map(|c| c.1 + 18.0).unwrap_or(0.0))})).collect();
                        }
                        if let Some((x, y, ew, eh)) = p.extra(gi) {
                            o["extra"] = pt(x + ew / 2.0, y + eh / 2.0);
                            o["extraLabel"] = json!(p.extra_label(r));
                        }
                        if let Some(((fx, fy, fw), (sx, sy, sw))) = p.field(gi) {
                            o["field"] = pt(fx + fw / 2.0, fy + 18.0);
                            o["save"] = pt(sx + sw / 2.0, sy + 18.0);
                        }
                        o
                    })
                    .collect();
                let menu = p.menu_box().map(|(mx, my, mw, ih, n)| {
                    let options = match p.menu.map(|gi| &p.rows()[p.geo[gi].row].kind) {
                        Some(Kind::Choice(_, o)) => o.to_vec(),
                        _ => Vec::new(),
                    };
                    (0..n).map(|i| json!({"value": options.get(i).map(|o| o.0), "at": pt(mx + mw / 2.0, my + 4.0 + i as f32 * ih + ih / 2.0)})).collect::<Vec<_>>()
                });
                let mut hits = json!({"close": pt(w - 34.0, 30.0)});
                if p.confirm.is_some() {
                    for (hit, x, y, bw) in p.confirm_buttons() {
                        hits[if hit == Hit::Accept { "accept" } else { "cancel" }] = pt(x + bw / 2.0, y + 18.0);
                    }
                }
                json!({"hwnd": p.hwnd.0 as usize, "edit": p.edit.0 as usize, "category": p.cats[p.current].id, "title": t(&p.lang, p.cats[p.current].label),
                    "nav": nav, "rows": rows, "menu": menu, "confirm": p.confirm.is_some(),
                    "editing": p.editing.map(|gi| p.rows()[p.geo[gi].row].id), "error": p.error.as_ref().map(|e| t(&p.lang, &e.1)),
                    "scroll": p.scroll * sc, "maxScroll": p.max_scroll() * sc, "dark": p.dark, "hits": hits})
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

unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    unsafe {
        match msg {
            WM_GETDLGCODE => LRESULT(DLGC_WANTALLKEYS as isize | DefSubclassProc(hwnd, msg, wparam, lparam).0),
            WM_CHAR if wparam.0 == 13 || wparam.0 == 27 => LRESULT(0), // no beep
            WM_PAINT if GetWindowTextLengthW(hwnd) == 0 => {
                // the hint in the empty field
                let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                if let Some(muted) = with(|d| colorref(colors(d.dark)[5])) {
                    let dc = GetDC(Some(hwnd));
                    let font = HFONT(SendMessageW(hwnd, WM_GETFONT, None, None).0 as *mut _);
                    let old = SelectObject(dc, font.into());
                    SetTextColor(dc, muted);
                    SetBkMode(dc, TRANSPARENT);
                    let mut text: Vec<u16> = CUE.lock().map(|c| c.encode_utf16().collect()).unwrap_or_default();
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    rc.left += 2;
                    if !text.is_empty() {
                        DrawTextW(dc, &mut text, &mut rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                    }
                    SelectObject(dc, old);
                    ReleaseDC(Some(hwnd), dc);
                }
                r
            }
            WM_CHAR | WM_KEYUP => {
                let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                let _ = InvalidateRect(Some(hwnd), None, true);
                r
            }
            WM_KEYDOWN => {
                let key = VIRTUAL_KEY(wparam.0 as u16);
                match key {
                    VK_ESCAPE => {
                        end_edit();
                        LRESULT(0)
                    }
                    VK_RETURN => {
                        if let Some(gi) = with(|p| p.editing).flatten() {
                            save(gi);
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
                // Windows can ask for a paint while the state is busy (moving
                // the text field): then paint again right after.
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
            WM_CTLCOLOREDIT => {
                let c = with(|d| {
                    let [_, field, _, _, text, ..] = colors(d.dark);
                    (colorref(text), colorref(field), d.edit_brush)
                });
                match c {
                    Some((text, bg, brush)) => {
                        let hdc = HDC(wparam.0 as *mut _);
                        SetTextColor(hdc, text);
                        SetBkColor(hdc, bg);
                        LRESULT(brush.0 as isize)
                    }
                    None => DefWindowProcW(hwnd, msg, wparam, lparam),
                }
            }
            // the browser keeps the keyboard, except while typing in a field
            WM_MOUSEACTIVATE => {
                let typing = with(|p| p.editing.is_some()).unwrap_or(false);
                let field = matches!(cursor_hit(hwnd), Some(Hit::Field(_)));
                LRESULT((if field || typing { MA_ACTIVATE } else { MA_NOACTIVATE }) as isize)
            }
            WM_MOUSEMOVE | WM_MOUSELEAVE => {
                let (x, y) = at();
                with(|s| {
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
                    Some(Hit::Field(gi)) if s.editing != Some(gi) => IDC_IBEAM,
                    Some(_) => IDC_HAND,
                    None => IDC_ARROW,
                })
                .unwrap_or(IDC_ARROW);
                let _ = SetCursor(LoadCursorW(None, cursor).ok());
                LRESULT(1)
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) & 0xffff) as i16 as f32;
                let mut pt = POINT { x: (lparam.0 & 0xffff) as i16 as i32, y: ((lparam.0 >> 16) & 0xffff) as i16 as i32 };
                let _ = ScreenToClient(hwnd, &mut pt);
                with(|s| {
                    let step = delta / 120.0 * 96.0;
                    if (pt.x as f32 / s.scale) < NAV_W {
                        s.nav_scroll = (s.nav_scroll - step).clamp(0.0, s.max_nav_scroll());
                    } else if s.menu.is_none() && s.confirm.is_none() {
                        s.scroll = (s.scroll - step).clamp(0.0, s.max_scroll());
                        s.hover = None;
                    }
                    s.place_edit();
                    let _ = InvalidateRect(Some(hwnd), None, false);
                });
                write_test();
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let (x, y) = at();
                let out = with(|s| (s.hit(x / s.scale, y / s.scale), s.menu.is_some() || s.confirm.is_some()));
                match out {
                    Some((Some(hit), _)) => run(hit),
                    Some((None, true)) => {
                        // a click beside the open list or confirmation closes it
                        with(|s| {
                            s.menu = None;
                            if s.confirm.is_some() {
                                let (bx, by, bw, bh) = s.confirm_box();
                                let (px, py) = (x / s.scale, y / s.scale);
                                if !((bx..bx + bw).contains(&px) && (by..by + bh).contains(&py)) {
                                    s.confirm = None;
                                }
                            }
                        });
                        repaint();
                    }
                    Some((None, false)) => {
                        if with(|s| s.editing.is_some()).unwrap_or(false) {
                            end_edit();
                        }
                    }
                    None => {}
                }
                LRESULT(0)
            }
            WM_KEYDOWN if wparam.0 == VK_ESCAPE.0 as usize => {
                with(|s| {
                    s.menu = None;
                    s.confirm = None;
                });
                repaint();
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/* ------------------------------------------------------------------ engine */

impl crate::Engine {
    /// Opens the native Settings when the native frame is on; returns false to
    /// let the web page open instead ("orbit://settings?web#…" always does).
    pub(crate) fn settings30(&mut self, address: &str) -> bool {
        if !self.menus30() || !crate::frame30::active() || address.contains("?web") {
            return false;
        }
        let section = address.split_once('#').map(|(_, s)| s.to_string()).filter(|s| !s.is_empty());
        if is_open() {
            if let Some(s) = section {
                select(&s);
            }
            return true;
        }
        self.close_app();
        crate::panel30::close();
        let root = {
            use wry::WebViewExtWindows;
            unsafe { GetAncestor(self.chrome.hwnd(), GA_ROOT) }
        };
        open(Open {
            owner: root,
            proxy: self.proxy.clone(),
            state: self.shell_state(),
            section,
            bounds: self.downloads_bounds30(),
            scale: (self.window.scale_factor() * self.css23()) as f32,
            accent: crate::frame30::accent_of(&self.store.preferences.accent),
        });
        true
    }

    /// Keeps the native Settings over the page area.
    pub(crate) fn layout_settings30(&self) {
        if is_open() {
            place(self.downloads_bounds30(), (self.window.scale_factor() * self.css23()) as f32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_reads_and_writes_the_right_settings() {
        let cats = categories();
        assert_eq!(cats.len(), 13);
        assert_eq!(cats[0].id, "general");
        // every category id is a section of the web page
        for id in ["general", "browsing", "appearance", "languages-settings", "privacy", "autofill20", "memory20", "tabs-settings", "time20", "downloads-settings", "import-settings", "updates-settings", "ai-settings"] {
            assert!(cats.iter().any(|c| c.id == id), "{id}");
        }
        let state = json!({"preferences": {"zoom": 110, "searchEngine": "google", "linkPreviews": true, "uiLanguage": "pl"},
            "x20": {"memory": {"softLimit": true, "autoMinutes": 15, "tabs": {"a": 1}}}, "x25": {}, "x21": {"zoomSites": 2}, "dark": false, "incognito": true});
        let c = compact(&state);
        assert_eq!(c["dark"], true);
        assert_eq!(as_choice(&value(&c, Src::Pref("zoom"))), "110");
        assert_eq!(as_choice(&value(&c, Src::AutoMinutes)), "15");
        assert_eq!(value(&c, Src::SoftLimit), true);
        assert_eq!(value(&c, Src::CopyCaptures), true);
        assert_eq!(value(&c, Src::Pref("linkPreviews")), true);
        assert_eq!(change(Src::Pref("zoom"), "125"), ("preferences", json!({"zoom": 125})));
        assert_eq!(change(Src::Pref("linkPreviews"), "false"), ("preferences", json!({"linkPreviews": false})));
        assert_eq!(change(Src::Pref("searchEngine"), "bing"), ("preferences", json!({"searchEngine": "bing"})));
        assert_eq!(change(Src::AutoMinutes, "0"), ("memory-settings", json!({"autoMinutes": 0})));
        assert_eq!(change(Src::SoftLimit, "true"), ("memory-settings", json!({"softLimit": true})));
        assert_eq!(change(Src::CopyCaptures, "false"), ("x25-preferences", json!({"copyCaptures": false})));
    }

    #[test]
    fn text_fields_check_like_the_web_forms() {
        assert_eq!(home_url("example.com").as_deref(), Some("https://example.com"));
        assert_eq!(home_url(" http://intra.local/start ").as_deref(), Some("http://intra.local/start"));
        assert_eq!(home_url("orbit://newtab").as_deref(), Some("orbit://newtab"));
        assert_eq!(home_url("orbit://nope"), None);
        assert_eq!(home_url("javascript://alert(1)"), None);
        assert_eq!(search_template("https://szukaj.example/?q=%s").as_deref(), Some("https://szukaj.example/?q=%s"));
        assert_eq!(search_template("http://szukaj.example/?q=%s"), None);
        assert_eq!(search_template("https://a.example/?q=%s&r=%s"), None);
        assert_eq!(search_template("https://a.example/?q="), None);
    }

    #[test]
    fn english_keys_are_translated_to_polish() {
        assert_eq!(t("pl", "@Interface sounds"), "Dźwięki interfejsu");
        assert_eq!(t("en", "@Interface sounds"), "Interface sounds");
        assert_eq!(t("pl", "Wygląd"), "Wygląd");
    }
}
