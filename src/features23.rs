//! Orbit 0.23: real full screen (videos and F11), Orbit's own page inspector
//! built on the DevTools protocol, and the everyday browser basics that were
//! still missing (stop, hard reload, back/forward history lists, bookmark all
//! tabs, bookmark export, startup choice, "ask where to save" downloads…).
use super::*;
use std::collections::HashSet;
use webview2_com::{
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, CallDevToolsProtocolMethodCompletedHandler, ContainsFullScreenElementChangedEventHandler,
    DevToolsProtocolEventReceivedEventHandler, Microsoft::Web::WebView2::Win32::*, PermissionRequestedEventHandler,
};
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    /// Permission requests waiting for the user's answer (deferred).
    static PERMS: RefCell<HashMap<u64, (ICoreWebView2PermissionRequestedEventArgs, ICoreWebView2Deferral)>> = RefCell::new(HashMap::new());
    static PERM_SEQ: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
const PERM_NAMES: [(COREWEBVIEW2_PERMISSION_KIND, &str); 11] = [
    (COREWEBVIEW2_PERMISSION_KIND_CAMERA, "camera"),
    (COREWEBVIEW2_PERMISSION_KIND_MICROPHONE, "microphone"),
    (COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION, "geolocation"),
    (COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS, "notifications"),
    (COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ, "clipboard"),
    (COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS, "downloads"),
    (COREWEBVIEW2_PERMISSION_KIND_FILE_READ_WRITE, "files"),
    (COREWEBVIEW2_PERMISSION_KIND_LOCAL_FONTS, "fonts"),
    (COREWEBVIEW2_PERMISSION_KIND_MIDI_SYSTEM_EXCLUSIVE_MESSAGES, "midi"),
    (COREWEBVIEW2_PERMISSION_KIND_WINDOW_MANAGEMENT, "windows"),
    (COREWEBVIEW2_PERMISSION_KIND_OTHER_SENSORS, "sensors"),
];

/// Answers a waiting permission request (allow / block / ask again later).
fn answer_permission(req: u64, state: COREWEBVIEW2_PERMISSION_STATE) {
    if let Some((args, deferral)) = PERMS.with(|m| m.borrow_mut().remove(&req)) {
        unsafe {
            // "ask later" blocks only this request; DEFAULT would show WebView2's own prompt
            if state == COREWEBVIEW2_PERMISSION_STATE_DEFAULT {
                if let Ok(a3) = windows::core::Interface::cast::<ICoreWebView2PermissionRequestedEventArgs3>(&args) {
                    let _ = a3.SetSavesInProfile(false);
                }
                let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY);
            } else {
                let _ = args.SetState(state);
            }
            let _ = deferral.Complete();
        }
    }
}

/// This process is an extra window of an already open profile.
pub fn secondary() -> bool {
    std::env::args().any(|a| a == "--window")
}

/// Schemes handed to other apps (mail, phone, Zoom, Steam…) instead of loading in a tab.
pub fn external_scheme(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once(':') else { return false };
    let scheme = scheme.to_ascii_lowercase();
    !rest.is_empty()
        && scheme.len() >= 2
        && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
        && !matches!(
            scheme.as_str(),
            "http" | "https" | "file" | "about" | "data" | "blob" | "javascript" | "vbscript" | "chrome" | "edge" | "orbit"
                | "view-source" | "ws" | "wss" | "filesystem" | "chrome-extension" | "devtools" | "ms-settings" | "search-ms"
                | "shell" | "ms-msdt" | "res" | "jar"
        )
}
use windows::core::{HSTRING, PWSTR};
pub use crate::features24::{internal_source, quiet_menu, splash_wanted};

/// Orbit Inspector webview (trusted OrbitUI page).
pub const DEV_ID: u64 = 2_000_023;
/// DevTools protocol domains the inspector may use.
const CDP_DOMAINS: [&str; 12] = [
    "DOM.", "CSS.", "Overlay.", "Runtime.", "Network.", "Page.", "Log.", "DOMStorage.", "Storage.", "Performance.", "Emulation.", "DOMDebugger.",
];

#[derive(Default)]
pub struct Extra23 {
    /// Tab whose page is showing an element (video) in full screen.
    html_fs: Option<u64>,
    /// The window was not full screen before the page asked for it.
    fs_restore: bool,
    /// Browser full screen (F11): only the page is visible.
    f11: bool,
    hint: Option<WebView>,
    hint_until: Option<Instant>,
    dev: Option<WebView>,
    /// Tabs with the Orbit inspector open.
    dev_tabs: HashSet<u64>,
    /// Tab the inspector is currently attached to.
    dev_tab: Option<u64>,
    dev_mode: String,
    dev_ready: bool,
    dev_sig: String,
    listening: HashSet<(u64, String)>,
    /// Back/forward list for the nav-history popup.
    nav: Option<Value>,
    nav_anchor: [f64; 4],
    startup_done: bool,
    was_maximized: bool,
    /// Permission prompts: {req, tab, origin, kind}.
    perms: Vec<Value>,
    perm_shown: Option<u64>,
    /// Last seen modification time of shared profile files (other windows).
    mtimes: RefCell<HashMap<String, Option<std::time::SystemTime>>>,
    sync_at: Option<Instant>,
    /// Last picture-in-picture result: on / off / none.
    pip: String,
}

impl Extra23 {
    pub fn dev_view(&self) -> Option<&WebView> {
        self.dev.as_ref()
    }
    pub fn hint_view(&self) -> Option<&WebView> {
        self.hint.as_ref()
    }
}

