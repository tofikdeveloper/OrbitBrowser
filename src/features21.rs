//! Orbit 0.21: things other browsers do that Orbit was missing —
//! saving passwords (WebView2's built-in prompt), per-site zoom memory,
//! more search engines with keywords and a custom engine, and clearing
//! browsing data for a chosen time range.
use super::*;
use std::collections::BTreeMap;
use webview2_com::{ClearBrowsingDataCompletedHandler, Microsoft::Web::WebView2::Win32::*};
use windows::core::Interface;

const MAX_ZOOM_SITES: usize = 500;

#[derive(Default)]
pub struct Extra21 {
    pub site_zoom: BTreeMap<String, f64>,
    pub cleared: Option<Value>,
    synced: (String, String, Option<bool>),
    /// Last zoom seen per tab. WebView2 does not raise ZoomFactorChanged
    /// for these hosted controllers, so the tick compares instead.
    last_zoom: std::cell::RefCell<std::collections::HashMap<u64, f64>>,
    zoom_poll: Option<std::time::Instant>,
}

fn zoom_host(url: &str) -> Option<String> {
    features18::site_host(url)
}

impl Engine {
    pub fn init21(&mut self) {
        model::set_custom_search(&self.store.preferences.custom_search);
        model::set_wiki_lang(&self.store.preferences.ui_language);
        if self.incognito {
            return;
        }
        if let Some(map) = std::fs::read(self.store.dir.join("site-zoom.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .and_then(|v| v.as_object().cloned())
        {
            for (host, z) in map.into_iter().take(MAX_ZOOM_SITES) {
                if let Some(z) = z.as_f64().filter(|z| (0.25..=5.0).contains(z)) {
                    self.x21.site_zoom.insert(host, z);
                }
            }
        }
    }

    /// Keeps the search helpers in model.rs in sync with the preferences.
    pub fn tick21(&mut self) {
        let p = &self.store.preferences;
        if self.x21.synced.0 != p.custom_search || self.x21.synced.1 != p.ui_language {
            self.x21.synced.0 = p.custom_search.clone();
            self.x21.synced.1 = p.ui_language.clone();
            model::set_custom_search(&p.custom_search);
            model::set_wiki_lang(&p.ui_language);
        }
        if self.x21.zoom_poll.is_none_or(|t| t.elapsed() >= std::time::Duration::from_millis(300)) {
            self.x21.zoom_poll = Some(std::time::Instant::now());
            self.poll_zoom21();
        }
        let p = &self.store.preferences;
        if self.x21.synced.2 != Some(p.save_passwords) {
            let first = self.x21.synced.2.is_none();
            self.x21.synced.2 = Some(p.save_passwords);
            if !first {
                self.action21("passwords-apply", &Value::Null);
            }
        }
    }

    pub fn state21(&self) -> Value {
        json!({
            "zoomSites": self.x21.site_zoom.len(),
            "cleared": self.x21.cleared,
            "engines": ["duckduckgo", "google", "bing", "brave", "ecosia", "startpage", "yandex", "custom"],
        })
    }

    /// Called for every new tab view: password saving.
    pub fn install21(&self, view: &WebView, _id: u64) {
        unsafe {
            if let Ok(settings) = view.webview().Settings().and_then(|s| s.cast::<ICoreWebView2Settings4>()) {
                let _ = settings.SetIsPasswordAutosaveEnabled(false); // Orbit 0.24 saves passwords itself
            }
        }
    }

    fn poll_zoom21(&mut self) {
        let mut changed = Vec::new();
        {
            let mut last = self.x21.last_zoom.borrow_mut();
            last.retain(|id, _| self.tabs.iter().any(|t| t.id == *id && t.view.is_some()));
            for tab in &self.tabs {
                let Some(view) = &tab.view else { continue };
                let mut z = 0.0;
                if unsafe { view.controller().ZoomFactor(&mut z) }.is_err() || z <= 0.0 {
                    continue;
                }
                match last.insert(tab.id, z) {
                    Some(old) if (old - z).abs() > 0.001 => changed.push((tab.id, z)),
                    _ => {}
                }
            }
        }
        for (id, z) in changed {
            self.event21("zoom21", json!({"id":id,"zoom":z}));
        }
    }

    fn default_zoom21(&self) -> f64 {
        self.store.preferences.zoom as f64 / 100.0
    }

    /// After a page finishes loading, use the zoom remembered for its site.
    pub fn apply_zoom21(&self, id: u64) {
        if !self.store.preferences.remember_zoom {
            return;
        }
        let Some(tab) = self.tabs.iter().find(|t| t.id == id) else { return };
        let (Some(view), Some(host)) = (&tab.view, zoom_host(&tab.url)) else { return };
        let want = self.x21.site_zoom.get(&host).copied().unwrap_or(self.default_zoom21());
        unsafe {
            let mut z = 1.0;
            if view.controller().ZoomFactor(&mut z).is_ok() && (z - want).abs() > 0.001 {
                let _ = view.zoom(want);
            }
            // our own change is not a user choice
            self.x21.last_zoom.borrow_mut().insert(id, want);
        }
    }

    pub fn event21(&mut self, kind: &str, value: Value) {
        match kind {
            "zoom21" => {
                if !self.store.preferences.remember_zoom || self.incognito {
                    return;
                }
                let (Some(id), Some(z)) = (value["id"].as_u64(), value["zoom"].as_f64()) else { return };
                let Some(host) = self.tabs.iter().find(|t| t.id == id).and_then(|t| zoom_host(&t.url)) else { return };
                let z = (z * 100.0).round() / 100.0;
                let changed = if (z - self.default_zoom21()).abs() < 0.001 {
                    self.x21.site_zoom.remove(&host).is_some()
                } else if self.x21.site_zoom.get(&host) != Some(&z) {
                    if self.x21.site_zoom.len() >= MAX_ZOOM_SITES && !self.x21.site_zoom.contains_key(&host) {
                        return;
                    }
                    self.x21.site_zoom.insert(host, z);
                    true
                } else {
                    false
                };
                if changed {
                    self.save("site-zoom", &self.x21.site_zoom);
                    self.broadcast();
                    // other tabs on the same site follow, like in Chrome
                    for tab in &self.tabs {
                        if tab.id != id {
                            self.apply_zoom21(tab.id);
                        }
                    }
                }
            }
            "cleared21" => {
                self.x21.cleared = Some(value);
                self.broadcast();
            }
            other => self.event22(other, value),
        }
    }

    fn clear_data21(&mut self, v: &Value) {
        let now_ms = now();
        let span: u64 = match v["range"].as_str().unwrap_or("hour") {
            "hour" => 3_600_000,
            "day" => 86_400_000,
            "week" => 7 * 86_400_000,
            "month" => 30 * 86_400_000,
            _ => now_ms,
        };
        let start = now_ms.saturating_sub(span);
        let on = |k: &str| v[k].as_bool().unwrap_or(false);
        let mut removed = 0usize;
        if on("history") {
            let before = self.store.history.len();
            self.store.history.retain(|h| h["visitedAt"].as_u64().unwrap_or(0) < start);
            removed += before - self.store.history.len();
            self.save("history", &self.store.history);
            if span >= now_ms {
                self.closed_tabs.clear();
            }
        }
        if on("downloads") {
            let before = self.store.downloads.len();
            self.store
                .downloads
                .retain(|d| d["status"].as_str() == Some("progressing") || d["startedAt"].as_u64().unwrap_or(0) < start);
            removed += before - self.store.downloads.len();
            self.save("downloads", &self.store.downloads);
        }
        if on("siteTime") {
            if span >= now_ms {
                self.action("time-reset", Value::Null);
            }
        }
        let mut kinds = 0i32;
        if on("cookies") {
            kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_SITE.0;
        }
        if on("cache") {
            kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE.0;
        }
        if on("passwords") {
            kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_PASSWORD_AUTOSAVE.0;
            removed += self.clear_passwords25(start);
        }
        let result = json!({"at":now_ms,"entries":removed,"engine":kinds != 0,"ok":true});
        if kinds == 0 {
            self.x21.cleared = Some(result);
            return;
        }
        let Some(view) = self.tabs.iter().find_map(|t| t.view.as_ref()) else {
            self.x21.cleared = Some(json!({"at":now_ms,"entries":removed,"ok":false,"error":"Otwórz dowolną stronę, aby wyczyścić ciasteczka i pamięć podręczną."}));
            return;
        };
        let proxy = self.proxy.clone();
        unsafe {
            let profile = view
                .webview()
                .cast::<ICoreWebView2_13>()
                .and_then(|w| w.Profile())
                .and_then(|p| p.cast::<ICoreWebView2Profile2>());
            match profile {
                Ok(profile) => {
                    let mut done = result.clone();
                    let call = if span >= now_ms {
                        profile.ClearBrowsingData(
                            COREWEBVIEW2_BROWSING_DATA_KINDS(kinds),
                            &ClearBrowsingDataCompletedHandler::create(Box::new(move |r| {
                                done["ok"] = json!(r.is_ok());
                                let _ = proxy.send_event(Event::Feature20("cleared21".into(), done.clone()));
                                Ok(())
                            })),
                        )
                    } else {
                        profile.ClearBrowsingDataInTimeRange(
                            COREWEBVIEW2_BROWSING_DATA_KINDS(kinds),
                            start as f64 / 1000.0,
                            now_ms as f64 / 1000.0 + 60.0,
                            &ClearBrowsingDataCompletedHandler::create(Box::new(move |r| {
                                done["ok"] = json!(r.is_ok());
                                let _ = proxy.send_event(Event::Feature20("cleared21".into(), done.clone()));
                                Ok(())
                            })),
                        )
                    };
                    if call.is_err() {
                        self.x21.cleared = Some(json!({"at":now_ms,"entries":removed,"ok":false}));
                    } else {
                        self.x21.cleared = Some(json!({"at":now_ms,"pending":true}));
                    }
                }
                Err(_) => self.x21.cleared = Some(json!({"at":now_ms,"entries":removed,"ok":false})),
            }
        }
    }

    pub fn action21(&mut self, action: &str, value: &Value) -> bool {
        match action {
            "clear-data" => self.clear_data21(value),
            "clear-data-open" => {
                self.open_app("orbit://settings#privacy", false);
                return true;
            }
            "zoom-sites-clear" => {
                self.x21.site_zoom.clear();
                self.save("site-zoom", &self.x21.site_zoom);
                for tab in &self.tabs {
                    self.apply_zoom21(tab.id);
                }
            }
            "passwords-apply" => {
                let _enabled = self.store.preferences.save_passwords && !self.incognito;
                for tab in &self.tabs {
                    if let Some(view) = &tab.view {
                        unsafe {
                            if let Ok(s) = view.webview().Settings().and_then(|s| s.cast::<ICoreWebView2Settings4>()) {
                                let _ = s.SetIsPasswordAutosaveEnabled(false);
                            }
                        }
                    }
                }
            }
            _ => return false,
        }
        self.broadcast();
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::model::*;
    #[test]
    fn search_engines_and_keywords() {
        assert_eq!(resolve("kot", "brave").unwrap(), "https://search.brave.com/search?q=kot");
        assert_eq!(resolve("a b", "duckduckgo").unwrap(), "https://duckduckgo.com/?q=a+b");
        assert_eq!(resolve("yt lofi beats", "google").unwrap(), "https://www.youtube.com/results?search_query=lofi+beats");
        assert!(resolve("gh wry", "google").unwrap().starts_with("https://github.com/search?q=wry"));
        // Polish "w" must stay a normal search word
        assert_eq!(resolve("w domu", "google").unwrap(), "https://www.google.com/search?q=w+domu");
        assert!(valid_search_template("https://example.com/s?q=%s"));
        assert!(!valid_search_template("http://example.com/s?q=%s"));
        assert!(!valid_search_template("https://example.com/s"));
        assert!(!valid_search_template("javascript:alert(%s)"));
    }
}
