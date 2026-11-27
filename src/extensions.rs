use crate::Event;
use base64::Engine as _;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{cell::RefCell, collections::HashMap, path::PathBuf, rc::Rc};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::{
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
        UI::Shell::*,
    },
    core::{BOOL, HSTRING, Interface, PWSTR},
};
use winit::{event_loop::EventLoopProxy, window::Window};
use wry::{WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};
#[derive(Default)]
pub struct Manager {
    keeper: Option<WebView>,
    profile: Option<ICoreWebView2Profile7>,
    handles: Rc<RefCell<Vec<(String, ICoreWebView2BrowserExtension)>>>,
    pub rows: Value,
    pub error: Option<String>,
    pub busy: bool,
    pending: Option<(PathBuf, String)>,
    preview: Option<Value>,
    catalog: HashMap<String, PathBuf>,
    data_dir: PathBuf,
}
fn take(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0.cast()));
        s
    }
}
impl Manager {
    pub fn import_sessions(&self, cookies: Vec<crate::imports::SessionCookie>) -> (usize, usize) {
        let total = cookies.len();
        let manager = self
            .profile
            .as_ref()
            .and_then(|p| unsafe { p.cast::<ICoreWebView2Profile5>().ok()?.CookieManager().ok() });
        let Some(manager) = manager else {
            return (0, total);
        };
        let mut added = 0;
        for c in cookies {
            let result = (|| -> windows::core::Result<()> {
                unsafe {
                    let cookie = manager.CreateCookie(
                        &HSTRING::from(c.name),
                        &HSTRING::from(c.value),
                        &HSTRING::from(c.host),
                        &HSTRING::from(c.path),
                    )?;
                    cookie.SetExpires(c.expiry)?;
                    cookie.SetIsSecure(c.secure)?;
                    cookie.SetIsHttpOnly(c.http_only)?;
                    cookie
                        .SetSameSite(COREWEBVIEW2_COOKIE_SAME_SITE_KIND(c.same_site.clamp(0, 2)))?;
                    manager.AddOrUpdateCookie(&cookie)
                }
            })();
            if result.is_ok() {
                added += 1;
            }
        }
        (added, total - added)
    }
    pub fn load(dir: &std::path::Path) -> Self {
        let mut manager = Self {
            data_dir: dir.to_path_buf(),
            rows: json!([]),
            ..Default::default()
        };
        manager.catalog = std::fs::read(dir.join("extension-catalog.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        // Recover extensions imported by Orbit 0.6, which did not yet save a catalog.
        if let Ok(entries) = std::fs::read_dir(dir.join("Extensions")) {
            for entry in entries.flatten().take(100) {
                let folder = entry.path().join("extension");
                if let Ok(raw) = std::fs::read(folder.join("manifest.json")) {
                    if let Ok(manifest) = serde_json::from_slice::<Value>(&raw) {
                        if let Some(key) = manifest["key"]
                            .as_str()
                            .and_then(|s| base64::engine::general_purpose::STANDARD.decode(s).ok())
                        {
                            let hash = Sha256::digest(key);
                            let id: String = hash[..16]
                                .iter()
                                .flat_map(|b| {
                                    [char::from(b'a' + (b >> 4)), char::from(b'a' + (b & 15))]
                                })
                                .collect();
                            manager.catalog.insert(id, folder);
                        }
                    }
                }
            }
        }
        manager
    }
    pub fn remember(&mut self, id: String, folder: PathBuf) {
        self.catalog.insert(id, folder);
        let _ = std::fs::write(
            self.data_dir.join("extension-catalog.json"),
            serde_json::to_vec_pretty(&self.catalog).unwrap_or_default(),
        );
    }
    pub fn enrich(&mut self, mut rows: Value) {
        if let Some(items) = rows.as_array_mut() {
            for item in items {
                let Some(dir) = item["id"].as_str().and_then(|id| self.catalog.get(id)) else {
                    continue;
                };
                let Ok(raw) = std::fs::read(dir.join("manifest.json")) else {
                    continue;
                };
                let Ok(data) = serde_json::from_slice::<Value>(&raw) else {
                    continue;
                };
                item["version"] = data["version"].clone();
                let action = if data["action"].is_object() {
                    &data["action"]
                } else {
                    &data["browser_action"]
                };
                item["popup"] = json!(safe_resource(
                    action["default_popup"].as_str().unwrap_or("")
                ));
                item["options"] = json!(safe_resource(
                    data["options_ui"]["page"]
                        .as_str()
                        .or(data["options_page"].as_str())
                        .unwrap_or("")
                ));
                let icons = if action["default_icon"].is_object() {
                    &action["default_icon"]
                } else {
                    &data["icons"]
                };
                let icon = action["default_icon"].as_str().or_else(|| {
                    ["32", "48", "16", "128"]
                        .iter()
                        .find_map(|k| icons[*k].as_str())
                });
                if let Some(path) = icon.and_then(safe_resource) {
                    let file = dir.join(path);
                    let mime = match file
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .as_str()
                    {
                        "png" => "image/png",
                        "webp" => "image/webp",
                        "jpg" | "jpeg" => "image/jpeg",
                        _ => continue,
                    };
                    if std::fs::metadata(&file).is_ok_and(|m| m.len() < 131072) {
                        if let Ok(bytes) = std::fs::read(file) {
                            item["icon"] = json!(format!(
                                "data:{mime};base64,{}",
                                base64::engine::general_purpose::STANDARD.encode(bytes)
                            ));
                        }
                    }
                }
            }
        }
        self.rows = rows;
    }
    pub fn page(&self, id: &str, options: bool) -> Option<String> {
        let item = self
            .rows
            .as_array()?
            .iter()
            .find(|v| v["id"] == id && v["enabled"] == true)?;
        let path = item[if options { "options" } else { "popup" }].as_str()?;
        let path = safe_resource(path)?;
        Some(format!("chrome-extension://{id}/{path}"))
    }
    pub fn attach(&mut self, mut other: Self) {
        self.profile = other.profile.take();
        self.keeper = other.keeper.take();
        if other.error.is_some() {
            self.error = other.error.take();
        }
    }
    pub fn mark_verified(&mut self) {
        if let Some(preview) = &mut self.preview {
            preview["verified"] = json!(true);
        }
    }
    pub fn new(context: &mut WebContext, chrome: &WebView, window: &Window) -> Self {
        let profile = (|| -> wry::Result<(ICoreWebView2Profile7, WebView)> {
            let view = WebViewBuilder::new_with_web_context(context)
                .with_environment(chrome.environment())
                .with_profile_name("OrbitWeb")
                .with_browser_extensions_enabled(true)
                .with_visible(false)
                .with_url("about:blank")
                .build_as_child(window)?;
            let profile = unsafe {
                view.webview()
                    .cast::<ICoreWebView2_13>()?
                    .Profile()?
                    .cast()?
            };
            Ok((profile, view))
        })();
        match profile {
            Ok((profile, view)) => Self {
                keeper: Some(view),
                profile: Some(profile),
                rows: json!([]),
                ..Default::default()
            },
            Err(e) => Self {
                error: Some(format!("Rozszerzenia są niedostępne: {e}")),
                rows: json!([]),
                ..Default::default()
            },
        }
    }
    pub fn bind(&mut self, view: &WebView) {
        match unsafe {
            view.webview()
                .cast::<ICoreWebView2_13>()
                .and_then(|v| v.Profile())
                .and_then(|p| p.cast::<ICoreWebView2Profile7>())
        } {
            Ok(profile) => {
                self.profile = Some(profile);
                self.keeper.take();
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }
    pub fn has_known_extensions(&self) -> bool {
        !self.catalog.is_empty()
    }
    pub fn has_profile(&self) -> bool {
        self.profile.is_some()
    }
    pub fn release(&mut self) {
        if !self.busy {
            self.keeper.take();
            self.profile.take();
            self.handles.borrow_mut().clear();
        }
    }
    pub fn state(&self) -> Value {
        json!({"items":self.rows.as_array().cloned().unwrap_or_default(),"error":self.error,"busy":self.busy,"preview":self.preview,"supported":self.profile.is_some()})
    }
    pub fn list(&self, proxy: EventLoopProxy<Event>) {
        let Some(profile) = &self.profile else { return };
        let handles = self.handles.clone();
        let p = proxy.clone();
        let result = unsafe {
            profile.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(
                Box::new(move |result, list| {
                    if let Err(error) = result {
                        let _ = p.send_event(Event::ExtensionFailed(error.to_string()));
                        return Ok(());
                    }
                    let mut rows = Vec::new();
                    let mut refs = Vec::new();
                    if let Some(list) = list {
                        let mut count = 0;
                        list.Count(&mut count)?;
                        for i in 0..count {
                            let extension = list.GetValueAtIndex(i)?;
                            let (mut id, mut name, mut enabled) =
                                (PWSTR::null(), PWSTR::null(), BOOL::default());
                            extension.Id(&mut id)?;
                            extension.Name(&mut name)?;
                            extension.IsEnabled(&mut enabled)?;
                            let id = take(id);
                            if [
                                "dgiklkfkllikcanfonkcabmbdfmgleag",
                                "mhjfbmdgcfjbbpaeojofohoefgiehjai",
                            ]
                            .contains(&id.as_str())
                            {
                                let _ = take(name);
                                continue;
                            }
                            rows.push(
                                json!({"id":id,"name":take(name),"enabled":enabled.as_bool()}),
                            );
                            refs.push((id, extension));
                        }
                    }
                    *handles.borrow_mut() = refs;
                    let _ = p.send_event(Event::Extensions(json!(rows)));
                    Ok(())
                }),
            ))
        };
        if let Err(e) = result {
            let _ = proxy.send_event(Event::ExtensionFailed(e.to_string()));
        }
    }
    pub fn preview(&mut self, path: &str) {
        let result = (|| -> std::result::Result<(PathBuf, String, Value), String> {
            let dir = PathBuf::from(path)
                .canonicalize()
                .map_err(|_| "Nie znaleziono folderu.")?;
            let file = dir.join("manifest.json");
            if std::fs::metadata(&file)
                .map_err(|_| "Wybierz folder z manifest.json.")?
                .len()
                > 1_048_576
            {
                return Err("Manifest jest za duży.".into());
            }
            let raw = std::fs::read_to_string(file).map_err(|_| "Nie można odczytać manifestu.")?;
            let data: Value =
                serde_json::from_str(&raw).map_err(|_| "Manifest nie jest poprawnym JSON.")?;
            let name = data["name"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or("Brak nazwy rozszerzenia.")?;
            if !matches!(data["manifest_version"].as_u64(), Some(2 | 3)) {
                return Err("Obsługiwane są manifesty Chromium 2 i 3.".into());
            }
            let mut permissions = Vec::new();
            for key in ["permissions", "host_permissions"] {
                if let Some(list) = data[key].as_array() {
                    for value in list {
                        if let Some(s) = value.as_str() {
                            permissions.push(s.to_string());
                        }
                    }
                }
            }
            if let Some(scripts) = data["content_scripts"].as_array() {
                for script in scripts {
                    if let Some(matches) = script["matches"].as_array() {
                        for v in matches {
                            if let Some(s) = v.as_str() {
                                permissions.push(s.into());
                            }
                        }
                    }
                }
            }
            permissions.sort();
            permissions.dedup();
            let mut resolved = name.to_string();
            if let Some(message) = name
                .strip_prefix("__MSG_")
                .and_then(|s| s.strip_suffix("__"))
            {
                if let Some(locale) = data["default_locale"].as_str().filter(|s| {
                    s.len() < 36
                        && s.chars()
                            .all(|c| c.is_ascii_alphanumeric() || "_-".contains(c))
                }) {
                    let file = dir.join("_locales").join(locale).join("messages.json");
                    if std::fs::metadata(&file).is_ok_and(|m| m.len() < 2 * 1048576) {
                        if let Ok(raw) = std::fs::read_to_string(file) {
                            if let Ok(messages) = serde_json::from_str::<Value>(&raw) {
                                if let Some(value) = messages[message]["message"].as_str() {
                                    resolved = value.into();
                                }
                            }
                        }
                    }
                }
            }
            let preview = json!({"name":resolved,"version":data["version"],"permissions":permissions,"path":dir.to_string_lossy()});
            Ok((dir, raw, preview))
        })();
        match result {
            Ok((dir, raw, preview)) => {
                self.pending = Some((dir, raw));
                self.preview = Some(preview);
                self.error = None;
            }
            Err(error) => {
                self.pending = None;
                self.preview = None;
                self.error = Some(error)
            }
        }
    }
    pub fn cancel(&mut self) {
        self.pending = None;
        self.preview = None;
    }
    pub fn install(&mut self, proxy: EventLoopProxy<Event>) {
        if self.busy {
            return;
        }
        let Some((dir, raw)) = self.pending.take() else {
            return;
        };
        self.preview = None;
        if std::fs::read_to_string(dir.join("manifest.json"))
            .ok()
            .as_deref()
            != Some(&raw)
        {
            self.error = Some("Manifest zmienił się. Wybierz folder ponownie.".into());
            return;
        }
        let Some(profile) = &self.profile else { return };
        let p = proxy.clone();
        self.busy = true;
        self.error = None;
        let result = unsafe {
            profile.AddBrowserExtension(
                &HSTRING::from(dir.as_os_str()),
                &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(
                    move |result, extension| {
                        if result.is_ok() {
                            if let Some(extension) = extension {
                                let mut id = PWSTR::null();
                                if extension.Id(&mut id).is_ok() {
                                    let _ =
                                        p.send_event(Event::ExtensionAdded(take(id), dir.clone()));
                                }
                            }
                        }
                        let _ =
                            p.send_event(Event::ExtensionDone(result.err().map(|e| e.to_string())));
                        Ok(())
                    },
                )),
            )
        };
        if let Err(e) = result {
            self.busy = false;
            self.error = Some(e.to_string());
        }
    }
    pub fn change(&mut self, value: &Value, remove: bool, proxy: EventLoopProxy<Event>) {
        if self.busy {
            return;
        }
        let Some(profile) = self.profile.clone() else {
            self.error = Some("Nie można otworzyć profilu dodatków.".into());
            return;
        };
        let id = value["id"].as_str().unwrap_or("").to_string();
        let enabled = value["enabled"].as_bool().unwrap_or(false);
        let error_proxy = proxy.clone();
        self.busy = true;
        self.error = None;
        let result = unsafe {
            profile.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(
                Box::new(move |result, list| {
                    if let Err(e) = result {
                        let _ = proxy.send_event(Event::ExtensionDone(Some(e.to_string())));
                        return Ok(());
                    }
                    if let Some(list) = list {
                        let mut count = 0;
                        list.Count(&mut count)?;
                        for index in 0..count {
                            let extension = list.GetValueAtIndex(index)?;
                            let mut key = PWSTR::null();
                            extension.Id(&mut key)?;
                            if take(key) != id {
                                continue;
                            }
                            let p = proxy.clone();
                            let changed = if remove {
                                extension.Remove(&BrowserExtensionRemoveCompletedHandler::create(
                                    Box::new(move |r| {
                                        let _ = p.send_event(Event::ExtensionDone(
                                            r.err().map(|e| e.to_string()),
                                        ));
                                        Ok(())
                                    }),
                                ))
                            } else {
                                extension.Enable(
                                    enabled,
                                    &BrowserExtensionEnableCompletedHandler::create(Box::new(
                                        move |r| {
                                            let _ = p.send_event(Event::ExtensionDone(
                                                r.err().map(|e| e.to_string()),
                                            ));
                                            Ok(())
                                        },
                                    )),
                                )
                            };
                            if let Err(e) = changed {
                                let _ = proxy.send_event(Event::ExtensionDone(Some(e.to_string())));
                            }
                            return Ok(());
                        }
                    }
                    let _ = proxy.send_event(Event::ExtensionDone(Some(
                        "Dodatek nie jest już zainstalowany.".into(),
                    )));
                    Ok(())
                }),
            ))
        };
        if let Err(e) = result {
            let _ = error_proxy.send_event(Event::ExtensionDone(Some(e.to_string())));
        }
    }
}
fn safe_resource(path: &str) -> Option<String> {
    if path.is_empty()
        || path.len() > 1024
        || path.contains(['\\', ':', '?', '#', '%'])
        || path.starts_with('/')
        || path.split('/').any(|p| p == ".." || p == ".")
    {
        None
    } else {
        Some(path.into())
    }
}
pub fn pick_folder(view: &WebView) -> Option<PathBuf> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dialog
            .SetOptions(dialog.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
            .ok()?;
        dialog
            .SetTitle(&HSTRING::from(
                "Wybierz folder rozszerzenia z manifest.json",
            ))
            .ok()?;
        dialog.Show(Some(view.hwnd())).ok()?;
        let item = dialog.GetResult().ok()?;
        let pointer = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        Some(PathBuf::from(take(pointer)))
    }
}
pub fn pick_file(view: &WebView, title: &str) -> Option<PathBuf> {
    pick_file_filtered(view, title, false)
}
pub fn pick_image(view: &WebView, title: &str) -> Option<PathBuf> {
    pick_file_filtered(view, title, true)
}
fn pick_file_filtered(view: &WebView, title: &str, images: bool) -> Option<PathBuf> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dialog
            .SetOptions(dialog.GetOptions().ok()? | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST)
            .ok()?;
        dialog.SetTitle(&HSTRING::from(title)).ok()?;
        if images {
            dialog
                .SetFileTypes(&[Common::COMDLG_FILTERSPEC {
                    pszName: windows::core::w!("Obrazy (PNG, JPEG, WebP)"),
                    pszSpec: windows::core::w!("*.png;*.jpg;*.jpeg;*.webp"),
                }])
                .ok()?;
        }
        dialog.Show(Some(view.hwnd())).ok()?;
        Some(PathBuf::from(take(
            dialog
                .GetResult()
                .ok()?
                .GetDisplayName(SIGDN_FILESYSPATH)
                .ok()?,
        )))
    }
}
