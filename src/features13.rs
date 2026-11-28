use super::*;
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: u64,
    pub name: String,
    pub color: String,
    pub collapsed: bool,
}
pub struct Extra {
    pub capture: capture14::Session,
    pub inspector: devtools15::Dock,
    pub theme_previous: Option<Value>,
    pub preview_group: Option<u64>,
    pub group_hide: Option<Instant>,
    pub ui_idle: Option<Instant>,
    pub ui_suspended: bool,
    pub focused_view: u64,
    pub raw_modifiers: u8,
    pub raw_s_down: bool,
    pub split: Option<[u64; 2]>,
    pub ratio: f64,
    pub split_started: Option<Instant>,
    pub dragging: bool,
    pub groups: Vec<Group>,
    pub next_group: u64,
    pub edit_group: Option<u64>,
    pub streamer: bool,
    pub capture_generation: u64,
    pub capture_pending: bool,
    pub capture_version: u64,
    pub capture_size: (u32, u32),
    pub flash_until: Option<Instant>,
    pub toast_until: Option<Instant>,
    pub gesture: gestures13::Tracker,
    pub translated: HashMap<u64, String>,
    pub translation_pending: Option<(u64, String, Instant)>,
}
impl Default for Extra {
    fn default() -> Self {
        Self {
            capture: Default::default(),
            inspector: Default::default(),
            theme_previous: None,
            preview_group: None,
            group_hide: None,
            ui_idle: None,
            ui_suspended: false,
            focused_view: 0,
            raw_modifiers: 0,
            raw_s_down: false,
            split: None,
            ratio: 0.5,
            split_started: None,
            dragging: false,
            groups: vec![],
            next_group: 0,
            edit_group: None,
            streamer: false,
            capture_generation: 0,
            capture_pending: false,
            capture_version: 0,
            capture_size: (0, 0),
            flash_until: None,
            toast_until: None,
            gesture: Default::default(),
            translated: HashMap::new(),
            translation_pending: None,
        }
    }
}
impl Extra {
    pub fn animating(&self) -> bool {
        self.split_started.is_some() || self.flash_until.is_some() || self.gesture.active()
    }
    pub fn state(&self) -> Value {
        json!({"previewGroup":self.preview_group,"inspector":self.inspector.state(),"split":self.split,"ratio":self.ratio,"dragging":self.dragging,"groups":self.groups,"editGroup":self.edit_group,"streamer":self.streamer,"developer":self.capture.developer,"capture":{"selecting":self.capture.selecting,"rect":self.capture.rect,"selection":self.capture.selection,"sourceWidth":self.capture.source_size.0,"sourceHeight":self.capture.source_size.1,"pending":self.capture_pending,"version":self.capture_version,"width":self.capture_size.0,"height":self.capture_size.1},"flashing":self.flash_until.is_some(),"translating":self.translation_pending.is_some()})
    }
}
pub fn translation_url(original: &str, language: &str) -> Option<String> {
    if !["pl", "en", "de", "fr", "es", "it", "uk", "ja"].contains(&language) {
        return None;
    }
    let u = url::Url::parse(original).ok()?;
    if !web_url(original)
        || !u.username().is_empty()
        || u.password().is_some()
        || native_internal(original)
    {
        return None;
    }
    let host = u.host_str()?;
    if host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.parse::<std::net::IpAddr>().is_ok()
    {
        return None;
    }
    let mut target = url::Url::parse("https://translate.google.com/translate").ok()?;
    target
        .query_pairs_mut()
        .append_pair("sl", "auto")
        .append_pair("tl", language)
        .append_pair("u", original);
    Some(target.into())
}
impl Engine {
    pub fn motion13(&self) -> bool {
        if !self.store.preferences.animations {
            return false;
        }
        use windows::Win32::UI::WindowsAndMessaging::*;
        let mut enabled = windows::core::BOOL(1);
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some((&mut enabled as *mut windows::core::BOOL).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
        }
        enabled.as_bool()
    }
    pub fn save_groups(&self) {
        if self.incognito {
            return;
        }
        self.save("tab-groups",&json!({"groups":self.extra.groups,"tabs":self.tabs.iter().filter(|t|t.group.is_some()).take(256).map(|t|json!({"url":t.url,"title":t.title,"group":t.group})).collect::<Vec<_>>()}));
    }
    pub fn load_groups(&mut self) {
        if self.incognito {
            return;
        }
        let Ok(bytes) = std::fs::read(self.store.dir.join("tab-groups.json")) else {
            return;
        };
        if bytes.len() > 2 * 1024 * 1024 {
            return;
        }
        let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
            return;
        };
        let Some(groups) = value["groups"].as_array().filter(|a| a.len() <= 32) else {
            return;
        };
        let mut ids = std::collections::HashSet::new();
        for row in groups {
            let Ok(g) = serde_json::from_value::<Group>(row.clone()) else {
                continue;
            };
            if g.id == 0
                || g.id > 1_000_000
                || !ids.insert(g.id)
                || g.name.trim().is_empty()
                || g.name.chars().count() > 40
                || g.name.chars().any(char::is_control)
                || !["blue", "violet", "rose", "amber", "green", "cyan"].contains(&g.color.as_str())
            {
                continue;
            }
            self.extra.next_group = self.extra.next_group.max(g.id);
            self.extra.groups.push(g);
        }
        if let Some(tabs) = value["tabs"].as_array() {
            for row in tabs.iter().take(256) {
                let Some(group) = row["group"]
                    .as_u64()
                    .filter(|g| self.extra.groups.iter().any(|x| x.id == *g))
                else {
                    continue;
                };
                let Some(raw) = row["url"]
                    .as_str()
                    .filter(|u| web_url(u) || *u == "orbit://newtab")
                else {
                    continue;
                };
                let Some(url) = resolve(raw, &self.store.preferences.search_engine) else {
                    continue;
                };
                self.next += 1;
                self.tabs.push(Tab {
                    id: self.next,
                    title: row["title"]
                        .as_str()
                        .unwrap_or("Karta")
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(300)
                        .collect(),
                    url,
                    loading: false,
                    error: None,
                    view: None,
                    allow_internal: Rc::new(Cell::new(false)),
                    last_active: Instant::now(),
                    sleeping: false,
                    suspend_pending: false,
                    discarded: true,
                    protected: false,
                    form_protected: false,
                    manual_sleep: false,
                    frozen: false,
                    thawing: false,
                    freeze_pending: false,
                    thumbnail: false,
                    capture_pending: false,
                    favicon: None,
                    pinned: false,
                    muted: false,
                    group: Some(group),
                });
            }
        }
    }
    pub fn layout_pages(&self) {
        if self.immersive23() {
            self.layout_immersive23();
            return;
        }
        let logical = self
            .window
            .inner_size()
            .to_logical::<f64>(self.window.scale_factor());
        let x = self.rail() + self.panel_width() + self.app_width() + self.download_edge();
        let w = (logical.width - x - self.download_edge() - self.inspector_width15()).max(1.0);
        let h = (logical.height - self.height() - self.shelf_height() - 2.0 * self.download_edge())
            .max(1.0);
        let progress = self
            .extra
            .split_started
            .map(|t| (t.elapsed().as_secs_f64() / 0.24).min(1.0))
            .unwrap_or(1.0);
        let shown_pair = self.split_shown20();
        let vertical = self.x20.split_vertical;
        let ratio = if shown_pair.is_some() {
            1.0 + (self.extra.ratio - 1.0) * (1.0 - (1.0 - progress).powi(3))
        } else {
            1.0
        };
        for tab in &self.tabs {
            if let Some(view) = &tab.view {
                let split = shown_pair;
                let shown = split
                    .map(|p| p.contains(&tab.id))
                    .unwrap_or(tab.id == self.active);
                let right = split.is_some_and(|p| p[1] == tab.id);
                let top = self.height() + self.download_edge();
                let (tx, ty, tw, th) = if split.is_some() && vertical {
                    let first = (h - 8.0).max(1.0) * ratio;
                    if right {
                        (x, top + first + 8.0, w, (h - first - 8.0).max(1.0))
                    } else {
                        (x, top, w, first)
                    }
                } else if split.is_some() {
                    let left_width = (w - 8.0).max(1.0) * ratio;
                    if right {
                        (x + left_width + 8.0, top, (w - left_width - 8.0).max(1.0), h)
                    } else {
                        (x, top, left_width, h)
                    }
                } else {
                    (x, top, w, h)
                };
                if shown {
                    let tx = if split.is_none() && tab.id == self.active { tx + self.slide_offset28() } else { tx };
                    let _ = view.set_bounds(Rect {
                        position: wry::dpi::LogicalPosition::new(tx, ty).into(),
                        size: wry::dpi::LogicalSize::new(tw, th).into(),
                    });
                }
                let covered = self
                    .app_panel
                    .as_ref()
                    .is_some_and(|p| p.ready && !p.drawer && !popup_route(&p.route));
                let _ = view.set_visible(
                    shown
                        && self.ready
                        && tab.error.is_none()
                        && !tab.thawing
                        && !self.extra.dragging
                        && !self.extra.capture.selecting
                        && !covered,
                );
            }
        }
    }
    pub fn create_split(&mut self, other: u64, side: &str) {
        let base = self.context_tab;
        if other == base
            || !self
                .tabs
                .iter()
                .any(|t| t.id == base && web_url(&t.url) && !t.frozen)
            || !self
                .tabs
                .iter()
                .any(|t| t.id == other && web_url(&t.url) && !t.frozen)
        {
            self.notice("Wybierz dwie różne karty z otwartymi stronami.");
            return;
        }
        self.close_app();
        self.extra.dragging = false;
        self.extra.split = None;
        self.select(base);
        self.select(other);
        self.extra.split = Some(if side == "left" {
            [other, base]
        } else {
            [base, other]
        });
        self.extra.ratio = 0.5;
        self.extra.split_started = if self.motion13() {
            Some(Instant::now())
        } else {
            None
        };
        for tab in &self.tabs {
            if self.extra.split.is_some_and(|p| p.contains(&tab.id)) {
                if let Some(v) = &tab.view {
                    native::resume(v);
                    let _ = v.set_memory_usage_level(MemoryUsageLevel::Normal);
                }
            }
        }
        self.layout();
        self.broadcast();
    }
    pub fn redact_streamer(&self, value: &mut Value) {
        if !self.extra.streamer {
            return;
        }
        if let Some(tabs) = value["tabs"].as_array_mut() {
            for (i, t) in tabs.iter_mut().enumerate() {
                t["title"] = json!(format!("Karta {}", i + 1));
                t["url"] = json!(if t["url"] == "orbit://newtab" {
                    "orbit://newtab"
                } else {
                    "https://adres-ukryty.invalid/"
                });
                t["favicon"] = Value::Null;
                t["thumbnail"] = json!(false);
                t["error"] = Value::Null;
            }
        }
        for key in ["bookmarks", "history", "downloads"] {
            value[key] = json!([]);
        }
        value["profiles"] = json!({"current":"default","items":[],"error":null});
        value["favicons"] = json!({});
        value["bookmarkEditor"] = Value::Null;
        value["known"] = json!({"pending":false,"context":null});
        value["preferences"]["startShortcuts"] = json!([]);
        value["preferences"]["socialShortcuts"] = json!([]);
        value["preferences"]["homePage"] = json!("orbit://newtab");
        value["extensions"]["items"] = json!([]);
        value["protection"] =
            json!({"active":false,"ads":0,"trackers":0,"host":"","hosts":[],"video":{}});
        value["social"]["panels"] = json!([]);
        if let Some(groups) = value["tools"]["groups"].as_array_mut() {
            for (i, g) in groups.iter_mut().enumerate() {
                g["name"] = json!(format!("Grupa {}", i + 1));
            }
        }
    }
    pub fn action13(&mut self, action: &str, v: &Value) -> bool {
        if self.extra.streamer
            && (action.starts_with("profile-")
                || action.starts_with("known-")
                || action.starts_with("social-")
                || action.starts_with("extension-")
                || action.starts_with("import-")
                || action.starts_with("bookmark-")
                || matches!(
                    action,
                    "bookmark" | "history" | "bookmarks" | "downloads" | "tab-preview"
                ))
        {
            self.notice("Dane osobiste są ukryte w trybie streamera.");
            return true;
        }
        match action {
            "tools" => self.open_app("orbit://tools", false),
            "split-picker" => {
                self.context_tab = self.active;
                self.open_app("orbit://split-picker", false);
            }
            "split-create" => self.create_split(
                v["id"].as_u64().unwrap_or(0),
                v["side"].as_str().unwrap_or("right"),
            ),
            "split-exit" => {
                self.extra.split = None;
                self.extra.split_started = None;
            }
            "split-swap" => {
                if let Some(p) = self.extra.split.as_mut() {
                    p.swap(0, 1);
                }
            }
            "split-ratio" => {
                if let Some(r) = v.as_f64().filter(|r| r.is_finite()) {
                    self.extra.ratio = r.clamp(0.25, 0.75);
                    self.extra.split_started = None;
                }
            }
            "split-drag-start" => {
                self.context_tab = self.active;
                self.extra.dragging = true;
                self.close_app();
            }
            "split-drag-end" => self.extra.dragging = false,
            "tab-reorder" => {
                let id = v["id"].as_u64().unwrap_or(0);
                let target = v["target"].as_u64().unwrap_or(0);
                if id != target {
                    if let (Some(a), Some(_)) = (
                        self.tabs.iter().position(|t| t.id == id),
                        self.tabs.iter().position(|t| t.id == target),
                    ) {
                        let tab = self.tabs.remove(a);
                        let b = self.tabs.iter().position(|t| t.id == target).unwrap();
                        self.tabs.insert(b, tab);
                    }
                }
            }
            "group-open" => {
                self.context_tab = v["tabId"].as_u64().unwrap_or(self.active);
                self.extra.edit_group = v["id"].as_u64();
                self.open_app("orbit://group-edit", false);
            }
            "group-save" => {
                let name = v["name"].as_str().unwrap_or("").trim();
                let color = v["color"].as_str().unwrap_or("blue");
                if name.is_empty()
                    || name.chars().count() > 40
                    || name.chars().any(char::is_control)
                    || !["blue", "violet", "rose", "amber", "green", "cyan"].contains(&color)
                {
                    self.notice("Podaj nazwę do 40 znaków i wybierz kolor.");
                    return true;
                }
                let existing = v["id"]
                    .as_u64()
                    .filter(|id| self.extra.groups.iter().any(|g| g.id == *id));
                let id = if let Some(id) = existing {
                    let g = self.extra.groups.iter_mut().find(|g| g.id == id).unwrap();
                    g.name = name.into();
                    g.color = color.into();
                    id
                } else {
                    if self.extra.groups.len() >= 32 {
                        self.notice("Możesz mieć do 32 grup.");
                        return true;
                    }
                    self.extra.next_group += 1;
                    let id = self.extra.next_group;
                    self.extra.groups.push(Group {
                        id,
                        name: name.into(),
                        color: color.into(),
                        collapsed: false,
                    });
                    id
                };
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == self.context_tab) {
                    t.group = Some(id);
                }
                self.close_app();
            }
            "group-assign" => {
                let id = v["id"]
                    .as_u64()
                    .filter(|id| self.extra.groups.iter().any(|g| g.id == *id));
                let tab = v["tabId"].as_u64().unwrap_or(self.context_tab);
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab) {
                    t.group = id;
                }
                self.close_app();
            }
            "group-toggle" => {
                if let Some(g) = self
                    .extra
                    .groups
                    .iter_mut()
                    .find(|g| Some(g.id) == v.as_u64())
                {
                    g.collapsed = !g.collapsed;
                }
            }
            "group-remove" | "group-close" => {
                if let Some(id) = v.as_u64() {
                    self.extra.groups.retain(|g| g.id != id);
                    let ids: Vec<u64> = self
                        .tabs
                        .iter()
                        .filter(|t| t.group == Some(id))
                        .map(|t| t.id)
                        .collect();
                    for id in ids {
                        if action == "group-close" {
                            self.close_tab(id);
                        } else if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                            t.group = None;
                        }
                    }
                    self.close_app();
                }
            }
            "streamer" => {
                let on = v.as_bool().unwrap_or(!self.extra.streamer);
                self.close_app();
                self.hide_social();
                self.known_context = None;
                self.bookmark_editor = None;
                assets::remove_image("capture-current");
                self.extra.capture_version = 0;
                self.extra.streamer = on;
                self.update_profile_title();
                if on {
                    self.notice("Tryb streamera: dane interfejsu są ukryte. Treść stron pozostaje widoczna.");
                }
            }
            "tools-preferences" => {
                self.store.preferences.patch(v);
                capture13::set_hotkey(&self.store.preferences.capture_shortcut);
                self.save("preferences", &self.store.preferences);
            }
            "translate-menu" => self.open_app("orbit://translate", false),
            "translate-page" => {
                let id = self.active;
                let original = self.active_tab().map(|t| t.url.clone()).unwrap_or_default();
                if self.extra.translation_pending.is_some() {
                    return true;
                }
                if let Some(target) = translation_url(&original, v.as_str().unwrap_or("pl")) {
                    self.close_app();
                    self.extra.translated.entry(id).or_insert(original.clone());
                    self.extra.translation_pending = Some((id, original.clone(), Instant::now()));
                    if let Some(view) = self.active_tab().and_then(|t| t.view.as_ref()) {
                        let _=view.evaluate_script("window.__orbitTranslateFade?.cancel();window.__orbitTranslateFade=document.documentElement.animate([{opacity:1},{opacity:.15}],{duration:matchMedia('(prefers-reduced-motion:reduce)').matches?0:180,fill:'forwards',easing:'ease-in'});");
                    }
                    let proxy = self.proxy.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(180));
                        let _ = proxy.send_event(Event::TranslationReady(id, original, target));
                    });
                } else {
                    self.notice("Tłumaczenie wymaga publicznego adresu strony HTTP lub HTTPS.");
                }
            }
            "translate-original" => {
                if let Some(original) = self.extra.translated.remove(&self.active) {
                    self.navigate(&original);
                }
            }
            "capture-start" => self.start_capture(),
            "capture-cancel" => self.cancel_capture14(true),
            "capture-commit" | "capture-save" => self.capture_image_action(action, v),
            "capture-editor" => {
                if self.extra.capture_version > 0 {
                    self.extra.toast_until = None;
                    self.open_app("orbit://capture-editor", false);
                }
            }
            "capture-dismiss" => {
                self.extra.toast_until = None;
                if self
                    .app_panel
                    .as_ref()
                    .is_some_and(|p| p.route == "capture-toast")
                {
                    self.close_app();
                }
            }
            _ => return false,
        }
        self.layout();
        self.broadcast();
        if [
            "group-save",
            "group-assign",
            "group-toggle",
            "group-remove",
            "group-close",
            "tab-reorder",
        ]
        .contains(&action)
        {
            self.save_groups();
        }
        true
    }
    pub fn translation_ready(&mut self, id: u64, original: &str, target: &str) {
        let same = self
            .extra
            .translation_pending
            .as_ref()
            .is_some_and(|(i, u, _)| *i == id && u == original);
        if same {
            self.extra.translation_pending = None;
            if self.active == id && self.active_tab().is_some_and(|t| t.url == original) {
                self.navigate(target);
            } else if let Some(view) = self
                .tabs
                .iter()
                .find(|t| t.id == id)
                .and_then(|t| t.view.as_ref())
            {
                let _ = view.evaluate_script("window.__orbitTranslateFade?.cancel();");
            }
        }
    }
    pub fn tick13(&mut self) {
        if self
            .extra
            .split_started
            .is_some_and(|t| t.elapsed() > Duration::from_millis(250))
        {
            self.extra.split_started = None;
            self.layout();
        } else if self.extra.split_started.is_some() {
            self.layout();
        }
        if self.extra.split.is_some_and(|p| {
            p.iter().any(|id| {
                self.tabs
                    .iter()
                    .find(|t| t.id == *id)
                    .is_none_or(|t| t.error.is_some() || t.frozen || !web_url(&t.url))
            })
        }) {
            self.extra.split = None;
            self.layout();
            self.broadcast();
        }
        self.gesture_tick();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn translation_bounds() {
        assert!(
            translation_url("https://example.com/a?q=ść&x=1", "pl")
                .unwrap()
                .contains("tl=pl")
        );
        for u in [
            "file:///C:/secret",
            "https://orbit.pages/history",
            "http://localhost/x",
            "http://127.0.0.1/",
            "https://u:p@example.com/",
        ] {
            assert!(translation_url(u, "pl").is_none());
        }
        assert!(translation_url("https://example.com", "bad").is_none());
    }
}
