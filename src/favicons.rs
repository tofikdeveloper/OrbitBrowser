use crate::{Event, assets, model::*};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    io::Cursor,
    path::PathBuf,
    time::Duration,
};
use webview2_com::{
    FaviconChangedEventHandler, GetFaviconCompletedHandler, Microsoft::Web::WebView2::Win32::*,
};
use windows::{
    Win32::System::Com::{CoTaskMemFree, STREAM_SEEK_SET},
    core::{Interface, PWSTR},
};
use winit::event_loop::EventLoopProxy;
use wry::{WebView, WebViewExtWindows};
pub fn origin(s: &str) -> Option<String> {
    let u = url::Url::parse(s).ok()?;
    if !web_url(s) || native_internal(s) || !u.username().is_empty() || u.password().is_some() {
        return None;
    }
    Some(u.origin().ascii_serialization())
}
fn key(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
pub fn png(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() > 2 * 1024 * 1024 {
        return None;
    }
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(16 * 1024 * 1024);
    reader.limits(limits);
    let icon = reader.decode().ok()?.thumbnail(64, 64);
    let mut data = Cursor::new(Vec::new());
    icon.write_to(&mut data, image::ImageFormat::Png).ok()?;
    Some(data.into_inner())
}
pub struct Manager {
    dir: PathBuf,
    persist: bool,
    icons: HashMap<String, String>,
    attempted: HashSet<String>,
}
impl Manager {
    pub fn new(dir: &std::path::Path, persist: bool) -> Self {
        Self {
            dir: dir.join("Favicons"),
            persist,
            icons: HashMap::new(),
            attempted: HashSet::new(),
        }
    }
    pub fn fetched(&mut self, site: &str, bytes: Vec<u8>) {
        if !self.icons.contains_key(site) {
            self.insert(site, bytes);
        }
    }
    pub fn state(&self) -> Value {
        json!(self.icons)
    }
    pub fn insert(&mut self, site: &str, bytes: Vec<u8>) -> Option<String> {
        if origin(site).as_deref() != Some(site) || bytes.len() > 65536 {
            return None;
        }
        if self.icons.len() >= 256 && !self.icons.contains_key(site) {
            return None;
        }
        let hash = key(site);
        let asset = format!("favicon-{hash}");
        let version = format!("{:x}", Sha256::digest(&bytes));
        assets::put_image(asset.clone(), bytes.clone());
        let uri = format!("https://orbit.assets/memory/{asset}?v={}", &version[..16]);
        self.icons.insert(site.into(), uri.clone());
        if self.persist {
            if std::fs::create_dir_all(&self.dir).is_ok() {
                let temp = self.dir.join(format!("{hash}.tmp"));
                if std::fs::write(&temp, bytes).is_ok() {
                    let _ = std::fs::rename(temp, self.dir.join(format!("{hash}.png")));
                }
            }
        }
        Some(uri)
    }
    pub fn ensure(&mut self, urls: Vec<String>, proxy: EventLoopProxy<Event>) {
        if !self.persist {
            return;
        }
        let mut pending = vec![];
        for url in urls {
            let Some(site) = origin(&url) else {
                continue;
            };
            if self.icons.contains_key(&site)
                || !self.attempted.insert(site.clone())
                || self.attempted.len() > 512
            {
                continue;
            }
            let file = self.dir.join(format!("{}.png", key(&site)));
            if let Ok(bytes) = std::fs::read(file) {
                if bytes.len() <= 65536 {
                    if let Some(bytes) = png(&bytes) {
                        self.insert(&site, bytes);
                        continue;
                    }
                }
            }
            pending.push(site);
        }
        if pending.is_empty() {
            return;
        }
        let queue = std::sync::Arc::new(std::sync::Mutex::new(pending));
        for _ in 0..3 {
            let queue = queue.clone();
            let p = proxy.clone();
            std::thread::spawn(move || {
                let agent: ureq::Agent = ureq::Agent::config_builder()
                    .max_redirects(3)
                    .timeout_global(Some(Duration::from_secs(5)))
                    .tls_config(
                        ureq::tls::TlsConfig::builder()
                            .provider(ureq::tls::TlsProvider::NativeTls)
                            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                            .build(),
                    )
                    .build()
                    .into();
                loop {
                    let Some(site) = queue.lock().ok().and_then(|mut q| q.pop()) else {
                        break;
                    };
                    let data = (|| {
                        let mut r = agent.get(format!("{site}/favicon.ico")).call().ok()?;
                        let b = r
                            .body_mut()
                            .with_config()
                            .limit(2 * 1024 * 1024)
                            .read_to_vec()
                            .ok()?;
                        png(&b)
                    })();
                    if let Some(bytes) = data {
                        let _ = p.send_event(Event::FaviconFetched(site, bytes));
                    }
                }
            });
        }
    }
}
pub fn install(view: &WebView, id: u64, proxy: EventLoopProxy<Event>) {
    unsafe {
        let Ok(core) = view.webview().cast::<ICoreWebView2_15>() else {
            trace("ICoreWebView2_15 unavailable");
            return;
        };
        trace(&format!("install {id}"));
        let _ = core.add_FaviconChanged(
            &FaviconChangedEventHandler::create(Box::new(move |sender, _| {
                let Some(sender) = sender else {
                    return Ok(());
                };
                let mut raw = PWSTR::null();
                sender.Source(&mut raw)?;
                let url = raw.to_string().unwrap_or_default();
                CoTaskMemFree(Some(raw.0.cast()));
                if origin(&url).is_none() {
                    return Ok(());
                }
                trace(&format!("event {id} {url}"));
                let source = sender.cast::<ICoreWebView2_15>()?;
                let mut raw_icon = PWSTR::null();
                source.FaviconUri(&mut raw_icon)?;
                let icon_uri = raw_icon.to_string().unwrap_or_default();
                CoTaskMemFree(Some(raw_icon.0.cast()));
                if icon_uri.is_empty() {
                    let _ = proxy.send_event(Event::FaviconNative(id, url, vec![]));
                    return Ok(());
                }
                let p = proxy.clone();
                source.GetFavicon(
                    COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG,
                    &GetFaviconCompletedHandler::create(Box::new(move |result, stream| {
                        trace(&format!("callback {result:?} stream={}", stream.is_some()));
                        if result.is_ok() {
                            if let Some(stream) = stream {
                                let _ = stream.Seek(0, STREAM_SEEK_SET, None);
                                let mut bytes = Vec::new();
                                loop {
                                    let mut buffer = [0u8; 8192];
                                    let mut count = 0;
                                    let result = stream.Read(
                                        buffer.as_mut_ptr().cast(),
                                        buffer.len() as u32,
                                        Some(&mut count),
                                    );
                                    if result.is_err() {
                                        trace(&format!("read {result:?}"));
                                        return Ok(());
                                    }
                                    if count == 0 {
                                        break;
                                    }
                                    bytes.extend_from_slice(&buffer[..count as usize]);
                                    if bytes.len() > 2 * 1024 * 1024 {
                                        return Ok(());
                                    }
                                    if count < 8192 {
                                        break;
                                    }
                                }
                                trace(&format!("bytes {}", bytes.len()));
                                if !bytes.is_empty() {
                                    let p = p.clone();
                                    let url = url.clone();
                                    std::thread::spawn(move || {
                                        if let Some(bytes) = png(&bytes) {
                                            trace("decoded");
                                            let _ =
                                                p.send_event(Event::FaviconNative(id, url, bytes));
                                        }
                                    });
                                }
                            }
                        }
                        Ok(())
                    })),
                )?;
                Ok(())
            })),
            &mut 0,
        );
    }
}

pub fn tab_image(id: u64, bytes: Vec<u8>) -> String {
    let version = format!("{:x}", Sha256::digest(&bytes));
    let key = format!("favicon-tab-{id}");
    assets::put_image(key.clone(), bytes);
    format!("https://orbit.assets/memory/{key}?v={}", &version[..16])
}

pub fn trace(message: &str) {
    if let Some(dir) = std::env::var_os("ORBIT_TEST_DATA") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(PathBuf::from(dir).join("favicon-debug.log"))
        {
            let _ = writeln!(f, "{message}");
        }
    }
}
