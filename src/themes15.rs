use super::*;
use std::sync::OnceLock;
pub fn catalog() -> &'static Value {
    static CATALOG: OnceLock<Value> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("../ui/themes15.json")).expect("built-in themes")
    })
}
pub fn valid(id: &str) -> bool {
    id == "custom"
        || catalog()
            .as_array()
            .is_some_and(|a| a.iter().any(|v| v["id"] == id))
}
impl Engine {
    pub fn theme_action15(&mut self, action: &str, value: &Value) -> bool {
        if !matches!(action, "theme-apply" | "theme-undo") {
            return false;
        }
        if self.incognito {
            return true;
        }
        if action == "theme-undo" {
            if let Some(previous) = self.extra.theme_previous.take() {
                self.store.preferences.patch(&previous);
            }
        } else if let Some(preset) = value
            .as_str()
            .and_then(|id| catalog().as_array()?.iter().find(|v| v["id"] == id))
        {
            let p = &self.store.preferences;
            self.extra.theme_previous = Some(
                json!({"browserTheme":p.browser_theme,"theme":p.theme,"browserColor":p.browser_color,"accent":p.accent,"wallpaper":p.wallpaper}),
            );
            self.store.preferences.patch(&json!({"browserTheme":preset["id"],"theme":preset["mode"],"browserColor":preset["color"],"accent":preset["accent"],"wallpaper":preset["wallpaper"]}));
        } else {
            return true;
        }
        self.save("preferences", &self.store.preferences);
        self.apply_preferences();
        self.broadcast();
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn valid_presets() {
        assert!(!valid("file:///bad"));
        for item in catalog().as_array().unwrap() {
            let mut p = Preferences::default();
            p.patch(&json!({"browserTheme":item["id"],"theme":item["mode"],"browserColor":item["color"],"accent":item["accent"],"wallpaper":item["wallpaper"]}));
            assert_eq!(p.browser_theme, item["id"].as_str().unwrap());
            assert_eq!(p.browser_color, item["color"].as_str().unwrap());
            assert_eq!(p.accent, item["accent"].as_str().unwrap());
            assert_eq!(p.wallpaper, item["wallpaper"].as_str().unwrap());
            assert_eq!(p.theme, item["mode"].as_str().unwrap());
        }
    }
}
