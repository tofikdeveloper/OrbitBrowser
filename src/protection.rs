use crate::{
    Event,
    model::{Preferences, web_url},
};
use adblock::{
    Engine,
    lists::{FilterSet, ParseOptions, RuleTypes},
    request::Request,
};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, WebResourceRequestedEventHandler};
use windows::{
    Win32::System::Com::CoTaskMemFree,
    core::{HSTRING, Interface, PWSTR},
};
use winit::event_loop::EventLoopProxy;
use wry::{WebView, WebViewExtWindows};
pub type Shared = Rc<RefCell<Protection>>;
#[derive(Default)]
struct Counts {
    ads: u64,
    trackers: u64,
    hosts: Vec<String>,
    video: Value,
}
pub struct Protection {
    ads: Engine,
    trackers: Engine,
    prefs: Preferences,
    counts: HashMap<u64, Counts>,
    total: u64,
    pub stats_days: std::collections::BTreeMap<String, [u64; 2]>,
    pub stats_domains: HashMap<String, u64>,
    pub stats_dirty: bool,
}
fn engine(text: &str) -> Engine {
    let mut set = FilterSet::new(false);
    set.add_filter_list(
        text.to_string(),
        ParseOptions {
            rule_types: RuleTypes::NetworkOnly,
            ..Default::default()
        },
    );
    Engine::new_with_filter_set(set)
}
pub fn host(url: &str) -> Option<String> {
    url::Url::parse(url)
        .ok()
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .and_then(|u| {
            u.host_str()
                .map(|h| h.trim_start_matches("www.").to_lowercase())
        })
}
impl Protection {
    pub fn new(prefs: Preferences) -> Shared {
        Rc::new(RefCell::new(Self {
            ads: engine(include_str!("../filters/easylist.txt")),
            trackers: engine(include_str!("../filters/easyprivacy.txt")),
            prefs,
            counts: HashMap::new(),
            total: 0,
            stats_days: Default::default(),
            stats_domains: HashMap::new(),
            stats_dirty: false,
        }))
    }
    pub fn configure(&mut self, prefs: Preferences) {
        self.prefs = prefs;
    }
    pub fn reset(&mut self, id: u64) {
        self.counts.insert(id, Counts::default());
    }
    pub fn forget(&mut self, id: u64) {
        self.counts.remove(&id);
    }
    #[cfg(test)]
    fn category(&self, url: &str, source: &str, kind: &str) -> Option<&'static str> {
        self.category_method(url, source, kind, "GET")
    }
    fn category_method(
        &self,
        url: &str,
        source: &str,
        kind: &str,
        method: &str,
    ) -> Option<&'static str> {
        if !web_url(source) || crate::model::native_internal(source) || !web_url(url) {
            return None;
        }
        if host(source).is_some_and(|h| self.prefs.protection_exceptions.contains(&h)) {
            return None;
        }
        let request = Request::new(url, source, kind, method).ok()?;
        if self.prefs.block_trackers && self.trackers.check_network_request(&request).should_block()
        {
            return Some("tracker");
        }
        if self.prefs.block_ads && self.ads.check_network_request(&request).should_block() {
            return Some("ad");
        }
        None
    }
    pub fn video_stats(&mut self, id: u64, value: &Value) {
        let c = self.counts.entry(id).or_default();
        c.video = json!({"removed":value["removed"].as_u64().unwrap_or(0).min(1000000),"skipped":value["skipped"].as_u64().unwrap_or(0).min(1000000)});
    }
    pub fn state(&self, id: u64, url: &str) -> Value {
        let counts = self.counts.get(&id);
        let host = host(url);
        let paused = host
            .as_ref()
            .is_some_and(|h| self.prefs.protection_exceptions.contains(h));
        json!({"ads":counts.map_or(0,|c|c.ads),"trackers":counts.map_or(0,|c|c.trackers),"hosts":counts.map(|c|&c.hosts),"host":host,"paused":paused,"total":self.total,"adsEnabled":self.prefs.block_ads,"trackersEnabled":self.prefs.block_trackers,"active":web_url(url)&&!paused&&(self.prefs.block_ads||self.prefs.block_trackers),"lists":"EasyList + EasyPrivacy","video":{"supported":youtube_url(url),"enabled":youtube_url(url)&&self.prefs.block_ads&&!paused,"removed":counts.and_then(|c|c.video["removed"].as_u64()).unwrap_or(0),"skipped":counts.and_then(|c|c.video["skipped"].as_u64()).unwrap_or(0),"revision":"2026-11-25"}})
    }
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
pub fn install(
    view: &WebView,
    id: u64,
    shared: Shared,
    _proxy: EventLoopProxy<Event>,
) -> windows::core::Result<()> {
    unsafe {
        let core = view.webview();
        let env = view.environment();
        let handler = WebResourceRequestedEventHandler::create(Box::new(move |core, args| {
            let (Some(core), Some(args)) = (core, args) else {
                return Ok(());
            };
            let request = args.Request()?;
            let mut raw = PWSTR::null();
            request.Method(&mut raw)?;
            let method = take(raw);
            let mut raw = PWSTR::null();
            request.Uri(&mut raw)?;
            let url = take(raw);
            let mut raw = PWSTR::null();
            core.Source(&mut raw)?;
            let source = take(raw);
            if crate::model::native_internal(&url) && !crate::model::native_internal(&source) {
                let response = env.CreateWebResourceResponse(
                    None,
                    403,
                    &HSTRING::from("Orbit internal resource"),
                    &HSTRING::from("Cache-Control: no-store\r\n"),
                )?;
                args.SetResponse(&response)?;
                return Ok(());
            }
            let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
            args.ResourceContext(&mut context)?;
            let kind = match context {
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST
                | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xmlhttprequest",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "document",
                _ => "other",
            };
            let mut protection = shared.borrow_mut();
            if let Some(category) = protection.category_method(&url, &source, kind, &method) {
                let response = match youtube_decoy(&url, &source) {
                    // YouTube checks its ad scripts loaded: answer with a harmless stand-in
                    Some((status, body, kind)) => {
                        let stream = windows::Win32::UI::Shell::SHCreateMemStream(Some(body));
                        env.CreateWebResourceResponse(
                            stream.as_ref(),
                            status,
                            &HSTRING::from("OK"),
                            &HSTRING::from(format!("Content-Type: {kind}\r\nCache-Control: no-store\r\nAccess-Control-Allow-Origin: *\r\n")),
                        )?
                    }
                    None => env.CreateWebResourceResponse(
                        None,
                        204,
                        &HSTRING::from("Blocked by Orbit"),
                        &HSTRING::from("Cache-Control: no-store\r\nAccess-Control-Allow-Origin: *\r\n"),
                    )?,
                };
                args.SetResponse(&response)?;
                let counts = protection.counts.entry(id).or_default();
                if category == "ad" {
                    counts.ads += 1
                } else {
                    counts.trackers += 1
                }
                if let Some(domain) = host(&url) {
                    if !counts.hosts.contains(&domain) {
                        counts.hosts.insert(0, domain);
                        counts.hosts.truncate(8);
                    }
                }
                protection.total += 1;
                let day = crate::features18::today();
                protection.stats_days.entry(day).or_insert([0, 0])[usize::from(category != "ad")] += 1;
                if let Some(domain) = host(&url) {
                    *protection.stats_domains.entry(domain).or_insert(0) += 1;
                }
                protection.stats_dirty = true;
            }
            Ok(())
        }));
        core.add_WebResourceRequested(&handler, &mut 0)?;
        if let Ok(modern) = core.cast::<ICoreWebView2_22>() {
            modern.AddWebResourceRequestedFilterWithRequestSourceKinds(
                &HSTRING::from("*"),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
            )?;
        } else {
            core.AddWebResourceRequestedFilter(
                &HSTRING::from("*"),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
            )?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_filters_and_exceptions() {
        assert!(host("orbit://newtab").is_none());
        let p = Protection::new(Preferences::default());
        let mut p = p.borrow_mut();
        assert_eq!(
            p.category(
                "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
                "https://example.com/",
                "script"
            ),
            Some("ad")
        );
        assert_eq!(
            p.category(
                "https://www.google-analytics.com/analytics.js",
                "https://example.com/",
                "script"
            ),
            Some("tracker")
        );
        assert!(
            p.category(
                "https://example.com/main.js",
                "https://example.com/",
                "script"
            )
            .is_none()
        );
        let yt = "https://www.youtube.com/watch?v=x";
        assert_eq!(p.category("https://static.doubleclick.net/instream/ad_status.js", yt, "script"), Some("ad"));
        assert_eq!(youtube_decoy("https://static.doubleclick.net/instream/ad_status.js", yt).unwrap().1, b"window.google_ad_status=1;");
        assert!(youtube_decoy("https://googleads.g.doubleclick.net/pagead/id", yt).is_some());
        assert!(youtube_decoy("https://static.doubleclick.net/instream/ad_status.js", "https://example.com/").is_none());
        assert!(youtube_decoy("https://googleads.g.doubleclick.net/pagead/ads?x=1", yt).is_none());
        p.prefs.protection_exceptions.push("example.com".into());
        assert!(
            p.category(
                "https://www.google-analytics.com/analytics.js",
                "https://example.com/",
                "script"
            )
            .is_none()
        );
    }
}
#[derive(Default)]
pub struct InitScript {
    id: std::rc::Rc<RefCell<Option<String>>>,
    generation: std::rc::Rc<std::cell::Cell<u64>>,
    last: RefCell<String>,
}
impl InitScript {
    pub fn update(&self, view: &WebView, script: String) {
        if *self.last.borrow() == script {
            return;
        }
        *self.last.borrow_mut() = script.clone();
        unsafe {
            let core = view.webview();
            if let Some(id) = self.id.borrow_mut().take() {
                let _ = core.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(id));
            }
            self.generation.set(self.generation.get() + 1);
            let current = self.generation.get();
            let generation = self.generation.clone();
            let slot = self.id.clone();
            let owner = core.clone();
            let _ = core.AddScriptToExecuteOnDocumentCreated(
                &HSTRING::from(script.clone()),
                &webview2_com::AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(
                    Box::new(move |result, id| {
                        if result.is_ok() {
                            let id = id.to_string();
                            if generation.get() == current {
                                *slot.borrow_mut() = Some(id);
                            } else {
                                let _ = owner
                                    .RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(id));
                            }
                        }
                        Ok(())
                    }),
                ),
            );
        }
        let _ = view.evaluate_script(&script);
    }
}
pub fn youtube_script(prefs: &Preferences) -> String {
    format!(
        "({})({});",
        include_str!("../ui/youtube-protection.js"),
        json!({"blockAds":prefs.block_ads,"exceptions":prefs.protection_exceptions})
    )
}

/// Stand-ins for the ad requests YouTube uses to spot ad blockers. They load
/// no ads: the script only says ads are available, the id request gets an
/// empty answer.
pub fn youtube_decoy(url: &str, source: &str) -> Option<(i32, &'static [u8], &'static str)> {
    if !youtube_url(source) {
        return None;
    }
    let u = url::Url::parse(url).ok()?;
    match (u.host_str()?, u.path()) {
        ("static.doubleclick.net", "/instream/ad_status.js") => Some((200, b"window.google_ad_status=1;", "application/javascript")),
        ("googleads.g.doubleclick.net", "/pagead/id") => Some((200, b"{\"id\":\"\"}", "application/json")),
        _ => None,
    }
}

pub fn youtube_url(url: &str) -> bool {
    host(url).is_some_and(|h| {
        h == "youtube.com"
            || h.ends_with(".youtube.com")
            || h == "youtube-nocookie.com"
            || h.ends_with(".youtube-nocookie.com")
            || h == "youtubekids.com"
    })
}
