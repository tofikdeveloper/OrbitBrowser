#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod assets;
mod capture13;
mod capture14;
mod devrail30;
mod devtools15;
mod drawer30;
mod experience16;
mod extensions;
mod favicons;
mod features11;
mod features12;
mod features13;
mod features17;
mod features18;
mod features19;
mod features20;
mod features21;
mod features22;
mod features23;
mod features24;
mod features25;
mod features26;
mod features27;
mod answers28;
mod features28;
mod features29;
mod frame30;
mod menu30;
mod suggest30;
mod panel30;
mod search30;
mod bookmark30;
mod downloads30;
mod history30;
mod bookmarks30;
mod settings30;
mod newtab30;
mod backdrop30;
mod bar30;
mod page30;
mod rail30;
mod notice30;
mod pick30;
mod shell30;
mod shelf30;
mod pages30;
mod gestures13;
mod groups15;
mod imports;
mod memory15;
mod model;
mod native;
mod panels;
mod private;
mod profiles;
mod protection;
mod resources;
mod store;
mod tabs;
mod themes15;
use model::*;
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    window::{Theme, Window, WindowId},
};
use wry::{
    MemoryUsageLevel, NewWindowResponse, PermissionResponse, Rect, WebContext, WebView,
    WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows,
};

#[derive(Debug)]
pub enum Event {
    Ipc(u64, String, Value),
    Update16(Value),
    Shortcut(String),
    ShortcutValue(String, Value),
    Feature18(String, Value),
    Feature19(String, Value),
    Feature20(String, Value),
    Source(u64, String),
    Loading(u64, String),
    Title(u64, String),
    Completed(u64, String, bool),
    Refresh,
    CaptureReady(u64, Result<Vec<u8>, String>),
    CaptureLayer(u64, usize, Result<Vec<u8>, String>),
    CaptureSuspended(u64, u64, bool),
    CaptureShortcut(u64),
    TranslationReady(u64, String, String),
    FaviconNative(u64, String, Vec<u8>),
    FaviconFetched(String, Vec<u8>),
    YouTubeStats(u64, String, Value),
    PrivateClosed(bool),
    KnownContext(u64, u64, String, String),
    PerfStep(usize),
    PerfClose(usize),
    Extensions(Value),
    ExtensionDone(Option<String>),
    ExtensionAdded(String, PathBuf),
    ExtensionPopupReady(String),
    ContentFocus(u64),
    DevToolsContext(u64),
    ExtensionFailed(String),
    StorePackage(std::result::Result<PathBuf, String>),
    Crashed(u64),
    Open(String),
    Download(Value),
    DownloadProgress(String, Value),
    Suspended(u64, bool),
    SuspendReady(u64, String, bool),
    DiscardChecked(u64, String, bool, bool),
    Captured(u64, String, bool, Result<Vec<u8>, String>),
    FreezeChecked(u64, String, bool),
}
struct Tab {
    id: u64,
    title: String,
    url: String,
    loading: bool,
    error: Option<String>,
    view: Option<WebView>,
    allow_internal: Rc<Cell<bool>>,
    last_active: Instant,
    sleeping: bool,
    suspend_pending: bool,
    discarded: bool,
    protected: bool,
    form_protected: bool,
    manual_sleep: bool,
    frozen: bool,
    thawing: bool,
    freeze_pending: bool,
    thumbnail: bool,
    capture_pending: bool,
    favicon: Option<String>,
    pinned: bool,
    muted: bool,
    group: Option<u64>,
}
struct SocialPanel {
    id: String,
    service_id: u64,
    title: String,
    url: String,
    initial_url: String,
    view: WebView,
    loading: bool,
    error: Option<String>,
}
struct AppPanel {
    route: String,
    drawer: bool,
    view: WebView,
    ready: bool,
    foreign: Option<WebView>,
    foreign_ready: bool,
    extension_id: Option<String>,
}
const APP_PANEL_ID: u64 = 2_000_000;
struct Engine {
    window: Window,
    incognito: bool,
    bookmark_editor: Option<Value>,
    known_context: Option<Value>,
    known_generation: u64,
    known_pending: bool,
    known_feedback: Option<String>,
    panel_opened: Option<(String, Instant)>,
    panel_timings: Vec<Value>,
    extension_surface: Option<WebView>,
    extension_origin: Rc<RefCell<String>>,
    chrome: WebView,
    context: WebContext,
    tabs: Vec<Tab>,
    active: u64,
    next: u64,
    store: Store,
    proxy: EventLoopProxy<Event>,
    operations: native::Operations,
    closed: bool,
    monitor: resources::Monitor,
    last_sample: Instant,
    last_site_work: Instant,
    discard_pending: bool,
    social_panels: Vec<SocialPanel>,
    active_social: Option<String>,
    social_width: f64,
    next_social_id: u64,
    app_panel: Option<AppPanel>,
    idle_panel: Option<AppPanel>,
    tab_anchor: (f64, f64),
    resize_drag: Option<tabs::ResizeDrag>,
    context_tab: u64,
    closed_tabs: Vec<String>,
    extensions: extensions::Manager,
    imports: imports::Manager,
    protection: protection::Shared,
    profiles: profiles::Manager,
    favicons: favicons::Manager,
    document_scripts: HashMap<u64, protection::InitScript>,
    download_shelf: bool,
    ready: bool,
    extra: features13::Extra,
    experience: experience16::Experience,
    x18: features18::Extra18,
    x19: features19::Extra19,
    x20: features20::Extra20,
    x21: features21::Extra21,
    x22: features22::Extra22,
    x23: features23::Extra23,
    x24: features24::Extra24,
    x25: features25::Extra25,
    x26: features26::Extra26,
    x27: features27::Extra27,
    x28: features28::Extra28,
    x29: features29::Extra29,
}
const SAFE_JS: &str = "window.top===window&&location.origin==='https://orbit.shell'&&(location.pathname==='/index.html'||location.pathname.startsWith('/panels/'))";
fn popup_route(route: &str) -> bool {
    matches!(
        route,
        "protection"
            | "bookmark-folder"
            | "bookmark-menu"
            | "nav-history"
            | "permission23"
            | "prompt25"
            | "tab-search"
            | "devkit"
            | "address-menu"
            | "profile-menu"
            | "group-edit"
            | "group-list"
            | "split-picker"
            | "translate"
            | "capture-toast"
            | "capture-select"
            | "bookmark-edit"
            | "menu"
            | "extension-menu"
            | "extension-popup"
            | "appearance"
            | "extension-heading"
            | "tab-preview"
            | "tab-context"
            | "omnibox"
            | "qr"
            | "site-info"
            | "autofill-pick"
            | "peek"
            | "mixer"
    )
}
impl Engine {
    fn new(window: Window, store: Store, proxy: EventLoopProxy<Event>) -> wry::Result<Self> {
        let incognito = private::enabled();
        if let Ok(image) = image::load_from_memory(include_bytes!("../ui/icon.png")) {
            let rgba = image.into_rgba8();
            let (w, h) = rgba.dimensions();
            if let Ok(icon) = winit::window::Icon::from_rgba(rgba.into_raw(), w, h) {
                window.set_window_icon(Some(icon));
            }
        }
        let initial_dark = incognito
            || store.preferences.theme == "dark"
            || (store.preferences.theme == "system" && window.theme() == Some(Theme::Dark));
        let initial_paint = format!(
            "(()=>{{const apply=()=>{{if(!document.documentElement)return false;Object.assign(document.documentElement.dataset,{{theme:{},accent:{},browserColor:{},browserTheme:{},incognito:{}}});return true;}};if(!apply()){{const o=new MutationObserver(()=>{{if(apply())o.disconnect();}});o.observe(document,{{childList:true,subtree:true}});}}}})();",
            json!(if initial_dark { "dark" } else { "light" }),
            json!(store.preferences.accent),
            json!(store.preferences.browser_color),
            json!(store.preferences.browser_theme),
            json!(incognito.to_string())
        );
        let locale_paint = experience16::paint(&store.preferences);
        let monitor = resources::Monitor::new();
        let protection = protection::Protection::new(store.preferences.clone());
        let mut context = WebContext::new(Some(store.dir.join("WebView2-Orbit")));
        let p = proxy.clone();
        let chrome = WebViewBuilder::new_with_web_context(&mut context)
            .with_https_scheme(true)
            .with_additional_browser_args(format!("--autoplay-policy=document-user-activation-required --disable-features=msEdgeSidebarV2,SpareRendererForSitePerProcess,BackForwardCache --lang={}{}",experience16::locale(&store.preferences.ui_language),features29::gpu_args(store.preferences.hardware_acceleration)))
            .with_browser_extensions_enabled(!incognito)
            .with_profile_name("OrbitUI")
            .with_incognito(incognito)
            .with_background_color(if incognito {(0,0,0,255)}else if initial_dark{(29,30,34,255)}else{(248,248,249,255)})
            .with_initialization_script(if incognito {assets::PRIVATE_PAINT}else{&initial_paint})
            .with_initialization_script(&locale_paint)
            .with_custom_protocol("orbit".into(), assets::response)
            .with_initialization_script(assets::BRIDGE)
            .with_visible(true)
            .with_devtools(false)
            .with_general_autofill_enabled(false)
            .with_navigation_handler(|url| trusted_origin(&url, true))
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_permission_handler(|_| PermissionResponse::Deny)
            .with_ipc_handler(move |request| {
                if request.body().len() <= 32*1024*1024 {
                    if let Ok(body) = serde_json::from_str::<Value>(request.body()) {
                        if request.body().len()>65536 && body["type"]!="capture-save" && body["type"]!="capture-commit" {return;}
                        let _ = p.send_event(Event::Ipc(0, request.uri().to_string(), body));
                    }
                }
            })
            .with_url("orbit://shell/index.html")
            .build_as_child(&window)?;
        features23::quiet_menu(&chrome);
        if incognito && !native::in_private(&chrome) {
            return Err(std::io::Error::other("WebView2 nie uruchomił trybu InPrivate.").into());
        }
        let operations = Rc::new(RefCell::new(HashMap::new()));
        let _ = native::install(&chrome, 0, proxy.clone(), operations.clone());
        let extensions = if incognito {
            extensions::Manager::default()
        } else {
            extensions::Manager::load(&store.dir)
        };
        let profiles = profiles::Manager::new(incognito);
        let favicons = favicons::Manager::new(&store.dir, !incognito);
        let mut engine = Self {
            window,
            incognito,
            bookmark_editor: None,
            known_context: None,
            known_generation: 0,
            known_pending: false,
            known_feedback: None,
            panel_opened: None,
            panel_timings: vec![],
            extension_surface: None,
            extension_origin: Rc::new(RefCell::new(String::new())),
            chrome,
            context,
            tabs: Vec::new(),
            active: 0,
            next: 0,
            store,
            proxy,
            operations,
            closed: false,
            monitor,
            last_sample: Instant::now() - Duration::from_secs(5),
            last_site_work: Instant::now() - Duration::from_secs(2),
            discard_pending: false,
            social_panels: Vec::new(),
            active_social: None,
            social_width: 380.0,
            next_social_id: 1_000_000,
            app_panel: None,
            idle_panel: None,
            tab_anchor: (0.0, 44.0),
            resize_drag: None,
            context_tab: 0,
            closed_tabs: Vec::new(),
            extensions,
            imports: imports::Manager::default(),
            protection,
            profiles,
            favicons,
            document_scripts: HashMap::new(),
            download_shelf: false,
            ready: true,
            extra: features13::Extra::default(),
            experience: experience16::Experience::default(),
            x18: features18::Extra18::default(),
            x19: features19::Extra19::default(),
            x20: features20::Extra20::default(),
            x21: features21::Extra21::default(),
            x22: features22::Extra22::default(),
            x23: features23::Extra23::default(),
            x24: features24::Extra24::default(),
            x25: features25::Extra25::default(),
            x26: features26::Extra26::default(),
            x27: features27::Extra27::default(),
            x28: features28::Extra28::default(),
            x29: features29::Extra29::default(),
        };
        if let Ok(bytes) = std::fs::read(engine.store.dir.join("wallpaper.jpg")) {
            if bytes.len() <= 4_000_000 {
                assets::put_image("wallpaper".into(), bytes);
            }
        }
        engine.update_profile_title();
        engine.ensure_favicons();
        engine.new_tab("orbit://newtab".into());
        engine.load_groups();
        engine.init18();
        engine.init19();
        engine.init20();
        engine.init21();
        engine.started29();
        engine.frame_sync30();
        engine.open_app(
            if incognito {
                "orbit://menu"
            } else {
                "orbit://settings"
            },
            false,
        );
        if !incognito && !engine.store.preferences.setup_complete {
            engine.open_app("orbit://welcome", false);
        } else {
            engine.close_app();
        }
        engine.experience.booted = true;
        engine.layout();
        engine.apply_preferences();
        if !incognito {
            if engine.extensions.has_known_extensions()
                || !engine.store.preferences.pinned_extensions.is_empty()
            {
                engine.warm_extension_surface();
                engine.prepare_extensions();
                engine.extensions.list(engine.proxy.clone());
            }
        }
        if std::env::var_os("ORBIT_TEST_PANEL_BENCHMARK").is_some() {
            let p = engine.proxy.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(1600));
                let _ = p.send_event(Event::PerfStep(0));
            });
        }
        Ok(engine)
    }
    fn height(&self) -> f64 {
        self.base_height()
            + if self.split_shown20().is_some() {
                32.0
            } else {
                0.0
            }
    }
    fn base_height(&self) -> f64 {
        self.metrics16()["chrome"].as_f64().unwrap_or(124.) * self.css23()
    }
    fn rail(&self) -> f64 {
        self.css23() * ((if self.store.preferences.sidebar_visible {
            self.metrics16()["rail"].as_f64().unwrap_or(56.)
        } else {
            0.
        }) + if self.store.preferences.tabs_layout == "vertical" {
            216.
        } else {
            0.
        })
    }
    fn panel_width(&self) -> f64 {
        if self.active_social.is_some() {
            self.social_width.min(
                (self.window.inner_size().width as f64 / self.window.scale_factor()
                    - self.rail()
                    - 320.0)
                    .max(300.0),
            )
        } else {
            0.0
        }
    }
    fn dark(&self) -> bool {
        self.store.preferences.theme == "dark"
            || (self.store.preferences.theme == "system"
                && self.window.theme() == Some(Theme::Dark))
    }
    fn active_tab(&self) -> Option<&Tab> {
        self.tabs.iter().find(|tab| tab.id == self.active)
    }
    fn view(&self, id: u64) -> Option<&WebView> {
        if id == APP_PANEL_ID {
            self.app_panel
                .as_ref()
                .or(self.idle_panel.as_ref())
                .map(|p| &p.view)
        } else if id == 0 {
            Some(&self.chrome)
        } else if id == features22::OMNI_ID {
            self.omni_view22()
        } else if id == features28::ACH_ID {
            self.toast_view28()
        } else if id == features23::DEV_ID {
            self.dev_view23()
        } else {
            self.social_panels
                .iter()
                .find(|p| p.service_id == id)
                .map(|p| &p.view)
                .or_else(|| {
                    self.tabs
                        .iter()
                        .find(|t| t.id == id)
                        .and_then(|t| t.view.as_ref())
                })
        }
    }
    fn state(&self) -> Value {
        self.state_for("all")
    }
    fn state_for(&self, scope: &str) -> Value {
        let bookmarks: Vec<&Value> = match scope {
            "all" | "bookmarks" => self.store.bookmarks.iter().collect(),
            "shell" => self
                .store
                .bookmarks
                .iter()
                .filter(|b| {
                    b["folder"]
                        .as_str()
                        .is_none_or(|f| f.is_empty() || f == "Pasek zakładek")
                })
                .take(30)
                .collect(),
            _ => Vec::new(),
        };
        let history: &[Value] = if matches!(scope, "all" | "history") {
            &self.store.history
        } else {
            &[]
        };
        let view = self.active_tab().and_then(|t| t.view.as_ref());
        let mut result = json!({"experience":self.experience_state16(),"tools":self.extra.state(),"tabs":self.tabs.iter().map(|t|json!({"id":t.id,"title":t.title,"url":t.url,"loading":t.loading,"error":t.error,"sleeping":t.sleeping,"discarded":t.discarded,"protected":t.protected,"formProtected":t.form_protected,"frozen":t.frozen,"thawing":t.thawing,"freezePending":t.freeze_pending,"capturePending":t.capture_pending,"favicon":t.favicon,"thumbnail":t.thumbnail,"pinned":t.pinned,"muted":t.muted,"group":t.group})).collect::<Vec<_>>(),
            "profiles":self.profiles.state(),"favicons":self.favicons.state(),"bookmarkEditor":self.bookmark_editor,"known":{"pending":self.known_pending,"context":self.known_context,"feedback":self.known_feedback},"incognito":self.incognito,"nativePrivate":native::in_private(&self.chrome),"contextTab":self.context_tab,"canRestoreTab":!self.closed_tabs.is_empty(),"activeId":self.active,"bookmarks":bookmarks,"history":history,"downloads":self.store.downloads,"preferences":self.store.preferences,
            "ready":self.ready,"downloadShelf":self.download_shelf,"downloading":self.operations.borrow().len()>0,"protection":self.protection.borrow().state(self.active,self.active_tab().map(|t|t.url.as_str()).unwrap_or("")),"appPanel":self.app_panel.as_ref().map(|p|json!({"route":p.route,"drawer":p.drawer,"width":self.app_width(),"ready":p.ready,"foreignReady":p.foreign_ready,"extensionId":p.extension_id})),"extensions":self.extensions.state(),"import":self.imports.state(),"zoom":view.and_then(|v|unsafe{let mut z=1.0;v.controller().ZoomFactor(&mut z).ok().map(|_|(z*100.0).round() as u32)}).unwrap_or(self.store.preferences.zoom as u32),"resources":{"sample":self.monitor.sample,"cpu":self.monitor.cpu,"ram":self.monitor.ram},"social":{"activeId":self.active_social,"width":self.panel_width()/self.css23(),"panels":self.social_panels.iter().map(|p|json!({"id":p.id,"title":p.title,"url":p.url,"loading":p.loading,"error":p.error})).collect::<Vec<_>>()},
            "dark":self.dark(),"maximized":self.window.is_maximized(),"canGoBack":view.and_then(|v|v.can_go_back().ok()).unwrap_or(false),"canGoForward":view.and_then(|v|v.can_go_forward().ok()).unwrap_or(false),
            "versions":{"orbit":env!("CARGO_PKG_VERSION"),"rust":option_env!("ORBIT_RUSTC").unwrap_or("Rust"),"chromium":wry::webview_version().unwrap_or_default(),"backend":"Rust + wry + WebView2"}});
        result["x18"] = self.state18();
        result["x19"] = self.state19();
        result["x20"] = self.state20();
        result["x21"] = self.state21();
        result["x22"] = self.state22();
        result["x23"] = self.state23();
        result["x24"] = self.state24();
        result["x25"] = self.state25();
        result["x27"] = self.state27();
        result["x28"] = self.state28(scope);
        result["x29"] = self.state29(scope);
        result["tools"]["split"] = json!(self.split_shown20());
        if matches!(scope, "themes" | "all") && !self.incognito {
            result["themes"] =
                json!({"items":themes15::catalog(),"undo":self.extra.theme_previous.is_some()});
        }
        self.redact_streamer(&mut result);
        result
    }
    fn eval_safe(view: &WebView, script: &str) {
        let _ = view.evaluate_script(&format!("if({SAFE_JS}){{{script}}}"));
    }
    fn shell_state(&self) -> Value {
        let mut state = self.state_for("shell");
        state["history"] = json!([]);
        state["bookmarked"] = json!(
            self.active_tab().is_some_and(|t| self
                .store
                .bookmarks
                .iter()
                .any(|b| b["url"] == t.url))
        );
        if let Some(bookmarks) = state["bookmarks"].as_array_mut() {
            bookmarks.retain(|b| {
                b["folder"]
                    .as_str()
                    .is_none_or(|f| f.is_empty() || f == "Pasek zakładek")
            });
            bookmarks.truncate(30);
        }
        state["bar22"] = self.bar22();
        state["omni30"] = json!(self.omni_open22());
        if let Some(items) = state["extensions"]["items"].as_array_mut() {
            items.retain(|e| {
                e["id"].as_str().is_some_and(|id| {
                    self.store
                        .preferences
                        .pinned_extensions
                        .iter()
                        .any(|p| p == id)
                })
            });
        }
        state
    }
    /// The folders the bookmark editor suggests: the two built-in ones, then
    /// every folder in use (at most 100).
    pub(crate) fn bookmark_folders(&self) -> Vec<String> {
        let mut folders = vec![
            "Pasek zakładek".to_string(),
            "Pozostałe zakładki".to_string(),
        ];
        for row in &self.store.bookmarks {
            if let Some(folder) = row["folder"]
                .as_str()
                .filter(|s| !s.is_empty() && s.len() <= 320)
            {
                if !folders.iter().any(|f| f == folder) {
                    folders.push(folder.into());
                    if folders.len() >= 100 {
                        break;
                    }
                }
            }
        }
        folders.truncate(100);
        folders
    }
    fn panel_state(&self, route: &str) -> Value {
        let mut state = self.state_for(route);
        if route == "bookmark-edit" {
            state["bookmarkFolders"] = json!(self.bookmark_folders());
        }
        if route != "history" {
            state["history"] = json!([]);
        }
        self.panel_state18(route, &mut state);
        self.panel_state19(route, &mut state);
        self.panel_state20(route, &mut state);
        self.panel_state25(route, &mut state);
        self.panel_state26(route, &mut state);
        if route != "bookmarks" {
            state["bookmarks"] = json!([]);
        }
        if !matches!(
            route,
            "extensions" | "extension-menu" | "extension-heading" | "extension-popup"
        ) {
            state["extensions"]["items"] = json!([]);
        }
        state
    }
    fn broadcast(&self) {
        let state = self.shell_state();
        self.frame_state30(&state);
        menu30::sync(&state);
        search30::sync(&state);
        downloads30::sync(&state);
        if history30::is_open() {
            // the shell state leaves the history out
            history30::sync(&self.state_for("history"));
        }
        if bookmarks30::is_open() {
            // the shell state carries only the bookmarks bar
            bookmarks30::sync(&self.state_for("bookmarks"));
        }
        if settings30::is_open() {
            settings30::sync(&state, frame30::accent_of(&self.store.preferences.accent));
        }
        if newtab30::is_shown() {
            newtab30::sync(&state, frame30::accent_of(&self.store.preferences.accent));
        }
        self.layout_newtab30();
        self.sync_page30();
        self.cards_sync30();
        let script = format!("window.__orbitEvent?.('state',{state});");
        Self::eval_safe(&self.chrome, &script);
        if let Some(view) = self
            .active_tab()
            .and_then(|t| t.view.as_ref())
            .filter(|_| !self.extra.capture.selecting)
        {
            native::ambient(
                view,
                !self.operations.borrow().is_empty(),
                self.store.preferences.animations,
            );
        }
        if let Some(panel) = &self.app_panel {
            let script = format!(
                "window.__orbitEvent?.('state',{});",
                self.panel_state(&panel.route)
            );
            let _ = panel.view.set_visible(self.ready && panel.ready);
            if let Some(foreign) = &panel.foreign {
                let _ = foreign.set_visible(self.ready);
            }
            Self::eval_safe(&panel.view, &script);
            if panel.ready {
                if let Some(foreign) = &panel.foreign {
                    native::front(foreign);
                }
                native::front(&panel.view);
                if let Some(peek) = &self.x20.peek {
                    native::front(&peek.view);
                }
                self.omni_front22();
                self.layout_toast28();
                if panel.foreign_ready {
                    if let Some(foreign) = &panel.foreign {
                        native::front(foreign);
                    }
                }
            }
        }
        for tab in &self.tabs {
            if tab.url.starts_with("orbit://") && !tab.sleeping && !tab.suspend_pending {
                if let Some(view) = &tab.view {
                    Self::eval_safe(view, &script);
                }
            }
        }
    }
    fn notice(&self, text: &str) {
        let script = format!("window.__orbitEvent?.('notice',{});", json!(text));
        if self.menus30() && crate::frame30::active() {
            // Orbit 0.29: the notice is a native window, not the shell's #toast
            let scale = (self.window.scale_factor() * self.css23()) as f32;
            crate::notice30::show(self.root30(), text, scale, self.dark() || self.incognito, crate::frame30::accent_of(&self.store.preferences.accent));
            if let Some(dir) = std::env::var_os("ORBIT_TEST_DATA") {
                let _ = std::fs::write(std::path::PathBuf::from(dir).join("notice30.json"), json!({"text": text, "hwnd": crate::notice30::hwnd()}).to_string());
            }
        } else {
            Self::eval_safe(&self.chrome, &script);
        }
        if let Some(view) = self.active_tab().and_then(|t| t.view.as_ref()) {
            Self::eval_safe(view, &script);
        }
    }
    fn save(&self, name: &str, value: &impl serde::Serialize) {
        if self.incognito {
            return;
        }
        // an extra window shares only the core profile files with the main one
        if features23::secondary() && !matches!(name, "preferences" | "bookmarks" | "history" | "downloads") {
            return;
        }
        if self.store.save(name, value).is_err() {
            self.notice("Nie udało się zapisać danych. Sprawdź wolne miejsce na dysku.");
        }
        self.saved23(name);
    }
    fn app_width(&self) -> f64 {
        if self.app_panel.as_ref().is_some_and(|p| p.drawer) {
            (self.window.inner_size().width as f64 / self.window.scale_factor()
                - self.rail()
                - 300.0)
                .clamp(
                    280.0,
                    if self
                        .app_panel
                        .as_ref()
                        .is_some_and(|p| p.route == "control")
                    {
                        460.0
                    } else {
                        360.0
                    },
                )
        } else {
            0.0
        }
    }
    fn shelf_height(&self) -> f64 {
        if self.download_shelf { 76.0 } else { 0.0 }
    }
    fn download_edge(&self) -> f64 {
        if self.window.is_maximized() || self.window.fullscreen().is_some() {
            0.0
        } else {
            4.0
        }
    }
    /// Where Orbit's panel for `route` goes (logical pixels in the window).
    pub(crate) fn app_rect(&self, route: &str, drawer: bool, foreign: bool, foreign_ready: bool) -> (f64, f64, f64, f64) {
        let edge = self.download_edge();
        let shelf = self.shelf_height();
        let logical = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
        let popup = popup_route(route);
        let appearance = route == "appearance";
        let tab_popup = matches!(
            route,
            "tab-preview" | "tab-context" | "group-list"
        );
        let welcome = route == "welcome";
        let width = if welcome {
            logical.width - 8.0
        } else if route == "capture-toast" {
            228.0
        } else if tab_popup {
            288.0
        } else if appearance {
            380.0
        } else if foreign {
            400.0
        } else if popup {
            360.0
        } else if drawer {
            self.app_width()
        } else {
            logical.width - self.rail() - edge
        };
        let x = if welcome {
            4.0
        } else if route == "capture-toast" {
            (logical.width - self.inspector_width15() - 244.0).max(self.rail())
        } else if tab_popup {
            self.tab_anchor
                .0
                .clamp(4.0, (logical.width - width - 4.0).max(4.0))
        } else if popup {
            (logical.width
                - self.inspector_width15()
                - width
                - if appearance { edge } else { 14.0 })
            .max(self.rail())
        } else {
            self.rail()
        };
        let y = if welcome {
            44.0
        } else if route == "capture-toast" {
            (logical.height - shelf - 190.0).max(self.height())
        } else if tab_popup {
            self.tab_anchor
                .1
                .min((logical.height - 440.0).max(44.0))
                .max(40.0)
        } else {
            self.height()
                + if popup {
                    if appearance { 0.0 } else { 8.0 }
                } else {
                    44.0
                }
        };
        let preferred = if welcome {
            (logical.height - 48.0).max(1.0)
        } else if route == "capture-toast" {
            174.0
        } else if route == "tab-preview" {
            262.0
        } else if route == "group-list" {
            (110.0
                + self
                    .tabs
                    .iter()
                    .filter(|t| t.group == self.extra.preview_group)
                    .count() as f64
                    * 42.0)
                .clamp(160.0, 450.0)
        } else if route == "tab-context" {
            445.0
        } else if route == "bookmark-edit" {
            370.0
        } else if route == "profile-menu" {
            (180.0 + self.profiles.rows.len() as f64 * 64.0).clamp(300.0, 560.0)
        } else if route == "menu" {
            590.0
        } else if route == "extension-menu" {
            let count = self.extensions.rows.as_array().map(Vec::len).unwrap_or(0);
            if count == 0 {
                390.0
            } else {
                (145.0 + count as f64 * 70.0).min(560.0)
            }
        } else {
            560.0
        };
        let height = if foreign {
            if foreign_ready {
                40.0
            } else {
                (logical.height - y - shelf - 12.0).clamp(180.0, 600.0)
            }
        } else if appearance {
            (logical.height - y - shelf - edge).max(1.0)
        } else if popup {
            (logical.height - y - shelf - 12.0).min(preferred).max(1.0)
        } else {
            (logical.height - y - shelf - edge).max(1.0)
        };
        if route == "capture-select" {
            let r = self.extra.capture.rect;
            (r[0], r[1], r[2], r[3])
        } else if let Some(bounds) = self.layout29(route, logical.width, logical.height).or_else(|| self.layout28(route, logical.width, logical.height)).or_else(|| self.layout25(route, logical.width, logical.height)).or_else(|| self.layout23(route, logical.width, logical.height)).or_else(|| self.layout22(route, logical.width, logical.height)).or_else(|| self.layout20(route, logical.width, logical.height)).or_else(|| self.layout19(route, logical.width, logical.height)).or_else(|| self.layout18(route, logical.width, logical.height)) {
            bounds
        } else {
            (x, y, width, height)
        }
    }
    fn layout(&self) {
        let edge = self.download_edge();
        let shelf = self.shelf_height();
        let size = self.window.inner_size();
        let scale = self.window.scale_factor();
        let logical = size.to_logical::<f64>(scale);
        let _ = self.chrome.set_bounds(Rect {
            position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(),
            size: wry::dpi::LogicalSize::new(logical.width, logical.height).into(),
        });
        self.layout_pages();
        self.layout_frame30();
        self.layout_downloads30();
        self.layout_history30();
        self.layout_bookmarks30();
        self.layout_settings30();
        self.layout_newtab30();
        self.layout_page30();
        self.layout_inspector15();
        if let Some(panel) = &self.app_panel {
            let (x, y, width, height) = self.app_rect(&panel.route, panel.drawer, panel.foreign.is_some(), panel.foreign_ready);
            capture14::background(&panel.view, popup_route(&panel.route), self.dark());
            let _ = panel.view.set_bounds(Rect {
                position: wry::dpi::LogicalPosition::new(x, y).into(),
                size: wry::dpi::LogicalSize::new(width, height).into(),
            });
            if let Some(view) = &panel.foreign {
                let _ = view.set_bounds(Rect {
                    position: wry::dpi::LogicalPosition::new(x, y + 40.0).into(),
                    size: wry::dpi::LogicalSize::new(
                        width,
                        (logical.height - y - 52.0 - shelf).clamp(180.0, 560.0),
                    )
                    .into(),
                });
            }
        }
        for panel in &self.social_panels {
            if self.active_social.as_deref() == Some(&panel.id) {
                let _ = panel.view.set_bounds(Rect {
                    position: wry::dpi::LogicalPosition::new(
                        self.rail() + edge,
                        self.height()
                            + if panel.id.starts_with("known-") {
                                100.0
                            } else {
                                48.0
                            }
                            + edge,
                    )
                    .into(),
                    size: wry::dpi::LogicalSize::new(
                        (self.panel_width() - 2.0 * edge - 6.0).max(1.0),
                        (logical.height
                            - self.height()
                            - if panel.id.starts_with("known-") {
                                100.0 + self.known_footer()
                            } else {
                                48.0
                            }
                            - shelf
                            - 2.0 * edge)
                            .max(1.0),
                    )
                    .into(),
                });
            }
        }
        self.layout_peek20();
        self.layout_omni22();
        self.layout_toast28();
        self.layout_dev23();
        self.layout24();
        if self.immersive23() {
            self.layout_immersive23();
        }
        self.shell_now30();
    }
    fn build_view(&mut self, id: u64) -> wry::Result<WebView> {
        self.build_view_inner(id).inspect(|view| {
            features20::install_image_menu(view, self.proxy.clone(), self.store.preferences.ui_language.clone());
            self.install21(view, id);
            features22::install_page_menu(view, self.proxy.clone(), self.store.preferences.ui_language.clone());
            features23::install(view, id, self.proxy.clone());
            features25::install(view, id, self.proxy.clone(), self.incognito);
        })
    }
    fn build_view_inner(&mut self, id: u64) -> wry::Result<WebView> {
        let tab = self.tabs.iter().find(|t| t.id == id).unwrap();
        let initial = native_url(&tab.url);
        let allow = tab.allow_internal.clone();
        let source_internal = Rc::new(Cell::new(native_internal(&initial)));
        let p = self.proxy.clone();
        let p2 = self.proxy.clone();
        let p3 = self.proxy.clone();
        let p4 = self.proxy.clone();
        let background = if self.dark() {
            (23, 27, 36, 255)
        } else {
            (248, 249, 252, 255)
        };
        let page_options = self.page_options_script();
        let view = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_environment(self.chrome.environment())
            .with_initialization_script(&page_options)
            .with_initialization_script(&protection::youtube_script(&self.store.preferences))
            .with_initialization_script(features22::STORE_SCRIPT)
            .with_profile_name("OrbitWeb")
            .with_incognito(self.incognito)
            .with_hotkeys_zoom(true)
            .with_browser_extensions_enabled(!self.incognito)
            .with_https_scheme(true)
            .with_custom_protocol("orbit".into(), assets::response)
            .with_initialization_script(assets::BRIDGE)
            .with_visible(false)
            .with_devtools(true)
            .with_general_autofill_enabled(false)
            .with_autoplay(false)
            .with_permission_handler(|_| PermissionResponse::Deny)
            .with_ipc_handler(move |request| {
                if request.body().len() <= 65536 {
                    if let Ok(body) = serde_json::from_str(request.body()) {
                        let _ = p.send_event(Event::Ipc(id, request.uri().to_string(), body));
                    }
                }
            })
            .with_navigation_handler(move |url| {
                let internal = native_internal(&url);
                let explicit = allow.replace(false);
                if internal {
                    if !trusted_origin(&url, false) || (!explicit && !source_internal.get()) {
                        return false;
                    }
                } else if !web_url(&url) && !local_file(&url) {
                    // mailto:, tel:, zoommtg:… — WebView2 asks before opening the app
                    return features23::external_scheme(&url);
                }
                if !internal && web_url(&url) && features29::lookalike(&url).is_some() && !url::Url::parse(&url).ok().and_then(|u| u.host_str().map(features29::host_allowed)).unwrap_or(false) {
                    let _ = p2.send_event(Event::Feature20("phish29".into(), json!({"id": id, "url": url})));
                    return false;
                }
                source_internal.set(internal);
                let _ = p2.send_event(Event::Loading(id, url));
                true
            })
            .with_document_title_changed_handler(move |title| {
                let _ = p3.send_event(Event::Title(id, title));
            })
            .with_new_window_req_handler(move |url, _| {
                if web_url(&url) && !native_internal(&url) {
                    let _ = p4.send_event(Event::Open(url));
                }
                NewWindowResponse::Deny
            })
            .with_background_color(background)
            .build_as_child(&self.window)?;
        let _ = view.zoom(self.store.preferences.zoom as f64 / 100.0);
        let _ = native::install(&view, id, self.proxy.clone(), self.operations.clone());
        if self.incognito && !native::in_private(&view) {
            return Err(std::io::Error::other("WebView2 nie uruchomił prywatnej karty.").into());
        }
        native::mute(
            &view,
            self.tabs
                .iter()
                .find(|t| t.id == id)
                .is_some_and(|t| t.muted),
        );
        protection::install(&view, id, self.protection.clone(), self.proxy.clone())?;
        if !self.incognito {
            self.extensions.bind(&view);
            self.extensions.list(self.proxy.clone());
        }
        favicons::install(&view, id, self.proxy.clone());
        let config = protection::InitScript::default();
        config.update(&view, self.document_script());
        self.document_scripts.insert(id, config);
        let _ = view.set_theme(self.website_theme16());
        view.load_url(&initial)?;
        Ok(view)
    }
    fn new_tab(&mut self, url: String) {
        if let Some(address) = resolve(&url, &self.store.preferences.search_engine) {
            if self.is_app_route(&address) {
                self.open_app(&address, false);
                return;
            }
        }
        self.close_app();
        self.next += 1;
        let id = self.next;
        let url =
            resolve(&url, &self.store.preferences.search_engine).unwrap_or("orbit://newtab".into());
        self.tabs.push(Tab {
            id,
            title: title_for(&url),
            url,
            loading: true,
            error: None,
            view: None,
            allow_internal: Rc::new(Cell::new(true)),
            last_active: Instant::now(),
            sleeping: false,
            suspend_pending: false,
            discarded: false,
            protected: false,
            form_protected: false,
            manual_sleep: false,
            thawing: false,
            frozen: false,
            freeze_pending: false,
            thumbnail: false,
            capture_pending: false,
            favicon: None,
            pinned: false,
            muted: false,
            group: None,
        });
        self.play_sound16("open");
        self.new_tab28();
        self.select(id);
    }
    fn select(&mut self, id: u64) {
        if !self.tabs.iter().any(|t| t.id == id) {
            return;
        }
        if id != self.active {
            self.capture_tab(self.active, false);
            self.begin_slide28(self.active, id);
        }
        if let Some(old) = self.tabs.iter_mut().find(|t| t.id == self.active) {
            old.last_active = Instant::now();
            if let Some(view) = &old.view {
                if !self.store.preferences.pip_keep_playing {
                    let _=view.evaluate_script("if(document.pictureInPictureElement){document.exitPictureInPicture().catch(()=>{});}if(window.documentPictureInPicture?.window){window.documentPictureInPicture.window.close();}");
                }

                let _ = view.set_visible(false);
                let _ = view.set_memory_usage_level(MemoryUsageLevel::Low);
            }
        }
        self.active = id;
        if self
            .tabs
            .iter()
            .find(|t| t.id == id)
            .unwrap()
            .view
            .is_none()
            && !self.tabs.iter().find(|t| t.id == id).unwrap().frozen
            && self.tabs.iter().find(|t| t.id == id).unwrap().url != "orbit://newtab"
        {
            match self.build_view(id) {
                Ok(view) => {
                    let tab = self.tabs.iter_mut().find(|t| t.id == id).unwrap();
                    tab.view = Some(view);
                    tab.discarded = false;
                    tab.loading = true;
                }
                Err(error) => {
                    self.tabs.iter_mut().find(|t| t.id == id).unwrap().error =
                        Some(format!("Nie można uruchomić WebView2: {error}"));
                }
            }
        }
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
            tab.last_active = Instant::now();
            tab.form_protected = false;
            tab.manual_sleep = false;
            tab.sleeping = false;
            tab.suspend_pending = false;
            if let Some(view) = &tab.view {
                native::resume(view);
                let _ = view.set_memory_usage_level(MemoryUsageLevel::Normal);
                let _ = view.set_visible(tab.error.is_none() && !tab.thawing);
                let _ = view.focus();
            }
        }
        if let Some(tab) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == id && t.url == "orbit://newtab")
        {
            tab.loading = false;
        }
        self.layout();
        self.broadcast();
    }
    fn close_tab(&mut self, id: u64) {
        if self.extra.split.is_some_and(|p| p.contains(&id)) {
            self.extra.split = None;
        }
        if let Some(index) = self.tabs.iter().position(|t| t.id == id) {
            let tab = self.tabs.remove(index);
            self.play_sound16("close");
            self.closed_tabs.push(tab.url);
            if self.closed_tabs.len() > 20 {
                self.closed_tabs.remove(0);
            }
            assets::remove_image(&format!("tab-{id}"));
            assets::remove_image(&format!("frozen-{id}"));
            assets::remove_image(&format!("favicon-tab-{id}"));
            self.document_scripts.remove(&id);
            self.protection.borrow_mut().forget(id);
            self.closed28(id);
            self.closed29(id);
            if self.tabs.is_empty() && self.incognito {
                self.closed = true;
                return;
            }
            if self.tabs.is_empty() {
                self.new_tab("orbit://newtab".into());
            } else if id == self.active {
                self.select(self.tabs[index.min(self.tabs.len() - 1)].id);
            }
            self.layout();
            self.save_groups();
            self.broadcast();
        }
    }
    fn navigate(&mut self, input: &str) {
        let Some(url) = resolve(input, &self.store.preferences.search_engine) else {
            self.notice("Wpisz adres HTTP, HTTPS, orbit:// lub wyszukiwane hasło.");
            return;
        };
        if self.is_app_route(&url) {
            self.open_app(&url, false);
            return;
        }
        self.close_app();
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == self.active) {
            if url == "orbit://newtab" {
                self.extra.split = None;
                tab.view.take();
            }
            tab.thawing = false;
            tab.frozen = false;
            tab.freeze_pending = false;
            tab.thumbnail = false;
            if favicons::origin(&tab.url) != favicons::origin(&url) {
                tab.favicon = None;
            }
            tab.url = url.clone();
            tab.title = title_for(&url);
            tab.loading = true;
            tab.error = None;
            tab.allow_internal.set(url.starts_with("orbit://"));
            if let Some(view) = &tab.view {
                native::resume(view);
                let _ = view.set_visible(true);
                if view.load_url(&native_url(&url)).is_err() {
                    tab.error = Some("Nie udało się otworzyć strony.".into());
                    tab.loading = false;
                }
                let _ = view.focus();
            }
        }
        if self.active_tab().is_some_and(|t| t.view.is_none()) {
            self.select(self.active);
        }
        self.broadcast();
    }
    fn focus_address(&self) {
        if frame30::active() {
            frame30::focus_address();
            return;
        }
        let _ = self.chrome.focus();
        Self::eval_safe(&self.chrome, "window.__orbitEvent?.('focus');");
    }
    fn apply_preferences(&self) {
        capture13::set_hotkey(&self.store.preferences.capture_shortcut);
        let theme = match self.store.preferences.theme.as_str() {
            "dark" => wry::Theme::Dark,
            "light" => wry::Theme::Light,
            _ => wry::Theme::Auto,
        };
        self.window
            .set_theme(match self.store.preferences.theme.as_str() {
                "dark" => Some(Theme::Dark),
                "light" => Some(Theme::Light),
                _ => None,
            });
        let _ = self.chrome.set_theme(theme);
        for tab in &self.tabs {
            if let Some(view) = &tab.view {
                let _ = view.set_theme(self.website_theme16());
                if let Some(config) = self.document_scripts.get(&tab.id) {
                    config.update(view, self.document_script());
                } else {
                    let _ = view.evaluate_script(&self.document_script());
                }
            }
        }
        for panel in &self.social_panels {
            let _ = panel.view.set_theme(self.website_theme16());
            if let Some(config) = self.document_scripts.get(&panel.service_id) {
                config.update(&panel.view, self.document_script());
            }
        }
        self.layout();
        self.broadcast();
    }
    fn bookmark(&mut self) {
        self.edit_bookmark();
    }
    fn record_history(&mut self, id: u64) {
        if !self.store.preferences.remember_history {
            return;
        }
        let Some(tab) = self
            .tabs
            .iter()
            .find(|t| t.id == id)
            .filter(|t| web_url(&t.url) && !native_internal(&t.url) && t.error.is_none())
        else {
            return;
        };
        let url = tab.url.clone();
        let title = tab.title.clone();
        let timestamp = now();
        if self.store.history.first().is_some_and(|v| {
            v["url"] == url
                && timestamp.saturating_sub(v["visitedAt"].as_u64().unwrap_or(0)) < 15000
        }) {
            self.store.history[0]["title"] = json!(title);
        } else {
            self.store.history.insert(0,json!({"id":uuid::Uuid::new_v4().to_string(),"url":url,"title":title,"visitedAt":timestamp}));
            self.store.history.truncate(10000);
        }
        self.save("history", &self.store.history);
    }
    fn open_social(&mut self, id: &str) {
        self.close_app();
        if self.active_social.as_deref() == Some(id) {
            self.hide_social();
            return;
        }
        let Some(shortcut) = self
            .store
            .preferences
            .social_shortcuts
            .iter()
            .find(|s| s.id == id)
            .cloned()
            .or_else(|| self.known_shortcut(id))
        else {
            return;
        };
        for panel in &self.social_panels {
            let _ = panel.view.set_visible(false);
            let _ = panel.view.set_memory_usage_level(MemoryUsageLevel::Low);
        }
        if !self.social_panels.iter().any(|p| p.id == id) {
            self.next_social_id += 1;
            let service_id = self.next_social_id;
            let p = self.proxy.clone();
            let p2 = self.proxy.clone();
            let p3 = self.proxy.clone();
            let result = WebViewBuilder::new_with_web_context(&mut self.context)
                .with_environment(self.chrome.environment())
                .with_profile_name("OrbitWeb")
                .with_incognito(self.incognito)
                .with_initialization_script(&protection::youtube_script(&self.store.preferences))
                .with_hotkeys_zoom(true)
                .with_browser_extensions_enabled(!self.incognito)
                .with_visible(false)
                .with_devtools(false)
                .with_autoplay(false)
                .with_general_autofill_enabled(false)
                .with_permission_handler(|_| PermissionResponse::Deny)
                .with_navigation_handler(move |url| {
                    if web_url(&url) && !native_internal(&url) {
                        let _ = p.send_event(Event::Loading(service_id, url));
                        true
                    } else {
                        false
                    }
                })
                .with_document_title_changed_handler(move |title| {
                    let _ = p2.send_event(Event::Title(service_id, title));
                })
                .with_new_window_req_handler(move |url, _| {
                    if web_url(&url) && !native_internal(&url) {
                        let _ = p3.send_event(Event::Open(url));
                    }
                    NewWindowResponse::Deny
                })
                .build_as_child(&self.window);
            match result {
                Ok(view) => {
                    let _ = native::install(
                        &view,
                        service_id,
                        self.proxy.clone(),
                        self.operations.clone(),
                    );
                    let _ = protection::install(
                        &view,
                        service_id,
                        self.protection.clone(),
                        self.proxy.clone(),
                    );
                    let config = protection::InitScript::default();
                    config.update(&view, self.document_script());
                    self.document_scripts.insert(service_id, config);
                    let _ = view.set_theme(self.website_theme16());
                    let _ = view.load_url(&shortcut.url);
                    self.social_panels.push(SocialPanel {
                        id: id.into(),
                        service_id,
                        title: shortcut.name,
                        url: shortcut.url.clone(),
                        initial_url: shortcut.url,
                        view,
                        loading: true,
                        error: None,
                    });
                }
                Err(_) => {
                    self.notice("Nie udało się otworzyć panelu. Spróbuj otworzyć usługę w karcie.");
                    return;
                }
            }
        }
        self.active_social = Some(id.into());
        if let Some(panel) = self.social_panels.iter().find(|p| p.id == id) {
            native::resume(&panel.view);
            let _ = panel.view.set_memory_usage_level(MemoryUsageLevel::Normal);
            let _ = panel.view.set_visible(panel.error.is_none());
            let _ = panel.view.focus();
        }
        self.layout();
        self.broadcast();
    }
    fn rail_open(&mut self, url: &str) {
        let Some(address) = resolve(url, &self.store.preferences.search_engine) else {
            return;
        };
        if address == "orbit://newtab" {
            self.new_tab(address);
        } else if self
            .app_panel
            .as_ref()
            .is_some_and(|p| address == format!("orbit://{}", p.route))
        {
            self.close_app();
        } else {
            self.open_app(&address, true);
        }
    }
    fn hide_social(&mut self) {
        for panel in &self.social_panels {
            let _ = panel.view.set_visible(false);
            let _ = panel.view.set_memory_usage_level(MemoryUsageLevel::Low);
            let _ = native::suspend_now(&panel.view, panel.service_id, self.proxy.clone());
        }
        self.active_social = None;
        self.layout();
        self.broadcast();
    }
    fn sleep_tab(&mut self, id: u64) {
        if id == self.active || self.extra.split.is_some_and(|p| p.contains(&id)) {
            return;
        }
        if let Some(tab) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == id && !t.protected && !t.loading && !t.sleeping)
        {
            if let Some(view) = &tab.view {
                let _ = view.set_memory_usage_level(MemoryUsageLevel::Low);
                tab.suspend_pending = native::suspend(view, id, self.proxy.clone());
                tab.manual_sleep = tab.suspend_pending;
            }
        }
    }
    fn request_discard(&mut self, id: u64, manual: bool) {
        if id == self.active
            || self.extra.split.is_some_and(|p| p.contains(&id))
            || (!manual && self.discard_pending)
            || !self.operations.borrow().is_empty()
        {
            return;
        }
        let Some(tab) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == id && !t.protected && !t.loading && !t.discarded)
        else {
            return;
        };
        let Some(view) = &tab.view else {
            return;
        };
        if native::audio_playing(view) {
            if manual {
                self.notice("Ta karta odtwarza dźwięk. Najpierw zatrzymaj odtwarzanie.");
            }
            return;
        }
        native::resume(view);
        tab.sleeping = false;
        tab.manual_sleep = false;
        tab.suspend_pending = false;
        let url = tab.url.clone();
        let p = self.proxy.clone();
        self.discard_pending = true;
        let result=view.evaluate_script_with_callback(features20::SAFE_CHECK,move|result|{let safe=serde_json::from_str::<bool>(&result).unwrap_or(false);let _=p.send_event(Event::DiscardChecked(id,url.clone(),safe,manual));});
        if result.is_err() {
            self.discard_pending = false;
        }
    }
    fn resource_tick(&mut self) {
        if self.last_sample.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.last_sample = Instant::now();
        self.discard_idle15();
        self.monitor.refresh(&self.chrome);
        self.monitor.apply_ram(
            self.store.preferences.ram_budget_enabled,
            self.store.preferences.ram_budget_mi_b,
        );
        self.monitor.apply_cpu(
            self.store.preferences.cpu_limit_enabled,
            self.store.preferences.cpu_limit_percent,
        );
        if self.store.preferences.ram_budget_enabled
            && self.monitor.sample.private_mi_b
                > self.store.preferences.ram_budget_mi_b as f64 * 0.85
        {
            for tab in &self.tabs {
                if tab.id != self.active {
                    if let Some(view) = &tab.view {
                        let _ = view.set_memory_usage_level(MemoryUsageLevel::Low);
                    }
                }
            }
            let candidate = self
                .tabs
                .iter()
                .filter(|t| {
                    t.id != self.active
                        && !self.extra.split.is_some_and(|p| p.contains(&t.id))
                        && !t.protected
                        && !t.form_protected
                        && !t.loading
                        && !t.discarded
                        && t.view.is_some()
                })
                .filter(|t| !native::audio_playing(t.view.as_ref().unwrap()))
                .min_by_key(|t| t.last_active)
                .map(|t| t.id);
            if let Some(id) = candidate {
                self.request_discard(id, false);
            }
        }
        self.broadcast();
        self.tick18();
    }
    fn action(&mut self, action: &str, value: Value) {
        if self.action29(action, &value) || self.action28(action, &value) || self.action27(action, &value) || self.action26(action, &value) || self.action25(action, &value) || self.action24(action, &value) || self.action23(action, &value) || self.action22(action, &value) || self.action21(action, &value) || self.action20(action, &value) || self.action19(action, &value) || self.action18(action, &value) {
            return;
        }
        if self.action17(action, &value) {
            return;
        }
        if self.action16(action, &value) {
            return;
        }
        if self.action15(action, &value) {
            return;
        }
        if self.action14(action, &value) {
            return;
        }
        if self.action13(action, &value) {
            return;
        }
        if self.action12(action, &value) {
            return;
        }
        if self.action11(action, &value) {
            return;
        }
        if !self.private_action_allowed(action, &value) {
            self.notice("Ta funkcja jest dostępna w zwykłym oknie Orbit.");
            return;
        }
        match action {
            "state" | "ui-state" => {}
            "menu" if self.menus30() => self.main_menu30(&value),
            "tab-context" if self.menus30() => self.tab_menu30(&value),
            "tab-preview" if self.native_omni30() => self.tab_preview30(&value),
            "tab-preview-hide" if self.native_omni30() => self.tab_preview_hide30(),
            "protection" if self.menus30() => self.protection30(&value),
            "new-private" => self.open_private(value.as_str()),
            "tab-preview" | "tab-context" => self.show_tab_popup(action, &value),
            "tab-preview-hide" => {
                if self
                    .app_panel
                    .as_ref()
                    .is_some_and(|p| p.route == "tab-preview")
                {
                    self.close_app();
                }
            }
            "tab-command" => self.tab_command(&value),
            "freeze-tab" => {
                let id = value.as_u64().unwrap_or(self.active);
                self.freeze_tab(id);
            }
            "thaw-tab" => {
                let id = value.as_u64().unwrap_or(self.active);
                self.thaw_tab(id);
            }
            "wallpaper-pick" => {
                if let Some(path) =
                    extensions::pick_image(&self.chrome, "Wybierz tapetę — PNG, JPEG lub WebP")
                {
                    self.import_wallpaper(&path);
                }
            }
            "wallpaper-test" if std::env::var_os("ORBIT_TEST_DATA").is_some() => {
                if let Some(path) = value.as_str() {
                    self.import_wallpaper(&PathBuf::from(path));
                }
            }
            "resize-start" => self.resize_begin(&value),
            "resize-native" => {
                if let Some(d) = value.as_str().and_then(tabs::resize_direction) {
                    let _ = self.window.drag_resize_window(d);
                }
            }
            "resize-move" => self.resize_move(&value),
            "resize-end" => {
                self.resize_move(&value);
                self.resize_drag = None;
            }
            "resize-test" if std::env::var_os("ORBIT_TEST_DATA").is_some() => {
                let _ = self.window.request_inner_size(LogicalSize::new(
                    value[0].as_f64().unwrap_or(1000.0).clamp(800.0, 2400.0),
                    value[1].as_f64().unwrap_or(700.0).clamp(560.0, 1600.0),
                ));
            }
            "panel-routed" => {
                // Only the route that was asked for counts: a page that has just
                // loaded also reports the route it was created with.
                if self.x29.route_pending.as_ref().is_some_and(|(route, hash, _)| {
                    value[0].as_str() == Some(route) && value[1].as_str().unwrap_or("") == hash
                }) {
                    self.x29.route_pending = None;
                }
            }
            "panel-ready" => {
                // A page that finished loading before it got its route (for example
                // orbit://settings#appearance right after start) gets it now.
                if let (Some((_, _, script)), Some(panel)) = (self.x29.route_pending.take(), self.app_panel.as_ref()) {
                    let _ = panel.view.evaluate_script(&script);
                }
                if let Some(panel) = self.app_panel.as_mut().or(self.idle_panel.as_mut()) {
                    if value.as_str().is_some_and(|r| {
                        r == panel.route
                            || (r == "extension-heading" && panel.route == "extension-popup")
                    }) {
                        panel.ready = true;
                    }
                }
                self.panel_ready_timing();
                self.layout();
            }
            "appearance" => {
                if self
                    .app_panel
                    .as_ref()
                    .is_some_and(|p| p.route == "appearance")
                {
                    self.close_app();
                } else {
                    self.open_app("orbit://appearance", true);
                }
            }

            "protection" => {
                if self
                    .app_panel
                    .as_ref()
                    .is_some_and(|p| p.route == "protection")
                {
                    self.close_app();
                } else {
                    self.open_app("orbit://protection", true);
                }
            }
            "protection-site" => {
                if let Some(host) = self.active_tab().and_then(|t| protection::host(&t.url)) {
                    let list = &mut self.store.preferences.protection_exceptions;
                    if list.contains(&host) {
                        list.retain(|h| h != &host);
                    } else if list.len() < 200 {
                        list.push(host);
                    }
                    self.protection
                        .borrow_mut()
                        .configure(self.store.preferences.clone());
                    self.save("preferences", &self.store.preferences);
                    self.apply_preferences();
                }
            }
            "downloads-hide" => {
                self.download_shelf = false;
                self.layout();
            }
            "extension-store" => {
                if !self.extensions.busy {
                    if let Some(input) = value.as_str() {
                        if store::extension_id(input).is_some() {
                            self.extensions.busy = true;
                            self.extensions.error = None;
                            let p = self.proxy.clone();
                            let input = input.to_string();
                            let dir = self.store.dir.clone();
                            let version =
                                wry::webview_version().unwrap_or_else(|_| "140.0.0.0".into());
                            std::thread::spawn(move || {
                                let result = store::download(&input, &dir, &version);
                                let _ = p.send_event(Event::StorePackage(result));
                            });
                        } else {
                            self.extensions.error =
                                Some("Wklej prawidłowy link z Chrome Web Store.".into());
                        }
                    }
                }
            }
            "app-close" => self.close_app(),
            "extensions-list" => {
                self.prepare_extensions();
                self.extensions.list(self.proxy.clone());
            }
            "extension-preview" => {
                if let Some(path) = value.as_str() {
                    self.extensions.preview(path);
                }
            }
            "extension-pick" => {
                if let Some(path) = extensions::pick_folder(&self.chrome) {
                    self.extensions.preview(&path.to_string_lossy());
                }
            }
            "extension-cancel" => self.extensions.cancel(),
            "extension-install" => {
                self.prepare_extensions();
                self.extensions.install(self.proxy.clone());
            }
            "extension-enable" | "extension-remove" => {
                self.prepare_extensions();
                self.extensions
                    .change(&value, action == "extension-remove", self.proxy.clone())
            }
            "rail-open" => {
                if let Some(url) = value.as_str() {
                    self.rail_open(url);
                }
            }
            "social-open" => {
                if let Some(id) = value.as_str() {
                    self.open_social(id);
                }
            }
            "social-close" => self.hide_social(),
            "social-reload" => {
                if let Some(panel) = self
                    .social_panels
                    .iter()
                    .find(|p| Some(&p.id) == self.active_social.as_ref())
                {
                    let _ = panel.view.set_visible(true);
                    let _ = panel.view.reload();
                }
            }
            "social-new-tab" => {
                if let Some(url) = self
                    .social_panels
                    .iter()
                    .find(|p| Some(&p.id) == self.active_social.as_ref())
                    .map(|p| p.url.clone())
                {
                    self.new_tab(url);
                }
            }
            "social-release" => {
                if let Some(id) = value.as_str() {
                    if self.active_social.as_deref() == Some(id) {
                        self.hide_social();
                    }
                    self.social_panels.retain(|p| p.id != id);
                }
            }
            "tab-sleep" => {
                if let Some(id) = value.as_u64() {
                    self.sleep_tab(id);
                }
            }
            "tab-discard" => {
                if let Some(id) = value.as_u64() {
                    self.request_discard(id, true);
                }
            }
            "tab-protect" => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| Some(t.id) == value.as_u64()) {
                    tab.protected = !tab.protected;
                }
            }
            "sleep-background" => {
                let ids: Vec<_> = self
                    .tabs
                    .iter()
                    .filter(|t| t.id != self.active)
                    .map(|t| t.id)
                    .collect();
                for id in ids {
                    self.sleep_tab(id);
                }
            }
            "limits-off" => {
                self.store.preferences.cpu_limit_enabled = false;
                self.store.preferences.ram_budget_enabled = false;
                self.monitor.apply_cpu(false, 100);
                self.monitor.apply_ram(false, 1024);
                self.save("preferences", &self.store.preferences);
            }
            "navigate" => {
                if let Some(url) = value.as_str() {
                    self.navigate(url);
                }
            }
            "new-tab" => {
                self.new_tab("orbit://newtab".into());
                self.focus_address();
            }
            "new-tab-url" => {
                if let Some(url) = value.as_str() {
                    self.new_tab(url.into());
                }
            }
            "select-tab" => {
                if self
                    .app_panel
                    .as_ref()
                    .is_some_and(|p| p.ready && !p.drawer && !popup_route(&p.route))
                {
                    self.close_app();
                }
                if let Some(id) = value.as_u64() {
                    self.select(id);
                }
            }
            "close-tab" => {
                if let Some(id) = value.as_u64() {
                    self.close_tab(id);
                }
            }
            "close-active" => self.close_tab(self.active),
            "focus" => self.focus_address(),
            "home" => self.navigate(&self.store.preferences.home_page.clone()),
            "settings" | "history" | "bookmarks" | "downloads" | "control" => {
                self.navigate(&format!("orbit://{action}"))
            }
            "back" | "forward" => {
                if let Some(tab) = self.active_tab() {
                    tab.allow_internal.set(true);
                    if let Some(view) = &tab.view {
                        let _ = if action == "back" {
                            view.go_back()
                        } else {
                            view.go_forward()
                        };
                    }
                }
            }
            "reload" => {
                if let Some(tab) = self.active_tab() {
                    if let Some(view) = &tab.view {
                        if tab.loading {
                            unsafe {
                                let _ = view.webview().Stop();
                            }
                        } else {
                            tab.allow_internal.set(true);
                            let _ = view.set_visible(true);
                            let _ = view.reload();
                        }
                    }
                }
            }
            "bookmark" => self.bookmark(),
            "bookmark-remove" => {
                self.store.bookmarks.retain(|v| v["url"] != value);
                self.save("bookmarks", &self.store.bookmarks);
            }
            "preferences" | "preferences-reset" => {
                let old_zoom = self.store.preferences.zoom;
                if action == "preferences-reset" {
                    self.store.preferences = Preferences::default();
                    self.store.preferences.setup_complete = true;
                } else {
                    self.store.preferences.patch(&value);
                }
                self.save("preferences", &self.store.preferences);
                self.protection
                    .borrow_mut()
                    .configure(self.store.preferences.clone());
                self.monitor.refresh(&self.chrome);
                self.monitor.apply_ram(
                    self.store.preferences.ram_budget_enabled,
                    self.store.preferences.ram_budget_mi_b,
                );
                self.monitor.apply_cpu(
                    self.store.preferences.cpu_limit_enabled,
                    self.store.preferences.cpu_limit_percent,
                );
                self.clear_disabled_known();
                self.social_panels.retain(|p| {
                    (self.store.preferences.ai_enabled && p.id.starts_with("known-"))
                        || self
                            .store
                            .preferences
                            .social_shortcuts
                            .iter()
                            .any(|s| s.id == p.id && s.url == p.initial_url)
                });
                if self
                    .active_social
                    .as_ref()
                    .is_some_and(|id| !self.social_panels.iter().any(|p| &p.id == id))
                {
                    self.active_social = None;
                }
                if old_zoom != self.store.preferences.zoom {
                    for tab in &self.tabs {
                        if let Some(view) = &tab.view {
                            let _ = view.zoom(self.store.preferences.zoom as f64 / 100.0);
                        }
                    }
                }
                if !self.store.preferences.sleeping_tabs {
                    for tab in &mut self.tabs {
                        if tab.manual_sleep {
                            continue;
                        }
                        if let Some(view) = &tab.view {
                            native::resume(view);
                        }
                        tab.sleeping = false;
                        tab.suspend_pending = false;
                    }
                }
                self.apply_preferences();
                self.frame_sync30();
            }
            "history-clear" => {
                self.store.history.clear();
                self.save("history", &self.store.history);
                self.notice("Historia została wyczyszczona");
            }
            "history-remove" => {
                self.store.history.retain(|v| v["id"] != value);
                self.save("history", &self.store.history);
            }
            "downloads-clear" => {
                self.store.downloads.retain(|v| {
                    v["id"]
                        .as_str()
                        .is_some_and(|id| self.operations.borrow().contains_key(id))
                });
                self.save("downloads", &self.store.downloads);
            }
            "download-cancel" => {
                if let Some(key) = value.as_str() {
                    if let Some(op) = self.operations.borrow().get(key) {
                        unsafe {
                            let _ = op.Cancel();
                        }
                    }
                }
            }
            "download-reveal" => {
                if let Some(item) = self
                    .store
                    .downloads
                    .iter()
                    .find(|v| v["id"] == value && v["status"] == "completed")
                {
                    if let Some(path) = item["path"]
                        .as_str()
                        .map(PathBuf::from)
                        .filter(|p| p.exists())
                    {
                        if let Some(parent) = path.parent() {
                            native::open_folder(parent);
                        }
                    } else {
                        self.notice("Plik został przeniesiony lub usunięty.");
                    }
                }
            }
            "downloads-folder" => {
                let path = std::env::var_os("USERPROFILE")
                    .map(PathBuf::from)
                    .unwrap_or(self.store.dir.clone())
                    .join("Downloads");
                native::open_folder(&path);
            }
            "next-tab" | "previous-tab" => {
                if let Some(index) = self.tabs.iter().position(|t| t.id == self.active) {
                    let delta = if action == "next-tab" {
                        1
                    } else {
                        self.tabs.len() - 1
                    };
                    self.select(self.tabs[(index + delta) % self.tabs.len()].id);
                }
            }
            "zoom-in" | "zoom-out" | "zoom-reset" => {
                if let Some(view) = self.active_tab().and_then(|t| t.view.as_ref()) {
                    unsafe {
                        let mut zoom = 1.0;
                        let _ = view.controller().ZoomFactor(&mut zoom);
                        let next = if action == "zoom-reset" {
                            self.store.preferences.zoom as f64 / 100.0
                        } else {
                            (zoom + if action == "zoom-in" { 0.1 } else { -0.1 }).clamp(0.5, 3.0)
                        };
                        let _ = view.zoom(next);
                    }
                }
            }
            "extensions-menu" if self.menus30() && !self.incognito => self.extensions_menu30(&value),
            "menu" | "extensions-menu" => {
                let route = if action == "menu" {
                    "menu"
                } else {
                    "extension-menu"
                };
                if self.app_panel.as_ref().is_some_and(|p| p.route == route) {
                    self.close_app();
                } else {
                    self.open_app(&format!("orbit://{route}"), true);
                }
            }
            "extension-pin" => {
                if let Some(id) = value.as_str().filter(|id| {
                    self.extensions
                        .rows
                        .as_array()
                        .is_some_and(|rows| rows.iter().any(|r| r["id"] == *id))
                }) {
                    let list = &mut self.store.preferences.pinned_extensions;
                    if list.iter().any(|p| p == id) {
                        list.retain(|p| p != id);
                    } else if list.len() < 12 {
                        list.push(id.into());
                    }
                    self.save("preferences", &self.store.preferences);
                }
            }
            "extension-open" | "extension-options" => {
                if let Some(id) = value.as_str() {
                    self.extension_popup(id, action == "extension-options");
                }
            }
            "fullscreen" => {
                if self.window.fullscreen().is_some() {
                    self.window.set_fullscreen(None);
                } else {
                    self.window
                        .set_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
                }
            }
            "import-all" | "import-run" => {
                let (id, options) = match value.as_str() {
                    Some(id) => (id.to_string(), imports::Options { bookmarks: true, history: true, sessions: true, shortcuts: false }),
                    None => (value["id"].as_str().unwrap_or("").to_string(), imports::Options::from(&value)),
                };
                self.imports.prepare(&id, options);
                if self.imports.error.is_none() {
                    self.action("import-commit", Value::Null);
                }
            }
            "import-sources" => self.imports.discover(),
            "import-scan" => {
                if let Some(id) = value.as_str() {
                    self.imports.scan(id);
                }
            }
            "import-preview" => self.imports.preview(
                value["id"].as_str().unwrap_or(""),
                value["bookmarks"].as_bool().unwrap_or(true),
                value["history"].as_bool().unwrap_or(true),
            ),
            "import-file" => {
                if let Some(path) =
                    extensions::pick_file(&self.chrome, "Wybierz zakładki wyeksportowane do HTML")
                {
                    self.imports.file(&path);
                }
            }
            "import-test-file" => {
                if std::env::var_os("ORBIT_TEST_DATA").is_some() {
                    if let Some(path) = value.as_str() {
                        self.imports.file(std::path::Path::new(path));
                    }
                }
            }
            "import-commit" => {
                if self
                    .imports
                    .commit(&mut self.store.bookmarks, &mut self.store.history)
                {
                    self.save("bookmarks", &self.store.bookmarks);
                    self.save("history", &self.store.history);
                    let cookies = self.imports.take_cookies();
                    let (added, failed) = if !cookies.is_empty() {
                        self.prepare_extensions();
                        self.extensions.import_sessions(cookies)
                    } else {
                        (0, 0)
                    };
                    self.imports.session_result(added, failed);
                    let mut added_sites = 0;
                    for (url, title) in self.imports.take_sites() {
                        let host = |u: &str| url::Url::parse(u).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string()));
                        let exists = self.store.preferences.start_shortcuts.iter().any(|s| host(&s.url) == host(&url));
                        if !exists && self.store.preferences.start_shortcuts.len() < 12 {
                            self.store.preferences.start_shortcuts.push(model::StartShortcut { id: uuid::Uuid::new_v4().to_string(), title, url });
                            added_sites += 1;
                        }
                    }
                    if added_sites > 0 {
                        self.save("preferences", &self.store.preferences);
                        self.ensure_favicons();
                    }
                    if let Some(r) = &mut self.imports.result {
                        r["shortcuts"] = json!(added_sites);
                    }
                }
            }
            "drag" => {
                let _ = self.window.drag_window();
            }
            "minimize" => self.window.set_minimized(true),
            "maximize" => {
                self.window.set_maximized(!self.window.is_maximized());
            }
            "close" => self.closed = true,
            _ => {}
        }
        if action != "state" {
            self.broadcast();
        }
    }
    fn event(&mut self, event: Event) {
        match &event {
            Event::Completed(id, _, _) if *id == APP_PANEL_ID => {
                if let Some(panel) = &self.app_panel {
                    let mode = if popup_route(&panel.route) {
                        "popup"
                    } else if panel.drawer {
                        "drawer"
                    } else {
                        "full"
                    };
                    Self::eval_safe(
                        &panel.view,
                        &format!(
                            "window.__orbitRoute?.({},{},'',{});",
                            json!(panel.route),
                            json!(mode),
                            self.panel_state(&panel.route)
                        ),
                    );
                }
                self.broadcast();
                return;
            }
            Event::Source(id, _) | Event::Loading(id, _) | Event::Title(id, _)
                if *id == APP_PANEL_ID =>
            {
                return;
            }
            _ => {}
        }
        let social_id = match &event {
            Event::Source(id, _)
            | Event::Loading(id, _)
            | Event::Title(id, _)
            | Event::Completed(id, _, _)
                if *id > 1_000_000 =>
            {
                Some(*id)
            }
            _ => None,
        };
        if let Some(id) = social_id {
            if let Some(panel) = self.social_panels.iter_mut().find(|p| p.service_id == id) {
                match &event {
                    Event::Source(_, url) => panel.url = url.clone(),
                    Event::Loading(_, url) => {
                        panel.url = url.clone();
                        panel.loading = true;
                        panel.error = None;
                    }
                    Event::Title(_, title) => panel.title = title.chars().take(100).collect(),
                    Event::Completed(_, url, success) => {
                        panel.url = url.clone();
                        panel.loading = false;
                        panel.error = if *success {
                            None
                        } else {
                            Some("Nie udało się połączyć. Spróbuj ponownie lub otwórz usługę w karcie.".into())
                        };
                        let _ = panel.view.set_visible(
                            *success && self.active_social.as_deref() == Some(&panel.id),
                        );
                    }
                    _ => {}
                }
            }
            self.broadcast();
            return;
        }
        match event {
            Event::Update16(value) => {
                self.experience.update = value;
                self.broadcast();
            }
            Event::CaptureLayer(generation, index, result) => {
                self.capture_layer(generation, index, result)
            }
            Event::CaptureSuspended(generation, id, ok) => {
                self.capture_suspended(generation, id, ok)
            }
            Event::CaptureReady(generation, result) => self.capture_ready(generation, result),
            Event::CaptureShortcut(id) => self.capture_shortcut(id),
            Event::TranslationReady(id, original, target) => {
                self.translation_ready(id, &original, &target)
            }
            Event::FaviconNative(id, url, bytes) => {
                if self
                    .tabs
                    .iter()
                    .any(|t| t.id == id && t.url == url && t.view.is_some())
                {
                    if bytes.is_empty() {
                        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                            tab.favicon = None;
                        }
                        assets::remove_image(&format!("favicon-tab-{id}"));
                        self.broadcast();
                        return;
                    }
                    if let Some(origin) = favicons::origin(&url) {
                        self.favicons.insert(&origin, bytes.clone());
                        let uri = favicons::tab_image(id, bytes);
                        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                            tab.favicon = Some(uri);
                        }
                    }
                    self.broadcast();
                }
            }
            Event::FaviconFetched(origin, bytes) => {
                self.favicons.fetched(&origin, bytes);
                self.broadcast();
            }
            Event::YouTubeStats(id, url, value) => {
                if self.tabs.iter().any(|t| t.id == id && t.url == url) {
                    self.protection.borrow_mut().video_stats(id, &value);
                    self.broadcast();
                }
            }
            Event::SuspendReady(id, url, safe) => {
                if let Some(tab) = self
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == id && t.url == url && t.suspend_pending)
                {
                    if safe
                        && id != self.active
                        && !self.extra.split.is_some_and(|p| p.contains(&id))
                        && !tab.protected
                        && !tab.loading
                        && (self.store.preferences.sleeping_tabs || tab.manual_sleep)
                    {
                        tab.suspend_pending = tab
                            .view
                            .as_ref()
                            .is_some_and(|v| native::suspend_now(v, id, self.proxy.clone()));
                    } else {
                        tab.suspend_pending = false;
                    }
                }
            }
            Event::KnownContext(generation, id, url, result) => {
                self.accept_known_context(generation, id, &url, &result);
            }
            Event::Captured(id, url, freeze, result) => self.captured(id, &url, freeze, result),
            Event::FreezeChecked(id, url, safe) => self.freeze_checked(id, &url, safe),
            Event::ExtensionPopupReady(url) => {
                if let Some(panel) = &mut self.app_panel {
                    if panel.foreign.as_ref().and_then(|v| v.url().ok()).as_deref()
                        == Some(url.as_str())
                    {
                        panel.foreign_ready = true;
                    }
                }
                self.layout();
                self.broadcast();
            }
            Event::DevToolsContext(id) => {
                self.extra.inspector.context_tab = Some((id, Instant::now()));
            }
            Event::ContentFocus(id) => {
                self.extra.focused_view = id;
                if self.split_shown20().is_some_and(|p| p.contains(&id)) && id != self.active {
                    self.active = id;
                    self.layout();
                    self.broadcast();
                }
                if id > 0
                    && id < 1_000_000
                    && self
                        .app_panel
                        .as_ref()
                        .is_some_and(|p| popup_route(&p.route) && p.route != "capture-select")
                {
                    self.close_app();
                }
            }
            Event::DiscardChecked(id, url, safe, manual) => {
                self.discard_pending = false;
                if id != self.active
                    && !self.extra.split.is_some_and(|p| p.contains(&id))
                    && self.operations.borrow().is_empty()
                {
                    if let Some(tab) = self
                        .tabs
                        .iter_mut()
                        .find(|t| t.id == id && t.url == url && !t.protected)
                    {
                        if safe && !tab.view.as_ref().is_some_and(native::audio_playing) {
                            tab.view.take();
                            tab.discarded = true;
                            tab.sleeping = false;
                            tab.suspend_pending = false;
                            tab.loading = false;
                            tab.error = None;
                        } else {
                            tab.form_protected = true;
                            if manual {
                                self.notice(
                                    "Karta może zawierać niewysłaną treść. Została zachowana.",
                                );
                            }
                        }
                    }
                }
                self.broadcast();
            }
            Event::Ipc(sender, origin, body) => {
                let trusted = trusted_origin(&origin, sender == 0)
                    && self
                        .view(sender)
                        .and_then(|v| v.url().ok())
                        .is_some_and(|url| trusted_origin(&url, sender == 0));
                if !trusted {
                    if sender != 0 && !self.page_message29(sender, &body) && !self.page_message28(sender, &body) && !self.page_message25(sender, &origin, &body) && !self.page_message22(sender, &body) && !self.page_message20(sender, &body) {
                        self.page_message19(sender, &body);
                    }
                    return;
                }
                if let Some(kind) = body["type"].as_str().filter(|t| t.starts_with("cdp23")) {
                    if sender == features23::DEV_ID {
                        let kind = kind.to_string();
                        self.cdp_ipc23(&kind, &body["value"]);
                    }
                    if let (Some(id), Some(view)) = (body["id"].as_u64(), self.view(sender)) {
                        Self::eval_safe(view, &format!("window.__orbitReply?.({id},null);"));
                    }
                    return;
                }
                if body["type"] == "suggest" {
                    if let (Some(id), Some(view)) = (body["id"].as_u64(), self.view(sender)) {
                        let response = self.suggestions(&body["value"]);
                        Self::eval_safe(view, &format!("window.__orbitReply?.({id},{response});"));
                    }
                    return;
                }
                if let Some(action) = body["type"].as_str() {
                    self.action(action, body["value"].clone());
                }
                if let (Some(id), Some(view)) = (body["id"].as_u64(), self.view(sender)) {
                    let response = if body["type"] == "state" {
                        self.state()
                    } else if sender == 0 {
                        self.shell_state()
                    } else if sender == features22::OMNI_ID {
                        self.panel_state("omnibox")
                    } else if sender == features28::ACH_ID {
                        self.panel_state("achievement-toast")
                    } else if sender == features23::DEV_ID {
                        self.panel_state("inspector")
                    } else {
                        self.panel_state(
                            self.app_panel
                                .as_ref()
                                .or(self.idle_panel.as_ref())
                                .map(|p| p.route.as_str())
                                .unwrap_or("settings"),
                        )
                    };
                    Self::eval_safe(view, &format!("window.__orbitReply?.({id},{response});"));
                }
            }
            Event::PrivateClosed(clean) => {
                if !clean {
                    self.notice("Sesja prywatna została zamknięta. Nie udało się usunąć części jej plików tymczasowych.");
                }
            }
            Event::PerfStep(index) => self.perf_step(index),
            Event::PerfClose(index) => {
                self.close_app();
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(1600));
                    let _ = proxy.send_event(Event::PerfStep(index));
                });
            }
            Event::Shortcut(action) => self.action(&action, Value::Null),
            Event::ShortcutValue(action, value) => self.action(&action, value),
            Event::Feature18(kind, value) => self.event18(&kind, value),
            Event::Feature20(kind, value) => {
                if !self.event29(&kind, &value) && !self.event28(&kind, &value) && !self.event27(&kind, &value) && !self.event26(&kind, &value) && !self.event25(&kind, &value) {
                    self.event20(&kind, value)
                }
            }
            Event::Feature19(kind, value) => {
                self.event19(&kind, value);
                if kind != "media-meta" {
                    self.broadcast();
                }
            }
            Event::Open(url) => self.new_tab(url),
            Event::Source(id, url) => {
                if let Some(tab) = self
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == id && t.view.is_some())
                {
                    if favicons::origin(&tab.url) != favicons::origin(&url) {
                        tab.favicon = None;
                    }
                    tab.url = logical_url(&url);
                    if tab.url.starts_with("orbit://") {
                        tab.title = title_for(&tab.url);
                    }
                }
                self.broadcast();
            }
            Event::Loading(id, url) => {
                self.protection.borrow_mut().reset(id);
                self.loading28(id);
                self.loading29(id);
                if let Some(tab) = self
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == id && t.view.is_some())
                {
                    tab.freeze_pending = false;
                    if favicons::origin(&tab.url) != favicons::origin(&url) {
                        tab.favicon = None;
                    }
                    tab.thumbnail = false;
                    assets::remove_image(&format!("tab-{id}"));
                    tab.loading = true;
                    tab.error = None;
                    tab.url = logical_url(&url);
                }
                self.broadcast();
            }
            Event::Title(id, title) => {
                if let Some(tab) = self
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == id && t.view.is_some())
                {
                    tab.title = title.chars().take(300).collect();
                }
                self.broadcast();
            }
            Event::Completed(id, url, success) => {
                let url = self.completed29(id, success, url);
                if let Some(tab) = self
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == id && t.view.is_some())
                {
                    tab.url = logical_url(&url);
                    tab.loading = false;
                    tab.error = if success {
                        None
                    } else {
                        Some("Nie udało się otworzyć strony. Sprawdź adres lub połączenie.".into())
                    };
                    if let Some(view) = &tab.view {
                        if tab.thawing && success && self.store.preferences.animations {
                            native::thaw(view);
                        }
                        tab.thawing = false;
                        let _ = view.set_visible(
                            success
                                && id == self.active
                                && self.ready
                                && !self.app_panel.as_ref().is_some_and(|p| {
                                    p.ready && !p.drawer && !popup_route(&p.route)
                                }),
                        );
                    }
                }
                if success {
                    self.apply_zoom21(id);
                    self.apply_dark18(id);
                    self.record_history(id);
                    if self.tabs.iter().any(|t| t.id == id && t.group.is_some()) {
                        self.save_groups();
                    }
                }
                self.layout();
                self.broadcast();
            }
            Event::Refresh => self.broadcast(),
            Event::StorePackage(result) => {
                self.extensions.busy = false;
                match result {
                    Ok(path) => {
                        self.extensions.preview(&path.to_string_lossy());
                        self.extensions.mark_verified();
                    }
                    Err(error) => self.extensions.error = Some(error),
                }
                self.broadcast();
            }
            Event::ExtensionFailed(error) => {
                self.extensions.error = Some(error);
                self.extensions.busy = false;
                self.broadcast();
            }
            Event::Crashed(id) => {
                if id == APP_PANEL_ID {
                    self.close_app();
                    self.notice("Panel został zatrzymany. Możesz otworzyć go ponownie.");
                } else if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                    tab.loading = false;
                    tab.error=Some("Strona została zatrzymana, np. z powodu limitu pamięci. Zwolnij pamięć lub zwiększ limit i spróbuj ponownie.".into());
                    if let Some(view) = &tab.view {
                        let _ = view.set_visible(false);
                    }
                }
                self.broadcast();
            }
            Event::Extensions(rows) => {
                self.extensions.enrich(rows);
                self.layout();
                self.extensions.busy = false;
                self.broadcast();
            }
            Event::ExtensionAdded(id, folder) => {
                self.extensions.remember(id, folder);
            }
            Event::ExtensionDone(error) => {
                self.extensions.error = error;
                self.extensions.busy = false;
                self.extensions.list(self.proxy.clone());
                self.broadcast();
            }
            Event::Download(entry) => {
                if let Some(id) = entry["tabId"].as_u64() {
                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                        tab.error = None;
                        tab.loading = false;
                    }
                    if let Some(panel) = self.social_panels.iter_mut().find(|p| p.service_id == id)
                    {
                        panel.error = None;
                        panel.loading = false;
                        let _ = panel
                            .view
                            .set_visible(self.active_social.as_ref() == Some(&panel.id));
                    }
                }
                self.download_shelf = true;
                self.store.downloads.insert(0, entry);
                self.store.downloads.truncate(200);
                self.layout();
                self.save("downloads", &self.store.downloads);
                self.broadcast();
            }
            Event::DownloadProgress(id, patch) => {
                self.layout();
                if let Some(item) = self.store.downloads.iter_mut().find(|v| v["id"] == id) {
                    if let Some(patch) = patch.as_object() {
                        for (key, value) in patch {
                            item[key] = value.clone();
                        }
                    }
                }
                if patch["status"].is_string() {
                    self.save("downloads", &self.store.downloads);
                }
                self.broadcast();
            }
            Event::Suspended(id, success) => {
                if let Some(tab) = self
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == id && t.view.is_some())
                {
                    tab.suspend_pending = false;
                    if id == self.active
                        || self.extra.split.is_some_and(|p| p.contains(&id))
                        || (!self.store.preferences.sleeping_tabs && !tab.manual_sleep)
                    {
                        if let Some(view) = &tab.view {
                            native::resume(view);
                        }
                        tab.sleeping = false;
                        tab.manual_sleep = false;
                    } else {
                        tab.sleeping = success;
                        tab.manual_sleep = tab.manual_sleep && success;
                    }
                }
                self.broadcast();
            }
        }
    }
    fn tick(&mut self) {
        self.inbox_tick16();
        self.devtools_tick15();
        self.group_tick15();
        self.memory_tick15();
        self.shell_tick30();
        self.tick14();
        self.tick13();
        if self.last_site_work.elapsed() >= Duration::from_secs(1) {
            self.last_site_work = Instant::now();
            self.ensure_favicons();
            self.poll_youtube();
        }
        self.resource_tick();
        self.tick20();
        self.tick21();
        self.tick22();
        self.tick23();
        self.tick24();
        self.tick25();
        self.tick26();
        self.tick27();
        self.tick28();
        self.tick29();
        if !self.store.preferences.sleeping_tabs {
            return;
        }
        let delay = std::env::var("ORBIT_TEST_SLEEP_SECONDS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(120);
        for tab in &mut self.tabs {
            if tab.id != self.active
                && !self.extra.split.is_some_and(|p| p.contains(&tab.id))
                && !tab.protected
                && !tab.sleeping
                && !tab.suspend_pending
                && !tab.loading
                && tab.last_active.elapsed() > Duration::from_secs(delay)
            {
                if let Some(view) = &tab.view {
                    tab.suspend_pending = native::suspend(view, tab.id, self.proxy.clone());
                }
            }
        }
    }
}

