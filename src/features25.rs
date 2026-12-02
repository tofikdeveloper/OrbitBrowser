//! Orbit 0.24: tabs that can be dragged into a new order, a new screenshot
//! editor that also copies to the clipboard, switching between Orbit pages
//! without a flash, Orbit-styled prompts instead of Edge's (page dialogs,
//! sign-in, opening other apps, saving passwords — with Orbit's own password
//! manager) and updating straight from GitHub releases.
use super::*;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use webview2_com::{
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, BasicAuthenticationRequestedEventHandler,
    LaunchingExternalUriSchemeEventHandler, Microsoft::Web::WebView2::Win32::*, ScriptDialogOpeningEventHandler,
};
use windows::core::{HSTRING, Interface, PWSTR};

thread_local! {
    /// Page dialogs (alert, confirm, prompt, "leave site?") waiting for an answer.
    static DIALOGS: RefCell<HashMap<u64, (ICoreWebView2ScriptDialogOpeningEventArgs, ICoreWebView2Deferral)>> = RefCell::new(HashMap::new());
    /// HTTP sign-in requests waiting for a user name and password.
    static AUTHS: RefCell<HashMap<u64, (ICoreWebView2BasicAuthenticationRequestedEventArgs, ICoreWebView2Deferral)>> = RefCell::new(HashMap::new());
    static SEQ: Cell<u64> = const { Cell::new(0) };
}

fn next_id() -> u64 {
    SEQ.with(|c| {
        c.set(c.get() + 1);
        c.get()
    })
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

fn origin_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .map(|u| u.origin().ascii_serialization())
        .filter(|o| o != "null")
        .unwrap_or_default()
}

fn host_of(origin: &str) -> String {
    url::Url::parse(origin)
        .ok()
        .and_then(|u| u.host_str().map(|h| match u.port() { Some(p) => format!("{h}:{p}"), None => h.to_string() }))
        .unwrap_or_else(|| origin.to_string())
}

/// Orbit pages that can replace each other on screen without hiding the panel
/// first (anchored pop-ups and the screenshot overlay always start fresh).
pub fn seamless_route(route: &str) -> bool {
    !matches!(
        route,
        "tab-preview"
            | "tab-context"
            | "omnibox"
            | "capture-select"
            | "capture-toast"
            | "extension-popup"
            | "extension-heading"
            | "group-list"
            | "peek"
            | "prompt25"
            | "permission23"
            | "nav-history"
            | "autofill-pick"
            | "welcome"
    )
}

/// Page script: notices a login (form sent with a password) and asks Orbit to
/// fill a saved one. Only the top document talks to Orbit; nothing is sent
/// before the user signs in.
const PASSWORD_SCRIPT: &str = r#"(()=>{if(window.top!==window||window.__orbitPw25)return;Object.defineProperty(window,'__orbitPw25',{value:1});
const send=(type,value)=>{try{window.ipc.postMessage(JSON.stringify({type,value}))}catch{}};
const shown=e=>!!e&&e.isConnected&&e.getClientRects().length>0;
const fields=root=>[...(root||document).querySelectorAll('input[type=password]')].filter(i=>shown(i)&&!i.disabled);
const userFor=pw=>{const scope=pw.form||document;let best=null;for(const i of scope.querySelectorAll('input')){if(i===pw)break;if(shown(i)&&!i.disabled&&!i.readOnly&&/^(text|email|tel|)$/i.test(i.getAttribute('type')||''))best=i;}return best;};
let last=null,sentAt=0;
const remember=pw=>{if(!pw||!pw.value)return;const u=userFor(pw);last={user:u?u.value.trim():'',pass:pw.value};};
const flush=()=>{if(!last||!last.pass||Date.now()-sentAt<800)return;const v=last;last=null;sentAt=Date.now();send('pw25-save',{user:v.user.slice(0,200),pass:v.pass.slice(0,500)});};
addEventListener('input',e=>{const t=e.target;if(!(t instanceof HTMLInputElement))return;const pw=t.type==='password'?t:fields(t.form)[0];if(pw&&pw.value)remember(pw);},true);
addEventListener('submit',e=>{const pw=fields(e.target)[0];if(pw)remember(pw);flush();},true);
addEventListener('keydown',e=>{const t=e.target;if(e.key!=='Enter'||!(t instanceof HTMLInputElement))return;const pw=t.type==='password'?t:fields(t.form)[0];if(pw&&pw.value){remember(pw);setTimeout(flush,0);}},true);
addEventListener('click',e=>{const b=e.target.closest?.('button,input[type=submit],input[type=button],[role=button]');if(!b)return;const pw=fields(b.form||b.closest('form'))[0]||fields(document)[0];if(pw&&pw.value){remember(pw);setTimeout(flush,0);}},true);
addEventListener('pagehide',flush);
const set=(el,v)=>{Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(el,v);el.dispatchEvent(new Event('input',{bubbles:true}));el.dispatchEvent(new Event('change',{bubbles:true}));};
let touched=false,held=null;const doFill=(user,pass)=>{const pw=fields()[0];if(!pw||pw.value)return false;const u=userFor(pw);if(u&&user&&!u.value)set(u,user);set(pw,pass);pw.style.transition='box-shadow .4s';pw.style.boxShadow='0 0 0 2px #4778cf55';setTimeout(()=>pw.style.boxShadow='',1600);return true;};
const touch=e=>{if(!e.isTrusted||touched)return;touched=true;if(held){const h=held;held=null;doFill(h[0],h[1]);}};for(const k of ['pointerdown','keydown'])addEventListener(k,touch,true);
/* like Chrome: the saved password reaches the page only after the user has clicked or typed on it */
Object.defineProperty(window,'__orbitPwFill25',{value:(origin,user,pass)=>{if(location.origin!==origin)return false;if(!touched){held=[user,pass];return true;}return doFill(user,pass);}});
let asked='',queued=false;const ask=()=>{queued=false;if(asked===location.href||!fields().length)return;asked=location.href;send('pw25-ready',{});};
const soon=()=>{if(!queued){queued=true;setTimeout(ask,350);}};
new MutationObserver(soon).observe(document,{subtree:true,childList:true});addEventListener('DOMContentLoaded',soon);addEventListener('load',soon);})();"#;

