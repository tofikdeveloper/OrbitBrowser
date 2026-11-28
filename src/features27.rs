//! Orbit 0.26: widgets on the new tab page. The clock, the weather, today's time
//! on websites and blocked ads and trackers sit in the corners of the page; the
//! layout is chosen under Customize and by dragging a widget to another corner.
//! The weather comes from Open-Meteo for a city the user picked, and only while
//! the weather widget is on. Nothing else leaves the computer.
use super::*;

pub const KINDS: [&str; 4] = ["clock", "weather", "time", "blocked"];
pub const CORNERS: [&str; 4] = ["tl", "tr", "bl", "br"];
/// The weather is refreshed this often while the new tab page is used.
const WEATHER_EVERY: Duration = Duration::from_secs(30 * 60);

#[derive(Default)]
pub struct Extra27 {
    loaded: bool,
    widgets: Value,
    weather: Value,
    search: Value,
    fetching: bool,
    fetched_at: Option<Instant>,
}

fn default_corner(kind: &str) -> &'static str {
    match kind {
        "clock" => "tl",
        "weather" => "tr",
        "time" => "bl",
        _ => "br",
    }
}

/// A clean widget layout: every kind once, in the saved order, with a known
/// corner; the city only with sane coordinates.
pub fn clean_widgets(v: &Value) -> Value {
    let mut items: Vec<Value> = Vec::new();
    for item in v["items"].as_array().into_iter().flatten().take(16) {
        let Some(id) = item["id"].as_str().filter(|id| KINDS.contains(id)) else { continue };
        if items.iter().any(|i| i["id"] == id) {
            continue;
        }
        let corner = item["corner"].as_str().filter(|c| CORNERS.contains(c)).unwrap_or(default_corner(id));
        items.push(json!({"id": id, "on": item["on"].as_bool().unwrap_or(false), "corner": corner}));
    }
    for id in KINDS {
        if !items.iter().any(|i| i["id"] == id) {
            // the clock and the protection counter are on until the user says otherwise
            items.push(json!({"id": id, "on": matches!(id, "clock" | "blocked"), "corner": default_corner(id)}));
        }
    }
    json!({"items": items, "city": clean_city(&v["city"]), "fahrenheit": v["fahrenheit"].as_bool().unwrap_or(false)})
}

pub fn clean_city(v: &Value) -> Value {
    let (Some(lat), Some(lon)) = (v["lat"].as_f64(), v["lon"].as_f64()) else { return Value::Null };
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return Value::Null;
    }
    let text = |k: &str| -> String { v[k].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(80).collect() };
    let name = text("name");
    if name.trim().is_empty() {
        return Value::Null;
    }
    json!({"name": name.trim(), "country": text("country").trim(), "lat": (lat * 1e4).round() / 1e4, "lon": (lon * 1e4).round() / 1e4})
}

fn weather_base() -> (String, String) {
    if std::env::var_os("ORBIT_TEST_DATA").is_some() {
        if let Ok(url) = std::env::var("ORBIT_TEST_WEATHER") {
            if url::Url::parse(&url).is_ok_and(|u| u.scheme() == "http" && u.host_str() == Some("127.0.0.1")) {
                let url = url.trim_end_matches('/').to_string();
                return (format!("{url}/geo"), format!("{url}/forecast"));
            }
        }
    }
    ("https://geocoding-api.open-meteo.com/v1/search".into(), "https://api.open-meteo.com/v1/forecast".into())
}

fn get_json(url: &str) -> Option<Value> {
    let mut response = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .tls_config(ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .build()
        .new_agent()
        .get(url)
        .header("User-Agent", concat!("Orbit/", env!("CARGO_PKG_VERSION")))
        .call()
        .ok()?;
    let bytes = response.body_mut().with_config().limit(256 * 1024).read_to_vec().ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Up to six places from an Open-Meteo geocoding answer.
pub fn parse_places(v: &Value) -> Vec<Value> {
    v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let place = clean_city(&json!({"name": r["name"], "country": r["country"], "lat": r["latitude"], "lon": r["longitude"]}));
            if place.is_null() {
                return None;
            }
            let mut place = place;
            place["region"] = json!(r["admin1"].as_str().unwrap_or("").chars().take(80).collect::<String>());
            Some(place)
        })
        .take(6)
        .collect()
}

/// The current weather from an Open-Meteo forecast answer.
pub fn parse_weather(v: &Value) -> Option<Value> {
    let c = &v["current"];
    let temp = c["temperature_2m"].as_f64().filter(|t| t.is_finite() && t.abs() < 100.0)?;
    let code = c["weather_code"].as_u64().filter(|c| *c < 100)?;
    let day = &v["daily"];
    let first = |k: &str| day[k].as_array().and_then(|a| a.first()).and_then(Value::as_f64).filter(|t| t.is_finite() && t.abs() < 100.0);
    Some(json!({
        "temp": (temp * 10.0).round() / 10.0,
        "code": code,
        "day": c["is_day"].as_u64().unwrap_or(1) == 1,
        "high": first("temperature_2m_max"),
        "low": first("temperature_2m_min"),
        "wind": c["wind_speed_10m"].as_f64().filter(|w| w.is_finite() && *w >= 0.0 && *w < 500.0),
    }))
}

