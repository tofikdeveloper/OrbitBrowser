use super::*;
impl Engine {
    pub fn document_script(&self) -> String {
        format!(
            "{}\n{}\n{}\n{}\n{}\n{}\n{}",
            self.page_options_script(),
            protection::youtube_script(&self.store.preferences),
            include_str!("../ui/gesture-page.js"),
            self.document_script19(),
            self.document_script20(),
            self.document_script28(),
            self.document_script29()
        )
    }
    pub fn ensure_favicons(&mut self) {
        if !self.store.preferences.setup_complete && !self.incognito {
            return;
        }
        let alive: std::collections::HashSet<u64> = self
            .tabs
            .iter()
            .filter(|t| t.view.is_some())
            .map(|t| t.id)
            .chain(self.social_panels.iter().map(|p| p.service_id))
            .collect();
        self.document_scripts.retain(|id, _| alive.contains(id));
        let urls = self
            .store
            .preferences
            .start_shortcuts
            .iter()
            .map(|s| s.url.clone())
            .chain(
                self.store
                    .bookmarks
                    .iter()
                    .take(30)
                    .filter_map(|v| v["url"].as_str().map(str::to_owned)),
            )
            .collect();
        self.favicons.ensure(urls, self.proxy.clone());
    }
    pub fn poll_youtube(&self) {
        if self.extra.capture.selecting {
            return;
        }
        let Some(tab) = self
            .active_tab()
            .filter(|t| protection::youtube_url(&t.url) && !t.loading)
        else {
            return;
        };
        if let Some(view) = &tab.view {
            let id = tab.id;
            let url = tab.url.clone();
            let p = self.proxy.clone();
            let _ = view.evaluate_script_with_callback(
                "window.__orbitYouTubeProtection?.snapshot()||null",
                move |s| {
                    if let Ok(value) = serde_json::from_str(&s) {
                        let _ = p.send_event(Event::YouTubeStats(id, url.clone(), value));
                    }
                },
            );
        }
    }
    pub fn update_profile_title(&self) {
        if self.extra.streamer {
            self.window.set_title("Orbit — Tryb streamera");
            return;
        }
        if self.incognito {
            return;
        }
        if let Some(profile) = self.profiles.current() {
            self.window.set_title(&format!("Orbit — {}", profile.name));
        }
        self.profiles.title(&self.chrome);
    }
    pub fn action12(&mut self, action: &str, value: &Value) -> bool {
        if !action.starts_with("profile-") {
            return false;
        }
        if self.incognito {
            return true;
        }
        match action {
            "profile-menu" if self.menus30() && crate::frame30::active() => {
                self.profiles.refresh();
                self.profile_menu30(value);
            }
            "profile-menu" => {
                self.profiles.refresh();
                if self
                    .app_panel
                    .as_ref()
                    .is_some_and(|p| p.route == "profile-menu")
                {
                    self.close_app();
                } else {
                    self.open_app("orbit://profile-menu", false);
                }
            }
            "profile-open" => {
                if let Some(id) = value.as_str() {
                    if id == self.profiles.current {
                        self.close_app();
                    } else {
                        match self.profiles.open(id) {
                            Ok(()) => self.close_app(),
                            Err(e) => self.profiles.error = Some(e),
                        }
                    }
                }
            }
            "profile-create" => match self.profiles.create(value) {
                Ok(id) => match self.profiles.open(&id) {
                    Ok(()) => self.close_app(),
                    Err(e) => self.profiles.error = Some(e),
                },
                Err(e) => self.profiles.error = Some(e),
            },
            "profile-save" => match self.profiles.edit(value) {
                Ok(()) => {
                    self.store.preferences.patch(value);
                    self.save("preferences", &self.store.preferences);
                    self.update_profile_title();
                    self.apply_preferences();
                    self.notice("Zapisano profil");
                }
                Err(e) => self.profiles.error = Some(e),
            },
            _ => return true,
        }
        self.layout();
        self.broadcast();
        true
    }
}