/// Orbit's settings of this release (separate file: older versions ignore it).
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings25 {
    /// New screenshots go to the clipboard right away.
    pub copy_captures: bool,
    /// Sites allowed to open a given app without asking: "origin scheme".
    pub external_allowed: Vec<String>,
    /// Passwords of the WebView2 profile were moved to Orbit's own list.
    pub passwords_imported: bool,
}
impl Default for Settings25 {
    fn default() -> Self {
        Self { copy_captures: true, external_allowed: Vec::new(), passwords_imported: false }
    }
}

/// One saved sign-in; the password is encrypted with the Windows account (DPAPI).
#[derive(Serialize, Deserialize, Clone)]
pub struct Login {
    pub id: String,
    pub origin: String,
    pub user: String,
    secret: String,
    pub created: u64,
    pub used: u64,
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Vault {
    pub logins: Vec<Login>,
    /// Sites where Orbit never offers to save.
    pub never: Vec<String>,
}

fn seal(text: &str) -> Option<String> {
    use base64::Engine as _;
    crate::features20::dpapi(text.as_bytes(), true).map(|b| base64::engine::general_purpose::STANDARD.encode(b))
}
fn open_secret(secret: &str) -> Option<String> {
    use base64::Engine as _;
    let raw = base64::engine::general_purpose::STANDARD.decode(secret).ok()?;
    String::from_utf8(crate::features20::dpapi(&raw, false)?).ok()
}
fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Default)]
pub struct Extra25 {
    settings: Option<Settings25>,
    /// Prompts waiting to be answered, oldest first. Never holds a password.
    prompts: Vec<Value>,
    shown: Option<u64>,
    /// Password a site just signed in with, until the user decides.
    pending_pw: HashMap<u64, (String, String, String)>,
    /// Tabs whose page may not open more dialogs ("don't let this page…").
    quiet: HashSet<(u64, String)>,
    /// Password shown on orbit://passwords for a moment: (login id, text, until).
    revealed: Option<(String, String, Instant)>,
    /// Update download: status, progress, error.
    update: Value,
    update_progress: Arc<std::sync::atomic::AtomicU64>,
    update_size: Arc<std::sync::atomic::AtomicU64>,
    copied_at: Option<Instant>,
    import_started: bool,
    /// What the tests would have put on the clipboard.
    test_clip: Value,
}

/// Events of every web tab that Orbit answers with its own prompts.
pub fn install(view: &WebView, id: u64, proxy: EventLoopProxy<Event>, incognito: bool) {
    if id == 0 || id >= 1_000_000 {
        return;
    }
    let core = view.webview();
    unsafe {
        if let Ok(settings) = core.Settings() {
            let _ = settings.SetAreDefaultScriptDialogsEnabled(false);
        }
        if !incognito {
            let _ = core.AddScriptToExecuteOnDocumentCreated(
                &HSTRING::from(PASSWORD_SCRIPT),
                &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_, _| Ok(()))),
            );
        }
        let p = proxy.clone();
        let _ = core.add_ScriptDialogOpening(
            &ScriptDialogOpeningEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_SCRIPT_DIALOG_KIND::default();
                args.Kind(&mut kind)?;
                let mut raw = PWSTR::null();
                args.Uri(&mut raw)?;
                let uri = take(raw);
                let mut raw = PWSTR::null();
                args.Message(&mut raw)?;
                let message: String = take(raw).chars().take(2000).collect();
                let mut raw = PWSTR::null();
                args.DefaultText(&mut raw)?;
                let default: String = take(raw).chars().take(500).collect();
                let kind = match kind {
                    COREWEBVIEW2_SCRIPT_DIALOG_KIND_CONFIRM => "confirm",
                    COREWEBVIEW2_SCRIPT_DIALOG_KIND_PROMPT => "prompt",
                    COREWEBVIEW2_SCRIPT_DIALOG_KIND_BEFOREUNLOAD => "leave",
                    _ => "alert",
                };
                let deferral = args.GetDeferral()?;
                let req = next_id();
                DIALOGS.with(|m| m.borrow_mut().insert(req, (args.clone(), deferral)));
                let _ = p.send_event(Event::Feature20(
                    "prompt25".into(),
                    json!({"id":req,"tab":id,"kind":kind,"origin":origin_of(&uri),"message":message,"text":default}),
                ));
                Ok(())
            })),
            &mut 0,
        );
        if let Ok(core10) = core.cast::<ICoreWebView2_10>() {
            let p = proxy.clone();
            let _ = core10.add_BasicAuthenticationRequested(
                &BasicAuthenticationRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut raw = PWSTR::null();
                    args.Uri(&mut raw)?;
                    let uri = take(raw);
                    let mut raw = PWSTR::null();
                    args.Challenge(&mut raw)?;
                    let challenge = take(raw);
                    let realm = challenge
                        .split("realm=")
                        .nth(1)
                        .map(|r| r.trim_start_matches('"').split('"').next().unwrap_or("").chars().take(120).collect::<String>())
                        .unwrap_or_default();
                    let deferral = args.GetDeferral()?;
                    let req = next_id();
                    AUTHS.with(|m| m.borrow_mut().insert(req, (args.clone(), deferral)));
                    let _ = p.send_event(Event::Feature20(
                        "prompt25".into(),
                        json!({"id":req,"tab":id,"kind":"auth","origin":origin_of(&uri),"realm":realm}),
                    ));
                    Ok(())
                })),
                &mut 0,
            );
        }
        if let Ok(core18) = core.cast::<ICoreWebView2_18>() {
            let p = proxy.clone();
            let _ = core18.add_LaunchingExternalUriScheme(
                &LaunchingExternalUriSchemeEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut raw = PWSTR::null();
                    args.Uri(&mut raw)?;
                    let uri = take(raw);
                    let mut raw = PWSTR::null();
                    args.InitiatingOrigin(&mut raw)?;
                    let origin = take(raw);
                    // Orbit asks in its own window and opens the app itself
                    args.SetCancel(true)?;
                    if crate::features23::external_scheme(&uri) && uri.len() <= 2048 {
                        let scheme = uri.split(':').next().unwrap_or("").to_ascii_lowercase();
                        let _ = p.send_event(Event::Feature20(
                            "prompt25".into(),
                            json!({"id":next_id(),"tab":id,"kind":"external","origin":origin,"scheme":scheme,"uri":uri}),
                        ));
                    }
                    Ok(())
                })),
                &mut 0,
            );
        }
    }
}

