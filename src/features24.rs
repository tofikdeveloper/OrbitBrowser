//! Orbit 0.23.2: wider, resizable side panels (Discord DMs fit), quiet context
//! menus on Orbit's own interface, the desktop start-up animation and one UI
//! scale on every screen (DPI, multi-monitor, Windows "make text bigger").
use super::*;
use webview2_com::{ContextMenuRequestedEventHandler, Microsoft::Web::WebView2::Win32::*};
use windows::core::{Interface, PWSTR};
use winit::dpi::{LogicalPosition, PhysicalPosition};
use winit::platform::windows::WindowAttributesExtWindows;
use winit::window::WindowLevel;

/// Windows taskbar identity; the installer gives its shortcuts the same one.
pub const APP_ID: &str = "Orbit.Browser";

#[derive(Default)]
pub struct Extra24 {
    /// Saved side-panel widths per service (discord, whatsapp…).
    widths: Option<HashMap<String, f64>>,
    /// Zoom applied to each side panel (service id → factor).
    zooms: RefCell<HashMap<u64, f64>>,
    /// Orbit UI CSS pixel → window logical pixel (1 when everything agrees).
    css: f64,
    /// Last pinned rasterization scale and the views it was applied to.
    pinned: RefCell<(f64, Vec<usize>)>,
    splash: Option<(Window, WebView)>,
    splash_at: Option<Instant>,
    splash_stage: u8,
}

/// Menu entries that make no sense on Orbit's own interface.
const NOISE: [&str; 24] = [
    "back", "forward", "reload", "saveAs", "print", "createQrCode", "share", "webCapture", "inspectElement", "openLinkInNewWindow",
    "openLinkInProfile", "readAloud", "translate", "saveImageAs", "saveLinkAs", "saveMediaAs", "saveFrameAs", "viewPageSource",
    "openLinkInNewTab", "copyLinkToHighlight", "addToCollections", "openLinkInNewInPrivateWindow", "other", "loop",
];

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

/// The webview is showing one of Orbit's own pages.
pub fn internal_source(core: &ICoreWebView2) -> bool {
    let mut raw = PWSTR::null();
    unsafe { core.Source(&mut raw).is_ok() && native_internal(&take(raw)) }
}

/// Trims the native menu to editing commands (copy, paste…); with nothing
/// left no menu opens at all. `only_internal`: web pages keep their menu.
fn trim(view: &WebView, only_internal: bool) {
    unsafe {
        let Ok(core) = view.webview().cast::<ICoreWebView2_11>() else { return };
        let _ = core.add_ContextMenuRequested(
            &ContextMenuRequestedEventHandler::create(Box::new(move |sender, args| {
                let Some(args) = args else { return Ok(()) };
                if only_internal && !sender.as_ref().is_some_and(internal_source) {
                    return Ok(());
                }
                let items = args.MenuItems()?;
                let mut count = 0u32;
                items.Count(&mut count)?;
                let mut i = 0;
                while i < count {
                    let item = items.GetValueAtIndex(i)?;
                    let mut raw = PWSTR::null();
                    item.Name(&mut raw)?;
                    let name = take(raw);
                    if NOISE.contains(&name.as_str()) || name.starts_with("save") || name.starts_with("openLink") {
                        items.RemoveValueAtIndex(i)?;
                        count -= 1;
                    } else {
                        i += 1;
                    }
                }
                // no leading, trailing or doubled separators
                let separator = |i: u32| -> windows::core::Result<bool> {
                    let mut kind = COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND::default();
                    items.GetValueAtIndex(i)?.Kind(&mut kind)?;
                    Ok(kind == COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR)
                };
                let mut i = 0;
                while i < count {
                    if separator(i)? && (i == 0 || i + 1 == count || separator(i + 1)?) {
                        items.RemoveValueAtIndex(i)?;
                        count -= 1;
                    } else {
                        i += 1;
                    }
                }
                if count == 0 {
                    args.SetHandled(true)?;
                }
                Ok(())
            })),
            &mut 0,
        );
    }
}

