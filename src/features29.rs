//! Orbit 0.28: Orbit's own pages when a site cannot load (no internet, not
//! responding, a bad certificate), a warning for addresses that imitate known
//! sites, link previews on hover, reading time with a progress bar, memory and
//! CPU of a tab, masked e-mail addresses, Orbit Wrapped, a hardware
//! acceleration switch, Spotify in the sidebar and the verified repo.orbit.
use super::*;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use ureq::ResponseExt;
use windows::core::Interface;

pub const REPO: &str = "https://github.com/tofikdeveloper/OrbitBrowser";
const PREVIEW_CACHE: usize = 200;
const MAX_ALIASES: usize = 500;
const MAX_INBOXES: usize = 20;

/// Hosts the user chose to open anyway this session (look-alike or bad certificate).
static ALLOWED: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn allow_host(host: &str) {
    if let Ok(mut list) = ALLOWED.lock() {
        let host = host.to_ascii_lowercase();
        if !list.contains(&host) {
            list.push(host);
        }
    }
}

pub fn host_allowed(host: &str) -> bool {
    ALLOWED.lock().is_ok_and(|l| l.iter().any(|h| h.eq_ignore_ascii_case(host)))
}

fn host_of(url: &str) -> Option<String> {
    url::Url::parse(url).ok().and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()))
}

/* ---------------- repo.orbit ---------------- */

/// `repo.orbit` (and `repo.orbit/releases`…) opens Orbit's repository.
pub fn repo_alias(input: &str) -> Option<String> {
    let s = input.trim();
    let lower = s.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://")).unwrap_or(&lower);
    let tail = rest.strip_prefix("repo.orbit")?;
    if !(tail.is_empty() || tail.starts_with('/') || tail.starts_with('?') || tail.starts_with('#')) {
        return None;
    }
    // keep the user's own casing after the alias
    let start = s.len() - tail.len();
    let tail = &s[start..];
    let tail = if tail == "/" { "" } else { tail };
    let url = format!("{REPO}{tail}");
    url::Url::parse(&url).ok().map(|u| u.to_string())
}

/// Orbit's repository on GitHub (over HTTPS), for the verified badge.
pub fn verified(url: &str) -> bool {
    let Ok(u) = url::Url::parse(url) else { return false };
    if u.scheme() != "https" || u.host_str() != Some("github.com") || u.port().is_some() || !u.username().is_empty() {
        return false;
    }
    let mut parts = u.path_segments().into_iter().flatten();
    parts.next().is_some_and(|p| p.eq_ignore_ascii_case("tofikdeveloper")) && parts.next().is_some_and(|p| p.eq_ignore_ascii_case("OrbitBrowser"))
}

/// What the address bar shows for Orbit's repository.
pub fn repo_shown(url: &str) -> Option<String> {
    if !verified(url) {
        return None;
    }
    let u = url::Url::parse(url).ok()?;
    let path: Vec<&str> = u.path_segments()?.skip(2).filter(|s| !s.is_empty()).collect();
    let mut shown = String::from("repo.orbit");
    if !path.is_empty() {
        shown.push('/');
        shown.push_str(&path.join("/"));
    }
    if let Some(q) = u.query() {
        shown.push('?');
        shown.push_str(q);
    }
    if let Some(f) = u.fragment() {
        shown.push('#');
        shown.push_str(f);
    }
    Some(shown)
}

/* ---------------- look-alike addresses ---------------- */

/// (name, real domains, compare by one typo, strict: the name alone on another domain is suspicious)
const BRANDS: &[(&str, &[&str], bool, bool)] = &[
    ("google", &["google.com"], true, false),
    ("youtube", &["youtube.com", "youtu.be"], true, false),
    ("facebook", &["facebook.com"], true, false),
    ("instagram", &["instagram.com"], true, false),
    ("whatsapp", &["whatsapp.com"], true, false),
    ("messenger", &["messenger.com"], true, false),
    ("paypal", &["paypal.com", "paypal.me"], true, false),
    ("allegro", &["allegro.pl", "allegro.cz", "allegro.sk", "allegro.hu", "allegro.eu", "allegro.tech", "allegrolokalnie.pl"], true, true),
    ("allegrolokalnie", &["allegrolokalnie.pl"], true, true),
    ("olx", &["olx.pl", "olx.ua", "olx.ro", "olx.pt", "olx.bg", "olx.kz", "olx.uz", "olx.com"], false, true),
    ("vinted", &["vinted.pl", "vinted.com", "vinted.fr", "vinted.de", "vinted.it", "vinted.es", "vinted.cz", "vinted.lt"], false, false),
    ("amazon", &["amazon.com"], true, false),
    ("ebay", &["ebay.com"], false, false),
    ("aliexpress", &["aliexpress.com", "aliexpress.us"], true, false),
    ("apple", &["apple.com"], false, false),
    ("icloud", &["icloud.com"], true, false),
    ("microsoft", &["microsoft.com"], true, false),
    ("outlook", &["outlook.com"], true, false),
    ("netflix", &["netflix.com"], true, false),
    ("spotify", &["spotify.com"], true, false),
    ("discord", &["discord.com", "discord.gg", "discordapp.com"], true, false),
    ("steampowered", &["steampowered.com"], true, false),
    ("steamcommunity", &["steamcommunity.com"], true, false),
    ("epicgames", &["epicgames.com"], true, false),
    ("roblox", &["roblox.com"], true, false),
    ("tiktok", &["tiktok.com"], true, false),
    ("twitter", &["twitter.com", "x.com"], false, false),
    ("linkedin", &["linkedin.com"], true, false),
    ("github", &["github.com", "github.io"], true, false),
    ("binance", &["binance.com"], true, false),
    ("coinbase", &["coinbase.com"], true, false),
    ("revolut", &["revolut.com"], false, false),
    ("mbank", &["mbank.pl", "mbank.cz", "mbank.sk"], false, true),
    ("pkobp", &["pkobp.pl"], false, true),
    ("ipko", &["ipko.pl"], false, true),
    ("santander", &["santander.pl", "santander.com"], true, false),
    ("pekao", &["pekao.com.pl"], false, true),
    ("inpost", &["inpost.pl", "inpost.eu", "inpost.co.uk", "inpost.it", "inpost.es", "inpost.fr"], false, true),
    ("pocztapolska", &["pocztapolska.pl", "poczta-polska.pl"], true, true),
];

/// Real sites whose names look like a brand plus a word.
const NOT_LOOKALIKE: &[&str] = &[
    "google-analytics.com", "youtube-nocookie.com", "amazon-adsystem.com", "facebook-hardware.com", "microsoft-edge.com",
    "poczta-polska.pl", "allegro-pay.pl", "finance", "allegra", "discard", "goggle", "googly", "twister", "revolt", "rinbank",
];

/// Words phishing addresses add to a brand name ("paypal-login", "allegro-pl").
const BAIT: &[&str] = &[
    "login", "logowanie", "secure", "verify", "weryfikacja", "account", "konto", "support", "pl", "pay", "payment", "platnosc", "oferta",
    "dostawa", "paczka", "help", "update", "id", "signin", "auth", "wallet", "gift", "nitro", "free", "bonus", "promo", "sklep", "shop",
    "online", "service", "official", "app", "bank", "safe", "check", "zwrot", "blik",
];

/// The part of a host you buy: `allegro` and `allegro.pl` from `www.allegro.pl`.
pub fn registrable(host: &str) -> Option<(String, String)> {
    let labels: Vec<&str> = host.trim_end_matches('.').split('.').filter(|l| !l.is_empty()).collect();
    if labels.len() < 2 {
        return None;
    }
    let tld = labels[labels.len() - 1];
    let second = labels[labels.len() - 2];
    let take = if labels.len() >= 3 && tld.len() == 2 && ["com", "co", "org", "net", "gov", "edu", "ac", "biz", "info", "waw"].contains(&second) { 3 } else { 2 };
    let domain = labels[labels.len() - take..].join(".");
    Some((labels[labels.len() - take].to_string(), domain))
}

