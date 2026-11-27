use crate::model::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    path::{Path, PathBuf},
    time::Duration,
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND},
        System::Threading::CreateMutexW,
        UI::WindowsAndMessaging::{
            EnumWindows, GA_ROOT, GetAncestor, GetPropW, SW_RESTORE, SetForegroundWindow, SetPropW,
            ShowWindow,
        },
    },
    core::{BOOL, HSTRING},
};
use wry::{WebView, WebViewExtWindows};
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub avatar: String,
}
#[derive(Clone, Serialize, Deserialize)]
struct Registry {
    profiles: Vec<Profile>,
}
pub struct Manager {
    pub base: PathBuf,
    pub current: String,
    pub rows: Vec<Profile>,
    pub error: Option<String>,
}
pub fn base() -> PathBuf {
    std::env::var_os("ORBIT_TEST_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("OrbitRust")
        })
}
pub fn selected() -> String {
    std::env::args()
        .find_map(|a| a.strip_prefix("--profile=").map(str::to_owned))
        .unwrap_or("default".into())
}
fn valid_id(id: &str) -> bool {
    id == "default" || uuid::Uuid::parse_str(id).is_ok_and(|u| u.to_string() == id)
}
pub fn directory(base: &Path, id: &str) -> Result<PathBuf, String> {
    if !valid_id(id) {
        return Err("Nieprawidłowy profil.".into());
    }
    Ok(if id == "default" {
        base.into()
    } else {
        base.join("Profiles").join(id)
    })
}
fn default_row() -> Profile {
    Profile {
        id: "default".into(),
        name: "Personal".into(),
        avatar: "orbit".into(),
    }
}
fn read(base: &Path) -> Result<Registry, String> {
    let file = base.join("profiles.json");
    if !file.exists() {
        return Ok(Registry {
            profiles: vec![default_row()],
        });
    }
    let bytes = fs::read(file).map_err(|_| "Nie można odczytać listy profili.")?;
    if bytes.len() > 65536 {
        return Err("Lista profili jest uszkodzona.".into());
    }
    let r: Registry =
        serde_json::from_slice(&bytes).map_err(|_| "Lista profili jest uszkodzona.")?;
    let mut seen = std::collections::HashSet::new();
    if r.profiles.is_empty()
        || r.profiles.len() > 20
        || !r.profiles.iter().any(|p| p.id == "default")
        || r.profiles.iter().any(|p| {
            !valid_id(&p.id) || !seen.insert(&p.id) || !valid_name(&p.name) || !avatar(&p.avatar)
        })
    {
        return Err("Lista profili jest uszkodzona. Dane pozostały na dysku.".into());
    }
    Ok(r)
}
fn valid_name(s: &str) -> bool {
    !s.trim().is_empty() && s.chars().count() <= 60 && !s.chars().any(char::is_control)
}
fn avatar(s: &str) -> bool {
    ["orbit", "moon", "star", "compass", "leaf", "code"].contains(&s)
}
fn registry_lock(base: &Path) -> Result<fs::File, String> {
    fs::create_dir_all(base).map_err(|_| "Nie można przygotować katalogu profili.")?;
    for _ in 0..100 {
        match fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(base.join(".profiles.lock"))
        {
            Ok(f) => return Ok(f),
            Err(e)
                if e.kind() == std::io::ErrorKind::PermissionDenied
                    || e.raw_os_error() == Some(32) =>
            {
                std::thread::sleep(Duration::from_millis(10))
            }
            Err(_) => break,
        }
    }
    Err("Lista profili jest zajęta. Spróbuj ponownie.".into())
}
fn write(base: &Path, r: &Registry) -> Result<(), String> {
    let tmp = base.join(format!("profiles-{}.tmp", uuid::Uuid::new_v4()));
    fs::write(&tmp, serde_json::to_vec_pretty(r).unwrap())
        .map_err(|_| "Nie można zapisać profili.")?;
    fs::rename(tmp, base.join("profiles.json")).map_err(|_| "Nie można zapisać profili.".into())
}
impl Manager {
    pub fn new(incognito: bool) -> Self {
        if incognito {
            return Self {
                base: PathBuf::new(),
                current: String::new(),
                rows: vec![],
                error: None,
            };
        }
        let mut m = Self {
            base: base(),
            current: selected(),
            rows: vec![default_row()],
            error: None,
        };
        m.refresh();
        m
    }
    pub fn refresh(&mut self) {
        match read(&self.base) {
            Ok(r) => {
                self.rows = r.profiles;
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }
    pub fn current(&self) -> Option<&Profile> {
        self.rows.iter().find(|p| p.id == self.current)
    }
    pub fn state(&self) -> Value {
        json!({"currentId":self.current,"items":self.rows,"error":self.error})
    }
    pub fn create(&mut self, value: &Value) -> Result<String, String> {
        let name = value["name"].as_str().unwrap_or("").trim();
        let mark = value["avatar"].as_str().unwrap_or("orbit");
        if !valid_name(name) || !avatar(mark) {
            return Err("Podaj nazwę do 60 znaków i wybierz ikonę.".into());
        }
        let _lock = registry_lock(&self.base)?;
        let mut r = read(&self.base)?;
        if r.profiles.len() >= 20 {
            return Err("Możesz utworzyć do 20 profili.".into());
        }
        let id = uuid::Uuid::new_v4().to_string();
        let dir = directory(&self.base, &id)?;
        fs::create_dir(&dir)
            .or_else(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    fs::create_dir_all(self.base.join("Profiles"))?;
                    fs::create_dir(&dir)
                } else {
                    Err(e)
                }
            })
            .map_err(|_| "Nie można utworzyć katalogu profilu.")?;
        let mut store = Store::read(dir);
        store.preferences.patch(value);
        store
            .save("preferences", &store.preferences)
            .map_err(|_| "Nie można zapisać ustawień nowego profilu.")?;
        r.profiles.push(Profile {
            id: id.clone(),
            name: name.into(),
            avatar: mark.into(),
        });
        write(&self.base, &r)?;
        self.rows = r.profiles;
        self.error = None;
        Ok(id)
    }
    pub fn edit(&mut self, value: &Value) -> Result<(), String> {
        let name = value["name"].as_str().unwrap_or("").trim();
        let mark = value["avatar"].as_str().unwrap_or("orbit");
        if !valid_name(name) || !avatar(mark) {
            return Err("Podaj nazwę do 60 znaków i wybierz ikonę.".into());
        }
        let _lock = registry_lock(&self.base)?;
        let mut r = read(&self.base)?;
        let p = r
            .profiles
            .iter_mut()
            .find(|p| p.id == self.current)
            .ok_or("Nie znaleziono profilu.")?;
        p.name = name.into();
        p.avatar = mark.into();
        write(&self.base, &r)?;
        self.rows = r.profiles;
        self.error = None;
        Ok(())
    }
    pub fn open(&mut self, id: &str) -> Result<(), String> {
        self.refresh();
        if self.error.is_some() || !self.rows.iter().any(|p| p.id == id) {
            return Err("Nie znaleziono profilu.".into());
        }
        let exe = std::env::current_exe().map_err(|_| "Nie znaleziono Orbit.")?;
        let mut cmd = std::process::Command::new(exe);
        cmd.arg(format!("--profile={id}"))
            .creation_flags(0x09000000)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        cmd.env_remove("ORBIT_TEST_PANEL_BENCHMARK")
            .env_remove("ORBIT_TEST_JOB_NAME");
        if std::env::var_os("ORBIT_TEST_DATA").is_some() {
            if let Ok(port) = std::env::var("ORBIT_TEST_PROFILE_PORT") {
                if let Ok(port) = port.parse::<u16>() {
                    cmd.env(
                        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
                        format!(
                            "--remote-debugging-port={port} --remote-debugging-address=127.0.0.1"
                        ),
                    );
                }
            }
        }
        let mut child = cmd
            .spawn()
            .or_else(|error| {
                if error.raw_os_error() == Some(5) {
                    cmd.creation_flags(0x08000000).spawn()
                } else {
                    Err(error)
                }
            })
            .map_err(|_| "Nie można otworzyć profilu.")?;
        if std::env::var_os("ORBIT_TEST_DATA").is_some() {
            let _ = fs::write(
                self.base.join("profile-launch.json"),
                json!({"id":id,"pid":child.id(),"dir":directory(&self.base,id)?}).to_string(),
            );
        }
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
    pub fn title(&self, view: &WebView) {
        unsafe {
            let key = HSTRING::from(window_key(&self.base, &self.current));
            let hwnd = GetAncestor(view.hwnd(), GA_ROOT);
            let _ = SetPropW(hwnd, &key, Some(HANDLE(1usize as *mut _)));
        }
    }
}
fn window_key(base: &Path, id: &str) -> String {
    format!(
        "OrbitProfile-{:x}",
        Sha256::digest(format!("{}|{id}", base.to_string_lossy().to_lowercase()).as_bytes())
    )
}
pub struct ProfileLock(HANDLE);
impl Drop for ProfileLock {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
unsafe extern "system" fn focus_profile(
    hwnd: HWND,
    key: windows::Win32::Foundation::LPARAM,
) -> BOOL {
    unsafe {
        let key = &*(key.0 as *const HSTRING);
        if !GetPropW(hwnd, key).0.is_null() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
            BOOL(0)
        } else {
            BOOL(1)
        }
    }
}
pub fn acquire(base: &Path, id: &str) -> Option<ProfileLock> {
    unsafe {
        let key = HSTRING::from(window_key(base, id));
        let name = HSTRING::from(format!("Local\\{}", key.to_string()));
        let handle = CreateMutexW(None, false, &name).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            for _ in 0..10 {
                let _ = EnumWindows(
                    Some(focus_profile),
                    windows::Win32::Foundation::LPARAM(&key as *const _ as isize),
                );
                std::thread::sleep(Duration::from_millis(30));
            }
            let _ = CloseHandle(handle);
            None
        } else {
            Some(ProfileLock(handle))
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_paths_reject_traversal() {
        let root = Path::new("C:/OrbitTest");
        for id in [
            "../other",
            "..",
            "default/../../x",
            "C:/windows",
            "",
            "profiles",
        ] {
            assert!(directory(root, id).is_err());
        }
        assert_eq!(directory(root, "default").unwrap(), root);
        let id = uuid::Uuid::new_v4().to_string();
        assert_eq!(
            directory(root, &id).unwrap(),
            root.join("Profiles").join(id)
        );
    }
}
