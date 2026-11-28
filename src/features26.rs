//! Orbit 0.25: connecting Orbit for Android. orbit://phone shows a QR code with
//! this computer's address on the local network and a 256-bit key; the phone
//! posts its bookmarks and open tabs, sealed with AES-256-GCM, and gets this
//! computer's back the same way. Nothing goes through a server, and Orbit only
//! listens while the page is open.
use super::*;
use aes_gcm::aead::rand_core::RngCore;
use aes_gcm::aead::{Aead, OsRng, Payload};
use aes_gcm::{Aes256Gcm, KeyInit};
use base64::Engine as _;
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const AAD: &[u8] = b"orbit-sync-v1";
const MAX_BODY: usize = 16 * 1024 * 1024;
const MAX_SKEW: u64 = 600;
/// The server stops this long after the last orbit://phone tab closed.
const LINGER: Duration = Duration::from_secs(120);

#[derive(Default)]
pub struct Extra26 {
    loaded: bool,
    key: Option<[u8; 32]>,
    port: u16,
    /// Last sync: device, time (ms), added, sent, tabs.
    last: Value,
    server: Option<Server>,
    error: Option<&'static str>,
    unseen_at: Option<Instant>,
    snapshot_at: Option<Instant>,
}

struct Server {
    host: String,
    port: u16,
    stop: Arc<AtomicBool>,
    snapshot: Arc<Mutex<Value>>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn b64() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::URL_SAFE_NO_PAD
}

pub fn seal(key: &[u8; 32], plain: &[u8]) -> Vec<u8> {
    let cipher = Aes256Gcm::new_from_slice(key).expect("32-byte key");
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let mut out = nonce.to_vec();
    out.extend(cipher.encrypt(aes_gcm::Nonce::from_slice(&nonce), Payload { msg: plain, aad: AAD }).expect("encrypt"));
    out
}

pub fn open(key: &[u8; 32], sealed: &[u8]) -> Option<Vec<u8>> {
    if sealed.len() <= 12 + 16 {
        return None;
    }
    let cipher = Aes256Gcm::new_from_slice(key).ok()?;
    cipher.decrypt(aes_gcm::Nonce::from_slice(&sealed[..12]), Payload { msg: &sealed[12..], aad: AAD }).ok()
}

fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>().replace('+', "%20")
}

pub fn pair_url(host: &str, port: u16, key: &[u8; 32], name: &str) -> String {
    format!("orbit://pair?h={}&p={port}&k={}&n={}", enc(host), b64().encode(key), enc(name))
}

fn unix() -> u64 {
    now() / 1000
}

/// Web links only, trimmed: [{url,title}].
pub fn clean_links(v: &Value, max: usize) -> Vec<Value> {
    v.as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|o| {
                    let url = o["url"].as_str()?;
                    if url.len() > 4000 || !web_url(url) {
                        return None;
                    }
                    let title: String = o["title"].as_str().unwrap_or("").chars().take(300).collect();
                    Some(json!({"url":url,"title":title}))
                })
                .take(max)
                .collect()
        })
        .unwrap_or_default()
}

/// Bookmarks from the phone that this computer does not have yet.
pub fn new_bookmarks(existing: &[Value], incoming: &[Value], folder: &str, room: usize) -> Vec<Value> {
    let mut known: std::collections::HashSet<String> = existing.iter().filter_map(|b| b["url"].as_str().map(String::from)).collect();
    let mut out = Vec::new();
    for b in incoming {
        if out.len() >= room {
            break;
        }
        let url = b["url"].as_str().unwrap_or("");
        if !known.insert(url.to_string()) {
            continue;
        }
        let title = b["title"].as_str().filter(|t| !t.trim().is_empty()).unwrap_or(url);
        out.push(json!({"url":url,"title":title,"folder":folder,"createdAt":now()}));
    }
    out
}

/// Accepts a decrypted phone message: version 1 and a clock within ten minutes.
pub fn check_message(plain: &[u8], now_secs: u64) -> Option<Value> {
    let v: Value = serde_json::from_slice(plain).ok()?;
    if v["v"].as_u64() != Some(1) {
        return None;
    }
    let time = v["time"].as_u64()?;
    if time.abs_diff(now_secs) > MAX_SKEW {
        return None;
    }
    Some(v)
}

/// "POST /orbit-sync" with a body length, from the request head.
fn request_head(head: &str) -> Option<(bool, usize)> {
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let ok = first.next() == Some("POST") && first.next() == Some("/orbit-sync");
    let mut length = None;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                length = value.trim().parse::<usize>().ok();
            }
        }
    }
    Some((ok, length?))
}

