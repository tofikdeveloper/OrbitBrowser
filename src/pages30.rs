//! Orbit 0.29 — the native Orbit pages, described as data for `page30`.
//! Each page reads the same state its web version read and sends the same
//! actions, so the browser's logic stays where it was.

use crate::page30::{Act, Btn, Card, Def, Field, Icon, Page, Row, Style, Ui};
use serde_json::{Value, json};
use std::collections::HashMap;
use windows::{Win32::Globalization::GetDateFormatEx, core::PCWSTR};

pub fn find(route: &str) -> Option<&'static Def> {
    PAGES.iter().find(|d| d.route == route)
}

static PAGES: &[Def] = &[
    Def { route: "screen-time", drawer: false, build: screen_time, submit: screen_time_submit, opened: None, closing: None },
    Def { route: "stats", drawer: false, build: stats, submit: crate::page30::no_forms, opened: None, closing: None },
    Def { route: "notes", drawer: true, build: notes, submit: notes_submit, opened: None, closing: None },
    Def { route: "highlights", drawer: true, build: highlights, submit: crate::page30::no_forms, opened: None, closing: None },
    Def { route: "achievements", drawer: false, build: achievements, submit: crate::page30::no_forms, opened: None, closing: None },
    Def { route: "updates", drawer: false, build: updates, submit: crate::page30::no_forms, opened: None, closing: None },
    Def { route: "wrapped", drawer: false, build: wrapped, submit: crate::page30::no_forms, opened: None, closing: None },
    Def { route: "emails", drawer: false, build: emails, submit: emails_submit, opened: None, closing: None },
    Def { route: "passwords", drawer: false, build: passwords, submit: passwords_submit, opened: None, closing: None },
    Def { route: "autofill", drawer: false, build: autofill, submit: autofill_submit, opened: None, closing: None },
    Def { route: "phone", drawer: false, build: phone, submit: crate::page30::no_forms, opened: Some("phone26-open"), closing: None },
    Def { route: "profiles", drawer: false, build: profiles, submit: profiles_submit, opened: None, closing: None },
    Def { route: "about", drawer: false, build: about, submit: crate::page30::no_forms, opened: None, closing: None },
    Def { route: "urls", drawer: false, build: urls, submit: crate::page30::no_forms, opened: None, closing: None },
    Def { route: "tools", drawer: false, build: tools, submit: tools_submit, opened: None, closing: None },
    Def { route: "import", drawer: false, build: import, submit: crate::page30::no_forms, opened: None, closing: None },
    Def { route: "control", drawer: true, build: control, submit: control_submit, opened: None, closing: None },
    Def { route: "translate", drawer: false, build: translate, submit: translate_submit, opened: None, closing: None },
    Def { route: "mixer", drawer: false, build: mixer, submit: crate::page30::no_forms, opened: None, closing: None },
    Def { route: "appearance", drawer: false, build: appearance, submit: appearance_submit, opened: None, closing: None },
    Def { route: "bookmark-menu", drawer: false, build: bookmark_menu, submit: bookmark_menu_submit, opened: None, closing: None },
    Def { route: "devkit", drawer: false, build: devkit, submit: crate::page30::no_forms, opened: None, closing: None },
    Def { route: "error29", drawer: false, build: error_page, submit: crate::page30::no_forms, opened: None, closing: Some(error_closing) },
    Def { route: "autofill-pick", drawer: false, build: autofill_pick, submit: crate::page30::no_forms, opened: None, closing: None },
    Def { route: "tab-search", drawer: false, build: tab_search, submit: crate::page30::no_forms, opened: None, closing: None },
    Def { route: "permission23", drawer: false, build: site_permission, submit: crate::page30::no_forms, opened: None, closing: Some(permission_closing) },
    Def { route: "prompt25", drawer: false, build: prompt, submit: prompt_submit, opened: None, closing: Some(prompt_closing) },
    Def { route: "split-picker", drawer: false, build: split_picker, submit: crate::page30::no_forms, opened: None, closing: None },
    Def { route: "group-edit", drawer: false, build: group_edit, submit: group_submit, opened: None, closing: None },
    Def { route: "extensions", drawer: false, build: extensions, submit: extensions_submit, opened: None, closing: None },
];

/* ----------------------------------------------------------------- helpers */

/// "<1 min", "45 min", "2 h 5 min" (as the web pages count).
pub fn minutes(secs: f64) -> String {
    if secs > 0.0 && secs < 60.0 {
        return "<1 min".into();
    }
    let m = (secs / 60.0).round() as i64;
    if m < 60 { format!("{m} min") } else { format!("{} h {} min", m / 60, m % 60) }
}

/// Days since 1970-01-01 for a "YYYY-MM-DD" date.
pub fn day_number(day: &str) -> Option<i64> {
    let mut p = day.split('-').map(|s| s.parse::<i64>().ok());
    let (y, m, d) = (p.next()??, p.next()??, p.next()??);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// "YYYY-MM-DD" for a day number.
pub fn day_text(n: i64) -> String {
    let z = n + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

/// A date in the interface language with a Windows pattern ("ddd", "d MMMM").
pub fn date_as(lang: &str, ms: i64, pattern: &str) -> String {
    let Some(st) = crate::history30::local(ms) else { return String::new() };
    let name: Vec<u16> = crate::history30::locale(lang).encode_utf16().chain([0]).collect();
    let format: Vec<u16> = pattern.encode_utf16().chain([0]).collect();
    let mut buf = [0u16; 128];
    let n = unsafe { GetDateFormatEx(PCWSTR(name.as_ptr()), Default::default(), Some(&st), PCWSTR(format.as_ptr()), Some(&mut buf), None) };
    String::from_utf16_lossy(&buf[..(n.max(1) - 1) as usize])
}

fn sum(hosts: &Value) -> f64 {
    hosts.as_object().map(|m| m.values().filter_map(Value::as_f64).sum()).unwrap_or(0.0)
}

fn card(title: Option<String>, hint: Option<String>, rows: Vec<Row>) -> Card {
    Card { title, hint, rows, half: false }
}

/* ------------------------------------------------------------- screen time */

fn screen_time(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let data = &s["x20"]["screenTime"];
    let days = data["days"].as_array().cloned().unwrap_or_default();
    let today = data["today"].as_str().unwrap_or("").to_string();
    let hosts_of = |day: &str| days.iter().find(|d| d["day"] == day).map(|d| d["hosts"].clone()).unwrap_or(json!({}));
    let today_hosts = hosts_of(&today);
    let total = sum(&today_hosts);
    let mut week = Vec::new();
    if let Some(n) = day_number(&today) {
        for i in (0..7).rev() {
            let day = day_text(n - i);
            let ms = ((n - i) * 86_400 + 12 * 3600) * 1000;
            week.push((date_as(&ui.lang, ms, "ddd"), sum(&hosts_of(&day))));
        }
    }
    let avg = week.iter().map(|(_, v)| v).sum::<f64>() / 7.0;
    let max = week.iter().map(|(_, v)| *v).fold(1800.0, f64::max);
    let limits = data["limits"].as_object().cloned().unwrap_or_default();

    let mut top: Vec<(String, f64)> = today_hosts.as_object().into_iter().flatten().map(|(h, v)| (h.clone(), v.as_f64().unwrap_or(0.0))).collect();
    top.sort_by(|a, b| b.1.total_cmp(&a.1));
    top.truncate(12);
    let most = top.first().map(|x| x.1).unwrap_or(1.0).max(1.0);
    let mut host_rows: Vec<Row> = top
        .iter()
        .map(|(h, secs)| {
            let limit = limits.get(h).and_then(Value::as_f64);
            let value = match limit {
                Some(l) => format!("{} / {}", minutes(*secs), minutes(l * 60.0)),
                None => minutes(*secs),
            };
            Row::Entry {
                icon: Icon::Site(format!("https://{h}/")),
                title: h.clone(),
                sub: String::new(),
                meter: Some(((secs / most) as f32, limit.is_some_and(|l| *secs >= l * 60.0))),
                value,
                buttons: vec![Btn::new(t(if limit.is_some() { "Zmień limit" } else { "Ustaw limit" }), Style::Text, Act::Fill("host".into(), h.clone()))],
                open: None,
            }
        })
        .collect();
    if host_rows.is_empty() {
        host_rows.push(Row::Empty(t("Dzisiaj nie odwiedzono jeszcze żadnej strony.")));
    }
    let mut limit_rows = vec![Row::Form {
        id: "limit".into(),
        fields: vec![
            Field::Text { id: "host".into(), placeholder: t("np. youtube.com"), value: String::new(), grow: 1.0, secret: false },
            Field::Choice {
                id: "minutes".into(),
                options: [("15", "15 min"), ("30", "30 min"), ("45", "45 min"), ("60", "1 h"), ("90", "1 h 30 min"), ("120", "2 h"), ("180", "3 h")].iter().map(|(v, l)| (v.to_string(), l.to_string())).collect(),
                selected: "30".into(),
            },
        ],
        submit: Btn::new(t("Ustaw limit"), Style::Primary, Act::Submit("limit".into())),
        error: None,
    }];
    let mut sorted: Vec<_> = limits.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    for (h, m) in sorted {
        let m = m.as_f64().unwrap_or(0.0);
        let used = today_hosts[h.as_str()].as_f64().unwrap_or(0.0);
        let left = (m * 60.0 - used).max(0.0);
        let info = format!("{} · {}", minutes(m * 60.0), if left > 0.0 { format!("{} {}", t("zostało"), minutes(left)) } else { t("wykorzystany") });
        limit_rows.push(Row::Entry {
            icon: Icon::Site(format!("https://{h}/")),
            title: h.clone(),
            sub: String::new(),
            meter: None,
            value: info,
            buttons: vec![Btn::new(t("Usuń limit"), Style::Icon, Act::Send("time-limit".into(), json!({"host": h, "minutes": 0}))).icon("close")],
            open: None,
        });
    }
    Page {
        title: t("Czas na stronach"),
        lead: t("Ile czasu spędzasz na stronach i dzienne limity."),
        actions: vec![Btn::new(t("Wyczyść dane"), Style::Secondary, Act::Send("time-reset".into(), Value::Null)).icon("trash").ask(t("Usunąć zapisany czas na stronach?"))],
        cards: vec![
            Card { title: None, hint: None, rows: vec![Row::Big { value: minutes(total), caption: format!("{} {} {}", t("Średnio"), minutes(avg), t("dziennie")) }], half: true }
                .titled(t("Dzisiaj")),
            Card { title: Some(t("Ostatnie 7 dni")), hint: None, rows: vec![Row::Bars(week.iter().map(|(d, v)| (d.clone(), (*v / max) as f32, minutes(*v))).collect())], half: true },
            card(Some(t("Najczęściej dzisiaj")), None, host_rows),
            card(Some(t("Dzienne limity")), Some(t("Po wyczerpaniu limitu strona zostanie zasłonięta. Możesz dodać 5 minut albo zamknąć kartę.")), limit_rows),
        ],
    }
}

fn screen_time_submit(form: &str, v: &HashMap<String, String>, _: &Value) -> Result<(String, Value), String> {
    match form {
        "limit" => {
            let host = v.get("host").map(|h| h.trim().to_string()).unwrap_or_default();
            if host.is_empty() {
                return Err(String::new());
            }
            let minutes: u32 = v.get("minutes").and_then(|m| m.parse().ok()).unwrap_or(30);
            Ok(("time-limit".into(), json!({"host": host, "minutes": minutes})))
        }
        _ => Err(String::new()),
    }
}

/* --------------------------------------------------------- protection stats */

fn stats(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let x = &s["x18"]["stats"];
    let n = |v: &Value| crate::newtab30::number(&ui.lang, v.as_f64().unwrap_or(0.0).round() as i64);
    let days = x["days"].as_array().cloned().unwrap_or_default();
    let max = days.iter().map(|d| d["ads"].as_f64().unwrap_or(0.0) + d["trackers"].as_f64().unwrap_or(0.0)).fold(1.0, f64::max);
    let bars = days
        .iter()
        .map(|d| {
            let total = d["ads"].as_f64().unwrap_or(0.0) + d["trackers"].as_f64().unwrap_or(0.0);
            let label = day_number(d["day"].as_str().unwrap_or(""))
                .map(|k| date_as(&ui.lang, (k * 86_400 + 12 * 3600) * 1000, "ddd").chars().take(2).collect::<String>())
                .unwrap_or_default();
            (label, (total / max) as f32, n(&json!(total)))
        })
        .collect();
    let top = x["top"].as_array().cloned().unwrap_or_default();
    let best = top.iter().filter_map(|r| r["count"].as_f64()).fold(1.0, f64::max);
    let mut top_rows: Vec<Row> = top
        .iter()
        .map(|r| {
            let d = r["domain"].as_str().unwrap_or("").to_string();
            Row::Entry {
                icon: Icon::Site(format!("https://{d}/")),
                title: d,
                sub: String::new(),
                meter: Some(((r["count"].as_f64().unwrap_or(0.0) / best) as f32, false)),
                value: n(&r["count"]),
                buttons: Vec::new(),
                open: None,
            }
        })
        .collect();
    if top_rows.is_empty() {
        top_rows.push(Row::Empty(t("Jeszcze nic nie zablokowano.")));
    }
    let saved = format!("≈ {} MB · ≈ {} min", n(&x["savedMiB"]), n(&json!((x["savedSeconds"].as_f64().unwrap_or(0.0) / 60.0).round())));
    Page {
        title: t("Statystyki ochrony"),
        lead: t("Zablokowane reklamy i trackery w tym profilu."),
        actions: vec![Btn::new(t("Wyzeruj statystyki"), Style::Secondary, Act::Send("stats-reset".into(), Value::Null)).ask(t("Wyzeruj statystyki") + "?")],
        cards: vec![
            card(
                None,
                None,
                vec![
                    Row::Numbers(vec![(n(&x["today"]), t("Dzisiaj")), (n(&x["week"]), t("7 dni")), (n(&x["month"]), t("30 dni")), (n(&x["all"]), t("Łącznie"))]),
                    Row::Text { text: format!("{}: {} · {}: {}", t("Reklamy"), n(&x["adsAll"]), t("Trackery"), n(&x["trackersAll"])), muted: true },
                ],
            ),
            card(Some(t("Ostatnie 14 dni")), None, vec![Row::Bars(bars)]),
            Card { title: Some(t("Najczęściej blokowane domeny")), hint: None, rows: top_rows, half: true },
            Card {
                title: Some(t("Oszczędności")),
                hint: None,
                rows: vec![
                    Row::Big { value: saved, caption: String::new() },
                    Row::Text { text: t("Szacunek: ok. 30 KB i 50 ms na każde zablokowane żądanie. Rzeczywiste wartości zależą od witryn."), muted: true },
                ],
                half: true,
            },
        ],
    }
}

/* ------------------------------------------------------------------- notes */

fn host_of(url: &str) -> String {
    url::Url::parse(url).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())).unwrap_or_default()
}

fn note_title(n: &Value, ui: &Ui) -> String {
    let title = n["title"].as_str().unwrap_or("").trim();
    if !title.is_empty() {
        return title.to_string();
    }
    n["text"].as_str().unwrap_or("").lines().map(str::trim).find(|l| !l.is_empty()).map(str::to_string).unwrap_or_else(|| ui.t("Bez tytułu"))
}

fn note_preview(n: &Value) -> String {
    let mut lines: Vec<&str> = n["text"].as_str().unwrap_or("").lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if n["title"].as_str().unwrap_or("").trim().is_empty() && !lines.is_empty() {
        lines.remove(0);
    }
    lines.join(" · ")
}

/// "14:05" today, "3 lis" this year, "3 lis 2025" before.
pub fn when(lang: &str, ms: i64) -> String {
    let now = crate::newtab30::now_ms();
    let (day, today) = (date_as(lang, ms, "yyyy-MM-dd"), date_as(lang, now, "yyyy-MM-dd"));
    if day == today {
        crate::newtab30::clock_text(lang, ms)
    } else if day.get(..4) == today.get(..4) {
        date_as(lang, ms, "d MMM")
    } else {
        date_as(lang, ms, "d MMM yyyy")
    }
}

/// The note a view shows: "note:<id>", or "new:<ms>" for the one just made.
fn open_note<'a>(list: &'a [Value], view: &str) -> Option<&'a Value> {
    if let Some(id) = view.strip_prefix("note:") {
        return list.iter().find(|n| n["id"] == id);
    }
    let since: i64 = view.strip_prefix("new:")?.parse().ok()?;
    list.iter().filter(|n| n["created"].as_i64().unwrap_or(0) >= since - 2000).max_by_key(|n| n["created"].as_i64().unwrap_or(0))
}

fn notes(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let list = s["x18"]["notes"].as_array().cloned().unwrap_or_default();
    let now = crate::newtab30::now_ms();
    let create = |with_page: bool| Act::Many(vec![Act::Send("notes-save".into(), json!({"title": "", "text": "", "withPage": with_page})), Act::View(format!("new:{now}"))]);
    if let Some(n) = open_note(&list, &ui.view) {
        let id = n["id"].as_str().unwrap_or("").to_string();
        let (tk, xk) = (format!("title:{id}"), format!("text:{id}"));
        let title = ui.value(&tk).map(str::to_string).unwrap_or_else(|| n["title"].as_str().unwrap_or("").to_string());
        let text = ui.value(&xk).map(str::to_string).unwrap_or_else(|| n["text"].as_str().unwrap_or("").to_string());
        let page = n["page"]["url"].as_str().map(str::to_string);
        let empty = title.trim().is_empty() && text.trim().is_empty() && page.is_none();
        let back = if empty { Act::Many(vec![Act::Send("notes-delete".into(), json!(id)), Act::View(String::new())]) } else { Act::Many(vec![Act::Areas(Value::Null), Act::View(String::new())]) };
        let pinned = n["pinned"] == true;
        let copy = if title.trim().is_empty() { text.clone() } else { format!("{}\n\n{}", title.trim(), text) };
        let mut rows = vec![
            Row::Buttons(vec![
                Btn::new(t("Wróć do listy"), Style::Secondary, back).icon("back"),
                Btn::new(t(if pinned { "Odepnij" } else { "Przypnij na górze" }), Style::Icon, Act::Send("notes-pin".into(), json!(id))).icon("pin"),
                Btn::new(t("Kopiuj treść"), Style::Icon, Act::Copy(copy)).icon("copy"),
                Btn::new(t("Usuń notatkę"), Style::Icon, Act::Many(vec![Act::Send("notes-delete".into(), json!(id)), Act::View(String::new())])).icon("trash").ask(t("Usunąć notatkę?")),
            ]),
            Row::Area { id: tk, placeholder: t("Tytuł"), value: n["title"].as_str().unwrap_or("").to_string(), lines: 1 },
        ];
        if let Some(url) = &page {
            rows.push(Row::Entry {
                icon: Icon::Site(url.clone()),
                title: n["page"]["title"].as_str().filter(|x| !x.is_empty()).map(str::to_string).unwrap_or_else(|| host_of(url)),
                sub: host_of(url),
                meter: None,
                value: String::new(),
                buttons: vec![Btn::new(t("Odłącz stronę"), Style::Icon, Act::Areas(json!({"unlink": true}))).icon("close")],
                open: Some(Act::Open(url.clone())),
            });
        }
        rows.push(Row::Area { id: xk, placeholder: t("Zacznij pisać…"), value: n["text"].as_str().unwrap_or("").to_string(), lines: 14 });
        let mut foot = vec![Row::Text { text: format!("{}: {}", t("Znaki"), crate::newtab30::number(&ui.lang, text.trim().chars().count() as i64)), muted: true }];
        if page.is_none() {
            foot.push(Row::Buttons(vec![Btn::new(t("Dołącz bieżącą stronę"), Style::Text, Act::Areas(json!({"withPage": true}))).icon("globe")]));
        }
        rows.extend(foot);
        return Page { title: t("Notatki"), lead: String::new(), actions: Vec::new(), cards: vec![card(None, None, rows)] };
    }
    let q = ui.value("q").unwrap_or("").trim().to_lowercase();
    let mut sorted = list.clone();
    sorted.sort_by_key(|n| (n["pinned"] != true, -n["updated"].as_i64().unwrap_or(0)));
    let shown: Vec<&Value> = sorted
        .iter()
        .filter(|n| q.is_empty() || format!("{} {} {}", n["title"].as_str().unwrap_or(""), n["text"].as_str().unwrap_or(""), n["page"]["url"].as_str().unwrap_or("")).to_lowercase().contains(&q))
        .collect();
    let mut rows = vec![Row::Search { id: "q".into(), placeholder: t("Szukaj w notatkach") }];
    if list.is_empty() {
        rows.push(Row::Empty(t("Brak notatek")));
        rows.push(Row::Text { text: t("Notatki są zapisywane tylko na tym komputerze."), muted: true });
    } else if shown.is_empty() {
        rows.push(Row::Empty(t("Nic nie znaleziono.")));
    }
    for n in shown {
        let mut sub = note_preview(n);
        if let Some(url) = n["page"]["url"].as_str() {
            sub = if sub.is_empty() { host_of(url) } else { format!("{sub} · {}", host_of(url)) };
        }
        rows.push(Row::Entry {
            icon: if n["pinned"] == true { Icon::Symbol("pin") } else { Icon::Symbol("note") },
            title: note_title(n, ui),
            sub,
            meter: None,
            value: when(&ui.lang, n["updated"].as_i64().or(n["created"].as_i64()).unwrap_or(now)),
            buttons: Vec::new(),
            open: Some(Act::View(format!("note:{}", n["id"].as_str().unwrap_or("")))),
        });
    }
    Page {
        title: if list.is_empty() { t("Notatki") } else { format!("{} · {}", t("Notatki"), list.len()) },
        lead: String::new(),
        actions: vec![Btn::new(t("Nowa notatka z bieżącą stroną"), Style::Icon, create(true)).icon("globe"), Btn::new(t("Nowa"), Style::Primary, create(false)).icon("plus")],
        cards: vec![card(None, None, rows)],
    }
}

