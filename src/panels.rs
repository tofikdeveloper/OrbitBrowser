use super::*;
impl Engine {
    pub fn prepare_extensions(&mut self) {
        if self.incognito {
            return;
        }
        if let Some(view) = self
            .tabs
            .iter()
            .filter_map(|t| t.view.as_ref())
            .next()
            .or_else(|| self.social_panels.first().map(|p| &p.view))
            .or(self.extension_surface.as_ref())
        {
            self.extensions.bind(view);
        } else if !self.extensions.has_profile() {
            let manager = extensions::Manager::new(&mut self.context, &self.chrome, &self.window);
            self.extensions.attach(manager);
        }
    }
    pub fn is_app_route(&self, url: &str) -> bool {
        url.strip_prefix("orbit://").is_some_and(|r| {
            PAGES
                .iter()
                .any(|(p, _)| *p != "newtab" && *p == r.split(['#', '?', '/']).next().unwrap_or(r))
        })
    }
    pub fn close_app(&mut self) {
        crate::downloads30::close();
        crate::history30::close();
        crate::bookmarks30::close();
        crate::settings30::close();
        crate::page30::close();
        if self.app_panel.as_ref().is_some_and(|p| p.route == "peek") {
            self.x20.peek = None;
        }
        if self.extra.capture_pending
            || self.extra.capture.selecting
            || self.extra.flash_until.is_some()
        {
            self.release_capture14(true);
        }
        if let Some(mut panel) = self.app_panel.take() {
            if panel.route == "capture-editor" {
                assets::remove_image("capture-current");
                self.extra.capture_version = 0;
            }
            if let Some(view) = panel.foreign.take() {
                let _ = view.set_visible(false);
                native::back(&view);
                self.extension_surface = Some(view);
            }
            panel.foreign_ready = false;
            panel.extension_id = None;
            Self::eval_safe(&panel.view, "window.OrbitCaptureRelease?.(true);");
            let _ = panel.view.set_memory_usage_level(MemoryUsageLevel::Low);
            let _ = panel.view.set_visible(false);
            self.idle_panel = Some(panel);
            self.extra.ui_idle = Some(Instant::now());
            self.extra.ui_suspended = false;
        }
        self.layout();
        self.broadcast();
        if !self.extensions.has_known_extensions()
            && self.extensions.rows.as_array().is_none_or(Vec::is_empty)
            && !self.extensions.busy
        {
            self.extension_surface.take();
            self.extensions.release();
        }
    }
    pub fn open_app(&mut self, address: &str, _from_rail: bool) {
        if self
            .app_panel
            .as_ref()
            .is_some_and(|p| p.route == "extension-popup")
        {
            self.close_app();
        }
        self.extra.ui_idle = None;
        self.extra.ui_suspended = false;
        let opened = Instant::now();
        let route = address
            .trim_start_matches("orbit://")
            .split(['#', '?', '/'])
            .next()
            .unwrap_or("settings");
        if !matches!(route, "capture-select" | "capture-toast")
            && (self.extra.capture_pending
                || self.extra.capture.selecting
                || self.extra.flash_until.is_some())
        {
            self.cancel_capture14(true);
        }
        if self.extra.streamer
            && ![
                "tools",
                "menu",
                "capture-select",
                "capture-editor",
                "capture-toast",
                "split-picker",
                "translate",
                "group-edit",
                "group-list",
                "peek",
            ]
            .contains(&route)
        {
            self.notice("Wyłącz tryb streamera, aby pokazać dane osobiste.");
            return;
        }
        if self.incognito
            && !matches!(
                route,
                "menu"
                    | "protection"
                    | "downloads"
                    | "tab-preview"
                    | "tab-context"
                    | "about"
                    | "tools"
                    | "capture-select"
                    | "capture-editor"
                    | "capture-toast"
                    | "split-picker"
                    | "translate"
                    | "group-edit"
                    | "group-list"
                    | "peek"
                    | "screen-time"
                    | "prompt25"
            )
        {
            self.notice("Ta strona jest dostępna w zwykłym oknie Orbit.");
            return;
        }
        if !self.is_app_route(address) {
            return;
        }
        if route == "downloads" && self.downloads30() {
            return;
        }
        if route == "history" && self.history30() {
            return;
        }
        if route == "bookmarks" && self.bookmarks30() {
            return;
        }
        if route == "settings" && self.settings30(address) {
            return;
        }
        if matches!(route, "profiles" | "profile-menu") {
            self.profiles.refresh();
        }
        if matches!(route, "extensions" | "extension-menu") {
            self.prepare_extensions();
            self.extensions.list(self.proxy.clone());
        }
        if route == "import" {
            self.imports.discover();
        }
        if self.page30(address, route) {
            return;
        }
        // a web page of Orbit goes over the page area: the native pages give way
        if !popup_route(route) {
            crate::downloads30::close();
            crate::history30::close();
            crate::bookmarks30::close();
            crate::settings30::close();
            crate::page30::close();
        }
        self.panel_opened = Some((route.into(), opened));
        if !matches!(route, "capture-select" | "capture-toast") {
            self.hide_social();
        }
        let drawer = matches!(route, "control" | "history" | "bookmarks" | "notes" | "highlights");
        let popup = popup_route(route);
        let hash = address
            .split_once('#')
            .map(|(_, v)| format!("#{v}"))
            .unwrap_or_default();
        let url = format!(
            "https://orbit.shell/panels/{route}?panel={}{}",
            if popup {
                "popup"
            } else if drawer {
                "drawer"
            } else {
                "full"
            },
            hash
        );
        if let Some(panel) = &self.app_panel {
            let _ = panel.view.set_memory_usage_level(MemoryUsageLevel::Normal);
            Self::eval_safe(&panel.view, "window.OrbitCaptureRelease?.(true);");
        }
        // Going from one visible page of Orbit to another (menu → settings,
        // settings → downloads…): the panel stays on screen and only its content
        // changes, so the website underneath never shows through for a frame.
        let seamless = self.app_panel.as_ref().is_some_and(|p| {
            p.ready && p.foreign.is_none() && crate::features25::seamless_route(&p.route)
        }) && crate::features25::seamless_route(route);
        if self.app_panel.is_none() {
            self.app_panel = self.idle_panel.take();
        }
        let panel_state = self.panel_state(route);
        if let Some(panel) = &self.app_panel {
            native::resume(&panel.view);
            let _ = panel.view.set_memory_usage_level(MemoryUsageLevel::Normal);
        }
        if let Some(panel) = &mut self.app_panel {
            panel.route = route.into();
            panel.drawer = drawer;
            panel.ready = seamless;
            if !seamless {
                let _ = panel.view.set_visible(false);
            }
            if let Some(view) = panel.foreign.take() {
                let _ = view.set_visible(false);
                self.extension_surface = Some(view);
            }
            panel.foreign_ready = false;
            panel.extension_id = None;
            let script = format!(
                "window.__orbitRoute?.({},{},{},{});",
                json!(route),
                json!(if popup {
                    "popup"
                } else if drawer {
                    "drawer"
                } else {
                    "full"
                }),
                json!(hash),
                panel_state
            );
            let _ = panel.view.evaluate_script(&script);
            self.x29.route_pending = Some((route.to_string(), hash.clone(), script));
        } else {
            let p = self.proxy.clone();
            let paint = self.paint_script();
            let background = self.panel_background();
            let view = WebViewBuilder::new_with_web_context(&mut self.context)
                .with_environment(self.chrome.environment())
                .with_profile_name("OrbitUI")
                .with_incognito(self.incognito)
                .with_browser_extensions_enabled(!self.incognito)
                .with_https_scheme(true)
                .with_custom_protocol("orbit".into(), assets::response)
                .with_initialization_script(assets::BRIDGE)
                .with_initialization_script(&paint)
                .with_background_color(background)
                .with_visible(false)
                .with_devtools(false)
                .with_general_autofill_enabled(false)
                .with_permission_handler(|_| PermissionResponse::Deny)
                .with_navigation_handler(|url| trusted_origin(&url, false))
                .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
                .with_ipc_handler(move |request| {
                    if request.body().len() <= 33 * 1024 * 1024 {
                        if let Ok(body) = serde_json::from_str::<Value>(request.body()) {
                            if request.body().len() > 65536
                                && body["type"] != "capture-save"
                                && body["type"] != "capture-commit"
                            {
                                return;
                            }
                            let _ = p.send_event(Event::Ipc(
                                APP_PANEL_ID,
                                request.uri().to_string(),
                                body,
                            ));
                        }
                    }
                })
                .with_url(&url)
                .build_as_child(&self.window);
            match view {
                Ok(view) => {
                    crate::features23::quiet_menu(&view);
                    let _ = native::install(
                        &view,
                        APP_PANEL_ID,
                        self.proxy.clone(),
                        self.operations.clone(),
                    );
                    self.app_panel = Some(AppPanel {
                        route: route.into(),
                        drawer,
                        view,
                        ready: false,
                        foreign: None,
                        foreign_ready: false,
                        extension_id: None,
                    });
                }
                Err(_) => {
                    self.notice("Nie udało się otworzyć panelu aplikacji.");
                    return;
                }
            }
        }
        if let Some(panel) = &self.app_panel {
            if !matches!(route, "tab-preview" | "group-list" | "omnibox") {
                let _ = panel.view.focus();
            }
        }
        self.layout();
        self.broadcast();
    }
}

