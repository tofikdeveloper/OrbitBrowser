use std::borrow::Cow;
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};
use wry::http::{Request, Response};
/// Interface translations (Polish source text → other languages).
pub const LOCALES16: &[u8] = include_bytes!("../ui/locales16.js");
/// Orbit's pages; also the source of the icon symbols used by native menus.
pub const INTERNAL_HTML: &[u8] = include_bytes!("../ui/internal.html");

fn images() -> &'static Mutex<HashMap<String, Vec<u8>>> {
    static IMAGES: OnceLock<Mutex<HashMap<String, Vec<u8>>>> = OnceLock::new();
    IMAGES.get_or_init(|| Mutex::new(HashMap::new()))
}
pub fn put_image(key: String, bytes: Vec<u8>) {
    if let Ok(mut map) = images().lock() {
        map.insert(key, bytes);
    }
}
pub fn image(key: &str) -> Option<Vec<u8>> {
    images().lock().ok()?.get(key).cloned()
}
pub fn copy_image(from: &str, to: String) {
    if let Ok(mut map) = images().lock() {
        if let Some(bytes) = map.get(from).cloned() {
            map.insert(to, bytes);
        }
    }
}
pub fn remove_image(key: &str) {
    if let Ok(mut map) = images().lock() {
        map.remove(key);
    }
}