fn notes_submit(form: &str, v: &HashMap<String, String>, _: &Value) -> Result<(String, Value), String> {
    if form != "areas" {
        return Err(String::new());
    }
    let id = v.keys().find_map(|k| k.strip_prefix("text:").or_else(|| k.strip_prefix("title:"))).ok_or_else(String::new)?.to_string();
    let title = v.get(&format!("title:{id}")).cloned().unwrap_or_default();
    let text = v.get(&format!("text:{id}")).cloned().unwrap_or_default();
    Ok(("notes-save".into(), json!({"id": id, "title": title, "text": text})))
}

/* -------------------------------------------------------------- highlights */

fn highlights(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let list = s["x28"]["highlights"].as_array().cloned().unwrap_or_default();
    let mut rows = vec![Row::Search { id: "q".into(), placeholder: t("Szukaj w zakreśleniach") }];
    let mut cards = Vec::new();
    if list.is_empty() {
        rows.push(Row::Empty(t("Brak zakreśleń")));
        rows.push(Row::Text { text: t("Zaznacz tekst na dowolnej stronie i wybierz kolor, aby go zakreślić. Zakreślenie wróci, gdy otworzysz stronę ponownie."), muted: true });
    }
    let q = ui.value("q").unwrap_or("").trim().to_lowercase();
    let items: Vec<&Value> = list
        .iter()
        .filter(|h| q.is_empty() || ["text", "title", "host"].iter().any(|k| h[*k].as_str().unwrap_or("").to_lowercase().contains(&q)))
        .collect();
    if !list.is_empty() && items.is_empty() {
        rows.push(Row::Empty(t("Nic nie znaleziono.")));
    }
    cards.push(card(None, None, rows));
    // one card per page, in the order they were made
    let mut pages: Vec<(String, Vec<&Value>)> = Vec::new();
    for h in items {
        let url = h["url"].as_str().unwrap_or("").to_string();
        match pages.iter_mut().find(|(u, _)| *u == url) {
            Some((_, marks)) => marks.push(h),
            None => pages.push((url, vec![h])),
        }
    }
    for (url, marks) in pages {
        let first = marks[0];
        let mut rows = vec![Row::Entry {
            icon: Icon::Site(url.clone()),
            title: first["title"].as_str().filter(|x| !x.is_empty()).or(first["host"].as_str()).unwrap_or("").to_string(),
            sub: first["host"].as_str().unwrap_or("").to_string(),
            meter: None,
            value: String::new(),
            buttons: Vec::new(),
            open: Some(Act::Send("highlight28-open".into(), json!(url))),
        }];
        for h in marks {
            let text = h["text"].as_str().unwrap_or("").to_string();
            rows.push(Row::Entry {
                icon: Icon::Glyph("“".into()),
                title: text.clone(),
                sub: date_as(&ui.lang, h["at"].as_i64().unwrap_or(0), "d MMM yyyy"),
                meter: None,
                value: String::new(),
                buttons: vec![
                    Btn::new(t("Kopiuj"), Style::Icon, Act::Copy(text)).icon("copy"),
                    Btn::new(t("Usuń zakreślenie"), Style::Icon, Act::Send("highlight28-delete".into(), h["id"].clone())).icon("trash"),
                ],
                open: None,
            });
        }
        cards.push(card(None, None, rows));
    }
    Page { title: format!("{} · {}", t("Zakreślenia"), list.len()), lead: String::new(), actions: Vec::new(), cards }
}

/* ------------------------------------------------------------ achievements */

/// (name, what to do) of an achievement, in Polish (translated by `Ui::t`).
pub fn achievement(id: &str) -> (&'static str, &'static str) {
    match id {
        "shield100" => ("Pierwsza tarcza", "Orbit zablokował 100 reklam i trackerów."),
        "shield1k" => ("Twierdza", "Orbit zablokował 1000 reklam i trackerów."),
        "shield10k" => ("Niezniszczalny", "Orbit zablokował 10 000 reklam i trackerów."),
        "tabs100" => ("Żongler kart", "Otwórz 100 kart."),
        "tabs1k" => ("Władca kart", "Otwórz 1000 kart."),
        "explorer" => ("Odkrywca", "Odwiedź 100 różnych stron."),
        "collector" => ("Kolekcjoner", "Zapisz 50 zakładek."),
        "highlight1" => ("Pierwsza kreska", "Zakreśl tekst na dowolnej stronie."),
        "highlight50" => ("Mól książkowy", "Zakreśl 50 fragmentów."),
        "answer1" => ("Kalkulator w kieszeni", "Skopiuj szybką odpowiedź z paska adresu."),
        "answer50" => ("Mózg operacji", "Skopiuj 50 szybkich odpowiedzi."),
        "dj" => ("DJ", "Zmień głośność karty w mikserze."),
        "clean" => ("Czysta strona", "Odwiedź stronę z oceną prywatności A."),
        "pilot" => ("Pilot", "Zdobądź 100 punktów w Orbit Runner."),
        "ace" => ("As przestworzy", "Zdobądź 500 punktów w Orbit Runner."),
        "owl" => ("Nocny marek", "Przeglądaj sieć między północą a 4:00."),
        "streak7" => ("Stały bywalec", "Używaj Orbit przez 7 dni z rzędu."),
        "balance" => ("Tydzień w równowadze", "Spędź w sieci mniej niż 3 godziny dziennie przez 7 dni z rzędu."),
        _ => ("", ""),
    }
}

fn achievements(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let a = &s["x28"]["achievements"];
    let n = |v: &Value| crate::newtab30::number(&ui.lang, v.as_f64().unwrap_or(0.0).round() as i64);
    let mut items = a["items"].as_array().cloned().unwrap_or_default();
    let part = |it: &Value| it["value"].as_f64().unwrap_or(0.0) / it["goal"].as_f64().unwrap_or(1.0).max(1.0);
    items.sort_by(|p, q| (!q["at"].is_null()).cmp(&!p["at"].is_null()).then(part(q).total_cmp(&part(p))));
    let rows = items
        .iter()
        .map(|it| {
            let id = it["id"].as_str().unwrap_or("");
            let (name, about) = achievement(id);
            let won = !it["at"].is_null();
            Row::Entry {
                icon: Icon::Glyph(it["emoji"].as_str().unwrap_or("🏅").to_string()),
                title: if name.is_empty() { id.to_string() } else { t(name) },
                sub: t(about),
                meter: (!won).then(|| (part(it).min(1.0) as f32, false)),
                value: if won { format!("{} {}", t("Zdobyte"), date_as(&ui.lang, it["at"].as_i64().unwrap_or(0), "d MMMM yyyy")) } else { format!("{} / {}", n(&it["value"]), n(&it["goal"])) },
                buttons: Vec::new(),
                open: None,
            }
        })
        .collect();
    let unlocked = a["unlocked"].as_u64().unwrap_or(0);
    let total = a["total"].as_u64().unwrap_or(0).max(1);
    Page {
        title: t("Osiągnięcia"),
        lead: t("Odznaki za to, jak korzystasz z Orbit. Wszystko liczy się tylko na tym komputerze."),
        actions: Vec::new(),
        cards: vec![
            card(None, None, vec![Row::Big { value: format!("{unlocked} / {total}"), caption: format!("{}%", unlocked * 100 / total) }]),
            card(None, None, rows),
        ],
    }
}

/* ----------------------------------------------------------------- updates */

/// The release notes the web page carries: [(version, title, [lines])].
pub fn release_history() -> Vec<(String, String, Vec<String>)> {
    let src = include_str!("../ui/experience16-internal.js");
    let Some(start) = src.find("const history=").map(|i| i + "const history=".len()) else { return Vec::new() };
    let Ok(list) = serde_json::from_str::<Value>(&js_literal(&src[start..])) else { return Vec::new() };
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            Some((
                r[0].as_str()?.to_string(),
                r[1].as_str()?.to_string(),
                r[2].as_array()?.iter().filter_map(|l| l.as_str().map(str::to_string)).collect(),
            ))
        })
        .collect()
}

/// The JS array literal at the start of `src` as JSON ('…' strings become "…").
fn js_literal(src: &str) -> String {
    let mut out = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut chars = src.chars();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == '\\' {
                    let n = chars.next().unwrap_or(' ');
                    if n == '\'' { out.push('\''); } else { out.push('\\'); out.push(n); }
                } else if c == q {
                    out.push('"');
                    quote = None;
                } else if c == '"' {
                    out.push_str("\\\"");
                } else {
                    out.push(c);
                }
            }
            None => match c {
                '\'' | '"' => {
                    out.push('"');
                    quote = Some(c);
                }
                '[' => {
                    depth += 1;
                    out.push(c);
                }
                ']' => {
                    depth -= 1;
                    out.push(c);
                    if depth == 0 {
                        break;
                    }
                }
                _ => out.push(c),
            },
        }
    }
    out
}

fn updates(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(&format!("@{k}"));
    let u = &s["experience"]["updates"];
    let x = &s["x25"];
    let up = &x["update"];
    let status = u["status"].as_str().unwrap_or("invalid");
    let text = match status {
        "idle" => "Check for the latest published Orbit release.",
        "checking" => "Checking GitHub for updates…",
        "current" => "You have the latest published version.",
        "available" => "A newer Orbit release is available.",
        "unpublished" => "No release has been published on GitHub yet.",
        "limited" => "GitHub is temporarily limiting requests. Try again later.",
        "offline" => "Could not reach GitHub. Check your connection and try again.",
        _ => "The published release information could not be verified.",
    };
    let available = status == "available";
    let up_status = up["status"].as_str().unwrap_or("");
    let busy = matches!(up_status, "downloading" | "ready" | "installing");
    let mut rows = vec![
        Row::Big { value: format!("{} · Windows 64-bit", s["versions"]["orbit"].as_str().unwrap_or("")), caption: t(text) },
    ];
    if let Some(at) = u["checkedAt"].as_i64() {
        rows.push(Row::Text { text: format!("{} {}", date_as(&ui.lang, at, "d MMM yyyy"), crate::newtab30::clock_text(&ui.lang, at)), muted: true });
    }
    let mut buttons = vec![Btn::new(t("Check for updates"), Style::Secondary, Act::Send("updates-check".into(), Value::Null)).enabled(status != "checking")];
    if !u["url"].is_null() {
        buttons.push(Btn::new(t("View release and downloads"), Style::Secondary, Act::Send("updates-open-release".into(), Value::Null)));
    }
    let can_install = available && !u["asset"].is_null() && x["installed"] != false;
    if can_install && !busy {
        buttons.insert(0, Btn::new(ui.t("Pobierz i zainstaluj"), Style::Primary, Act::Send("update25-install".into(), Value::Null)).icon("download"));
    }
    rows.push(Row::Buttons(buttons));
    let note = if up_status == "downloading" {
        let pct = match (x["progress"].as_f64(), x["size"].as_f64()) {
            (Some(p), Some(size)) if size > 0.0 => (p * 100.0 / size).round().min(100.0),
            _ => 0.0,
        };
        rows.push(Row::Entry { icon: Icon::Symbol("download"), title: ui.t("Pobieranie aktualizacji… {p}%").replace("{p}", &pct.to_string()), sub: String::new(), meter: Some(((pct / 100.0) as f32, false)), value: String::new(), buttons: Vec::new(), open: None });
        None
    } else if busy {
        Some(ui.t("Instalowanie — Orbit za chwilę uruchomi się ponownie z nową wersją."))
    } else if up_status == "error" {
        Some(up["error"].as_str().map(str::to_string).unwrap_or_else(|| ui.t("Nie udało się zainstalować aktualizacji.")))
    } else if available && u["asset"].is_null() {
        Some(ui.t("To wydanie nie ma jeszcze instalatora."))
    } else if available && x["installed"] == false {
        Some(ui.t("Ta kopia Orbit nie była instalowana instalatorem — pobierz nową wersję ze strony wydania."))
    } else if available {
        Some(ui.t("Orbit pobierze nową wersję, zainstaluje ją i uruchomi się ponownie."))
    } else {
        None
    };
    if let Some(n) = note {
        rows.push(Row::Text { text: n, muted: false });
    }
    rows.push(Row::Text { text: t("Updates come from the official GitHub repository. Downloads and installation are started by you."), muted: true });
    let history = release_history();
    let open = ui.view.strip_prefix("v:").map(str::to_string).or_else(|| history.first().map(|h| h.0.clone()));
    let mut news = Vec::new();
    for (v, title, lines) in &history {
        let shown = open.as_deref() == Some(v.as_str());
        news.push(Row::Entry {
            icon: Icon::Symbol(if shown { "chevron" } else { "forward" }),
            title: format!("{v} — {title}"),
            sub: String::new(),
            meter: None,
            value: String::new(),
            buttons: Vec::new(),
            open: Some(Act::View(format!("v:{v}"))),
        });
        if shown {
            news.extend(lines.iter().map(|l| Row::Text { text: format!("•  {l}"), muted: false }));
        }
    }
    news.push(Row::Buttons(vec![Btn::new(t("View all releases on GitHub"), Style::Text, Act::Send("updates-repository".into(), Value::Null))]));
    Page {
        title: t("Orbit updates"),
        lead: String::new(),
        actions: Vec::new(),
        cards: vec![
            card(Some(t("Installed version")), None, rows),
            card(Some(t("What’s new")), Some(t("Changes included in this build and previous Orbit versions.")), news),
        ],
    }
}

/* ------------------------------------------------------------ Orbit Wrapped */

/// "0 min", "< 1 min", "45 min", "2 h", "2 h 5 min" (as Wrapped counts).
pub fn dur(secs: f64) -> String {
    let m = (secs / 60.0).round() as i64;
    if m < 1 {
        return if secs > 0.0 { "< 1 min".into() } else { "0 min".into() };
    }
    match (m / 60, m % 60) {
        (0, r) => format!("{r} min"),
        (h, 0) => format!("{h} h"),
        (h, r) => format!("{h} h {r} min"),
    }
}

fn day_ms(day: &str) -> i64 {
    day_number(day).map(|n| (n * 86_400 + 12 * 3600) * 1000).unwrap_or(0)
}

/// When someone browses most: (hour, emoji, name, about).
pub fn persona(hours: &[u32; 24]) -> Option<(usize, &'static str, &'static str, &'static str)> {
    let total: u32 = hours.iter().sum();
    if total == 0 {
        return None;
    }
    let best = (0..24).fold(0, |b, h| if hours[h] > hours[b] { h } else { b });
    let night: u32 = hours[..5].iter().sum::<u32>() + hours[23];
    Some(if night as f64 / total as f64 > 0.25 {
        (best, "🦉", "Nocny marek", "Sporo przeglądasz po północy.")
    } else if best < 10 {
        (best, "🌅", "Ranny ptaszek", "Najwięcej przeglądasz rano.")
    } else if best < 17 {
        (best, "☀️", "Dzienny odkrywca", "Najwięcej przeglądasz w ciągu dnia.")
    } else {
        (best, "🌙", "Wieczorny surfer", "Najwięcej przeglądasz wieczorem.")
    })
}

fn wrapped(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let w = &s["x29"]["wrapped"];
    let lang = ui.lang.clone();
    let n = |v: &Value| crate::newtab30::number(&lang, v.as_f64().unwrap_or(0.0).round() as i64);
    let month = w["period"] == "month";
    let offset = w["offset"].as_i64().unwrap_or(0);
    let from = w["from"].as_str().unwrap_or("");
    let to = w["to"].as_str().unwrap_or("");
    let lead = format!("{} – {}", date_as(&lang, day_ms(from), "d MMMM"), date_as(&lang, day_ms(to), "d MMMM yyyy"));
    let oldest = w["oldest"].as_str();
    let prev_ok = offset < 52 && !oldest.is_some_and(|o| !o.is_empty() && from <= o);
    let actions = vec![
        Btn::new(t(if month { "Poprzedni miesiąc" } else { "Poprzedni tydzień" }), Style::Icon, Act::Send("wrapped29".into(), json!({"offset": offset + 1}))).icon("back").enabled(prev_ok),
        Btn::new(t("Tydzień"), if month { Style::Secondary } else { Style::Primary }, Act::Send("wrapped29".into(), json!({"period": "week"}))),
        Btn::new(t("Miesiąc"), if month { Style::Primary } else { Style::Secondary }, Act::Send("wrapped29".into(), json!({"period": "month"}))),
        Btn::new(t(if month { "Następny miesiąc" } else { "Następny tydzień" }), Style::Icon, Act::Send("wrapped29".into(), json!({"offset": offset - 1}))).icon("forward").enabled(offset > 0),
    ];
    let secs = w["seconds"].as_f64().unwrap_or(0.0);
    let mut cards = Vec::new();
    if secs == 0.0 && w["pages"].as_f64().unwrap_or(0.0) == 0.0 && w["ads"].as_f64().unwrap_or(0.0) == 0.0 && w["trackers"].as_f64().unwrap_or(0.0) == 0.0 {
        cards.push(card(
            Some(t("Jeszcze nic tu nie ma")),
            None,
            vec![Row::Text { text: t("Przeglądaj strony, a Orbit policzy Twój czas, odkryte strony i zablokowane reklamy. Wszystko zostaje na tym komputerze."), muted: true }],
        ));
        return Page { title: "Orbit Wrapped".into(), lead, actions, cards };
    }
    let days = w["days"].as_array().cloned().unwrap_or_default();
    let prev = w["previousSeconds"].as_f64().unwrap_or(0.0);
    let mut caption = format!("{} {} {}", t("Średnio"), dur(secs / days.len().max(1) as f64), t("dziennie"));
    if prev > 0.0 {
        let change = ((secs - prev) / prev * 100.0).round() as i64;
        caption = format!("{}{}% {} · {caption}", if change > 0 { "+" } else { "" }, change, t(if month { "względem poprzednich 30 dni" } else { "względem poprzedniego tygodnia" }));
    }
    cards.push(card(Some(t(if month { "W tym okresie spędziłeś w sieci" } else { "W tym tygodniu spędziłeś w sieci" })), None, vec![Row::Big { value: dur(secs), caption }]));
    cards.push(card(
        None,
        None,
        vec![
            Row::Numbers(vec![(n(&w["pages"]), t("Odwiedzone strony")), (n(&w["newSites"]), t("Nowe odkrycia")), (n(&w["ads"]), t("Zablokowane reklamy")), (format!("≈ {}", dur(w["savedSeconds"].as_f64().unwrap_or(0.0))), t("Zaoszczędzony czas"))]),
            Row::Text {
                text: format!("{} {} · {} {} · {} {} MB {}", n(&w["sites"]), t("różnych witryn"), n(&w["trackers"]), t("trackerów"), t("i"), n(&w["savedMiB"]), t("danych")),
                muted: true,
            },
        ],
    ));
    let top = w["top"].as_array().cloned().unwrap_or_default();
    let score = |x: &Value| x["seconds"].as_f64().filter(|v| *v > 0.0).or(x["visits"].as_f64()).unwrap_or(0.0);
    let max = top.iter().map(score).fold(1.0, f64::max);
    let mut top_rows: Vec<Row> = top
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let host = x["host"].as_str().unwrap_or("").to_string();
            Row::Entry {
                icon: Icon::Site(format!("https://{host}/")),
                title: format!("{}. {host}", i + 1),
                sub: String::new(),
                meter: Some(((score(x) / max) as f32, false)),
                value: if x["seconds"].as_f64().unwrap_or(0.0) > 0.0 { dur(x["seconds"].as_f64().unwrap_or(0.0)) } else { format!("{} {}", n(&x["visits"]), t("wizyt")) },
                buttons: Vec::new(),
                open: None,
            }
        })
        .collect();
    if top_rows.is_empty() {
        top_rows.push(Row::Empty(t("Brak danych o czasie na stronach.")));
    }
    let dmax = days.iter().filter_map(|d| d["seconds"].as_f64()).fold(1.0, f64::max);
    let bars = days
        .iter()
        .map(|d| {
            let day = d["day"].as_str().unwrap_or("");
            (date_as(&lang, day_ms(day), if month { "d" } else { "ddd" }), (d["seconds"].as_f64().unwrap_or(0.0) / dmax) as f32, dur(d["seconds"].as_f64().unwrap_or(0.0)))
        })
        .collect();
    let mut day_rows = vec![Row::Bars(bars)];
    if let Some(b) = w["busiest"].as_object() {
        day_rows.push(Row::Text {
            text: format!("{}: {} · {}", t("Najbardziej aktywny dzień"), date_as(&lang, day_ms(b["day"].as_str().unwrap_or("")), "dddd, d MMMM"), dur(b["seconds"].as_f64().unwrap_or(0.0))),
            muted: true,
        });
    }
    cards.push(Card { title: Some(t("Najczęściej odwiedzane")), hint: None, rows: top_rows, half: true });
    cards.push(Card { title: Some(t("Dzień po dniu")), hint: None, rows: day_rows, half: true });
    let mut hours = [0u32; 24];
    for ms in w["visitTimes"].as_array().into_iter().flatten().filter_map(Value::as_i64) {
        if let Some(st) = crate::history30::local(ms) {
            hours[(st.wHour as usize).min(23)] += 1;
        }
    }
    let hour_rows = match persona(&hours) {
        Some((best, emoji, name, about)) => {
            let hmax = *hours.iter().max().unwrap_or(&1) as f32;
            vec![
                Row::Entry { icon: Icon::Glyph(emoji.into()), title: t(name), sub: format!("{} {} {:02}:00.", t(about), t("Najczęściej około"), best), meter: None, value: String::new(), buttons: Vec::new(), open: None },
                Row::Bars(hours.iter().enumerate().map(|(h, c)| (if h % 6 == 0 { format!("{h:02}") } else { String::new() }, *c as f32 / hmax.max(1.0), c.to_string())).collect()),
            ]
        }
        None => vec![Row::Text { text: t("Za mało odwiedzin, aby to ocenić."), muted: true }],
    };
    let won = w["achievements"].as_array().cloned().unwrap_or_default();
    let mut extra = vec![
        Row::Text { text: format!("🖍️ {}: {}", t("Zakreślenia"), n(&w["highlights"])), muted: false },
        Row::Text { text: format!("🏅 {}: {}", t("Nowe osiągnięcia"), won.len()), muted: false },
    ];
    for a in &won {
        let id = a["id"].as_str().unwrap_or("");
        let (name, _) = achievement(id);
        extra.push(Row::Text { text: format!("{} {}", a["emoji"].as_str().unwrap_or(""), if name.is_empty() { id.to_string() } else { t(name) }), muted: true });
    }
    cards.push(Card { title: Some(t("Twoja pora")), hint: None, rows: hour_rows, half: true });
    cards.push(Card { title: Some(t("A do tego")), hint: None, rows: extra, half: true });
    cards.push(card(None, None, vec![Row::Text { text: t("Wszystko jest liczone lokalnie na tym komputerze. Orbit nigdzie tego nie wysyła. Czas zaoszczędzony to szacunek."), muted: true }]));
    Page { title: "Orbit Wrapped".into(), lead, actions, cards }
}

