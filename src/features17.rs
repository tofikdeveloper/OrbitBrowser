use super::*;
use std::collections::HashMap;

const FIND_SCRIPT: &str = include_str!("../ui/find-page.js");
const READER_SCRIPT: &str = include_str!("../ui/reader-page.js");

fn strip_scheme(url: &str) -> &str {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or("");
    rest.strip_prefix("www.").unwrap_or(rest)
}

/// Inline address bar completion based on history and bookmarks.
/// Returns `{"completion": "github.com/", "title": "GitHub"}` or `null`.
pub fn suggest(query: &str, history: &[Value], bookmarks: &[Value]) -> Value {
    let query = query.trim().to_lowercase();
    if query.is_empty()
        || query.chars().count() > 200
        || query.contains(char::is_whitespace)
        || query.contains("://")
    {
        return Value::Null;
    }
    let query = query.strip_prefix("www.").unwrap_or(&query).to_string();
    if query.is_empty() {
        return Value::Null;
    }
    let deep = query.contains('/');
    // (score, completion, title)
    let mut hosts: HashMap<String, (u32, String)> = HashMap::new();
    let mut best_deep: Option<(String, String)> = None;
    let entries = bookmarks
        .iter()
        .map(|b| (b, 6u32))
        .chain(history.iter().take(5000).map(|h| (h, 1u32)));
    for (item, weight) in entries {
        let Some(url) = item["url"].as_str() else {
            continue;
        };
        let bare = strip_scheme(url);
        if bare.is_empty() || !bare.to_lowercase().starts_with(&query) {
            continue;
        }
        let title = item["title"].as_str().unwrap_or("").to_string();
        if deep {
            if best_deep.is_none() {
                best_deep = Some((bare.to_string(), title));
            }
            continue;
        }
        let host = bare.split(['/', '?', '#']).next().unwrap_or(bare);
        let entry = hosts
            .entry(format!("{}/", host.to_lowercase()))
            .or_insert((0, String::new()));
        entry.0 += weight;
        let root = bare.len() <= host.len() + 1;
        if entry.1.is_empty() || root {
            entry.1 = title;
        }
    }
    if deep {
        return best_deep
            .map(|(completion, title)| json!({"completion": completion, "title": title}))
            .unwrap_or(Value::Null);
    }
    hosts
        .into_iter()
        .max_by(|a, b| a.1.0.cmp(&b.1.0).then_with(|| b.0.len().cmp(&a.0.len())))
        .map(|(completion, (_, title))| json!({"completion": completion, "title": title}))
        .unwrap_or(Value::Null)
}

impl Engine {
    pub fn suggestions(&self, value: &Value) -> Value {
        if self.incognito {
            return Value::Null;
        }
        suggest(
            value.as_str().unwrap_or(""),
            &self.store.history,
            &self.store.bookmarks,
        )
    }

    fn web_view_of_active(&self) -> Option<&WebView> {
        self.active_tab()
            .filter(|t| t.url.starts_with("http://") || t.url.starts_with("https://"))
            .and_then(|t| t.view.as_ref())
    }

    pub fn action17(&mut self, action: &str, value: &Value) -> bool {
        match action {
            "find" => {
                self.close_app();
                match self.web_view_of_active() {
                    Some(view) => {
                        let lang = json!(self.store.preferences.ui_language);
                        let _ = view.evaluate_script(&format!(
                            "window.__orbitFindLang={lang};{FIND_SCRIPT}"
                        ));
                        let _ = view.focus();
                    }
                    None => self.notice("Wyszukiwanie działa na otwartych stronach WWW."),
                }
            }
            "reader" => {
                self.close_app();
                match self.web_view_of_active() {
                    Some(view) => {
                        let lang = json!(self.store.preferences.ui_language);
                        let _ = view.evaluate_script(&format!(
                            "window.__orbitReaderLang={lang};{READER_SCRIPT}"
                        ));
                        let _ = view.focus();
                    }
                    None => self.notice("Ta funkcja działa na otwartych stronach WWW."),
                }
            }
            "find-next" | "find-previous" => {
                if let Some(view) = self.web_view_of_active() {
                    let step = if action == "find-next" { 1 } else { -1 };
                    let _ = view.evaluate_script(&format!("window.__orbitFind?.step({step})"));
                }
            }
            "reopen-tab" => {
                if let Some(url) = self.closed_tabs.pop() {
                    self.new_tab(url);
                } else {
                    self.notice("Brak zamkniętych kart do przywrócenia.");
                }
            }
            "select-tab-index" => {
                let ids: Vec<u64> = self.tabs.iter().map(|t| t.id).collect();
                let n = value.as_u64().unwrap_or(1) as usize;
                let id = if n >= 9 {
                    ids.last().copied()
                } else {
                    ids.get(n.saturating_sub(1)).copied()
                };
                if let Some(id) = id {
                    self.action("select-tab", json!(id));
                }
            }
            "copy-url" => {
                if let Some(url) = self
                    .active_tab()
                    .map(|t| t.url.clone())
                    .filter(|u| u.starts_with("http"))
                {
                    if features11::clipboard(&self.chrome, &url).is_ok() {
                        self.notice("Skopiowano adres strony.");
                    }
                }
            }
            _ => return false,
        }
        self.broadcast();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn completes_most_visited_host() {
        let history = vec![
            json!({"url":"https://github.com/rust-lang/rust","title":"rust"}),
            json!({"url":"https://github.com/","title":"GitHub"}),
            json!({"url":"https://gitlab.com/","title":"GitLab"}),
        ];
        let s = suggest("git", &history, &[]);
        assert_eq!(s["completion"], "github.com/");
        assert_eq!(s["title"], "GitHub");
        let s = suggest("www.gitl", &history, &[]);
        assert_eq!(s["completion"], "gitlab.com/");
        let s = suggest("github.com/r", &history, &[]);
        assert_eq!(s["completion"], "github.com/rust-lang/rust");
        assert!(suggest("two words", &history, &[]).is_null());
        assert!(suggest("zzz", &history, &[]).is_null());
    }
}