fn respond(s: &mut TcpStream, status: &str, body: &[u8]) {
    let head = format!("HTTP/1.1 {status}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body);
    let _ = s.flush();
}

fn handle(mut s: TcpStream, key: &[u8; 32], snapshot: &Mutex<Value>, seen: &mut VecDeque<[u8; 12]>, proxy: &EventLoopProxy<Event>) {
    let _ = s.set_nonblocking(false);
    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(10)));
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 8192];
    let split = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if buf.len() > 16 * 1024 {
            return respond(&mut s, "431 Request Header Fields Too Large", b"");
        }
        match s.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    };
    let head = String::from_utf8_lossy(&buf[..split]).to_string();
    let Some((route_ok, length)) = request_head(&head) else {
        return respond(&mut s, "411 Length Required", b"");
    };
    if !route_ok {
        return respond(&mut s, "404 Not Found", b"");
    }
    if length > MAX_BODY {
        return respond(&mut s, "413 Payload Too Large", b"");
    }
    let mut body = buf[split + 4..].to_vec();
    while body.len() < length {
        match s.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => body.extend_from_slice(&chunk[..n]),
        }
    }
    body.truncate(length);
    let Some(plain) = open(key, &body) else {
        return respond(&mut s, "403 Forbidden", b"");
    };
    let nonce: [u8; 12] = body[..12].try_into().unwrap_or_default();
    if seen.contains(&nonce) {
        return respond(&mut s, "409 Conflict", b"");
    }
    let Some(theirs) = check_message(&plain, unix()) else {
        return respond(&mut s, "400 Bad Request", b"");
    };
    seen.push_back(nonce);
    if seen.len() > 512 {
        seen.pop_front();
    }
    let mut mine = snapshot.lock().map(|v| v.clone()).unwrap_or_default();
    mine["time"] = json!(unix());
    let reply = seal(key, &serde_json::to_vec(&mine).unwrap_or_default());
    respond(&mut s, "200 OK", &reply);
    let sent = (mine["bookmarks"].as_array().map_or(0, |a| a.len()), mine["tabs"].as_array().map_or(0, |a| a.len()));
    let _ = proxy.send_event(Event::Feature20(
        "phone26-sync".into(),
        json!({"device":theirs["device"],"bookmarks":clean_links(&theirs["bookmarks"], 5000),"tabs":clean_links(&theirs["tabs"], 500),"sentBookmarks":sent.0,"sentTabs":sent.1}),
    ));
}

fn serve(listener: TcpListener, key: [u8; 32], stop: Arc<AtomicBool>, snapshot: Arc<Mutex<Value>>, proxy: EventLoopProxy<Event>) {
    let _ = listener.set_nonblocking(true);
    let mut seen = VecDeque::new();
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((s, _)) => handle(s, &key, &snapshot, &mut seen, &proxy),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => std::thread::sleep(Duration::from_millis(300)),
        }
    }
}

/// This computer's address on the local network (no packet is sent).
fn lan_ip() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() && !ip.is_link_local() => Some(ip),
        _ => None,
    }
}

fn device_name() -> String {
    let name: String = std::env::var("COMPUTERNAME").unwrap_or_default().chars().take(40).collect();
    if name.is_empty() { "Orbit".into() } else { format!("Orbit · {name}") }
}