/* ---------------------------------------------------------- masked e-mails */

fn emails(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let e = &s["x29"]["emails"];
    let short = |ms: &Value| date_as(&ui.lang, ms.as_i64().unwrap_or(0), "d.MM.yyyy");
    let mut base = vec![Row::Form {
        id: "base".into(),
        fields: vec![Field::Text { id: "base".into(), placeholder: e["suggested"].as_str().filter(|x| !x.is_empty()).unwrap_or("jan@gmail.com").to_string(), value: e["base"].as_str().unwrap_or("").to_string(), grow: 1.0, secret: false }],
        submit: Btn::new(t("Zapisz"), Style::Secondary, Act::Submit("base".into())),
        error: None,
    }];
    base.push(Row::Text { text: t("Działa z Gmail, Outlook, iCloud, Proton, Fastmail i Tuta. Adres zostaje w Orbit."), muted: true });
    if e["base"].as_str().unwrap_or("").is_empty()
        && let Some(sug) = e["suggested"].as_str().filter(|x| !x.is_empty())
    {
        base.push(Row::Text { text: format!("{}: {sug}", t("Używany jest adres z autouzupełniania")), muted: true });
    }
    let inboxes = e["inboxes"].as_array().cloned().unwrap_or_default();
    let busy = e["busy"] == true;
    let mut temp = vec![Row::Buttons(vec![Btn::new(t(if busy { "Sprawdzanie…" } else { "Sprawdź pocztę" }), Style::Secondary, Act::Send("emails29-refresh".into(), Value::Null)).enabled(!busy && !inboxes.is_empty())])];
    if let Some(err) = e["error"].as_str() {
        temp.push(Row::Text { text: t(err), muted: false });
    }
    if inboxes.is_empty() {
        temp.push(Row::Empty(t("Nie masz jeszcze adresów jednorazowych.")));
    }
    for b in &inboxes {
        let address = b["address"].as_str().unwrap_or("").to_string();
        temp.push(Row::Entry {
            icon: Icon::Symbol("mail"),
            title: address.clone(),
            sub: format!("{} · {}", b["host"].as_str().unwrap_or(""), short(&b["at"])),
            meter: None,
            value: String::new(),
            buttons: vec![Btn::new(t("Usuń z listy"), Style::Text, Act::Send("emails29-forget".into(), json!(address)))],
            open: None,
        });
        if let Some(msgs) = e["messages"][address.as_str()].as_array() {
            if msgs.is_empty() {
                temp.push(Row::Text { text: t("Brak wiadomości."), muted: true });
            }
            for m in msgs {
                let id = m["id"].as_str().unwrap_or("").to_string();
                let open = ui.view == format!("m:{id}");
                let when = m["at"].as_i64().map(|ms| format!("{} {}", date_as(&ui.lang, ms, "d.MM.yy"), crate::newtab30::clock_text(&ui.lang, ms))).unwrap_or_default();
                temp.push(Row::Entry {
                    icon: Icon::None,
                    title: m["subject"].as_str().filter(|x| !x.is_empty()).map(str::to_string).unwrap_or_else(|| t("(bez tematu)")),
                    sub: format!("{} · {when}", m["name"].as_str().filter(|x| !x.is_empty()).or(m["from"].as_str()).unwrap_or("")),
                    meter: None,
                    value: String::new(),
                    buttons: Vec::new(),
                    open: Some(Act::View(if open { String::new() } else { format!("m:{id}") })),
                });
                if open {
                    temp.push(Row::Text { text: m["text"].as_str().unwrap_or("").to_string(), muted: false });
                }
            }
        }
    }
    let aliases = e["aliases"].as_array().cloned().unwrap_or_default();
    let mut used: Vec<Row> = aliases
        .iter()
        .take(200)
        .map(|a| {
            let address = a["address"].as_str().unwrap_or("").to_string();
            Row::Entry {
                icon: Icon::Symbol("mail"),
                title: address.clone(),
                sub: format!("{} · {} · {}", t(if a["kind"] == "temp" { "jednorazowy" } else { "alias" }), a["host"].as_str().unwrap_or(""), short(&a["at"])),
                meter: None,
                value: String::new(),
                buttons: vec![Btn::new(t("Usuń z listy"), Style::Text, Act::Send("emails29-forget".into(), json!(address)))],
                open: None,
            }
        })
        .collect();
    if used.is_empty() {
        used.push(Row::Empty(t("Tu pojawią się adresy użyte na stronach.")));
    }
    Page {
        title: t("Maskowane e-maile"),
        lead: t("Nie podawaj prawdziwego adresu każdej stronie. Przy rejestracji kliknij ikonę koperty w polu e-mail."),
        actions: Vec::new(),
        cards: vec![
            card(Some(t("Alias Twojego adresu")), Some(t("Orbit dopisze nazwę strony do Twojego adresu, np. jan+allegro@gmail.com. Poczta trafia do Ciebie, a gdy dostaniesz spam, od razu widać, kto przekazał adres dalej.")), base),
            card(Some(t("Adresy jednorazowe")), Some(t("Nowa skrzynka w usłudze mail.tm, niepowiązana z Tobą. Orbit łączy się z mail.tm tylko wtedy, gdy wybierzesz adres jednorazowy albo sprawdzasz tu pocztę.")), temp),
            card(Some(t("Użyte adresy")), None, used),
        ],
    }
}

fn emails_submit(form: &str, v: &HashMap<String, String>, _: &Value) -> Result<(String, Value), String> {
    match form {
        "base" => Ok(("emails29-base".into(), json!(v.get("base").map(|b| b.trim().to_string()).unwrap_or_default()))),
        _ => Err(String::new()),
    }
}

/* --------------------------------------------------------------- passwords */

fn passwords(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let x = &s["x25"];
    let logins = x["logins"].as_array().cloned().unwrap_or_default();
    let q = ui.value("q").unwrap_or("").trim().to_lowercase();
    let top = vec![Row::Switch {
        title: t("Proponuj zapisywanie haseł"),
        sub: t("Po zalogowaniu Orbit zapyta, czy zapamiętać hasło, i uzupełni je następnym razem."),
        on: x["enabled"] != false,
        act: Act::Send("preferences".into(), json!({"savePasswords": x["enabled"] == false})),
    }];
    let mut rows = vec![Row::Search { id: "q".into(), placeholder: t("Szukaj haseł") }];
    if !logins.is_empty() {
        rows.push(Row::Buttons(vec![
            Btn::new(t("Usuń wszystkie"), Style::Secondary, Act::Send("pw25-clear".into(), Value::Null))
                .icon("trash")
                .ask(t("Usunąć wszystkie zapisane hasła? Tego nie można cofnąć.")),
        ]));
    }
    let items: Vec<&Value> = logins
        .iter()
        .filter(|l| q.is_empty() || ["host", "user"].iter().any(|k| l[*k].as_str().unwrap_or("").to_lowercase().contains(&q)))
        .collect();
    let revealed = &x["revealed"];
    for l in &items {
        let id = l["id"].clone();
        let shown = !revealed.is_null() && revealed["id"] == id;
        let key = id.as_str().map(str::to_string).unwrap_or_else(|| id.to_string());
        let editing = ui.view == format!("edit:{key}");
        rows.push(Row::Entry {
            icon: Icon::Site(l["origin"].as_str().unwrap_or("").to_string()),
            title: l["host"].as_str().unwrap_or("").to_string(),
            sub: l["user"].as_str().filter(|u| !u.is_empty()).map(str::to_string).unwrap_or_else(|| t("(bez nazwy użytkownika)")),
            meter: None,
            value: if shown { revealed["text"].as_str().unwrap_or("").to_string() } else { "••••••••".into() },
            buttons: vec![
                Btn::new(t(if shown { "Ukryj hasło" } else { "Pokaż hasło" }), Style::Icon, Act::Send("pw25-reveal".into(), id.clone())).icon(if shown { "eye-off" } else { "eye" }),
                Btn::new(t("Kopiuj hasło"), Style::Icon, Act::Send("pw25-copy".into(), id.clone())).icon("copy"),
                Btn::new(t("Edytuj"), Style::Icon, Act::View(if editing { String::new() } else { format!("edit:{key}") })).icon("edit"),
                Btn::new(t("Usuń"), Style::Icon, Act::Send("pw25-delete".into(), id.clone())).icon("trash").ask(t("Usunąć to hasło?")),
            ],
            open: None,
        });
        if editing {
            rows.push(Row::Form {
                id: format!("edit:{key}"),
                fields: vec![
                    Field::Text { id: format!("user:{key}"), placeholder: t("Nazwa użytkownika"), value: l["user"].as_str().unwrap_or("").to_string(), grow: 1.0, secret: false },
                    Field::Text { id: format!("pass:{key}"), placeholder: t("Nowe hasło (zostaw puste, aby nie zmieniać)"), value: String::new(), grow: 1.4, secret: true },
                ],
                submit: Btn::new(t("Zapisz"), Style::Primary, Act::Submit(format!("edit:{key}"))),
                error: None,
            });
            rows.push(Row::Buttons(vec![Btn::new(t("Anuluj"), Style::Text, Act::View(String::new()))]));
        }
    }
    if items.is_empty() {
        rows.push(Row::Empty(if logins.is_empty() {
            t("Nie masz jeszcze zapisanych haseł. Zaloguj się na stronie, a Orbit zaproponuje zapisanie hasła.")
        } else {
            t("Brak haseł pasujących do wyszukiwania.")
        }));
    }
    let count = if logins.is_empty() { None } else { Some(t("Zapisane: {n}").replace("{n}", &logins.len().to_string())) };
    let mut cards = vec![card(None, None, top), card(count, None, rows)];
    let never = x["never"].as_array().cloned().unwrap_or_default();
    if !never.is_empty() {
        let rows = never
            .iter()
            .map(|o| {
                let origin = o.as_str().unwrap_or("").to_string();
                Row::Entry {
                    icon: Icon::Site(origin.clone()),
                    title: host_of(&origin),
                    sub: String::new(),
                    meter: None,
                    value: String::new(),
                    buttons: vec![Btn::new(t("Usuń z listy"), Style::Text, Act::Send("pw25-delete".into(), json!({"never": origin})))],
                    open: None,
                }
            })
            .collect();
        cards.push(card(Some(t("Nigdy nie zapisuj")), None, rows));
    }
    Page {
        title: t("Hasła"),
        lead: t("Hasła zapisane w Orbit. Są zaszyfrowane Twoim kontem Windows i nie opuszczają tego komputera."),
        actions: Vec::new(),
        cards,
    }
}

fn passwords_submit(form: &str, v: &HashMap<String, String>, s: &Value) -> Result<(String, Value), String> {
    let Some(key) = form.strip_prefix("edit:") else { return Err(String::new()) };
    // the id goes back as the state carried it (number or text)
    let id = s["x25"]["logins"]
        .as_array()
        .and_then(|l| l.iter().find(|l| l["id"].as_str().map(str::to_string).unwrap_or_else(|| l["id"].to_string()) == key))
        .map(|l| l["id"].clone())
        .unwrap_or(json!(key));
    Ok((
        "pw25-edit".into(),
        json!({"id": id, "user": v.get(&format!("user:{key}")).cloned().unwrap_or_default(), "pass": v.get(&format!("pass:{key}")).cloned().unwrap_or_default()}),
    ))
}

/* ---------------------------------------------------------------- autofill */

const AUTOFILL_FIELDS: [(&str, &str); 10] = [
    ("label", "Nazwa profilu"),
    ("name", "Imię i nazwisko"),
    ("email", "E-mail"),
    ("phone", "Telefon"),
    ("company", "Firma"),
    ("street", "Ulica i numer"),
    ("postal", "Kod pocztowy"),
    ("city", "Miasto"),
    ("region", "Województwo / region"),
    ("country", "Kraj"),
];

fn autofill(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let profiles = s["x20"]["profiles"].as_array().cloned().unwrap_or_default();
    let mut cards = vec![card(None, None, vec![Row::Text { text: t("Profile są szyfrowane kluczem Twojego konta Windows. Orbit wypełnia pola dopiero, gdy klikniesz Wypełnij obok pola i wybierzesz profil."), muted: true }])];
    let editing: Option<usize> = ui.view.strip_prefix("edit:").and_then(|i| i.parse().ok()).filter(|i| *i < profiles.len());
    if ui.view == "new" || editing.is_some() {
        let p = editing.map(|i| profiles[i].clone()).unwrap_or(Value::Null);
        let form = ui.view.clone();
        let field = |key: &str, label: &str, grow: f32| Field::Text {
            id: format!("{form}:{key}"),
            placeholder: if key == "label" { format!("{} — {}", t(label), t("np. Dom")) } else { t(label) },
            value: p[key].as_str().unwrap_or("").to_string(),
            grow,
            secret: false,
        };
        let f = |i: usize| field(AUTOFILL_FIELDS[i].0, AUTOFILL_FIELDS[i].1, if i == 5 { 2.0 } else { 1.0 });
        let none = || Btn::new("", Style::Primary, Act::Submit(form.clone()));
        let rows = vec![
            Row::Form { id: form.clone(), fields: vec![f(0), f(1)], submit: none(), error: None },
            Row::Form { id: form.clone(), fields: vec![f(2), f(3), f(4)], submit: none(), error: None },
            Row::Form { id: form.clone(), fields: vec![f(5), f(6)], submit: none(), error: None },
            Row::Form { id: form.clone(), fields: vec![f(7), f(8), f(9)], submit: none(), error: None },
            Row::Buttons(vec![
                Btn::new(t("Zapisz"), Style::Primary, Act::Submit(form.clone())),
                Btn::new(t("Anuluj"), Style::Secondary, Act::View(String::new())),
            ]),
        ];
        cards.push(card(Some(t(if editing.is_some() { "Edytuj profil" } else { "Nowy profil" })), None, rows));
    }
    let mut list: Vec<Row> = profiles
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let name = p["label"].as_str().filter(|x| !x.is_empty()).or(p["name"].as_str().filter(|x| !x.is_empty())).map(str::to_string).unwrap_or_else(|| t("Profil"));
            let place = [p["postal"].as_str().unwrap_or(""), p["city"].as_str().unwrap_or("")].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" ");
            let address = [p["street"].as_str().unwrap_or(""), &place, p["region"].as_str().unwrap_or(""), p["country"].as_str().unwrap_or("")]
                .iter()
                .filter(|x| !x.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join(", ");
            let sub = [p["name"].as_str().unwrap_or(""), p["email"].as_str().unwrap_or(""), p["phone"].as_str().unwrap_or(""), p["company"].as_str().unwrap_or(""), &address]
                .iter()
                .filter(|x| !x.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join(" · ");
            Row::Entry {
                icon: Icon::Glyph(name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()),
                title: name,
                sub,
                meter: None,
                value: String::new(),
                buttons: vec![
                    Btn::new(t("Edytuj"), Style::Icon, Act::View(format!("edit:{i}"))).icon("edit"),
                    Btn::new(t("Usuń"), Style::Icon, Act::Send("autofill-delete".into(), json!(i))).icon("trash").ask(t("Usunąć ten profil?")),
                ],
                open: None,
            }
        })
        .collect();
    if list.is_empty() {
        list.push(Row::Empty(t("Nie masz jeszcze zapisanych profili.")));
    }
    cards.push(card(None, None, list));
    Page {
        title: t("Adresy i autouzupełnianie"),
        lead: t("Zapisz dane, które często wpisujesz w formularzach."),
        actions: vec![Btn::new(t("Dodaj profil"), Style::Primary, Act::View("new".into())).icon("plus")],
        cards,
    }
}

fn autofill_submit(form: &str, v: &HashMap<String, String>, s: &Value) -> Result<(String, Value), String> {
    let mut data = serde_json::Map::new();
    for (key, _) in AUTOFILL_FIELDS {
        data.insert(key.into(), json!(v.get(&format!("{form}:{key}")).map(|x| x.trim().to_string()).unwrap_or_default()));
    }
    if data.values().all(|x| x.as_str().unwrap_or("").is_empty()) {
        return Err(crate::newtab30::t(s["preferences"]["uiLanguage"].as_str().unwrap_or("pl"), "Uzupełnij przynajmniej jedno pole."));
    }
    if let Some(i) = form.strip_prefix("edit:").and_then(|i| i.parse::<u64>().ok()) {
        data.insert("index".into(), json!(i));
    } else if form != "new" {
        return Err(String::new());
    }
    Ok(("autofill-save".into(), Value::Object(data)))
}

/* ------------------------------------------------------------------- phone */

fn ago(ui: &Ui, ms: i64) -> String {
    let secs = ((crate::newtab30::now_ms() - ms) / 1000).max(0);
    if secs < 60 {
        ui.t("przed chwilą")
    } else if secs < 3600 {
        ui.t("{n} min temu").replace("{n}", &((secs + 30) / 60).to_string())
    } else {
        format!("{} {}", date_as(&ui.lang, ms, "d MMM yyyy"), crate::newtab30::clock_text(&ui.lang, ms))
    }
}

fn phone(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let x = &s["x26"];
    let mut rows = Vec::new();
    match x["qr"].as_array() {
        Some(q) => rows.push(Row::Qr(q.iter().filter_map(|r| r.as_str().map(str::to_string)).collect())),
        None => rows.push(Row::Empty(t("Łączenie…"))),
    }
    let status = match x["error"].as_str() {
        Some("network") => t("Ten komputer nie jest połączony z żadną siecią. Połącz go z Wi-Fi lub kablem i otwórz tę stronę ponownie."),
        Some("port") => t("Orbit nie może nasłuchiwać w sieci. Sprawdź zaporę Windows i spróbuj ponownie."),
        _ if x["running"] == true => t("Czeka na telefon pod adresem {a}").replace("{a}", x["address"].as_str().unwrap_or("")),
        _ => t("Łączenie…"),
    };
    let steps = vec![
        Row::Text { text: format!("1.  {}", t("Otwórz Orbit na telefonie.")), muted: false },
        Row::Text { text: format!("2.  {}", t("Wejdź w Menu → Ustawienia → Połącz z komputerem.")), muted: false },
        Row::Text { text: format!("3.  {}", t("Zeskanuj ten kod. Później wystarczy „Synchronizuj teraz”, gdy ta strona jest otwarta.")), muted: false },
        Row::Text { text: status, muted: x["error"].is_null() },
        Row::Text { text: t("Telefon i komputer muszą być w tej samej sieci. Windows może zapytać o dostęp Orbit do sieci prywatnej — zezwól na niego."), muted: true },
        Row::Buttons(vec![
            Btn::new(t("Nowy kod (rozłącz telefon)"), Style::Secondary, Act::Send("phone26-reset".into(), Value::Null)).ask(t("Telefon trzeba będzie połączyć od nowa.")),
        ]),
    ];
    let mut cards = vec![Card { title: None, hint: None, rows, half: true }, Card { title: Some(t("Jak połączyć")), hint: None, rows: steps, half: true }];
    let last = &x["last"];
    if let Some(device) = last["device"].as_str().filter(|d| !d.is_empty()) {
        let summary = t("Ostatnia synchronizacja: {t}. Nowe zakładki w folderze „Telefon”: {a}. Wysłano na telefon — zakładki: {b}, karty: {c}.")
            .replace("{t}", &ago(ui, last["time"].as_i64().unwrap_or(0)))
            .replace("{a}", &last["added"].as_u64().unwrap_or(0).to_string())
            .replace("{b}", &last["sentBookmarks"].as_u64().unwrap_or(0).to_string())
            .replace("{c}", &last["sentTabs"].as_u64().unwrap_or(0).to_string());
        let tabs = last["tabs"].as_array().cloned().unwrap_or_default();
        let mut rows = vec![Row::Text { text: summary, muted: true }];
        if tabs.is_empty() {
            rows.push(Row::Empty(t("Na telefonie nie ma otwartych kart.")));
        } else {
            rows.push(Row::Buttons(vec![Btn::new(t("Otwórz wszystkie"), Style::Secondary, Act::Send("phone26-all".into(), Value::Null))]));
        }
        for tab in tabs {
            let url = tab["url"].as_str().unwrap_or("").to_string();
            rows.push(Row::Entry {
                icon: Icon::Site(url.clone()),
                title: tab["title"].as_str().filter(|x| !x.is_empty()).unwrap_or(&url).to_string(),
                sub: url.clone(),
                meter: None,
                value: String::new(),
                buttons: Vec::new(),
                open: Some(Act::Send("phone26-tab".into(), json!(url))),
            });
        }
        cards.push(card(Some(device.to_string()), None, rows));
    }
    Page {
        title: t("Połącz telefon"),
        lead: t("Zakładki i otwarte karty przechodzą między Orbit na komputerze i Orbit na Androidzie bezpośrednio przez Twoją sieć Wi-Fi, zaszyfrowane, bez żadnego serwera."),
        actions: Vec::new(),
        cards,
    }
}

