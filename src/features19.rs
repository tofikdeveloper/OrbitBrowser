//! Orbit 0.19: tab search, hiding page elements, selection translation,
//! creator tools (eye dropper, ruler, fonts), page source, save page,
//! paste-and-go and inserting page context into the Orbit Known chat.
use super::*;
use std::collections::BTreeMap;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, ShowSaveAsUICompletedHandler};
use windows::core::Interface;

const MAX_HIDDEN_PER_SITE: usize = 200;
const MAX_HIDDEN_SITES: usize = 500;
const MAX_COLORS: usize = 18;
const MAX_SOURCE: usize = 3 * 1024 * 1024;

#[derive(Default)]
pub struct Extra19 {
    pub hidden: BTreeMap<String, Vec<String>>,
    pub colors: Vec<String>,
    pub source: Value,
    pub translate_enabled: bool,
    translating: u32,
    known_text: String,
    pub media_meta: Value,
    menu_at: (f64, f64),
    menu_selection: String,
}

/// Selector sanity check: page rules are injected as CSS, so anything that
/// could close a rule block or import resources is refused.
pub fn valid_selector(s: &str) -> bool {
    let s = s.trim();
    !s.is_empty()
        && s.len() <= 400
        && !s.contains(['{', '}', ';', '@', '<', '\\'])
        && !s.contains("/*")
        && !s.to_ascii_lowercase().contains("url(")
}

fn target_language(ui: &str) -> &'static str {
    match ui {
        "pl" => "pl",
        "es" => "es",
        "ru" => "ru",
        "de" => "de",
        _ => "en",
    }
}

/// Google Translate's public endpoint. Called only after the user clicks the
/// translate button for a selection.
fn translate(text: &str, target: &str) -> Result<(String, String), String> {
    let query: String = url::form_urlencoded::byte_serialize(text.as_bytes()).collect();
    let address = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={target}&dt=t&q={query}"
    );
    let mut response = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .new_agent()
        .get(&address)
        .header("User-Agent", concat!("Orbit/", env!("CARGO_PKG_VERSION")))
        .call()
        .map_err(|_| "offline".to_string())?;
    let bytes = response
        .body_mut()
        .with_config()
        .limit(512 * 1024)
        .read_to_vec()
        .map_err(|_| "offline".to_string())?;
    parse_translation(&bytes)
}

pub fn parse_translation(bytes: &[u8]) -> Result<(String, String), String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|_| "invalid".to_string())?;
    let text = v[0]
        .as_array()
        .ok_or("invalid")?
        .iter()
        .filter_map(|part| part[0].as_str())
        .collect::<String>();
    if text.trim().is_empty() {
        return Err("invalid".into());
    }
    Ok((text, v[2].as_str().unwrap_or("").to_string()))
}

fn read_clipboard() -> Option<String> {
    use windows::Win32::{
        Foundation::HGLOBAL,
        System::{
            DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard},
            Memory::{GlobalLock, GlobalUnlock},
        },
    };
    unsafe {
        OpenClipboard(None).ok()?;
        let result = (|| {
            let handle = GetClipboardData(13).ok()?; // CF_UNICODETEXT
            let global = HGLOBAL(handle.0);
            let ptr = GlobalLock(global) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0;
            while len < 64 * 1024 && *ptr.add(len) != 0 {
                len += 1;
            }
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
            let _ = GlobalUnlock(global);
            Some(text)
        })();
        let _ = CloseClipboard();
        result
    }
}

const SOURCE_SCRIPT: &str = "(()=>{try{const x=new XMLHttpRequest();x.open('GET',location.href,false);x.send();if(x.status>=200&&x.status<400&&x.responseText)return x.responseText;}catch{}return '<!-- DOM -->\\n'+document.documentElement.outerHTML;})()";