pub const PRIVATE_PAINT: &str = "(()=>{const paint=()=>{if(!document.documentElement)return false;Object.assign(document.documentElement.dataset,{incognito:'true',theme:'dark',browserColor:'neutral',wallpaper:'none'});return true;};if(!paint()){const o=new MutationObserver(()=>{if(paint())o.disconnect();});o.observe(document,{childList:true,subtree:true});}})();";
pub const BRIDGE: &str = include_str!("../ui/bridge.js");
pub fn response(_id: &str, request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let host = request
        .uri()
        .host()
        .unwrap_or("")
        .trim_start_matches("orbit.");
    let path = request.uri().path().trim_start_matches('/');
    if host == "assets" && path.starts_with("memory/") {
        let bytes = images()
            .lock()
            .ok()
            .and_then(|m| m.get(&path[7..]).cloned());
        return Response::builder()
            .status(if bytes.is_some() { 200 } else { 404 })
            .header(
                "Content-Type",
                if path[7..].starts_with("favicon-") || path[7..].starts_with("capture-") {
                    "image/png"
                } else {
                    "image/jpeg"
                },
            )
            .header("Cache-Control", "no-store")
            .header("Access-Control-Allow-Origin", "https://orbit.shell")
            .header("X-Content-Type-Options", "nosniff")
            .body(Cow::Owned(bytes.unwrap_or_default()))
            .unwrap();
    }
    let (body, mime, status): (&'static [u8], &str, u16) = match (host, path) {
        ("shell" | "assets", "features25.css") => (include_bytes!("../ui/features25.css"), "text/css", 200),
        ("shell", "features25-shell.js") => (include_bytes!("../ui/features25-shell.js"), "text/javascript", 200),
        ("assets", "features25-internal.js") => (include_bytes!("../ui/features25-internal.js"), "text/javascript", 200),
        ("assets", "features26.css") => (include_bytes!("../ui/features26.css"), "text/css", 200),
        ("assets", "features26-internal.js") => (include_bytes!("../ui/features26-internal.js"), "text/javascript", 200),
        ("shell" | "assets", "features27.css") => (include_bytes!("../ui/features27.css"), "text/css", 200),
        ("assets", "features27-internal.js") => (include_bytes!("../ui/features27-internal.js"), "text/javascript", 200),
        ("shell", "features27-shell.js") => (include_bytes!("../ui/features27-shell.js"), "text/javascript", 200),
        ("shell" | "assets", "features28.css") => (include_bytes!("../ui/features28.css"), "text/css", 200),
        ("shell" | "assets", "features28-common.js") => (include_bytes!("../ui/features28-common.js"), "text/javascript", 200),
        ("assets", "features28-internal.js") => (include_bytes!("../ui/features28-internal.js"), "text/javascript", 200),
        ("shell", "features28-shell.js") => (include_bytes!("../ui/features28-shell.js"), "text/javascript", 200),
        ("shell" | "assets", "features29.css") => (include_bytes!("../ui/features29.css"), "text/css", 200),
        ("assets", "features29-internal.js") => (include_bytes!("../ui/features29-internal.js"), "text/javascript", 200),
        ("shell", "features29-shell.js") => (include_bytes!("../ui/features29-shell.js"), "text/javascript", 200),
        ("shell" | "assets", "features23.css") => (include_bytes!("../ui/features23.css"), "text/css", 200),
        ("shell" | "assets", "contrast24.js") => (include_bytes!("../ui/contrast24.js"), "text/javascript", 200),
        ("shell", "features23-shell.js") => (include_bytes!("../ui/features23-shell.js"), "text/javascript", 200),
        ("assets", "features23-internal.js") => (include_bytes!("../ui/features23-internal.js"), "text/javascript", 200),
        ("shell", "panels/inspector") => (include_bytes!("../ui/inspector23.html"), "text/html", 200),
        ("shell", "inspector23.css") => (include_bytes!("../ui/inspector23.css"), "text/css", 200),
        ("shell", "inspector23.js") => (include_bytes!("../ui/inspector23.js"), "text/javascript", 200),
        ("shell" | "assets", "features22.css") => {
            (include_bytes!("../ui/features22.css"), "text/css", 200)
        }
        ("shell", "features22-shell.js") => (
            include_bytes!("../ui/features22-shell.js"),
            "text/javascript",
            200,
        ),
        ("assets", "features22-internal.js") => (
            include_bytes!("../ui/features22-internal.js"),
            "text/javascript",
            200,
        ),
        ("shell" | "assets", "features20.css") => {
            (include_bytes!("../ui/features20.css"), "text/css", 200)
        }
        ("shell", "features20-shell.js") => (
            include_bytes!("../ui/features20-shell.js"),
            "text/javascript",
            200,
        ),
        ("assets", "features20-internal.js") => (
            include_bytes!("../ui/features20-internal.js"),
            "text/javascript",
            200,
        ),
        ("shell" | "assets", "features19.css") => {
            (include_bytes!("../ui/features19.css"), "text/css", 200)
        }
        ("shell", "features19-shell.js") => (
            include_bytes!("../ui/features19-shell.js"),
            "text/javascript",
            200,
        ),
        ("assets", "features19-internal.js") => (
            include_bytes!("../ui/features19-internal.js"),
            "text/javascript",
            200,
        ),
        ("shell" | "assets", "features18.css") => {
            (include_bytes!("../ui/features18.css"), "text/css", 200)
        }
        ("shell", "features18-shell.js") => (
            include_bytes!("../ui/features18-shell.js"),
            "text/javascript",
            200,
        ),
        ("assets", "features18-internal.js") => (
            include_bytes!("../ui/features18-internal.js"),
            "text/javascript",
            200,
        ),
        ("shell" | "assets", "features17.css") => {
            (include_bytes!("../ui/features17.css"), "text/css", 200)
        }
        ("shell", "features17-shell.js") => (
            include_bytes!("../ui/features17-shell.js"),
            "text/javascript",
            200,
        ),
        ("assets", "features17-internal.js") => (
            include_bytes!("../ui/features17-internal.js"),
            "text/javascript",
            200,
        ),
        ("shell" | "assets", "locales16.js") => {
            (LOCALES16, "text/javascript", 200)
        }
        ("shell" | "assets", "i18n16.js") => {
            (include_bytes!("../ui/i18n16.js"), "text/javascript", 200)
        }
        ("shell" | "assets", "experience16.css") => {
            (include_bytes!("../ui/experience16.css"), "text/css", 200)
        }
        ("shell" | "assets", "experience16-common.js") => (
            include_bytes!("../ui/experience16-common.js"),
            "text/javascript",
            200,
        ),
        ("shell" | "assets", "experience16-shell.js") => (
            include_bytes!("../ui/experience16-shell.js"),
            "text/javascript",
            200,
        ),
        ("shell" | "assets", "experience16-internal.js") => (
            include_bytes!("../ui/experience16-internal.js"),
            "text/javascript",
            200,
        ),
        ("shell" | "assets", "branding/application.png") => (
            include_bytes!("../ui/branding/application.png"),
            "image/png",
            200,
        ),
        ("shell" | "assets", "branding/light.png") => {
            (include_bytes!("../ui/branding/light.png"), "image/png", 200)
        }
        ("shell" | "assets", "branding/dark.png") => {
            (include_bytes!("../ui/branding/dark.png"), "image/png", 200)
        }
        ("assets", "groups15.js") => (include_bytes!("../ui/groups15.js"), "text/javascript", 200),
        ("assets", "themes15.js") => (include_bytes!("../ui/themes15.js"), "text/javascript", 200),
        ("shell" | "assets", "features15.css") => {
            (include_bytes!("../ui/features15.css"), "text/css", 200)
        }
        ("shell", "features15-shell.js") => (
            include_bytes!("../ui/features15-shell.js"),
            "text/javascript",
            200,
        ),
        ("shell" | "assets", "features14.css") => {
            (include_bytes!("../ui/features14.css"), "text/css", 200)
        }
        ("assets", "features14-internal.js") => (
            include_bytes!("../ui/features14-internal.js"),
            "text/javascript",
            200,
        ),
        ("shell" | "assets", "orbit-logo.svg") => {
            (include_bytes!("../ui/orbit-logo.svg"), "image/svg+xml", 200)
        }
        ("shell" | "assets", "features13.css") => {
            (include_bytes!("../ui/features13.css"), "text/css", 200)
        }
        ("shell" | "assets", "gesture-page.js") => (
            include_bytes!("../ui/gesture-page.js"),
            "text/javascript",
            200,
        ),
        ("shell", "features13-shell.js") => (
            include_bytes!("../ui/features13-shell.js"),
            "text/javascript",
            200,
        ),
        ("assets", "features13-internal.js") => (
            include_bytes!("../ui/features13-internal.js"),
            "text/javascript",
            200,
        ),
        ("shell" | "assets", "features12.css") => {
            (include_bytes!("../ui/features12.css"), "text/css", 200)
        }
        ("shell" | "assets", "favicons.js") => {
            (include_bytes!("../ui/favicons.js"), "text/javascript", 200)
        }
        ("shell", "profiles-shell.js") => (
            include_bytes!("../ui/profiles-shell.js"),
            "text/javascript",
            200,
        ),
        ("assets", "profiles-internal.js") => (
            include_bytes!("../ui/profiles-internal.js"),
            "text/javascript",
            200,
        ),
        ("shell" | "assets", "features11.css") => {
            (include_bytes!("../ui/features11.css"), "text/css", 200)
        }
        ("shell", "features11-shell.js") => (
            include_bytes!("../ui/features11-shell.js"),
            "text/javascript",
            200,
        ),
        ("assets", "features11-internal.js") => (
            include_bytes!("../ui/features11-internal.js"),
            "text/javascript",
            200,
        ),
        ("shell" | "assets", "incognito.css") => {
            (include_bytes!("../ui/incognito.css"), "text/css", 200)
        }
        ("shell", "incognito.js") => (include_bytes!("../ui/incognito.js"), "text/javascript", 200),
        ("shell", "frost.js") => (include_bytes!("../ui/frost.js"), "text/javascript", 200),
        ("shell", "index.html") => (include_bytes!("../ui/index.html"), "text/html", 200),
        ("shell" | "assets", "tabs.css") => (include_bytes!("../ui/tabs.css"), "text/css", 200),
        ("shell", "tabs.js") => (include_bytes!("../ui/tabs.js"), "text/javascript", 200),
        ("assets", "tab-panel.js") => {
            (include_bytes!("../ui/tab-panel.js"), "text/javascript", 200)
        }
        ("shell" | "assets", "personal.css") => {
            (include_bytes!("../ui/personal.css"), "text/css", 200)
        }
        ("shell" | "assets", "theme.js") => {
            (include_bytes!("../ui/theme.js"), "text/javascript", 200)
        }
        ("shell", "start.js") => (include_bytes!("../ui/start.js"), "text/javascript", 200),
        ("assets", "personal.js") => (include_bytes!("../ui/personal.js"), "text/javascript", 200),
        ("assets", "wallpapers/orion.jpg") => (
            include_bytes!("../ui/wallpapers/orion.jpg"),
            "image/jpeg",
            200,
        ),
        ("assets", "wallpapers/earth.jpg") => (
            include_bytes!("../ui/wallpapers/earth.jpg"),
            "image/jpeg",
            200,
        ),
        ("assets", "wallpapers/galaxy.jpg") => (
            include_bytes!("../ui/wallpapers/galaxy.jpg"),
            "image/jpeg",
            200,
        ),
        ("assets", "wallpapers/moon.jpg") => (
            include_bytes!("../ui/wallpapers/moon.jpg"),
            "image/jpeg",
            200,
        ),
        ("shell", p) if p.starts_with("panels/") && !p.contains('.') => {
            (INTERNAL_HTML, "text/html", 200)
        }
        ("pages", p) if !p.contains('.') => {
            (INTERNAL_HTML, "text/html", 200)
        }
        ("shell" | "assets", "styles.css") => (include_bytes!("../ui/styles.css"), "text/css", 200),
        ("shell" | "assets", "refined.css") => {
            (include_bytes!("../ui/refined.css"), "text/css", 200)
        }
        ("shell" | "assets", "features.css") => {
            (include_bytes!("../ui/features.css"), "text/css", 200)
        }
        ("shell", "features.js") => (include_bytes!("../ui/features.js"), "text/javascript", 200),
        ("shell" | "assets", "workspace.css") => {
            (include_bytes!("../ui/workspace.css"), "text/css", 200)
        }
        ("shell", "workspace-shell.js") => (
            include_bytes!("../ui/workspace-shell.js"),
            "text/javascript",
            200,
        ),
        ("assets", "workspace-internal.js") => (
            include_bytes!("../ui/workspace-internal.js"),
            "text/javascript",
            200,
        ),
        ("assets", "protection.js") => (
            include_bytes!("../ui/protection.js"),
            "text/javascript",
            200,
        ),
        ("shell", "renderer.js") => (include_bytes!("../ui/renderer.js"), "text/javascript", 200),
        ("shell", "panels.js") => (include_bytes!("../ui/panels.js"), "text/javascript", 200),
        ("shell" | "assets", "panels.css") => (include_bytes!("../ui/panels.css"), "text/css", 200),
        ("assets", "extensions.js") => (
            include_bytes!("../ui/extensions.js"),
            "text/javascript",
            200,
        ),
        ("shell", "sidebar.js") => (include_bytes!("../ui/sidebar.js"), "text/javascript", 200),
        ("shell", "sidebar.css") => (include_bytes!("../ui/sidebar.css"), "text/css", 200),
        ("assets", "control.js") => (include_bytes!("../ui/control.js"), "text/javascript", 200),
        ("assets", "control.css") => (include_bytes!("../ui/control.css"), "text/css", 200),
        ("assets", "internal.css") => (include_bytes!("../ui/internal.css"), "text/css", 200),
        ("assets", "internal.js") => (include_bytes!("../ui/internal.js"), "text/javascript", 200),
        ("assets", "icon.png") => (include_bytes!("../ui/icon.png"), "image/png", 200),
        _ => (b"Not found", "text/plain", 404),
    };
    Response::builder().status(status)
        .header("Content-Type",format!("{mime}; charset=utf-8"))
        .header("X-Content-Type-Options","nosniff")
        .header("Content-Security-Policy","default-src 'none'; script-src 'self' https://orbit.assets; style-src 'self' https://orbit.assets; img-src 'self' https://orbit.assets data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'")
        .header("X-Frame-Options","DENY")
        .body(Cow::Borrowed(body)).unwrap()
}