/// Finishes a page dialog: `ok` = OK / Leave, `text` = answer to prompt().
fn answer_dialog(req: u64, ok: bool, text: Option<&str>) {
    if let Some((args, deferral)) = DIALOGS.with(|m| m.borrow_mut().remove(&req)) {
        unsafe {
            if ok {
                if let Some(text) = text {
                    let _ = args.SetResultText(&HSTRING::from(text));
                }
                let _ = args.Accept();
            }
            let _ = deferral.Complete();
        }
    }
}

fn answer_auth(req: u64, login: Option<(&str, &str)>) {
    if let Some((args, deferral)) = AUTHS.with(|m| m.borrow_mut().remove(&req)) {
        unsafe {
            match login {
                Some((user, pass)) => {
                    if let Ok(response) = args.Response() {
                        let _ = response.SetUserName(&HSTRING::from(user));
                        let _ = response.SetPassword(&HSTRING::from(pass));
                    }
                }
                None => {
                    let _ = args.SetCancel(true);
                }
            }
            let _ = deferral.Complete();
        }
    }
}

fn launch_external(uri: &str) -> bool {
    use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    unsafe {
        let r = ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(uri), None, None, SW_SHOWNORMAL);
        r.0 as isize > 32
    }
}

/// Puts a PNG on the clipboard as a picture (DIB) plus the PNG itself for
/// apps that keep transparency (Discord, Word, Paint…).
pub fn copy_png(owner: windows::Win32::Foundation::HWND, png: &[u8]) -> Result<(), String> {
    use windows::Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
        },
    };
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|_| "Niepoprawny obraz.".to_string())?
        .to_rgba8();
    let (w, h) = image.dimensions();
    if w == 0 || h == 0 || w > 16384 || h > 16384 {
        return Err("Zrzut jest za duży.".into());
    }
    // BITMAPINFOHEADER + bottom-up BGRA rows
    let mut dib = Vec::with_capacity(40 + (w * h * 4) as usize);
    dib.extend_from_slice(&40u32.to_le_bytes());
    dib.extend_from_slice(&(w as i32).to_le_bytes());
    dib.extend_from_slice(&(h as i32).to_le_bytes());
    dib.extend_from_slice(&1u16.to_le_bytes());
    dib.extend_from_slice(&32u16.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    dib.extend_from_slice(&(w * h * 4).to_le_bytes());
    dib.extend_from_slice(&[0u8; 16]);
    for y in (0..h).rev() {
        for x in 0..w {
            let [r, g, b, a] = image.get_pixel(x, y).0;
            dib.extend_from_slice(&[b, g, r, a]);
        }
    }
    unsafe fn global(bytes: &[u8]) -> Option<HGLOBAL> {
        unsafe {
            let mem = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).ok()?;
            let target = GlobalLock(mem);
            if target.is_null() {
                let _ = GlobalFree(Some(mem));
                return None;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), target.cast::<u8>(), bytes.len());
            let _ = GlobalUnlock(mem);
            Some(mem)
        }
    }
    unsafe {
        let Some(dib_mem) = global(&dib) else { return Err("Brak pamięci.".into()) };
        let Some(png_mem) = global(png) else {
            let _ = GlobalFree(Some(dib_mem));
            return Err("Brak pamięci.".into());
        };
        let mut opened = false;
        for _ in 0..10 {
            if OpenClipboard(Some(owner)).is_ok() {
                opened = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if !opened {
            let _ = GlobalFree(Some(dib_mem));
            let _ = GlobalFree(Some(png_mem));
            return Err("Schowek jest zajęty przez inną aplikację.".into());
        }
        let _ = EmptyClipboard();
        let dib_ok = SetClipboardData(8, Some(HANDLE(dib_mem.0))).is_ok(); // CF_DIB
        if !dib_ok {
            let _ = GlobalFree(Some(dib_mem));
        }
        let png_format = RegisterClipboardFormatW(&HSTRING::from("PNG"));
        if png_format == 0 || SetClipboardData(png_format, Some(HANDLE(png_mem.0))).is_err() {
            let _ = GlobalFree(Some(png_mem));
        }
        let _ = CloseClipboard();
        if dib_ok { Ok(()) } else { Err("Nie udało się skopiować zrzutu.".into()) }
    }
}

/// Reads the passwords WebView2 saved for this profile (before Orbit had its
/// own list). Chromium format: AES-256-GCM with a key protected by DPAPI.
pub fn webview2_passwords(root: &Path) -> Vec<(String, String, String)> {
    use aes_gcm::{Aes256Gcm, KeyInit, aead::Aead};
    use base64::Engine as _;
    let mut found = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0)];
    let mut logins = Vec::new();
    let mut states = Vec::new();
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let path = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if depth < 4 && !matches!(name.as_str(), "Cache" | "Code Cache" | "GPUCache" | "Service Worker" | "IndexedDB") {
                    stack.push((path, depth + 1));
                }
            } else if name == "Login Data" {
                logins.push(path);
            } else if name == "Local State" {
                states.push(path);
            }
        }
    }
    let key = states.iter().find_map(|p| {
        let v: Value = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
        let raw = base64::engine::general_purpose::STANDARD.decode(v["os_crypt"]["encrypted_key"].as_str()?).ok()?;
        crate::features20::dpapi(raw.strip_prefix(b"DPAPI")?, false).filter(|k| k.len() == 32)
    });
    for db in logins {
        // Chromium keeps the database locked: read a copy
        let copy = std::env::temp_dir().join(format!("orbit-logins-{}.db", uuid::Uuid::new_v4()));
        if std::fs::copy(&db, &copy).is_err() {
            continue;
        }
        if let Ok(conn) = rusqlite::Connection::open_with_flags(&copy, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) {
            if let Ok(mut stmt) = conn.prepare("SELECT origin_url, username_value, password_value FROM logins WHERE blacklisted_by_user = 0") {
                let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Vec<u8>>(2)?)));
                if let Ok(rows) = rows {
                    for (url, user, blob) in rows.flatten() {
                        let origin = origin_of(&url);
                        if origin.is_empty() || blob.is_empty() {
                            continue;
                        }
                        let plain = if (blob.starts_with(b"v10") || blob.starts_with(b"v11")) && blob.len() > 15 + 16 {
                            key.as_ref().and_then(|k| {
                                let cipher = Aes256Gcm::new_from_slice(k).ok()?;
                                cipher.decrypt(aes_gcm::Nonce::from_slice(&blob[3..15]), &blob[15..]).ok()
                            })
                        } else {
                            crate::features20::dpapi(&blob, false)
                        };
                        if let Some(pass) = plain.and_then(|p| String::from_utf8(p).ok()).filter(|p| !p.is_empty()) {
                            found.push((origin, user.chars().take(200).collect(), pass));
                        }
                    }
                }
            }
        }
        let _ = std::fs::remove_file(&copy);
    }
    found
}