/// Digits and letter pairs that pass for other letters (0→o, 1→l, rn→m).
fn skeleton(s: &str) -> String {
    let s = s.to_ascii_lowercase().replace('-', "").replace("rn", "m").replace("vv", "w");
    s.chars()
        .map(|c| match c {
            '0' => 'o',
            '1' | 'i' | '|' => 'l',
            '3' => 'e',
            '4' => 'a',
            '5' => 's',
            '7' => 't',
            '@' => 'a',
            other => other,
        })
        .collect()
}

/// One letter added, removed, changed or two letters swapped.
fn one_typo(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a == b {
        return false;
    }
    let (n, m) = (a.len(), b.len());
    if n.abs_diff(m) > 1 {
        return false;
    }
    if n == m {
        let diff: Vec<usize> = (0..n).filter(|&i| a[i] != b[i]).collect();
        return diff.len() == 1 || (diff.len() == 2 && diff[1] == diff[0] + 1 && a[diff[0]] == b[diff[1]] && a[diff[1]] == b[diff[0]]);
    }
    let (long, short) = if n > m { (&a, &b) } else { (&b, &a) };
    let mut i = 0;
    while i < short.len() && long[i] == short[i] {
        i += 1;
    }
    long[i + 1..] == short[i..]
}

/// The real site an address seems to imitate, if any.
pub fn lookalike(url: &str) -> Option<&'static str> {
    let u = url::Url::parse(url).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    let host = u.host_str()?.to_ascii_lowercase();
    if host.parse::<std::net::IpAddr>().is_ok() || host.starts_with('[') || host.ends_with(".localhost") || host.ends_with(".test") || host.ends_with(".local") {
        return None;
    }
    let (label, domain) = registrable(&host)?;
    if NOT_LOOKALIKE.contains(&domain.as_str()) || NOT_LOOKALIKE.contains(&label.as_str()) {
        return None;
    }
    let real = |d: &str| domain == d || host == d || host.ends_with(&format!(".{d}"));
    if BRANDS.iter().any(|(_, domains, _, _)| domains.iter().any(|d| real(d))) {
        return None;
    }
    let skel = skeleton(&label);
    for (brand, domains, typo, strict) in BRANDS {
        let first = domains[0];
        if label == *brand {
            if *strict {
                return Some(first);
            }
            continue;
        }
        // paypal.com.secure-login.xyz, allegro.pl-oferta.shop
        if domains.iter().any(|d| host.starts_with(&format!("{d}.")) || host.contains(&format!(".{d}.")) || host.starts_with(&format!("{d}-")) || host.contains(&format!(".{d}-"))) {
            return Some(first);
        }
        if skel == skeleton(brand) {
            return Some(first);
        }
        if *typo && brand.len() >= 6 && label.len() >= 6 && one_typo(&label, brand) {
            return Some(first);
        }
        // allegro-pl, paypal-login, nitro-discord
        let tokens: Vec<&str> = label.split('-').filter(|t| !t.is_empty()).collect();
        if tokens.len() > 1 && brand.len() >= 3 {
            let named = tokens.iter().any(|t| t == brand || skeleton(t) == skeleton(brand));
            if named && (*strict || tokens.iter().any(|t| BAIT.contains(t))) {
                return Some(first);
            }
        }
    }
    None
}

/* ---------------- why a page did not load ---------------- */

pub fn error_kind(status: i32) -> &'static str {
    match status {
        1..=5 => "cert",
        6 => "unreachable",
        7 => "timeout",
        8 => "bad",
        9 | 10 => "reset",
        11 => "offline",
        12 => "refused",
        13 => "dns",
        15 => "redirect",
        17 | 18 => "auth",
        _ => "generic",
    }
}

/// WebView2 reports some failures (a refused connection) as "unknown":
/// try the server once to tell the user what actually happened.
pub fn probe(url: &str) -> Option<(&'static str, &'static str)> {
    use std::net::{TcpStream, ToSocketAddrs};
    let u = url::Url::parse(url).ok()?;
    let host = u.host_str()?.trim_start_matches('[').trim_end_matches(']').to_string();
    let port = u.port_or_known_default()?;
    let addrs: Vec<_> = match (host.as_str(), port).to_socket_addrs() {
        Ok(a) => a.collect(),
        Err(_) => return Some(("dns", "ERR_NAME_NOT_RESOLVED")),
    };
    let addr = addrs.first()?;
    match TcpStream::connect_timeout(addr, Duration::from_secs(5)) {
        Ok(_) => None,
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => Some(("refused", "ERR_CONNECTION_REFUSED")),
        Err(e) if e.kind() == std::io::ErrorKind::TimedOut => Some(("timeout", "ERR_CONNECTION_TIMED_OUT")),
        Err(_) => Some(("unreachable", "ERR_ADDRESS_UNREACHABLE")),
    }
}

pub fn error_code(status: i32) -> &'static str {
    match status {
        1 => "NET::ERR_CERT_COMMON_NAME_INVALID",
        2 => "NET::ERR_CERT_DATE_INVALID",
        3 => "ERR_BAD_SSL_CLIENT_AUTH_CERT",
        4 => "NET::ERR_CERT_REVOKED",
        5 => "NET::ERR_CERT_INVALID",
        6 => "ERR_ADDRESS_UNREACHABLE",
        7 => "ERR_TIMED_OUT",
        8 => "ERR_INVALID_RESPONSE",
        9 => "ERR_CONNECTION_ABORTED",
        10 => "ERR_CONNECTION_RESET",
        11 => "ERR_INTERNET_DISCONNECTED",
        12 => "ERR_CONNECTION_REFUSED",
        13 => "ERR_NAME_NOT_RESOLVED",
        15 => "ERR_TOO_MANY_REDIRECTS",
        17 | 18 => "ERR_INVALID_AUTH_CREDENTIALS",
        _ => "ERR_FAILED",
    }
}

/* ---------------- link previews ---------------- */

fn agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(seconds)))
        .max_redirects(5)
        .tls_config(ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .build()
        .new_agent()
}

/// Previews never reach this computer or the local network (tests use 127.0.0.1).
pub fn previewable(url: &str) -> bool {
    let Ok(u) = url::Url::parse(url) else { return false };
    if !matches!(u.scheme(), "http" | "https") || !u.username().is_empty() || u.password().is_some() {
        return false;
    }
    let test = std::env::var_os("ORBIT_TEST_DATA").is_some();
    match u.host() {
        Some(url::Host::Domain(d)) => {
            let d = d.to_ascii_lowercase();
            !(d == "localhost" || d.ends_with(".localhost") || d.ends_with(".local") || d.ends_with(".internal") || !d.contains('.'))
        }
        Some(url::Host::Ipv4(ip)) => (test && ip.is_loopback()) || !(ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified() || ip.is_broadcast() || ip.is_documentation()),
        Some(url::Host::Ipv6(ip)) => !(ip.is_loopback() || ip.is_unspecified() || (ip.segments()[0] & 0xfe00) == 0xfc00 || (ip.segments()[0] & 0xffc0) == 0xfe80),
        None => false,
    }
}

fn clean(text: &str, n: usize) -> String {
    let t: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out: String = t.chars().take(n).collect();
    if t.chars().count() > n {
        out.push('…');
    }
    out
}

/// Title, description, image and site name from a page's markup.
pub fn parse_preview(html: &str, base: &str) -> Value {
    let doc = scraper::Html::parse_document(html);
    let meta = |names: &[&str]| -> Option<String> {
        for name in names {
            for attr in ["property", "name"] {
                if let Ok(sel) = scraper::Selector::parse(&format!("meta[{attr}=\"{name}\"]")) {
                    if let Some(v) = doc.select(&sel).filter_map(|e| e.value().attr("content")).map(str::trim).find(|v| !v.is_empty()) {
                        return Some(v.to_string());
                    }
                }
            }
        }
        None
    };
    let title = meta(&["og:title", "twitter:title"]).or_else(|| {
        scraper::Selector::parse("title").ok().and_then(|s| doc.select(&s).next().map(|e| e.text().collect::<String>()))
    });
    let base_url = url::Url::parse(base).ok();
    let image = meta(&["og:image", "og:image:url", "twitter:image", "twitter:image:src"])
        .and_then(|i| base_url.as_ref().and_then(|b| b.join(&i).ok()))
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .map(|u| u.to_string());
    json!({
        "title": clean(&title.unwrap_or_default(), 140),
        "description": clean(&meta(&["og:description", "description", "twitter:description"]).unwrap_or_default(), 260),
        "site": clean(&meta(&["og:site_name", "application-name"]).unwrap_or_default(), 60),
        "image": image,
    })
}