/* ---------------------------------------------------------------- profiles */

const AVATARS: [(&str, &str); 6] = [("orbit", "Orbita"), ("moon", "Księżyc"), ("star", "Gwiazda"), ("compass", "Kompas"), ("leaf", "Liść"), ("code", "Kod")];
const BROWSER_COLORS: [(&str, &str); 6] = [("neutral", "Grafit"), ("indigo", "Indygo"), ("plum", "Śliwka"), ("forest", "Las"), ("copper", "Miedź"), ("ocean", "Ocean")];

fn profiles(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let p = &s["profiles"];
    let current = p["currentId"].clone();
    let items = p["items"].as_array().cloned().unwrap_or_default();
    let mine = items.iter().find(|i| i["id"] == current).cloned().unwrap_or(Value::Null);
    let new = ui.view == "new";
    let list: Vec<Row> = items
        .iter()
        .map(|i| {
            let here = i["id"] == current;
            let avatar = i["avatar"].as_str().filter(|a| AVATARS.iter().any(|(id, _)| id == a)).unwrap_or("orbit");
            Row::Entry {
                icon: Icon::Symbol(match avatar {
                    "moon" => "moon",
                    "star" => "star",
                    "compass" => "compass",
                    "leaf" => "leaf",
                    "code" => "code",
                    _ => "orbit",
                }),
                title: i["name"].as_str().unwrap_or("").to_string(),
                sub: t(if here { "Ten profil" } else { "Otwórz w osobnym oknie" }),
                meter: None,
                value: String::new(),
                buttons: Vec::new(),
                open: Some(if here { Act::View(String::new()) } else { Act::Send("profile-open".into(), i["id"].clone()) }),
            }
        })
        .collect();
    let mut side = list;
    side.push(Row::Text { text: t("Każdy profil ma własne dane przeglądarki. Otwieramy go w osobnym oknie."), muted: true });
    let form = if new { "new" } else { "edit" };
    let opts = |list: &[(&str, &str)]| list.iter().map(|(id, label)| (id.to_string(), t(label))).collect::<Vec<_>>();
    let pref = &s["preferences"];
    let pick = |key: &str, list: &[(&str, &str)], fallback: &str| -> String {
        let v = if new { fallback } else { key };
        if list.iter().any(|(id, _)| *id == v) { v.to_string() } else { fallback.to_string() }
    };
    let mut rows = vec![Row::Form {
        id: form.into(),
        fields: vec![Field::Text {
            id: format!("{form}:name"),
            placeholder: t("Na przykład: Praca lub Osobisty"),
            value: if new { String::new() } else { mine["name"].as_str().unwrap_or("").to_string() },
            grow: 1.0,
            secret: false,
        }],
        submit: Btn::new("", Style::Primary, Act::Submit(form.into())),
        error: p["error"].as_str().map(str::to_string),
    }];
    let themes = [("light", "Jasny"), ("dark", "Ciemny"), ("system", "Systemowy")];
    rows.push(Row::Select { title: t("Ikona"), sub: String::new(), field: Field::Choice { id: format!("{form}:avatar"), options: opts(&AVATARS), selected: pick(mine["avatar"].as_str().unwrap_or("orbit"), &AVATARS, "orbit") } });
    rows.push(Row::Select { title: t("Motyw"), sub: String::new(), field: Field::Choice { id: format!("{form}:theme"), options: opts(&themes), selected: pick(pref["theme"].as_str().unwrap_or("system"), &themes, "system") } });
    rows.push(Row::Select {
        title: t("Kolor przeglądarki"),
        sub: String::new(),
        field: Field::Choice { id: format!("{form}:color"), options: opts(&BROWSER_COLORS), selected: pick(pref["browserColor"].as_str().unwrap_or("neutral"), &BROWSER_COLORS, "neutral") },
    });
    let mut buttons = vec![Btn::new(t(if new { "Utwórz i otwórz" } else { "Zapisz zmiany" }), Style::Primary, Act::Submit(form.into()))];
    if new {
        buttons.push(Btn::new(t("Anuluj"), Style::Secondary, Act::View(String::new())));
    }
    rows.push(Row::Buttons(buttons));
    Page {
        title: t("Profile"),
        lead: t("Osobne logowania, historia i ustawienia."),
        actions: vec![Btn::new(t("Nowy profil"), Style::Primary, Act::View("new".into())).icon("plus")],
        cards: vec![
            Card { title: Some(t("Na tym urządzeniu")), hint: None, rows: side, half: true },
            Card {
                title: Some(t(if new { "Nowy profil" } else { "Edytuj profil" })),
                hint: Some(t(if new { "Nowe logowania i ustawienia. Twoje obecne dane zostają w swoim profilu." } else { "Dostosuj nazwę, ikonę i motyw tej przestrzeni." })),
                rows,
                half: true,
            },
        ],
    }
}

fn profiles_submit(form: &str, v: &HashMap<String, String>, s: &Value) -> Result<(String, Value), String> {
    let name = v.get(&format!("{form}:name")).map(|n| n.trim().to_string()).unwrap_or_default();
    if name.is_empty() {
        return Err(crate::newtab30::t(s["preferences"]["uiLanguage"].as_str().unwrap_or("pl"), "Podaj nazwę profilu."));
    }
    let get = |k: &str, d: &str| v.get(&format!("{form}:{k}")).cloned().filter(|x| !x.is_empty()).unwrap_or_else(|| d.to_string());
    let payload = json!({"name": name, "avatar": get("avatar", "orbit"), "theme": get("theme", "system"), "browserColor": get("color", "neutral")});
    match form {
        "new" => Ok(("profile-create".into(), payload)),
        "edit" => Ok(("profile-save".into(), payload)),
        _ => Err(String::new()),
    }
}

/* ------------------------------------------------------------ about, urls */

fn about(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let v = &s["versions"];
    let text = |k: &str| v[k].as_str().unwrap_or("").to_string();
    Page {
        title: "orbit.".into(),
        lead: format!("{} {} · {}", t("Wersja"), text("orbit"), t("prototyp")),
        actions: Vec::new(),
        cards: vec![
            Card { title: Some("Chromium".into()), hint: Some(t("SILNIK STRON")), rows: vec![Row::Text { text: text("chromium"), muted: true }], half: true },
            Card { title: Some("Rust".into()), hint: Some(t("APLIKACJA")), rows: vec![Row::Text { text: text("rust"), muted: true }], half: true },
            card(
                None,
                None,
                vec![
                    Row::Text { text: t("Przeglądarka oparta na Rust i systemowym WebView2."), muted: false },
                    Row::Text { text: t("Ta wersja obsługuje rozpakowane rozszerzenia Chromium. Nie ma jeszcze automatycznych aktualizacji ani synchronizacji. Uprawnienia stron do kamery, mikrofonu i lokalizacji są na razie wyłączone."), muted: true },
                    Row::Buttons(vec![
                        Btn::new(t("Poznaj wszystkie widoki Orbit"), Style::Text, Act::Open("orbit://urls".into())).icon("forward"),
                        Btn::new(ui.t("@Updates and release history"), Style::Secondary, Act::Open("orbit://updates".into())),
                    ]),
                ],
            ),
        ],
    }
}

/// Orbit's own pages: (address, title, icon, what it is) — as the web list shows them.
const VIEWS: &[(&str, &str, &str, &str)] = &[
    ("newtab", "Nowa karta", "home", "Początek nowych odkryć."),
    ("settings", "Ustawienia", "settings", "Wygląd, wyszukiwanie i Twoje preferencje."),
    ("history", "Historia", "history", "Ostatnio odwiedzane strony."),
    ("downloads", "Pobrane", "download", "Postęp pobierania i zapisane pliki."),
    ("bookmarks", "Zakładki", "star", "Twoje ulubione miejsca w sieci."),
    ("protection", "Ochrona", "shield", "Reklamy i trackery pod kontrolą."),
    ("extensions", "Rozszerzenia", "puzzle", "Twoje dodatki Chromium."),
    ("control", "Orbit Control", "settings", "Zasoby, karty, wygląd i sociale."),
    ("profiles", "Profile Orbit", "orbit", "Twoje osobne przestrzenie."),
    ("passwords", "Hasła", "lock", "Hasła zapisane w Orbit."),
    ("autofill", "Adresy i autouzupełnianie", "note", "Dane do formularzy."),
    ("emails", "Maskowane e-maile", "mail", "Aliasy i adresy jednorazowe."),
    ("notes", "Notatki", "book", "Notatki zapisane w profilu."),
    ("highlights", "Zakreślenia", "note", "Zakreślony tekst ze stron."),
    ("screen-time", "Czas na stronach", "history", "Dzienne limity stron."),
    ("stats", "Statystyki ochrony", "shield", "Zablokowane reklamy i trackery."),
    ("achievements", "Osiągnięcia", "star", "Twoje odznaki w Orbit."),
    ("wrapped", "Orbit Wrapped", "star", "Twój tydzień i miesiąc w sieci."),
    ("phone", "Połącz telefon", "qr", "Orbit na Androidzie."),
    ("import", "Import danych", "download", "Przenieś zakładki i historię."),
    ("tools", "Narzędzia Orbit", "settings", "Podzielony widok, zrzuty, gesty i tryb streamera."),
    ("updates", "Orbit updates", "download", "Wersja i historia wydań."),
    ("about", "O przeglądarce", "orbit", "Wersja aplikacji i jej silnika."),
];

fn urls(_: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let rows = VIEWS
        .iter()
        .map(|(key, title, icon, about)| Row::Entry {
            icon: Icon::Symbol(icon),
            title: if title.is_ascii() { ui.t(&format!("@{title}")) } else { t(title) },
            sub: format!("orbit://{key} · {}", t(about)),
            meter: None,
            value: String::new(),
            buttons: Vec::new(),
            open: Some(Act::Open(format!("orbit://{key}"))),
        })
        .collect();
    Page {
        title: t("Widoki Orbit"),
        lead: t("Możesz też wpisać chrome://settings, chrome://history lub chrome://downloads. Orbit otworzy swoją odpowiednią stronę."),
        actions: Vec::new(),
        cards: vec![card(None, None, rows)],
    }
}

/* ------------------------------------------------------------------- tools */

fn tools(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let pref = &s["preferences"];
    let streamer = s["tools"]["streamer"] == true;
    let shortcut = pref["captureShortcut"].as_str().unwrap_or("Shift+S").to_string();
    let keys = ["Shift+S", "Ctrl+Shift+S", "Alt+Shift+S"].iter().map(|k| (k.to_string(), k.to_string())).collect();
    let gesture = |k: &str, what: &str| Row::Entry { icon: Icon::Glyph(k.into()), title: t(what), sub: String::new(), meter: None, value: String::new(), buttons: Vec::new(), open: None };
    Page {
        title: t("Narzędzia Orbit"),
        lead: t("Przestrzeń do pracy, gesty i szybkie przechwytywanie ekranu."),
        actions: Vec::new(),
        cards: vec![
            Card {
                title: Some(t("Dwie strony naraz")),
                hint: Some(t("Przeciągnij kartę nad stronę i upuść ją na wybranej połowie. Podział możesz regulować.")),
                rows: vec![Row::Buttons(vec![Btn::new(t("Wybierz drugą kartę"), Style::Primary, Act::Send("split-picker".into(), Value::Null))])],
                half: true,
            },
            Card {
                title: Some(t("Tryb streamera")),
                hint: Some(t("Ukrywa adresy, nazwy kart, skróty, zakładki i dane profili w interfejsie Orbit.")),
                rows: vec![
                    Row::Text { text: t("Treść witryn, powiadomienia systemowe i inne aplikacje pozostają widoczne."), muted: true },
                    Row::Buttons(vec![Btn::new(
                        t(if streamer { "Wyłącz tryb streamera" } else { "Włącz tryb streamera" }),
                        if streamer { Style::Secondary } else { Style::Primary },
                        Act::Send("streamer".into(), json!(!streamer)),
                    )]),
                ],
                half: true,
            },
            card(
                Some(t("Zrzut ekranu")),
                Some(t("Zaznacz fragment widocznej strony lub przechwyć cały jej widok, a potem dodaj adnotacje w edytorze. Zrzut zostaje w pamięci do chwili zapisania.")),
                vec![
                    Row::Select { title: t("Skrót klawiszowy"), sub: t("Skrót nie uruchamia zrzutu podczas pisania w polu tekstowym."), field: Field::Choice { id: "shortcut".into(), options: keys, selected: shortcut } },
                    Row::Buttons(vec![Btn::new(t("Zrób zrzut"), Style::Primary, Act::Send("capture-start".into(), Value::Null))]),
                ],
            ),
            card(
                Some(t("Gesty myszy")),
                None,
                vec![
                    Row::Switch {
                        title: t("Włącz gesty prawego przycisku"),
                        sub: t("Przytrzymaj prawy przycisk i wykonaj wyraźny ruch. Zwykły klik nadal otwiera menu strony."),
                        on: pref["mouseGestures"] == true,
                        act: Act::Send("tools-preferences".into(), json!({"mouseGestures": pref["mouseGestures"] != true})),
                    },
                    gesture("←", "Wstecz"),
                    gesture("→", "Dalej"),
                    gesture("↓", "Nowa karta"),
                    gesture("↑↓", "Odśwież"),
                    gesture("↓→", "Zamknij kartę"),
                    gesture("↑→", "Przywróć kartę"),
                ],
            ),
        ],
    }
}

fn tools_submit(form: &str, v: &HashMap<String, String>, _: &Value) -> Result<(String, Value), String> {
    match (form, v.get("shortcut")) {
        ("shortcut", Some(k)) => Ok(("tools-preferences".into(), json!({"captureShortcut": k}))),
        _ => Err(String::new()),
    }
}

/* ------------------------------------------------------------------ import */

const IMPORT_KINDS: [(&str, char); 4] = [("bookmarks", 'b'), ("history", 'h'), ("sessions", 's'), ("shortcuts", 'k')];