/// Page events Orbit needs from every tab: entering/leaving element full screen.
pub fn install(view: &WebView, id: u64, proxy: EventLoopProxy<Event>) {
    if id == 0 || id >= 1_000_000 {
        return;
    }
    crate::features24::quiet_internal_pages(view);
    let core = view.webview();
    unsafe {
        // remembers the element under the last right click for "Inspect"
        let _ = core.AddScriptToExecuteOnDocumentCreated(
            &HSTRING::from("addEventListener('contextmenu',e=>{try{Object.defineProperty(window,'__orbitCtx23',{value:e.composedPath()[0],configurable:true,writable:true,enumerable:false})}catch{}},true);"),
            &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_, _| Ok(()))),
        );
        let perm_proxy = proxy.clone();
        let _ = core.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                args.PermissionKind(&mut kind)?;
                let Some((_, name)) = PERM_NAMES.iter().find(|(k, _)| *k == kind) else { return Ok(()) };
                let mut raw = PWSTR::null();
                args.Uri(&mut raw)?;
                let uri = take(raw);
                let origin = url::Url::parse(&uri).ok().map(|u| u.origin().ascii_serialization()).unwrap_or_default();
                if origin.is_empty() || origin == "null" {
                    args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                    return Ok(());
                }
                let deferral = args.GetDeferral()?;
                let req = PERM_SEQ.with(|c| {
                    c.set(c.get() + 1);
                    c.get()
                });
                PERMS.with(|m| m.borrow_mut().insert(req, (args.clone(), deferral)));
                let _ = perm_proxy.send_event(Event::Feature20("perm23".into(), json!({"req":req,"tab":id,"origin":origin,"kind":name})));
                Ok(())
            })),
            &mut 0,
        );
        let _ = core.add_ContainsFullScreenElementChanged(
            &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |core, _| {
                if let Some(core) = core {
                    let mut on = windows::core::BOOL(0);
                    core.ContainsFullScreenElement(&mut on)?;
                    let _ = proxy.send_event(Event::Feature20("fs23".into(), json!({"id":id,"on":on.as_bool()})));
                }
                Ok(())
            })),
            &mut 0,
        );
    }
}

/// Calls a DevTools protocol method on a page and reports the JSON answer.
fn cdp(view: &WebView, method: &str, params: &str, done: impl FnOnce(Result<String, String>) + 'static) {
    let core = view.webview();
    let mut done = Some(done);
    unsafe {
        let _ = core.CallDevToolsProtocolMethod(
            &HSTRING::from(method),
            &HSTRING::from(params),
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |status, result| {
                if let Some(done) = done.take() {
                    done(match status {
                        Ok(()) => Ok(result),
                        Err(e) => Err(if result.is_empty() { e.message().to_string() } else { result }),
                    });
                }
                Ok(())
            })),
        );
    }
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

pub fn tr23(lang: &str, key: &str) -> &'static str {
    let (en, pl, es, ru, de) = match key {
        "f11" => ("Press F11 to exit full screen", "Naciśnij F11, aby zamknąć pełny ekran", "Pulsa F11 para salir de la pantalla completa", "Нажмите F11, чтобы выйти из полноэкранного режима", "Drücke F11, um den Vollbildmodus zu beenden"),
        "pip" => ("Picture in picture", "Obraz w obrazie", "Imagen en imagen", "Картинка в картинке", "Bild im Bild"),
        "inspect" => ("Inspect", "Zbadaj", "Inspeccionar", "Просмотреть код", "Untersuchen"),
        "esc" => ("Press Esc to exit full screen", "Naciśnij Esc, aby zamknąć pełny ekran", "Pulsa Esc para salir de la pantalla completa", "Нажмите Esc, чтобы выйти из полноэкранного режима", "Drücke Esc, um den Vollbildmodus zu beenden"),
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

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Bookmarks as a Netscape bookmark file (the format every browser imports).
pub fn bookmarks_html(bookmarks: &[Value]) -> String {
    #[derive(Default)]
    struct Folder {
        name: String,
        folders: Vec<Folder>,
        links: Vec<(String, String, i64)>,
    }
    fn folder_mut<'a>(root: &'a mut Folder, path: &[&str]) -> &'a mut Folder {
        let mut at = root;
        for part in path {
            let i = match at.folders.iter().position(|f| f.name == *part) {
                Some(i) => i,
                None => {
                    at.folders.push(Folder { name: (*part).to_string(), ..Default::default() });
                    at.folders.len() - 1
                }
            };
            at = &mut at.folders[i];
        }
        at
    }
    fn write(out: &mut String, f: &Folder, depth: usize, bar: bool) {
        let pad = "    ".repeat(depth);
        for sub in &f.folders {
            let toolbar = if bar && depth == 1 && sub.name == crate::features22::BAR_FOLDER { " PERSONAL_TOOLBAR_FOLDER=\"true\"" } else { "" };
            out.push_str(&format!("{pad}<DT><H3{toolbar}>{}</H3>\n{pad}<DL><p>\n", escape_html(&sub.name)));
            write(out, sub, depth + 1, bar);
            out.push_str(&format!("{pad}</DL><p>\n"));
        }
        for (url, title, added) in &f.links {
            out.push_str(&format!("{pad}<DT><A HREF=\"{}\" ADD_DATE=\"{}\">{}</A>\n", escape_html(url), added / 1000, escape_html(title)));
        }
    }
    let mut root = Folder::default();
    for b in bookmarks {
        let Some(url) = b["url"].as_str().filter(|u| web_url(u)) else { continue };
        let title = b["title"].as_str().unwrap_or(url).to_string();
        let folder = b["folder"].as_str().unwrap_or("");
        let path: Vec<&str> = if folder.is_empty() { vec![crate::features22::BAR_FOLDER] } else { folder.split('/').filter(|p| !p.is_empty()).collect() };
        folder_mut(&mut root, &path).links.push((url.to_string(), title, b["createdAt"].as_i64().unwrap_or(0)));
    }
    let mut out = String::from("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<!-- This is an automatically generated file. -->\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n");
    write(&mut out, &root, 1, true);
    out.push_str("</DL><p>\n");
    out
}