/// Orbit interface webviews: no browser menu (Back, Print, Save as…).
pub fn quiet_menu(view: &WebView) {
    trim(view, false);
}

/// Tabs: Orbit's own pages (new tab, settings…) get the quiet menu too.
pub fn quiet_internal_pages(view: &WebView) {
    trim(view, true);
}

/// Pins a webview's CSS pixel to the window's logical pixel. WebView2 would
/// otherwise also apply the Windows text size or another monitor's scale,
/// and Orbit's interface would no longer line up with the pages.
fn pin_scale(view: &WebView, scale: f64) {
    unsafe {
        if let Ok(c) = view.controller().cast::<ICoreWebView2Controller3>() {
            let _ = c.SetShouldDetectMonitorScaleChanges(false);
            let _ = c.SetRasterizationScale(scale);
        }
    }
}

fn raster_scale(view: &WebView) -> f64 {
    unsafe {
        view.controller()
            .cast::<ICoreWebView2Controller3>()
            .ok()
            .and_then(|c| {
                let mut s = 0.0;
                c.RasterizationScale(&mut s).ok().map(|_| s)
            })
            .unwrap_or(0.0)
    }
}

/// Simulated mismatch for tests (as on a PC with "make text bigger").
fn test_text_scale() -> f64 {
    std::env::var("ORBIT_TEST_TEXT_SCALE").ok().and_then(|s| s.parse::<f64>().ok()).filter(|s| (0.5..=3.0).contains(s)).unwrap_or(1.0)
}

fn splash_enabled(store: &Store) -> bool {
    store.preferences.startup_animation
        && !features23::secondary()
        && !private::enabled()
        && (std::env::var_os("ORBIT_TEST_DATA").is_none() || std::env::var_os("ORBIT_TEST_SPLASH").is_some())
}

/// The main window waits hidden while the start-up animation plays.
pub fn splash_wanted(store: &Store) -> bool {
    splash_enabled(store) && std::env::var_os("ORBIT_TEST_SPLASH").is_none()
}

/// Which service a side panel shows; widths are remembered per service.
pub fn service_key(url: &str) -> String {
    let host = url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
    for (needle, key) in [
        ("discord.com", "discord"),
        ("whatsapp.com", "whatsapp"),
        ("messenger.com", "messenger"),
        ("facebook.com", "messenger"),
        ("telegram.org", "telegram"),
        ("slack.com", "slack"),
        ("teams.microsoft.com", "teams"),
        ("teams.live.com", "teams"),
        ("instagram.com", "instagram"),
        ("spotify.com", "spotify"),
    ] {
        if host == needle || host.ends_with(&format!(".{needle}")) {
            return key.into();
        }
    }
    host
}

/// (default width, narrowest layout the site needs in CSS px; 0 = any).
fn service_size(key: &str) -> (f64, f64) {
    match key {
        "discord" => (860.0, 940.0),
        "slack" | "teams" => (820.0, 860.0),
        "whatsapp" => (760.0, 760.0),
        "messenger" => (700.0, 700.0),
        "telegram" => (440.0, 0.0),
        "spotify" => (820.0, 800.0),
        _ => (420.0, 0.0),
    }
}

/// Zoom that lets a site's full layout fit a narrow panel.
pub fn fit_zoom(width: f64, need: f64) -> f64 {
    if need <= 0.0 { 1.0 } else { ((width / need * 100.0).floor() / 100.0).clamp(0.67, 1.0) }
}