struct Orbit {
    engine: Option<Engine>,
    proxy: EventLoopProxy<Event>,
    store: Option<Store>,
}
impl ApplicationHandler<Event> for Orbit {
    fn device_event(
        &mut self,
        _: &ActiveEventLoop,
        _: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) {
        if let (Some(engine), winit::event::DeviceEvent::Key(key)) = (&mut self.engine, event) {
            engine.raw_key13(&key);
        }
    }
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.engine.is_some() {
            return;
        }
        let mut attributes = Window::default_attributes()
            .with_title("Orbit Browser")
            .with_inner_size(LogicalSize::new(1320.0, 870.0))
            .with_min_inner_size(LogicalSize::new(800.0, 560.0))
            .with_resizable(true)
            .with_visible(!features23::splash_wanted(self.store.as_ref().unwrap()))
            .with_decorations(false);
        // tests only: "x,y" puts the window there (another screen) without taking the focus
        if std::env::var_os("ORBIT_TEST_DATA").is_some() {
            if let Some((x, y)) = std::env::var("ORBIT_TEST_WINDOW_AT").ok().and_then(|v| {
                let (x, y) = v.split_once(',')?;
                Some((x.trim().parse::<i32>().ok()?, y.trim().parse::<i32>().ok()?))
            }) {
                attributes = attributes.with_position(winit::dpi::PhysicalPosition::new(x, y)).with_active(false);
            }
        }
        let window = event_loop.create_window(private::attributes(attributes)).expect("Nie można otworzyć okna");
        match Engine::new(window, self.store.take().unwrap(), self.proxy.clone()) {
            Ok(mut engine) => {
                engine.start_splash23(event_loop);
                for url in std::env::args().skip(1).filter(|s| !s.starts_with("--")) {
                    if resolve(&url, &engine.store.preferences.search_engine).is_some() {
                        if engine.store.preferences.setup_complete || engine.incognito {
                            engine.navigate(&url);
                        } else {
                            engine.experience.pending_url = Some(url);
                        }
                    }
                }
                self.engine = Some(engine);
            }
            Err(error) => {
                let _ = std::fs::write("orbit-startup-error.log", error.to_string());
                event_loop.exit();
            }
        }
    }
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Event) {
        if let Some(engine) = &mut self.engine {
            engine.event(event);
            if engine.closed {
                engine.flush20();
                event_loop.exit();
            }
        }
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let Some(engine) = &mut self.engine {
            if id != engine.window.id() {
                return; // the start-up animation window
            }
            match event {
                WindowEvent::CloseRequested => {
                    engine.flush20();
                    event_loop.exit()
                }
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                    engine.layout();
                    engine.broadcast();
                }
                WindowEvent::ThemeChanged(_) => engine.apply_preferences(),
                WindowEvent::Moved(_) => {
                    engine.layout_downloads30();
                    engine.layout_history30();
                    engine.layout_bookmarks30();
                    engine.layout_settings30();
                    engine.layout_newtab30();
                    engine.layout_page30();
                }
                _ => {}
            }
        }
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(engine) = &mut self.engine {
            engine.tick();
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(
            Instant::now()
                + Duration::from_millis(
                    if self
                        .engine
                        .as_ref()
                        .is_some_and(|e| e.store.preferences.mouse_gestures || e.extra.animating() || e.sliding28() || e.splash_active23())
                    {
                        16
                    } else {
                        1000
                    },
                ),
        ));
    }
}
/// Tests placed on another screen (ORBIT_TEST_WINDOW_AT) never pull Orbit in
/// front of what the user is doing; normal runs always may.
pub(crate) fn may_focus30() -> bool {
    static QUIET: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    !*QUIET.get_or_init(|| std::env::var_os("ORBIT_TEST_DATA").is_some() && std::env::var_os("ORBIT_TEST_WINDOW_AT").is_some())
}

