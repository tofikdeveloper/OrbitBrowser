use super::*;

impl Engine {
    pub fn edit_bookmark(&mut self) {
        if self.incognito {
            return;
        }
        let Some(tab) = self
            .active_tab()
            .filter(|t| web_url(&t.url) && !native_internal(&t.url))
        else {
            return;
        };
        let existing = self.store.bookmarks.iter().find(|b| b["url"] == tab.url);
        self.bookmark_editor = Some(
            json!({"session":uuid::Uuid::new_v4().to_string(),"url":tab.url,"title":existing.and_then(|b|b["title"].as_str()).unwrap_or(&tab.title),"folder":existing.and_then(|b|b["folder"].as_str()).unwrap_or("Pasek zakładek"),"existing":existing.is_some()}),
        );
        if !self.store.preferences.bookmark_dialog && existing.is_none() {
            let draft = self.bookmark_editor.clone().unwrap();
            self.save_bookmark(&draft);
        } else if !self.bookmark_editor30() {
            self.open_app("orbit://bookmark-edit", false);
        }
    }
    pub fn save_bookmark(&mut self, value: &Value) {
        if self.incognito {
            return;
        }
        let Some(draft) = self.bookmark_editor.as_ref() else {
            return;
        };
        let title = value["title"].as_str().unwrap_or("").trim();
        let folder = value["folder"].as_str().unwrap_or("Pasek zakładek").trim();
        if title.is_empty()
            || title.chars().count() > 300
            || folder.is_empty()
            || folder.chars().count() > 80
        {
            self.notice("Wpisz nazwę zakładki i folderu.");
            return;
        }
        let url = draft["url"].as_str().unwrap_or("").to_owned();
        if !web_url(&url) || native_internal(&url) {
            return;
        }
        if let Some(row) = self.store.bookmarks.iter_mut().find(|b| b["url"] == url) {
            row["title"] = json!(title);
            row["folder"] = json!(folder);
        } else if self.store.bookmarks.len() < 5000 {
            self.store
                .bookmarks
                .push(json!({"url":url,"title":title,"folder":folder,"createdAt":now()}));
        } else {
            self.notice("Osiągnięto limit 5000 zakładek.");
            return;
        }
        if let Some(show) = value["showDialog"].as_bool() {
            self.store.preferences.bookmark_dialog = show;
            self.save("preferences", &self.store.preferences);
        }
        self.save("bookmarks", &self.store.bookmarks);
        self.bookmark_editor = None;
        crate::bookmark30::close(false);
        self.close_app();
        self.notice("Zapisano zakładkę");
    }
    pub fn known_shortcut(&self, id: &str) -> Option<SocialShortcut> {
        if self.incognito || !self.store.preferences.ai_enabled {
            return None;
        }
        let (name, url) = match id {
            "known-chatgpt" => ("ChatGPT", "https://chatgpt.com/"),
            "known-claude" => ("Claude", "https://claude.ai/"),
            "known-gemini" => ("Gemini", "https://gemini.google.com/"),
            _ => return None,
        };
        Some(SocialShortcut {
            id: id.into(),
            name: name.into(),
            url: url.into(),
            icon: "globe".into(),
        })
    }
    pub fn known_footer(&self) -> f64 {
        if self.known_context.is_some() {
            318.0
        } else {
            184.0
        }
    }
    pub fn clear_disabled_known(&mut self) {
        if !self.store.preferences.ai_enabled || !self.store.preferences.ai_page_context {
            self.known_generation += 1;
            self.known_context = None;
            self.known_feedback = None;
            self.known_pending = false;
        }
        if !self.store.preferences.ai_enabled {
            self.social_panels.retain(|p| !p.id.starts_with("known-"));
            if self
                .active_social
                .as_deref()
                .is_some_and(|s| s == "known" || s.starts_with("known-"))
            {
                self.active_social = None;
            }
        }
    }
    fn capture_known_context(&mut self) {
        if self.incognito
            || !self.store.preferences.ai_enabled
            || !self.store.preferences.ai_page_context
        {
            return;
        }
        let Some(tab) = self
            .active_tab()
            .filter(|t| web_url(&t.url) && !native_internal(&t.url) && !t.loading)
        else {
            self.notice("Najpierw otwórz stronę, którą chcesz dołączyć.");
            return;
        };
        if tab.view.is_none() {
            self.notice("Odmroź stronę, aby dołączyć jej treść.");
            return;
        }
        let id = tab.id;
        let url = tab.url.clone();
        self.known_generation += 1;
        let generation = self.known_generation;
        self.known_context = None;
        self.known_feedback = None;
        self.known_pending = true;
        let p = self.proxy.clone();
        let script = include_str!("../ui/known-capture.js");
        if self
            .view(id)
            .unwrap()
            .evaluate_script_with_callback(script, move |result| {
                let _ = p.send_event(Event::KnownContext(generation, id, url.clone(), result));
            })
            .is_err()
        {
            self.known_pending = false;
            self.notice("Nie udało się odczytać strony.");
        }
    }
    pub fn accept_known_context(&mut self, generation: u64, id: u64, url: &str, result: &str) {
        if generation != self.known_generation {
            return;
        }
        self.known_pending = false;
        if self.incognito
            || !self.store.preferences.ai_enabled
            || !self.store.preferences.ai_page_context
            || !self
                .tabs
                .iter()
                .any(|t| t.id == id && t.url == url && !t.loading)
        {
            self.broadcast();
            return;
        }
        let value = serde_json::from_str::<Value>(result).unwrap_or(Value::Null);
        if let Some(text) = value["text"]
            .as_str()
            .filter(|s| !s.trim().is_empty() && s.len() <= 60000)
        {
            let title = value["title"]
                .as_str()
                .unwrap_or("Strona")
                .chars()
                .take(300)
                .collect::<String>();
            let mut parsed = url::Url::parse(url).unwrap();
            let _ = parsed.set_username("");
            let _ = parsed.set_password(None);
            parsed.set_query(None);
            parsed.set_fragment(None);
            self.known_context = Some(
                json!({"tabId":id,"title":title,"url":parsed.as_str(),"text":text}),
            );
        } else {
            self.notice("Ta strona nie udostępnia tekstu do dołączenia.");
        }
        self.layout();
        self.broadcast();
    }
    pub fn page_options_script(&self) -> String {
        format!(
            "({})({});",
            include_str!("../ui/page-options.js"),
            json!({"spellcheck":self.store.preferences.spellcheck,"pip":self.store.preferences.picture_in_picture,"pipLabel":match self.store.preferences.ui_language.as_str(){"pl"=>"Obraz w obrazie","es"=>"Imagen en imagen","ru"=>"Картинка в картинке","de"=>"Bild im Bild",_=>"Picture in picture"}})
        )
    }
    pub fn action11(&mut self, action: &str, value: &Value) -> bool {
        match action {
            "bookmark-save"=>self.save_bookmark(value),
            "bookmark-cancel"=>{self.bookmark_editor=None;crate::bookmark30::close(false);self.close_app();},
            "bookmark30-cancel"=>{self.bookmark_editor=None;},
            "bookmark-delete"=>{crate::bookmark30::close(false);if !self.incognito{if let Some(draft)=self.bookmark_editor.take(){self.store.bookmarks.retain(|b|b["url"]!=draft["url"]);self.save("bookmarks",&self.store.bookmarks);}self.close_app();}},
            "known-open"=>{
                if self.incognito||!self.store.preferences.ai_enabled{return true;}
                if self.active_social.as_deref().is_some_and(|s|s=="known"||s.starts_with("known-")){self.hide_social();}
                else {
                    self.close_app();self.hide_social();
                    let id=format!("known-{}",self.store.preferences.ai_provider);
                    if self.social_panels.iter().any(|p|p.id==id){self.open_social(&id);}else{self.active_social=Some("known".into());}
                }
            },
            "known-provider"=>{
                if self.incognito||!self.store.preferences.ai_enabled{return true;}
                let provider=value.as_str().unwrap_or("");let id=format!("known-{provider}");
                if self.known_shortcut(&id).is_some(){self.store.preferences.ai_provider=provider.into();self.save("preferences",&self.store.preferences);self.open_social(&id);}
            },
            "known-attach"=>self.capture_known_context(),
            "known-clear"=>{self.known_generation+=1;self.known_pending=false;self.known_context=None;},
            "known-copy"=>{
                if self.incognito||!self.store.preferences.ai_enabled||!self.store.preferences.ai_page_context||self.known_context.is_none(){return true;}
                if let Some(text)=value.as_str().filter(|t|!t.trim().is_empty()&&t.len()<=60000){
                    let message=match clipboard(&self.chrome,text){Ok(())=>"Skopiowano. Wklej tekst do czatu.",Err(_)=>"Nie udało się skopiować. Użyj Ctrl+C."};
                    self.known_feedback=Some(message.into());
                }
            },
            "pip"=>{
                if !self.store.preferences.picture_in_picture{self.notice("Włącz Obraz w obrazie w ustawieniach kart.");return true;}
                if let Some(view)=self.active_tab().and_then(|t|t.view.as_ref()){
                    let p=self.proxy.clone();
                    let _=view.evaluate_script_with_callback("window.__orbitPageTools?.offerPip()||false",move|s|{if s!="true"{let _=p.send_event(Event::Shortcut("pip-unavailable".into()));}});
                }
            },
            "pip-unavailable"=>self.notice("Nie znaleziono filmu. Uruchom wideo na stronie, a następnie użyj jego przycisku Obraz w obrazie."),
            _=>return false,
        }
        self.layout();
        self.broadcast();
        true
    }
}

pub(crate) fn clipboard(view: &WebView, text: &str) -> Result<(), ()> {
    use windows::Win32::{
        Foundation::{GlobalFree, HANDLE, HWND},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
        },
    };
    let data = text.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2).map_err(|_| ())?;
        let target = GlobalLock(mem);
        if target.is_null() {
            let _ = GlobalFree(Some(mem));
            return Err(());
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), target.cast::<u16>(), data.len());
        let _ = GlobalUnlock(mem);
        let mut owner = HWND::default();
        if view.controller().ParentWindow(&mut owner).is_err() || owner.0.is_null() {
            let _ = GlobalFree(Some(mem));
            return Err(());
        }
        if OpenClipboard(Some(owner)).is_err() {
            let _ = GlobalFree(Some(mem));
            return Err(());
        }
        let result = EmptyClipboard().and_then(|_| SetClipboardData(13, Some(HANDLE(mem.0))));
        let _ = CloseClipboard();
        if result.is_err() {
            let _ = GlobalFree(Some(mem));
            return Err(());
        }
        Ok(())
    }
}