fn read_limited(response: &mut ureq::http::Response<ureq::Body>, limit: u64) -> Option<Vec<u8>> {
    response.body_mut().with_config().limit(limit).read_to_vec().ok()
}

/// Fetches a linked page without cookies and makes a small card from it.
fn fetch_preview(url: &str) -> Value {
    let agent = agent(7);
    let Ok(mut response) = agent
        .get(url)
        .header("User-Agent", concat!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Orbit/", env!("CARGO_PKG_VERSION"), " (link preview)"))
        .header("Accept", "text/html,application/xhtml+xml")
        .call()
    else {
        return json!({"failed": true});
    };
    let final_url = response.get_uri().to_string();
    let kind = response.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    if !kind.contains("html") {
        let name = url::Url::parse(&final_url).ok().and_then(|u| u.path_segments().and_then(|mut s| s.next_back().map(str::to_string))).unwrap_or_default();
        return json!({"title": clean(&name, 140), "description": "", "site": "", "file": kind.split(';').next().unwrap_or(""), "url": final_url});
    }
    let Some(bytes) = read_limited(&mut response, 900 * 1024) else { return json!({"failed": true}) };
    let html = String::from_utf8_lossy(&bytes);
    let mut card = parse_preview(&html, &final_url);
    if let Some(image) = card["image"].as_str().map(str::to_string).filter(|i| previewable(i)) {
        card["image"] = fetch_image(&agent, &image).map(Value::String).unwrap_or(Value::Null);
    } else {
        card["image"] = Value::Null;
    }
    card["url"] = json!(final_url);
    card
}

/// The preview image as a small data: URL, so the page never contacts its host.
fn fetch_image(agent: &ureq::Agent, url: &str) -> Option<String> {
    use base64::Engine as _;
    let mut response = agent.get(url).header("Accept", "image/webp,image/png,image/jpeg,image/gif").call().ok()?;
    let kind = response.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    if !["image/png", "image/jpeg", "image/webp", "image/gif"].iter().any(|k| kind.starts_with(k)) {
        return None;
    }
    let bytes = read_limited(&mut response, 3 * 1024 * 1024)?;
    if bytes.len() <= 120 * 1024 {
        let mime = kind.split(';').next().unwrap_or("image/png").trim().to_string();
        return Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes)));
    }
    let picture = image::load_from_memory(&bytes).ok()?;
    let small = picture.thumbnail(640, 360).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 78).encode_image(&small).ok()?;
    Some(format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(&out)))
}

/* ---------------- masked e-mail addresses ---------------- */

/// Providers that deliver `name+tag@…` to `name@…`.
const PLUS_PROVIDERS: &[&str] = &["gmail.com", "googlemail.com", "outlook.com", "hotmail.com", "live.com", "outlook.pl", "icloud.com", "me.com", "proton.me", "protonmail.com", "pm.me", "fastmail.com", "zoho.com", "tutanota.com", "tuta.io"];

pub fn plus_supported(email: &str) -> bool {
    email.rsplit_once('@').is_some_and(|(_, d)| PLUS_PROVIDERS.contains(&d.to_ascii_lowercase().as_str()))
}

pub fn valid_email(email: &str) -> bool {
    let Some((name, domain)) = email.trim().split_once('@') else { return false };
    !name.is_empty() && name.len() <= 64 && domain.contains('.') && domain.len() <= 190 && !domain.starts_with('.') && !domain.ends_with('.')
        && email.chars().all(|c| c.is_ascii_alphanumeric() || "@._+-".contains(c))
}

/// `ty+allegro@gmail.com` for allegro.pl.
pub fn plus_alias(email: &str, site_url: &str) -> Option<String> {
    let email = email.trim().to_ascii_lowercase();
    if !valid_email(&email) || !plus_supported(&email) {
        return None;
    }
    let (name, domain) = email.split_once('@')?;
    let name = name.split('+').next()?;
    let host = host_of(site_url)?;
    let (label, _) = registrable(&host)?;
    let tag: String = label.chars().filter(|c| c.is_ascii_alphanumeric()).take(24).collect();
    if tag.is_empty() {
        return None;
    }
    Some(format!("{name}+{tag}@{domain}"))
}

fn mail_base() -> String {
    if std::env::var_os("ORBIT_TEST_DATA").is_some() {
        if let Ok(url) = std::env::var("ORBIT_TEST_MAIL") {
            if url::Url::parse(&url).is_ok_and(|u| u.scheme() == "http" && u.host_str() == Some("127.0.0.1")) {
                return url.trim_end_matches('/').to_string();
            }
        }
    }
    "https://api.mail.tm".into()
}

fn mail_call(method: &str, path: &str, token: Option<&str>, body: Option<Value>) -> Result<Value, String> {
    let url = format!("{}{path}", mail_base());
    let agent = agent(12);
    let auth = token.map(|t| format!("Bearer {t}"));
    let result = if method == "POST" {
        let mut req = agent.post(&url).header("Content-Type", "application/json").header("Accept", "application/json");
        if let Some(a) = &auth {
            req = req.header("Authorization", a);
        }
        let text = body.unwrap_or(Value::Null).to_string();
        req.send(text.as_str())
    } else {
        let mut req = agent.get(&url).header("Accept", "application/json");
        if let Some(a) = &auth {
            req = req.header("Authorization", a);
        }
        req.call()
    };
    let mut response = result.map_err(|e| e.to_string())?;
    let bytes = read_limited(&mut response, 2 * 1024 * 1024).ok_or("read")?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

fn members(v: &Value) -> Vec<Value> {
    v.as_array().cloned().or_else(|| v["hydra:member"].as_array().cloned()).unwrap_or_default()
}

fn random_word(n: usize) -> String {
    uuid::Uuid::new_v4().simple().to_string().chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).take(n).collect()
}

/// A new temporary inbox (mail.tm). Only runs when the user picks it.
fn create_inbox() -> Result<Value, String> {
    let domains = members(&mail_call("GET", "/domains", None, None)?);
    let domain = domains.iter().filter(|d| d["isActive"].as_bool() != Some(false)).find_map(|d| d["domain"].as_str()).ok_or("no domain")?.to_string();
    let address = format!("orbit{}@{domain}", random_word(10));
    let password = format!("{}{}", random_word(16), random_word(16));
    mail_call("POST", "/accounts", None, Some(json!({"address": address, "password": password})))?;
    let token = mail_call("POST", "/token", None, Some(json!({"address": address, "password": password})))?["token"].as_str().ok_or("no token")?.to_string();
    Ok(json!({"address": address, "password": password, "token": token}))
}

fn read_inbox(token: &str) -> Result<Vec<Value>, String> {
    let list = members(&mail_call("GET", "/messages?page=1", Some(token), None)?);
    let mut out = Vec::new();
    for m in list.into_iter().take(15) {
        let id = m["id"].as_str().unwrap_or("").to_string();
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            continue;
        }
        let full = mail_call("GET", &format!("/messages/{id}"), Some(token), None).unwrap_or(Value::Null);
        out.push(json!({
            "id": id,
            "from": clean(m["from"]["address"].as_str().unwrap_or(""), 120),
            "name": clean(m["from"]["name"].as_str().unwrap_or(""), 80),
            "subject": clean(m["subject"].as_str().unwrap_or(""), 200),
            "at": m["createdAt"],
            "text": full["text"].as_str().unwrap_or(m["intro"].as_str().unwrap_or("")).chars().take(20_000).collect::<String>(),
        }));
    }
    Ok(out)
}