impl Engine {
    /// Only the page is on screen (element full screen or F11).
    pub fn immersive23(&self) -> bool {
        self.x23.f11 || (self.x23.html_fs == Some(self.active) && self.x23.html_fs.is_some())
    }

    pub fn dev_open23(&self) -> bool {
        self.x23.dev_tabs.contains(&self.active)
    }

    pub fn dev_view23(&self) -> Option<&WebView> {
        self.x23.dev.as_ref()
    }

    pub fn state23(&self) -> Value {
        json!({
            "fullscreen": self.immersive23(),
            "f11": self.x23.f11,
            "videoFullscreen": self.x23.html_fs.is_some(),
            "inspector": self.dev_open23(),
            "nav": self.x23.nav,
            "permission": self.x23.perms.iter().find(|p| p["tab"].as_u64() == Some(self.active)),
            "secondary": secondary(),
            "pip": self.x23.pip,
        })
    }

    /// Lays the active page over the whole window.
    pub fn layout_immersive23(&self) {
        let size = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
        for tab in &self.tabs {
            if let Some(view) = &tab.view {
                if tab.id == self.active {
                    let _ = view.set_bounds(Rect {
                        position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(),
                        size: wry::dpi::LogicalSize::new(size.width, size.height).into(),
                    });
                    let _ = view.set_visible(true);
                    native::front(view);
                } else {
                    let _ = view.set_visible(false);
                }
            }
        }
        if let Some(dev) = &self.x23.dev {
            let _ = dev.set_visible(false);
        }
        if let Some(hint) = &self.x23.hint {
            if self.x23.hint_until.is_some() {
                let w = 460.0_f64.min(size.width - 20.0);
                let _ = hint.set_bounds(Rect {
                    position: wry::dpi::LogicalPosition::new((size.width - w) / 2.0, 18.0).into(),
                    size: wry::dpi::LogicalSize::new(w, 52.0).into(),
                });
                native::front(hint);
            }
        }
    }

    fn show_hint23(&mut self, key: &str) {
        let text = tr23(&self.store.preferences.ui_language, key);
        if self.x23.hint.is_none() {
            let html = format!(
                "<!doctype html><meta charset=utf-8><style>html,body{{margin:0;background:transparent;overflow:hidden;height:100%}}body{{display:grid;place-items:center}}#t{{font:500 14px 'Segoe UI Variable Text','Segoe UI',sans-serif;color:#fff;background:#1d1f27e6;border:1px solid #ffffff26;padding:11px 20px;border-radius:999px;box-shadow:0 8px 28px #0006;animation:in .35s cubic-bezier(.16,.84,.24,1) both;white-space:nowrap}}@keyframes in{{from{{opacity:0;transform:translateY(-10px) scale(.96)}}}}#t.out{{transition:opacity .4s;opacity:0}}</style><div id=t>{}</div><script>window.hint23=(s)=>{{const t=document.getElementById('t');t.textContent=s;t.classList.remove('out');t.style.animation='none';void t.offsetWidth;t.style.animation='';}};window.fade23=()=>document.getElementById('t').classList.add('out');</script>",
                escape_html(text)
            );
            let built = WebViewBuilder::new_with_web_context(&mut self.context)
                .with_environment(self.chrome.environment())
                .with_profile_name("OrbitUI")
                .with_incognito(self.incognito)
                .with_transparent(true)
                .with_visible(false)
                .with_focused(false)
                .with_devtools(false)
                .with_html(html)
                .with_navigation_handler(|url| url.starts_with("data:") || url == "about:blank")
                .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
                .build_as_child(&self.window);
            if let Ok(view) = built {
                self.x23.hint = Some(view);
            }
        } else if let Some(hint) = &self.x23.hint {
            let _ = hint.evaluate_script(&format!("window.hint23?.({})", json!(text)));
        }
        if let Some(hint) = &self.x23.hint {
            let _ = hint.set_visible(true);
            self.x23.hint_until = Some(Instant::now() + Duration::from_millis(3200));
        }
    }

    fn hide_hint23(&mut self) {
        self.x23.hint_until = None;
        if let Some(hint) = &self.x23.hint {
            let _ = hint.set_visible(false);
        }
    }

    /// Borderless full screen. A maximized window is restored first: Windows
    /// keeps the maximized client offsets otherwise and the page ends up
    /// shifted/cropped instead of covering the monitor.
    fn fs_on23(&mut self) {
        self.x23.was_maximized = self.window.is_maximized();
        if self.x23.was_maximized {
            self.window.set_maximized(false);
        }
        self.window.set_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
    }

    fn fs_off23(&mut self) {
        self.window.set_fullscreen(None);
        if std::mem::take(&mut self.x23.was_maximized) {
            self.window.set_maximized(true);
        }
    }

    fn enter_html_fs23(&mut self, id: u64) {
        if self.x23.html_fs == Some(id) {
            return;
        }
        if id != self.active {
            return;
        }
        self.close_app();
        self.x23.html_fs = Some(id);
        self.x23.fs_restore = self.window.fullscreen().is_none();
        if self.x23.fs_restore {
            self.fs_on23();
        }
        self.show_hint23("esc");
        self.layout();
        self.broadcast();
    }