/// Newest Orbit setup on a GitHub release, with its SHA-256 when GitHub lists one.
pub fn setup_asset(release: &Value) -> Option<(String, u64, Option<String>)> {
    release["assets"].as_array()?.iter().find_map(|a| {
        let name = a["name"].as_str()?;
        let ok_name = name.starts_with("Orbit-Browser-") && name.ends_with("-Setup.exe") && !name.contains("QA");
        let url = a["browser_download_url"].as_str()?;
        let ok_url = url.starts_with("https://github.com/tofikdeveloper/OrbitBrowser/releases/download/")
            || (std::env::var_os("ORBIT_TEST_DATA").is_some() && url.starts_with("http://127.0.0.1:"));
        let size = a["size"].as_u64().unwrap_or(0);
        let digest = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(str::to_ascii_lowercase);
        (ok_name && ok_url && size > 0 && size < 400 * 1024 * 1024).then(|| (url.to_string(), size, digest))
    })
}

/// Tests use the real clipboard only when they ask for it.
fn real_clipboard() -> bool {
    std::env::var_os("ORBIT_TEST_DATA").is_none() || std::env::var_os("ORBIT_TEST_CLIPBOARD").is_some()
}

/// Orbit was installed by its setup (not a copied folder): updates can replace it.
pub fn installed_copy() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("unins000.exe").exists()))
        .unwrap_or(false)
}

fn download(url: &str, size: u64, digest: Option<&str>, progress: &std::sync::atomic::AtomicU64) -> Result<PathBuf, String> {
    use sha2::Digest;
    use std::io::{Read, Write};
    let mut response = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(600)))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .new_agent()
        .get(url)
        .header("User-Agent", concat!("Orbit/", env!("CARGO_PKG_VERSION")))
        .call()
        .map_err(|_| "Nie udało się pobrać aktualizacji. Sprawdź połączenie z internetem.".to_string())?;
    let dir = std::env::temp_dir().join("Orbit-update");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|_| "Brak miejsca na dysku.".to_string())?;
    let target = dir.join(format!("Orbit-Browser-Setup-{}.exe", uuid::Uuid::new_v4().simple()));
    let mut file = std::fs::File::create(&target).map_err(|_| "Brak miejsca na dysku.".to_string())?;
    let mut reader = response.body_mut().with_config().limit(size + 1024).reader();
    let mut hasher = sha2::Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut total = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|_| "Pobieranie przerwane. Spróbuj ponownie.".to_string())?;
        if n == 0 {
            break;
        }
        total += n as u64;
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|_| "Brak miejsca na dysku.".to_string())?;
        progress.store(total, std::sync::atomic::Ordering::Relaxed);
    }
    drop(file);
    let hash = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>();
    if total != size || digest.is_some_and(|d| d != hash) {
        let _ = std::fs::remove_file(&target);
        return Err("Pobrany plik jest uszkodzony. Spróbuj ponownie.".into());
    }
    // an Inno Setup program starts with "MZ" and carries its own marker
    let head = std::fs::read(&target).map_err(|_| "Brak dostępu do pliku.".to_string())?;
    if !head.starts_with(b"MZ") || !head.windows(10).any(|w| w == b"Inno Setup") {
        let _ = std::fs::remove_file(&target);
        return Err("To nie jest instalator Orbit.".into());
    }
    Ok(target)
}

impl Engine {
    fn settings25(&mut self) -> &mut Settings25 {
        if self.x25.settings.is_none() {
            let s = std::fs::read(self.store.dir.join("orbit25.json"))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            self.x25.settings = Some(s);
        }
        self.x25.settings.as_mut().unwrap()
    }
    fn save_settings25(&mut self) {
        let s = self.settings25().clone();
        if !self.incognito {
            let _ = self.store.save("orbit25", &s);
        }
    }
    pub fn copy_captures25(&mut self) -> bool {
        self.settings25().copy_captures
    }

    fn vault(&self) -> Vault {
        std::fs::read(self.store.dir.join("passwords25.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    fn save_vault(&self, vault: &Vault) {
        if self.incognito {
            return;
        }
        if self.store.save("passwords25", vault).is_err() {
            self.notice("Nie udało się zapisać hasła.");
        }
    }

    /// "Clear browsing data → passwords": Orbit's own list too (saved since `since_ms`).
    pub fn clear_passwords25(&self, since_ms: u64) -> usize {
        let mut vault = self.vault();
        let before = vault.logins.len();
        vault.logins.retain(|l| l.created.saturating_mul(1000) < since_ms);
        let removed = before - vault.logins.len();
        if removed > 0 {
            self.save_vault(&vault);
        }
        removed
    }

    /// Copies the current screenshot (or edited picture) to the clipboard.
    pub fn copy_capture25(&mut self, png: &[u8], quiet: bool) -> bool {
        if !real_clipboard() {
            // automated tests never replace what the user has on the clipboard
            self.x25.copied_at = Some(Instant::now());
            self.x25.test_clip = json!({"kind":"image","bytes":png.len()});
            return true;
        }
        let mut owner = windows::Win32::Foundation::HWND::default();
        unsafe {
            let _ = self.chrome.controller().ParentWindow(&mut owner);
        }
        match copy_png(owner, png) {
            Ok(()) => {
                self.x25.copied_at = Some(Instant::now());
                if !quiet {
                    self.notice("Skopiowano zrzut do schowka");
                }
                true
            }
            Err(e) => {
                self.notice(&e);
                false
            }
        }
    }

    pub fn init25(&mut self) {
        if self.x25.import_started || self.incognito || crate::features23::secondary() || self.settings25().passwords_imported {
            return;
        }
        self.x25.import_started = true;
        let root = self.store.dir.join("WebView2-Orbit");
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let found = webview2_passwords(&root);
            let list: Vec<Value> = found.into_iter().map(|(o, u, p)| json!([o, u, p])).collect();
            let _ = proxy.send_event(Event::Feature20("pw25-imported".into(), json!(list)));
        });
    }