/* ---------------- Orbit Wrapped ---------------- */

pub struct WrappedInput<'a> {
    pub days: Vec<String>,
    pub previous: Vec<String>,
    pub time: &'a std::collections::BTreeMap<String, std::collections::BTreeMap<String, u64>>,
    pub blocked: &'a std::collections::BTreeMap<String, [u64; 2]>,
    pub history: &'a [Value],
    pub start_ms: u64,
    pub end_ms: u64,
    pub highlights: usize,
    pub achievements: Vec<Value>,
}

/// The week or month in numbers, all from data that stays on this computer.
pub fn wrapped(input: WrappedInput) -> Value {
    let mut hosts: HashMap<String, u64> = HashMap::new();
    let mut per_day = Vec::new();
    let mut total = 0;
    for day in &input.days {
        let mut day_total = 0;
        if let Some(map) = input.time.get(day) {
            for (host, secs) in map {
                *hosts.entry(host.clone()).or_default() += secs;
                day_total += secs;
            }
        }
        total += day_total;
        per_day.push(json!({"day": day, "seconds": day_total}));
    }
    let prev_total: u64 = input.previous.iter().filter_map(|d| input.time.get(d)).flat_map(|m| m.values()).sum();
    let (mut ads, mut trackers) = (0, 0);
    for day in &input.days {
        if let Some([a, t]) = input.blocked.get(day) {
            ads += a;
            trackers += t;
        }
    }
    let mut top: Vec<(String, u64)> = hosts.into_iter().collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let visits: Vec<&Value> = input.history.iter().filter(|v| v["visitedAt"].as_u64().is_some_and(|t| t >= input.start_ms && t < input.end_ms)).collect();
    let mut visit_hosts: HashMap<String, u64> = HashMap::new();
    for v in &visits {
        if let Some(h) = v["url"].as_str().and_then(features18::site_host) {
            *visit_hosts.entry(h).or_default() += 1;
        }
    }
    let older: HashSet<String> = input
        .history
        .iter()
        .filter(|v| v["visitedAt"].as_u64().is_some_and(|t| t < input.start_ms))
        .filter_map(|v| v["url"].as_str().and_then(features18::site_host))
        .collect();
    let new_sites = visit_hosts.keys().filter(|h| !older.contains(*h)).count();
    if top.is_empty() {
        let mut by_visits: Vec<(String, u64)> = visit_hosts.iter().map(|(h, n)| (h.clone(), *n)).collect();
        by_visits.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        top = by_visits.into_iter().map(|(h, _)| (h, 0)).take(5).collect();
    }
    let busiest = per_day.iter().max_by_key(|d| d["seconds"].as_u64().unwrap_or(0)).filter(|d| d["seconds"].as_u64().unwrap_or(0) > 0).cloned();
    // a blocked ad saves about 1.5 s of loading, a tracker about 0.1 s
    let saved = (ads as f64 * 1.5 + trackers as f64 * 0.1).round() as u64;
    let times: Vec<u64> = visits.iter().filter_map(|v| v["visitedAt"].as_u64()).take(5000).collect();
    json!({
        "days": per_day,
        "seconds": total,
        "previousSeconds": prev_total,
        "top": top.iter().take(5).map(|(h, s)| json!({"host": h, "seconds": s, "visits": visit_hosts.get(h).copied().unwrap_or(0)})).collect::<Vec<_>>(),
        "sites": visit_hosts.len().max(top.len()),
        "pages": visits.len(),
        "newSites": new_sites,
        "ads": ads,
        "trackers": trackers,
        "savedSeconds": saved,
        "savedMiB": ((ads + trackers) as f64 * 30.0 / 1024.0 * 10.0).round() / 10.0,
        "busiest": busiest,
        "visitTimes": times,
        "highlights": input.highlights,
        "achievements": input.achievements,
    })
}

/* ---------------- the engine ---------------- */

#[derive(Default)]
pub struct Extra29 {
    loaded: bool,
    /// The last route sent to the Orbit page panel, until the page confirms it.
    /// A panel that is still loading drops it, so it is sent again once ready.
    /// (route, #hash, script).
    pub route_pending: Option<(String, String, String)>,
    /// Why the page in a tab did not load.
    errors: HashMap<u64, Value>,
    previews: HashMap<String, Value>,
    preview_order: Vec<String>,
    preview_wait: HashMap<String, Vec<(u64, String)>>,
    reading: HashMap<u64, Value>,
    /// tab → renderer process, and the last CPU time seen for each process.
    procs: HashMap<u64, (u32, usize)>,
    cpu_seen: HashMap<u32, (u64, Instant)>,
    usage: HashMap<u64, Value>,
    procs_at: Option<Instant>,
    procs_busy: bool,
    emails: Value,
    inbox: HashMap<String, Vec<Value>>,
    inbox_busy: bool,
    mask_busy: bool,
    mail_error: Option<String>,
    period: String,
    offset: i64,
    /// The last page that loaded in each tab (the page "back" returns to).
    last_ok: HashMap<u64, String>,
    flags: Value,
}

/// Days since 1970 by the local calendar (screen time is kept by local dates).
fn local_days() -> i64 {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let (y, m, d) = (t.wYear as i64, t.wMonth as i64, t.wDay as i64);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// After "Restart", the new Orbit waits for the old one to close first.
pub fn wait_for_restart() {
    let Some(pid) = std::env::var("ORBIT_RESTART29").ok().and_then(|v| v.parse::<u32>().ok()) else { return };
    unsafe {
        std::env::remove_var("ORBIT_RESTART29");
        use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
        if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(handle, 20_000);
            let _ = windows::Win32::Foundation::CloseHandle(handle);
        }
    }
}

/// Extra WebView2 switches for the hardware acceleration setting.
pub fn gpu_args(hardware: bool) -> &'static str {
    if hardware { "" } else { " --disable-gpu --disable-gpu-compositing --disable-accelerated-video-decode" }
}

impl Engine {
    fn load29(&mut self) {
        if self.x29.loaded {
            return;
        }
        self.x29.loaded = true;
        self.x29.period = "week".into();
        let read = |name: &str| -> Value { std::fs::read(self.store.dir.join(format!("{name}.json"))).ok().filter(|b| b.len() < 4 * 1024 * 1024).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() };
        let mut emails = read("masked-emails");
        for key in ["aliases", "inboxes"] {
            if !emails[key].is_array() {
                emails[key] = json!([]);
            }
        }
        if !emails["base"].is_string() {
            emails["base"] = json!("");
        }
        self.x29.emails = emails;
        let mut flags = read("orbit29");
        if !flags.is_object() {
            flags = json!({});
        }
        self.x29.flags = flags;
        // Spotify joins the sidebar once, if there is room and it is not there yet
        if !self.incognito && self.x29.flags["spotify"].is_null() {
            self.x29.flags["spotify"] = json!(true);
            self.save("orbit29", &self.x29.flags);
            let socials = &self.store.preferences.social_shortcuts;
            if socials.len() < 8 && !socials.iter().any(|s| s.url.contains("spotify.com") || s.id == "spotify") {
                self.store.preferences.social_shortcuts.push(crate::model::SocialShortcut { id: "spotify".into(), name: "Spotify".into(), url: "https://open.spotify.com/".into(), icon: "spotify".into() });
                self.save("preferences", &self.store.preferences);
            }
        }
    }

    fn save_emails29(&self) {
        if !self.incognito {
            self.save("masked-emails", &self.x29.emails);
        }
    }

    /* ---------- errors ---------- */

    pub fn error29(&self, id: u64) -> Value {
        self.x29.errors.get(&id).cloned().unwrap_or(Value::Null)
    }