impl Engine {
    pub fn panel_background(&self) -> (u8, u8, u8, u8) {
        if self.incognito {
            (0, 0, 0, 255)
        } else if self.dark() {
            (29, 30, 34, 255)
        } else {
            (248, 248, 249, 255)
        }
    }
    pub fn paint_script(&self) -> String {
        format!(
            "(()=>{{const apply=()=>{{if(!document.documentElement)return false;Object.assign(document.documentElement.dataset,{{theme:{},accent:{},browserColor:{},browserTheme:{},incognito:{}}});return true;}};if(!apply()){{const o=new MutationObserver(()=>{{if(apply())o.disconnect();}});o.observe(document,{{childList:true,subtree:true}});}}}})();",
            json!(if self.dark() { "dark" } else { "light" }),
            json!(self.store.preferences.accent),
            json!(self.store.preferences.browser_color),
            json!(self.store.preferences.browser_theme),
            json!(self.incognito.to_string())
        ) + &experience16::paint(&self.store.preferences)
    }
    pub fn extension_popup(&mut self, id: &str, options: bool) {
        if self
            .app_panel
            .as_ref()
            .is_some_and(|p| p.extension_id.as_deref() == Some(id))
        {
            self.close_app();
            return;
        }
        self.prepare_extensions();
        let Some(url) = self
            .extensions
            .page(id, options)
            .or_else(|| self.extensions.page(id, true))
        else {
            self.notice("Ten dodatek nie ma własnego panelu. Znajdziesz go w menu rozszerzeń.");
            return;
        };
        self.close_app();
        self.open_app("orbit://extension-heading", false);
        if self.extension_surface.is_none() {
            self.warm_extension_surface();
        }
        let Some(view) = self.extension_surface.take() else {
            self.notice("Nie udało się otworzyć panelu dodatku.");
            return;
        };
        *self.extension_origin.borrow_mut() = format!("chrome-extension://{id}/");

        if let Some(panel) = &mut self.app_panel {
            panel.route = "extension-popup".into();
            panel.extension_id = Some(id.into());
            panel.foreign = Some(view);
            panel.foreign_ready = false;
        }
        self.layout();
        if let Some(view) = self.app_panel.as_ref().and_then(|p| p.foreign.as_ref()) {
            let _ = view.set_visible(true);
            let _ = view.load_url(&url);
        }
        self.broadcast();
    }
    pub fn warm_extension_surface(&mut self) {
        if self.incognito || self.extension_surface.is_some() {
            return;
        }
        let target = self.extension_origin.clone();
        let p = self.proxy.clone();
        let ready = self.proxy.clone();
        let background = self.panel_background();
        let view = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_environment(self.chrome.environment())
            .with_profile_name("OrbitWeb")
            .with_browser_extensions_enabled(true)
            .with_visible(false)
            .with_devtools(false)
            .with_background_color(background)
            .with_general_autofill_enabled(false)
            .with_permission_handler(|_| PermissionResponse::Deny)
            .with_navigation_handler(move |url| {
                url == "about:blank"
                    || (!target.borrow().is_empty() && url.starts_with(target.borrow().as_str()))
            })
            .with_on_page_load_handler(move |event, url| {
                if matches!(event, wry::PageLoadEvent::Finished) {
                    let _ = ready.send_event(Event::ExtensionPopupReady(url));
                }
            })
            .with_new_window_req_handler(move |url, _| {
                if web_url(&url) && !native_internal(&url) {
                    let _ = p.send_event(Event::Open(url));
                }
                NewWindowResponse::Deny
            })
            .with_url("about:blank")
            .build_as_child(&self.window);
        if let Ok(view) = view {
            let _ = native::install(
                &view,
                3_000_000,
                self.proxy.clone(),
                self.operations.clone(),
            );
            self.extensions.bind(&view);
            self.extension_surface = Some(view);
        }
    }
    pub fn panel_ready_timing(&mut self) {
        if !self.app_panel.as_ref().is_some_and(|p| p.ready) {
            return;
        }
        if let Some((route, start)) = self.panel_opened.take() {
            self.panel_timings
                .push(json!({"route":route,"ms":start.elapsed().as_secs_f64()*1000.0}));
            if self.panel_timings.len() > 50 {
                self.panel_timings.remove(0);
            }
            if std::env::var_os("ORBIT_TEST_PANEL_BENCHMARK").is_some() {
                let proxy = self.proxy.clone();
                let index = self.panel_timings.len();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(80));
                    let _ = proxy.send_event(Event::PerfClose(index));
                });
            }
        }
    }
    pub fn perf_step(&mut self, index: usize) {
        const ROUTES: [&str; 6] = [
            "settings",
            "menu",
            "extension-menu",
            "protection",
            "appearance",
            "settings",
        ];
        if index == 0 {
            self.panel_timings.clear();
        }
        if let Some(route) = ROUTES.get(index) {
            self.open_app(&format!("orbit://{route}"), false);
        } else {
            let _=std::fs::write(self.store.dir.join("panel-benchmark.json"),json!({"version":env!("CARGO_PKG_VERSION"),"withoutDebugger":true,"timings":self.panel_timings}).to_string());
            self.closed = true;
        }
    }
}