/// SetForegroundWindow, unless a quiet test run forbids taking the focus.
pub(crate) unsafe fn foreground30(hwnd: windows::Win32::Foundation::HWND) -> windows::core::BOOL {
    if may_focus30() { unsafe { windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd) } } else { windows::core::BOOL(0) }
}

fn main() {
    features29::wait_for_restart();
    // one taskbar button and name ("Orbit Browser"), matching the installer's shortcuts
    unsafe {
        let _ = windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(&windows::core::HSTRING::from(features24::APP_ID));
    }
    let custom = std::env::var_os("ORBIT_TEST_DATA");
    let incognito = private::enabled();
    let private_dir = if incognito {
        Some(private::directory())
    } else {
        None
    };
    let _private_lock = private_dir.as_deref().and_then(private::hold);
    {
        let current = private_dir.clone();
        std::thread::spawn(move || private::sweep(current.as_deref()));
    }
    let base = profiles::base();
    let selected = profiles::selected();
    let dir = if let Some(dir) = private_dir.clone() {
        dir
    } else {
        let Ok(dir) = profiles::directory(&base, &selected) else {
            return;
        };
        if selected != "default" {
            let manager = profiles::Manager::new(false);
            if !manager.rows.iter().any(|p| p.id == selected) || manager.error.is_some() {
                return;
            }
        }
        dir
    };
    let _profile_lock = if incognito || features23::secondary() {
        None
    } else {
        let Some(lock) = profiles::acquire(&base, &selected) else {
            experience16::queue_arguments(&dir);
            return;
        };
        Some(lock)
    };
    if !incognito
        && selected == "default"
        && custom.is_none()
        && !dir.join("preferences.json").exists()
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let old = PathBuf::from(appdata).join("Orbit");
            let _ = std::fs::create_dir_all(&dir);
            for file in ["preferences.json", "bookmarks.json", "history.json"] {
                if old.join(file).exists() && !dir.join(file).exists() {
                    let _ = std::fs::copy(old.join(file), dir.join(file));
                }
            }
        }
    }
    let event_loop = EventLoop::<Event>::with_user_event()
        .build()
        .expect("Nie można uruchomić pętli zdarzeń");
    let mut app = Orbit {
        engine: None,
        proxy: event_loop.create_proxy(),
        store: Some(if incognito {
            private::store(dir)
        } else {
            Store::read(dir)
        }),
    };
    let _ = event_loop.run_app(&mut app);
    drop(app);
    drop(_private_lock);
    if let Some(dir) = private_dir {
        let _ = private::cleanup(&dir);
    }
}