    pub fn state25(&self) -> Value {
        json!({
            "prompts": self.x25.prompts.iter().map(|p| json!({"id":p["id"],"tab":p["tab"],"kind":p["kind"]})).collect::<Vec<_>>(),
            "shown": self.x25.shown,
            "copiedAt": self.x25.copied_at.map(|t| t.elapsed().as_millis() as u64),
            "copyCaptures": self.x25.settings.as_ref().map(|s| s.copy_captures).unwrap_or(true),
            "update": self.x25.update,
            "installed": installed_copy(),
            "testClip": self.x25.test_clip,
        })
    }

    pub fn panel_state25(&self, route: &str, state: &mut Value) {
        let prompt = self.x25.shown.and_then(|id| self.x25.prompts.iter().find(|p| p["id"].as_u64() == Some(id)).cloned());
        let mut x = json!({
            "prompt": prompt,
            "copiedAt": self.x25.copied_at.map(|t| t.elapsed().as_millis() as u64),
            "copyCaptures": self.x25.settings.as_ref().map(|s| s.copy_captures).unwrap_or(true),
            "update": self.x25.update,
            "installed": installed_copy(),
            "progress": self.x25.update_progress.load(std::sync::atomic::Ordering::Relaxed),
            "size": self.x25.update_size.load(std::sync::atomic::Ordering::Relaxed),
        });
        if route == "passwords" {
            let vault = self.vault();
            let mut logins = vault.logins.clone();
            logins.sort_by(|a, b| host_of(&a.origin).cmp(&host_of(&b.origin)).then(a.user.cmp(&b.user)));
            x["logins"] = json!(logins
                .iter()
                .map(|l| json!({"id":l.id,"origin":l.origin,"host":host_of(&l.origin),"user":l.user,"used":l.used}))
                .collect::<Vec<_>>());
            x["never"] = json!(vault.never);
            x["revealed"] = json!(self.x25.revealed.as_ref().filter(|r| r.2 > Instant::now()).map(|r| json!({"id":r.0,"text":r.1})));
            x["enabled"] = json!(self.store.preferences.save_passwords);
        }
        state["x25"] = x;
    }

    /// Screen position of Orbit's prompt pop-up.
    pub fn layout25(&self, route: &str, w: f64, _h: f64) -> Option<(f64, f64, f64, f64)> {
        if route != "prompt25" {
            return None;
        }
        let p = self.x25.shown.and_then(|id| self.x25.prompts.iter().find(|p| p["id"].as_u64() == Some(id)))?;
        let kind = p["kind"].as_str().unwrap_or("");
        let width = (if kind == "password" { 380.0 } else { 440.0_f64 }).min(w - 16.0);
        let lines = p["message"].as_str().map(|m| m.lines().map(|l| 1 + l.chars().count() / 52).sum::<usize>()).unwrap_or(1).clamp(1, 10) as f64;
        let height = match kind {
            "auth" => 296.0,
            "password" => 274.0,
            "external" => 196.0,
            "prompt" => 168.0 + lines * 20.0,
            "leave" => 156.0,
            _ => 136.0 + lines * 20.0,
        };
        let top = self.height() + 6.0;
        let x = if kind == "password" { (w - width - 12.0).max(8.0) } else { ((w - width) / 2.0).max(8.0) };
        Some((x, top, width, height))
    }

    /// Shows the oldest prompt of the visible tab (others wait until their tab is shown).
    fn show25(&mut self) {
        let Some(id) = self.x25.prompts.iter().find(|p| p["tab"].as_u64() == Some(self.active)).and_then(|p| p["id"].as_u64()) else {
            return;
        };
        if self.x25.shown == Some(id) && self.route_is("prompt25") {
            return;
        }
        if self.app_panel.as_ref().is_some_and(|p| p.ready && !popup_route(&p.route) && p.route != "prompt25") || crate::page30::full_page_open() {
            return; // a full Orbit page is open: ask when it closes
        }
        self.x25.shown = Some(id);
        self.open_app("orbit://prompt25", false);
        self.layout();
        self.broadcast();
    }

    fn finish25(&mut self, id: u64) {
        self.x25.prompts.retain(|p| p["id"].as_u64() != Some(id));
        self.x25.pending_pw.remove(&id);
        if self.x25.shown == Some(id) {
            self.x25.shown = None;
            if self.route_is("prompt25") {
                if self.x25.prompts.iter().any(|p| p["tab"].as_u64() == Some(self.active)) {
                    self.show25();
                    return;
                }
                self.close_app();
            }
        }
        self.show25();
    }

    /// Answers a prompt without the user (tab closed, page gone, too many).
    fn drop25(&mut self, id: u64) {
        answer_dialog(id, false, None);
        answer_auth(id, None);
        self.finish25(id);
    }

