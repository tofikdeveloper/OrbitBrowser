use super::*;
use windows::{
    Win32::{
        Media::Audio::*,
        System::Registry::*,
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::{HSTRING, PCWSTR},
};

pub fn locale(code: &str) -> &'static str {
    match code {
        "pl" => "pl-PL",
        "es" => "es-ES",
        "ru" => "ru-RU",
        "de" => "de-DE",
        _ => "en-US",
    }
}
pub fn paint(p: &Preferences) -> String {
    format!(
        "(()=>{{const f=()=>{{if(!document.documentElement)return false;Object.assign(document.documentElement.dataset,{{uiLanguage:{},uiDensity:{},brandIcon:{}}});return true;}};if(!f()){{const o=new MutationObserver(()=>{{if(f())o.disconnect();}});o.observe(document,{{childList:true,subtree:true}});}}}})();",
        json!(p.ui_language),
        json!(p.ui_density),
        json!(p.brand_icon)
    )
}
pub const REPOSITORY: &str = "https://github.com/tofikdeveloper/OrbitBrowser";
#[derive(Default)]
pub struct Experience {
    pub booted: bool,
    pub setup_error: Option<String>,
    pub update: Value,
    pub sound_count: u64,
    pub last_sound: Option<String>,
    pub system_action: Option<String>,
    pub pending_url: Option<String>,
    pub inbox_at: Option<Instant>,
}
pub fn version(s: &str) -> Option<[u32; 3]> {
    let s = s.strip_prefix('v').unwrap_or(s);
    if s.contains(['-', '+']) {
        return None;
    }
    let n = s
        .split('.')
        .map(str::parse::<u32>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    (n.len() == 3).then(|| [n[0], n[1], n[2]])
}
fn release_endpoint() -> String {
    if std::env::var_os("ORBIT_TEST_DATA").is_some() {
        if let Ok(url) = std::env::var("ORBIT_TEST_UPDATE_URL") {
            if url::Url::parse(&url).is_ok_and(|u| {
                u.scheme() == "http"
                    && u.host_str() == Some("127.0.0.1")
                    && u.username().is_empty()
                    && u.password().is_none()
            }) {
                return url;
            }
        }
    }
    "https://api.github.com/repos/tofikdeveloper/OrbitBrowser/releases/latest".into()
}
fn check_release() -> Value {
    let result = (|| -> Result<Value, String> {
        let mut response = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(15)))
            .tls_config(
                ureq::tls::TlsConfig::builder()
                    .provider(ureq::tls::TlsProvider::NativeTls)
                    .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                    .build(),
            )
            .build()
            .new_agent()
            .get(release_endpoint())
            .header("User-Agent", concat!("Orbit/", env!("CARGO_PKG_VERSION")))
            .header("Accept", "application/vnd.github+json")
            .call()
            .map_err(|e| match e {
                ureq::Error::StatusCode(404) => "unpublished".to_string(),
                ureq::Error::StatusCode(403 | 429) => "limited".to_string(),
                _ => "offline".to_string(),
            })?;
        let bytes = response
            .body_mut()
            .with_config()
            .limit(512 * 1024)
            .read_to_vec()
            .map_err(|_| "offline")?;
        let v: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid")?;
        let tag = v["tag_name"].as_str().ok_or("invalid")?;
        let remote = version(tag).ok_or("invalid")?;
        let url = v["html_url"]
            .as_str()
            .filter(|s| {
                s.starts_with("https://github.com/tofikdeveloper/OrbitBrowser/releases/tag/")
            })
            .ok_or("invalid")?;
        let mut out = json!({"status":if remote>version(env!("CARGO_PKG_VERSION")).unwrap(){"available"}else{"current"},"version":tag,"url":url,"checkedAt":now()});
        if let Some((url, size, digest)) = crate::features25::setup_asset(&v) {
            out["asset"] = json!({"url":url,"size":size,"digest":digest});
        }
        Ok(out)
    })();
    result.unwrap_or_else(|reason| json!({"status":reason,"checkedAt":now()}))
}
fn registry_value(path: &str, name: &str, value: &str) -> Result<(), String> {
    unsafe {
        let mut key = HKEY::default();
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(path),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
        .ok()
        .map_err(|_| "Windows could not register Orbit.")?;
        let data: Vec<u8> = value
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        let result = RegSetValueExW(key, &HSTRING::from(name), None, REG_SZ, Some(&data));
        let _ = RegCloseKey(key);
        result
            .ok()
            .map_err(|_| "Windows could not register Orbit.".into())
    }
}
fn register_browser() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|_| "Could not locate Orbit.")?;
    let command = format!("\"{}\" \"%1\"", exe.display());
    registry_value(r"Software\Classes\OrbitBrowser.URL", "", "Orbit Browser URL")?;
    registry_value(r"Software\Classes\OrbitBrowser.URL", "URL Protocol", "")?;
    registry_value(
        r"Software\Classes\OrbitBrowser.URL\DefaultIcon",
        "",
        &format!("\"{}\",0", exe.display()),
    )?;
    registry_value(
        r"Software\Classes\OrbitBrowser.URL\shell\open\command",
        "",
        &command,
    )?;
    registry_value(
        r"Software\OrbitBrowser\Capabilities",
        "ApplicationName",
        "Orbit Browser",
    )?;
    registry_value(
        r"Software\OrbitBrowser\Capabilities",
        "ApplicationDescription",
        "Szybka, prywatna przeglądarka Orbit",
    )?;
    for protocol in ["http", "https"] {
        registry_value(
            r"Software\OrbitBrowser\Capabilities\URLAssociations",
            protocol,
            "OrbitBrowser.URL",
        )?;
    }
    registry_value(
        r"Software\RegisteredApplications",
        "Orbit",
        r"Software\OrbitBrowser\Capabilities",
    )
}
pub fn queue_arguments(dir: &std::path::Path) {
    let inbox = dir.join("url-inbox");
    for url in std::env::args()
        .skip(1)
        .filter_map(|s| if web_url(&s) && !native_internal(&s) { Some(s) } else { file_url(&s) })
        .filter(|s| s.len() < 8192)
    {
        if std::fs::create_dir_all(&inbox).is_ok() {
            let _ = std::fs::write(
                inbox.join(format!("{}.json", uuid::Uuid::new_v4())),
                json!({"url":url}).to_string(),
            );
        }
    }
}
impl Engine {
    pub fn metrics16(&self) -> Value {
        let p = &self.store.preferences;
        let density = if p.ui_density == "auto" {
            "standard"
        } else {
            &p.ui_density
        };
        let (tabs, toolbar, bookmarks, rail) = match density {
            "compact" => (36., 40., 28., 48.),
            "touch" => (50., 56., 36., 66.),
            _ => (44., 48., 32., 56.),
        };
        json!({"density":density,"tabs":tabs,"toolbar":toolbar,"bookmarks":bookmarks,"rail":rail,"chrome":tabs+toolbar+if p.show_bookmarks{bookmarks}else{0.}})
    }
    pub fn experience_state16(&self) -> Value {
        json!({"setupRequired":!self.incognito&&!self.store.preferences.setup_complete,"setupError":self.experience.setup_error,"metrics":self.metrics16(),"updates":if self.experience.update.is_null(){json!({"status":"idle"})}else{self.experience.update.clone()},"repository":REPOSITORY,
            "soundCount":self.experience.sound_count,"lastSound":self.experience.last_sound,"systemAction":self.experience.system_action})
    }
    pub fn website_theme16(&self) -> wry::Theme {
        if self.incognito {
            return wry::Theme::Dark;
        }
        match self.store.preferences.website_theme.as_str() {
            "light" => wry::Theme::Light,
            "dark" => wry::Theme::Dark,
            _ => wry::Theme::Auto,
        }
    }
    pub fn play_sound16(&mut self, kind: &str) {
        if !self.experience.booted || !self.store.preferences.sounds_enabled {
            return;
        }
        let bytes: &[u8] = if kind == "close" {
            include_bytes!("../ui/sounds/close.wav")
        } else {
            include_bytes!("../ui/sounds/open.wav")
        };
        let played = unsafe {
            PlaySoundW(
                PCWSTR(bytes.as_ptr().cast()),
                None,
                SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
            )
        };
        if played.as_bool() {
            self.experience.sound_count += 1;
            self.experience.last_sound = Some(kind.into());
        }
    }
    pub fn action16(&mut self, action: &str, value: &Value) -> bool {
        if !matches!(
            action,
            "setup-finish"
                | "setup-skip"
                | "setup-open"
                | "tip-dismiss"
                | "sound-preview"
                | "default-browser"
                | "updates-check"
                | "updates-open-release"
                | "updates-repository"
        ) {
            return false;
        }
        if self.incognito {
            return true;
        }
        match action {
            "setup-open" => self.open_app("orbit://welcome", false),
            "setup-finish" => {
                let name = value["name"].as_str().unwrap_or("").trim();
                if name.is_empty()||name.chars().count()>60||name.chars().any(char::is_control){self.experience.setup_error=Some("Enter a profile name with 1–60 characters.".into());}
                else if !["en","pl","es","ru","de"].contains(&value["uiLanguage"].as_str().unwrap_or(""))||!["light","dark","system","oled"].contains(&value["theme"].as_str().unwrap_or(""))||!["google","duckduckgo","bing"].contains(&value["searchEngine"].as_str().unwrap_or("")){self.experience.setup_error=Some("Choose a language, theme and search engine.".into());}
                else if let Err(e)=self.profiles.edit(&json!({"name":name,"avatar":self.profiles.current().map(|p|p.avatar.as_str()).unwrap_or("orbit")})){self.experience.setup_error=Some(e);}
                else {
                    let mut patch=value.clone();if patch["theme"]=="oled"{patch["theme"]=json!("dark");patch["browserTheme"]=json!("oled");patch["browserColor"]=json!("neutral");}else{patch["browserTheme"]=json!("custom");}
                    self.store.preferences.patch(&patch);self.store.preferences.setup_complete=true;self.experience.setup_error=None;
                    self.save("preferences",&self.store.preferences);self.close_app();self.update_profile_title();self.apply_preferences();
                    if let Some(url)=self.experience.pending_url.take(){self.navigate(&url);}
                }
            }
            "setup-skip" => {
                self.store.preferences.setup_complete = true;
                self.save("preferences", &self.store.preferences);
                self.close_app();
                if let Some(url) = self.experience.pending_url.take() {
                    self.navigate(&url);
                }
            }
            "tip-dismiss" => {
                if let Some(id) = value
                    .as_str()
                    .filter(|id| ["default-browser", "pin-taskbar"].contains(id))
                {
                    if !self
                        .store
                        .preferences
                        .dismissed_tips
                        .iter()
                        .any(|v| v == id)
                    {
                        self.store.preferences.dismissed_tips.push(id.into());
                        self.save("preferences", &self.store.preferences);
                    }
                }
            }
            "sound-preview" => self.play_sound16("open"),
            "updates-check" => {
                if self.experience.update["status"] != "checking" {
                    self.experience.update = json!({"status":"checking"});
                    let proxy = self.proxy.clone();
                    std::thread::spawn(move || {
                        let update = if std::env::var_os("ORBIT_TEST_DATA").is_some() {
                            std::env::var("ORBIT_TEST_UPDATE_STATUS").ok().filter(|s|["unpublished","offline","current","available","limited"].contains(&s.as_str())).map(|status|json!({"status":status,"version":"v99.0.0","url":format!("{REPOSITORY}/releases/tag/v99.0.0"),"checkedAt":now()})).unwrap_or_else(check_release)
                        } else {
                            check_release()
                        };
                        let _ = proxy.send_event(Event::Update16(update));
                    });
                }
            }
            "updates-open-release" => {
                if let Some(url) = self.experience.update["url"]
                    .as_str()
                    .filter(|s| s.starts_with(&format!("{REPOSITORY}/releases/tag/")))
                    .map(str::to_owned)
                {
                    self.new_tab(url);
                }
            }
            "updates-repository" => self.new_tab(format!("{REPOSITORY}/releases")),
            "default-browser" => {
                self.experience.system_action = Some("default-browser".into());
                if std::env::var_os("ORBIT_TEST_DATA").is_none() {
                    match register_browser() {
                        Ok(()) => unsafe {
                            ShellExecuteW(
                                None,
                                windows::core::w!("open"),
                                windows::core::w!(
                                    "ms-settings:defaultapps?registeredAppUser=Orbit"
                                ),
                                None,
                                None,
                                SW_SHOWNORMAL,
                            );
                        },
                        Err(e) => self.notice(&e),
                    }
                }
            }
            _ => {}
        }
        self.layout();
        self.broadcast();
        true
    }
    pub fn inbox_tick16(&mut self) {
        if self.incognito
            || self
                .experience
                .inbox_at
                .is_some_and(|t| t.elapsed() < Duration::from_millis(600))
        {
            return;
        }
        self.experience.inbox_at = Some(Instant::now());
        if crate::features23::secondary() {
            return; // links from the command line go to the main window
        }
        let Ok(entries) = std::fs::read_dir(self.store.dir.join("url-inbox")) else {
            return;
        };
        for entry in entries.flatten().take(8) {
            if !entry
                .file_type()
                .is_ok_and(|t| t.is_file() && !t.is_symlink())
                || entry.path().extension().is_none_or(|s| s != "json")
                || !entry.metadata().is_ok_and(|m| m.len() < 16384)
            {
                continue;
            }
            if let Ok(bytes) = std::fs::read(entry.path()) {
                if let Ok(v) = serde_json::from_slice::<Value>(&bytes) {
                    if let Some(url) = v["url"]
                        .as_str()
                        .filter(|s| (web_url(s) && !native_internal(s)) || local_file(s))
                    {
                        if self.store.preferences.setup_complete {
                            self.new_tab(url.into());
                        } else {
                            self.experience.pending_url = Some(url.into());
                        }
                    }
                }
            }
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_versions_are_strict() {
        assert_eq!(version("v0.16.0"), Some([0, 16, 0]));
        for s in ["1.2", "latest", "0.17.0-beta", "1.2.3/evil"] {
            assert!(version(s).is_none());
        }
        assert!(version("0.17.0") > version("0.16.0"));
    }
}