/// The import's step lives in the view: "", "what:<flags>:<id>", "file" or "done".
fn import(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let d = &s["import"];
    let n = |v: &Value| crate::newtab30::number(&ui.lang, v.as_f64().unwrap_or(0.0) as i64);
    let protected = |count: &Value| format!("{} {}", n(count), t("chronionych przez przeglądarkę wymaga ponownego logowania."));
    let sources = d["sources"].as_array().cloned().unwrap_or_default();
    let mut cards = Vec::new();
    let view = ui.view.as_str();
    let step = if view.starts_with("what:") || view == "file" { 1 } else if view == "done" && !d["result"].is_null() { 2 } else { 0 };
    let steps = [t("Źródło"), t("Dane"), t("Gotowe")]
        .iter()
        .enumerate()
        .map(|(i, l)| format!("{}{l}", if i == step { "● " } else if i < step { "✓ " } else { "○ " }))
        .collect::<Vec<_>>()
        .join("     ");
    cards.push(card(None, None, vec![Row::Text { text: steps, muted: false }]));
    match step {
        1 if view == "file" => {
            let pv = &d["preview"];
            let count = pv["bookmarks"].as_u64().unwrap_or(0);
            let rows = vec![
                Row::Entry { icon: Icon::Symbol("star"), title: t("Zakładki"), sub: t("Foldery zostaną zachowane."), meter: None, value: n(&pv["bookmarks"]), buttons: Vec::new(), open: None },
                Row::Buttons(vec![
                    Btn::new(t("Importuj zakładki"), Style::Primary, Act::Many(vec![Act::Send("import-commit".into(), Value::Null), Act::View("done".into())])).enabled(count > 0),
                    Btn::new(t("Wróć"), Style::Secondary, Act::View(String::new())),
                ]),
            ];
            cards.push(card(Some(t("Plik zakładek HTML")), Some(t("Wybierz, co chcesz przenieść")), rows));
        }
        1 => {
            let rest = &view["what:".len()..];
            let (flags, id) = rest.split_once(':').unwrap_or(("", rest));
            let sc = &d["scan"];
            let sites = sc["shortcuts"].as_array().cloned().unwrap_or_default();
            let has = |k: &str| if k == "shortcuts" { !sites.is_empty() } else { sc[k].as_u64().unwrap_or(0) > 0 };
            // "auto" picks everything the profile has
            let on = |k: &str, c: char| has(k) && (flags == "auto" || flags.contains(c));
            let current: String = IMPORT_KINDS.iter().filter(|(k, c)| on(k, *c)).map(|(_, c)| *c).collect();
            let toggle = |c: char| {
                let next: String = if current.contains(c) { current.chars().filter(|x| *x != c).collect() } else { format!("{current}{c}") };
                Act::View(format!("what:{}:{id}", if next.is_empty() { "-" } else { &next }))
            };
            let src = sources.iter().find(|x| x["id"] == id).cloned().unwrap_or(Value::Null);
            let sessions_sub = if sc["protectedSessions"].as_u64().unwrap_or(0) > 0 { protected(&sc["protectedSessions"]) } else { t("Pozostaniesz zalogowany na stronach.") };
            let shortcut_sub = {
                let names: Vec<String> = sites.iter().take(6).filter_map(|x| x["title"].as_str().map(str::to_string)).collect();
                if names.is_empty() { t("Najczęściej odwiedzane strony jako skróty.") } else { names.join(", ") }
            };
            let mut rows = Vec::new();
            for ((k, c), (title, sub, count)) in IMPORT_KINDS.iter().zip([
                (t("Zakładki"), t("Razem z folderami. Duplikaty są pomijane."), n(&sc["bookmarks"])),
                (t("Historia przeglądania"), t("Ostatnie 5000 odwiedzonych stron."), n(&sc["history"])),
                (t("Zalogowane sesje"), sessions_sub, n(&sc["sessions"])),
                (t("Ulubione strony na nowej karcie"), shortcut_sub, n(&json!(sites.len()))),
            ]) {
                if has(k) {
                    rows.push(Row::Switch { title: format!("{title} · {count}"), sub, on: on(k, *c), act: toggle(*c) });
                } else {
                    rows.push(Row::Entry { icon: Icon::None, title: format!("{title} · 0"), sub, meter: None, value: String::new(), buttons: Vec::new(), open: None });
                }
            }
            let empty = IMPORT_KINDS.iter().all(|(k, _)| !has(k));
            let hint = if empty {
                [t("W tym profilu nie ma danych, które można przenieść."), if sc["protectedSessions"].as_u64().unwrap_or(0) > 0 { protected(&sc["protectedSessions"]) } else { String::new() }]
                    .iter()
                    .filter(|x| !x.is_empty())
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                t("Istniejące dane w Orbit zostaną zachowane.")
            };
            rows.push(Row::Text { text: hint, muted: true });
            let mut run = json!({"id": id});
            for (k, c) in IMPORT_KINDS {
                run[k] = json!(on(k, c));
            }
            let label = if empty { "Nic do zaimportowania" } else if current.is_empty() { "Wybierz co najmniej jedną pozycję" } else { "Importuj wybrane" };
            rows.push(Row::Buttons(vec![
                Btn::new(t(label), Style::Primary, Act::Many(vec![Act::Send("import-run".into(), run), Act::View("done".into())])).enabled(!empty && !current.is_empty()),
                Btn::new(t("Wróć"), Style::Secondary, Act::View(String::new())),
            ]));
            let name = sc["name"].as_str().or(src["name"].as_str()).unwrap_or("").to_string();
            cards.push(card(Some(name), Some(t("Wybierz, co chcesz przenieść")), rows));
        }
        2 => {
            let r = &d["result"];
            let mut nums = Vec::new();
            for (k, label) in [("bookmarks", "zakładek"), ("history", "wpisów historii"), ("sessions", "sesji"), ("shortcuts", "skrótów")] {
                if !r[k].is_null() {
                    nums.push((n(&r[k]), t(label)));
                }
            }
            let prot = d["protectedSessions"].as_u64().unwrap_or(0);
            let note = [r["sessionNote"].as_str().unwrap_or("").to_string(), if prot > 0 { protected(&d["protectedSessions"]) } else { String::new() }]
                .iter()
                .filter(|x| !x.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(" ");
            let mut rows = vec![Row::Numbers(nums)];
            if !note.is_empty() {
                rows.push(Row::Text { text: note, muted: true });
            }
            rows.push(Row::Buttons(vec![
                Btn::new(t("Zacznij przeglądać"), Style::Primary, Act::Open("orbit://newtab".into())),
                Btn::new(t("Pokaż zakładki"), Style::Secondary, Act::Open("orbit://bookmarks".into())),
                Btn::new(t("Importuj z innej przeglądarki"), Style::Text, Act::View(String::new())),
            ]));
            cards.push(card(Some(t("Gotowe. Witaj w Orbit!")), None, rows));
        }
        _ => {
            let mut rows: Vec<Row> = sources
                .iter()
                .map(|src| {
                    let browser = src["browserName"].as_str().or(src["name"].as_str()).unwrap_or("?").to_string();
                    let id = src["id"].as_str().unwrap_or("").to_string();
                    Row::Entry {
                        icon: Icon::Glyph(browser.chars().next().map(|c| c.to_string()).unwrap_or_default()),
                        title: browser,
                        sub: src["profile"].as_str().unwrap_or("").to_string(),
                        meter: None,
                        value: String::new(),
                        buttons: Vec::new(),
                        open: Some(Act::Many(vec![Act::Send("import-scan".into(), json!(id)), Act::View(format!("what:auto:{id}"))])),
                    }
                })
                .collect();
            if rows.is_empty() {
                rows.push(Row::Empty(t("Nie znaleziono innych przeglądarek na tym komputerze.")));
            }
            rows.push(Row::Buttons(vec![
                Btn::new(t("Wczytaj zakładki z pliku HTML"), Style::Text, Act::Many(vec![Act::Send("import-file".into(), Value::Null), Act::View("file".into())])).icon("download"),
                Btn::new(t("Szukaj ponownie"), Style::Text, Act::Send("import-sources".into(), Value::Null)).icon("search"),
            ]));
            cards.push(card(Some(t("Z której przeglądarki?")), None, rows));
        }
    }
    if let Some(e) = d["error"].as_str().filter(|e| !e.is_empty()) {
        cards.push(card(None, None, vec![Row::Text { text: e.to_string(), muted: false }]));
    }
    cards.push(card(None, None, vec![Row::Text { text: t("Dane są przenoszone lokalnie, bez wysyłania do internetu. Hasła nie są importowane."), muted: true }]));
    Page {
        title: t("Przenieś się do Orbit"),
        lead: t("Zakładki, historia, zalogowane sesje i ulubione strony. Oryginalna przeglądarka zostaje nietknięta."),
        actions: Vec::new(),
        cards,
    }
}

/* -------------------------------------------------------------- extensions */

fn permission(p: &str) -> &str {
    match p {
        "<all_urls>" | "*://*/*" => "Odczyt i zmiana danych na wszystkich witrynach",
        "storage" => "Zapisywanie danych rozszerzenia",
        "tabs" => "Dostęp do kart i ich adresów",
        "activeTab" => "Dostęp do aktywnej karty po kliknięciu",
        "scripting" => "Uruchamianie skryptów na stronach",
        "alarms" => "Zadania działające w tle",
        "fontSettings" => "Zmiana ustawień czcionek",
        "contextMenus" => "Dodawanie opcji do menu kontekstowego",
        "downloads" => "Zarządzanie pobieraniem",
        "notifications" => "Wyświetlanie powiadomień",
        "webRequest" => "Dostęp do żądań sieciowych",
        "webNavigation" => "Informacje o nawigacji",
        "declarativeNetRequest" => "Filtrowanie żądań sieciowych",
        "unlimitedStorage" => "Rozszerzone przechowywanie danych",
        other => other,
    }
}

fn extensions(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let d = &s["extensions"];
    let busy = d["busy"] == true;
    let pinned: Vec<&str> = s["preferences"]["pinnedExtensions"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
    let mut cards = vec![card(
        Some(t("Dodaj z Chrome Web Store")),
        Some(t("Orbit sprawdzi podpis paczki i pokaże uprawnienia przed dodaniem.")),
        vec![
            Row::Form {
                id: "store".into(),
                fields: vec![Field::Text { id: "url".into(), placeholder: t("Wklej link do rozszerzenia"), value: String::new(), grow: 1.0, secret: false }],
                submit: Btn::new(t(if busy { "Pobieranie…" } else { "Pobierz ze sklepu" }), Style::Primary, Act::Submit("store".into())).enabled(!busy),
                error: None,
            },
            Row::Text { text: t("Możesz też wskazać folder z manifest.json. Rozszerzenia działają przez WebView2; część API Chrome może być niedostępna. Zachowaj folder na dysku."), muted: true },
        ],
    )];
    let status = d["error"].as_str().map(str::to_string).or_else(|| busy.then(|| t("Pobieranie lub dodawanie rozszerzenia…")));
    if let Some(st) = status.filter(|x| !x.is_empty()) {
        cards[0].rows.push(Row::Text { text: st, muted: false });
    }
    let pv = &d["preview"];
    if !pv.is_null() {
        let mut rows = vec![Row::Text {
            text: t(if pv["verified"] == true { "Chrome Web Store · podpis paczki zweryfikowany" } else { "Rozszerzenie z wybranego folderu" }),
            muted: true,
        }];
        let mut seen = Vec::new();
        for p in pv["permissions"].as_array().into_iter().flatten().filter_map(|p| p.as_str()) {
            let text = t(permission(p));
            if !seen.contains(&text) {
                seen.push(text.clone());
                rows.push(Row::Text { text: format!("•  {text}"), muted: false });
            }
        }
        if seen.is_empty() {
            rows.push(Row::Text { text: t("Brak dodatkowych zadeklarowanych uprawnień."), muted: false });
        }
        rows.push(Row::Buttons(vec![
            Btn::new(t("Dodaj rozszerzenie"), Style::Primary, Act::Send("extension-install".into(), Value::Null)).enabled(!busy),
            Btn::new(t("Anuluj"), Style::Secondary, Act::Send("extension-cancel".into(), Value::Null)),
        ]));
        cards.push(card(Some(format!("{} · {}", pv["name"].as_str().unwrap_or(""), pv["version"].as_str().unwrap_or(""))), None, rows));
    }
    let items = d["items"].as_array().cloned().unwrap_or_default();
    let mut rows: Vec<Row> = items
        .iter()
        .map(|it| {
            let id = it["id"].as_str().unwrap_or("").to_string();
            let on = it["enabled"] == true;
            let pin = pinned.contains(&id.as_str());
            let mut buttons = vec![
                Btn::new(t(if on { "Wyłącz" } else { "Włącz" }), Style::Secondary, Act::Send("extension-enable".into(), json!({"id": id, "enabled": !on}))).enabled(!busy),
                Btn::new(t(if pin { "Odepnij" } else { "Przypnij" }), Style::Secondary, Act::Send("extension-pin".into(), json!(id))),
            ];
            if it["popup"].as_bool() == Some(true) || it["popup"].is_string() {
                buttons.push(Btn::new(t("Otwórz panel"), Style::Secondary, Act::Send("extension-open".into(), json!(id))).enabled(on));
            } else if it["options"].as_bool() == Some(true) || it["options"].is_string() {
                buttons.push(Btn::new(t("Opcje"), Style::Secondary, Act::Send("extension-options".into(), json!(id))));
            }
            buttons.push(Btn::new(t("Usuń"), Style::Icon, Act::Send("extension-remove".into(), json!({"id": id}))).icon("trash").ask(t("Usunąć to rozszerzenie?")).enabled(!busy));
            Row::Entry {
                icon: match it["icon"].as_str().filter(|i| i.starts_with("data:")) {
                    Some(uri) => Icon::Image(uri.to_string()),
                    None => Icon::Symbol("puzzle"),
                },
                title: it["name"].as_str().unwrap_or("").to_string(),
                sub: id,
                meter: None,
                value: String::new(),
                buttons,
                open: None,
            }
        })
        .collect();
    if rows.is_empty() {
        rows.push(Row::Empty(t("Nie dodano jeszcze rozszerzeń.")));
    }
    cards.push(card(Some(t("Zainstalowane")), None, rows));
    Page {
        title: t("Rozszerzenia"),
        lead: t("Zarządzaj rozszerzeniami i ich uprawnieniami."),
        actions: vec![Btn::new(t("Wczytaj rozpakowane"), Style::Secondary, Act::Send("extension-pick".into(), Value::Null)).enabled(d["supported"] != false && !busy)],
        cards,
    }
}

fn extensions_submit(form: &str, v: &HashMap<String, String>, _: &Value) -> Result<(String, Value), String> {
    match form {
        "store" => match v.get("url").map(|u| u.trim()).filter(|u| !u.is_empty()) {
            Some(u) => Ok(("extension-store".into(), json!(u))),
            None => Err(String::new()),
        },
        _ => Err(String::new()),
    }
}

/* ----------------------------------------------------------------- control */

fn host_or_url(url: &str) -> String {
    if url.starts_with("orbit:") { url.to_string() } else { host_of(url) }
}

fn control(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let p = &s["preferences"];
    let r = &s["resources"];
    let sample = &r["sample"];
    let measured = !sample["at"].is_null() && sample["at"] != 0;
    let num = |v: f64| crate::newtab30::number(&ui.lang, v.round() as i64);
    let ram_on = p["ramBudgetEnabled"] == true;
    let cpu_on = p["cpuLimitEnabled"] == true;
    let ram_limit = p["ramBudgetMiB"].as_u64().unwrap_or(1024);
    let cpu_limit = p["cpuLimitPercent"].as_u64().unwrap_or(50);
    let mut ram_opts: Vec<u64> = vec![512, 768, 1024, 1536, 2048, 3072, 4096, 6144, 8192];
    if !ram_opts.contains(&ram_limit) {
        ram_opts.push(ram_limit);
        ram_opts.sort();
    }
    let mut cpu_opts: Vec<u64> = vec![5, 10, 15, 20, 25, 30, 40, 50, 60, 70, 80, 90, 100];
    if !cpu_opts.contains(&cpu_limit) {
        cpu_opts.push(cpu_limit);
        cpu_opts.sort();
    }
    let ram_state = if !measured {
        t("Pomiar…")
    } else if sample["complete"] == false {
        t("Pomiar częściowy")
    } else if r["ram"]["active"] == true {
        t("Limit {n} MiB").replace("{n}", &r["ram"]["limitMiB"].to_string())
    } else if ram_on {
        t("Limit nieaktywny")
    } else {
        t("Bez limitu")
    };
    let ram_status = if r["ram"]["active"] == true {
        t("Windows: twardy limit {n} MiB. Wyczerpanie pamięci może zatrzymać stronę.").replace("{n}", &r["ram"]["limitMiB"].to_string())
    } else if ram_on {
        r["ram"]["error"].as_str().map(str::to_string).unwrap_or_else(|| t("Limit nieaktywny."))
    } else {
        t("Windows odrzuca przydziały ponad limit. Wyczerpanie pamięci może zatrzymać stronę.")
    };
    let memory = card(
        Some(t("Pamięć")),
        None,
        vec![
            Row::Big {
                value: if measured { format!("{} MiB", num(sample["workingSetMiB"].as_f64().unwrap_or(0.0))) } else { "—".into() },
                caption: format!(
                    "{} · {}",
                    ram_state,
                    if measured {
                        t("{n} procesów · przydzielona {m} MiB").replace("{n}", &sample["processCount"].to_string()).replace("{m}", &num(sample["privateMiB"].as_f64().unwrap_or(0.0)))
                    } else {
                        t("Łącznie z procesami WebView2")
                    }
                ),
            },
            Row::Switch {
                title: t("Twardy limit RAM"),
                sub: t("Windows blokuje dalszy przydział pamięci."),
                on: ram_on,
                act: Act::Send("preferences".into(), json!({"ramBudgetEnabled": !ram_on})),
            },
            Row::Select {
                title: t("Limit przydziału"),
                sub: String::new(),
                field: Field::Choice { id: "ram".into(), options: ram_opts.iter().map(|v| (v.to_string(), format!("{} MiB", num(*v as f64)))).collect(), selected: ram_limit.to_string() },
            },
            Row::Text { text: ram_status, muted: true },
        ],
    );
    let cpu = &r["cpu"];
    let cpu_status = if cpu["active"] == true {
        t("Limit Windows aktywny dla {n} procesów silnika.").replace("{n}", &cpu["managedProcesses"].to_string())
    } else if cpu_on && !cpu["error"].is_null() {
        t("Windows nie zastosował limitu w tej sesji. Ograniczanie jest wyłączone.")
    } else {
        t("Niski limit może spowolnić strony i komunikatory.")
    };
    let processor = card(
        Some(t("Procesor")),
        None,
        vec![
            Row::Big {
                value: if measured { format!("{:.1}%", sample["engineCpuPercent"].as_f64().unwrap_or(0.0)) } else { "—".into() },
                caption: format!(
                    "{} · {}",
                    if cpu["active"] == true {
                        t("Limit {n}%").replace("{n}", &cpu["percent"].to_string())
                    } else if cpu_on {
                        t("Limit nieaktywny")
                    } else {
                        t("Bez limitu")
                    },
                    if measured { t("Cały procesor · Orbit łącznie {n}%").replace("{n}", &format!("{:.1}", sample["cpuPercent"].as_f64().unwrap_or(0.0))) } else { t("Udział w mocy całego procesora") }
                ),
            },
            Row::Switch {
                title: t("Limit CPU"),
                sub: t("Ograniczenie egzekwowane przez Windows."),
                on: cpu_on,
                act: Act::Send("preferences".into(), json!({"cpuLimitEnabled": !cpu_on})),
            },
            Row::Select {
                title: t("Maksymalne użycie silnika"),
                sub: String::new(),
                field: Field::Choice { id: "cpu".into(), options: cpu_opts.iter().map(|v| (v.to_string(), format!("{v}%"))).collect(), selected: cpu_limit.to_string() },
            },
            Row::Text { text: cpu_status, muted: true },
        ],
    );
    let tabs = s["tabs"].as_array().cloned().unwrap_or_default();
    let active = &s["activeId"];
    let flag = |tab: &Value, k: &str| tab[k] == true;
    let summary = t("{a} kart · {b} w pamięci · {c} uśpionych")
        .replace("{a}", &tabs.len().to_string())
        .replace("{b}", &tabs.iter().filter(|x| !flag(x, "discarded")).count().to_string())
        .replace("{c}", &tabs.iter().filter(|x| flag(x, "sleeping")).count().to_string());
    let mut tab_rows = vec![Row::Buttons(vec![Btn::new(t("Uśpij karty w tle"), Style::Secondary, Act::Send("sleep-background".into(), Value::Null)).icon("moon")])];
    for tab in &tabs {
        let id = tab["id"].clone();
        let here = &id == active;
        let url = tab["url"].as_str().unwrap_or("").to_string();
        let status = if here {
            "Bieżąca"
        } else if flag(tab, "discarded") {
            "Zwolniona"
        } else if flag(tab, "formProtected") {
            "Formularz"
        } else if flag(tab, "sleeping") {
            "Uśpiona"
        } else if flag(tab, "loading") {
            "Ładowanie"
        } else {
            "W tle"
        };
        let protected = flag(tab, "protected");
        tab_rows.push(Row::Entry {
            icon: if url.starts_with("orbit:") { Icon::Symbol("orbit") } else { Icon::Site(url.clone()) },
            title: tab["title"].as_str().unwrap_or("").to_string(),
            sub: format!("{} · {}", host_or_url(&url), t(status)),
            meter: None,
            value: String::new(),
            buttons: vec![
                Btn::new(t(if protected { "Wyłącz ochronę karty" } else { "Chroń kartę" }), Style::Icon, Act::Send("tab-protect".into(), id.clone())).icon(if protected { "check" } else { "shield" }),
                Btn::new(t("Uśpij kartę"), Style::Icon, Act::Send("tab-sleep".into(), id.clone()))
                    .icon("moon")
                    .enabled(!(here || flag(tab, "sleeping") || flag(tab, "discarded") || protected || flag(tab, "loading"))),
                Btn::new(t("Zwolnij pamięć karty"), Style::Icon, Act::Send("tab-discard".into(), id.clone()))
                    .icon("ram")
                    .enabled(!(here || flag(tab, "discarded") || protected || flag(tab, "formProtected") || flag(tab, "loading"))),
                Btn::new(t("Zamknij kartę"), Style::Icon, Act::Send("close-tab".into(), id.clone())).icon("close"),
            ],
            open: Some(Act::Send("select-tab".into(), id)),
        });
    }
    tab_rows.push(Row::Text { text: t("Uśpienie zachowuje stronę w pamięci. Zwolnienie usuwa jej widok; po powrocie strona ładuje się ponownie. Ochrona wyklucza kartę z automatycznego zwalniania."), muted: true });
    let socials = p["socialShortcuts"].as_array().cloned().unwrap_or_default();
    let panels: Vec<&Value> = s["social"]["panels"].as_array().map(|a| a.iter().map(|x| &x["id"]).collect()).unwrap_or_default();
    let mut social_rows = Vec::new();
    for sv in &socials {
        let id = sv["id"].clone();
        let cached = panels.contains(&&id);
        let open = s["social"]["activeId"] == id;
        let rest: Vec<Value> = socials.iter().filter(|x| x["id"] != id).cloned().collect();
        let name = sv["name"].as_str().unwrap_or("").to_string();
        social_rows.push(Row::Entry {
            icon: Icon::Site(sv["url"].as_str().unwrap_or("").to_string()),
            title: name.clone(),
            sub: format!("{} · {}", host_of(sv["url"].as_str().unwrap_or("")), t(if open { "Otwarty" } else if cached { "W tle" } else { "Na żądanie" })),
            meter: None,
            value: String::new(),
            buttons: vec![
                Btn::new(t("Zwolnij panel"), Style::Icon, Act::Send("social-release".into(), id.clone())).icon("ram").enabled(cached),
                Btn::new(t("Usuń skrót {n}").replace("{n}", &name), Style::Icon, Act::Send("preferences".into(), json!({"socialShortcuts": rest}))).icon("close"),
            ],
            open: Some(Act::Send("social-open".into(), id)),
        });
    }
    social_rows.push(Row::Form {
        id: "social".into(),
        fields: vec![
            Field::Text { id: "social-name".into(), placeholder: t("Np. Instagram"), value: String::new(), grow: 1.0, secret: false },
            Field::Text { id: "social-url".into(), placeholder: "https://…".into(), value: String::new(), grow: 1.4, secret: false },
        ],
        submit: Btn::new(t("Dodaj skrót"), Style::Primary, Act::Submit("social".into())),
        error: None,
    });
    social_rows.push(Row::Text { text: t("Panele uruchamiają się dopiero po kliknięciu. Zamknięcie chowa panel; „Zwolnij” usuwa jego widok z pamięci."), muted: true });
    let themes = [("light", "Jasny"), ("dark", "Ciemny"), ("system", "Systemowy")];
    let look = vec![
        Row::Select {
            title: t("Motyw przeglądarki"),
            sub: String::new(),
            field: Field::Choice { id: "theme".into(), options: themes.iter().map(|(v, l)| (v.to_string(), t(l))).collect(), selected: p["theme"].as_str().unwrap_or("system").to_string() },
        },
        Row::Buttons(vec![Btn::new(t("Wszystkie ustawienia"), Style::Text, Act::Open("orbit://settings#appearance".into())).icon("forward")]),
    ];
    Page {
        title: "Orbit Control".into(),
        lead: t("Zużycie zasobów i otwarte karty."),
        actions: vec![Btn::new(t("Wyłącz limity"), Style::Secondary, Act::Send("limits-off".into(), Value::Null))],
        cards: vec![
            memory,
            processor,
            card(Some(t("Karty pod kontrolą")), Some(summary), tab_rows),
            card(Some(t("Twój wygląd")), Some(t("Motyw i akcent zmieniają się od razu.")), look),
            card(
                Some(t("Twoje sociale")),
                Some(format!("{} · {}", t("Komunikatory w panelu bocznym, z tą samą sesją co karty."), t("{n} / 8 skrótów").replace("{n}", &socials.len().to_string()))),
                social_rows,
            ),
        ],
    }
}

fn control_submit(form: &str, v: &HashMap<String, String>, s: &Value) -> Result<(String, Value), String> {
    let lang = s["preferences"]["uiLanguage"].as_str().unwrap_or("pl");
    let number = |k: &str| v.get(k).and_then(|x| x.parse::<u64>().ok());
    match form {
        "ram" => number("ram").map(|n| ("preferences".into(), json!({"ramBudgetMiB": n}))).ok_or_default(),
        "cpu" => number("cpu").map(|n| ("preferences".into(), json!({"cpuLimitPercent": n}))).ok_or_default(),
        "theme" => v.get("theme").map(|x| ("preferences".into(), json!({"theme": x}))).ok_or_default(),
        "social" => {
            let list = s["preferences"]["socialShortcuts"].as_array().cloned().unwrap_or_default();
            if list.len() >= 8 {
                return Err(crate::newtab30::t(lang, "Możesz mieć maksymalnie osiem skrótów."));
            }
            let name = v.get("social-name").map(|x| x.trim().to_string()).unwrap_or_default();
            let address = v.get("social-url").map(|x| x.trim().to_string()).unwrap_or_default();
            let bad = || crate::newtab30::t(lang, "Podaj poprawny adres HTTPS bez danych logowania.");
            let url = url::Url::parse(&address).map_err(|_| bad())?;
            let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1"));
            if (url.scheme() != "https" && !local) || !url.username().is_empty() || url.password().is_some() || name.is_empty() {
                return Err(bad());
            }
            let icon = match url.host_str().unwrap_or("") {
                "discord.com" => "discord",
                "www.facebook.com" => "messenger",
                "web.whatsapp.com" => "whatsapp",
                "web.telegram.org" => "telegram",
                "open.spotify.com" => "spotify",
                _ => "globe",
            };
            let mut next = list;
            next.push(json!({"id": uuid::Uuid::new_v4().to_string(), "name": name, "url": url.as_str(), "icon": icon}));
            Ok(("preferences".into(), json!({"socialShortcuts": next})))
        }
        _ => Err(String::new()),
    }
}

trait OkOrDefault<T> {
    fn ok_or_default(self) -> Result<T, String>;
}

impl<T> OkOrDefault<T> for Option<T> {
    fn ok_or_default(self) -> Result<T, String> {
        self.ok_or_else(String::new)
    }
}

/* ------------------------------------------------------------------ popups */

fn mixer(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let mut rows = Vec::new();
    for tab in s["x28"]["audio"].as_array().into_iter().flatten() {
        let id = tab["id"].clone();
        let muted = tab["muted"] == true;
        let url = tab["url"].as_str().unwrap_or("").to_string();
        rows.push(Row::Entry {
            icon: Icon::Site(url.clone()),
            title: tab["title"].as_str().filter(|x| !x.is_empty()).map(str::to_string).unwrap_or_else(|| if url.is_empty() { t("Karta") } else { url.clone() }),
            sub: if tab["playing"] == true { t("Odtwarza") } else { String::new() },
            meter: None,
            value: String::new(),
            buttons: vec![Btn::new(t(if muted { "Włącz dźwięk karty" } else { "Wycisz kartę" }), Style::Icon, Act::Send("mixer28-mute".into(), id.clone())).icon(if muted { "volume-off" } else { "volume" })],
            open: Some(Act::Send("mixer28-select".into(), id.clone())),
        });
        rows.push(Row::Slider { value: tab["volume"].as_u64().unwrap_or(100).min(100) as u32, action: "volume28".into(), payload: json!({"id": id}), key: "volume".into() });
    }
    if rows.is_empty() {
        rows.push(Row::Empty(t("Żadna karta nie odtwarza teraz dźwięku.")));
    } else {
        rows.push(Row::Text { text: t("Głośność dotyczy tylko tej karty i obowiązuje do jej zamknięcia."), muted: true });
    }
    Page { title: t("Mikser dźwięku"), lead: String::new(), actions: Vec::new(), cards: vec![card(None, None, rows)] }
}

const WALLPAPERS: [(&str, &str); 8] = [
    ("none", "Bez tapety"),
    ("sky", "Błękit"),
    ("sand", "Piasek"),
    ("lavender", "Lawenda"),
    ("orion", "Mgławica Oriona"),
    ("galaxy", "Centrum Galaktyki"),
    ("earth", "Ziemia z orbity"),
    ("moon", "Księżyc"),
];

fn appearance(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let p = &s["preferences"];
    let themes = [("light", "Jasny"), ("dark", "Ciemny"), ("system", "Systemowy")];
    let opts = |list: &[(&str, &str)]| list.iter().map(|(v, l)| (v.to_string(), t(l))).collect::<Vec<_>>();
    let wall = p["wallpaper"].as_str().unwrap_or("none").to_string();
    let mut walls = opts(&WALLPAPERS);
    if wall == "custom" || p["customWallpaper"].as_str().is_some_and(|x| !x.is_empty()) {
        walls.push(("custom".into(), t("Mój obraz")));
    }
    let credit = match wall.as_str() {
        "orion" => Some(("PIA25434", "ESA/NASA/JPL-Caltech")),
        "galaxy" => Some(("PIA03654", "NASA/JPL-Caltech")),
        "earth" => Some(("s134e010062", "NASA")),
        "moon" => Some(("iss008e08950", "NASA")),
        _ => None,
    };
    let mut wall_rows = vec![
        Row::Select { title: t("Tapeta"), sub: String::new(), field: Field::Choice { id: "wallpaper".into(), options: walls, selected: wall.clone() } },
        Row::Buttons(vec![Btn::new(t("Wybierz własny obraz"), Style::Secondary, Act::Send("wallpaper-pick".into(), Value::Null)).icon("upload")]),
    ];
    if let Some((id, who)) = credit {
        wall_rows.push(Row::Buttons(vec![Btn::new(format!("{}: {who}", t("Zdjęcie")), Style::Text, Act::Send("new-tab-url".into(), json!(format!("https://images.nasa.gov/details/{id}"))))]));
    }
    let shortcuts = p["showShortcuts"] != false;
    let rows_n = p["shortcutRows"].as_u64().unwrap_or(1).clamp(1, 4).to_string();
    Page {
        title: t("Twój Orbit"),
        lead: String::new(),
        actions: Vec::new(),
        cards: vec![
            card(
                None,
                None,
                vec![
                    Row::Select { title: t("Kolor przeglądarki"), sub: String::new(), field: Field::Choice { id: "browserColor".into(), options: opts(&BROWSER_COLORS), selected: p["browserColor"].as_str().unwrap_or("neutral").to_string() } },
                    Row::Select { title: t("Motyw"), sub: String::new(), field: Field::Choice { id: "theme".into(), options: opts(&themes), selected: p["theme"].as_str().unwrap_or("system").to_string() } },
                ],
            ),
            card(Some(t("Tapeta nowej karty")), None, wall_rows),
            card(
                Some(t("Skróty")),
                None,
                vec![
                    Row::Switch { title: t("Skróty nowej karty"), sub: String::new(), on: shortcuts, act: Act::Send("preferences".into(), json!({"showShortcuts": !shortcuts})) },
                    Row::Select {
                        title: t("Liczba wierszy"),
                        sub: String::new(),
                        field: Field::Choice { id: "shortcutRows".into(), options: (1..=4).map(|n| (n.to_string(), n.to_string())).collect(), selected: rows_n },
                    },
                ],
            ),
            card(
                None,
                None,
                vec![Row::Buttons(vec![
                    Btn::new(t("Własny wygląd: kolory, karty, czcionka"), Style::Text, Act::Open("orbit://settings#appearance".into())).icon("settings"),
                ])],
            ),
        ],
    }
}

fn appearance_submit(form: &str, v: &HashMap<String, String>, _: &Value) -> Result<(String, Value), String> {
    let value = v.get(form).cloned().ok_or_else(String::new)?;
    match form {
        "browserColor" | "theme" | "wallpaper" => Ok(("preferences".into(), json!({ form: value }))),
        "shortcutRows" => Ok(("preferences".into(), json!({"shortcutRows": value.parse::<u64>().unwrap_or(1)}))),
        _ => Err(String::new()),
    }
}

/* -------------------------------------------------- bookmarks bar questions */

/// What the bar's right-click menu asks about: view "rename", "new" or "delete".
fn bookmark_menu(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let ctx = &s["x22"]["ctx"];
    let title = ctx["title"].as_str().unwrap_or("").to_string();
    let cancel = Btn::new(t("Anuluj"), Style::Secondary, Act::Close);
    let name_form = |form: &str, value: String| Row::Form {
        id: form.into(),
        fields: vec![Field::Text { id: format!("{form}:name"), placeholder: t("Nazwa folderu"), value, grow: 1.0, secret: false }],
        submit: Btn::new("", Style::Primary, Act::Submit(form.into())),
        error: None,
    };
    let (heading, rows) = match ui.view.as_str() {
        "rename" => (
            t("Zmień nazwę folderu"),
            vec![name_form("rename", title.clone()), Row::Buttons(vec![Btn::new(t("Zapisz"), Style::Primary, Act::Submit("rename".into())), cancel])],
        ),
        "new" => (
            t("Nowy folder"),
            vec![
                Row::Text { text: t("Bieżąca strona zostanie dodana do nowego folderu na pasku zakładek."), muted: true },
                name_form("new", String::new()),
                Row::Buttons(vec![Btn::new(t("Utwórz folder"), Style::Primary, Act::Submit("new".into())), cancel]),
            ],
        ),
        "delete" => (
            t("Usunąć folder?"),
            vec![
                Row::Text { text: format!("{} „{title}” ({}: {})", t("Folder"), t("zakładki"), ctx["count"].as_u64().unwrap_or(0)), muted: false },
                Row::Text { text: t("Tej operacji nie można cofnąć."), muted: true },
                Row::Buttons(vec![Btn::new(t("Usuń folder"), Style::Danger, Act::Send("bm22-folder-delete".into(), ctx["path"].clone())), cancel]),
            ],
        ),
        _ => (t("Zakładki"), vec![Row::Buttons(vec![Btn::new(t("Menedżer zakładek"), Style::Primary, Act::Send("navigate".into(), json!("orbit://bookmarks"))), cancel])]),
    };
    Page { title: heading, lead: String::new(), actions: Vec::new(), cards: vec![card(None, None, rows)] }
}

fn bookmark_menu_submit(form: &str, v: &HashMap<String, String>, s: &Value) -> Result<(String, Value), String> {
    let lang = s["preferences"]["uiLanguage"].as_str().unwrap_or("pl");
    let name = v.get(&format!("{form}:name")).map(|n| n.trim().to_string()).unwrap_or_default();
    if name.is_empty() {
        return Err(crate::newtab30::t(lang, "Wpisz nazwę folderu."));
    }
    match form {
        "rename" => Ok(("bm22-folder-rename".into(), json!({"path": s["x22"]["ctx"]["path"], "name": name}))),
        "new" => Ok(("bm22-folder-new".into(), json!(name))),
        _ => Err(String::new()),
    }
}

/* ----------------------------------------------------------- creator tools */

/// "rgb(…)" and "hsl(…)" of a "#rrggbb" color, as the web page showed them.
fn color_forms(hex: &str) -> Option<(String, String)> {
    let (r, g, b) = crate::page30::parse_hex(hex)?;
    let (rf, gf, bf) = (r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
    let (max, min) = (rf.max(gf).max(bf), rf.min(gf).min(bf));
    let l = (max + min) / 2.0;
    let (mut h, mut s) = (0.0, 0.0);
    if max != min {
        let d = max - min;
        s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
        h = if max == rf {
            (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
        } else if max == gf {
            (bf - rf) / d + 2.0
        } else {
            (rf - gf) / d + 4.0
        } * 60.0;
    }
    Some((format!("rgb({r}, {g}, {b})"), format!("hsl({}, {}%, {}%)", h.round(), (s * 100.0).round(), (l * 100.0).round())))
}

/// The view is the color shown in detail (the newest one at first).
fn devkit(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let colors: Vec<String> = s["x19"]["colors"].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(str::to_string)).collect();
    let tool = |icon: &'static str, title: &str, sub: &str, act: Act| Row::Entry { icon: Icon::Symbol(icon), title: t(title), sub: t(sub), meter: None, value: String::new(), buttons: Vec::new(), open: Some(act) };
    let mut rows = vec![tool("pipette", "Pipeta", "Pobierz kolor z dowolnego miejsca na ekranie", Act::Send("devkit-pick".into(), Value::Null))];
    let shown = Some(ui.view.clone()).filter(|v| colors.contains(v)).or_else(|| colors.first().cloned());
    if let Some((hex, (rgb, hsl))) = shown.as_ref().and_then(|h| color_forms(h).map(|f| (h.to_uppercase(), f))) {
        rows.push(Row::Entry {
            icon: Icon::Color(hex.to_lowercase()),
            title: hex.clone(),
            sub: t("Kliknij wartość, aby ją skopiować."),
            meter: None,
            value: String::new(),
            buttons: vec![Btn::new(t("Kopiuj"), Style::Icon, Act::Copy(hex.clone())).icon("copy")],
            open: None,
        });
        rows.push(Row::Buttons(vec![Btn::new(rgb.clone(), Style::Secondary, Act::Copy(rgb)), Btn::new(hsl.clone(), Style::Secondary, Act::Copy(hsl))]));
    }
    rows.push(tool("ruler", "Linijka", "Zmierz odległości i rozmiary elementów", Act::Send("devkit-mode".into(), json!("ruler"))));
    rows.push(tool("type", "Czcionki", "Sprawdź krój, rozmiar i kolor tekstu", Act::Send("devkit-mode".into(), json!("fonts"))));
    rows.push(tool("eye-off", "Ukryj element", "Kliknij baner lub okienko, aby zniknęło na stałe", Act::Send("hide-element".into(), Value::Null)));
    let history = if colors.is_empty() {
        vec![Row::Empty(t("Kolory pobrane pipetą pojawią się tutaj."))]
    } else {
        vec![
            Row::Buttons(colors.iter().map(|c| Btn::new(c.to_uppercase(), Style::Icon, Act::View(c.clone())).color(c)).collect()),
            Row::Buttons(vec![Btn::new(t("Wyczyść"), Style::Text, Act::Send("devkit-colors-clear".into(), Value::Null))]),
        ]
    };
    Page { title: t("Narzędzia twórcy"), lead: String::new(), actions: Vec::new(), cards: vec![card(None, None, rows), card(Some(t("Ostatnie kolory")), None, history)] }
}

/* --------------------------------------------------------- autofill picker */

fn autofill_pick(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let mut rows: Vec<Row> = s["x20"]["profiles"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, p)| {
            let field = |k: &str| p[k].as_str().filter(|v| !v.trim().is_empty()).map(str::to_string);
            let title = field("label").or_else(|| field("name")).or_else(|| field("email")).unwrap_or_else(|| t("Profil"));
            let sub = ["name", "email", "city"].iter().filter_map(|k| field(k)).collect::<Vec<_>>().join(" · ");
            let initial = title.chars().next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_else(|| "?".into());
            Row::Entry { icon: Icon::Glyph(initial), title, sub, meter: None, value: String::new(), buttons: Vec::new(), open: Some(Act::Send("autofill-fill".into(), json!(i))) }
        })
        .collect();
    rows.push(Row::Buttons(vec![Btn::new(t("Zarządzaj adresami"), Style::Text, Act::Send("navigate".into(), json!("orbit://autofill"))).icon("edit")]));
    Page { title: t("Wypełnij formularz"), lead: String::new(), actions: Vec::new(), cards: vec![card(None, None, rows)] }
}

/* -------------------------------------------------------------- tab search */

fn tab_search(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let words: Vec<String> = ui.value("q").unwrap_or("").to_lowercase().split_whitespace().map(str::to_string).collect();
    let tabs = s["tabs"].as_array().cloned().unwrap_or_default();
    let playing = if s["x18"]["media"]["playing"] == true { s["x18"]["media"]["id"].clone() } else { Value::Null };
    let mut rows = vec![Row::Search { id: "q".into(), placeholder: t("Szukaj w otwartych kartach") }];
    for tab in &tabs {
        let title = tab["title"].as_str().unwrap_or("");
        let url = tab["url"].as_str().unwrap_or("");
        let hay = format!("{title} {url}").to_lowercase();
        if !words.iter().all(|w| hay.contains(w.as_str())) {
            continue;
        }
        let mut badges = Vec::new();
        if !playing.is_null() && tab["id"] == playing {
            badges.push(t("Odtwarza dźwięk"));
        }
        if tab["muted"] == true {
            badges.push(t("Wyciszona"));
        }
        if tab["pinned"] == true {
            badges.push(t("Przypięta"));
        }
        if tab["frozen"] == true {
            badges.push(t("Zamrożona"));
        } else if tab["discarded"] == true || tab["sleeping"] == true {
            badges.push(t("Uśpiona"));
        }
        let short = url.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.");
        let sub = std::iter::once(short.to_string()).chain(badges).collect::<Vec<_>>().join(" · ");
        let current = tab["id"] == s["activeId"];
        rows.push(Row::Entry {
            icon: Icon::Site(url.to_string()),
            title: if title.is_empty() { url.to_string() } else { title.to_string() },
            sub,
            meter: None,
            value: if current { t("Bieżąca") } else { String::new() },
            buttons: vec![Btn::new(t("Zamknij kartę"), Style::Icon, Act::Send("close-tab".into(), tab["id"].clone())).icon("close")],
            open: Some(Act::Send("tab-search-pick".into(), tab["id"].clone())),
        });
    }
    if rows.len() == 1 {
        rows.push(Row::Empty(t("Brak kart pasujących do wyszukiwania.")));
    }
    Page { title: t("Szukaj w kartach"), lead: format!("{}: {}", t("Otwarte karty"), tabs.len()), actions: Vec::new(), cards: vec![card(None, None, rows)] }
}

/* ------------------------------------------------------- site permissions */

const PERMS: [(&str, &str, &str); 11] = [
    ("camera", "📷", "Używać kamery"),
    ("microphone", "🎤", "Używać mikrofonu"),
    ("geolocation", "📍", "Znać Twoją lokalizację"),
    ("notifications", "🔔", "Wyświetlać powiadomienia"),
    ("clipboard", "📋", "Odczytywać schowek"),
    ("downloads", "⬇", "Pobierać wiele plików"),
    ("files", "📁", "Edytować pliki na komputerze"),
    ("fonts", "🔤", "Używać czcionek z komputera"),
    ("midi", "🎹", "Sterować urządzeniami MIDI"),
    ("windows", "🪟", "Zarządzać oknami na ekranach"),
    ("sensors", "📳", "Używać czujników ruchu"),
];

fn site_permission(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let p = &s["x23"]["permission"];
    if !p.is_object() {
        return Page { title: String::new(), lead: String::new(), actions: Vec::new(), cards: Vec::new() };
    }
    let kind = p["kind"].as_str().unwrap_or("");
    let (glyph, label) = PERMS.iter().find(|(k, ..)| *k == kind).map(|(_, g, l)| (g.to_string(), t(l))).unwrap_or_else(|| ("🛡".into(), kind.to_string()));
    let origin = p["origin"].as_str().unwrap_or("");
    let host = Some(host_of(origin)).filter(|h| !h.is_empty()).unwrap_or_else(|| origin.to_string());
    let answer = |state: &str| Act::Send("perm23-answer".into(), json!({"req": p["req"], "state": state}));
    Page {
        title: format!("{host} {}", t("chce:")),
        lead: String::new(),
        actions: Vec::new(),
        cards: vec![card(
            None,
            None,
            vec![
                Row::Entry { icon: Icon::Glyph(glyph), title: label, sub: String::new(), meter: None, value: String::new(), buttons: Vec::new(), open: None },
                Row::Buttons(vec![
                    Btn::new(t("Zezwól"), Style::Primary, answer("allow")),
                    Btn::new(t("Blokuj"), Style::Secondary, answer("deny")),
                    Btn::new(t("Zapytaj później"), Style::Text, answer("ask")),
                ]),
            ],
        )],
    }
}

/// Closing the question leaves the choice for later, like the web page's Escape.
fn permission_closing(s: &Value) -> Option<(String, Value)> {
    let req = s["x23"]["permission"].get("req")?.clone();
    Some(("perm23-answer".into(), json!({"req": req, "state": "ask"})))
}

/* ----------------------------------------------------------- page prompts */

/// The prompt's answer form is "ok:<flags>": b = block more windows, r = remember.
fn prompt(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let Some(p) = s["x25"]["prompt"].as_object().map(|o| Value::Object(o.clone())) else {
        return Page { title: String::new(), lead: String::new(), actions: Vec::new(), cards: Vec::new() };
    };
    let kind = p["kind"].as_str().unwrap_or("");
    let host = p["origin"].as_str().map(host_of).filter(|h| !h.is_empty()).unwrap_or_else(|| t("Ta strona"));
    let id = p["id"].clone();
    // the switches belong to this prompt only: the view is "<id>:<flags>"
    let flags = ui.view.strip_prefix(&format!("{id}:")).unwrap_or("").to_string();
    let form = format!("ok:{flags}");
    let flag = |c: char, label: &str| {
        let on = flags.contains(c);
        let next: String = if on { flags.chars().filter(|x| *x != c).collect() } else { format!("{flags}{c}") };
        Row::Switch { title: t(label), sub: String::new(), on, act: Act::View(format!("{id}:{next}")) }
    };
    let cancel = |label: &str, extra: Value| {
        let mut v = json!({"id": id, "ok": false});
        if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
            o.extend(e.clone());
        }
        Btn::new(t(label), Style::Secondary, Act::Send("prompt25-answer".into(), v))
    };
    let ok = |label: &str, style: Style| Btn::new(t(label), style, Act::Submit(form.clone()));
    let mut rows = Vec::new();
    let title;
    match kind {
        "alert" | "confirm" | "prompt" => {
            title = format!("{host} {}", t("pisze:"));
            rows.push(Row::Text { text: p["message"].as_str().unwrap_or("").to_string(), muted: false });
            if kind == "prompt" {
                rows.push(Row::Form {
                    id: form.clone(),
                    fields: vec![Field::Text { id: "answer".into(), placeholder: t("Odpowiedź"), value: p["text"].as_str().unwrap_or("").to_string(), grow: 1.0, secret: false }],
                    submit: Btn::new("", Style::Primary, Act::Submit(form.clone())),
                    error: None,
                });
            }
            rows.push(flag('b', "Nie pozwalaj tej stronie otwierać kolejnych okien"));
            let mut b = vec![ok("OK", Style::Primary)];
            if kind != "alert" {
                b.push(cancel("Anuluj", json!({"block": flags.contains('b')})));
            }
            rows.push(Row::Buttons(b));
        }
        "leave" => {
            title = t("Opuścić stronę?");
            rows.push(Row::Text { text: t("Wprowadzone zmiany mogą nie zostać zapisane."), muted: true });
            rows.push(Row::Buttons(vec![ok("Opuść", Style::Danger), cancel("Zostań", json!({}))]));
        }
        "auth" => {
            title = format!("{} · {host}", t("Zaloguj się"));
            if let Some(realm) = p["realm"].as_str().filter(|r| !r.is_empty()) {
                rows.push(Row::Text { text: t("Witryna prosi o dane logowania: {realm}").replace("{realm}", realm), muted: true });
            }
            if p["origin"].as_str().is_some_and(|o| o.starts_with("http:")) {
                rows.push(Row::Text { text: t("Połączenie z tą witryną nie jest prywatne."), muted: false });
            }
            rows.push(Row::Form {
                id: form.clone(),
                fields: vec![Field::Text { id: "user".into(), placeholder: t("Nazwa użytkownika"), value: String::new(), grow: 1.0, secret: false }],
                submit: Btn::new("", Style::Primary, Act::Submit(form.clone())),
                error: None,
            });
            rows.push(Row::Form {
                id: form.clone(),
                fields: vec![Field::Text { id: "pass".into(), placeholder: t("Hasło"), value: String::new(), grow: 1.0, secret: true }],
                submit: Btn::new("", Style::Primary, Act::Submit(form.clone())),
                error: None,
            });
            rows.push(Row::Buttons(vec![ok("Zaloguj się", Style::Primary), cancel("Anuluj", json!({}))]));
        }
        "external" => {
            title = t("Otworzyć aplikację?");
            rows.push(Row::Text { text: format!("{host} {} {}:", t("chce otworzyć aplikację dla linków"), p["scheme"].as_str().unwrap_or("")), muted: false });
            rows.push(flag('r', "Zawsze zezwalaj tej stronie na otwieranie takich linków"));
            rows.push(Row::Buttons(vec![ok("Otwórz aplikację", Style::Primary), cancel("Anuluj", json!({}))]));
        }
        "password" => {
            let update = p["update"] == true;
            title = format!("{} · {host}", t(if update { "Zaktualizować hasło?" } else { "Zapisać hasło?" }));
            rows.push(Row::Form {
                id: form.clone(),
                fields: vec![Field::Text { id: "user".into(), placeholder: t("Nazwa użytkownika"), value: p["user"].as_str().unwrap_or("").to_string(), grow: 1.0, secret: false }],
                submit: Btn::new("", Style::Primary, Act::Submit(form.clone())),
                error: None,
            });
            rows.push(Row::Text { text: "••••••••••".into(), muted: true });
            rows.push(Row::Text { text: t("Hasło zostanie zaszyfrowane i zapisane tylko na tym komputerze."), muted: true });
            rows.push(Row::Buttons(vec![
                ok(if update { "Aktualizuj" } else { "Zapisz" }, Style::Primary),
                cancel("Nie teraz", json!({})),
                Btn::new(t("Nigdy dla tej strony"), Style::Text, Act::Send("prompt25-answer".into(), json!({"id": id, "ok": false, "never": true}))),
            ]));
        }
        _ => {
            title = host.clone();
        }
    }
    Page { title, lead: String::new(), actions: Vec::new(), cards: vec![card(None, None, rows)] }
}

fn prompt_submit(form: &str, v: &HashMap<String, String>, s: &Value) -> Result<(String, Value), String> {
    let Some(flags) = form.strip_prefix("ok:") else { return Err(String::new()) };
    let p = &s["x25"]["prompt"];
    let mut out = json!({"id": p["id"], "ok": true});
    match p["kind"].as_str().unwrap_or("") {
        "alert" | "confirm" | "prompt" => {
            out["block"] = json!(flags.contains('b'));
            if p["kind"] == "prompt" {
                out["text"] = json!(v.get("answer").cloned().unwrap_or_default());
            }
        }
        "auth" => {
            out["user"] = json!(v.get("user").cloned().unwrap_or_default());
            out["pass"] = json!(v.get("pass").cloned().unwrap_or_default());
        }
        "external" => out["remember"] = json!(flags.contains('r')),
        "password" => out["user"] = json!(v.get("user").cloned().unwrap_or_default()),
        _ => {}
    }
    Ok(("prompt25-answer".into(), out))
}

/// Closing a prompt answers it as Esc does on the web: OK for an alert, cancel otherwise.
fn prompt_closing(s: &Value) -> Option<(String, Value)> {
    let p = &s["x25"]["prompt"];
    let id = p.get("id")?.clone();
    Some(("prompt25-answer".into(), json!({"id": id, "ok": p["kind"] == "alert"})))
}

/* ------------------------------------------------------------ error pages */

/// One kind of error page: (kind, symbol, danger, title, text, tips, search).
type ErrorKind = (&'static str, &'static str, bool, &'static str, &'static str, &'static [&'static str], bool);
const ERRORS: [ErrorKind; 12] = [
    ("offline", "📡", false, "Brak połączenia z internetem", "Orbit nie może połączyć się z siecią.", &["Sprawdź kabel sieciowy, modem lub router.", "Połącz się ponownie z Wi-Fi.", "Wyłącz tryb samolotowy, jeśli jest włączony."], false),
    ("dns", "🔍", false, "Nie można znaleźć tej strony", "Nie udało się znaleźć serwera {host}.", &["Sprawdź, czy w adresie nie ma literówki.", "Jeśli adres jest dobry, strona mogła przestać działać."], true),
    ("timeout", "⏱", false, "Strona nie odpowiada", "{host} odpowiada zbyt długo.", &["Spróbuj ponownie za chwilę.", "Strona może być przeciążona albo wyłączona."], false),
    ("unreachable", "🔗", false, "Nie można połączyć się ze stroną", "Serwer {host} jest nieosiągalny.", &["Sprawdź połączenie z internetem.", "Jeśli używasz VPN lub proxy, sprawdź ich ustawienia."], false),
    ("refused", "🔗", false, "Nie można połączyć się ze stroną", "{host} odmówił połączenia.", &["Strona może być chwilowo wyłączona.", "Jeśli używasz VPN, zapory lub proxy, sprawdź ich ustawienia."], false),
    ("reset", "🔗", false, "Połączenie zostało przerwane", "Połączenie z {host} zostało nagle zerwane.", &["Spróbuj ponownie.", "Sprawdź połączenie z internetem."], false),
    ("bad", "📄", false, "Ta strona nie działa", "{host} wysłał nieprawidłową odpowiedź.", &["Spróbuj ponownie za chwilę."], false),
    ("redirect", "📄", false, "Ta strona przekierowuje zbyt wiele razy", "{host} przekierowuje w kółko.", &["Usuń ciasteczka tej strony w ustawieniach witryny i spróbuj ponownie."], false),
    ("auth", "🔒", false, "Ta strona wymaga logowania", "Nie udało się zalogować do {host}.", &["Sprawdź nazwę użytkownika i hasło."], false),
    ("cert", "🛡", true, "Połączenie nie jest prywatne", "Ktoś może próbować wykraść Twoje dane z {host}, na przykład hasła, wiadomości lub dane kart.", &[], false),
    ("phish", "⚠", true, "Ta strona może być niebezpieczna", "Adres {host} wygląda podobnie do {real}. Takie strony często podszywają się pod znane serwisy, aby wyłudzić hasła lub pieniądze.", &[], false),
    ("generic", "📄", false, "Nie można otworzyć tej strony", "Coś poszło nie tak podczas wczytywania {host}.", &["Spróbuj ponownie."], false),
];
const CERT_REASONS: [&str; 5] = [
    "Certyfikat tej strony należy do innego adresu.",
    "Certyfikat tej strony wygasł albo zegar komputera jest źle ustawiony.",
    "Certyfikat klienta zawiera błędy.",
    "Certyfikat tej strony został unieważniony.",
    "Certyfikat tej strony jest nieprawidłowy.",
];