    pub fn event25(&mut self, kind: &str, value: &Value) -> bool {
        match kind {
            "prompt25" => {
                let tab = value["tab"].as_u64().unwrap_or(0);
                let origin = value["origin"].as_str().unwrap_or("").to_string();
                let id = value["id"].as_u64().unwrap_or(0);
                let dialog = matches!(value["kind"].as_str(), Some("alert" | "confirm" | "prompt" | "leave"));
                if dialog && self.x25.quiet.contains(&(tab, origin.clone())) {
                    // the user told Orbit to stop this page's dialogs
                    answer_dialog(id, value["kind"] == "alert", None);
                    return true;
                }
                if value["kind"] == "external" {
                    let key = format!("{} {}", origin, value["scheme"].as_str().unwrap_or(""));
                    if self.settings25().external_allowed.contains(&key) {
                        launch_external(value["uri"].as_str().unwrap_or(""));
                        return true;
                    }
                    // one question per tab and app at a time
                    if self.x25.prompts.iter().any(|p| p["tab"] == value["tab"] && p["kind"] == "external") {
                        return true;
                    }
                }
                if self.x25.prompts.iter().filter(|p| p["tab"].as_u64() == Some(tab)).count() >= 20 {
                    answer_dialog(id, false, None);
                    answer_auth(id, None);
                    return true;
                }
                self.x25.prompts.push(value.clone());
                self.show25();
                true
            }
            "pw25-imported" => {
                let mut vault = self.vault();
                let mut added = 0;
                for row in value.as_array().into_iter().flatten() {
                    let (Some(origin), Some(user), Some(pass)) = (row[0].as_str(), row[1].as_str(), row[2].as_str()) else { continue };
                    if vault.logins.iter().any(|l| l.origin == origin && l.user == user) {
                        continue;
                    }
                    let Some(secret) = seal(pass) else { continue };
                    vault.logins.push(Login { id: uuid::Uuid::new_v4().simple().to_string(), origin: origin.into(), user: user.into(), secret, created: now_secs(), used: 0 });
                    added += 1;
                }
                if added > 0 {
                    self.save_vault(&vault);
                }
                self.settings25().passwords_imported = true;
                self.save_settings25();
                true
            }
            "update25-done" => {
                self.x25.update = value.clone();
                if value["status"] == "ready" {
                    if let Some(path) = value["path"].as_str() {
                        self.run_installer25(PathBuf::from(path));
                    }
                }
                self.broadcast();
                true
            }
            _ => false,
        }
    }