impl Engine {
    fn load27(&mut self) {
        if self.x27.loaded {
            return;
        }
        self.x27.loaded = true;
        let saved: Value = std::fs::read(self.store.dir.join("widgets.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        self.x27.widgets = clean_widgets(&saved);
        // the last weather is shown until a fresh one arrives
        self.x27.weather = saved["weather"].clone();
    }

    fn save27(&self) {
        let mut v = self.x27.widgets.clone();
        v["weather"] = self.x27.weather.clone();
        self.save("widgets", &v);
    }

    fn weather_on27(&self) -> bool {
        self.x27.widgets["items"].as_array().is_some_and(|a| a.iter().any(|i| i["id"] == "weather" && i["on"] == true)) && !self.x27.widgets["city"].is_null()
    }

    fn fetch_weather27(&mut self) {
        if self.x27.fetching || !self.weather_on27() || self.incognito {
            return;
        }
        let city = self.x27.widgets["city"].clone();
        let (Some(lat), Some(lon)) = (city["lat"].as_f64(), city["lon"].as_f64()) else { return };
        self.x27.fetching = true;
        self.x27.fetched_at = Some(Instant::now());
        let url = format!("{}?latitude={lat}&longitude={lon}&current=temperature_2m,weather_code,is_day,wind_speed_10m&daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=1", weather_base().1);
        let proxy = self.proxy.clone();
        let _ = std::thread::Builder::new().name("orbit-weather".into()).spawn(move || {
            let weather = get_json(&url).as_ref().and_then(parse_weather);
            let _ = proxy.send_event(Event::Feature20("weather27".into(), json!({"weather": weather, "lat": lat, "lon": lon})));
        });
    }

    pub fn tick27(&mut self) {
        self.load27();
        let on_newtab = self.active_tab().is_some_and(|t| t.url == "orbit://newtab");
        if on_newtab && self.x27.fetched_at.is_none_or(|t| t.elapsed() >= WEATHER_EVERY) {
            self.fetch_weather27();
        }
    }

    pub fn state27(&self) -> Value {
        let mut time = Value::Null;
        if !self.extra.streamer && !self.incognito {
            if let Some(map) = self.x20.time.get(&crate::features20::today()) {
                let mut top: Vec<(&String, &u64)> = map.iter().collect();
                top.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
                time = json!({
                    "total": map.values().sum::<u64>(),
                    "top": top.iter().take(3).map(|(h, s)| json!({"host": h, "seconds": s})).collect::<Vec<_>>(),
                });
            } else {
                time = json!({"total": 0, "top": []});
            }
        }
        let p = self.protection.borrow();
        let today = p.stats_days.get(&crate::features18::date_from_days(crate::features18::days_now())).copied().unwrap_or([0, 0]);
        let all: u64 = p.stats_days.values().map(|v| v[0] + v[1]).sum();
        let mut widgets = self.x27.widgets.clone();
        if widgets.is_null() {
            widgets = clean_widgets(&Value::Null);
        }
        json!({
            "widgets": widgets,
            "weather": self.x27.weather,
            "fetching": self.x27.fetching,
            "search": self.x27.search,
            "time": time,
            "blocked": {"ads": today[0], "trackers": today[1], "all": all},
        })
    }

    pub fn event27(&mut self, kind: &str, value: &Value) -> bool {
        match kind {
            "weather27" => {
                self.x27.fetching = false;
                let city = &self.x27.widgets["city"];
                // an answer for a city the user has since replaced is dropped
                if city["lat"].as_f64() == value["lat"].as_f64() && city["lon"].as_f64() == value["lon"].as_f64() && !value["weather"].is_null() {
                    let mut w = value["weather"].clone();
                    w["at"] = json!(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0));
                    w["lat"] = city["lat"].clone();
                    w["lon"] = city["lon"].clone();
                    self.x27.weather = w;
                    self.save27();
                } else if value["weather"].is_null() && city["lat"].as_f64() == value["lat"].as_f64() {
                    if !self.x27.weather.is_object() {
                        self.x27.weather = json!({"error": true});
                    } else {
                        self.x27.weather["stale"] = json!(true);
                    }
                }
            }
            "weather27-search" => {
                if value["query"] == self.x27.search["query"] {
                    self.x27.search = json!({"query": value["query"], "results": value["results"], "busy": false, "failed": value["failed"]});
                }
            }
            _ => return false,
        }
        self.broadcast();
        self.push_panel_state();
        true
    }

    pub fn action27(&mut self, action: &str, value: &Value) -> bool {
        match action {
            "widgets27" => {
                self.load27();
                let mut next = value.clone();
                if next.get("city").is_none() {
                    next["city"] = self.x27.widgets["city"].clone();
                }
                if next.get("fahrenheit").is_none() {
                    next["fahrenheit"] = self.x27.widgets["fahrenheit"].clone();
                }
                if next.get("items").is_none() {
                    next["items"] = self.x27.widgets["items"].clone();
                }
                let city_changed = clean_city(&next["city"]) != self.x27.widgets["city"];
                self.x27.widgets = clean_widgets(&next);
                if city_changed {
                    self.x27.weather = Value::Null;
                    self.x27.fetching = false;
                    self.x27.search = Value::Null;
                }
                self.save27();
                if self.x27.weather.is_null() || city_changed {
                    self.fetch_weather27();
                }
            }
            "weather27-search" => {
                self.load27();
                let query: String = value.as_str().unwrap_or("").trim().chars().take(80).collect();
                if query.chars().count() < 2 || self.incognito {
                    self.x27.search = Value::Null;
                } else {
                    self.x27.search = json!({"query": query, "results": [], "busy": true});
                    let lang = if self.store.preferences.ui_language.is_empty() { "en".to_string() } else { self.store.preferences.ui_language.chars().take(2).collect() };
                    let mut url = url::Url::parse(&weather_base().0).expect("weather url");
                    url.query_pairs_mut().append_pair("name", &query).append_pair("count", "6").append_pair("language", &lang).append_pair("format", "json");
                    let proxy = self.proxy.clone();
                    let _ = std::thread::Builder::new().name("orbit-places".into()).spawn(move || {
                        let answer = get_json(url.as_str());
                        let results = answer.as_ref().map(parse_places).unwrap_or_default();
                        let _ = proxy.send_event(Event::Feature20("weather27-search".into(), json!({"query": query, "results": results, "failed": answer.is_none()})));
                    });
                }
            }
            "weather27-refresh" => {
                self.load27();
                self.x27.fetched_at = None;
                self.fetch_weather27();
            }
            _ => return false,
        }
        self.broadcast();
        self.push_panel_state();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widgets_are_cleaned() {
        let w = clean_widgets(&json!({"items":[{"id":"time","on":true,"corner":"br"},{"id":"time","on":false},{"id":"evil","on":true},{"id":"clock","on":false,"corner":"middle"}],"city":{"name":"Kraków","lat":50.06,"lon":19.94}}));
        let items = w["items"].as_array().unwrap();
        assert_eq!(items.len(), 4);
        assert_eq!(items[0], json!({"id":"time","on":true,"corner":"br"}));
        assert_eq!(items[1], json!({"id":"clock","on":false,"corner":"tl"}));
        assert_eq!(items[2]["id"], "weather");
        assert_eq!(items[3], json!({"id":"blocked","on":true,"corner":"br"}));
        assert_eq!(w["city"]["name"], "Kraków");
        let fresh = clean_widgets(&Value::Null);
        assert_eq!(fresh["items"].as_array().unwrap().iter().filter(|i| i["on"] == true).count(), 2);
        assert!(fresh["city"].is_null());
    }

    #[test]
    fn cities_need_real_coordinates() {
        assert!(clean_city(&json!({"name":"X","lat":91.0,"lon":0.0})).is_null());
        assert!(clean_city(&json!({"name":"  ","lat":1.0,"lon":1.0})).is_null());
        assert!(clean_city(&json!({"name":"X","lat":"1","lon":1.0})).is_null());
        let c = clean_city(&json!({"name":"Gdańsk\u{0007}","country":"Polska","lat":54.352025,"lon":18.646638}));
        assert_eq!(c, json!({"name":"Gdańsk","country":"Polska","lat":54.352,"lon":18.6466}));
    }

    #[test]
    fn open_meteo_answers_are_parsed() {
        let places = parse_places(&json!({"results":[{"name":"Warszawa","country":"Polska","admin1":"Mazowieckie","latitude":52.23,"longitude":21.01},{"name":"Bad","latitude":200.0,"longitude":0.0}]}));
        assert_eq!(places.len(), 1);
        assert_eq!(places[0]["region"], "Mazowieckie");
        let w = parse_weather(&json!({"current":{"temperature_2m":4.27,"weather_code":61,"is_day":0,"wind_speed_10m":12.5},"daily":{"temperature_2m_max":[6.1],"temperature_2m_min":[1.0]}})).unwrap();
        assert_eq!(w, json!({"temp":4.3,"code":61,"day":false,"high":6.1,"low":1.0,"wind":12.5}));
        assert!(parse_weather(&json!({"current":{"temperature_2m":"hot","weather_code":1}})).is_none());
        assert!(parse_weather(&json!({"current":{"temperature_2m":5.0,"weather_code":400}})).is_none());
    }
}
