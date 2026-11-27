use crate::model::{native_internal, now, web_url};
use rusqlite::{Connection, OpenFlags};
use scraper::{Html, Selector};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Clone)]
struct Source {
    id: String,
    browser: String,
    profile: String,
    path: PathBuf,
    root: PathBuf,
    firefox: bool,
}
impl Source {
    fn name(&self) -> String {
        format!("{} · {}", self.browser, self.profile)
    }
}
#[derive(Default, Clone, Copy)]
pub struct Options {
    pub bookmarks: bool,
    pub history: bool,
    pub sessions: bool,
    pub shortcuts: bool,
}
impl Options {
    pub fn from(value: &Value) -> Self {
        let on = |k: &str| value[k].as_bool().unwrap_or(true);
        Self { bookmarks: on("bookmarks"), history: on("history"), sessions: on("sessions"), shortcuts: on("shortcuts") }
    }
}
#[derive(Default)]
pub struct Manager {
    sources: Vec<Source>,
    pending: Option<(Vec<Value>, Vec<Value>, String)>,
    pending_sites: Vec<(String, String)>,
    scan: Option<Value>,
    pub error: Option<String>,
    pub result: Option<Value>,
    cookies: Vec<SessionCookie>,
    protected_cookies: usize,
    session_note: Option<String>,
}
pub struct SessionCookie {
    pub name: String,
    pub value: String,
    pub host: String,
    pub path: String,
    pub expiry: f64,
    pub secure: bool,
    pub http_only: bool,
    pub same_site: i32,
}
fn safe_url(s: &str) -> bool {
    s.len() <= 8192
        && web_url(s)
        && !native_internal(s)
        && url::Url::parse(s).is_ok_and(|u| u.username().is_empty() && u.password().is_none())
}
fn read_bounded(path: &Path) -> Result<Vec<u8>, String> {
    if fs::metadata(path)
        .map_err(|_| "Nie znaleziono pliku danych.")?
        .len()
        > 32 * 1048576
    {
        return Err("Plik zakładek jest za duży (maks. 32 MB).".into());
    }
    fs::read(path).map_err(|_| {
        "Nie można odczytać pliku. Zamknij przeglądarkę źródłową i spróbuj ponownie.".into()
    })
}
fn title(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(300).collect()
}
fn bookmark(url: &str, name: &str, folder: &str) -> Option<Value> {
    safe_url(url).then(||json!({"url":url,"title":title(if name.is_empty(){url}else{name}),"folder":title(folder),"createdAt":now()}))
}
/// Root folder names used by Orbit. Items on the bookmarks bar keep their
/// sub-folders as a path ("Pasek zakładek/Gry/Stare").
pub const BAR_ROOT: &str = "Pasek zakładek";
const OTHER_ROOT: &str = "Inne zakładki";
const MOBILE_ROOT: &str = "Zakładki na telefonie";
fn folder_part(name: &str) -> String {
    name.trim().replace('/', "∕").chars().filter(|c| !c.is_control()).take(80).collect()
}
pub fn chromium_bookmarks(bytes: &[u8]) -> Result<Vec<Value>, String> {
    let data: Value =
        serde_json::from_slice(bytes).map_err(|_| "Niepoprawny plik zakładek Chromium.")?;
    fn walk(node: &Value, folder: &str, depth: u8, out: &mut Vec<Value>) {
        if depth > 32 || out.len() >= 5000 {
            return;
        }
        if let Some(url) = node["url"].as_str() {
            if let Some(b) = bookmark(url, node["name"].as_str().unwrap_or(url), folder) {
                out.push(b);
            }
        }
        if let Some(children) = node["children"].as_array() {
            for child in children {
                if child["children"].is_array() {
                    let name = folder_part(child["name"].as_str().unwrap_or(""));
                    let path = if name.is_empty() { folder.to_string() } else { format!("{folder}/{name}") };
                    walk(child, &path, depth + 1, out);
                } else {
                    walk(child, folder, depth + 1, out);
                }
            }
        }
    }
    let mut out = Vec::new();
    if let Some(roots) = data["roots"].as_object() {
        for (key, base) in [("bookmark_bar", BAR_ROOT), ("other", OTHER_ROOT), ("synced", MOBILE_ROOT)] {
            if let Some(root) = roots.get(key) {
                walk(root, base, 0, &mut out);
            }
        }
        for (key, root) in roots {
            if !matches!(key.as_str(), "bookmark_bar" | "other" | "synced") && root.is_object() {
                walk(root, "Zaimportowane", 0, &mut out);
            }
        }
    }
    Ok(out)
}
/// Netscape bookmark files: folders come from the nested <H3>/<DL> pairs; the
/// one marked PERSONAL_TOOLBAR_FOLDER is the bookmarks bar.
pub fn html_bookmarks(bytes: &[u8]) -> Result<Vec<Value>, String> {
    let text = String::from_utf8_lossy(bytes);
    let document = Html::parse_document(&text);
    let selector = Selector::parse("a[href]").unwrap();
    Ok(document
        .select(&selector)
        .take(10000)
        .filter_map(|a| {
            let mut parts: Vec<String> = Vec::new();
            let mut bar = false;
            for node in a.ancestors() {
                let Some(el) = scraper::ElementRef::wrap(node) else { continue };
                if el.value().name() != "dl" {
                    continue;
                }
                let heading = el
                    .prev_siblings()
                    .filter_map(scraper::ElementRef::wrap)
                    .next()
                    .filter(|h| h.value().name() == "h3");
                if let Some(h) = heading {
                    if h.value().attr("personal_toolbar_folder").is_some_and(|v| v.eq_ignore_ascii_case("true")) {
                        bar = true;
                        break;
                    }
                    parts.push(folder_part(&h.text().collect::<String>()));
                }
                if parts.len() > 16 {
                    break;
                }
            }
            parts.retain(|p| !p.is_empty());
            parts.reverse();
            let root = if bar { BAR_ROOT } else { "Zaimportowane z HTML" };
            let folder = std::iter::once(root.to_string()).chain(parts).collect::<Vec<_>>().join("/");
            bookmark(a.value().attr("href")?, &a.text().collect::<String>(), &folder)
        })
        .take(5000)
        .collect())
}
fn database(
    path: &Path,
    firefox: bool,
    bookmarks: bool,
    history: bool,
) -> Result<(Vec<Value>, Vec<Value>), String> {
    let (_copy, connection) = open_copy(path)?;
    let mut marks = Vec::new();
    let mut visits = Vec::new();
    if firefox && bookmarks {
        // full folder paths (Firefox 4+); very old or trimmed databases fall back to the parent name
        let mut statement=connection.prepare("WITH RECURSIVE tree(id,path,sort) AS (SELECT id, CASE guid WHEN 'toolbar_____' THEN 'Pasek zakładek' WHEN 'mobile______' THEN 'Zakładki na telefonie' ELSE 'Inne zakładki' END, CASE guid WHEN 'toolbar_____' THEN '1' WHEN 'menu________' THEN '2' WHEN 'unfiled_____' THEN '3' ELSE '4' END FROM moz_bookmarks WHERE guid IN ('toolbar_____','menu________','unfiled_____','mobile______') UNION ALL SELECT b.id, tree.path||'/'||REPLACE(COALESCE(b.title,''),'/','∕'), tree.sort||printf('%06d',b.position) FROM moz_bookmarks b JOIN tree ON b.parent=tree.id WHERE b.type=2 AND length(tree.sort)<200) SELECT p.url, COALESCE(b.title,p.title,''), tree.path FROM moz_bookmarks b JOIN moz_places p ON b.fk=p.id JOIN tree ON b.parent=tree.id WHERE b.type=1 ORDER BY tree.sort||printf('%06d',b.position) LIMIT 10000").or_else(|_| connection.prepare("SELECT p.url, COALESCE(b.title,p.title,''), COALESCE(parent.title,'Zaimportowane') FROM moz_bookmarks b JOIN moz_places p ON b.fk=p.id LEFT JOIN moz_bookmarks parent ON b.parent=parent.id WHERE b.type=1 ORDER BY b.id LIMIT 10000")).map_err(|_|"Nie udało się odczytać zakładek Firefoksa.")?;
        let rows = statement
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(|_| "Baza jest zajęta. Zamknij Firefoksa.")?;
        for row in rows {
            let (url, name, folder) = row.map_err(|_| "Błąd odczytu zakładek.")?;
            if let Some(b) = bookmark(&url, &name, &folder) {
                marks.push(b);
                if marks.len() == 5000 {
                    break;
                }
            }
        }
    }
    if history {
        let sql = if firefox {
            "SELECT url, COALESCE(title,''), COALESCE(last_visit_date,0)/1000 FROM moz_places WHERE last_visit_date>0 ORDER BY last_visit_date DESC LIMIT 5000"
        } else {
            "SELECT url, COALESCE(title,''), last_visit_time/1000-11644473600000 FROM urls WHERE last_visit_time>0 ORDER BY last_visit_time DESC LIMIT 5000"
        };
        let mut statement = connection
            .prepare(sql)
            .map_err(|_| "Nie udało się odczytać historii.")?;
        let rows = statement
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })
            .map_err(|_| "Baza historii jest zajęta. Zamknij przeglądarkę źródłową.")?;
        for row in rows {
            let (url, name, time) = row.map_err(|_| "Nie udało się odczytać historii.")?;
            if safe_url(&url) && time > 0 {
                visits.push(json!({"id":uuid::Uuid::new_v4().to_string(),"url":url,"title":title(&name),"visitedAt":(time as u64).min(now())}));
            }
        }
    }
    Ok((marks, visits))
}
/// Temporary copy of a browser database (removed on drop). Browsers keep
/// their databases open, so reading the original often fails or sees stale data.
struct Snapshot(PathBuf);
impl Drop for Snapshot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn open_copy(path: &Path) -> Result<(Snapshot, Connection), String> {
    if fs::metadata(path).map_err(|_| "Nie znaleziono pliku danych.")?.len() > 768 * 1048576 {
        return Err("Baza przeglądarki jest za duża do importu.".into());
    }
    let dir = std::env::temp_dir().join(format!("orbit-import-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).map_err(|_| "Nie można utworzyć folderu tymczasowego.")?;
    let guard = Snapshot(dir.clone());
    let target = dir.join("data.sqlite");
    fs::copy(path, &target).map_err(|_| {
        "Plik jest zablokowany przez przeglądarkę źródłową. Zamknij ją i spróbuj ponownie.".to_string()
    })?;
    for ext in ["-wal", "-journal"] {
        let mut side = path.as_os_str().to_owned();
        side.push(ext);
        let side = PathBuf::from(side);
        if side.is_file() {
            let _ = fs::copy(&side, dir.join(format!("data.sqlite{ext}")));
        }
    }
    let connection = Connection::open_with_flags(
        &target,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|_| "Nie można odczytać bazy przeglądarki.")?;
    let _ = connection.busy_timeout(Duration::from_millis(300));
    Ok((guard, connection))
}
fn site_label(name: &str, host: &str) -> String {
    let first = name
        .split(['|', '-', '–', '—', '·', ':'])
        .map(str::trim)
        .find(|s| !s.is_empty())
        .filter(|s| s.chars().count() <= 24)
        .map(title);
    first.unwrap_or_else(|| {
        let base = host.split('.').next().unwrap_or(host);
        let mut c = base.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    })
}
fn top_sites(path: &Path, firefox: bool) -> Vec<(String, String)> {
    let Ok((_copy, db)) = open_copy(path) else { return vec![] };
    let sql = if firefox {
        "SELECT url, COALESCE(title,'') FROM moz_places WHERE hidden=0 AND visit_count>1 ORDER BY frecency DESC LIMIT 80"
    } else {
        "SELECT url, COALESCE(title,'') FROM urls WHERE hidden=0 AND visit_count>1 ORDER BY visit_count DESC LIMIT 80"
    };
    let Ok(mut st) = db.prepare(sql) else { return vec![] };
    let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) else {
        return vec![];
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (url, name) in rows.flatten() {
        let Ok(u) = url::Url::parse(&url) else { continue };
        let Some(full) = u.host_str() else { continue };
        let host = full.trim_start_matches("www.").to_string();
        let origin = format!("{}://{}/", u.scheme(), full);
        if !safe_url(&origin)
            || host.starts_with("localhost")
            || host.parse::<std::net::IpAddr>().is_ok()
            || !seen.insert(host.clone())
        {
            continue;
        }
        out.push((origin, site_label(&name, &host)));
        if out.len() == 8 {
            break;
        }
    }
    out
}
fn chromium_profiles(root: &Path) -> serde_json::Map<String, Value> {
    fs::read(root.join("Local State"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v["profile"]["info_cache"].as_object().cloned())
        .unwrap_or_default()
}
fn firefox_names(root: &Path) -> Vec<(String, String)> {
    let Some(base) = root.parent() else { return vec![] };
    let text = fs::read_to_string(base.join("profiles.ini")).unwrap_or_default();
    let mut out = Vec::new();
    let (mut name, mut path) = (String::new(), String::new());
    for line in text.lines().chain(std::iter::once("[end]")) {
        let line = line.trim();
        if line.starts_with('[') {
            if !name.is_empty() && !path.is_empty() {
                out.push((path.rsplit(['/', '\\']).next().unwrap_or("").to_string(), name.clone()));
            }
            name.clear();
            path.clear();
        } else if let Some(v) = line.strip_prefix("Name=") {
            name = v.to_string();
        } else if let Some(v) = line.strip_prefix("Path=") {
            path = v.to_string();
        }
    }
    out
}
fn chromium_key(source: &Source) -> Option<Vec<u8>> {
    use base64::Engine;
    let file = [source.root.join("Local State"), source.path.join("Local State")]
        .into_iter()
        .find(|p| p.is_file())?;
    let state: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    let raw = base64::engine::general_purpose::STANDARD
        .decode(state["os_crypt"]["encrypted_key"].as_str()?)
        .ok()?;
    crate::features20::dpapi(raw.strip_prefix(b"DPAPI")?, false)
}
fn aes_gcm_open(key: &[u8], nonce: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::Security::Cryptography::*;
    if data.len() < 16 || nonce.len() != 12 || key.len() != 32 {
        return None;
    }
    let (body, tag) = data.split_at(data.len() - 16);
    unsafe {
        let mut alg = BCRYPT_ALG_HANDLE::default();
        if BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_AES_ALGORITHM, None, BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0)).is_err() {
            return None;
        }
        let mode: Vec<u8> = "ChainingModeGCM\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut out = None;
        if BCryptSetProperty(alg.into(), BCRYPT_CHAINING_MODE, &mode, 0).is_ok() {
            let mut handle = BCRYPT_KEY_HANDLE::default();
            if BCryptGenerateSymmetricKey(alg, &mut handle, None, key, 0).is_ok() {
                let info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
                    cbSize: std::mem::size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
                    dwInfoVersion: 1,
                    pbNonce: nonce.as_ptr() as *mut u8,
                    cbNonce: 12,
                    pbTag: tag.as_ptr() as *mut u8,
                    cbTag: 16,
                    ..Default::default()
                };
                let mut buf = vec![0u8; body.len()];
                let mut len = 0u32;
                if BCryptDecrypt(
                    handle,
                    Some(body),
                    Some(&info as *const _ as *const std::ffi::c_void),
                    None,
                    Some(&mut buf),
                    &mut len,
                    BCRYPT_FLAGS(0),
                )
                .is_ok()
                {
                    buf.truncate(len as usize);
                    out = Some(buf);
                }
                let _ = BCryptDestroyKey(handle);
            }
        }
        let _ = BCryptCloseAlgorithmProvider(alg, 0);
        out
    }
}
impl Manager {
    pub fn discover(&mut self) {
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
        let roaming = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default();
        let test = std::env::var_os("ORBIT_TEST_IMPORT_ROOT")
            .filter(|_| std::env::var_os("ORBIT_TEST_DATA").is_some())
            .map(PathBuf::from);
        let roots: Vec<(&str, PathBuf, bool)> = if let Some(root) = test {
            vec![("Chrome", root.join("Chrome"), false), ("Firefox", root.join("Firefox"), true)]
        } else {
            vec![
                ("Chrome", local.join("Google/Chrome/User Data"), false),
                ("Edge", local.join("Microsoft/Edge/User Data"), false),
                ("Brave", local.join("BraveSoftware/Brave-Browser/User Data"), false),
                ("Firefox", roaming.join("Mozilla/Firefox/Profiles"), true),
                ("Opera", roaming.join("Opera Software/Opera Stable"), false),
                ("Opera GX", roaming.join("Opera Software/Opera GX Stable"), false),
                ("Vivaldi", local.join("Vivaldi/User Data"), false),
                ("Chromium", local.join("Chromium/User Data"), false),
                ("Yandex", local.join("Yandex/YandexBrowser/User Data"), false),
            ]
        };
        let mut found = Vec::new();
        for (browser, root, firefox) in roots {
            if !root.is_dir() {
                continue;
            }
            let names = if firefox { serde_json::Map::new() } else { chromium_profiles(&root) };
            let fox = if firefox { firefox_names(&root) } else { vec![] };
            let mut paths = vec![root.clone()];
            if let Ok(entries) = fs::read_dir(&root) {
                let mut dirs: Vec<PathBuf> = entries
                    .flatten()
                    .take(200)
                    .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                    .map(|e| e.path())
                    .collect();
                dirs.sort();
                paths.extend(dirs);
            }
            for path in paths {
                let folder = path.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
                if matches!(folder.as_str(), "System Profile" | "Guest Profile") {
                    continue;
                }
                let usable = if firefox {
                    path.join("places.sqlite").is_file()
                } else {
                    path.join("Bookmarks").is_file() || path.join("History").is_file()
                };
                if !usable {
                    continue;
                }
                let profile = if firefox {
                    fox.iter().find(|(p, _)| *p == folder).map(|(_, n)| n.clone()).unwrap_or_else(|| {
                        folder.split_once('.').map(|(_, n)| n.to_string()).unwrap_or(folder.clone())
                    })
                } else if path == root {
                    "Domyślny".to_string()
                } else {
                    names
                        .get(&folder)
                        .and_then(|v| v["name"].as_str())
                        .map(title)
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| if folder == "Default" { "Domyślny".into() } else { folder.clone() })
                };
                found.push(Source {
                    id: format!("{browser}/{folder}"),
                    browser: browser.to_string(),
                    profile,
                    path,
                    root: root.clone(),
                    firefox,
                });
            }
        }
        if self
            .scan
            .as_ref()
            .is_some_and(|s| !found.iter().any(|f| Some(f.id.as_str()) == s["id"].as_str()))
        {
            self.scan = None;
        }
        self.sources = found;
    }
    pub fn state(&self) -> Value {
        json!({
            "sources": self.sources.iter().map(|s| json!({"id":s.id,"name":s.name(),"browserName":s.browser,"profile":s.profile,"icon":crate::features22::browser_icon(&s.browser),"browser":if s.firefox{"firefox"}else{"chromium"}})).collect::<Vec<_>>(),
            "scan": self.scan,
            "error": self.error,
            "result": self.result,
            "sessions": self.cookies.len(),
            "protectedSessions": self.protected_cookies,
            "sessionNote": self.session_note,
            "preview": self.pending.as_ref().map(|(b,h,name)| json!({"name":name,"bookmarks":b.len(),"history":h.len(),"sessions":self.cookies.len(),"shortcuts":self.pending_sites.len()})),
        })
    }
    fn reset(&mut self) {
        self.cookies.clear();
        self.protected_cookies = 0;
        self.session_note = None;
        self.pending = None;
        self.pending_sites.clear();
        self.error = None;
        self.result = None;
    }
    fn load(&mut self, id: &str, o: Options) -> Result<(), String> {
        let source = self
            .sources
            .iter()
            .find(|s| s.id == id)
            .cloned()
            .ok_or("Wybierz przeglądarkę z listy.")?;
        let (mut b, h) = if source.firefox {
            database(&source.path.join("places.sqlite"), true, o.bookmarks, o.history)?
        } else {
            let b = if o.bookmarks && source.path.join("Bookmarks").is_file() {
                chromium_bookmarks(&read_bounded(&source.path.join("Bookmarks"))?)?
            } else {
                vec![]
            };
            let h = if o.history && source.path.join("History").is_file() {
                database(&source.path.join("History"), false, false, true)?.1
            } else {
                vec![]
            };
            (b, h)
        };
        let mut seen = HashSet::new();
        b.retain(|v| seen.insert(v["url"].as_str().unwrap_or("").to_string()));
        if o.shortcuts {
            let db = source.path.join(if source.firefox { "places.sqlite" } else { "History" });
            self.pending_sites = top_sites(&db, source.firefox);
        }
        self.pending = Some((b, h, source.name()));
        if o.sessions {
            self.load_cookies(&source);
        }
        Ok(())
    }
    /// Counts what a profile holds, so the page can show it before importing.
    pub fn scan(&mut self, id: &str) {
        self.reset();
        match self.load(id, Options { bookmarks: true, history: true, sessions: true, shortcuts: true }) {
            Ok(()) => {
                let (b, h, name) = self.pending.take().unwrap_or_default();
                self.scan = Some(json!({
                    "id": id, "name": name,
                    "bookmarks": b.len(), "history": h.len(),
                    "sessions": self.cookies.len(), "protectedSessions": self.protected_cookies,
                    "shortcuts": self.pending_sites.iter().map(|(u, t)| json!({"url":u,"title":t})).collect::<Vec<_>>(),
                }));
                self.cookies.clear();
                self.pending_sites.clear();
                self.protected_cookies = 0;
                self.session_note = None;
            }
            Err(e) => {
                self.scan = None;
                self.error = Some(e);
            }
        }
    }
    pub fn preview(&mut self, id: &str, marks: bool, history: bool) {
        self.reset();
        if let Err(e) = self.load(id, Options { bookmarks: marks, history, sessions: false, shortcuts: false }) {
            self.error = Some(e);
        }
    }
    pub fn file(&mut self, path: &Path) {
        self.reset();
        match read_bounded(path).and_then(|b| html_bookmarks(&b)) {
            Ok(b) => self.pending = Some((b, vec![], "Plik zakładek HTML".into())),
            Err(e) => self.error = Some(e),
        }
    }
    pub fn prepare(&mut self, id: &str, o: Options) {
        self.reset();
        if let Err(e) = self.load(id, o) {
            self.error = Some(e);
        }
    }
    pub fn take_sites(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.pending_sites)
    }
    fn load_cookies(&mut self, source: &Source) {
        let cookie_path = if source.firefox {
            source.path.join("cookies.sqlite")
        } else {
            let path = source.path.join("Network/Cookies");
            if path.exists() { path } else { source.path.join("Cookies") }
        };
        if !cookie_path.exists() {
            self.session_note = Some("W tym profilu nie znaleziono zapisanych danych sesji.".into());
            return;
        }
        let key = if source.firefox { None } else { chromium_key(source) };
        let result = (|| -> Result<(), String> {
            let (_copy, db) = open_copy(&cookie_path).map_err(|_| {
                "Dane sesji są zablokowane. Zamknij przeglądarkę źródłową i spróbuj ponownie.".to_string()
            })?;
            let version: i64 = db
                .query_row("SELECT value FROM meta WHERE key='version'", [], |r| r.get::<_, String>(0))
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            let sql = if source.firefox {
                "SELECT name,value,host,path,expiry,isSecure,isHttpOnly,sameSite,x'' FROM moz_cookies WHERE originAttributes='' LIMIT 10000"
            } else {
                "SELECT name,value,host_key,path,expires_utc/1000000-11644473600,is_secure,is_httponly,samesite,encrypted_value FROM cookies LIMIT 10000"
            };
            let mut stmt = db.prepare(sql).map_err(|_| "Nieobsługiwany format danych sesji.")?;
            let mut rows = stmt.query([]).map_err(|_| "Nie można odczytać danych sesji.")?;
            while let Some(row) = rows.next().map_err(|_| "Nie można odczytać danych sesji.")? {
                let mut value: String = row.get(1).unwrap_or_default();
                let encrypted: Vec<u8> = row.get(8).unwrap_or_default();
                if !encrypted.is_empty() {
                    let plain = match (&key, encrypted.get(..3)) {
                        (Some(k), Some(b"v10" | b"v11")) if encrypted.len() > 31 => {
                            aes_gcm_open(k, &encrypted[3..15], &encrypted[15..])
                        }
                        (_, Some(p)) if !p.starts_with(b"v") => crate::features20::dpapi(&encrypted, false),
                        _ => None,
                    };
                    let Some(mut plain) = plain else {
                        self.protected_cookies += 1;
                        continue;
                    };
                    if version >= 24 && plain.len() >= 32 {
                        plain.drain(..32);
                    }
                    let Ok(text) = String::from_utf8(plain) else {
                        self.protected_cookies += 1;
                        continue;
                    };
                    value = text;
                }
                let cookie = SessionCookie {
                    name: row.get(0).unwrap_or_default(),
                    value,
                    host: row.get(2).unwrap_or_default(),
                    path: row.get(3).unwrap_or_default(),
                    expiry: row.get::<_, i64>(4).unwrap_or(0) as f64,
                    secure: row.get::<_, i64>(5).unwrap_or(0) != 0,
                    http_only: row.get::<_, i64>(6).unwrap_or(0) != 0,
                    same_site: row.get::<_, i32>(7).unwrap_or(1),
                };
                let host = cookie.host.trim_start_matches('.');
                let url = format!("https://{host}/");
                if host.is_empty()
                    || host.len() > 253
                    || host.contains(['/', ':', '@', ' '])
                    || !safe_url(&url)
                    || cookie.name.is_empty()
                    || cookie.name.len() > 256
                    || cookie.value.len() > 4096
                    || cookie.name.chars().any(char::is_control)
                    || cookie.value.chars().any(char::is_control)
                    || !cookie.path.starts_with('/')
                    || cookie.path.len() > 2048
                    || cookie.expiry < (now() / 1000) as f64
                {
                    continue;
                }
                self.cookies.push(cookie);
            }
            Ok(())
        })();
        self.session_note = match result {
            Err(error) => Some(error),
            Ok(()) if self.protected_cookies > 0 => Some(format!(
                "{} sesji chroni szyfrowanie przeglądarki źródłowej (np. Chrome 127+). Na tych stronach zaloguj się ponownie.",
                self.protected_cookies
            )),
            Ok(()) => None,
        };
    }
    pub fn take_cookies(&mut self) -> Vec<SessionCookie> {
        std::mem::take(&mut self.cookies)
    }
    pub fn session_result(&mut self, added: usize, failed: usize) {
        if let Some(result) = &mut self.result {
            result["sessions"] = json!(added);
            result["sessionFailures"] = json!(failed);
            result["sessionNote"] = json!(self.session_note);
        }
    }
    pub fn commit(&mut self, bookmarks: &mut Vec<Value>, history: &mut Vec<Value>) -> bool {
        let Some((b, h, _)) = self.pending.take() else {
            return false;
        };
        let mut urls: HashSet<String> = bookmarks
            .iter()
            .filter_map(|v| v["url"].as_str().map(str::to_string))
            .collect();
        let mut added_b = 0;
        for item in b {
            let url = item["url"].as_str().unwrap_or("").to_string();
            if bookmarks.len() < 5000 && urls.insert(url.clone()) {
                bookmarks.push(item);
                added_b += 1;
            } else if let Some(old) = bookmarks.iter_mut().find(|v| v["url"] == url.as_str()) {
                // importing again restores the folder structure of older imports
                let legacy = old["folder"].as_str().is_some_and(|f| !f.contains('/'));
                if legacy && item["folder"].as_str().is_some_and(|f| f.contains('/') || f == BAR_ROOT) {
                    old["folder"] = item["folder"].clone();
                }
            }
        }
        let mut visits: HashSet<(String, u64)> = history
            .iter()
            .filter_map(|v| Some((v["url"].as_str()?.into(), v["visitedAt"].as_u64()?)))
            .collect();
        let mut added_h = 0;
        for item in h {
            let key = (
                item["url"].as_str().unwrap_or("").to_string(),
                item["visitedAt"].as_u64().unwrap_or(0),
            );
            if visits.insert(key) {
                history.push(item);
                added_h += 1;
            }
        }
        history.sort_by_key(|v| std::cmp::Reverse(v["visitedAt"].as_u64().unwrap_or(0)));
        history.truncate(10000);
        self.result = Some(json!({"bookmarks":added_b,"history":added_h}));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bookmarks_are_parsed_and_unsafe_urls_rejected() {
        let b=chromium_bookmarks(br#"{"roots":{"bookmark_bar":{"name":"Bar","children":[{"url":"https://example.com/","name":"Example"},{"url":"javascript:alert(1)"},{"url":"https://orbit.shell/index.html"}]}}}"#).unwrap();
        assert_eq!(b.len(), 1);
        assert_eq!(b[0]["folder"], "Pasek zakładek");
        let nested=chromium_bookmarks(r#"{"roots":{"bookmark_bar":{"name":"Bookmarks bar","children":[{"type":"folder","name":"Gry","children":[{"url":"https://g.com/","name":"G"}]}]},"other":{"children":[{"url":"https://o.com/","name":"O"}]}}}"#.as_bytes()).unwrap();
        assert_eq!(nested[0]["folder"], "Pasek zakładek/Gry");
        assert_eq!(nested[1]["folder"], "Inne zakładki");
        let html=html_bookmarks(br#"<DL><p><DT><H3 PERSONAL_TOOLBAR_FOLDER="true">Bookmarks bar</H3><DL><p><DT><A HREF="https://a.com/">A</A><DT><H3>Gry</H3><DL><p><DT><A HREF="https://g.com/">G</A></DL></DL></DL>"#).unwrap();
        assert_eq!(html[0]["folder"], "Pasek zakładek");
        assert_eq!(html[1]["folder"], "Pasek zakładek/Gry");
        let h=html_bookmarks(br#"<!DOCTYPE NETSCAPE-Bookmark-file-1><DL><DT><A HREF="https://example.org/?a=1&amp;b=2">A &amp; B</A><DT><A HREF="file:///C:/private">Bad</A></DL>"#).unwrap();
        assert_eq!(h.len(), 1);
        assert_eq!(h[0]["title"], "A & B");
        assert_eq!(h[0]["url"], "https://example.org/?a=1&b=2");
    }
    #[test]
    fn import_merges_without_overwriting_existing_data() {
        let mut m = Manager::default();
        m.pending = Some((
            vec![
                bookmark("https://a.test/", "New", "Import").unwrap(),
                bookmark("https://b.test/", "B", "Import").unwrap(),
            ],
            vec![],
            "Test".into(),
        ));
        let mut b = vec![bookmark("https://a.test/", "Keep", "Bar").unwrap()];
        assert!(m.commit(&mut b, &mut vec![]));
        assert_eq!(b.len(), 2);
        assert_eq!(b[0]["title"], "Keep");
        assert!(!m.commit(&mut b, &mut vec![]));
    }
}