    fn run_installer25(&mut self, path: PathBuf) {
        // the setup replaces Orbit quietly, closes it and starts the new version
        let mut cmd = std::process::Command::new(&path);
        cmd.args(["/SILENT", "/SUPPRESSMSGBOXES", "/NOCANCEL", "/NORESTART", "/CLOSEAPPLICATIONS", "/ORBITRELAUNCH"]);
        if let Ok(dir) = std::env::current_exe().map(|p| p.parent().map(Path::to_path_buf)) {
            if let Some(dir) = dir {
                cmd.arg(format!("/DIR={}", dir.display()));
            }
        }
        match cmd.spawn() {
            Ok(_) => {
                self.x25.update = json!({"status":"installing"});
                self.broadcast();
                // close normally (tabs and data are saved) so the setup can replace Orbit
                let mut owner = windows::Win32::Foundation::HWND::default();
                unsafe {
                    let _ = self.chrome.controller().ParentWindow(&mut owner);
                    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                        Some(owner),
                        windows::Win32::UI::WindowsAndMessaging::WM_CLOSE,
                        windows::Win32::Foundation::WPARAM(0),
                        windows::Win32::Foundation::LPARAM(0),
                    );
                }
            }
            Err(_) => {
                self.x25.update = json!({"status":"error","error":"Nie udało się uruchomić instalatora."});
                self.broadcast();
            }
        }
    }

    /// Messages from web pages (not trusted): logins seen on the page.
    pub fn page_message25(&mut self, sender: u64, source: &str, body: &Value) -> bool {
        let kind = body["type"].as_str().unwrap_or("");
        if !matches!(kind, "pw25-save" | "pw25-ready") {
            return false;
        }
        if self.incognito || !self.store.preferences.save_passwords {
            return true;
        }
        // the page that sent it, as WebView2 reports it (a page cannot fake this)
        let origin = origin_of(source);
        let Some(tab) = self.tabs.iter().find(|t| t.id == sender) else { return true };
        if origin.is_empty() || origin_of(&tab.url) != origin {
            return true;
        }
        if kind == "pw25-ready" {
            let mut vault = self.vault();
            let Some(index) = vault.logins.iter().enumerate().filter(|(_, l)| l.origin == origin).max_by_key(|(_, l)| (l.used, l.created)).map(|(i, _)| i)
            else {
                return true;
            };
            let Some(pass) = open_secret(&vault.logins[index].secret) else { return true };
            let user = vault.logins[index].user.clone();
            if let Some(view) = self.view(sender) {
                // the page script checks the origin again before filling
                let script = format!("window.__orbitPwFill25?.({},{},{});", json!(origin), json!(user), json!(pass));
                let _ = view.evaluate_script(&script);
            }
            vault.logins[index].used = now_secs();
            self.save_vault(&vault);
            return true;
        }
        let user: String = body["value"]["user"].as_str().unwrap_or("").chars().take(200).collect();
        let pass: String = body["value"]["pass"].as_str().unwrap_or("").chars().take(500).collect();
        if pass.is_empty() {
            return true;
        }
        let vault = self.vault();
        if vault.never.contains(&origin) {
            return true;
        }
        let same = vault.logins.iter().find(|l| l.origin == origin && l.user == user);
        if same.is_some_and(|l| open_secret(&l.secret).as_deref() == Some(pass.as_str())) {
            return true; // already saved
        }
        // one save question per site at a time: the newest sign-in wins
        let old: Vec<u64> = self.x25.prompts.iter().filter(|p| p["kind"] == "password" && p["origin"] == json!(origin)).filter_map(|p| p["id"].as_u64()).collect();
        for id in old {
            self.finish25(id);
        }
        let id = next_id();
        self.x25.pending_pw.insert(id, (origin.clone(), user.clone(), pass));
        self.x25.prompts.push(json!({"id":id,"tab":sender,"kind":"password","origin":origin,"user":user,"update":same.is_some()}));
        self.show25();
        true
    }

    pub fn tick25(&mut self) {
        self.init25();
        // prompts of closed tabs are answered "cancel"
        let alive: HashSet<u64> = self.tabs.iter().map(|t| t.id).collect();
        let gone: Vec<u64> = self.x25.prompts.iter().filter(|p| !p["tab"].as_u64().is_some_and(|t| alive.contains(&t))).filter_map(|p| p["id"].as_u64()).collect();
        for id in gone {
            self.drop25(id);
        }
        if let Some(id) = self.x25.shown {
            // the pop-up was closed some other way (Escape, click outside): it waits
            if !self.route_is("prompt25") && self.app_panel.as_ref().is_none_or(|p| p.ready) {
                self.x25.shown = None;
                let kind = self.x25.prompts.iter().find(|p| p["id"].as_u64() == Some(id)).and_then(|p| p["kind"].as_str()).unwrap_or("").to_string();
                if matches!(kind.as_str(), "password" | "external") {
                    self.finish25(id);
                }
            }
        } else if self.app_panel.is_none() && self.x25.prompts.iter().any(|p| p["tab"].as_u64() == Some(self.active)) {
            self.show25();
        }
        if self.x25.revealed.as_ref().is_some_and(|r| r.2 <= Instant::now()) {
            self.x25.revealed = None;
            if self.route_is("passwords") {
                self.broadcast();
            }
        }
        if self.x25.update["status"] == "downloading" && self.route_is("about") {
            self.broadcast();
        }
    }

    pub fn action25(&mut self, action: &str, value: &Value) -> bool {
        match action {
            "tab-move" => {
                // exact place: before `before` (or at the end of its row)
                let id = value["id"].as_u64().unwrap_or(0);
                let before = value["before"].as_u64();
                if Some(id) == before {
                    return true;
                }
                if let Some(from) = self.tabs.iter().position(|t| t.id == id) {
                    let tab = self.tabs.remove(from);
                    let to = before.and_then(|b| self.tabs.iter().position(|t| t.id == b)).unwrap_or(self.tabs.len());
                    // pinned tabs stay in front of the others
                    let pinned = self.tabs.iter().take_while(|t| t.pinned).count();
                    let to = if tab.pinned { to.min(pinned) } else { to.max(pinned) };
                    self.tabs.insert(to, tab);
                    self.save_groups();
                }
                self.broadcast();
                true
            }
            "prompt25-answer" => {
                let id = value["id"].as_u64().unwrap_or(0);
                let ok = value["ok"].as_bool().unwrap_or(false);
                let Some(p) = self.x25.prompts.iter().find(|p| p["id"].as_u64() == Some(id)).cloned() else { return true };
                match p["kind"].as_str().unwrap_or("") {
                    "alert" | "confirm" | "prompt" | "leave" => {
                        if value["block"].as_bool() == Some(true) {
                            if let (Some(tab), Some(origin)) = (p["tab"].as_u64(), p["origin"].as_str()) {
                                self.x25.quiet.insert((tab, origin.to_string()));
                            }
                        }
                        let text: Option<String> = value["text"].as_str().map(|t| t.chars().take(2000).collect());
                        answer_dialog(id, ok, text.as_deref());
                    }
                    "auth" => {
                        let user = value["user"].as_str().unwrap_or("");
                        let pass = value["pass"].as_str().unwrap_or("");
                        answer_auth(id, ok.then_some((user, pass)));
                    }
                    "external" => {
                        if ok {
                            if value["remember"].as_bool() == Some(true) {
                                let key = format!("{} {}", p["origin"].as_str().unwrap_or(""), p["scheme"].as_str().unwrap_or(""));
                                let s = self.settings25();
                                if !s.external_allowed.contains(&key) {
                                    s.external_allowed.push(key);
                                }
                                self.save_settings25();
                            }
                            if !launch_external(p["uri"].as_str().unwrap_or("")) {
                                self.notice("Nie znaleziono aplikacji, która otworzy ten link.");
                            }
                        }
                    }
                    "password" => {
                        if let Some((origin, user, pass)) = self.x25.pending_pw.remove(&id) {
                            let mut vault = self.vault();
                            if value["never"].as_bool() == Some(true) {
                                if !vault.never.contains(&origin) {
                                    vault.never.push(origin);
                                }
                                self.save_vault(&vault);
                            } else if ok {
                                let user: String = value["user"].as_str().map(|u| u.trim().chars().take(200).collect()).unwrap_or(user);
                                if let Some(secret) = seal(&pass) {
                                    if let Some(l) = vault.logins.iter_mut().find(|l| l.origin == origin && l.user == user) {
                                        l.secret = secret;
                                        l.used = now_secs();
                                    } else {
                                        vault.logins.push(Login { id: uuid::Uuid::new_v4().simple().to_string(), origin, user, secret, created: now_secs(), used: now_secs() });
                                    }
                                    self.save_vault(&vault);
                                    self.notice("Hasło zapisane w Orbit");
                                }
                            }
                        }
                    }
                    _ => {}
                }
                self.finish25(id);
                true
            }
            "pw25-delete" => {
                let mut vault = self.vault();
                if let Some(id) = value.as_str() {
                    vault.logins.retain(|l| l.id != id);
                }
                if let Some(origin) = value["never"].as_str() {
                    vault.never.retain(|o| o != origin);
                }
                self.save_vault(&vault);
                self.broadcast();
                true
            }
            "pw25-copy" | "pw25-reveal" => {
                let vault = self.vault();
                let id = value.as_str().unwrap_or("");
                if let Some(l) = vault.logins.iter().find(|l| l.id == id) {
                    let field = if value.is_string() { open_secret(&l.secret) } else { None };
                    if action == "pw25-copy" {
                        if let Some(pass) = field {
                            if !real_clipboard() {
                                self.x25.test_clip = json!({"kind":"text","chars":pass.chars().count()});
                                self.notice("Skopiowano hasło");
                            } else if crate::features11::clipboard(&self.chrome, &pass).is_ok() {
                                self.notice("Skopiowano hasło");
                            }
                        }
                    } else {
                        let hide = self.x25.revealed.as_ref().is_some_and(|r| r.0 == id && r.2 > Instant::now());
                        self.x25.revealed = if hide { None } else { field.map(|p| (id.to_string(), p, Instant::now() + Duration::from_secs(30))) };
                    }
                }
                self.broadcast();
                true
            }
            "pw25-edit" => {
                let mut vault = self.vault();
                let id = value["id"].as_str().unwrap_or("");
                if let Some(l) = vault.logins.iter_mut().find(|l| l.id == id) {
                    if let Some(user) = value["user"].as_str() {
                        l.user = user.trim().chars().take(200).collect();
                    }
                    if let Some(pass) = value["pass"].as_str().filter(|p| !p.is_empty()) {
                        if let Some(secret) = seal(&pass.chars().take(500).collect::<String>()) {
                            l.secret = secret;
                        }
                    }
                }
                self.save_vault(&vault);
                self.broadcast();
                true
            }
            "pw25-clear" => {
                let mut vault = self.vault();
                vault.logins.clear();
                self.save_vault(&vault);
                self.broadcast();
                true
            }
            "x25-preferences" => {
                if let Some(on) = value["copyCaptures"].as_bool() {
                    self.settings25().copy_captures = on;
                }
                if value["externalClear"].as_bool() == Some(true) {
                    self.settings25().external_allowed.clear();
                }
                self.save_settings25();
                self.broadcast();
                true
            }
            "capture-copy" => {
                use base64::Engine as _;
                if let Some(data) = value["data"].as_str().and_then(|s| s.strip_prefix("data:image/png;base64,")) {
                    if data.len() <= 32 * 1024 * 1024 {
                        if let Ok(png) = base64::engine::general_purpose::STANDARD.decode(data) {
                            self.copy_capture25(&png, false);
                        }
                    }
                } else if let Some(png) = assets::image("capture-current") {
                    self.copy_capture25(&png, false);
                }
                self.broadcast();
                true
            }
            "update25-install" => {
                if self.incognito || !matches!(self.x25.update["status"].as_str(), None | Some("error")) && self.x25.update["status"] != Value::Null {
                    return true;
                }
                if !installed_copy() && std::env::var_os("ORBIT_TEST_UPDATE_INSTALLED").is_none() {
                    self.notice("Ta kopia Orbit nie była instalowana — pobierz instalator ze strony wydania.");
                    return true;
                }
                let release = self.experience.update.clone();
                let Some((url, size, digest)) = release.get("asset").and_then(|a| Some((a["url"].as_str()?.to_string(), a["size"].as_u64()?, a["digest"].as_str().map(str::to_string)))) else {
                    self.notice("To wydanie nie ma jeszcze instalatora. Spróbuj później.");
                    return true;
                };
                self.x25.update = json!({"status":"downloading","version":release["version"]});
                self.x25.update_progress.store(0, std::sync::atomic::Ordering::Relaxed);
                self.x25.update_size.store(size, std::sync::atomic::Ordering::Relaxed);
                let progress = self.x25.update_progress.clone();
                let proxy = self.proxy.clone();
                let version = release["version"].clone();
                std::thread::spawn(move || {
                    let result = match download(&url, size, digest.as_deref(), &progress) {
                        Ok(path) => json!({"status":"ready","path":path,"version":version}),
                        Err(e) => json!({"status":"error","error":e,"version":version}),
                    };
                    let _ = proxy.send_event(Event::Feature20("update25-done".into(), result));
                });
                self.broadcast();
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webview2_password_format() {
        use aes_gcm::{Aes256Gcm, KeyInit, aead::Aead};
        use base64::Engine as _;
        let dir = std::env::temp_dir().join(format!("orbit25-test-{}", uuid::Uuid::new_v4()));
        let profile = dir.join("EBWebView").join("OrbitWeb");
        std::fs::create_dir_all(&profile).unwrap();
        let key = [7u8; 32];
        let sealed = crate::features20::dpapi(&key, true).unwrap();
        let mut blob = b"DPAPI".to_vec();
        blob.extend(sealed);
        std::fs::write(dir.join("EBWebView").join("Local State"), json!({"os_crypt":{"encrypted_key":base64::engine::general_purpose::STANDARD.encode(blob)}}).to_string()).unwrap();
        let cipher = Aes256Gcm::new_from_slice(&key).unwrap();
        let nonce = [3u8; 12];
        let mut value = b"v10".to_vec();
        value.extend(nonce);
        value.extend(cipher.encrypt(aes_gcm::Nonce::from_slice(&nonce), b"sekret-123".as_ref()).unwrap());
        let conn = rusqlite::Connection::open(profile.join("Login Data")).unwrap();
        conn.execute_batch("CREATE TABLE logins (origin_url TEXT, username_value TEXT, password_value BLOB, blacklisted_by_user INTEGER);").unwrap();
        conn.execute("INSERT INTO logins VALUES (?1, ?2, ?3, 0)", rusqlite::params!["https://example.com/login", "ola", value]).unwrap();
        conn.execute("INSERT INTO logins VALUES (?1, '', x'00', 1)", rusqlite::params!["https://never.example/"]).unwrap();
        drop(conn);
        let found = webview2_passwords(&dir);
        assert_eq!(found, vec![("https://example.com".to_string(), "ola".to_string(), "sekret-123".to_string())]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn secrets_round_trip() {
        let s = seal("hasło ✓").unwrap();
        assert!(!s.contains("hasło"));
        assert_eq!(open_secret(&s).as_deref(), Some("hasło ✓"));
    }

    #[test]
    fn release_assets() {
        let release = json!({"assets":[
            {"name":"Orbit-Browser-QA-Setup.exe","browser_download_url":"https://github.com/tofikdeveloper/OrbitBrowser/releases/download/v9.0.0/Orbit-Browser-QA-Setup.exe","size":10},
            {"name":"Orbit-Browser-9.0.0-Setup.exe","browser_download_url":"https://evil.example/Orbit-Browser-9.0.0-Setup.exe","size":10},
            {"name":"Orbit-Browser-9.0.0-Setup.exe","browser_download_url":"https://github.com/tofikdeveloper/OrbitBrowser/releases/download/v9.0.0/Orbit-Browser-9.0.0-Setup.exe","size":12,"digest":"sha256:ABC"}
        ]});
        let (url, size, digest) = setup_asset(&release).unwrap();
        assert!(url.ends_with("v9.0.0/Orbit-Browser-9.0.0-Setup.exe"));
        assert_eq!((size, digest.as_deref()), (12, Some("abc")));
        assert!(setup_asset(&json!({"assets":[]})).is_none());
    }

    #[test]
    fn routes_that_switch_in_place() {
        assert!(seamless_route("settings") && seamless_route("menu") && seamless_route("history"));
        assert!(!seamless_route("prompt25") && !seamless_route("capture-select") && !seamless_route("omnibox"));
    }
}