/// Closing the error page leaves it like "Wróć" does; otherwise it would open again at once.
fn error_closing(_: &Value) -> Option<(String, Value)> {
    Some(("error29-back".into(), Value::Null))
}

/// Orbit's own error page for the active tab, as the shell drew it.
/// The view "details" opens the details of a dangerous page.
fn error_page(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let tab = s["tabs"].as_array().and_then(|a| a.iter().find(|x| x["id"] == s["activeId"])).cloned().unwrap_or(Value::Null);
    let e = &s["x29"]["error"];
    let kind = e["kind"].as_str().unwrap_or("generic");
    let k = ERRORS.iter().find(|x| x.0 == kind).unwrap_or(&ERRORS[11]);
    let url = tab["url"].as_str().unwrap_or("");
    let host = e["host"].as_str().filter(|h| !h.is_empty()).map(str::to_string).unwrap_or_else(|| host_of(url));
    let real = e["real"].as_str().unwrap_or("");
    let shown_host = if host.is_empty() { t("tej strony") } else { host.clone() };
    let fill = |x: &str| t(x).replace("{host}", &shown_host).replace("{real}", real);
    let code = e["code"].as_str().map(str::to_string).unwrap_or_else(|| match kind {
        "phish" => "ORBIT_LOOKALIKE_SITE".into(),
        "offline" => "ERR_INTERNET_DISCONNECTED".into(),
        _ => String::new(),
    });
    let mut rows = vec![Row::Entry { icon: Icon::Glyph(k.1.into()), title: if host.is_empty() { url.to_string() } else { host.clone() }, sub: code, meter: None, value: String::new(), buttons: Vec::new(), open: None }];
    if kind == "cert" {
        if let Some(reason) = e["status"].as_u64().and_then(|n| CERT_REASONS.get((n as usize).wrapping_sub(1))) {
            rows.push(Row::Text { text: format!("• {}", t(reason)), muted: false });
        }
    }
    for tip in k.5 {
        rows.push(Row::Text { text: format!("• {}", t(tip)), muted: false });
    }
    let mut buttons = Vec::new();
    if !k.2 {
        buttons.push(Btn::new(t("Spróbuj ponownie"), Style::Primary, Act::Send("navigate".into(), json!(url))));
        buttons.push(Btn::new(t("Wróć na start"), Style::Secondary, Act::Send("home".into(), Value::Null)));
        if k.6 && !host.is_empty() {
            buttons.push(Btn::new(t("Wyszukaj w sieci"), Style::Secondary, Act::Send("navigate".into(), json!(host.trim_start_matches("www.")))));
        }
    } else if kind == "phish" {
        buttons.push(Btn::new(fill("Przejdź do {real}"), Style::Primary, Act::Send("error29-real".into(), Value::Null)));
        buttons.push(Btn::new(t("Wróć"), Style::Secondary, Act::Send("error29-back".into(), Value::Null)));
    } else {
        buttons.push(Btn::new(t("Wróć w bezpieczne miejsce"), Style::Primary, Act::Send("error29-back".into(), Value::Null)));
    }
    let details = ui.view == "details";
    if k.2 {
        buttons.push(Btn::new(t(if details { "Ukryj szczegóły" } else { "Szczegóły" }), Style::Text, Act::View(if details { String::new() } else { "details".into() })));
    }
    rows.push(Row::Buttons(buttons));
    let mut cards = vec![card(None, None, rows)];
    if k.2 && details {
        let note = if kind == "phish" {
            fill("Orbit porównuje adresy stron ze znanymi serwisami. {host} nie należy do {real}, choć jego nazwa jest bardzo podobna.")
        } else {
            fill("Serwer {host} nie potwierdził swojej tożsamości. Jeśli otworzysz stronę, Orbit nie ochroni wpisywanych danych.")
        };
        let go = if kind == "phish" { fill("Wiem, co robię – otwórz {host}") } else { fill("Przejdź do {host} (niebezpieczne)") };
        cards.push(card(None, None, vec![Row::Text { text: note, muted: true }, Row::Buttons(vec![Btn::new(go, Style::Danger, Act::Send("error29-continue".into(), Value::Null))])]));
    }
    Page { title: t(k.3), lead: fill(k.4), actions: Vec::new(), cards }
}