const SPLASH: &str = r##"<!doctype html><html><head><meta charset="utf-8"><style>
html,body{margin:0;height:100%;background:transparent;overflow:hidden;user-select:none;cursor:default}
body{display:grid;place-items:center;font-family:"Segoe UI Variable Display","Segoe UI",system-ui,sans-serif}
.stage{position:relative;display:grid;place-items:center;transition:opacity .55s ease,transform .6s cubic-bezier(.4,0,.2,1)}
.stage.out{opacity:0;transform:scale(1.06)}
.word{display:flex;gap:.02em;font-size:128px;font-weight:650;letter-spacing:-.02em;line-height:1}
.word span{display:inline-block;opacity:0;transform:translateY(26px) scale(.92);filter:blur(14px);
 background:linear-gradient(135deg,#fff 5%,#a5b4fc 50%,#22d3ee 100%);-webkit-background-clip:text;background-clip:text;color:transparent;
}
.go .word span{animation:in .7s cubic-bezier(.2,.8,.2,1) forwards;animation-delay:calc(var(--i)*120ms)}
@keyframes in{to{opacity:1;transform:none;filter:blur(0) drop-shadow(0 0 1.5px rgba(15,23,42,.9)) drop-shadow(0 4px 18px rgba(15,23,42,.6)) drop-shadow(0 0 26px rgba(129,140,248,.6))}}
svg{position:absolute;inset:-60px -90px;width:calc(100% + 180px);height:calc(100% + 120px);overflow:visible;pointer-events:none}
ellipse{fill:none;stroke:url(#g);stroke-width:2.2;stroke-linecap:round;stroke-dasharray:1400;stroke-dashoffset:1400;opacity:.9;filter:drop-shadow(0 0 6px rgba(103,232,249,.7))}
.go ellipse{animation:ring 1.25s .15s cubic-bezier(.6,0,.2,1) forwards}
@keyframes ring{to{stroke-dashoffset:0}}
circle{fill:#e0f2fe;opacity:0;filter:drop-shadow(0 0 8px #67e8f9)}
.go circle{animation:dot 1.25s .15s cubic-bezier(.6,0,.2,1) forwards}
@keyframes dot{0%{opacity:0}20%{opacity:1}100%{opacity:1;offset-distance:100%}}
circle{offset-path:path("M 455 130 A 330 92 0 1 1 454.9 130");offset-distance:0%}
</style></head><body><div class="stage" id="s"><svg viewBox="0 0 650 260" preserveAspectRatio="none"><defs><linearGradient id="g" x1="0" x2="1"><stop offset="0" stop-color="#818cf8" stop-opacity=".1"/><stop offset=".6" stop-color="#a5b4fc"/><stop offset="1" stop-color="#67e8f9"/></linearGradient></defs><ellipse cx="325" cy="130" rx="300" ry="82" transform="rotate(-8 325 130)"/><circle r="5" cx="0" cy="0"/></svg>
<div class="word" aria-label="Orbit"><span style="--i:0">O</span><span style="--i:1">r</span><span style="--i:2">b</span><span style="--i:3">i</span><span style="--i:4">t</span></div></div>
<script>window.go=()=>document.body.classList.add('go');window.out=()=>document.getElementById('s').classList.add('out');</script></body></html>"##;

impl Engine {
    pub fn css23(&self) -> f64 {
        if self.x24.css > 0.0 { self.x24.css } else { 1.0 }
    }

    pub fn state24(&self) -> Value {
        json!({
            "cssScale": self.css23(),
            "rasterScale": raster_scale(&self.chrome),
            "windowScale": self.window.scale_factor(),
            "splash": self.x24.splash.is_some(),
            "splashStage": self.x24.splash_stage,
            "socialZoom": self.social_panels.iter().find(|p| self.active_social.as_deref() == Some(&p.id)).and_then(|p| self.x24.zooms.borrow().get(&p.service_id).copied()),
        })
    }

    fn widths24(&mut self) -> &mut HashMap<String, f64> {
        if self.x24.widths.is_none() {
            let saved = std::fs::read_to_string(self.store.dir.join("social-widths.json"))
                .ok()
                .and_then(|s| serde_json::from_str::<HashMap<String, f64>>(&s).ok())
                .unwrap_or_default();
            self.x24.widths = Some(saved);
        }
        self.x24.widths.as_mut().unwrap()
    }

    fn panel_url24(&self, id: &str) -> Option<String> {
        if let Some(p) = self.social_panels.iter().find(|p| p.id == id) {
            return Some(p.initial_url.clone());
        }
        self.store.preferences.social_shortcuts.iter().find(|s| s.id == id).cloned().or_else(|| self.known_shortcut(id)).map(|s| s.url)
    }

    fn width_for24(&mut self, id: &str) -> f64 {
        let key = self.panel_url24(id).map(|u| service_key(&u)).unwrap_or_default();
        let fallback = service_size(&key).0;
        self.widths24().get(&key).copied().unwrap_or(fallback).clamp(300.0, 1400.0)
    }

    /// Runs after the side panels were laid out: sites that need a wider
    /// layout (Discord's DM list + chat) are zoomed out to fit.
    pub fn layout24(&self) {
        let width = self.panel_width();
        for panel in &self.social_panels {
            if self.active_social.as_deref() != Some(&panel.id) {
                continue;
            }
            let zoom = fit_zoom(width - 6.0, service_size(&service_key(&panel.initial_url)).1);
            let mut zooms = self.x24.zooms.borrow_mut();
            if zooms.get(&panel.service_id) != Some(&zoom) {
                zooms.insert(panel.service_id, zoom);
                unsafe {
                    let _ = panel.view.controller().SetZoomFactor(zoom);
                }
            }
        }
    }

    /// Re-pins every Orbit interface webview when the window's scale changes
    /// or a new one appears.
    fn pin24(&self) {
        let scale = self.window.scale_factor() * test_text_scale();
        let views: Vec<&WebView> = [Some(&self.chrome), self.app_panel.as_ref().map(|p| &p.view), self.x22.omni.as_ref(), self.x23.dev_view(), self.x23.hint_view()]
            .into_iter()
            .flatten()
            .collect();
        let ids: Vec<usize> = views.iter().map(|v| v.controller().as_raw() as usize).collect();
        let mut pinned = self.x24.pinned.borrow_mut();
        if pinned.0 == scale && pinned.1 == ids {
            return;
        }
        for v in &views {
            pin_scale(v, scale);
        }
        *pinned = (scale, ids);
    }

    pub fn splash_active23(&self) -> bool {
        self.x24.splash.is_some()
    }

    /// Transparent, frameless "Orbit" word animated on the desktop while the
    /// browser starts in the background.
    pub fn start_splash23(&mut self, event_loop: &ActiveEventLoop) {
        if !splash_enabled(&self.store) {
            return;
        }
        let size = LogicalSize::new(720.0, 340.0);
        let test = std::env::var_os("ORBIT_TEST_SPLASH").is_some();
        let monitor = if test { self.window.current_monitor() } else { event_loop.primary_monitor().or_else(|| self.window.current_monitor()) };
        let mut attributes = Window::default_attributes()
            .with_title("Orbit")
            .with_inner_size(size)
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_visible(false)
            .with_active(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_skip_taskbar(true);
        if test {
            // tests: over Orbit's own window, never over the user's desktop
            if let Ok(p) = self.window.outer_position() {
                let sf = self.window.scale_factor();
                let s = self.window.outer_size().to_logical::<f64>(sf);
                let pos = p.to_logical::<f64>(sf);
                attributes = attributes.with_position(LogicalPosition::new(pos.x + (s.width - size.width) / 2.0, pos.y + (s.height - size.height) / 2.0));
            }
        } else if let Some(m) = monitor {
            let sf = m.scale_factor();
            let (mw, mh) = (m.size().width as f64, m.size().height as f64);
            let p = m.position();
            attributes = attributes.with_position(PhysicalPosition::new(p.x + ((mw - size.width * sf) / 2.0) as i32, p.y + ((mh - size.height * sf) / 2.0) as i32));
        }
        let Ok(window) = event_loop.create_window(attributes) else {
            self.window.set_visible(true);
            return;
        };
        let built = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_environment(self.chrome.environment())
            .with_profile_name("OrbitUI")
            .with_transparent(true)
            .with_background_color((0, 0, 0, 0))
            .with_focused(false)
            .with_devtools(false)
            .with_html(SPLASH)
            .with_navigation_handler(|url| url.starts_with("data:") || url == "about:blank")
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .build(&window);
        match built {
            Ok(view) => {
                quiet_menu(&view);
                pin_scale(&view, window.scale_factor());
                self.x24.splash = Some((window, view));
                self.x24.splash_at = Some(Instant::now());
                self.x24.splash_stage = 0;
            }
            Err(_) => self.window.set_visible(true),
        }
    }

    fn tick_splash24(&mut self) {
        let (Some((window, view)), Some(at)) = (&self.x24.splash, self.x24.splash_at) else { return };
        let t = at.elapsed().as_millis();
        if self.x24.splash_stage == 0 && t >= 160 {
            self.x24.splash_stage = 1;
            window.set_visible(true);
            let _ = view.evaluate_script("window.go?.()");
        } else if self.x24.splash_stage == 1 && t >= 1550 {
            self.x24.splash_stage = 2;
            let _ = view.evaluate_script("window.out?.()");
            if !self.window.is_visible().unwrap_or(true) {
                self.window.set_visible(true);
                if crate::may_focus30() { self.window.focus_window(); }
            }
            let _ = self.chrome.focus();
        } else if self.x24.splash_stage == 2 && t >= 2200 {
            self.x24.splash = None;
            self.x24.splash_at = None;
            self.x24.splash_stage = 3;
        }
    }

    pub fn tick24(&mut self) {
        self.pin24();
        self.tick_splash24();
    }

    pub fn action24(&mut self, action: &str, value: &Value) -> bool {
        match action {
            "social-open" => {
                // each service opens at its own width; the original handler continues
                if let Some(id) = value.as_str() {
                    if self.active_social.as_deref() != Some(id) {
                        self.social_width = self.width_for24(id);
                    }
                }
                false
            }
            "social-width23" => {
                let Some(id) = self.active_social.clone() else { return true };
                let w = value["w"].as_f64().unwrap_or(self.social_width) * self.css23();
                let w = w.clamp(300.0, 1400.0);
                self.social_width = w;
                if value["done"].as_bool() == Some(true) {
                    // remember the width the panel really got
                    let real = self.panel_width();
                    let key = self.panel_url24(&id).map(|u| service_key(&u)).unwrap_or_default();
                    if !key.is_empty() {
                        self.widths24().insert(key, real);
                        let widths = self.x24.widths.clone().unwrap_or_default();
                        self.save("social-widths", &widths);
                    }
                    self.social_width = real;
                }
                self.layout();
                self.broadcast();
                true
            }
            "ui-scale23" => {
                let w = value["w"].as_f64().unwrap_or(0.0);
                if w >= 100.0 {
                    crate::shell30::MEASURED.store(true, std::sync::atomic::Ordering::Relaxed);
                    let logical = self.window.inner_size().to_logical::<f64>(self.window.scale_factor()).width;
                    let k = (logical / w).clamp(0.5, 3.0);
                    let k = if (k - 1.0).abs() < 0.015 { 1.0 } else { (k * 1000.0).round() / 1000.0 };
                    if (k - self.css23()).abs() > 0.001 {
                        self.x24.css = k;
                        self.layout();
                        self.broadcast();
                    }
                }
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
    fn side_panels_get_service_widths_and_fit_zoom() {
        assert_eq!(service_key("https://discord.com/app"), "discord");
        assert_eq!(service_key("https://web.whatsapp.com/"), "whatsapp");
        assert_eq!(service_key("https://www.messenger.com/"), "messenger");
        assert_eq!(service_key("https://example.org/x"), "example.org");
        assert!(service_size("discord").0 >= 820.0);
        assert_eq!(fit_zoom(940.0, 940.0), 1.0);
        assert_eq!(fit_zoom(1200.0, 940.0), 1.0);
        assert_eq!(fit_zoom(846.0, 940.0), 0.9);
        assert_eq!(fit_zoom(300.0, 940.0), 0.67);
        assert_eq!(fit_zoom(300.0, 0.0), 1.0);
    }
}