impl Engine {
    fn load26(&mut self) {
        if self.x26.loaded {
            return;
        }
        self.x26.loaded = true;
        let saved: Value = std::fs::read(self.store.dir.join("phone.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        self.x26.key = saved["key"]
            .as_str()
            .and_then(|k| base64::engine::general_purpose::STANDARD.decode(k).ok())
            .and_then(|b| crate::features20::dpapi(&b, false))
            .and_then(|k| <[u8; 32]>::try_from(k.as_slice()).ok());
        self.x26.port = saved["port"].as_u64().unwrap_or(0) as u16;
        self.x26.last = saved["last"].clone();
    }

    fn save26(&self) {
        let key = self.x26.key.and_then(|k| crate::features20::dpapi(&k[..], true)).map(|b| base64::engine::general_purpose::STANDARD.encode(b));
        self.save("phone", &json!({"key":key,"port":self.x26.port,"last":self.x26.last}));
    }

    fn snapshot26(&self) -> Value {
        let bookmarks: Vec<Value> = self.store.bookmarks.iter().filter(|b| b["url"].as_str().is_some_and(web_url)).take(5000).map(|b| json!({"url":b["url"],"title":b["title"]})).collect();
        let tabs: Vec<Value> = self.tabs.iter().filter(|t| web_url(&t.url)).take(500).map(|t| json!({"url":t.url,"title":t.title})).collect();
        json!({"v":1,"device":device_name(),"bookmarks":bookmarks,"tabs":tabs})
    }

    fn start26(&mut self) {
        self.load26();
        if self.x26.server.is_some() {
            return;
        }
        self.x26.error = None;
        let test = std::env::var_os("ORBIT_TEST_DATA").is_some();
        let (bind, host) = if test {
            (Ipv4Addr::LOCALHOST, std::env::var("ORBIT_TEST_SYNC_HOST").unwrap_or_else(|_| "127.0.0.1".into()))
        } else {
            match lan_ip() {
                Some(ip) => (ip, ip.to_string()),
                None => {
                    self.x26.error = Some("network");
                    return;
                }
            }
        };
        let listener = TcpListener::bind((bind, self.x26.port)).or_else(|_| TcpListener::bind((bind, 0)));
        let Ok(listener) = listener else {
            self.x26.error = Some("port");
            return;
        };
        let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
        let mut changed = port != self.x26.port;
        self.x26.port = port;
        if self.x26.key.is_none() {
            let mut k = [0u8; 32];
            OsRng.fill_bytes(&mut k);
            self.x26.key = Some(k);
            changed = true;
        }
        if changed {
            self.save26();
        }
        let key = self.x26.key.unwrap_or_default();
        let stop = Arc::new(AtomicBool::new(false));
        let snapshot = Arc::new(Mutex::new(self.snapshot26()));
        let (s, sn, proxy) = (stop.clone(), snapshot.clone(), self.proxy.clone());
        if std::thread::Builder::new().name("orbit-phone".into()).spawn(move || serve(listener, key, s, sn, proxy)).is_err() {
            self.x26.error = Some("port");
            return;
        }
        self.x26.snapshot_at = Some(Instant::now());
        self.x26.unseen_at = None;
        self.x26.server = Some(Server { host, port, stop, snapshot });
    }

    fn phone_open26(&self) -> bool {
        self.route_is("phone")
    }

    pub fn tick26(&mut self) {
        if self.x26.server.is_none() {
            return;
        }
        if self.phone_open26() {
            self.x26.unseen_at = None;
        } else if self.x26.unseen_at.get_or_insert_with(Instant::now).elapsed() >= LINGER {
            self.x26.server = None;
            return;
        }
        if self.x26.snapshot_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(3)) {
            self.x26.snapshot_at = Some(Instant::now());
            let snap = self.snapshot26();
            if let Some(server) = &self.x26.server {
                if let Ok(mut s) = server.snapshot.lock() {
                    *s = snap;
                }
            }
        }
    }

    pub fn panel_state26(&self, route: &str, state: &mut Value) {
        if route != "phone" {
            return;
        }
        let server = self.x26.server.as_ref();
        let url = server.zip(self.x26.key.as_ref()).map(|(s, k)| pair_url(&s.host, s.port, k, &device_name()));
        let hidden = self.extra.streamer;
        state["x26"] = json!({
            "incognito": self.incognito,
            "running": server.is_some(),
            "address": server.map(|s| format!("{}:{}", s.host, s.port)),
            "qr": if hidden { None } else { url.as_deref().and_then(crate::features18::qr_matrix) },
            "streamer": hidden,
            "error": self.x26.error,
            "last": self.x26.last,
            "device": device_name(),
            "test": if std::env::var_os("ORBIT_TEST_DATA").is_some() { url } else { None },
        });
    }

    pub fn event26(&mut self, kind: &str, value: &Value) -> bool {
        if kind != "phone26-sync" {
            return false;
        }
        let incoming = clean_links(&value["bookmarks"], 5000);
        let folder = if self.store.preferences.ui_language.starts_with("pl") { "Telefon" } else { "Phone" };
        let room = 20_000usize.saturating_sub(self.store.bookmarks.len());
        let added = new_bookmarks(&self.store.bookmarks, &incoming, folder, room);
        let count = added.len();
        if count > 0 {
            self.store.bookmarks.extend(added);
            self.save("bookmarks", &self.store.bookmarks);
        }
        let device: String = value["device"].as_str().unwrap_or("").chars().take(60).collect();
        self.x26.last = json!({
            "device": if device.trim().is_empty() { "Orbit Android".to_string() } else { device },
            "time": now(),
            "added": count,
            "sentBookmarks": value["sentBookmarks"],
            "sentTabs": value["sentTabs"],
            "tabs": clean_links(&value["tabs"], 500),
        });
        self.save26();
        self.broadcast();
        true
    }

    pub fn action26(&mut self, action: &str, value: &Value) -> bool {
        match action {
            "phone26-open" => {
                if !self.incognito {
                    self.start26();
                }
                self.broadcast();
            }
            "phone26-reset" => {
                self.load26();
                self.x26.server = None;
                self.x26.key = None;
                self.x26.last = Value::Null;
                self.save26();
                if !self.incognito {
                    self.start26();
                }
                self.broadcast();
            }
            "phone26-tab" => {
                if let Some(url) = value.as_str().filter(|u| web_url(u)) {
                    self.new_tab(url.to_string());
                }
            }
            "phone26-all" => {
                let urls: Vec<String> = self.x26.last["tabs"].as_array().map(|a| a.iter().filter_map(|t| t["url"].as_str().map(String::from)).collect()).unwrap_or_default();
                for url in urls.into_iter().filter(|u| web_url(u)).take(50) {
                    self.new_tab(url);
                }
            }
            "phone26-forget" => {
                self.load26();
                self.x26.last = Value::Null;
                self.save26();
                self.broadcast();
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_round_trip_and_tamper() {
        let key = [7u8; 32];
        let sealed = seal(&key, b"hello");
        assert_eq!(sealed.len(), 12 + 5 + 16);
        assert_eq!(open(&key, &sealed).unwrap(), b"hello");
        let mut bad = sealed.clone();
        bad[14] ^= 1;
        assert!(open(&key, &bad).is_none());
        assert!(open(&[8u8; 32], &sealed).is_none());
    }

    /// The same bytes the Android app produces (javax AES/GCM, 128-bit tag, AAD "orbit-sync-v1").
    #[test]
    fn opens_android_vector() {
        let key: [u8; 32] = core::array::from_fn(|i| i as u8);
        let sealed = base64::engine::general_purpose::STANDARD.decode(ANDROID_VECTOR).unwrap();
        assert_eq!(open(&key, &sealed).unwrap(), br#"{"v":1,"device":"Test"}"#);
    }
    const ANDROID_VECTOR: &str = include_str!("../qa/sync26-vector.txt");

    #[test]
    fn pair_url_matches_android_parser() {
        let key: [u8; 32] = core::array::from_fn(|i| i as u8);
        assert_eq!(pair_url("192.168.1.20", 48123, &key, "Orbit · DESK"), "orbit://pair?h=192.168.1.20&p=48123&k=AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8&n=Orbit%20%C2%B7%20DESK");
    }

    #[test]
    fn messages_need_version_and_fresh_clock() {
        assert!(check_message(br#"{"v":1,"time":1000}"#, 1300).is_some());
        assert!(check_message(br#"{"v":1,"time":1000}"#, 1700).is_none());
        assert!(check_message(br#"{"v":2,"time":1000}"#, 1000).is_none());
        assert!(check_message(br#"{"v":1}"#, 1000).is_none());
        assert!(check_message(b"junk", 1000).is_none());
    }

    #[test]
    fn links_are_cleaned_and_merged_once() {
        let links = clean_links(&json!([{"url":"https://a.example/","title":"A"},{"url":"javascript:alert(1)","title":"x"},{"url":"file:///c:/x","title":"f"},{"url":"https://b.example/"}]), 10);
        assert_eq!(links.len(), 2);
        let existing = vec![json!({"url":"https://a.example/","title":"A","folder":"Pasek zakładek"})];
        let added = new_bookmarks(&existing, &[links[0].clone(), links[1].clone(), links[1].clone()], "Telefon", 10);
        assert_eq!(added.len(), 1);
        assert_eq!(added[0]["url"], "https://b.example/");
        assert_eq!(added[0]["title"], "https://b.example/");
        assert_eq!(added[0]["folder"], "Telefon");
    }

    #[test]
    fn request_head_parsing() {
        assert_eq!(request_head("POST /orbit-sync HTTP/1.1\r\nHost: x\r\nContent-Length: 42"), Some((true, 42)));
        assert_eq!(request_head("GET / HTTP/1.1\r\ncontent-length: 0"), Some((false, 0)));
        assert_eq!(request_head("POST /orbit-sync HTTP/1.1\r\nHost: x"), None);
    }
}