const LANGUAGES: [(&str, &str); 8] = [("pl", "Polski"), ("en", "English"), ("de", "Deutsch"), ("fr", "Français"), ("es", "Español"), ("it", "Italiano"), ("uk", "Українська"), ("ja", "日本語")];

fn translate(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let start = if LANGUAGES.iter().any(|(c, _)| ui.lang.starts_with(c)) { &ui.lang[..2] } else { "en" };
    let on = s["x19"]["translateSelection"] != false;
    Page {
        title: t("Tłumacz stronę"),
        lead: t("Google Translate otworzy przetłumaczoną wersję publicznej strony."),
        actions: Vec::new(),
        cards: vec![card(
            None,
            None,
            vec![
                Row::Select {
                    title: t("Język docelowy"),
                    sub: String::new(),
                    field: Field::Choice { id: "go:lang".into(), options: LANGUAGES.iter().map(|(c, l)| (c.to_string(), l.to_string())).collect(), selected: start.to_string() },
                },
                Row::Text { text: t("Po kliknięciu adres strony zostanie przekazany Google. Treści wymagające logowania mogą być niedostępne."), muted: true },
                Row::Buttons(vec![
                    Btn::new(t("Przetłumacz"), Style::Primary, Act::Submit("go".into())),
                    Btn::new(t("Wróć do oryginału"), Style::Secondary, Act::Send("translate-original".into(), Value::Null)),
                ]),
                Row::Switch { title: t("Pokazuj przycisk tłumaczenia po zaznaczeniu tekstu"), sub: String::new(), on, act: Act::Send("translate-selection".into(), json!(!on)) },
            ],
        )],
    }
}

fn translate_submit(form: &str, v: &HashMap<String, String>, _: &Value) -> Result<(String, Value), String> {
    match (form, v.get("go:lang")) {
        ("go", Some(lang)) => Ok(("translate-page".into(), json!(lang))),
        _ => Err(String::new()),
    }
}

/// The split picker's layout lives in the view: "" (right), "left", "top" or "bottom".
fn split_picker(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let layout = if ui.view.is_empty() { "right" } else { ui.view.as_str() };
    let pick = json!({"side": if matches!(layout, "left" | "top") { "left" } else { "right" }, "vertical": matches!(layout, "top" | "bottom")});
    let choice = |v: &str, label: &str| Btn::new(t(label), if layout == v { Style::Primary } else { Style::Secondary }, Act::View(if v == "right" { String::new() } else { v.to_string() }));
    let q = ui.value("q").unwrap_or("").trim().to_string();
    let ql = q.to_lowercase();
    let context = &s["contextTab"];
    let mut rows = vec![
        Row::Buttons(vec![choice("right", "Po prawej"), choice("left", "Po lewej"), choice("bottom", "Na dole"), choice("top", "Na górze")]),
        Row::Search { id: "q".into(), placeholder: t("Szukaj karty lub wpisz adres") },
    ];
    for tab in s["tabs"].as_array().into_iter().flatten() {
        let url = tab["url"].as_str().unwrap_or("");
        if &tab["id"] == context || tab["frozen"] == true || url.starts_with("orbit:") {
            continue;
        }
        let title = tab["title"].as_str().filter(|x| !x.is_empty()).map(str::to_string).unwrap_or_else(|| host_of(url));
        if !ql.is_empty() && !format!("{title} {url}").to_lowercase().contains(&ql) {
            continue;
        }
        let mut v = pick.clone();
        v["id"] = tab["id"].clone();
        rows.push(Row::Entry { icon: Icon::Site(url.to_string()), title, sub: host_of(url), meter: None, value: String::new(), buttons: Vec::new(), open: Some(Act::Send("split-pick".into(), v)) });
    }
    if !q.is_empty() {
        let mut v = pick.clone();
        v["url"] = json!(q);
        let web = q.contains("://") || (q.contains('.') && !q.contains(' '));
        rows.push(Row::Entry { icon: Icon::Symbol(if web { "globe" } else { "search" }), title: q.clone(), sub: t("Otwórz obok w nowej karcie"), meter: None, value: String::new(), buttons: Vec::new(), open: Some(Act::Send("split-new".into(), v)) });
    }
    if !rows.iter().any(|r| matches!(r, Row::Entry { .. })) {
        rows.push(Row::Empty(t("Wpisz adres, aby otworzyć nową stronę obok.")));
    }
    Page { title: t("Podzielony widok"), lead: String::new(), actions: Vec::new(), cards: vec![card(None, None, rows)] }
}

const GROUP_COLORS: [(&str, &str); 6] = [("blue", "Błękit"), ("violet", "Fiolet"), ("rose", "Róż"), ("amber", "Bursztyn"), ("green", "Zieleń"), ("cyan", "Turkus")];

fn group_edit(s: &Value, ui: &Ui) -> Page {
    let t = |k: &str| ui.t(k);
    let tools = &s["tools"];
    let groups = tools["groups"].as_array().cloned().unwrap_or_default();
    let editing = &tools["editGroup"];
    let g = groups.iter().find(|g| &g["id"] == editing && !editing.is_null()).cloned();
    let context = &s["contextTab"];
    let in_group = s["tabs"].as_array().into_iter().flatten().any(|x| &x["id"] == context && !x["group"].is_null());
    let mut rows = vec![Row::Form {
        id: "group".into(),
        fields: vec![
            Field::Text { id: "group:name".into(), placeholder: t("Na przykład: Inspiracje"), value: g.as_ref().and_then(|g| g["name"].as_str()).unwrap_or("").to_string(), grow: 1.0, secret: false },
        ],
        submit: Btn::new("", Style::Primary, Act::Submit("group".into())),
        error: None,
    }];
    rows.push(Row::Select {
        title: t("Kolor"),
        sub: String::new(),
        field: Field::Choice {
            id: "group:color".into(),
            options: GROUP_COLORS.iter().map(|(c, l)| (c.to_string(), t(l))).collect(),
            selected: g.as_ref().and_then(|g| g["color"].as_str()).filter(|c| GROUP_COLORS.iter().any(|(x, _)| x == c)).unwrap_or("blue").to_string(),
        },
    });
    let mut buttons = vec![Btn::new(t("Zapisz grupę"), Style::Primary, Act::Submit("group".into()))];
    if g.is_some() || in_group {
        let act = if g.is_some() { Act::Send("group-remove".into(), editing.clone()) } else { Act::Send("group-assign".into(), json!({"id": null})) };
        buttons.push(Btn::new(t("Rozgrupuj"), Style::Secondary, act));
    }
    rows.push(Row::Buttons(buttons));
    for other in groups.iter().filter(|x| Some(*x) != g.as_ref()) {
        rows.push(Row::Entry {
            icon: Icon::Symbol("forward"),
            title: format!("{}: {}", t("Przenieś do"), other["name"].as_str().unwrap_or("")),
            sub: String::new(),
            meter: None,
            value: String::new(),
            buttons: Vec::new(),
            open: Some(Act::Send("group-assign".into(), json!({"id": other["id"], "tabId": context}))),
        });
    }
    if g.is_some() {
        rows.push(Row::Buttons(vec![Btn::new(t("Zamknij grupę kart"), Style::Danger, Act::Send("group-close".into(), editing.clone())).ask(t("Zamknąć wszystkie karty w tej grupie?"))]));
    }
    Page { title: t(if g.is_some() { "Grupa kart" } else { "Nowa grupa" }), lead: String::new(), actions: Vec::new(), cards: vec![card(None, None, rows)] }
}

fn group_submit(form: &str, v: &HashMap<String, String>, s: &Value) -> Result<(String, Value), String> {
    if form != "group" {
        return Err(String::new());
    }
    let name = v.get("group:name").map(|n| n.trim().chars().take(40).collect::<String>()).unwrap_or_default();
    if name.is_empty() {
        return Err(crate::newtab30::t(s["preferences"]["uiLanguage"].as_str().unwrap_or("pl"), "Podaj nazwę grupy."));
    }
    Ok(("group-save".into(), json!({"id": s["tools"]["editGroup"], "name": name, "color": v.get("group:color").cloned().unwrap_or_else(|| "blue".into())})))
}