impl Engine {
    pub fn init19(&mut self) {
        self.x19.translate_enabled = true;
        if self.incognito {
            return;
        }
        let read = |name: &str| -> Value {
            std::fs::read(self.store.dir.join(format!("{name}.json")))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or(Value::Null)
        };
        if let Some(map) = read("hidden-elements").as_object() {
            for (host, list) in map.iter().take(MAX_HIDDEN_SITES) {
                let list: Vec<String> = list
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|s| s.as_str())
                            .filter(|s| valid_selector(s))
                            .take(MAX_HIDDEN_PER_SITE)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                if !list.is_empty() && host.len() <= 253 {
                    self.x19.hidden.insert(host.clone(), list);
                }
            }
        }
        let tools = read("creator-tools");
        if let Some(colors) = tools["colors"].as_array() {
            self.x19.colors = colors
                .iter()
                .filter_map(|c| c.as_str())
                .filter(|c| c.len() == 7 && c.starts_with('#'))
                .take(MAX_COLORS)
                .map(str::to_string)
                .collect();
        }
        if tools["translateSelection"] == false {
            self.x19.translate_enabled = false;
        }
    }

    fn save_tools19(&self) {
        self.save(
            "creator-tools",
            &json!({"colors":self.x19.colors,"translateSelection":self.x19.translate_enabled}),
        );
    }

    /// Appended to every tab's document-created script.
    pub fn document_script19(&self) -> String {
        let config = json!({
            "hidden": self.x19.hidden,
            "dark": self.x18.dark_sites,
            "translate": self.x19.translate_enabled && !self.incognito,
            "lang": target_language(&self.store.preferences.ui_language),
        });
        format!("({})({});", include_str!("../ui/page19.js"), config)
    }

    pub fn refresh_scripts19(&self) {
        let script = self.document_script();
        for tab in &self.tabs {
            if let (Some(view), Some(config)) = (&tab.view, self.document_scripts.get(&tab.id)) {
                config.update(view, script.clone());
            }
        }
    }

    pub fn state19(&self) -> Value {
        let host = self.active_tab().and_then(|t| features18::site_host(&t.url));
        json!({
            "hiddenCount": host.as_ref().and_then(|h| self.x19.hidden.get(h)).map(|l| l.len()).unwrap_or(0),
            "translateSelection": self.x19.translate_enabled,
            "colors": self.x19.colors,
            "media": if self.extra.streamer { Value::Null } else { self.x19.media_meta.clone() },
        })
    }

    pub fn panel_state19(&self, route: &str, state: &mut Value) {
        if route == "source" && !self.extra.streamer {
            state["x19"]["source"] = self.x19.source.clone();
        }
    }

    pub fn layout19(&self, route: &str, w: f64, h: f64) -> Option<(f64, f64, f64, f64)> {
        match route {
            "tab-search" => {
                let width = 600.0_f64.min(w - 24.0).max(280.0);
                let rows = self.tabs.len().clamp(1, 9) as f64;
                let height = (126.0 + rows * 56.0).min(h - 80.0).max(160.0);
                Some(((w - width) / 2.0, 56.0, width, height))
            }
            "devkit" => {
                let width = 320.0;
                Some(((w - width - 8.0).max(4.0), self.height() + 4.0, width, 430.0_f64.min(h - self.height() - 12.0).max(160.0)))
            }
            "address-menu" => {
                let (x, y) = self.x19.menu_at;
                Some((x.clamp(4.0, (w - 244.0).max(4.0)), y.clamp(4.0, (h - 250.0).max(4.0)), 240.0, 246.0))
            }
            _ => None,
        }
    }

    fn shell_address19(&self, command: &str, text: &str) {
        let _ = self.chrome.focus();
        Self::eval_safe(&self.chrome, &format!("window.__orbitAddress19?.({},{})", json!(command), json!(text)));
    }

    fn page_eval19(&self, id: u64, script: &str) {
        if let Some(view) = self.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()) {
            let _ = view.evaluate_script(script);
        }
    }

    fn active_page19(&mut self, script: &str) -> bool {
        let id = self.active;
        let ok = self
            .active_tab()
            .is_some_and(|t| web_url(&t.url) && !native_internal(&t.url) && t.view.is_some() && !t.loading);
        if !ok {
            self.notice("Otwórz stronę internetową, aby użyć tego narzędzia.");
            return false;
        }
        self.close_app();
        self.page_eval19(id, script);
        true
    }

    /// Messages from scripts injected into web pages. Pages are untrusted,
    /// so only these narrow requests are accepted and the site is always
    /// taken from the tab, never from the message.
    pub fn page_message19(&mut self, sender: u64, body: &Value) {
        let Some(tab) = self.tabs.iter().find(|t| t.id == sender) else { return };
        let Some(host) = features18::site_host(&tab.url) else { return };
        match body["type"].as_str().unwrap_or("") {
            "page19-hide" | "page19-unhide" if !self.incognito => {
                let Some(selector) = body["value"].as_str().map(str::trim).filter(|s| valid_selector(s)) else { return };
                if body["type"] == "page19-hide" {
                    if self.x19.hidden.len() >= MAX_HIDDEN_SITES && !self.x19.hidden.contains_key(&host) {
                        return;
                    }
                    let list = self.x19.hidden.entry(host).or_default();
                    if list.len() < MAX_HIDDEN_PER_SITE && !list.iter().any(|s| s == selector) {
                        list.push(selector.to_string());
                    }
                } else if let Some(list) = self.x19.hidden.get_mut(&host) {
                    list.retain(|s| s != selector);
                    if list.is_empty() {
                        self.x19.hidden.remove(&host);
                    }
                }
                self.save("hidden-elements", &self.x19.hidden);
                self.refresh_scripts19();
                self.broadcast();
            }
            "page19-translate" if self.x19.translate_enabled => {
                let Some(id) = body["value"]["id"].as_u64() else { return };
                let Some(text) = body["value"]["text"].as_str().filter(|t| !t.trim().is_empty() && t.chars().count() <= 2000) else { return };
                if self.x19.translating >= 3 {
                    return;
                }
                self.x19.translating += 1;
                let text = text.to_string();
                let target = target_language(&self.store.preferences.ui_language);
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    let result = match translate(&text, target) {
                        Ok((text, from)) => json!({"ok":true,"text":text,"from":from,"to":target}),
                        Err(e) => json!({"ok":false,"error":e}),
                    };
                    let _ = proxy.send_event(Event::Feature19("translated".into(), json!({"tab":sender,"id":id,"result":result})));
                });
            }
            _ => {}
        }
    }

    pub fn event19(&mut self, kind: &str, value: Value) {
        match kind {
            "translated" => {
                self.x19.translating = self.x19.translating.saturating_sub(1);
                if let Some(tab) = value["tab"].as_u64() {
                    self.page_eval19(tab, &format!("window.__orbitPage19?.translated({},{});", value["id"], value["result"]));
                }
            }
            "source" => {
                let text = value["text"].as_str().unwrap_or("");
                if text.is_empty() {
                    self.notice("Nie udało się pobrać źródła strony.");
                    return;
                }
                let mut text = text.to_string();
                let truncated = text.len() > MAX_SOURCE;
                if truncated {
                    let mut cut = MAX_SOURCE;
                    while !text.is_char_boundary(cut) {
                        cut -= 1;
                    }
                    text.truncate(cut);
                }
                self.x19.source = json!({"url":value["url"],"title":value["title"],"text":text,"truncated":truncated});
                self.open_app("orbit://source", false);
            }
            "known-result" => self.known_result19(value == true),
            "media-meta" => {
                let meta = if value["id"].as_u64() == self.x18.media_tab { value["meta"].clone() } else { Value::Null };
                if meta == self.x19.media_meta {
                    return;
                }
                self.x19.media_meta = meta;
                self.broadcast();
            }
            _ => {}
        }
    }

    fn insert_known19(&mut self, text: &str) {
        let Some(id) = self.active_social.clone().filter(|s| s.starts_with("known-")) else {
            self.known_feedback = Some(match features11::clipboard(&self.chrome, text) {
                Ok(()) => "Wybierz czat, a następnie wklej tekst (Ctrl+V).".into(),
                Err(_) => "Nie udało się skopiować. Użyj Ctrl+C.".into(),
            });
            return;
        };
        let Some(panel) = self.social_panels.iter().find(|p| p.id == id) else { return };
        let script = format!(
            "((text)=>{{try{{const pick=['#prompt-textarea','div.ProseMirror[contenteditable=true]','rich-textarea .ql-editor','div[contenteditable=true][role=textbox]','[contenteditable=true][aria-label]','textarea'];let el=null;for(const s of pick){{const all=[...document.querySelectorAll(s)].filter(e=>e.getClientRects().length);if(all.length){{el=all[all.length-1];break;}}}}if(!el)return false;el.focus();if(el.tagName==='TEXTAREA'){{const set=Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype,'value').set;set.call(el,(el.value.trim()?el.value+'\\n\\n':'')+text);el.dispatchEvent(new Event('input',{{bubbles:true}}));el.selectionStart=el.selectionEnd=el.value.length;return true;}}const sel=getSelection();sel.selectAllChildren(el);sel.collapseToEnd();if(el.textContent.trim())document.execCommand('insertParagraph');if(!document.execCommand('insertText',false,text)){{const dt=new DataTransfer();dt.setData('text/plain',text);el.dispatchEvent(new ClipboardEvent('paste',{{clipboardData:dt,bubbles:true,cancelable:true}}));}}return true;}}catch{{return false;}}}})({})",
            json!(text)
        );
        let proxy = self.proxy.clone();
        let _ = panel.view.focus();
        if panel
            .view
            .evaluate_script_with_callback(&script, move |r| {
                let _ = proxy.send_event(Event::Feature19("known-result".into(), json!(r == "true")));
            })
            .is_err()
        {
            let _ = features11::clipboard(&self.chrome, text);
        }
        self.x19.known_text = text.to_string();
        self.known_feedback = Some("Wstawiono do czatu. Sprawdź treść i wyślij ją sam.".into());
    }

    pub fn known_result19(&mut self, ok: bool) {
        if !ok {
            let text = self.x19.known_text.clone();
            self.known_feedback = Some(match features11::clipboard(&self.chrome, &text) {
                Ok(()) => "Nie znaleziono pola czatu. Tekst skopiowano – wklej go (Ctrl+V).".into(),
                Err(_) => "Nie znaleziono pola czatu.".into(),
            });
            self.broadcast();
        }
    }

    pub fn action19(&mut self, action: &str, value: &Value) -> bool {
        match action {
            "tab-search" if self.menus30() && crate::frame30::active() => self.tab_search30(),
            "tab-search" => {
                if self.route_is("tab-search") {
                    self.close_app();
                } else {
                    self.open_app("orbit://tab-search", false);
                }
            }
            "tab-search-pick" => {
                if let Some(id) = value.as_u64().filter(|id| self.tabs.iter().any(|t| t.id == *id)) {
                    self.close_app();
                    self.select(id);
                }
            }
            "hide-element" => {
                if self.incognito {
                    self.notice("Ukrywanie elementów nie działa w oknie prywatnym.");
                    return true;
                }
                self.active_page19("window.__orbitPage19?.picker()");
            }
            "hidden-clear" => {
                if let Some(host) = self.active_tab().and_then(|t| features18::site_host(&t.url)) {
                    if self.x19.hidden.remove(&host).is_some() {
                        self.save("hidden-elements", &self.x19.hidden);
                        self.refresh_scripts19();
                        let id = self.active;
                        self.page_eval19(id, "window.__orbitPage19?.hidden([])");
                        self.notice("Przywrócono ukryte elementy tej witryny.");
                    }
                }
            }
            "translate-selection" => {
                self.x19.translate_enabled = value.as_bool().unwrap_or(!self.x19.translate_enabled);
                self.save_tools19();
                self.refresh_scripts19();
                let on = self.x19.translate_enabled;
                for tab in &self.tabs {
                    if let Some(view) = &tab.view {
                        let _ = view.evaluate_script(&format!("window.__orbitPage19?.setTranslate({on})"));
                    }
                }
            }
            "devkit-pick" => {
                crate::pick30::start(self.root30(), self.proxy.clone());
            }
            "devkit" => {
                if self.route_is("devkit") {
                    self.close_app();
                } else {
                    self.open_app("orbit://devkit", false);
                }
            }
            "devkit-mode" => {
                let mode = match value.as_str() {
                    Some("ruler") => "ruler",
                    Some("fonts") => "fonts",
                    _ => return true,
                };
                self.active_page19(&format!("window.__orbitPage19?.devkit('{mode}')"));
            }
            "devkit-color" => {
                if let Some(color) = value.as_str().map(str::to_ascii_lowercase).filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|c| c.is_ascii_hexdigit())) {
                    self.x19.colors.retain(|c| *c != color);
                    self.x19.colors.insert(0, color);
                    self.x19.colors.truncate(MAX_COLORS);
                    if !self.incognito {
                        self.save_tools19();
                    }
                }
            }
            "devkit-colors-clear" => {
                self.x19.colors.clear();
                self.save_tools19();
            }
            "view-source" => {
                let Some(tab) = self.active_tab().filter(|t| web_url(&t.url) && !native_internal(&t.url) && t.view.is_some()) else {
                    self.notice("Otwórz stronę internetową, aby zobaczyć jej źródło.");
                    return true;
                };
                let (url, title) = (tab.url.clone(), tab.title.clone());
                let proxy = self.proxy.clone();
                let _ = tab.view.as_ref().unwrap().evaluate_script_with_callback(SOURCE_SCRIPT, move |r| {
                    let text = serde_json::from_str::<String>(&r).unwrap_or_default();
                    let _ = proxy.send_event(Event::Feature19("source".into(), json!({"url":url,"title":title,"text":text})));
                });
            }
            "save-page" => {
                let Some(view) = self.active_tab().filter(|t| web_url(&t.url)).and_then(|t| t.view.as_ref()) else {
                    self.notice("Otwórz stronę internetową, aby ją zapisać.");
                    return true;
                };
                let saved = unsafe {
                    view.webview().cast::<ICoreWebView2_25>().is_ok_and(|core| {
                        core.ShowSaveAsUI(&ShowSaveAsUICompletedHandler::create(Box::new(|_, _| Ok(())))).is_ok()
                    })
                };
                if !saved {
                    self.notice("Ta wersja WebView2 nie obsługuje zapisywania stron.");
                }
            }
            "duplicate-tab" => self.tab_command(&json!({"id":self.active,"command":"duplicate"})),
            "mute-tab" => self.tab_command(&json!({"id":self.active,"command":"mute"})),
            "address-menu" => {
                let k = self.css23();
                let n = |i: usize| value["at"][i].as_f64().unwrap_or(0.0).clamp(0.0, 20_000.0) * k;
                self.x19.menu_at = (n(0), n(1));
                self.x19.menu_selection = value["selection"].as_str().unwrap_or("").chars().take(8192).collect();
                self.open_app("orbit://address-menu", false);
            }
            "address-command" => {
                self.close_app();
                let selection = self.x19.menu_selection.clone();
                match value.as_str().unwrap_or("") {
                    "cut" | "copy" if !selection.is_empty() => {
                        let _ = features11::clipboard(&self.chrome, &selection);
                        self.shell_address19(if value == "cut" { "delete" } else { "focus" }, "");
                    }
                    "paste" => {
                        let text = read_clipboard().unwrap_or_default().replace(|c: char| c == '\r' || c == '\n', " ");
                        self.shell_address19("insert", text.trim());
                    }
                    "paste-go" => return self.action19("paste-go", &Value::Null),
                    "select-all" => self.shell_address19("select", ""),
                    "copy-url" => self.action("copy-url", Value::Null),
                    _ => self.shell_address19("focus", ""),
                }
            }
            "paste-go" | "paste" => {
                let text = read_clipboard().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
                match (action, text) {
                    ("paste-go", Some(text)) => {
                        let line = text.lines().next().unwrap_or("").chars().take(4096).collect::<String>();
                        self.navigate(&line);
                    }
                    ("paste", Some(text)) => {
                        Self::eval_safe(&self.chrome, &format!("window.__orbitPaste19?.({})", json!(text.chars().take(8192).collect::<String>())));
                    }
                    _ => self.notice("Schowek jest pusty."),
                }
            }
            "media-next" | "media-prev" => {
                if let Some(view) = self.x18.media_tab.and_then(|id| self.tabs.iter().find(|t| t.id == id)).and_then(|t| t.view.as_ref()) {
                    let _ = view.evaluate_script(&format!("window.__orbitPage19?.mediaSkip({})", action == "media-next"));
                }
            }
            "known-insert" => {
                if self.incognito || !self.store.preferences.ai_enabled || !self.store.preferences.ai_page_context {
                    return true;
                }
                if let Some(text) = value.as_str().filter(|t| !t.trim().is_empty() && t.len() <= 60000) {
                    let text = text.to_string();
                    self.insert_known19(&text);
                }
            }
            _ => return false,
        }
        self.layout();
        self.broadcast();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selectors_are_sanitized() {
        assert!(valid_selector("div.cookie-banner > button"));
        assert!(valid_selector("#chat:nth-of-type(2)"));
        assert!(!valid_selector("a{}body{display:none"));
        assert!(!valid_selector("div;@import url(x)"));
        assert!(!valid_selector(""));
    }
    #[test]
    fn translation_response_is_parsed() {
        let body = r#"[[["Dzień dobry. ","Good morning. ",null],["Jak się masz?","How are you?",null]],null,"en"]"#.as_bytes();
        let (text, from) = parse_translation(body).unwrap();
        assert_eq!(text, "Dzień dobry. Jak się masz?");
        assert_eq!(from, "en");
        assert!(parse_translation(b"[]").is_err());
    }
}