    /// A look-alike address was stopped before it loaded.
    fn stop_lookalike29(&mut self, id: u64, url: &str, real: &str) {
        let host = host_of(url).unwrap_or_default();
        let back = self.x29.last_ok.get(&id).filter(|p| p.as_str() != url).map(|p| json!(p)).unwrap_or(Value::Null);
        self.x29.errors.insert(id, json!({"kind": "phish", "host": host, "url": url, "real": real, "back": back}));
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
            tab.url = url.to_string();
            tab.loading = false;
            tab.error = Some("Ta strona może być niebezpieczna.".into());
            if let Some(view) = &tab.view {
                let _ = view.set_visible(false);
            }
        }
        self.layout();
        self.broadcast();
    }

    /* ---------- reading time, previews ---------- */

    fn send_page29(&self, id: u64, script: String) {
        if let Some(view) = self.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()) {
            let _ = view.evaluate_script(&script);
        }
    }

    fn preview29(&mut self, sender: u64, url: &str, ask: &str) {
        if !previewable(url) || !self.store.preferences.link_previews {
            return;
        }
        let url = url.split('#').next().unwrap_or(url).to_string();
        if let Some(card) = self.x29.previews.get(&url) {
            self.send_page29(sender, format!("window.__orbit29?.peek({},{});", json!(ask), card));
            return;
        }
        let waiting = self.x29.preview_wait.entry(url.clone()).or_default();
        waiting.push((sender, ask.to_string()));
        if waiting.len() > 1 {
            return;
        }
        let p = self.proxy.clone();
        std::thread::spawn(move || {
            let card = fetch_preview(&url);
            let _ = p.send_event(Event::Feature20("preview29".into(), json!({"url": url, "card": card})));
        });
    }

    /* ---------- memory and CPU per tab ---------- */

    fn refresh_procs29(&mut self) {
        if self.x29.procs_busy {
            return;
        }
        self.x29.procs_at = Some(Instant::now());
        let frames: Vec<(u64, u32)> = self
            .tabs
            .iter()
            .filter_map(|t| {
                let view = t.view.as_ref()?;
                let core = view.webview().cast::<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_20>().ok()?;
                let mut frame = 0u32;
                unsafe { core.FrameId(&mut frame).ok()? };
                Some((t.id, frame))
            })
            .collect();
        let Ok(env) = self.chrome.environment().cast::<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment13>() else { return };
        let p = self.proxy.clone();
        self.x29.procs_busy = true;
        let handler = webview2_com::GetProcessExtendedInfosCompletedHandler::create(Box::new(move |result, list| {
            let mut map = serde_json::Map::new();
            if result.is_ok() {
                if let Some(list) = list {
                    let _ = (|| -> windows::core::Result<()> {
                        let mut count = 0;
                        unsafe { list.Count(&mut count)? };
                        for i in 0..count {
                            let info = unsafe { list.GetValueAtIndex(i)? };
                            let mut pid = 0;
                            unsafe { info.ProcessInfo()?.ProcessId(&mut pid)? };
                            let frames_list = unsafe { info.AssociatedFrameInfos()? };
                            let iter = unsafe { frames_list.GetIterator()? };
                            let mut has = windows::core::BOOL::default();
                            unsafe { iter.HasCurrent(&mut has)? };
                            while has.as_bool() {
                                if let Ok(frame) = unsafe { iter.GetCurrent() }.and_then(|f| f.cast::<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2FrameInfo2>()) {
                                    let mut fid = 0;
                                    if unsafe { frame.FrameId(&mut fid) }.is_ok() {
                                        for (tab, want) in &frames {
                                            if *want == fid {
                                                map.insert(tab.to_string(), json!(pid));
                                            }
                                        }
                                    }
                                }
                                unsafe { iter.MoveNext(&mut has)? };
                            }
                        }
                        Ok(())
                    })();
                }
            }
            let _ = p.send_event(Event::Feature20("procs29".into(), Value::Object(map)));
            Ok(())
        }));
        if unsafe { env.GetProcessExtendedInfos(&handler) }.is_err() {
            self.x29.procs_busy = false;
        }
    }

    fn measure29(&mut self, map: &Value) {
        use windows::Win32::Foundation::{CloseHandle, FILETIME};
        use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
        use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
        let pairs: Vec<(u64, u32)> = map.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.parse().ok()?, v.as_u64()? as u32))).collect();
        let mut shared: HashMap<u32, usize> = HashMap::new();
        for (_, pid) in &pairs {
            *shared.entry(*pid).or_default() += 1;
        }
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
        self.x29.procs = pairs.iter().map(|(t, p)| (*t, (*p, shared[p]))).collect();
        let mut usage = HashMap::new();
        let mut seen_now = HashMap::new();
        for (pid, n) in &shared {
            unsafe {
                let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, *pid) else { continue };
                let mut mem: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
                mem.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
                let ram = if GetProcessMemoryInfo(h, (&mut mem as *mut PROCESS_MEMORY_COUNTERS_EX).cast(), mem.cb).is_ok() { mem.PrivateUsage as f64 / 1048576.0 } else { -1.0 };
                let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
                let mut cpu = Value::Null;
                if GetProcessTimes(h, &mut a, &mut b, &mut k, &mut u).is_ok() {
                    let ticks = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
                    let total = ticks(k) + ticks(u);
                    if let Some((old, at)) = self.x29.cpu_seen.get(pid) {
                        let secs = at.elapsed().as_secs_f64().max(0.05);
                        cpu = json!(((total.saturating_sub(*old) as f64 / 10_000_000.0 / secs / cores) * 1000.0).round() / 10.0);
                    }
                    seen_now.insert(*pid, (total, Instant::now()));
                }
                let _ = CloseHandle(h);
                usage.insert(*pid, json!({"pid": pid, "ramMiB": (ram * 10.0).round() / 10.0, "cpu": cpu, "shared": n}));
            }
        }
        self.x29.cpu_seen = seen_now;
        self.x29.usage = pairs.iter().filter_map(|(t, p)| Some((*t, usage.get(p)?.clone()))).collect();
    }

    pub(crate) fn usage29(&self, id: u64) -> Value {
        match self.tabs.iter().find(|t| t.id == id) {
            Some(t) if t.view.is_none() => json!({"asleep": true}),
            Some(t) if t.frozen => {
                let mut v = self.x29.usage.get(&id).cloned().unwrap_or(json!({}));
                v["frozen"] = json!(true);
                v
            }
            Some(_) => self.x29.usage.get(&id).cloned().unwrap_or(Value::Null),
            None => Value::Null,
        }
    }

    /* ---------- masked e-mails ---------- */

    fn alias_base29(&self) -> String {
        let base = self.x29.emails["base"].as_str().unwrap_or("").to_string();
        if !base.is_empty() {
            return base;
        }
        self.x20.profiles.iter().filter_map(|p| p["email"].as_str()).find(|e| plus_supported(e)).unwrap_or("").to_string()
    }

    fn record_mask29(&mut self, kind: &str, address: &str, site: &str) {
        let host = host_of(site).unwrap_or_default();
        let list = self.x29.emails["aliases"].as_array_mut().expect("aliases");
        if !list.iter().any(|a| a["address"] == address && a["host"] == json!(host)) {
            list.insert(0, json!({"address": address, "host": host, "kind": kind, "at": now_ms()}));
            list.truncate(MAX_ALIASES);
        }
        self.save_emails29();
    }

    fn refresh_inbox29(&mut self) {
        if self.x29.inbox_busy {
            return;
        }
        let boxes: Vec<(String, String)> = self.x29.emails["inboxes"].as_array().into_iter().flatten().filter_map(|b| Some((b["address"].as_str()?.to_string(), b["token"].as_str()?.to_string()))).collect();
        if boxes.is_empty() {
            return;
        }
        self.x29.inbox_busy = true;
        let p = self.proxy.clone();
        std::thread::spawn(move || {
            let mut out = serde_json::Map::new();
            let mut error = Value::Null;
            for (address, token) in boxes {
                match read_inbox(&token) {
                    Ok(list) => {
                        out.insert(address, json!(list));
                    }
                    Err(e) => error = json!(e),
                }
            }
            let _ = p.send_event(Event::Feature20("inbox29".into(), json!({"boxes": out, "error": error})));
        });
    }

    /* ---------- Orbit Wrapped ---------- */

    fn wrapped29(&self) -> Value {
        let n: i64 = if self.x29.period == "month" { 30 } else { 7 };
        let today = local_days() - self.x29.offset * n;
        let days: Vec<String> = (0..n).rev().map(|i| features18::date_from_days(today - i)).collect();
        let previous: Vec<String> = (n..2 * n).rev().map(|i| features18::date_from_days(today - i)).collect();
        let start_ms = ((today - n + 1) as u64) * 86_400_000;
        let end_ms = ((today + 1) as u64) * 86_400_000;
        let blocked = self.protection.borrow().stats_days.clone();
        let highlights = self.x28_highlights_between(start_ms, end_ms);
        let achievements = self.x28_unlocked_between(start_ms, end_ms);
        let mut w = wrapped(WrappedInput { days, previous, time: &self.x20.time, blocked: &blocked, history: &self.store.history, start_ms, end_ms, highlights, achievements });
        w["period"] = json!(self.x29.period);
        w["offset"] = json!(self.x29.offset);
        w["from"] = json!(features18::date_from_days(today - n + 1));
        w["to"] = json!(features18::date_from_days(today));
        w["oldest"] = json!(self.x20.time.keys().next());
        w
    }

    /* ---------- engine hooks ---------- */

    pub fn tick29(&mut self) {
        let hovering = self.route_is("tab-preview");
        if hovering && self.x29.procs_at.is_none_or(|t| t.elapsed() >= Duration::from_millis(1200)) {
            self.refresh_procs29();
        }
    }

    pub fn state29(&self, scope: &str) -> Value {
        let active = self.tabs.iter().find(|t| t.id == self.active);
        let url = active.map(|t| t.url.as_str()).unwrap_or("");
        let mut s = json!({
            "error": self.error29(self.active),
            "verified": verified(url),
            "shown": repo_shown(url),
            "reading": self.x29.reading.get(&self.active),
            "hardware": self.store.preferences.hardware_acceleration,
            "hardwareRunning": self.extra29_gpu_running(),
            "linkPreviews": self.store.preferences.link_previews,
            "readingTime": self.store.preferences.reading_time,
            "maskedEmails": self.store.preferences.masked_emails,
        });
        if matches!(scope, "tab-preview" | "all") {
            s["usage"] = self.usage29(self.context_tab);
        }
        if matches!(scope, "emails" | "all") {
            let mut e = self.x29.emails.clone();
            if let Some(list) = e["inboxes"].as_array_mut() {
                for b in list.iter_mut() {
                    if let Some(o) = b.as_object_mut() {
                        o.remove("token");
                        o.remove("password");
                    }
                }
            }
            e["suggested"] = json!(self.alias_base29());
            e["messages"] = json!(self.x29.inbox);
            e["busy"] = json!(self.x29.inbox_busy || self.x29.mask_busy);
            e["error"] = json!(self.x29.mail_error);
            s["emails"] = e;
        }
        if matches!(scope, "wrapped" | "all") {
            s["wrapped"] = self.wrapped29();
        }
        s
    }

    fn extra29_gpu_running(&self) -> bool {
        self.x29.flags["gpuRunning"].as_bool().unwrap_or(true)
    }

    /// Remember which setting this run started with, to offer a restart.
    pub fn started29(&mut self) {
        self.load29();
        self.x29.flags["gpuRunning"] = json!(self.store.preferences.hardware_acceleration);
    }

    pub fn layout29(&self, route: &str, w: f64, h: f64) -> Option<(f64, f64, f64, f64)> {
        if route != "site-info" {
            return None;
        }
        let url = self.tabs.iter().find(|t| t.id == self.active).map(|t| t.url.as_str()).unwrap_or("");
        if !verified(url) {
            return None;
        }
        let [ax, ay, _, ah] = self.x18.anchor;
        let width = 340.0;
        let x = ax.clamp(4.0, (w - width - 4.0).max(4.0));
        Some((x, ay + ah + 6.0, width, 556.0_f64.min(h - ay - ah - 16.0).max(120.0)))
    }

    pub fn event29(&mut self, kind: &str, value: &Value) -> bool {
        match kind {
            "certfail29" => {
                let id = value["id"].as_u64().unwrap_or(0);
                let status = (value["status"].as_i64().unwrap_or(5) as i32).clamp(1, 5);
                let url = value["url"].as_str().unwrap_or("").to_string();
                self.x29.errors.insert(id, json!({"kind": "cert", "status": status, "code": error_code(status), "host": host_of(&url), "url": url, "certAt": now_ms()}));
                return true;
            }
            "navfail29" => {
                let id = value["id"].as_u64().unwrap_or(0);
                let status = value["status"].as_i64().unwrap_or(0) as i32;
                let url = value["url"].as_str().unwrap_or("").to_string();
                // the certificate was refused just before: keep that reason
                if self.x29.errors.get(&id).is_some_and(|e| e["kind"] == "cert" && e["certAt"].as_u64().is_some_and(|t| now_ms().saturating_sub(t) < 30_000) && (status == 9 || url == "about:blank" || host_of(e["url"].as_str().unwrap_or("")) == host_of(&url))) {
                    return true;
                }
                self.x29.errors.insert(id, json!({"kind": error_kind(status), "status": status, "code": error_code(status), "host": host_of(&url), "url": url}));
                if matches!(status, 0 | 16) && web_url(&url) {
                    let p = self.proxy.clone();
                    std::thread::spawn(move || {
                        if let Some((kind, code)) = probe(&url) {
                            let _ = p.send_event(Event::Feature20("navprobe29".into(), json!({"id": id, "url": url, "kind": kind, "code": code})));
                        }
                    });
                }
                return true;
            }
            "navprobe29" => {
                let id = value["id"].as_u64().unwrap_or(0);
                if let Some(e) = self.x29.errors.get_mut(&id).filter(|e| e["url"] == value["url"] && e["kind"] == "generic") {
                    e["kind"] = value["kind"].clone();
                    e["code"] = value["code"].clone();
                    if id == self.active {
                        self.broadcast();
                    }
                }
                return true;
            }
            "phish29" => {
                let id = value["id"].as_u64().unwrap_or(0);
                let url = value["url"].as_str().unwrap_or("").to_string();
                if let Some(real) = lookalike(&url) {
                    self.stop_lookalike29(id, &url, real);
                }
            }
            "preview29" => {
                let url = value["url"].as_str().unwrap_or("").to_string();
                let card = value["card"].clone();
                if !card["failed"].as_bool().unwrap_or(false) {
                    self.x29.previews.insert(url.clone(), card.clone());
                    self.x29.preview_order.push(url.clone());
                    if self.x29.preview_order.len() > PREVIEW_CACHE {
                        let old = self.x29.preview_order.remove(0);
                        self.x29.previews.remove(&old);
                    }
                }
                for (tab, ask) in self.x29.preview_wait.remove(&url).unwrap_or_default() {
                    self.send_page29(tab, format!("window.__orbit29?.peek({},{});", json!(ask), card));
                }
                return true;
            }
            "procs29" => {
                self.x29.procs_busy = false;
                self.measure29(value);
                if self.route_is("tab-preview") {
                    self.push_panel_state();
                }
                return true;
            }
            "inbox29" => {
                self.x29.inbox_busy = false;
                if let Some(o) = value["boxes"].as_object() {
                    for (k, v) in o {
                        self.x29.inbox.insert(k.clone(), v.as_array().cloned().unwrap_or_default());
                    }
                }
                self.x29.mail_error = value["error"].as_str().map(|_| "Nie udało się sprawdzić skrzynki.".to_string());
                self.push_panel_state();
                return true;
            }
            "mask29" => {
                self.x29.mask_busy = false;
                let tab = value["tab"].as_u64().unwrap_or(0);
                let ask = value["ask"].as_str().unwrap_or("").to_string();
                if let Some(inbox) = value["inbox"].as_object() {
                    let address = inbox.get("address").and_then(Value::as_str).unwrap_or("").to_string();
                    let site = value["site"].as_str().unwrap_or("").to_string();
                    let host = host_of(&site).unwrap_or_default();
                    let list = self.x29.emails["inboxes"].as_array_mut().expect("inboxes");
                    list.insert(0, json!({"address": address, "password": inbox.get("password"), "token": inbox.get("token"), "host": host, "at": now_ms()}));
                    list.truncate(MAX_INBOXES);
                    self.record_mask29("temp", &address, &site);
                    self.x29.mail_error = None;
                    self.send_page29(tab, format!("window.__orbit29?.mask({},{});", json!(ask), json!({"fill": address})));
                } else {
                    self.x29.mail_error = Some("Nie udało się utworzyć adresu jednorazowego.".into());
                    self.send_page29(tab, format!("window.__orbit29?.mask({},{});", json!(ask), json!({"error": true})));
                }
                self.push_panel_state();
                return true;
            }
            _ => return false,
        }
        true
    }

    pub fn page_message29(&mut self, sender: u64, body: &Value) -> bool {
        let kind = body["type"].as_str().unwrap_or("");
        if !kind.starts_with("page29-") {
            return false;
        }
        let Some(url) = self.tabs.iter().find(|t| t.id == sender).map(|t| t.url.clone()) else { return true };
        if !web_url(&url) {
            return true;
        }
        self.load29();
        let v = &body["value"];
        match kind {
            "page29-read" => {
                let words = v["words"].as_u64().unwrap_or(0).min(500_000);
                if words < 300 || !self.store.preferences.reading_time {
                    self.x29.reading.remove(&sender);
                } else {
                    let wpm = if self.store.preferences.ui_language.starts_with("pl") { 200 } else { 230 };
                    let minutes = words.div_ceil(wpm).max(1);
                    let progress = v["progress"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0);
                    self.x29.reading.insert(sender, json!({"words": words, "minutes": minutes, "progress": progress, "left": ((1.0 - progress) * minutes as f64).ceil()}));
                }
                if sender == self.active {
                    self.broadcast();
                }
            }
            "page29-peek" => {
                let ask: String = v["ask"].as_str().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric()).take(24).collect();
                if let Some(link) = v["url"].as_str().filter(|u| u.len() < 4096) {
                    let link = link.to_string();
                    self.preview29(sender, &link, &ask);
                }
            }
            "page29-mask-ask" => {
                let ask: String = v["ask"].as_str().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric()).take(24).collect();
                let base = self.alias_base29();
                let alias = plus_alias(&base, &url);
                let host = host_of(&url).unwrap_or_default();
                let used: Vec<Value> = self.x29.emails["aliases"].as_array().into_iter().flatten().filter(|a| a["host"] == json!(host)).take(3).map(|a| a["address"].clone()).collect();
                let answer = json!({"alias": alias, "base": !base.is_empty(), "plus": base.is_empty() || plus_supported(&base), "used": used, "temp": !self.incognito});
                self.send_page29(sender, format!("window.__orbit29?.mask({},{});", json!(ask), answer));
            }
            "page29-mask-used" => {
                if let Some(address) = v["address"].as_str().filter(|a| valid_email(a)) {
                    let address = address.to_string();
                    self.record_mask29("alias", &address, &url);
                }
            }
            "page29-mask-setup" => {
                self.new_tab("orbit://emails".into());
            }
            "page29-mask-temp" if !self.x29.mask_busy && !self.incognito => {
                let ask: String = v["ask"].as_str().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric()).take(24).collect();
                self.x29.mask_busy = true;
                let p = self.proxy.clone();
                std::thread::spawn(move || {
                    let made = create_inbox().ok();
                    let _ = p.send_event(Event::Feature20("mask29".into(), json!({"tab": sender, "ask": ask, "site": url, "inbox": made})));
                });
            }
            _ => {}
        }
        true
    }

    pub fn loading29(&mut self, id: u64) {
        self.x29.errors.remove(&id);
        self.x29.reading.remove(&id);
    }

    /// Returns the address the tab should show (a refused certificate leaves about:blank).
    pub fn completed29(&mut self, id: u64, success: bool, url: String) -> String {
        if success {
            self.x29.errors.remove(&id);
            self.x29.last_ok.insert(id, logical_url(&url));
            return url;
        }
        if let Some(e) = self.x29.errors.get(&id) {
            if url == "about:blank" || e["kind"] == "cert" {
                if let Some(real) = e["url"].as_str().filter(|u| web_url(u)) {
                    return real.to_string();
                }
            }
        } else {
            let shown = self.tabs.iter().find(|t| t.id == id).map(|t| t.url.clone()).unwrap_or_default();
            let shown = if url == "about:blank" { shown } else { url.clone() };
            self.x29.errors.insert(id, json!({"kind": "generic", "host": host_of(&shown), "url": shown, "code": "ERR_FAILED"}));
        }
        url
    }

    pub fn closed29(&mut self, id: u64) {
        self.x29.last_ok.remove(&id);
        self.x29.errors.remove(&id);
        self.x29.reading.remove(&id);
        self.x29.usage.remove(&id);
        self.x29.procs.remove(&id);
    }

    pub fn tab_preview29(&mut self) {
        self.refresh_procs29();
    }

    pub fn document_script29(&self) -> String {
        let p = &self.store.preferences;
        let config = json!({
            "preview": p.link_previews && !self.extra.streamer,
            "reading": p.reading_time,
            "mask": p.masked_emails && !self.extra.streamer,
            "test": std::env::var_os("ORBIT_TEST_DATA").is_some(),
            "lang": self.store.preferences.ui_language.chars().take(2).collect::<String>(),
            "accent": p.accent,
        });
        format!("({})({});", include_str!("../ui/page29.js"), config)
    }

    fn restart29(&mut self) {
        let Ok(exe) = std::env::current_exe() else { return };
        let mut cmd = std::process::Command::new(exe);
        cmd.args(std::env::args_os().skip(1)).env("ORBIT_RESTART29", std::process::id().to_string());
        if cmd.spawn().is_ok() {
            let mut owner = windows::Win32::Foundation::HWND::default();
            unsafe {
                let _ = self.chrome.controller().ParentWindow(&mut owner);
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(owner), windows::Win32::UI::WindowsAndMessaging::WM_CLOSE, windows::Win32::Foundation::WPARAM(0), windows::Win32::Foundation::LPARAM(0));
            }
        }
    }

    pub fn action29(&mut self, action: &str, value: &Value) -> bool {
        self.load29();
        match action {
            "error29-continue" => {
                let id = self.active;
                let Some(err) = self.x29.errors.get(&id).cloned() else { return true };
                let url = err["url"].as_str().unwrap_or("").to_string();
                if let Some(host) = host_of(&url).filter(|_| web_url(&url)) {
                    allow_host(&host);
                    self.x29.errors.remove(&id);
                    self.navigate(&url);
                }
                return true;
            }
            "error29-back" => {
                let id = self.active;
                let back = self.x29.errors.get(&id).and_then(|e| e["back"].as_str().map(str::to_string));
                self.x29.errors.remove(&id);
                match back.filter(|b| !b.is_empty()) {
                    Some(previous) => {
                        // the page before is still loaded in the tab
                        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                            tab.url = previous;
                            tab.error = None;
                        }
                        self.layout();
                        self.reshow29(id);
                    }
                    None => {
                        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                            tab.error = None;
                        }
                        self.navigate("orbit://newtab");
                    }
                }
                self.broadcast();
                return true;
            }
            "error29-real" => {
                if let Some(real) = self.x29.errors.get(&self.active).and_then(|e| e["real"].as_str().map(str::to_string)) {
                    self.x29.errors.remove(&self.active);
                    self.navigate(&format!("https://{real}/"));
                }
                return true;
            }
            "restart29" => {
                self.restart29();
                return true;
            }
            "wrapped29" => {
                if let Some(p) = value["period"].as_str().filter(|p| ["week", "month"].contains(p)) {
                    if p != self.x29.period {
                        self.x29.offset = 0;
                    }
                    self.x29.period = p.into();
                }
                if let Some(o) = value["offset"].as_i64() {
                    self.x29.offset = o.clamp(0, 52);
                }
            }
            "emails29-base" => {
                let base = value.as_str().unwrap_or("").trim().to_ascii_lowercase();
                if base.is_empty() || valid_email(&base) {
                    self.x29.emails["base"] = json!(base);
                    self.save_emails29();
                }
            }
            "emails29-forget" => {
                let address = value.as_str().unwrap_or("");
                for key in ["aliases", "inboxes"] {
                    if let Some(list) = self.x29.emails[key].as_array_mut() {
                        list.retain(|a| a["address"] != address);
                    }
                }
                self.x29.inbox.remove(address);
                self.save_emails29();
            }
            "emails29-refresh" => self.refresh_inbox29(),
            _ => return false,
        }
        self.push_panel_state();
        true
    }

    fn reshow29(&mut self, id: u64) {
        if id == self.active {
            if let Some(view) = self.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()) {
                let _ = view.set_visible(true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookalikes_are_spotted() {
        for (url, real) in [
            ("https://paypa1.com/login", "paypal.com"),
            ("https://allegro-pl.shop/oferta", "allegro.pl"),
            ("https://g00gle.com/", "google.com"),
            ("https://www.facebok.com/", "facebook.com"),
            ("https://rnbank.pl/", "mbank.pl"),
            ("https://paypal.com.secure-login.xyz/", "paypal.com"),
            ("https://allegro.pl-oferta.shop/", "allegro.pl"),
            ("https://steamcommunlty.com/", "steamcommunity.com"),
            ("https://nitro-discord.ru/", "discord.com"),
            ("https://allegro.shop/", "allegro.pl"),
            ("https://pay-pal.com/", "paypal.com"),
        ] {
            assert_eq!(lookalike(url), Some(real), "{url}");
        }
        for url in [
            "https://www.google.pl/", "https://mail.google.com/", "https://allegro.pl/", "https://www.allegro.pl/kategoria", "https://finance.yahoo.com/",
            "https://www.allegra.com/", "https://example.com/", "https://www.youtube-nocookie.com/embed/x", "https://tofikdeveloper.github.io/",
            "https://discord.gg/abc", "https://discordapp.com/", "http://127.0.0.1:8080/", "https://localhost/", "https://www.netflix.com/", "https://apple-pie-recipes.com/",
            "https://pekao.com.pl/", "https://www.amazon.de/", "https://inpost.pl/", "https://allegrolokalnie.pl/",
        ] {
            assert_eq!(lookalike(url), None, "{url}");
        }
    }

    #[test]
    fn typos_and_domains() {
        assert!(one_typo("paypall", "paypal"));
        assert!(one_typo("gogle", "google"));
        assert!(one_typo("googel", "google"));
        assert!(!one_typo("google", "google"));
        assert!(!one_typo("gooogles", "google"));
        assert_eq!(registrable("www.pekao.com.pl"), Some(("pekao".into(), "pekao.com.pl".into())));
        assert_eq!(registrable("a.b.example.co.uk"), Some(("example".into(), "example.co.uk".into())));
        assert_eq!(registrable("allegro.pl"), Some(("allegro".into(), "allegro.pl".into())));
    }

    #[test]
    fn repo_orbit_is_the_official_repository() {
        assert_eq!(repo_alias("repo.orbit").as_deref(), Some("https://github.com/tofikdeveloper/OrbitBrowser"));
        assert_eq!(repo_alias("Repo.Orbit/releases").as_deref(), Some("https://github.com/tofikdeveloper/OrbitBrowser/releases"));
        assert_eq!(repo_alias("https://repo.orbit/issues?q=1").as_deref(), Some("https://github.com/tofikdeveloper/OrbitBrowser/issues?q=1"));
        assert!(repo_alias("repo.orbits").is_none());
        assert!(repo_alias("myrepo.orbit").is_none());
        assert!(verified("https://github.com/tofikdeveloper/OrbitBrowser"));
        assert!(verified("https://github.com/tofikdeveloper/OrbitBrowser/releases/tag/v0.27.0"));
        assert!(!verified("http://github.com/tofikdeveloper/OrbitBrowser"));
        assert!(!verified("https://github.com/tofikdeveloper/OrbitBrowserFake"));
        assert!(!verified("https://github.com.evil.com/tofikdeveloper/OrbitBrowser"));
        assert!(!verified("https://github.com/someone/OrbitBrowser"));
        assert_eq!(repo_shown("https://github.com/tofikdeveloper/OrbitBrowser").as_deref(), Some("repo.orbit"));
        assert_eq!(repo_shown("https://github.com/tofikdeveloper/OrbitBrowser/releases").as_deref(), Some("repo.orbit/releases"));
        assert!(repo_shown("https://github.com/").is_none());
    }

    #[test]
    fn aliases_and_previews() {
        assert_eq!(plus_alias("Jan.Kowalski@gmail.com", "https://www.allegro.pl/rejestracja").as_deref(), Some("jan.kowalski+allegro@gmail.com"));
        assert_eq!(plus_alias("jan+old@outlook.com", "https://shop.example.co.uk/").as_deref(), Some("jan+example@outlook.com"));
        assert!(plus_alias("jan@wp.pl", "https://allegro.pl/").is_none());
        assert!(plus_alias("not-an-email", "https://allegro.pl/").is_none());
        assert!(previewable("https://example.com/a"));
        assert!(!previewable("http://192.168.1.1/"));
        assert!(!previewable("http://localhost:3000/"));
        assert!(!previewable("http://router/"));
        assert!(!previewable("https://user:pw@example.com/"));
        let card = parse_preview(r#"<html><head><title>Fallback</title><meta property="og:title" content="  Wielki   tytuł "><meta name="description" content="Opis strony"><meta property="og:image" content="/img/a.png"><meta property="og:site_name" content="Przykład"></head></html>"#, "https://example.com/news/1");
        assert_eq!(card["title"], "Wielki tytuł");
        assert_eq!(card["description"], "Opis strony");
        assert_eq!(card["image"], "https://example.com/img/a.png");
        assert_eq!(card["site"], "Przykład");
        assert_eq!(parse_preview("<title>Only</title>", "https://e.com/")["title"], "Only");
        assert_eq!(error_kind(13), "dns");
        assert_eq!(error_kind(2), "cert");
        assert_eq!(error_kind(11), "offline");
    }

    #[test]
    fn wrapped_counts_the_period() {
        let mut time = std::collections::BTreeMap::new();
        time.insert("2026-11-20".to_string(), std::collections::BTreeMap::from([("youtube.com".to_string(), 3600), ("github.com".to_string(), 600)]));
        time.insert("2026-11-21".to_string(), std::collections::BTreeMap::from([("youtube.com".to_string(), 1800)]));
        time.insert("2026-11-10".to_string(), std::collections::BTreeMap::from([("youtube.com".to_string(), 100)]));
        let blocked = std::collections::BTreeMap::from([("2026-11-20".to_string(), [10, 30]), ("2026-11-01".to_string(), [999, 999])]);
        let history = vec![
            json!({"url":"https://github.com/a","visitedAt": 1_763_640_000_000u64}),
            json!({"url":"https://new.example/","visitedAt": 1_763_640_100_000u64}),
            json!({"url":"https://github.com/old","visitedAt": 1_700_000_000_000u64}),
        ];
        let w = wrapped(WrappedInput {
            days: vec!["2026-11-20".into(), "2026-11-21".into()],
            previous: vec!["2026-11-10".into()],
            time: &time,
            blocked: &blocked,
            history: &history,
            start_ms: 1_763_596_800_000,
            end_ms: 1_763_769_600_000,
            highlights: 2,
            achievements: vec![],
        });
        assert_eq!(w["seconds"], 6000);
        assert_eq!(w["previousSeconds"], 100);
        assert_eq!(w["top"][0]["host"], "youtube.com");
        assert_eq!(w["top"][0]["seconds"], 5400);
        assert_eq!(w["ads"], 10);
        assert_eq!(w["trackers"], 30);
        assert_eq!(w["savedSeconds"], 18);
        assert_eq!(w["pages"], 2);
        assert_eq!(w["newSites"], 1);
        assert_eq!(w["busiest"]["day"], "2026-11-20");
    }
}