trait Titled {
    fn titled(self, title: String) -> Self;
}
impl Titled for Card {
    fn titled(mut self, title: String) -> Self {
        self.title = Some(title);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pl() -> Ui {
        Ui { lang: "pl".into(), ..Default::default() }
    }
    fn rows(p: &Page) -> Vec<&Row> {
        p.cards.iter().flat_map(|c| &c.rows).collect()
    }

    #[test]
    fn passwords_list_edit_and_save() {
        let s = json!({"x25": {"enabled": true, "logins": [
            {"id": 7, "origin": "https://example.com", "host": "example.com", "user": "ala"},
            {"id": 9, "origin": "https://wiki.test", "host": "wiki.test", "user": ""}
        ], "never": ["https://never.test"], "revealed": {"id": 7, "text": "sekret"}}});
        let mut ui = pl();
        let p = passwords(&s, &ui);
        let entries: Vec<_> = rows(&p).into_iter().filter_map(|r| if let Row::Entry { title, value, .. } = r { Some((title.clone(), value.clone())) } else { None }).collect();
        assert_eq!(entries[0], ("example.com".into(), "sekret".into()));
        assert_eq!(entries[1].1, "••••••••");
        assert_eq!(p.cards.len(), 3);
        ui.values.insert("q".into(), "wiki".into());
        assert_eq!(rows(&passwords(&s, &ui)).iter().filter(|r| matches!(r, Row::Entry { .. })).count(), 2); // wiki + never list
        ui.view = "edit:9".into();
        let p = passwords(&s, &ui);
        assert!(rows(&p).iter().any(|r| matches!(r, Row::Form { id, .. } if id == "edit:9")));
        let v = HashMap::from([("user:9".to_string(), "jan".to_string()), ("pass:9".to_string(), "x".to_string())]);
        assert_eq!(passwords_submit("edit:9", &v, &s).unwrap(), ("pw25-edit".into(), json!({"id": 9, "user": "jan", "pass": "x"})));
    }

    #[test]
    fn autofill_profiles_form_and_saving() {
        let s = json!({"x20": {"profiles": [{"label": "Dom", "name": "Jan Kowalski", "city": "Kraków", "postal": "30-001"}]}});
        let mut ui = pl();
        let p = autofill(&s, &ui);
        assert!(rows(&p).iter().any(|r| matches!(r, Row::Entry { title, sub, .. } if title == "Dom" && sub.contains("30-001 Kraków"))));
        ui.view = "edit:0".into();
        let p = autofill(&s, &ui);
        let forms = rows(&p).into_iter().filter(|r| matches!(r, Row::Form { id, .. } if id == "edit:0")).count();
        assert_eq!(forms, 4);
        let mut v = HashMap::new();
        assert!(autofill_submit("new", &v, &s).is_err());
        v.insert("edit:0:city".to_string(), " Gdańsk ".to_string());
        let (a, data) = autofill_submit("edit:0", &v, &s).unwrap();
        assert_eq!(a, "autofill-save");
        assert_eq!(data["city"], "Gdańsk");
        assert_eq!(data["index"], 0);
    }

    #[test]
    fn phone_shows_the_code_and_the_last_sync() {
        let s = json!({"x26": {"running": true, "address": "192.168.1.5:4000", "qr": ["101", "010", "101"], "last": {"device": "Pixel", "time": 0, "tabs": [{"url": "https://example.com", "title": "Ex"}]}}});
        let p = phone(&s, &pl());
        assert!(matches!(p.cards[0].rows[0], Row::Qr(ref q) if q.len() == 3));
        assert!(rows(&p).iter().any(|r| matches!(r, Row::Text { text, .. } if text.contains("192.168.1.5:4000"))));
        assert_eq!(p.cards[2].title.as_deref(), Some("Pixel"));
        assert_eq!(find("phone").unwrap().opened, Some("phone26-open"));
    }

    #[test]
    fn import_steps() {
        let s = json!({"import": {"sources": [{"id": "c1", "browserName": "Chrome", "profile": "Osoba 1"}],
            "scan": {"id": "c1", "name": "Chrome · Osoba 1", "bookmarks": 12, "history": 0, "sessions": 3, "shortcuts": [{"title": "Wiki", "url": "https://wiki.test"}]}}});
        let mut ui = pl();
        let p = import(&s, &ui);
        assert!(rows(&p).iter().any(|r| matches!(r, Row::Entry { title, open: Some(Act::Many(_)), .. } if title == "Chrome")));
        ui.view = "what:auto:c1".into();
        let p = import(&s, &ui);
        let on: Vec<bool> = rows(&p).iter().filter_map(|r| if let Row::Switch { on, .. } = r { Some(*on) } else { None }).collect();
        assert_eq!(on, vec![true, true, true]); // history is empty: no switch
        let run = rows(&p).into_iter().find_map(|r| if let Row::Buttons(b) = r { b.first().cloned() } else { None }).unwrap();
        let Act::Many(acts) = run.act else { panic!() };
        assert_eq!(acts[0], Act::Send("import-run".into(), json!({"id": "c1", "bookmarks": true, "history": false, "sessions": true, "shortcuts": true})));
        ui.view = "what:b:c1".into();
        let p = import(&s, &ui);
        let switches: Vec<(bool, Act)> = rows(&p).iter().filter_map(|r| if let Row::Switch { on, act, .. } = r { Some((*on, act.clone())) } else { None }).collect();
        assert_eq!(switches[0], (true, Act::View("what:-:c1".into())));
        assert_eq!(switches[1], (false, Act::View("what:bs:c1".into())));
    }

    #[test]
    fn extensions_list_and_review() {
        let s = json!({"extensions": {"supported": true, "busy": false, "items": [{"id": "abc", "name": "Dark", "enabled": true, "options": true}],
            "preview": {"name": "New", "version": "1.0", "verified": true, "permissions": ["tabs", "<all_urls>", "*://*/*"]}}, "preferences": {"pinnedExtensions": ["abc"]}});
        let p = extensions(&s, &pl());
        let perms = rows(&p).iter().filter(|r| matches!(r, Row::Text { text, .. } if text.starts_with('•'))).count();
        assert_eq!(perms, 2);
        assert!(rows(&p).iter().any(|r| matches!(r, Row::Entry { buttons, .. } if buttons.iter().any(|b| b.label == "Odepnij") && buttons.iter().any(|b| b.label == "Opcje"))));
        assert_eq!(extensions_submit("store", &HashMap::from([("url".to_string(), " https://x ".to_string())]), &s).unwrap(), ("extension-store".into(), json!("https://x")));
    }

    #[test]
    fn control_resources_tabs_and_socials() {
        let s = json!({
            "preferences": {"ramBudgetEnabled": true, "ramBudgetMiB": 1024, "cpuLimitEnabled": false, "cpuLimitPercent": 50, "theme": "dark",
                "socialShortcuts": [{"id": "d", "name": "Discord", "url": "https://discord.com/app", "icon": "discord"}]},
            "resources": {"sample": {"at": 5, "complete": true, "workingSetMiB": 812.4, "privateMiB": 600.0, "processCount": 7, "engineCpuPercent": 3.25, "cpuPercent": 4.0},
                "ram": {"active": true, "limitMiB": 1024}, "cpu": {"active": false}},
            "tabs": [{"id": 1, "title": "Start", "url": "orbit://newtab"}, {"id": 2, "title": "Wiki", "url": "https://wiki.test/a", "sleeping": true}],
            "activeId": 1, "social": {"panels": [{"id": "d"}], "activeId": null}
        });
        let p = control(&s, &pl());
        assert!(matches!(&p.cards[0].rows[0], Row::Big { value, caption } if value == "812 MiB" && caption.starts_with("Limit 1024 MiB")));
        let tabs: Vec<_> = p.cards[2].rows.iter().filter_map(|r| if let Row::Entry { sub, buttons, .. } = r { Some((sub.clone(), buttons[1].enabled)) } else { None }).collect();
        assert_eq!(tabs, vec![("orbit://newtab · Bieżąca".to_string(), false), ("wiki.test · Uśpiona".to_string(), false)]);
        let v = HashMap::from([("social-name".to_string(), "Insta".to_string()), ("social-url".to_string(), "http://x.test".to_string())]);
        assert!(control_submit("social", &v, &s).is_err());
        let v = HashMap::from([("social-name".to_string(), "Insta".to_string()), ("social-url".to_string(), "https://instagram.com".to_string())]);
        let (a, out) = control_submit("social", &v, &s).unwrap();
        assert_eq!(a, "preferences");
        assert_eq!(out["socialShortcuts"].as_array().unwrap().len(), 2);
        assert_eq!(control_submit("ram", &HashMap::from([("ram".to_string(), "2048".to_string())]), &s).unwrap().1, json!({"ramBudgetMiB": 2048}));
    }

    #[test]
    fn popups_translate_split_and_groups() {
        let s = json!({"x19": {"translateSelection": false}, "contextTab": 1,
            "tabs": [{"id": 1, "title": "A", "url": "https://a.test"}, {"id": 2, "title": "B", "url": "https://b.test", "group": 9}, {"id": 3, "title": "N", "url": "orbit://newtab"}],
            "tools": {"editGroup": 9, "groups": [{"id": 9, "name": "Praca", "color": "rose"}, {"id": 10, "name": "Dom", "color": "green"}]}});
        let mut ui = pl();
        assert_eq!(translate_submit("go", &HashMap::from([("go:lang".to_string(), "de".to_string())]), &s).unwrap(), ("translate-page".into(), json!("de")));
        assert!(rows(&translate(&s, &ui)).iter().any(|r| matches!(r, Row::Switch { on: false, .. })));
        ui.view = "top".into();
        let p = split_picker(&s, &ui);
        let picks: Vec<Act> = rows(&p).into_iter().filter_map(|r| if let Row::Entry { open: Some(a), .. } = r { Some(a.clone()) } else { None }).collect();
        assert_eq!(picks, vec![Act::Send("split-pick".into(), json!({"id": 2, "side": "left", "vertical": true}))]);
        ui.values.insert("q".into(), "example.com".into());
        assert!(rows(&split_picker(&s, &ui)).iter().any(|r| matches!(r, Row::Entry { open: Some(Act::Send(a, v)), .. } if a == "split-new" && v["url"] == "example.com")));
        let p = group_edit(&s, &pl());
        assert!(matches!(&p.cards[0].rows[1], Row::Select { field: Field::Choice { selected, .. }, .. } if selected == "rose"));
        assert!(rows(&p).iter().any(|r| matches!(r, Row::Entry { title, .. } if title == "Przenieś do: Dom")));
        let v = HashMap::from([("group:name".to_string(), " Nowa ".to_string()), ("group:color".to_string(), "cyan".to_string())]);
        assert_eq!(group_submit("group", &v, &s).unwrap(), ("group-save".into(), json!({"id": 9, "name": "Nowa", "color": "cyan"})));
    }

    #[test]
    fn mixer_rows_and_sliders() {
        let s = json!({"x28": {"audio": [{"id": 4, "title": "Radio", "url": "https://radio.test", "volume": 60, "muted": true, "playing": true}]}});
        let p = mixer(&s, &pl());
        assert!(matches!(&p.cards[0].rows[0], Row::Entry { buttons, .. } if buttons[0].icon == Some("volume-off")));
        assert_eq!(p.cards[0].rows[1], Row::Slider { value: 60, action: "volume28".into(), payload: json!({"id": 4}), key: "volume".into() });
        assert!(matches!(&mixer(&json!({}), &pl()).cards[0].rows[0], Row::Empty(_)));
    }

    #[test]
    fn appearance_choices_save_at_once() {
        let s = json!({"preferences": {"wallpaper": "orion", "browserColor": "plum", "theme": "dark", "shortcutRows": 2, "showShortcuts": true}});
        let p = appearance(&s, &pl());
        assert!(rows(&p).iter().any(|r| matches!(r, Row::Buttons(b) if b[0].label.contains("ESA/NASA/JPL-Caltech"))));
        assert_eq!(appearance_submit("wallpaper", &HashMap::from([("wallpaper".to_string(), "moon".to_string())]), &s).unwrap().1, json!({"wallpaper": "moon"}));
        assert_eq!(appearance_submit("shortcutRows", &HashMap::from([("shortcutRows".to_string(), "3".to_string())]), &s).unwrap().1, json!({"shortcutRows": 3}));
    }

    #[test]
    fn bookmark_folder_questions() {
        let s = json!({"x22": {"ctx": {"kind": "folder", "path": "Praca/Dział", "title": "Dział", "count": 4}}});
        let mut ui = pl();
        ui.view = "rename".into();
        assert!(matches!(&rows(&bookmark_menu(&s, &ui))[0], Row::Form { fields, .. } if matches!(&fields[0], Field::Text { value, .. } if value == "Dział")));
        let v = HashMap::from([("rename:name".to_string(), " Zespół ".to_string())]);
        assert_eq!(bookmark_menu_submit("rename", &v, &s).unwrap(), ("bm22-folder-rename".into(), json!({"path": "Praca/Dział", "name": "Zespół"})));
        assert!(bookmark_menu_submit("new", &HashMap::new(), &s).is_err());
        ui.view = "delete".into();
        assert!(rows(&bookmark_menu(&s, &ui)).iter().any(|r| matches!(r, Row::Buttons(b) if b[0].act == Act::Send("bm22-folder-delete".into(), json!("Praca/Dział")))));
    }

    #[test]
    fn devkit_shows_colors_like_the_web_page() {
        assert_eq!(color_forms("#336699").unwrap(), ("rgb(51, 102, 153)".into(), "hsl(210, 50%, 40%)".into()));
        assert_eq!(color_forms("#ffffff").unwrap().1, "hsl(0, 0%, 100%)");
        assert!(color_forms("blue").is_none());
        let s = json!({"x19": {"colors": ["#ff0000", "#336699"]}});
        let mut ui = pl();
        let p = devkit(&s, &ui);
        assert!(rows(&p).iter().any(|r| matches!(r, Row::Entry { title, .. } if title == "#FF0000")));
        ui.view = "#336699".into();
        let p = devkit(&s, &ui);
        assert!(rows(&p).iter().any(|r| matches!(r, Row::Buttons(b) if b[0].act == Act::Copy("rgb(51, 102, 153)".into()))));
        assert!(rows(&p).iter().any(|r| matches!(r, Row::Buttons(b) if b.len() == 2 && b[1].color == Some((0x33, 0x66, 0x99)))));
        assert!(rows(&devkit(&json!({}), &pl())).iter().any(|r| matches!(r, Row::Empty(_))));
    }

    #[test]
    fn autofill_pick_lists_profiles() {
        let s = json!({"x20": {"profiles": [{"label": "Dom", "name": "Jan Testowy", "email": "jan@example.test", "city": "Kraków"}, {"label": "", "name": "", "email": "firma@example.test"}]}});
        let p = autofill_pick(&s, &pl());
        let r = rows(&p);
        assert!(matches!(r[0], Row::Entry { title, sub, open: Some(Act::Send(a, v)), .. } if title == "Dom" && sub == "Jan Testowy · jan@example.test · Kraków" && a == "autofill-fill" && *v == json!(0)));
        assert!(matches!(r[1], Row::Entry { title, icon: Icon::Glyph(g), .. } if title == "firma@example.test" && g == "F"));
    }

    #[test]
    fn tab_search_filters_by_every_word() {
        let s = json!({"activeId": 2, "x18": {"media": {"playing": true, "id": 1}},
            "tabs": [{"id": 1, "title": "Radio Kraków", "url": "https://radio.test/live", "pinned": true}, {"id": 2, "title": "Poczta", "url": "https://www.mail.test"}]});
        let mut ui = pl();
        let p = tab_search(&s, &ui);
        assert_eq!(p.lead, "Otwarte karty: 2");
        assert!(rows(&p).iter().any(|r| matches!(r, Row::Entry { sub, .. } if sub == "radio.test/live · Odtwarza dźwięk · Przypięta")));
        assert!(rows(&p).iter().any(|r| matches!(r, Row::Entry { value, sub, .. } if value == "Bieżąca" && sub == "mail.test")));
        ui.values.insert("q".into(), "radio LIVE".into());
        let picks: Vec<_> = rows(&tab_search(&s, &ui)).into_iter().filter_map(|r| if let Row::Entry { open: Some(a), .. } = r { Some(a.clone()) } else { None }).collect();
        assert_eq!(picks, vec![Act::Send("tab-search-pick".into(), json!(1))]);
        ui.values.insert("q".into(), "nic".into());
        assert!(rows(&tab_search(&s, &ui)).iter().any(|r| matches!(r, Row::Empty(_))));
    }

    #[test]
    fn permission_asks_and_closing_defers() {
        let s = json!({"x23": {"permission": {"req": 7, "tab": 1, "origin": "https://maps.test", "kind": "geolocation"}}});
        let p = site_permission(&s, &pl());
        assert_eq!(p.title, "maps.test chce:");
        assert!(rows(&p).iter().any(|r| matches!(r, Row::Entry { title, .. } if title == "Znać Twoją lokalizację")));
        assert!(rows(&p).iter().any(|r| matches!(r, Row::Buttons(b) if b[0].act == Act::Send("perm23-answer".into(), json!({"req": 7, "state": "allow"})))));
        assert_eq!(permission_closing(&s).unwrap().1, json!({"req": 7, "state": "ask"}));
        assert!(permission_closing(&json!({"x23": {"permission": null}})).is_none());
    }

    #[test]
    fn prompts_answer_like_the_web_page() {
        let s = json!({"x25": {"prompt": {"id": 3, "kind": "prompt", "origin": "https://a.test", "message": "Imię?", "text": "Jan"}}});
        let mut ui = pl();
        ui.view = "3:b".into();
        let p = prompt(&s, &ui);
        assert!(rows(&p).iter().any(|r| matches!(r, Row::Switch { on: true, act: Act::View(v), .. } if v == "3:")));
        assert_eq!(p.title, "a.test pisze:");
        assert!(rows(&p).iter().any(|r| matches!(r, Row::Form { id, .. } if id == "ok:b")));
        let out = prompt_submit("ok:b", &HashMap::from([("answer".to_string(), "Ala".to_string())]), &s).unwrap();
        assert_eq!(out.1, json!({"id": 3, "ok": true, "block": true, "text": "Ala"}));
        assert_eq!(prompt_closing(&s).unwrap().1, json!({"id": 3, "ok": false}));
        let alert = json!({"x25": {"prompt": {"id": 4, "kind": "alert"}}});
        assert_eq!(prompt_closing(&alert).unwrap().1, json!({"id": 4, "ok": true}));
        let auth = json!({"x25": {"prompt": {"id": 5, "kind": "auth", "origin": "http://b.test", "realm": "Panel"}}});
        let out = prompt_submit("ok:", &HashMap::from([("user".to_string(), "u".to_string()), ("pass".to_string(), "p".to_string())]), &auth).unwrap();
        assert_eq!(out.1, json!({"id": 5, "ok": true, "user": "u", "pass": "p"}));
        assert!(prompt_closing(&json!({})).is_none());
        ui.view = "2:b".into();
        assert!(rows(&prompt(&s, &ui)).iter().any(|r| matches!(r, Row::Form { id, .. } if id == "ok:")));
    }

    #[test]
    fn error_pages_match_the_shell() {
        let s = json!({"activeId": 1, "tabs": [{"id": 1, "url": "https://nieistnieje.test/a"}], "x29": {"error": {"kind": "dns", "code": "ERR_NAME_NOT_RESOLVED"}}});
        let p = error_page(&s, &pl());
        assert_eq!(p.title, "Nie można znaleźć tej strony");
        assert_eq!(p.lead, "Nie udało się znaleźć serwera nieistnieje.test.");
        let labels: Vec<String> = rows(&p).iter().filter_map(|r| if let Row::Buttons(b) = r { Some(b.iter().map(|b| b.label.clone()).collect::<Vec<_>>()) } else { None }).flatten().collect();
        assert_eq!(labels, ["Spróbuj ponownie", "Wróć na start", "Wyszukaj w sieci"]);
        let phish = json!({"activeId": 1, "tabs": [{"id": 1, "url": "https://paypa1.test/"}], "x29": {"error": {"kind": "phish", "host": "paypa1.test", "real": "paypal.com"}}});
        let mut ui = pl();
        let p = error_page(&phish, &ui);
        assert!(p.lead.contains("paypal.com"));
        assert_eq!(p.cards.len(), 1);
        ui.view = "details".into();
        let p = error_page(&phish, &ui);
        assert_eq!(p.cards.len(), 2);
        assert!(rows(&p).iter().any(|r| matches!(r, Row::Buttons(b) if b.iter().any(|b| b.act == Act::Send("error29-continue".into(), Value::Null)))));
    }

    #[test]
    fn profiles_edit_and_create() {
        let s = json!({"profiles": {"currentId": "a", "items": [{"id": "a", "name": "Dom", "avatar": "leaf"}, {"id": "b", "name": "Praca", "avatar": "code"}]}, "preferences": {"theme": "dark", "browserColor": "ocean"}});
        let mut ui = pl();
        let p = profiles(&s, &ui);
        assert!(matches!(&p.cards[1].rows[0], Row::Form { fields, .. } if matches!(&fields[0], Field::Text { value, .. } if value == "Dom")));
        let v = HashMap::from([("edit:name".to_string(), "Dom 2".to_string()), ("edit:theme".to_string(), "light".to_string())]);
        assert_eq!(profiles_submit("edit", &v, &s).unwrap(), ("profile-save".into(), json!({"name": "Dom 2", "avatar": "orbit", "theme": "light", "browserColor": "neutral"})));
        ui.view = "new".into();
        let p = profiles(&s, &ui);
        assert!(matches!(&p.cards[1].rows[0], Row::Form { id, .. } if id == "new"));
        assert!(profiles_submit("new", &HashMap::new(), &s).is_err());
    }

    #[test]
    fn dates_and_minutes() {
        assert_eq!(day_number("1970-01-01"), Some(0));
        assert_eq!(day_text(day_number("2026-03-01").unwrap() - 1), "2026-02-28");
        assert_eq!(day_text(day_number("2024-03-01").unwrap() - 1), "2024-02-29");
        assert_eq!(minutes(30.0), "<1 min");
        assert_eq!(minutes(0.0), "0 min");
        assert_eq!(minutes(3720.0), "1 h 2 min");
    }

    #[test]
    fn release_history_comes_from_the_web_page() {
        let h = release_history();
        assert!(h.len() > 5);
        assert!(h[0].0.starts_with("0."));
        assert!(!h[0].2.is_empty());
    }

    #[test]
    fn wrapped_counts_like_the_web_page() {
        assert_eq!(dur(0.0), "0 min");
        assert_eq!(dur(20.0), "< 1 min");
        assert_eq!(dur(7200.0), "2 h");
        assert_eq!(dur(7500.0), "2 h 5 min");
        let mut h = [0u32; 24];
        h[2] = 5;
        h[14] = 4;
        assert_eq!(persona(&h).unwrap().2, "Nocny marek");
        h[2] = 0;
        assert_eq!(persona(&h).unwrap().2, "Dzienny odkrywca");
        assert!(persona(&[0; 24]).is_none());
    }

    #[test]
    fn notes_list_editor_and_saving() {
        let s = json!({"x18": {"notes": [{"id": "a", "title": "", "text": "Pierwsza linia\ndruga", "pinned": false, "created": 1, "updated": 5},
            {"id": "b", "title": "Ważna", "text": "", "pinned": true, "created": 2, "updated": 2, "page": {"url": "https://example.com/x", "title": "Przykład"}}]}});
        let mut ui = Ui { lang: "pl".into(), ..Default::default() };
        let p = notes(&s, &ui);
        let titles: Vec<String> = p.cards[0].rows.iter().filter_map(|r| if let Row::Entry { title, .. } = r { Some(title.clone()) } else { None }).collect();
        assert_eq!(titles, ["Ważna", "Pierwsza linia"]);
        ui.values.insert("q".into(), "druga".into());
        assert_eq!(notes(&s, &ui).cards[0].rows.iter().filter(|r| matches!(r, Row::Entry { .. })).count(), 1);
        ui.view = "note:b".into();
        let e = notes(&s, &ui);
        assert!(e.cards[0].rows.iter().any(|r| matches!(r, Row::Area { id, lines: 14, .. } if id == "text:b")));
        assert!(e.cards[0].rows.iter().any(|r| matches!(r, Row::Entry { title, .. } if title == "Przykład")));
        let saved = notes_submit("areas", &HashMap::from([("title:b".into(), "T".into()), ("text:b".into(), "X".into())]), &s);
        assert_eq!(saved, Ok(("notes-save".into(), json!({"id": "b", "title": "T", "text": "X"}))));
        assert_eq!(open_note(s["x18"]["notes"].as_array().unwrap(), "new:1500").unwrap()["id"], "b");
    }

    #[test]
    fn screen_time_page_reads_the_state() {
        let s = json!({"x20": {"screenTime": {"today": "2026-12-01", "days": [{"day": "2026-12-01", "hosts": {"a.test": 1200, "b.test": 300}},
            {"day": "2026-11-30", "hosts": {"a.test": 600}}], "limits": {"a.test": 15}}}});
        let ui = Ui { lang: "pl".into(), ..Default::default() };
        let p = screen_time(&s, &ui);
        assert_eq!(p.title, "Czas na stronach");
        assert!(matches!(&p.cards[0].rows[0], Row::Big { value, .. } if value == "25 min"));
        assert!(matches!(&p.cards[1].rows[0], Row::Bars(b) if b.len() == 7));
        assert!(matches!(&p.cards[2].rows[0], Row::Entry { title, meter: Some((_, true)), value, .. } if title == "a.test" && value == "20 min / 15 min"));
        assert_eq!(p.cards[3].rows.len(), 2);
        let ok = screen_time_submit("limit", &HashMap::from([("host".into(), " c.test ".into()), ("minutes".into(), "45".into())]), &s);
        assert_eq!(ok, Ok(("time-limit".into(), json!({"host": "c.test", "minutes": 45}))));
        assert!(screen_time_submit("limit", &HashMap::from([("host".into(), " ".into())]), &s).is_err());
    }
}