    fn leave_html_fs23(&mut self, tell_page: bool) {
        let Some(id) = self.x23.html_fs.take() else { return };
        if tell_page {
            if let Some(view) = self.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()) {
                let _ = view.evaluate_script("document.fullscreenElement&&document.exitFullscreen().catch(()=>{})");
            }
        }
        if self.x23.fs_restore && !self.x23.f11 {
            self.fs_off23();
        }
        self.x23.fs_restore = false;
        self.hide_hint23();
        self.layout();
        self.broadcast();
    }

    fn toggle_f11_23(&mut self) {
        if self.x23.html_fs.is_some() {
            self.leave_html_fs23(true);
            return;
        }
        if self.x23.f11 || self.window.fullscreen().is_some() {
            self.x23.f11 = false;
            self.fs_off23();
            self.hide_hint23();
        } else {
            self.close_app();
            self.x23.f11 = true;
            self.fs_on23();
            self.show_hint23("f11");
        }
        self.layout();
        self.broadcast();
    }

    /* ---------- Orbit Inspector ---------- */

    fn ensure_dev23(&mut self) -> bool {
        if self.x23.dev.is_some() {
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
            .with_visible(false)
            .with_devtools(false)
            .with_general_autofill_enabled(false)
            .with_permission_handler(|_| PermissionResponse::Deny)
            .with_navigation_handler(|url| trusted_origin(&url, false))
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_ipc_handler(move |request| {
                if request.body().len() <= 262_144 {
                    if let Ok(body) = serde_json::from_str::<Value>(request.body()) {
                        let _ = p.send_event(Event::Ipc(DEV_ID, request.uri().to_string(), body));
                    }
                }
            })
            .with_url("https://orbit.shell/panels/inspector")
            .build_as_child(&self.window);
        match view {
            Ok(view) => {
                capture14::background(&view, false, self.dark());
                self.x23.dev = Some(view);
                true
            }
            Err(_) => false,
        }
    }

    fn open_dev23(&mut self, mode: &str) {
        let Some(tab) = self.active_tab().filter(|t| t.view.is_some() && web_url(&t.url)) else {
            self.notice("Otwórz stronę internetową, aby ją zbadać.");
            return;
        };
        let id = tab.id;
        if !self.ensure_dev23() {
            return;
        }
        self.close_app();
        self.extra.inspector.remove(id);
        self.x23.dev_tabs.insert(id);
        self.x23.dev_mode = mode.to_string();
        self.x23.dev_tab = None;
        self.attach_dev23();
        self.layout();
        if let Some(dev) = &self.x23.dev {
            native::front(dev);
        }
        self.broadcast();
    }

    fn close_dev23(&mut self, id: u64) {
        if self.x23.dev_tabs.remove(&id) {
            if let Some(view) = self.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()) {
                cdp(view, "Overlay.hideHighlight", "{}", |_| {});
                cdp(view, "Overlay.setInspectMode", "{\"mode\":\"none\",\"highlightConfig\":{}}", |_| {});
                cdp(view, "Emulation.clearDeviceMetricsOverride", "{}", |_| {});
                cdp(view, "Emulation.setTouchEmulationEnabled", "{\"enabled\":false}", |_| {});
                cdp(view, "Emulation.setEmulatedMedia", "{\"media\":\"\",\"features\":[]}", |_| {});
                cdp(view, "Network.setCacheDisabled", "{\"cacheDisabled\":false}", |_| {});
            }
        }
        if self.x23.dev_tab == Some(id) {
            self.x23.dev_tab = None;
            if let Some(dev) = &self.x23.dev {
                Self::eval_safe(dev, "window.__orbitInspector23?.({type:'detach'});");
            }
        }
    }

    /// Points the inspector at the active tab when it changed.
    fn attach_dev23(&mut self) {
        if !self.x23.dev_ready || !self.dev_open23() || self.x23.dev_tab == Some(self.active) {
            return;
        }
        let Some(tab) = self.active_tab() else { return };
        let msg = json!({"type":"attach","tab":tab.id,"url":tab.url,"title":tab.title,"mode":self.x23.dev_mode});
        self.x23.dev_tab = Some(self.active);
        self.x23.dev_mode = String::new();
        if let Some(dev) = &self.x23.dev {
            Self::eval_safe(dev, &format!("window.__orbitInspector23?.({msg});"));
        }
    }

    pub fn layout_dev23(&self) {
        let Some(dev) = &self.x23.dev else { return };
        let width = self.inspector_width15();
        if !self.dev_open23() || width <= 0.0 || self.immersive23() {
            let _ = dev.set_visible(false);
            return;
        }
        let size = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
        let edge = self.download_edge();
        let x = size.width - width + 6.0;
        let y = self.height() + edge + 38.0;
        let w = (width - 6.0 - edge).max(1.0);
        let h = (size.height - self.height() - 38.0 - self.shelf_height() - 2.0 * edge).max(1.0);
        let _ = dev.set_bounds(Rect {
            position: wry::dpi::LogicalPosition::new(x, y).into(),
            size: wry::dpi::LogicalSize::new(w, h).into(),
        });
        let _ = dev.set_visible(true);
    }

    /// DevTools protocol bridge, only for the inspector page.
    pub fn cdp_ipc23(&mut self, kind: &str, value: &Value) {
        let Some(tab) = self.x23.dev_tab else { return };
        let Some(view) = self.tabs.iter().find(|t| t.id == tab).and_then(|t| t.view.as_ref()) else { return };
        match kind {
            "cdp23" => {
                let method = value["method"].as_str().unwrap_or("");
                let req = value["req"].clone();
                if !CDP_DOMAINS.iter().any(|d| method.starts_with(d)) || method.len() > 80 {
                    let _ = self.proxy.send_event(Event::Feature20("cdp23-r".into(), json!({"tab":tab,"req":req,"error":"blocked"})));
                    return;
                }
                let params = if value["params"].is_object() { value["params"].to_string() } else { "{}".into() };
                let proxy = self.proxy.clone();
                cdp(view, method, &params, move |r| {
                    let msg = match r {
                        Ok(text) => json!({"tab":tab,"req":req,"result":serde_json::from_str::<Value>(&text).unwrap_or(Value::Null)}),
                        Err(e) => json!({"tab":tab,"req":req,"error":e}),
                    };
                    let _ = proxy.send_event(Event::Feature20("cdp23-r".into(), msg));
                });
            }
            "cdp23-listen" => {
                let names: Vec<String> = value["events"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
                for name in names.into_iter().take(60) {
                    if !CDP_DOMAINS.iter().any(|d| name.starts_with(d)) || !self.x23.listening.insert((tab, name.clone())) {
                        continue;
                    }
                    let proxy = self.proxy.clone();
                    let event = name.clone();
                    unsafe {
                        if let Ok(receiver) = view.webview().GetDevToolsProtocolEventReceiver(&HSTRING::from(name.as_str())) {
                            let _ = receiver.add_DevToolsProtocolEventReceived(
                                &DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
                                    if let Some(args) = args {
                                        let mut raw = PWSTR::null();
                                        args.ParameterObjectAsJson(&mut raw)?;
                                        let params = take(raw);
                                        if params.len() <= 2_000_000 {
                                            let _ = proxy.send_event(Event::Feature20(
                                                "cdp23-e".into(),
                                                json!({"tab":tab,"method":event,"params":serde_json::from_str::<Value>(&params).unwrap_or(Value::Null)}),
                                            ));
                                        }
                                    }
                                    Ok(())
                                })),
                                &mut 0,
                            );
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn show_permission23(&mut self) {
        let Some(req) = self.x23.perms.iter().find(|p| p["tab"].as_u64() == Some(self.active)).and_then(|p| p["req"].as_u64()) else { return };
        if self.x23.perm_shown == Some(req) && self.route_is("permission23") {
            self.broadcast();
            return;
        }
        if self.app_panel.as_ref().is_some_and(|p| p.ready && !popup_route(&p.route)) || crate::page30::full_page_open() {
            return; // a full page (settings…) is open: ask when it closes
        }
        self.x23.perm_shown = Some(req);
        self.open_app("orbit://permission23", false);
        self.broadcast();
    }

    fn answer23(&mut self, req: u64, state: COREWEBVIEW2_PERMISSION_STATE) {
        answer_permission(req, state);
        self.x23.perms.retain(|p| p["req"].as_u64() != Some(req));
        if self.x23.perm_shown == Some(req) {
            self.x23.perm_shown = None;
            if self.route_is("permission23") {
                self.close_app();
            }
        }
        if self.x23.perms.iter().any(|p| p["tab"].as_u64() == Some(self.active)) {
            self.show_permission23();
        }
    }

    /// Opens another Orbit window for this profile (a separate process sharing the profile).
    pub fn new_window23(&mut self, url: Option<&str>) {
        if self.incognito {
            self.open_private(url);
            return;
        }
        let Ok(exe) = std::env::current_exe() else { return };
        let mut command = std::process::Command::new(exe);
        command.arg("--window");
        let profile = profiles::selected();
        if profile != "default" {
            command.arg(format!("--profile={profile}"));
        }
        if let Some(url) = url.filter(|u| (web_url(u) && !native_internal(u)) || local_file(u)) {
            command.arg(url);
        }
        if command.spawn().is_err() {
            self.notice("Nie udało się otworzyć nowego okna.");
        }
    }

    /// Profile files changed by another Orbit window are read again.
    fn sync23(&mut self) {
        if self.incognito || self.x23.sync_at.is_some_and(|t| t.elapsed() < Duration::from_millis(900)) {
            return;
        }
        self.x23.sync_at = Some(Instant::now());
        let mut changed = Vec::new();
        for name in ["preferences", "bookmarks", "history", "downloads"] {
            let time = std::fs::metadata(self.store.dir.join(format!("{name}.json"))).and_then(|m| m.modified()).ok();
            let mut seen = self.x23.mtimes.borrow_mut();
            match seen.get(name) {
                None => {
                    seen.insert(name.into(), time);
                }
                Some(old) if *old != time => {
                    seen.insert(name.into(), time);
                    changed.push(name);
                }
                _ => {}
            }
        }
        if changed.is_empty() {
            return;
        }
        let fresh = Store::read(self.store.dir.clone());
        for name in &changed {
            match *name {
                "preferences" => self.store.preferences = fresh.preferences.clone(),
                "bookmarks" => self.store.bookmarks = fresh.bookmarks.clone(),
                "history" => self.store.history = fresh.history.clone(),
                _ => self.store.downloads = fresh.downloads.clone(),
            }
        }
        if changed.contains(&"preferences") {
            self.apply_preferences();
        }
        self.broadcast();
    }

    /// Our own saves must not look like changes from another window.
    pub fn saved23(&self, name: &str) {
        if matches!(name, "preferences" | "bookmarks" | "history" | "downloads") {
            let time = std::fs::metadata(self.store.dir.join(format!("{name}.json"))).and_then(|m| m.modified()).ok();
            self.x23.mtimes.borrow_mut().insert(name.into(), time);
        }
    }

    pub fn event23(&mut self, kind: &str, value: Value) {
        match kind {
            "fs23" => {
                let id = value["id"].as_u64().unwrap_or(0);
                if value["on"] == true {
                    self.enter_html_fs23(id);
                } else if self.x23.html_fs == Some(id) {
                    self.leave_html_fs23(false);
                }
            }
            "perm23" => {
                let tab = value["tab"].as_u64().unwrap_or(0);
                if self.incognito && value["kind"] == "notifications" {
                    answer_permission(value["req"].as_u64().unwrap_or(0), COREWEBVIEW2_PERMISSION_STATE_DENY);
                    return;
                }
                if !self.tabs.iter().any(|t| t.id == tab) {
                    answer_permission(value["req"].as_u64().unwrap_or(0), COREWEBVIEW2_PERMISSION_STATE_DEFAULT);
                    return;
                }
                if self.x23.perms.len() >= 40 {
                    answer_permission(value["req"].as_u64().unwrap_or(0), COREWEBVIEW2_PERMISSION_STATE_DEFAULT);
                    return;
                }
                self.x23.perms.push(value);
                self.show_permission23();
            }
            "pip23-r" => {
                self.x23.pip = value.as_str().unwrap_or("").to_string();
                if value == "none" {
                    self.notice("Na tej stronie nie ma filmu do obrazu w obrazie.");
                }
            }
            "cdp23-r" | "cdp23-e" => {
                if value["tab"].as_u64() != self.x23.dev_tab {
                    return;
                }
                if let Some(dev) = &self.x23.dev {
                    let kind = if kind == "cdp23-r" { "result" } else { "event" };
                    let mut msg = value;
                    msg["type"] = json!(kind);
                    Self::eval_safe(dev, &format!("window.__orbitInspector23?.({msg});"));
                }
            }
            "nav23-r" => {
                if value["tab"].as_u64() != Some(self.active) {
                    return;
                }
                let r = &value["result"];
                let current = r["currentIndex"].as_i64().unwrap_or(0).max(0) as usize;
                let entries: Vec<Value> = r["entries"].as_array().cloned().unwrap_or_default();
                let back = value["dir"] == "back";
                let mut list: Vec<Value> = if back {
                    entries.iter().take(current).rev().cloned().collect()
                } else {
                    entries.iter().skip(current + 1).cloned().collect()
                };
                list.retain(|e| e["url"].as_str().is_some_and(|u| web_url(u)));
                list.truncate(15);
                if list.is_empty() {
                    return;
                }
                let items: Vec<Value> = list
                    .iter()
                    .map(|e| json!({"id":e["id"],"url":e["url"],"title":e["title"].as_str().filter(|t| !t.is_empty()).unwrap_or(e["url"].as_str().unwrap_or(""))}))
                    .collect();
                self.x23.nav = Some(json!({"dir":value["dir"],"items":items}));
                if self.menus30() && crate::frame30::active() {
                    let nav = self.x23.nav.clone().unwrap_or_default();
                    self.nav_menu30(&nav);
                } else {
                    self.open_app("orbit://nav-history", false);
                }
            }
            _ => {}
        }
    }

    pub fn tick23(&mut self) {
        self.sync23();
        // permission prompts: closed popup = "ask again later"; closed tabs answer nothing
        let alive: HashSet<u64> = self.tabs.iter().map(|t| t.id).collect();
        let gone: Vec<u64> = self.x23.perms.iter().filter(|p| !p["tab"].as_u64().is_some_and(|t| alive.contains(&t))).filter_map(|p| p["req"].as_u64()).collect();
        for req in gone {
            self.answer23(req, COREWEBVIEW2_PERMISSION_STATE_DEFAULT);
        }
        if let Some(req) = self.x23.perm_shown {
            if !self.route_is("permission23") && self.app_panel.as_ref().is_none_or(|p| p.ready) {
                self.x23.perm_shown = None;
                if self.x23.perms.iter().any(|p| p["req"].as_u64() == Some(req) && p["tab"].as_u64() == Some(self.active)) {
                    self.answer23(req, COREWEBVIEW2_PERMISSION_STATE_DEFAULT);
                }
            }
        } else if self.x23.perms.iter().any(|p| p["tab"].as_u64() == Some(self.active)) && self.app_panel.is_none() && crate::page30::route_open().is_none() && !crate::page30::full_page_open() {
            self.show_permission23();
        }
        native::ASK_DOWNLOAD.store(self.store.preferences.ask_download, std::sync::atomic::Ordering::Relaxed);
        if let Some(until) = self.x23.hint_until {
            if Instant::now() >= until {
                self.hide_hint23();
            } else if until.saturating_duration_since(Instant::now()) < Duration::from_millis(450) {
                if let Some(hint) = &self.x23.hint {
                    let _ = hint.evaluate_script("window.fade23?.()");
                }
            }
        }
        if let Some(id) = self.x23.html_fs {
            if id != self.active || !self.tabs.iter().any(|t| t.id == id) || self.window.fullscreen().is_none() {
                self.leave_html_fs23(true);
            }
        }
        if self.x23.f11 && self.window.fullscreen().is_none() {
            self.x23.f11 = false;
            self.layout();
            self.broadcast();
        }
        self.x23.dev_tabs.retain(|id| self.tabs.iter().any(|t| t.id == *id && t.view.is_some()));
        let alive: HashSet<u64> = self.tabs.iter().filter(|t| t.view.is_some()).map(|t| t.id).collect();
        self.x23.listening.retain(|(t, _)| alive.contains(t));
        if self.dev_open23() && self.x23.dev_tab != Some(self.active) {
            self.attach_dev23();
            self.layout();
            if let Some(dev) = &self.x23.dev {
                native::front(dev);
            }
        } else if !self.dev_open23() && self.x23.dev_tab.is_some_and(|t| !self.x23.dev_tabs.contains(&t)) {
            self.x23.dev_tab = None;
        }
        // keep the inspector's language and theme in step with the browser
        if let Some(dev) = &self.x23.dev {
            let sig = format!("{}{}{}", self.store.preferences.ui_language, self.dark(), self.store.preferences.accent);
            if sig != self.x23.dev_sig {
                self.x23.dev_sig = sig;
                let script = format!("window.__orbitEvent?.('state',{});", self.panel_state("inspector"));
                Self::eval_safe(dev, &script);
            }
        }
        if !self.x23.startup_done && self.ready {
            self.x23.startup_done = true;
            if self.x18.session_offer.is_some() {
                match self.store.preferences.startup.as_str() {
                    "restore" => self.action("session-restore", Value::Null),
                    "newtab" => self.action("session-dismiss", Value::Null),
                    _ => {}
                }
            }
        }
    }

    pub fn layout23(&self, route: &str, w: f64, _h: f64) -> Option<(f64, f64, f64, f64)> {
        if route == "permission23" {
            let width = 380.0_f64.min(w - 16.0);
            return Some(((self.rail() + 96.0).min(w - width - 8.0).max(8.0), self.height() + 2.0, width, 176.0));
        }
        if route != "nav-history" {
            return None;
        }
        let n = self.x23.nav.as_ref().and_then(|n| n["items"].as_array().map(Vec::len)).unwrap_or(1) as f64;
        let [ax, ay, _, ah] = self.x23.nav_anchor;
        let width = 340.0_f64.min(w - 16.0);
        let x = ax.clamp(8.0, (w - width - 8.0).max(8.0));
        Some((x, ay + ah + 4.0, width, (n * 36.0 + 18.0).min(560.0)))
    }

    fn export_bookmarks23(&mut self) {
        let html = bookmarks_html(&self.store.bookmarks);
        let target = if let Ok(dir) = std::env::var("ORBIT_TEST_DOWNLOAD_DIR") {
            let _ = std::fs::create_dir_all(&dir);
            Some(PathBuf::from(dir).join("Orbit-bookmarks.html"))
        } else {
            let suggested = dirs_documents().join("Zakładki Orbit.html");
            native::save_html(&self.chrome, &suggested)
        };
        let Some(path) = target else { return };
        match std::fs::write(&path, html) {
            Ok(()) => self.notice("Wyeksportowano zakładki do pliku HTML."),
            Err(_) => self.notice("Nie udało się zapisać pliku z zakładkami."),
        }
    }

    pub fn action23(&mut self, action: &str, value: &Value) -> bool {
        match action {
            "fullscreen" => self.toggle_f11_23(),
            "perm23-answer" => {
                let req = value["req"].as_u64().unwrap_or(0);
                let state = match value["state"].as_str() {
                    Some("allow") => COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                    Some("deny") => COREWEBVIEW2_PERMISSION_STATE_DENY,
                    _ => COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
                };
                self.answer23(req, state);
                return true;
            }
            "pip23" => {
                if let Some(view) = self.active_tab().and_then(|t| t.view.as_ref()) {
                    let script = "(async()=>{const c=window.__orbitCtx23;const v=(c&&c.closest&&c.closest('video'))||[...document.querySelectorAll('video')].find(v=>!v.paused)||document.querySelector('video');if(!v)return 'none';if(document.pictureInPictureElement===v){await document.exitPictureInPicture();return 'off'}v.disablePictureInPicture=false;await v.requestPictureInPicture();return 'on'})()";
                    let params = json!({"expression":script,"userGesture":true,"awaitPromise":true,"returnByValue":true}).to_string();
                    let proxy = self.proxy.clone();
                    cdp(view, "Runtime.evaluate", &params, move |r| {
                        let value = r.ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).map(|v| v["result"]["value"].clone()).unwrap_or(Value::Null);
                        let _ = proxy.send_event(Event::Feature20("pip23-r".into(), value));
                    });
                }
                return true;
            }
            "new-window" => {
                self.new_window23(value.as_str());
                return true;
            }
            "tab-command" if value["command"] == "window" => {
                let id = value["id"].as_u64().unwrap_or(self.context_tab);
                let Some(url) = self.tabs.iter().find(|t| t.id == id).map(|t| t.url.clone()) else { return true };
                self.close_app();
                self.new_window23(Some(&url));
                if (web_url(&url) && !native_internal(&url)) || local_file(&url) {
                    self.close_tab(id);
                }
            }
            "open-file" => {
                let picked = std::env::var_os("ORBIT_TEST_OPEN_FILE").map(PathBuf::from).or_else(|| extensions::pick_file(&self.chrome, "Otwórz plik"));
                let Some(url) = picked.and_then(|p| url::Url::from_file_path(p).ok()) else { return true };
                let url = url.to_string();
                if self.active_tab().is_some_and(|t| web_url(&t.url) || local_file(&t.url)) {
                    self.new_tab(url);
                } else {
                    self.navigate(&url);
                }
            }
            "stop" | "stop-esc" => {
                if action == "stop-esc" && self.x23.html_fs.is_some() {
                    self.leave_html_fs23(true);
                    return true;
                }
                if let Some(tab) = self.active_tab().filter(|t| t.loading) {
                    if let Some(view) = &tab.view {
                        unsafe {
                            let _ = view.webview().Stop();
                        }
                    }
                } else if action == "stop-esc" && self.immersive23() && self.x23.html_fs.is_none() {
                    // Esc does not leave F11 (like other browsers): show how to.
                    self.show_hint23("f11");
                    self.layout();
                }
                return true;
            }
            "reload-hard" => {
                let frozen = self.active_tab().is_none_or(|t| t.frozen || t.view.is_none());
                if frozen {
                    return false;
                }
                if let Some(view) = self.active_tab().and_then(|t| t.view.as_ref()) {
                    cdp(view, "Page.reload", "{\"ignoreCache\":true}", |_| {});
                }
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == self.active) {
                    tab.loading = true;
                }
            }
            "nav23" => {
                if self.menus30() {
                    self.nav_anchor30(value);
                }
                if let Some(r) = value["rect"].as_array() {
                    let k = self.css23();
                    let n = |i: usize| r.get(i).and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 10_000.0) * k;
                    self.x23.nav_anchor = [n(0), n(1), n(2), n(3)];
                }
                let dir = if value["dir"] == "forward" { "forward" } else { "back" };
                let tab = self.active;
                if let Some(view) = self.active_tab().and_then(|t| t.view.as_ref()) {
                    let proxy = self.proxy.clone();
                    cdp(view, "Page.getNavigationHistory", "{}", move |r| {
                        if let Ok(text) = r {
                            let result = serde_json::from_str::<Value>(&text).unwrap_or(Value::Null);
                            let _ = proxy.send_event(Event::Feature20("nav23-r".into(), json!({"tab":tab,"dir":dir,"result":result})));
                        }
                    });
                }
                return true;
            }
            "nav23-go" => {
                self.close_app();
                if let (Some(id), Some(view)) = (value.as_i64(), self.active_tab().and_then(|t| t.view.as_ref())) {
                    cdp(view, "Page.navigateToHistoryEntry", &json!({"entryId":id}).to_string(), |_| {});
                }
            }
            "tab-move-left" | "tab-move-right" => {
                let command = if action == "tab-move-left" { "move-left" } else { "move-right" };
                self.tab_command(&json!({"id":self.active,"command":command}));
                return true;
            }
            "bookmark-all" => {
                if self.incognito {
                    return true;
                }
                let tabs: Vec<(String, String)> = self.tabs.iter().filter(|t| web_url(&t.url)).map(|t| (t.url.clone(), t.title.clone())).collect();
                if tabs.is_empty() {
                    self.notice("Nie ma otwartych stron do zapisania.");
                    return true;
                }
                let base = format!("Zapisane karty ({})", tabs.len());
                let mut name = base.clone();
                let mut n = 2;
                while self.store.bookmarks.iter().any(|b| b["folder"].as_str().is_some_and(|f| f == format!("{}/{name}", features22::BAR_FOLDER))) {
                    name = format!("{base} {n}");
                    n += 1;
                }
                let folder = format!("{}/{name}", features22::BAR_FOLDER);
                for (url, title) in tabs {
                    if self.store.bookmarks.len() >= 5000 {
                        break;
                    }
                    self.store.bookmarks.push(json!({"url":url,"title":if title.is_empty() {url.clone()} else {title},"folder":folder,"createdAt":now()}));
                }
                self.save("bookmarks", &self.store.bookmarks);
                self.notice("Dodano wszystkie karty do nowego folderu na pasku zakładek.");
            }
            "bookmarks-export" => self.export_bookmarks23(),
            "devtools" => {
                if self.dev_open23() {
                    let id = self.active;
                    self.close_dev23(id);
                } else {
                    self.open_dev23("elements");
                }
            }
            "devtools-console" => self.open_dev23("console"),
            "inspector23-ready" => {
                self.x23.dev_ready = true;
                self.x23.dev_tab = None;
                self.attach_dev23();
                return true;
            }
            "inspect23" => {
                if self.dev_open23() {
                    if let Some(dev) = &self.x23.dev {
                        Self::eval_safe(dev, "window.__orbitInspector23?.({type:'mode',mode:'context'});");
                    }
                } else {
                    self.open_dev23("context");
                }
            }
            "inspect-element" => {
                if self.dev_open23() {
                    if let Some(dev) = &self.x23.dev {
                        Self::eval_safe(dev, "window.__orbitInspector23?.({type:'mode',mode:'inspect'});");
                    }
                    self.layout();
                    return true;
                }
                self.open_dev23("inspect");
            }
            "devtools-close" => {
                let id = self.active;
                self.close_dev23(id);
                return false; // devtools15 also closes the native dock, if any
            }
            "devtools-edge" => {
                let id = self.active;
                self.close_dev23(id);
                self.layout();
                return self.action15("devtools", &Value::Null);
            }
            _ => return false,
        }
        self.layout();
        self.broadcast();
        true
    }
}

