use super::*;
impl Engine {
    pub fn group_action15(&mut self, action: &str, value: &Value) -> bool {
        match action {
            "group-preview" => {
                let Some(id) = value["id"]
                    .as_u64()
                    .filter(|id| self.extra.groups.iter().any(|g| g.id == *id))
                else {
                    return true;
                };
                self.extra.preview_group = Some(id);
                self.extra.group_hide = None;
                if self.menus30() && crate::frame30::active() {
                    self.group_menu30(value);
                    return true;
                }
                self.tab_anchor = (
                    value["x"].as_f64().unwrap_or(60.0),
                    value["y"].as_f64().unwrap_or(44.0),
                );
                self.open_app("orbit://group-list", false);
                if value["focus"] == true {
                    if let Some(panel) = &self.app_panel {
                        let _ = panel.view.focus();
                    }
                }
            }
            "group-preview-leave" => {
                self.extra.group_hide = Some(Instant::now() + Duration::from_millis(280))
            }
            "group-preview-keep" => self.extra.group_hide = None,
            "group-preview-select" => {
                if let Some(id) = value.as_u64().filter(|id| {
                    self.tabs
                        .iter()
                        .any(|t| t.id == *id && t.group == self.extra.preview_group)
                }) {
                    self.select(id);
                }
            }
            "group-preview-expand" => {
                if let Some(g) = self
                    .extra
                    .groups
                    .iter_mut()
                    .find(|g| Some(g.id) == self.extra.preview_group)
                {
                    g.collapsed = false;
                    self.save_groups();
                }
                self.close_app();
            }
            _ => return false,
        }
        self.layout();
        self.broadcast();
        true
    }
    pub fn group_tick15(&mut self) {
        if self.extra.group_hide.is_some_and(|t| Instant::now() >= t) {
            self.extra.group_hide = None;
            if self
                .app_panel
                .as_ref()
                .is_some_and(|p| p.route == "group-list")
            {
                self.close_app();
            }
        }
    }
}