fn dirs_documents() -> PathBuf {
    std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("Documents")).unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn external_schemes_and_local_files() {
        assert!(external_scheme("mailto:a@b.c"));
        assert!(external_scheme("tel:+48123"));
        assert!(external_scheme("zoommtg://zoom.us/join"));
        for bad in ["javascript:alert(1)", "data:text/html,x", "https://a.b", "file:///C:/x", "ms-settings:privacy", "about:blank", "c:"] {
            assert!(!external_scheme(bad), "{bad}");
        }
        assert_eq!(model::file_url("C:\\Users\\a b\\x.pdf").as_deref(), Some("file:///C:/Users/a%20b/x.pdf"));
        assert_eq!(model::file_url("\"C:/x.html\"").as_deref(), Some("file:///C:/x.html"));
        assert!(model::file_url("https://a.b").is_none());
        assert_eq!(model::resolve("C:\\x.html", "google").as_deref(), Some("file:///C:/x.html"));
        assert!(model::local_file("file:///C:/x.html") && !model::local_file("https://a.b"));
    }
    #[test]
    fn bookmark_export_keeps_folders_and_escapes() {
        let html = bookmarks_html(&[
            json!({"url":"https://a.example/","title":"A <b>","folder":"Pasek zakładek","createdAt":2000}),
            json!({"url":"https://b.example/?x=1&y=2","title":"B","folder":"Pasek zakładek/Gry"}),
            json!({"url":"javascript:alert(1)","title":"bad","folder":""}),
        ]);
        assert!(html.contains("PERSONAL_TOOLBAR_FOLDER=\"true\">Pasek zakładek</H3>"));
        assert!(html.contains("<H3>Gry</H3>"));
        assert!(html.contains("A &lt;b&gt;"));
        assert!(html.contains("x=1&amp;y=2"));
        assert!(!html.contains("javascript:"));
    }
}
