//! Orbit 0.29 — one native engine for Orbit's own pages (screen time,
//! protection statistics, notes, …). A page is described as data — a heading
//! and cards made of rows — by a builder in `pages30`, and this window draws
//! it with Direct2D over the page area instead of a web panel. Text fields
//! are real EDIT controls; lists, confirmations and forms work in the window.
//! The builders run again on every state change, so the page stays live.

use crate::Event;
use crate::frame30::{build_path, decode_bitmap, rgb};
use crate::menu30::{rect, wide};
use crate::search30::{colorref, colors, text_format};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::HashMap};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::*,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{EM_SETSEL, WM_MOUSELEAVE},
            Input::KeyboardAndMouse::*,
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, w},
};
use windows_numerics::Matrix3x2;
use winit::event_loop::EventLoopProxy;

/* -------------------------------------------------------------- the model */

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// An ordinary Orbit action.
    Send(String, Value),
    /// Puts text into one of the page's fields (and the keyboard there).
    Fill(String, String),
    /// Sends the form with this id.
    Submit(String),
    /// Opens a page or an address.
    Open(String),
    /// Closes the page.
    Close,
    /// Shows something else on the page (builders read it from `Ui::view`).
    View(String),
    /// Several acts, in order.
    Many(Vec<Act>),
    /// Puts text on the clipboard.
    Copy(String),
    /// Saves the page's text areas now, with these extra payload fields.
    Areas(Value),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    Primary,
    Secondary,
    Text,
    Danger,
    Icon,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Btn {
    pub label: String,
    pub icon: Option<&'static str>,
    pub style: Style,
    pub act: Act,
    /// Asks first, with this question.
    pub confirm: Option<String>,
    pub enabled: bool,
    /// An icon button drawn as a dot of this color (a color history).
    pub color: Option<(u8, u8, u8)>,
}

impl Btn {
    pub fn new(label: impl Into<String>, style: Style, act: Act) -> Self {
        Btn { label: label.into(), icon: None, style, act, confirm: None, enabled: true, color: None }
    }
    pub fn color(mut self, hex: &str) -> Self {
        self.color = parse_hex(hex);
        self
    }
    pub fn icon(mut self, icon: &'static str) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn ask(mut self, question: impl Into<String>) -> Self {
        self.confirm = Some(question.into());
        self
    }
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Icon {
    None,
    /// The favicon Orbit keeps for this address (a globe without one).
    Site(String),
    /// One of the drawn symbols.
    Symbol(&'static str),
    /// A short text or emoji in a round tile.
    Glyph(String),
    /// An image (data: URI or Orbit asset URL).
    Image(String),
    /// A round swatch of a "#rrggbb" color.
    Color(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    Text { id: String, placeholder: String, value: String, grow: f32, secret: bool },
    Choice { id: String, options: Vec<(String, String)>, selected: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Text { text: String, muted: bool },
    Big { value: String, caption: String },
    Numbers(Vec<(String, String)>),
    /// A small chart: (label, 0..1, value shown on hover).
    Bars(Vec<(String, f32, String)>),
    Entry { icon: Icon, title: String, sub: String, meter: Option<(f32, bool)>, value: String, buttons: Vec<Btn>, open: Option<Act> },
    Form { id: String, fields: Vec<Field>, submit: Btn, error: Option<String> },
    Switch { title: String, sub: String, on: bool, act: Act },
    /// A choice on its own line: (title, field).
    Select { title: String, sub: String, field: Field },
    Buttons(Vec<Btn>),
    Empty(String),
    /// A text field that saves itself (one line when `lines` is 1).
    Area { id: String, placeholder: String, value: String, lines: u32 },
    /// A search field: the page is built again as you type.
    Search { id: String, placeholder: String },
    /// A QR code: rows of '0'/'1' modules.
    Qr(Vec<String>),
    /// A 0–100 slider: dragging sends `action` with `payload[key]` = the value.
    Slider { value: u32, action: String, payload: Value, key: String },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub title: Option<String>,
    pub hint: Option<String>,
    pub rows: Vec<Row>,
    /// Two half cards in a row sit side by side.
    pub half: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub title: String,
    pub lead: String,
    pub actions: Vec<Btn>,
    pub cards: Vec<Card>,
}

/// What the page window keeps between builds.
#[derive(Clone, Debug, Default)]
pub struct Ui {
    pub lang: String,
    pub view: String,
    pub values: HashMap<String, String>,
}

impl Ui {
    pub fn t(&self, s: &str) -> String {
        crate::newtab30::t(&self.lang, s)
    }
    pub fn value(&self, id: &str) -> Option<&str> {
        self.values.get(id).map(String::as_str)
    }
}

pub struct Def {
    pub route: &'static str,
    /// A narrow drawer at the left instead of the whole page area.
    pub drawer: bool,
    pub build: fn(&Value, &Ui) -> Page,
    /// A form was sent: Ok(action, payload) or Err(message shown under it).
    pub submit: fn(&str, &HashMap<String, String>, &Value) -> Result<(String, Value), String>,
    /// An action sent once when the page opens (e.g. to start a service).
    pub opened: Option<&'static str>,
    /// What closing the page (its x or Esc) answers, when it must answer something.
    pub closing: Option<fn(&Value) -> Option<(String, Value)>>,
}

pub fn no_forms(_: &str, _: &HashMap<String, String>, _: &Value) -> Result<(String, Value), String> {
    Err(String::new())
}

/* ------------------------------------------------------------------ window */

const CLASS: PCWSTR = w!("OrbitPage30");
const COL: f32 = 760.0;
const PAD: f32 = 20.0;

#[derive(Clone, Debug, PartialEq)]
enum Hit {
    Close,
    Btn(String),
    Field(String),
    Choice(String),
    Option(usize),
    Switch(usize),
    Open(usize),
    Accept,
    Cancel,
    Slider(usize),
}

/// One thing on screen: what it is and where (logical pixels, scrolled).
#[derive(Clone, Debug)]
struct Placed {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    hit: Hit,
}

struct Menu {
    field: String,
    options: Vec<(String, String)>,
    at: (f32, f32, f32),
}

struct Win {
    hwnd: HWND,
    owner: HWND,
    proxy: EventLoopProxy<Event>,
    def: &'static Def,
    state: Value,
    ui: Ui,
    page: Page,
    acts: HashMap<String, (Act, Option<String>)>,
    switches: Vec<Act>,
    opens: Vec<Act>,
    /// Sliders in paint order: (action, payload, key, value shown) and the one being dragged.
    sliders: Vec<(String, Value, String, u32)>,
    dragging: Option<usize>,
    edits: HashMap<String, (HWND, bool)>,
    menu: Option<Menu>,
    confirm: Option<(String, Act)>,
    errors: HashMap<String, String>,
    scroll: f32,
    content_h: f32,
    /// The tallest a popup may grow (device pixels); it shrinks to its content.
    max_h: i32,
    hover: Option<Hit>,
    tracking: bool,
    scale: f32,
    dark: bool,
    accent: (u8, u8, u8),
    factory: ID2D1Factory,
    dw: Option<IDWriteFactory>,
    rt: Option<ID2D1HwndRenderTarget>,
    stroke: Option<ID2D1StrokeStyle>,
    fonts: HashMap<&'static str, Option<IDWriteTextFormat>>,
    icons: HashMap<&'static str, Option<ID2D1PathGeometry>>,
    bitmaps: HashMap<String, Option<ID2D1Bitmap>>,
    font: HFONT,
    placed: Vec<Placed>,
    saved: HashMap<String, String>,
}

thread_local! {
    static WIN: RefCell<Option<Win>> = const { RefCell::new(None) };
}

fn fonts(dw: &Option<IDWriteFactory>) -> HashMap<&'static str, Option<IDWriteTextFormat>> {
    let f = |size, weight, align| dw.as_ref().and_then(|d| text_format(d, size, weight, align));
    let wrap = |size, weight| {
        f(size, weight, DWRITE_TEXT_ALIGNMENT_LEADING).inspect(|f| unsafe {
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
        })
    };
    HashMap::from([
        ("h1", f(24.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("lead", wrap(13.5, DWRITE_FONT_WEIGHT_NORMAL)),
        ("h2", f(15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("hint", wrap(12.5, DWRITE_FONT_WEIGHT_NORMAL)),
        ("text", wrap(13.0, DWRITE_FONT_WEIGHT_NORMAL)),
        ("title", f(13.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("sub", f(12.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("value", f(12.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_TRAILING)),
        ("big", f(30.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("num", f(20.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("small", f(12.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER)),
        ("button", f(13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER)),
        ("field", f(13.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)),
        ("glyph", f(17.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER)),
        ("dialog", wrap(14.0, DWRITE_FONT_WEIGHT_NORMAL)),
    ])
}

/// Cards narrower than this stack a choice under its title.
const NARROW: f32 = 420.0;

fn btn_key(b: &Btn, n: usize) -> String {
    format!("{n}:{}", b.label)
}

impl Win {
    fn size(&self) -> (f32, f32) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        ((rc.right - rc.left) as f32 / self.scale, (rc.bottom - rc.top) as f32 / self.scale)
    }
    fn font(&self, name: &str) -> Option<IDWriteTextFormat> {
        self.fonts.get(name).cloned().flatten()
    }
    fn measure(&self, s: &str, font: &str, max: f32) -> (f32, f32) {
        let (Some(dw), Some(f)) = (self.dw.as_ref(), self.font(font)) else {
            return (s.chars().count() as f32 * 7.0, 18.0);
        };
        unsafe {
            dw.CreateTextLayout(&wide(s), &f, max.max(1.0), 10_000.0)
                .ok()
                .and_then(|l| {
                    let mut m = DWRITE_TEXT_METRICS::default();
                    l.GetMetrics(&mut m).ok().map(|_| (m.widthIncludingTrailingWhitespace, m.height))
                })
                .unwrap_or((0.0, 0.0))
        }
    }
    /// A popup is as tall as what it shows (up to the room it has).
    fn fit(&self) {
        if !self.popup() {
            return;
        }
        let mut rc = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.hwnd, &mut rc);
        }
        let want = (((self.content_h - 14.0) * self.scale).ceil() as i32).clamp(1, self.max_h.max(1));
        if want != rc.bottom - rc.top {
            unsafe {
                let _ = SetWindowPos(self.hwnd, None, 0, 0, rc.right - rc.left, want, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
    }
    fn button_lines(&self, bs: &[Btn], w: f32) -> usize {
        let mut lines = 1;
        let mut bx = 0.0;
        for b in bs {
            let bw = self.btn_w(b);
            if bx > 0.0 && bx + bw > w {
                lines += 1;
                bx = 0.0;
            }
            bx += bw + 8.0;
        }
        lines
    }
    fn btn_w(&self, b: &Btn) -> f32 {
        match b.style {
            Style::Icon => 32.0,
            Style::Text => self.measure(&b.label, "button", 1000.0).0 + 16.0 + if b.icon.is_some() { 24.0 } else { 0.0 },
            _ => self.measure(&b.label, "button", 1000.0).0 + 32.0 + if b.icon.is_some() { 22.0 } else { 0.0 },
        }
    }
    /// A small card over the page (Orbit's popups) rather than a page.
    fn popup(&self) -> bool {
        crate::popup_route(self.def.route)
    }
    fn top(&self) -> f32 {
        if self.popup() { 14.0 } else if self.def.drawer { 52.0 } else { 40.0 }
    }
    fn column(&self) -> (f32, f32) {
        let (w, _) = self.size();
        let margin = if self.popup() { 14.0 } else if w < 560.0 { 18.0 } else { 32.0 };
        let cw = (w - 2.0 * margin).min(COL).max(200.0);
        ((w - cw) / 2.0, cw)
    }

    /// Builds the page again from the state and works out where everything is.
    fn rebuild(&mut self) {
        self.page = (self.def.build)(&self.state, &self.ui);
        // the forms' own errors
        for card in &mut self.page.cards {
            for row in &mut card.rows {
                if let Row::Form { id, error, .. } = row
                    && error.is_none()
                {
                    *error = self.errors.get(id).cloned();
                }
            }
        }
        self.place();
    }

    fn row_h(&self, row: &Row, w: f32) -> f32 {
        match row {
            Row::Text { text, .. } => self.measure(text, "text", w).1 + 10.0,
            Row::Big { caption, .. } => if caption.is_empty() { 46.0 } else { 66.0 },
            Row::Numbers(_) => 56.0,
            Row::Bars(_) => 132.0,
            Row::Entry { sub, meter, .. } => match (meter.is_some(), sub.is_empty()) {
                (true, false) => 70.0,
                (true, true) => 58.0,
                (false, true) => 44.0,
                (false, false) => 54.0,
            },
            Row::Form { error, .. } => 46.0 + if error.as_deref().is_some_and(|e| !e.is_empty()) { 22.0 } else { 0.0 },
            // a narrow card puts the choice under its title
            Row::Select { sub, .. } if w < NARROW => if sub.is_empty() { 72.0 } else { 90.0 },
            Row::Switch { sub, .. } | Row::Select { sub, .. } => if sub.is_empty() { 44.0 } else { 58.0 },
            Row::Buttons(bs) => 46.0 + 40.0 * (self.button_lines(bs, w) - 1) as f32,
            Row::Empty(_) => 44.0,
            Row::Qr(_) => 236.0,
            Row::Slider { .. } => 36.0,
            Row::Area { lines, .. } => 20.0 * *lines as f32 + 26.0,
            Row::Search { .. } => 50.0,
        }
    }
    fn card_h(&self, card: &Card, w: f32) -> f32 {
        let inner = w - 2.0 * PAD;
        let mut h = 16.0;
        if card.title.is_some() {
            h += 30.0;
        }
        if let Some(hint) = &card.hint {
            h += self.measure(hint, "hint", inner).1 + 8.0;
        }
        h + card.rows.iter().map(|r| self.row_h(r, inner)).sum::<f32>() + 14.0
    }

    /// Lays the page out: fills `placed` with every control (in window pixels).
    fn place(&mut self) {
        let (cx, cw) = self.column();
        let (w, _) = self.size();
        let mut placed = Vec::new();
        let mut acts = HashMap::new();
        let mut switches = Vec::new();
        let mut opens = Vec::new();
        let mut sliders = Vec::new();
        let mut n = 0usize;
        let mut add_btn = |b: &Btn, x: f32, y: f32, bw: f32, placed: &mut Vec<Placed>, acts: &mut HashMap<String, (Act, Option<String>)>| {
            n += 1;
            let key = btn_key(b, n);
            if b.enabled {
                acts.insert(key.clone(), (b.act.clone(), b.confirm.clone()));
            }
            placed.push(Placed { x, y, w: bw, h: 32.0, hit: Hit::Btn(key) });
        };
        placed.push(Placed { x: w - 48.0, y: 10.0, w: 36.0, h: 36.0, hit: Hit::Close });
        let mut y = self.top() - self.scroll;
        // heading with its buttons on the right
        let page = self.page.clone();
        let widths: Vec<f32> = page.actions.iter().map(|b| self.btn_w(b)).collect();
        let mut bx = cx + cw - widths.iter().map(|w| w + 8.0).sum::<f32>() + 8.0;
        for (b, bw) in page.actions.iter().zip(widths) {
            add_btn(b, bx, y + 4.0, bw, &mut placed, &mut acts);
            bx += bw + 8.0;
        }
        y += 40.0;
        if !page.lead.is_empty() {
            y += self.measure(&page.lead, "lead", cw).1 + 4.0;
        }
        y += 18.0;
        let mut k = 0;
        while k < page.cards.len() {
            let pair = page.cards[k].half && page.cards.get(k + 1).is_some_and(|c| c.half);
            let group: Vec<(usize, f32, f32)> = if pair {
                let hw = (cw - 14.0) / 2.0;
                vec![(k, cx, hw), (k + 1, cx + hw + 14.0, hw)]
            } else {
                vec![(k, cx, cw)]
            };
            let gh = group.iter().map(|(i, _, gw)| self.card_h(&page.cards[*i], *gw)).fold(0.0, f32::max);
            for (i, x0, gw) in group.iter().copied() {
                let card = &page.cards[i];
                let inner = gw - 2.0 * PAD;
                let mut ry = y + 16.0 + if card.title.is_some() { 30.0 } else { 0.0 };
                if let Some(hint) = &card.hint {
                    ry += self.measure(hint, "hint", inner).1 + 8.0;
                }
                for row in &card.rows {
                    let rh = self.row_h(row, inner);
                    let (x, rw) = (x0 + PAD, inner);
                    match row {
                        Row::Entry { buttons, open, .. } => {
                            let widths: Vec<f32> = buttons.iter().map(|b| self.btn_w(b)).collect();
                            let left = x + rw - widths.iter().map(|w| w + 6.0).sum::<f32>();
                            let mut bx = left + 6.0;
                            for (b, bw) in buttons.iter().zip(widths) {
                                add_btn(b, bx, ry + (rh - 32.0) / 2.0, bw, &mut placed, &mut acts);
                                bx += bw + 6.0;
                            }
                            if let Some(a) = open {
                                placed.push(Placed { x, y: ry, w: left - x, h: rh, hit: Hit::Open(opens.len()) });
                                opens.push(a.clone());
                            }
                        }
                        Row::Form { fields, submit, .. } => {
                            // a submit without a label is drawn by another row of the same form
                            let has_submit = !submit.label.is_empty();
                            let sw = if has_submit { self.btn_w(submit) } else { -8.0 };
                            let total = rw - sw - 8.0 * fields.len() as f32;
                            let fixed: f32 = fields.iter().map(|f| if let Field::Choice { .. } = f { 150.0 } else { 0.0 }).sum();
                            let grow: f32 = fields.iter().map(|f| if let Field::Text { grow, .. } = f { *grow } else { 0.0 }).sum::<f32>().max(0.01);
                            let mut fx = x;
                            for f in fields {
                                let (fw, hit) = match f {
                                    Field::Text { id, grow: g, .. } => ((total - fixed) * g / grow, Hit::Field(id.clone())),
                                    Field::Choice { id, .. } => (150.0, Hit::Choice(id.clone())),
                                };
                                placed.push(Placed { x: fx, y: ry + 4.0, w: fw, h: 36.0, hit });
                                fx += fw + 8.0;
                            }
                            if has_submit {
                                add_btn(submit, x + rw - sw, ry + 6.0, sw, &mut placed, &mut acts);
                            }
                        }
                        Row::Switch { act, .. } => {
                            placed.push(Placed { x, y: ry, w: rw, h: rh, hit: Hit::Switch(switches.len()) });
                            switches.push(act.clone());
                        }
                        Row::Select { field: Field::Choice { id, .. }, .. } if rw < NARROW => {
                            placed.push(Placed { x, y: ry + rh - 40.0, w: rw, h: 34.0, hit: Hit::Choice(id.clone()) });
                        }
                        Row::Select { field: Field::Choice { id, .. }, .. } => {
                            placed.push(Placed { x: x + rw - 200.0, y: ry + (rh - 34.0) / 2.0, w: 200.0, h: 34.0, hit: Hit::Choice(id.clone()) });
                        }
                        Row::Slider { value, action, payload, key } => {
                            let i = sliders.len();
                            // while dragging, the slider keeps the value under the mouse
                            let shown = match (self.dragging, self.sliders.get(i)) {
                                (Some(d), Some(old)) if d == i => old.3,
                                _ => *value,
                            };
                            sliders.push((action.clone(), payload.clone(), key.clone(), shown));
                            placed.push(Placed { x, y: ry + 6.0, w: rw - 56.0, h: 24.0, hit: Hit::Slider(i) });
                        }
                        Row::Buttons(bs) => {
                            // buttons that do not fit go on to the next line
                            let (mut bx, mut by) = (x, ry + 7.0);
                            for b in bs {
                                let bw = self.btn_w(b);
                                if bx > x && bx + bw > x + rw {
                                    bx = x;
                                    by += 40.0;
                                }
                                add_btn(b, bx, by, bw, &mut placed, &mut acts);
                                bx += bw + 8.0;
                            }
                        }
                        Row::Area { id, .. } | Row::Search { id, .. } => {
                            placed.push(Placed { x, y: ry + 4.0, w: rw, h: rh - 10.0, hit: Hit::Field(id.clone()) });
                        }
                        _ => {}
                    }
                    ry += rh;
                }
            }
            y += gh + 14.0;
            k += group.len();
        }
        self.content_h = y + self.scroll + 30.0;
        self.fit();
        if let Some(m) = &self.menu {
            let (mx, my, mw) = m.at;
            for i in 0..m.options.len() {
                placed.push(Placed { x: mx, y: my + 6.0 + i as f32 * 32.0, w: mw, h: 32.0, hit: Hit::Option(i) });
            }
        }
        if self.confirm.is_some() {
            let (dx, dy, dw, dh) = self.dialog_box();
            placed.push(Placed { x: dx + dw - 22.0 - 110.0, y: dy + dh - 56.0, w: 110.0, h: 36.0, hit: Hit::Accept });
            placed.push(Placed { x: dx + dw - 22.0 - 110.0 - 10.0 - 100.0, y: dy + dh - 56.0, w: 100.0, h: 36.0, hit: Hit::Cancel });
        }
        self.placed = placed;
        self.acts = acts;
        self.switches = switches;
        self.opens = opens;
        self.sliders = sliders;
    }
    /// Moves slider `i` to the mouse at `x` (logical); returns what to send.
    fn slide(&mut self, i: usize, x: f32) -> Option<(String, Value)> {
        let p = self.placed.iter().find(|p| p.hit == Hit::Slider(i))?.clone();
        let v = (((x - p.x) / p.w.max(1.0)) * 100.0).round().clamp(0.0, 100.0) as u32;
        let s = self.sliders.get_mut(i)?;
        if s.3 == v {
            return None;
        }
        s.3 = v;
        let mut payload = s.1.clone();
        payload[s.2.as_str()] = json!(v);
        Some((s.0.clone(), payload))
    }
    fn dialog_box(&self) -> (f32, f32, f32, f32) {
        let (w, h) = self.size();
        let dw = (w - 48.0).min(420.0);
        let dh = 170.0;
        ((w - dw) / 2.0, ((h - dh) / 2.0).max(16.0), dw, dh)
    }
    fn max_scroll(&self) -> f32 {
        (self.content_h - self.size().1).max(0.0)
    }
    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        let modal = self.menu.is_some() || self.confirm.is_some();
        self.placed
            .iter()
            .rev()
            .filter(|p| !modal || matches!(p.hit, Hit::Option(_) | Hit::Accept | Hit::Cancel))
            .find(|p| x >= p.x && x < p.x + p.w && y >= p.y && y < p.y + p.h)
            .map(|p| p.hit.clone())
    }
    fn field_rect(&self, id: &str) -> Option<(f32, f32, f32, f32)> {
        self.placed.iter().find(|p| p.hit == Hit::Field(id.into())).map(|p| (p.x, p.y, p.w, p.h))
    }
    /// Every field of the page, as the builder describes it.
    fn fields(&self) -> Vec<Field> {
        let mut out = Vec::new();
        for c in &self.page.cards {
            for r in &c.rows {
                match r {
                    Row::Form { fields, .. } => out.extend(fields.iter().cloned()),
                    Row::Select { field, .. } => out.push(field.clone()),
                    Row::Area { id, placeholder, value, .. } => out.push(Field::Text { id: id.clone(), placeholder: placeholder.clone(), value: value.clone(), grow: 1.0, secret: false }),
                    Row::Search { id, placeholder } => out.push(Field::Text { id: id.clone(), placeholder: placeholder.clone(), value: String::new(), grow: 1.0, secret: false }),
                    _ => {}
                }
            }
        }
        out
    }
    fn is_area(&self, id: &str) -> bool {
        self.page.cards.iter().flat_map(|c| &c.rows).any(|r| matches!(r, Row::Area { id: a, .. } if a == id))
    }
    fn lines_of(&self, id: &str) -> u32 {
        self.page
            .cards
            .iter()
            .flat_map(|c| &c.rows)
            .find_map(|r| match r {
                Row::Area { id: a, lines, .. } if a == id => Some(*lines),
                _ => None,
            })
            .unwrap_or(1)
    }
    fn is_search(&self, id: &str) -> bool {
        self.page.cards.iter().flat_map(|c| &c.rows).any(|r| matches!(r, Row::Search { id: a, .. } if a == id))
    }
    fn area_ids(&self) -> Vec<String> {
        self.page.cards.iter().flat_map(|c| &c.rows).filter_map(|r| if let Row::Area { id, .. } = r { Some(id.clone()) } else { None }).collect()
    }
    /// The text areas' text, when any changed since it was last saved.
    fn unsaved(&self) -> Option<HashMap<String, String>> {
        let values: HashMap<String, String> = self.area_ids().iter().map(|id| (id.clone(), self.ui.value(id).unwrap_or("").to_string())).collect();
        values.iter().any(|(k, v)| self.saved.get(k) != Some(v)).then_some(values)
    }

    /// Creates, moves, shows and hides the EDIT controls for the text fields.
    fn place_edits(&mut self) {
        let fields = self.fields();
        let (_, h) = self.size();
        let s = self.scale;
        let mut seen = Vec::new();
        for f in &fields {
            let Field::Text { id, value, secret, .. } = f else { continue };
            seen.push(id.clone());
            let area = self.is_area(id) && self.lines_of(id) > 1;
            if !self.edits.contains_key(id) {
                let e = unsafe { make_edit(self.hwnd, self.font, area, *secret, id) };
                self.ui.values.insert(id.clone(), value.clone());
                self.saved.insert(id.clone(), value.clone());
                self.edits.insert(id.clone(), (e, area));
                set_text(e, value);
            }
            let (e, _) = self.edits[id];
            let shown = self.menu.is_none() && self.confirm.is_none();
            match self.field_rect(id) {
                Some((x, y, w, fh)) if shown && y >= 0.0 && y + fh <= h => unsafe {
                    let left = if self.is_search(id) { 36.0 } else { 10.0 };
                    let (ex, ey, ew, eh) = if area { (x + 10.0, y + 8.0, w - 20.0, fh - 16.0) } else { (x + left, y + (fh - 18.0) / 2.0, w - left - 10.0, 18.0) };
                    let _ = MoveWindow(e, (ex * s) as i32, (ey * s) as i32, (ew * s) as i32, (eh * s) as i32, true);
                    let _ = ShowWindow(e, SW_SHOWNA);
                },
                _ => unsafe {
                    let _ = ShowWindow(e, SW_HIDE);
                },
            }
        }
        // fields the page no longer has go away
        let gone: Vec<String> = self.edits.keys().filter(|k| !seen.contains(k)).cloned().collect();
        for id in gone {
            if let Some((e, _)) = self.edits.remove(&id) {
                unsafe {
                    let _ = DestroyWindow(e);
                }
            }
        }
    }

    fn icon(&mut self, name: &'static str) -> Option<ID2D1PathGeometry> {
        if !self.icons.contains_key(name) {
            let src = match name {
                "globe" => "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18ZM3 12h18M12 3c5 5 5 13 0 18c-5-5-5-13 0-18Z",
                "trash" => "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v6M14 11v6",
                "eye" => "M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12ZM12 9a3 3 0 1 0 0 6a3 3 0 1 0 0-6Z",
                "eye-off" => "M3 3l18 18M10.6 5.1A10 10 0 0 1 12 5c6 0 10 7 10 7a17 17 0 0 1-3.2 3.9M6.6 6.6C3.8 8.4 2 12 2 12s4 7 10 7a9.7 9.7 0 0 0 5.4-1.6M9.9 9.9a3 3 0 0 0 4.2 4.2",
                "edit" => "M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4",
                "history" => "M3 12a9 9 0 1 0 3-6.7M3 4v4h4M12 7v5l3 2",
                "volume" => "M4 9h4l5-4v14l-5-4H4zM16 9a4 4 0 0 1 0 6M18.5 6.5a8 8 0 0 1 0 11",
                "ram" => "M5 7h14v10H5zM8 7V4M12 7V4M16 7V4M8 20v-3M12 20v-3M16 20v-3M9 10h6v4H9z",
                "upload" => "M12 16V4M7 9l5-5 5 5M4 20h16",
                "chevron" => "M6 9l6 6 6-6",
                "check" => "M5 12l5 5L20 7",
                "pin" => "M9 4h6l-1 5 3 3v2H7v-2l3-3zM12 14v6",
                "copy" => "M9 9h10v11H9zM5 15V4h10",
                "plus" => "M12 5v14M5 12h14",
                "note" => "M6 3h9l4 4v14H6zM14 3v5h5M9 13h7M9 17h5",
                "back" => "M15 6l-6 6 6 6",
                "mail" => "M4 6h16v12H4zM4 7l8 6 8-6",
                "key" => "M8 14a4 4 0 1 1 0-8a4 4 0 0 1 0 8ZM11 11h9M17 11v3M20 11v2",
                "user" => "M12 12a4 4 0 1 0 0-8a4 4 0 0 0 0 8ZM5 20c1-4 4-6 7-6s6 2 7 6",
                "phone" => "M8 3h8v18H8zM11 18h2",
                "card" => "M3 6h18v12H3zM3 10h18",
                "home" => "M4 11l8-7 8 7v9H4zM10 20v-5h4v5",
                "search" => "M11 4a7 7 0 1 0 0 14a7 7 0 1 0 0-14ZM16 16l4.5 4.5",
                "pipette" => "M20.5 3.5a2.1 2.1 0 0 0-3 0L14 7l-1-1-2 2 1 1-7 7v3h3l7-7 1 1 2-2-1-1 3.5-3.5a2.1 2.1 0 0 0 0-3z",
                "ruler" => "M3 17L17 3l4 4L7 21zM7 13l2 2M10 10l2 2M13 7l2 2",
                "type" => "M4 7V5h16v2M9 19h6M12 5v14",
                _ => crate::frame30::icon_source(name),
            };
            let geo = build_path(&self.factory, src);
            self.icons.insert(name, geo);
        }
        self.icons.get(name).cloned().flatten()
    }
    fn bitmap(&mut self, rt: &ID2D1HwndRenderTarget, uri: &str) -> Option<ID2D1Bitmap> {
        if !self.bitmaps.contains_key(uri) {
            let b = decode_bitmap(rt, uri);
            self.bitmaps.insert(uri.to_string(), b);
        }
        self.bitmaps.get(uri).cloned().flatten()
    }
    fn site_icon(&self, url: &str) -> Option<String> {
        let o = crate::favicons::origin(url)?;
        self.state["favicons"][o.as_str()].as_str().map(str::to_string)
    }
    fn choice_label(&self, id: &str, options: &[(String, String)], selected: &str) -> String {
        let v = self.ui.value(id).unwrap_or(selected);
        options.iter().find(|(k, _)| k == v).map(|(_, l)| l.clone()).unwrap_or_default()
    }

    fn paint(&mut self) {
        unsafe {
            let mut rc = RECT::default();
            let _ = GetClientRect(self.hwnd, &mut rc);
            let px = D2D_SIZE_U { width: (rc.right - rc.left).max(1) as u32, height: (rc.bottom - rc.top).max(1) as u32 };
            if self.rt.is_none() {
                let props = D2D1_RENDER_TARGET_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                    ..Default::default()
                };
                let hp = D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd: self.hwnd, pixelSize: px, presentOptions: D2D1_PRESENT_OPTIONS_NONE };
                self.rt = self.factory.CreateHwndRenderTarget(&props, &hp).ok();
                self.bitmaps.clear();
            }
            let Some(rt) = self.rt.clone() else { return };
            let _ = rt.Resize(&px);
            rt.SetDpi(96.0 * self.scale, 96.0 * self.scale);
            let (w, h) = self.size();
            let [card, page_c, hover_c, sel_c, text_c, muted_c, line_c] = colors(self.dark);
            let accent = rgb(self.accent.0, self.accent.1, self.accent.2);
            rt.BeginDraw();
            rt.Clear(Some(&page_c));
            let popup_edge = self.popup();
            let brush = |c| rt.CreateSolidColorBrush(&c, None).ok();
            let (Some(card_b), Some(page_b), Some(hover_b), Some(sel_b), Some(text_b), Some(muted_b), Some(line_b), Some(accent_b), Some(white_b), Some(danger_b), Some(shade_b), Some(soft_b)) = (
                brush(card),
                brush(page_c),
                brush(hover_c),
                brush(sel_c),
                brush(text_c),
                brush(muted_c),
                brush(line_c),
                brush(accent),
                brush(rgb(0xff, 0xff, 0xff)),
                brush(if self.dark { rgb(0xff, 0x7b, 0x72) } else { rgb(0xd1, 0x24, 0x2f) }),
                brush(D2D1_COLOR_F { a: if self.dark { 0.5 } else { 0.28 }, ..rgb(0, 0, 0) }),
                brush(D2D1_COLOR_F { a: 0.14, ..accent }),
            ) else {
                let _ = rt.EndDraw(None, None);
                return;
            };
            let draw = |s: &str, f: Option<IDWriteTextFormat>, r: D2D_RECT_F, b: &ID2D1SolidColorBrush| {
                if let Some(f) = f {
                    rt.DrawText(&wide(s), &f, &r, b, D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, DWRITE_MEASURING_MODE_NATURAL);
                }
            };
            let rounded = |x, y, w, h, r| D2D1_ROUNDED_RECT { rect: rect(x, y, w, h), radiusX: r, radiusY: r };
            let stroke = self.stroke.clone();
            let glyph = |s: &mut Self, name: &'static str, x: f32, y: f32, size: f32, b: &ID2D1SolidColorBrush| {
                if let Some(geo) = s.icon(name) {
                    rt.SetTransform(&(Matrix3x2::scale(size / 24.0, size / 24.0) * Matrix3x2::translation(x, y)));
                    rt.DrawGeometry(&geo, b, 1.8, stroke.as_ref());
                    rt.SetTransform(&Matrix3x2::identity());
                }
            };
            let hover = self.hover.clone();
            let placed = self.placed.clone();
            let at = |hit: &Hit| placed.iter().find(|p| &p.hit == hit).cloned();
            // a button wherever it was placed
            let mut n = 0usize;
            let mut button = |s: &mut Self, b: &Btn| {
                n += 1;
                let key = Hit::Btn(btn_key(b, n));
                let Some(p) = at(&key) else { return };
                let hot = b.enabled && hover.as_ref() == Some(&key);
                let r = rounded(p.x, p.y, p.w, p.h, 9.0);
                let fg = if !b.enabled {
                    if matches!(b.style, Style::Primary | Style::Secondary | Style::Danger) {
                        rt.FillRoundedRectangle(&r, &hover_b);
                    }
                    &muted_b
                } else { match b.style {
                    Style::Primary => {
                        rt.FillRoundedRectangle(&r, &accent_b);
                        &white_b
                    }
                    Style::Secondary => {
                        rt.FillRoundedRectangle(&r, if hot { &hover_b } else { &card_b });
                        rt.DrawRoundedRectangle(&r, &line_b, 1.0, None);
                        &text_b
                    }
                    Style::Danger => {
                        rt.FillRoundedRectangle(&r, if hot { &hover_b } else { &card_b });
                        rt.DrawRoundedRectangle(&r, &line_b, 1.0, None);
                        &danger_b
                    }
                    Style::Text => {
                        if hot {
                            rt.FillRoundedRectangle(&r, &soft_b);
                        }
                        &accent_b
                    }
                    Style::Icon => {
                        if hot {
                            rt.FillRoundedRectangle(&r, &hover_b);
                        }
                        &muted_b
                    }
                } };
                if b.style == Style::Primary && hot {
                    if let Some(lift) = brush(D2D1_COLOR_F { a: 0.14, ..rgb(0xff, 0xff, 0xff) }) {
                        rt.FillRoundedRectangle(&r, &lift);
                    }
                }
                if let (Style::Icon, Some(c)) = (b.style, b.color) {
                    if let (Some(dot), Some(edge)) = (brush(rgb(c.0, c.1, c.2)), brush(D2D1_COLOR_F { a: 0.25, ..rgb(0x80, 0x80, 0x80) })) {
                        let e = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: p.x + p.w / 2.0, Y: p.y + p.h / 2.0 }, radiusX: 11.0, radiusY: 11.0 };
                        rt.FillEllipse(&e, &dot);
                        rt.DrawEllipse(&e, &edge, 1.0, None);
                    }
                    return;
                }
                match (b.style, b.icon) {
                    (Style::Icon, icon) => glyph(s, icon.unwrap_or("close"), p.x + 8.0, p.y + 8.0, 16.0, fg),
                    (Style::Text, Some(icon)) => {
                        glyph(s, icon, p.x + 8.0, p.y + 8.0, 16.0, fg);
                        draw(&b.label, s.font("button"), rect(p.x + 30.0, p.y, p.w - 34.0, p.h), fg);
                    }
                    (_, Some(icon)) => {
                        glyph(s, icon, p.x + 14.0, p.y + 8.0, 16.0, fg);
                        draw(&b.label, s.font("button"), rect(p.x + 26.0, p.y, p.w - 34.0, p.h), fg);
                    }
                    _ => draw(&b.label, s.font("button"), rect(p.x, p.y, p.w, p.h), fg),
                }
            };

            let (cx, cw) = self.column();
            let page = self.page.clone();
            let mut slider_i = 0usize;
            let mut y = self.top() - self.scroll;
            let actions_w: f32 = page.actions.iter().map(|b| self.btn_w(b) + 8.0).sum();
            draw(&page.title, self.font("h1"), rect(cx, y, (cw - actions_w - 8.0).max(60.0), 40.0), &text_b);
            for b in &page.actions {
                button(self, b);
            }
            y += 40.0;
            if !page.lead.is_empty() {
                let lh = self.measure(&page.lead, "lead", cw).1;
                draw(&page.lead, self.font("lead"), rect(cx, y, cw, lh + 4.0), &muted_b);
                y += lh + 4.0;
            }
            y += 18.0;
            let mut k = 0;
            while k < page.cards.len() {
                let pair = page.cards[k].half && page.cards.get(k + 1).is_some_and(|c| c.half);
                let group: Vec<(usize, f32, f32)> = if pair {
                    let hw = (cw - 14.0) / 2.0;
                    vec![(k, cx, hw), (k + 1, cx + hw + 14.0, hw)]
                } else {
                    vec![(k, cx, cw)]
                };
                let gh = group.iter().map(|(i, _, gw)| self.card_h(&page.cards[*i], *gw)).fold(0.0, f32::max);
                for (i, x0, gw) in group.iter().copied() {
                    let c = &page.cards[i];
                    rt.FillRoundedRectangle(&rounded(x0, y, gw, gh, 14.0), &card_b);
                    rt.DrawRoundedRectangle(&rounded(x0, y, gw, gh, 14.0), &line_b, 1.0, None);
                    let inner = gw - 2.0 * PAD;
                    let x = x0 + PAD;
                    let mut ry = y + 16.0;
                    if let Some(t) = &c.title {
                        draw(t, self.font("h2"), rect(x, ry, inner, 24.0), &text_b);
                        ry += 30.0;
                    }
                    if let Some(hint) = &c.hint {
                        let hh = self.measure(hint, "hint", inner).1;
                        draw(hint, self.font("hint"), rect(x, ry, inner, hh + 4.0), &muted_b);
                        ry += hh + 8.0;
                    }
                    let mut sw_i = 0usize;
                    for row in &c.rows {
                        let rh = self.row_h(row, inner);
                        match row {
                            Row::Text { text, muted } => draw(text, self.font("text"), rect(x, ry + 2.0, inner, rh), if *muted { &muted_b } else { &text_b }),
                            Row::Big { value, caption } => {
                                draw(value, self.font("big"), rect(x, ry, inner, 42.0), &text_b);
                                if !caption.is_empty() {
                                    draw(caption, self.font("sub"), rect(x, ry + 42.0, inner, 20.0), &muted_b);
                                }
                            }
                            Row::Numbers(items) => {
                                let cwid = inner / items.len().max(1) as f32;
                                for (j, (v, l)) in items.iter().enumerate() {
                                    let nx = x + j as f32 * cwid;
                                    draw(v, self.font("num"), rect(nx, ry + 2.0, cwid - 8.0, 28.0), &text_b);
                                    draw(l, self.font("sub"), rect(nx, ry + 30.0, cwid - 8.0, 20.0), &muted_b);
                                }
                            }
                            Row::Bars(bars) => {
                                let bw = inner / bars.len().max(1) as f32;
                                let chart_h = 96.0;
                                for (j, (label, frac, value)) in bars.iter().enumerate() {
                                    let bx = x + j as f32 * bw;
                                    let bh = (chart_h * frac.clamp(0.0, 1.0)).max(2.0);
                                    let col_w = (bw * 0.5).min(28.0);
                                    rt.FillRoundedRectangle(&rounded(bx + (bw - col_w) / 2.0, ry + 4.0, col_w, chart_h, 6.0), &hover_b);
                                    rt.FillRoundedRectangle(&rounded(bx + (bw - col_w) / 2.0, ry + 4.0 + chart_h - bh, col_w, bh, 6.0), &accent_b);
                                    draw(label, self.font("small"), rect(bx, ry + chart_h + 8.0, bw, 18.0), &muted_b);
                                    let _ = value;
                                }
                            }
                            Row::Entry { icon, title, sub, meter, value, open, .. } => {
                                if let Some(o) = open {
                                    let idx = self.opens.iter().position(|a| a == o);
                                    if idx.is_some_and(|i| hover == Some(Hit::Open(i))) {
                                        rt.FillRoundedRectangle(&rounded(x - 8.0, ry + 2.0, inner + 16.0, rh - 4.0, 9.0), &hover_b);
                                    }
                                }
                                let mut tx = x;
                                let iy = ry + (rh - 28.0) / 2.0;
                                match icon {
                                    Icon::None => {}
                                    Icon::Site(url) => {
                                        let bmp = self.site_icon(url).and_then(|u| self.bitmap(&rt, &u));
                                        match bmp {
                                            Some(b) => rt.DrawBitmap(&b, Some(&rect(x + 4.0, iy + 4.0, 20.0, 20.0)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None),
                                            None => glyph(self, "globe", x + 4.0, iy + 4.0, 20.0, &muted_b),
                                        }
                                        tx += 36.0;
                                    }
                                    Icon::Symbol(name) => {
                                        rt.FillRoundedRectangle(&rounded(x, iy, 28.0, 28.0, 8.0), &soft_b);
                                        glyph(self, name, x + 5.0, iy + 5.0, 18.0, &accent_b);
                                        tx += 40.0;
                                    }
                                    Icon::Glyph(g) => {
                                        rt.FillRoundedRectangle(&rounded(x, iy, 28.0, 28.0, 14.0), &soft_b);
                                        draw(g, self.font("glyph"), rect(x, iy, 28.0, 28.0), &accent_b);
                                        tx += 40.0;
                                    }
                                    Icon::Color(hex) => {
                                        if let Some((r, g, b)) = parse_hex(hex) {
                                            if let (Some(dot), Some(edge)) = (brush(rgb(r, g, b)), brush(D2D1_COLOR_F { a: 0.25, ..rgb(0x80, 0x80, 0x80) })) {
                                                let e = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: x + 14.0, Y: iy + 14.0 }, radiusX: 14.0, radiusY: 14.0 };
                                                rt.FillEllipse(&e, &dot);
                                                rt.DrawEllipse(&e, &edge, 1.0, None);
                                            }
                                        }
                                        tx += 40.0;
                                    }
                                    Icon::Image(uri) => {
                                        if let Some(b) = self.bitmap(&rt, uri) {
                                            rt.DrawBitmap(&b, Some(&rect(x, iy, 28.0, 28.0)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                                        }
                                        tx += 40.0;
                                    }
                                }
                                let buttons_w: f32 = match row {
                                    Row::Entry { buttons, .. } => buttons.iter().map(|b| self.btn_w(b) + 6.0).sum(),
                                    _ => 0.0,
                                };
                                let vw = if value.is_empty() { 0.0 } else { self.measure(value, "value", 1000.0).0 + 12.0 };
                                let right = x + inner - buttons_w;
                                let tw = (right - vw - tx).max(20.0);
                                if let Some((frac, over)) = meter {
                                    draw(title, self.font("title"), rect(tx, ry + 8.0, tw, 20.0), &text_b);
                                    let my = if sub.is_empty() { ry + 34.0 } else {
                                        draw(sub, self.font("sub"), rect(tx, ry + 28.0, tw, 18.0), &muted_b);
                                        ry + 52.0
                                    };
                                    rt.FillRoundedRectangle(&rounded(tx, my, tw - 8.0, 6.0, 3.0), &hover_b);
                                    rt.FillRoundedRectangle(&rounded(tx, my, (tw - 8.0) * frac.clamp(0.02, 1.0), 6.0, 3.0), if *over { &danger_b } else { &accent_b });
                                } else if sub.is_empty() {
                                    draw(title, self.font("title"), rect(tx, ry, tw, rh), &text_b);
                                } else {
                                    draw(title, self.font("title"), rect(tx, ry + 7.0, tw, 20.0), &text_b);
                                    draw(sub, self.font("sub"), rect(tx, ry + 27.0, tw, 18.0), &muted_b);
                                }
                                if !value.is_empty() {
                                    draw(value, self.font("value"), rect(right - vw - 4.0, ry, vw, rh), &muted_b);
                                }
                                if let Row::Entry { buttons, .. } = row {
                                    for b in buttons {
                                        button(self, b);
                                    }
                                }
                                rt.DrawLine(windows_numerics::Vector2 { X: x, Y: ry + rh - 0.5 }, windows_numerics::Vector2 { X: x + inner, Y: ry + rh - 0.5 }, &line_b, 0.6, None);
                            }
                            Row::Form { fields, submit, error, .. } => {
                                for f in fields {
                                    match f {
                                        Field::Text { id, placeholder, secret, .. } => {
                                            if let Some(p) = at(&Hit::Field(id.clone())) {
                                                let on = self.edits.get(id).is_some_and(|(e, _)| GetFocus() == *e);
                                                rt.FillRoundedRectangle(&rounded(p.x, p.y, p.w, p.h, 9.0), &page_b);
                                                rt.DrawRoundedRectangle(&rounded(p.x, p.y, p.w, p.h, 9.0), if on { &accent_b } else { &line_b }, if on { 1.5 } else { 1.0 }, None);
                                                let hidden = self.menu.is_some() || self.confirm.is_some();
                                                let text = self.ui.value(id).unwrap_or("").to_string();
                                                let text = if *secret { "•".repeat(text.chars().count()) } else { text };
                                                if hidden {
                                                    let (s, b) = if text.is_empty() { (placeholder.as_str(), &muted_b) } else { (text.as_str(), &text_b) };
                                                    draw(s, self.font("field"), rect(p.x + 12.0, p.y, p.w - 24.0, p.h), b);
                                                }
                                            }
                                        }
                                        Field::Choice { id, options, selected } => {
                                            if let Some(p) = at(&Hit::Choice(id.clone())) {
                                                let hot = hover == Some(Hit::Choice(id.clone()));
                                                rt.FillRoundedRectangle(&rounded(p.x, p.y, p.w, p.h, 9.0), if hot { &hover_b } else { &page_b });
                                                rt.DrawRoundedRectangle(&rounded(p.x, p.y, p.w, p.h, 9.0), &line_b, 1.0, None);
                                                draw(&self.choice_label(id, options, selected), self.font("field"), rect(p.x + 12.0, p.y, p.w - 40.0, p.h), &text_b);
                                                glyph(self, "chevron", p.x + p.w - 28.0, p.y + 10.0, 16.0, &muted_b);
                                            }
                                        }
                                    }
                                }
                                if !submit.label.is_empty() {
                                    button(self, submit);
                                }
                                if let Some(e) = error.as_ref().filter(|e| !e.is_empty()) {
                                    draw(e, self.font("sub"), rect(x, ry + 44.0, inner, 20.0), &danger_b);
                                }
                            }
                            Row::Switch { title, sub, on, .. } => {
                                if hover == Some(Hit::Switch(self.switches_index(i, sw_i))) {
                                    rt.FillRoundedRectangle(&rounded(x - 8.0, ry + 2.0, inner + 16.0, rh - 4.0, 9.0), &hover_b);
                                }
                                sw_i += 1;
                                if sub.is_empty() {
                                    draw(title, self.font("title"), rect(x, ry, inner - 60.0, rh), &text_b);
                                } else {
                                    draw(title, self.font("title"), rect(x, ry + 9.0, inner - 60.0, 20.0), &text_b);
                                    draw(sub, self.font("sub"), rect(x, ry + 30.0, inner - 60.0, 18.0), &muted_b);
                                }
                                let (sx, sy) = (x + inner - 40.0, ry + (rh - 22.0) / 2.0);
                                rt.FillRoundedRectangle(&rounded(sx, sy, 40.0, 22.0, 11.0), if *on { &accent_b } else { &sel_b });
                                let knob = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: if *on { sx + 29.0 } else { sx + 11.0 }, Y: sy + 11.0 }, radiusX: 8.0, radiusY: 8.0 };
                                rt.FillEllipse(&knob, &white_b);
                            }
                            Row::Select { title, sub, field } => {
                                if inner < NARROW {
                                    draw(title, self.font("title"), rect(x, ry + 4.0, inner, 20.0), &text_b);
                                    if !sub.is_empty() {
                                        draw(sub, self.font("sub"), rect(x, ry + 24.0, inner, 18.0), &muted_b);
                                    }
                                } else if sub.is_empty() {
                                    draw(title, self.font("title"), rect(x, ry, inner - 220.0, rh), &text_b);
                                } else {
                                    draw(title, self.font("title"), rect(x, ry + 9.0, inner - 220.0, 20.0), &text_b);
                                    draw(sub, self.font("sub"), rect(x, ry + 30.0, inner - 220.0, 18.0), &muted_b);
                                }
                                if let Field::Choice { id, options, selected } = field
                                    && let Some(p) = at(&Hit::Choice(id.clone()))
                                {
                                    let hot = hover == Some(Hit::Choice(id.clone()));
                                    rt.FillRoundedRectangle(&rounded(p.x, p.y, p.w, p.h, 9.0), if hot { &hover_b } else { &page_b });
                                    rt.DrawRoundedRectangle(&rounded(p.x, p.y, p.w, p.h, 9.0), &line_b, 1.0, None);
                                    draw(&self.choice_label(id, options, selected), self.font("field"), rect(p.x + 12.0, p.y, p.w - 40.0, p.h), &text_b);
                                    glyph(self, "chevron", p.x + p.w - 28.0, p.y + 9.0, 16.0, &muted_b);
                                }
                            }
                            Row::Buttons(bs) => {
                                for b in bs {
                                    button(self, b);
                                }
                            }
                            Row::Empty(t) => draw(t, self.font("text"), rect(x, ry, inner, rh), &muted_b),
                            Row::Slider { .. } => {
                                let i = slider_i;
                                slider_i += 1;
                                if let (Some(p), Some(sl)) = (at(&Hit::Slider(i)), self.sliders.get(i)) {
                                    let frac = sl.3 as f32 / 100.0;
                                    let ty = p.y + p.h / 2.0 - 3.0;
                                    rt.FillRoundedRectangle(&rounded(p.x, ty, p.w, 6.0, 3.0), &hover_b);
                                    rt.FillRoundedRectangle(&rounded(p.x, ty, (p.w * frac).max(6.0), 6.0, 3.0), &accent_b);
                                    let knob = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: p.x + p.w * frac, Y: ty + 3.0 }, radiusX: 8.0, radiusY: 8.0 };
                                    rt.FillEllipse(&knob, &white_b);
                                    rt.DrawEllipse(&knob, &accent_b, 2.0, None);
                                    draw(&format!("{}%", sl.3), self.font("value"), rect(p.x + p.w + 8.0, p.y, 48.0, p.h), &muted_b);
                                }
                            }
                            Row::Qr(rows) => {
                                let n = rows.len().max(1) as f32;
                                let side = 220.0;
                                let cell = side / (n + 8.0);
                                let ox = x;
                                let oy = ry + 8.0;
                                if let (Some(white), Some(black)) = (brush(rgb(0xff, 0xff, 0xff)), brush(rgb(0, 0, 0))) {
                                    rt.FillRoundedRectangle(&rounded(ox, oy, side, side, 10.0), &white);
                                    for (j, line) in rows.iter().enumerate() {
                                        for (i, c) in line.chars().enumerate() {
                                            if c == '1' {
                                                let (cx0, cy0) = (ox + (i as f32 + 4.0) * cell, oy + (j as f32 + 4.0) * cell);
                                                rt.FillRectangle(&D2D_RECT_F { left: cx0, top: cy0, right: cx0 + cell + 0.25, bottom: cy0 + cell + 0.25 }, &black);
                                            }
                                        }
                                    }
                                }
                            }
                            Row::Search { id, .. } => {
                                if let Some(p) = at(&Hit::Field(id.clone())) {
                                    let on = self.edits.get(id).is_some_and(|(e, _)| GetFocus() == *e);
                                    rt.FillRoundedRectangle(&rounded(p.x, p.y, p.w, p.h, 10.0), &page_b);
                                    rt.DrawRoundedRectangle(&rounded(p.x, p.y, p.w, p.h, 10.0), if on { &accent_b } else { &line_b }, if on { 1.5 } else { 1.0 }, None);
                                    glyph(self, "search", p.x + 12.0, p.y + (p.h - 16.0) / 2.0, 16.0, &muted_b);
                                }
                            }
                            Row::Area { id, placeholder, .. } => {
                                if let Some(p) = at(&Hit::Field(id.clone())) {
                                    let on = self.edits.get(id).is_some_and(|(e, _)| GetFocus() == *e);
                                    rt.FillRoundedRectangle(&rounded(p.x, p.y, p.w, p.h, 10.0), &page_b);
                                    rt.DrawRoundedRectangle(&rounded(p.x, p.y, p.w, p.h, 10.0), if on { &accent_b } else { &line_b }, if on { 1.5 } else { 1.0 }, None);
                                    if self.menu.is_some() || self.confirm.is_some() {
                                        let text = self.ui.value(id).unwrap_or("").to_string();
                                        let (s, b) = if text.is_empty() { (placeholder.as_str(), &muted_b) } else { (text.as_str(), &text_b) };
                                        draw(s, self.font("text"), rect(p.x + 10.0, p.y + 8.0, p.w - 20.0, p.h - 16.0), b);
                                    }
                                }
                            }
                        }
                        ry += rh;
                    }
                }
                y += gh + 14.0;
                k += group.len();
            }

            // the close button
            if let Some(p) = at(&Hit::Close) {
                if hover == Some(Hit::Close) {
                    rt.FillRoundedRectangle(&rounded(p.x, p.y, p.w, p.h, 9.0), &hover_b);
                }
                glyph(self, "close", p.x + 10.0, p.y + 10.0, 16.0, &text_b);
            }

            // the open list
            if let Some((field, options, (mx, my, mw))) = self.menu.as_ref().map(|m| (m.field.clone(), m.options.clone(), m.at)) {
                let mh = options.len() as f32 * 32.0 + 12.0;
                if let Some(s) = brush(D2D1_COLOR_F { a: if self.dark { 0.35 } else { 0.1 }, ..rgb(0, 0, 0) }) {
                    rt.FillRoundedRectangle(&rounded(mx, my + 3.0, mw, mh, 10.0), &s);
                }
                rt.FillRoundedRectangle(&rounded(mx, my, mw, mh, 10.0), &card_b);
                rt.DrawRoundedRectangle(&rounded(mx, my, mw, mh, 10.0), &line_b, 1.0, None);
                let current = self.ui.value(&field).map(str::to_string);
                for (j, (v, label)) in options.iter().enumerate() {
                    let iy = my + 6.0 + j as f32 * 32.0;
                    if hover == Some(Hit::Option(j)) {
                        rt.FillRoundedRectangle(&rounded(mx + 6.0, iy, mw - 12.0, 32.0, 7.0), &hover_b);
                    }
                    draw(label, self.font("field"), rect(mx + 16.0, iy, mw - 50.0, 32.0), &text_b);
                    if current.as_deref() == Some(v.as_str()) {
                        glyph(self, "check", mx + mw - 32.0, iy + 8.0, 16.0, &accent_b);
                    }
                }
            }
            // the question before something that cannot be undone
            if let Some((q, _)) = &self.confirm {
                rt.FillRectangle(&rect(0.0, 0.0, w, h), &shade_b);
                let (dx, dy, dw, dh) = self.dialog_box();
                rt.FillRoundedRectangle(&rounded(dx, dy, dw, dh, 16.0), &card_b);
                draw(q, self.font("dialog"), rect(dx + 22.0, dy + 24.0, dw - 44.0, dh - 90.0), &text_b);
                for (hit, label) in [(Hit::Accept, self.ui.t("Usuń")), (Hit::Cancel, self.ui.t("Anuluj"))] {
                    if let Some(p) = at(&hit) {
                        let r = rounded(p.x, p.y, p.w, p.h, 10.0);
                        if hit == Hit::Accept {
                            if let Some(d) = brush(if self.dark { rgb(0xc9, 0x3c, 0x37) } else { rgb(0xd1, 0x24, 0x2f) }) {
                                rt.FillRoundedRectangle(&r, &d);
                            }
                            draw(&label, self.font("button"), rect(p.x, p.y, p.w, p.h), &white_b);
                        } else {
                            rt.FillRoundedRectangle(&r, if hover == Some(Hit::Cancel) { &hover_b } else { &card_b });
                            rt.DrawRoundedRectangle(&r, &line_b, 1.0, None);
                            draw(&label, self.font("button"), rect(p.x, p.y, p.w, p.h), &text_b);
                        }
                    }
                }
            }
            if popup_edge {
                rt.DrawRectangle(&rect(0.5, 0.5, w - 1.0, h - 1.0), &line_b, 1.0, None);
            }

            if rt.EndDraw(None, None).is_err() {
                self.rt = None;
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
        }
    }
    /// The index in `switches` of a card's n-th switch.
    fn switches_index(&self, card: usize, nth: usize) -> usize {
        self.page.cards[..card].iter().flat_map(|c| &c.rows).filter(|r| matches!(r, Row::Switch { .. })).count() + nth
    }
}

unsafe fn make_edit(parent: HWND, font: HFONT, area: bool, secret: bool, id: &str) -> HWND {
    unsafe {
        let module = GetModuleHandleW(None).unwrap_or_default();
        let mut style = WS_CHILD | WINDOW_STYLE(ES_LEFT as u32);
        style |= if area { WINDOW_STYLE(ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | ES_WANTRETURN as u32) | WS_VSCROLL } else { WINDOW_STYLE(ES_AUTOHSCROLL as u32) };
        if secret {
            style |= WINDOW_STYLE(ES_PASSWORD as u32);
        }
        let e = CreateWindowExW(WINDOW_EX_STYLE::default(), w!("EDIT"), w!(""), style, 0, 0, 10, 10, Some(parent), None, Some(module.into()), None).unwrap_or_default();
        // the field's id travels with the control
        let key = Box::into_raw(Box::new(id.to_string())) as usize;
        let _ = SetWindowSubclass(e, Some(edit_proc), 35, key);
        SendMessageW(e, 0x00C5 /* EM_LIMITTEXT */, Some(WPARAM(if area { 100_000 } else { 2048 })), None);
        SendMessageW(e, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        e
    }
}

/* -------------------------------------------------------------- lifecycle */

pub struct Open {
    pub owner: HWND,
    pub proxy: EventLoopProxy<Event>,
    pub def: &'static Def,
    pub state: Value,
    pub bounds: (i32, i32, i32, i32),
    pub scale: f32,
    pub accent: (u8, u8, u8),
    /// The view to start in (from the address's #hash).
    pub view: String,
}

/// The route of the page on screen.
pub fn route() -> Option<&'static str> {
    WIN.with(|s| s.try_borrow().ok().and_then(|s| s.as_ref().map(|w| w.def.route)))
}

pub fn open(o: Open) {
    close();
    let opened = o.def.opened.map(|a| (a, o.proxy.clone()));
    let scale = o.scale.max(0.5);
    let (x, y, w, h) = o.bounds;
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: module.into(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&class);
        let Ok(factory) = D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) else { return };
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW, CLASS, w!("Orbit page"), WS_POPUP | WS_CLIPCHILDREN, x, y, w.max(1), h.max(1), Some(o.owner), None, Some(module.into()), None) else {
            return;
        };
        let px = (14.0 * scale).round() as i32;
        let font = CreateFontW(-px, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, (DEFAULT_PITCH.0 | FF_SWISS.0) as u32, w!("Segoe UI"));
        let dw = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED).ok();
        let stroke = factory
            .CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, dashStyle: D2D1_DASH_STYLE_SOLID, dashOffset: 0.0 },
                None,
            )
            .ok();
        let lang = o.state["preferences"]["uiLanguage"].as_str().unwrap_or("en").to_string();
        let mut win = Win {
            hwnd,
            owner: o.owner,
            proxy: o.proxy,
            def: o.def,
            dark: o.state["dark"].as_bool().unwrap_or(false),
            state: o.state,
            ui: Ui { lang, view: o.view.clone(), ..Default::default() },
            page: Page::default(),
            acts: HashMap::new(),
            switches: Vec::new(),
            opens: Vec::new(),
            edits: HashMap::new(),
            menu: None,
            confirm: None,
            errors: HashMap::new(),
            scroll: 0.0,
            content_h: 0.0,
            max_h: h,
            hover: None,
            tracking: false,
            sliders: Vec::new(),
            dragging: None,
            scale,
            accent: o.accent,
            factory,
            fonts: fonts(&dw),
            dw,
            rt: None,
            stroke,
            icons: HashMap::new(),
            bitmaps: HashMap::new(),
            font,
            placed: Vec::new(),
            saved: HashMap::new(),
        };
        win.rebuild();
        win.place_edits();
        WIN.with(|c| *c.borrow_mut() = Some(win));
        let _ = SetWindowPos(hwnd, Some(HWND_TOP), x, y, w.max(1), h.max(1), SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    write_test();
    // a pop-up with a text field takes the keyboard, like the web page did
    if let Some(first) = with(|w| if w.popup() { w.fields().into_iter().find_map(|f| if let Field::Text { id, .. } = f { Some(id) } else { None }) } else { None }).flatten() {
        focus_field(&first);
    }
    if let Some((a, proxy)) = opened {
        send(&proxy, a, Value::Null);
    }
}

pub fn close() {
    save_areas(Value::Null);
    let taken = WIN.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.take()));
    if let Some(w) = taken {
        unsafe {
            if GetForegroundWindow() == w.hwnd {
                let _ = crate::foreground30(w.owner);
            }
            let _ = DestroyWindow(w.hwnd);
            let _ = DeleteObject(w.font.into());
        }
        write_test();
    }
}

/// Moves the page with the window.
pub fn place(bounds: (i32, i32, i32, i32), scale: f32) {
    let moved = with(|w| {
        w.scale = scale.max(0.5);
        let (x, y, bw, bh) = bounds;
        w.max_h = bh;
        unsafe {
            let _ = SetWindowPos(w.hwnd, None, x, y, bw.max(1), bh.max(1), SWP_NOACTIVATE | SWP_NOZORDER);
        }
        w.scroll = w.scroll.min(w.max_scroll());
        w.place();
        w.place_edits();
        unsafe {
            let _ = InvalidateRect(Some(w.hwnd), None, false);
        }
    });
    if moved.is_some() {
        write_test();
    }
}

/// The browser changed: the page is built again.
pub fn sync(state: &Value, accent: (u8, u8, u8)) {
    let changed = with(|w| {
        let lang = state["preferences"]["uiLanguage"].as_str().unwrap_or("en").to_string();
        let dark = state["dark"].as_bool().unwrap_or(false);
        if *state == w.state && lang == w.ui.lang && accent == w.accent && dark == w.dark {
            return false;
        }
        w.state = state.clone();
        w.ui.lang = lang;
        w.accent = accent;
        w.dark = dark;
        w.rebuild();
        w.scroll = w.scroll.min(w.max_scroll());
        w.place();
        w.place_edits();
        unsafe {
            for (e, _) in w.edits.values() {
                let _ = InvalidateRect(Some(*e), None, true);
            }
            let _ = InvalidateRect(Some(w.hwnd), None, false);
        }
        true
    });
    if changed == Some(true) {
        write_test();
    }
}

fn with<R>(f: impl FnOnce(&mut Win) -> R) -> Option<R> {
    WIN.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

fn send(proxy: &EventLoopProxy<Event>, action: &str, value: Value) {
    let _ = proxy.send_event(Event::ShortcutValue(action.into(), value));
}

fn refresh() {
    with(|w| {
        w.rebuild();
        w.place_edits();
        unsafe {
            let _ = InvalidateRect(Some(w.hwnd), None, false);
        }
    });
    write_test();
}

fn text_of(edit: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(edit).max(0) as usize;
        let mut buf = vec![0u16; n + 1];
        let got = GetWindowTextW(edit, &mut buf).max(0) as usize;
        String::from_utf16_lossy(&buf[..got])
    }
}

fn set_text(edit: HWND, s: &str) {
    let text: Vec<u16> = s.replace("\r\n", "\n").replace('\n', "\r\n").encode_utf16().chain([0]).collect();
    unsafe {
        let _ = SetWindowTextW(edit, PCWSTR(text.as_ptr()));
    }
}

fn focus_field(id: &str) {
    let Some((hwnd, edit)) = with(|w| (w.hwnd, w.edits.get(id).map(|(e, _)| *e))) else { return };
    let Some(edit) = edit else { return };
    unsafe {
        let _ = crate::foreground30(hwnd);
        let _ = SetFocus(Some(edit));
        SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

fn release() {
    if let Some((hwnd, owner)) = with(|w| (w.hwnd, w.owner)) {
        unsafe {
            if GetForegroundWindow() == hwnd {
                let _ = crate::foreground30(owner);
            }
        }
    }
}

/// The form a field belongs to.
fn form_of(w: &Win, field: &str) -> Option<String> {
    w.page.cards.iter().flat_map(|c| &c.rows).find_map(|r| match r {
        Row::Form { id, fields, .. } if fields.iter().any(|f| matches!(f, Field::Text { id: i, .. } | Field::Choice { id: i, .. } if i == field)) => Some(id.clone()),
        _ => None,
    })
}

fn submit(form: &str) {
    let Some((proxy, def, state, values, texts)) = with(|w| {
        // the fields' current text
        for (id, (e, _)) in &w.edits {
            w.ui.values.insert(id.clone(), text_of(*e).replace("\r\n", "\n"));
        }
        let mut values = HashMap::new();
        let mut texts = Vec::new();
        let prefix = format!("{form}:");
        for c in &w.page.cards {
            for r in &c.rows {
                // choices on their own line named "<form>:..." belong to the form
                if let Row::Select { field: Field::Choice { id, selected, .. }, .. } = r
                    && id.starts_with(&prefix)
                {
                    values.insert(id.clone(), w.ui.value(id).unwrap_or(selected).to_string());
                }
                if let Row::Form { id, fields, .. } = r
                    && id == form
                {
                    for f in fields {
                        match f {
                            Field::Text { id, .. } => {
                                values.insert(id.clone(), w.ui.value(id).unwrap_or("").to_string());
                                texts.push(id.clone());
                            }
                            Field::Choice { id, selected, .. } => {
                                values.insert(id.clone(), w.ui.value(id).unwrap_or(selected).to_string());
                            }
                        }
                    }
                }
            }
        }
        (w.proxy.clone(), w.def, w.state.clone(), values, texts)
    }) else {
        return;
    };
    match (def.submit)(form, &values, &state) {
        Ok((action, payload)) => {
            with(|w| {
                w.errors.remove(form);
                if w.ui.view == form {
                    w.ui.view.clear();
                }
                for id in &texts {
                    w.ui.values.insert(id.clone(), String::new());
                    if let Some((e, _)) = w.edits.get(id) {
                        set_text(*e, "");
                    }
                }
            });
            release();
            send(&proxy, &action, payload);
        }
        Err(e) => {
            with(|w| {
                w.errors.insert(form.to_string(), e);
            });
            if let Some(first) = texts.first() {
                focus_field(first);
            }
        }
    }
    refresh();
}

/// Runs a button's or row's act.
fn run_act(act: Act) {
    let Some(proxy) = with(|w| w.proxy.clone()) else { return };
    match act {
        Act::Send(a, v) => {
            save_areas(Value::Null);
            send(&proxy, &a, v)
        }
        Act::Many(list) => {
            for a in list {
                run_act(a);
            }
            return;
        }
        Act::Copy(text) => {
            if let Some(hwnd) = with(|w| w.hwnd) {
                copy_text(hwnd, &text);
            }
        }
        Act::Areas(extra) => save_areas(extra),
        Act::Fill(field, text) => {
            with(|w| {
                w.ui.values.insert(field.clone(), text.clone());
                if let Some((e, _)) = w.edits.get(&field) {
                    set_text(*e, &text);
                }
            });
            focus_field(&field);
        }
        Act::Submit(form) => submit(&form),
        Act::Open(url) => send(&proxy, "navigate", json!(url)),
        Act::Close => {
            if let Some((a, v)) = with(|w| w.def.closing.and_then(|f| f(&w.state))).flatten() {
                send(&proxy, &a, v);
            }
            send(&proxy, "app-close", Value::Null);
            close();
            return;
        }
        Act::View(v) => {
            with(|w| {
                w.ui.view = v;
                w.scroll = 0.0;
            });
        }
    }
    refresh();
}

/// Saves the page's text areas (when changed, or always with extra fields).
fn save_areas(extra: Value) {
    let out = with(|w| {
        let values = if extra.is_object() {
            Some(w.area_ids().iter().map(|id| (id.clone(), w.ui.value(id).unwrap_or("").to_string())).collect::<HashMap<_, _>>())
        } else {
            w.unsaved()
        }?;
        let (a, mut p) = (w.def.submit)("areas", &values, &w.state).ok()?;
        if let (Some(obj), Some(more)) = (p.as_object_mut(), extra.as_object()) {
            for (k, v) in more {
                obj.insert(k.clone(), v.clone());
            }
        }
        w.saved.extend(values);
        unsafe {
            let _ = KillTimer(Some(w.hwnd), 2);
        }
        Some((w.proxy.clone(), a, p))
    })
    .flatten();
    if let Some((proxy, a, p)) = out {
        send(&proxy, &a, p);
    }
}

/// (r, g, b) of "#rrggbb".
pub fn parse_hex(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
    let n = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some((n(0)?, n(2)?, n(4)?))
}

fn copy_text(owner: HWND, text: &str) {
    use windows::Win32::{
        Foundation::{GlobalFree, HANDLE},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
        },
    };
    let data: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2) else { return };
        let target = GlobalLock(mem);
        if target.is_null() {
            let _ = GlobalFree(Some(mem));
            return;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), target.cast::<u16>(), data.len());
        let _ = GlobalUnlock(mem);
        if OpenClipboard(Some(owner)).is_ok() {
            let _ = EmptyClipboard();
            if SetClipboardData(13, Some(HANDLE(mem.0))).is_err() {
                let _ = GlobalFree(Some(mem));
            }
            let _ = CloseClipboard();
        } else {
            let _ = GlobalFree(Some(mem));
        }
    }
}

fn clicked(hit: Hit) {
    match hit {
        // sliders act on press and drag
        Hit::Slider(_) => {}
        Hit::Close => run_act(Act::Close),
        Hit::Btn(key) => {
            let Some((act, ask)) = with(|w| w.acts.get(&key).cloned()).flatten() else { return };
            match ask {
                Some(q) => {
                    with(|w| w.confirm = Some((q, act)));
                    refresh();
                }
                None => run_act(act),
            }
        }
        Hit::Field(id) => focus_field(&id),
        Hit::Choice(id) => {
            with(|w| {
                let field = w.fields().into_iter().find(|f| matches!(f, Field::Choice { id: i, .. } if *i == id));
                if let (Some(Field::Choice { options, selected, .. }), Some(p)) = (field, w.placed.iter().find(|p| p.hit == Hit::Choice(id.clone())).cloned()) {
                    w.ui.values.entry(id.clone()).or_insert(selected);
                    let (_, h) = w.size();
                    let mh = options.len() as f32 * 32.0 + 12.0;
                    let my = if p.y + p.h + 4.0 + mh > h { (p.y - 4.0 - mh).max(8.0) } else { p.y + p.h + 4.0 };
                    w.menu = Some(Menu { field: id.clone(), options, at: (p.x, my, p.w.max(180.0)) });
                }
            });
            refresh();
        }
        Hit::Option(i) => {
            let chosen = with(|w| {
                let m = w.menu.take()?;
                let (v, _) = m.options.get(i)?.clone();
                w.ui.values.insert(m.field.clone(), v.clone());
                // a choice outside a form saves at once
                let lone = form_of(w, &m.field).is_none();
                Some((m.field, v, lone, w.proxy.clone(), w.def, w.state.clone()))
            })
            .flatten();
            if let Some((field, v, true, proxy, def, state)) = chosen {
                let values = HashMap::from([(field.clone(), v)]);
                if let Ok((a, p)) = (def.submit)(&field, &values, &state) {
                    send(&proxy, &a, p);
                }
            }
            refresh();
        }
        Hit::Switch(i) => {
            if let Some(a) = with(|w| w.switches.get(i).cloned()).flatten() {
                run_act(a);
            }
        }
        Hit::Open(i) => {
            if let Some(a) = with(|w| w.opens.get(i).cloned()).flatten() {
                run_act(a);
            }
        }
        Hit::Accept => {
            if let Some((_, act)) = with(|w| w.confirm.take()).flatten() {
                run_act(act);
            }
        }
        Hit::Cancel => {
            with(|w| w.confirm = None);
            refresh();
        }
    }
}

fn hit_name(h: &Hit) -> String {
    match h {
        Hit::Btn(k) => k.split_once(':').map(|(_, l)| l.to_string()).unwrap_or_default(),
        other => format!("{other:?}"),
    }
}

/// For end-to-end tests: what the page shows and where (device pixels).
fn write_test() {
    let Some(dir) = std::env::var_os("ORBIT_TEST_DATA") else { return };
    let path = std::path::PathBuf::from(dir).join("page30.json");
    let data = WIN.with(|s| {
        s.try_borrow().ok().and_then(|s| {
            s.as_ref().map(|w| {
                let sc = w.scale;
                let pt = |p: &Placed| json!([(p.x + p.w / 2.0) * sc, (p.y + p.h / 2.0) * sc]);
                let buttons: Vec<Value> = w.placed.iter().filter(|p| matches!(p.hit, Hit::Btn(_))).map(|p| json!({"label": hit_name(&p.hit), "at": pt(p), "enabled": matches!(&p.hit, Hit::Btn(k) if w.acts.contains_key(k))})).collect();
                let fields: Value = w
                    .edits
                    .iter()
                    .map(|(id, (e, _))| (id.clone(), json!({"hwnd": e.0 as usize, "at": w.placed.iter().find(|p| p.hit == Hit::Field(id.clone())).map(pt)})))
                    .collect::<serde_json::Map<_, _>>()
                    .into();
                let choices: Value = w
                    .placed
                    .iter()
                    .filter_map(|p| if let Hit::Choice(id) = &p.hit { Some((id.clone(), json!({"at": pt(p), "value": w.ui.value(id)}))) } else { None })
                    .collect::<serde_json::Map<_, _>>()
                    .into();
                let switches: Vec<Value> = w.placed.iter().filter(|p| matches!(p.hit, Hit::Switch(_))).map(pt).collect();
                let opens: Vec<Value> = w.placed.iter().filter(|p| matches!(p.hit, Hit::Open(_))).map(pt).collect();
                let menu: Option<Vec<Value>> = w.menu.as_ref().map(|m| {
                    m.options.iter().enumerate().map(|(i, (v, l))| json!({"value": v, "label": l, "at": w.placed.iter().find(|p| p.hit == Hit::Option(i)).map(pt)})).collect()
                });
                let at = |h: Hit| w.placed.iter().find(|p| p.hit == h).map(pt);
                let rows: Vec<Value> = w
                    .page
                    .cards
                    .iter()
                    .flat_map(|c| {
                        let card = c.title.clone();
                        c.rows.iter().map(move |r| {
                            let (kind, text) = match r {
                                Row::Text { text, .. } => ("text", text.clone()),
                                Row::Big { value, caption } => ("big", format!("{value} {caption}")),
                                Row::Numbers(n) => ("numbers", n.iter().map(|(v, l)| format!("{v} {l}")).collect::<Vec<_>>().join(" | ")),
                                Row::Bars(b) => ("bars", b.iter().map(|(l, _, v)| format!("{l} {v}")).collect::<Vec<_>>().join(" | ")),
                                Row::Entry { title, sub, value, .. } => ("entry", format!("{title} | {sub} | {value}")),
                                Row::Form { id, error, .. } => ("form", format!("{id} {}", error.clone().unwrap_or_default())),
                                Row::Switch { title, on, .. } => ("switch", format!("{title} {on}")),
                                Row::Select { title, .. } => ("select", title.clone()),
                                Row::Buttons(b) => ("buttons", b.iter().map(|b| b.label.clone()).collect::<Vec<_>>().join(" | ")),
                                Row::Empty(t) => ("empty", t.clone()),
                                Row::Qr(rows) => ("qr", rows.len().to_string()),
                                Row::Slider { value, .. } => ("slider", value.to_string()),
                                Row::Area { id, .. } => ("area", id.clone()),
                                Row::Search { id, .. } => ("search", id.clone()),
                            };
                            json!({"card": card, "kind": kind, "text": text})
                        })
                    })
                    .collect();
                let (cw_, ch_) = w.size();
                json!({"route": w.def.route, "hwnd": w.hwnd.0 as usize, "size": [cw_ * sc, ch_ * sc], "title": w.page.title, "view": w.ui.view, "rows": rows, "buttons": buttons, "fields": fields, "choices": choices, "sliders": w.sliders.iter().enumerate().map(|(i, sl)| json!({"value": sl.3, "at": w.placed.iter().find(|p| p.hit == Hit::Slider(i)).map(|p| json!([p.x * sc, (p.y + p.h / 2.0) * sc, p.w * sc]))})).collect::<Vec<_>>(),
                    "switches": switches, "opens": opens, "menu": menu, "confirm": w.confirm.as_ref().map(|(q, _)| q.clone()),
                    "hits": {"close": at(Hit::Close), "accept": at(Hit::Accept), "cancel": at(Hit::Cancel)}})
            })
        })
    });
    match data {
        Some(d) => {
            let _ = std::fs::write(path, d.to_string());
        }
        None => {
            let _ = std::fs::remove_file(path);
        }
    }
}

unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, data: usize) -> LRESULT {
    unsafe {
        let id = || (*(data as *const String)).clone();
        match msg {
            WM_NCDESTROY => {
                drop(Box::from_raw(data as *mut String));
                DefSubclassProc(hwnd, msg, wparam, lparam)
            }
            WM_GETDLGCODE => LRESULT(DLGC_WANTALLKEYS as isize | DefSubclassProc(hwnd, msg, wparam, lparam).0),
            WM_CHAR if wparam.0 == 27 || wparam.0 == 9 => LRESULT(0),
            WM_CHAR if wparam.0 == 13 && GetWindowLongW(hwnd, GWL_STYLE) & ES_MULTILINE as i32 == 0 => LRESULT(0),
            WM_PAINT if GetWindowTextLengthW(hwnd) == 0 => {
                let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                let field = id();
                let cue = with(|w| {
                    let placeholder = w.fields().into_iter().find_map(|f| match f {
                        Field::Text { id, placeholder, .. } if id == field => Some(placeholder),
                        _ => None,
                    })?;
                    Some((colorref(colors(w.dark)[5]), placeholder))
                })
                .flatten();
                if let Some((muted, text)) = cue.filter(|(_, t)| !t.is_empty()) {
                    let _ = HideCaret(Some(hwnd));
                    let dc = GetDC(Some(hwnd));
                    let font = HFONT(SendMessageW(hwnd, WM_GETFONT, None, None).0 as *mut _);
                    let old = SelectObject(dc, font.into());
                    SetTextColor(dc, muted);
                    SetBkMode(dc, TRANSPARENT);
                    let mut t: Vec<u16> = text.encode_utf16().collect();
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    rc.left += 2;
                    DrawTextW(dc, &mut t, &mut rc, DT_LEFT | DT_TOP | DT_SINGLELINE | DT_NOPREFIX);
                    SelectObject(dc, old);
                    ReleaseDC(Some(hwnd), dc);
                    let _ = ShowCaret(Some(hwnd));
                }
                r
            }
            WM_CHAR | WM_KEYUP | WM_SETTEXT => {
                let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                let field = id();
                let text = text_of(hwnd).replace("\r\n", "\n");
                let (changed, search) = with(|w| {
                    let changed = w.ui.values.get(&field) != Some(&text);
                    w.ui.values.insert(field.clone(), text);
                    if changed && w.is_area(&field) {
                        let _ = SetTimer(Some(w.hwnd), 2, 700, None);
                    }
                    (changed, w.is_search(&field))
                })
                .unwrap_or((false, false));
                if changed && search {
                    refresh();
                }
                let _ = InvalidateRect(Some(hwnd), None, true);
                r
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                if let Some(parent) = with(|w| w.hwnd) {
                    let _ = InvalidateRect(Some(parent), None, false);
                }
                if msg == WM_KILLFOCUS {
                    // text areas save when the keyboard leaves them
                    save_areas(Value::Null);
                }
                r
            }
            WM_KEYDOWN => {
                let key = VIRTUAL_KEY(wparam.0 as u16);
                let multiline = GetWindowLongW(hwnd, GWL_STYLE) & ES_MULTILINE as i32 != 0;
                match key {
                    VK_ESCAPE => {
                        release();
                        LRESULT(0)
                    }
                    VK_RETURN if !multiline => {
                        let field = id();
                        match with(|w| (form_of(w, &field), w.is_area(&field), w.fields())) {
                            Some((Some(form), _, _)) => submit(&form),
                            Some((None, true, fields)) => {
                                // the next field of the page takes the keyboard
                                save_areas(Value::Null);
                                let ids: Vec<String> = fields.into_iter().filter_map(|f| if let Field::Text { id, .. } = f { Some(id) } else { None }).collect();
                                if let Some(next) = ids.iter().position(|i| *i == field).and_then(|k| ids.get(k + 1)) {
                                    focus_field(next);
                                }
                            }
                            // Enter in a search box opens the first result
                            Some((None, false, _)) => {
                                if let Some(first) = with(|w| w.opens.first().cloned()).flatten() {
                                    run_act(first);
                                }
                            }
                            _ => {}
                        }
                        LRESULT(0)
                    }
                    _ if GetKeyState(VK_CONTROL.0 as i32) < 0 && key == VIRTUAL_KEY(b'A' as u16) => {
                        SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                        LRESULT(0)
                    }
                    _ => DefSubclassProc(hwnd, msg, wparam, lparam),
                }
            }
            _ => DefSubclassProc(hwnd, msg, wparam, lparam),
        }
    }
}

fn cursor_hit(hwnd: HWND) -> Option<Hit> {
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
        let _ = ScreenToClient(hwnd, &mut pt);
    }
    with(|w| w.hit(pt.x as f32 / w.scale, pt.y as f32 / w.scale)).flatten()
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        let at = || ((lparam.0 & 0xffff) as i16 as f32, ((lparam.0 >> 16) & 0xffff) as i16 as f32);
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                let busy = match WIN.with(|s| s.try_borrow().map(|s| s.as_ref().is_some_and(|s| s.hwnd == hwnd))) {
                    Err(_) => true,
                    Ok(true) => with(|s| s.paint()).is_none(),
                    Ok(false) => false,
                };
                let _ = EndPaint(hwnd, &ps);
                if busy {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_TIMER if wparam.0 == 2 => {
                let _ = KillTimer(Some(hwnd), 2);
                save_areas(Value::Null);
                LRESULT(0)
            }
            WM_CTLCOLOREDIT => {
                let c = with(|w| {
                    let c = colors(w.dark);
                    (c[4], c[1])
                });
                match c {
                    Some((text, bg)) => {
                        let hdc = HDC(wparam.0 as *mut _);
                        SetTextColor(hdc, colorref(text));
                        SetBkColor(hdc, colorref(bg));
                        SetDCBrushColor(hdc, colorref(bg));
                        LRESULT(GetStockObject(DC_BRUSH).0 as isize)
                    }
                    None => DefWindowProcW(hwnd, msg, wparam, lparam),
                }
            }
            WM_MOUSEACTIVATE => {
                let field = matches!(cursor_hit(hwnd), Some(Hit::Field(_)));
                LRESULT((if field { MA_ACTIVATE } else { MA_NOACTIVATE }) as isize)
            }
            WM_LBUTTONDOWN => {
                let (x, y) = at();
                let sent = with(|s| match s.hit(x / s.scale, y / s.scale) {
                    Some(Hit::Slider(i)) => {
                        s.dragging = Some(i);
                        let _ = SetCapture(hwnd);
                        let out = s.slide(i, x / s.scale);
                        let _ = InvalidateRect(Some(hwnd), None, false);
                        out
                    }
                    _ => None,
                })
                .flatten();
                if let (Some((a, v)), Some(proxy)) = (sent, with(|s| s.proxy.clone())) {
                    send(&proxy, &a, v);
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE if with(|s| s.dragging.is_some()).unwrap_or(false) => {
                let (x, _) = at();
                let sent = with(|s| {
                    let i = s.dragging?;
                    let out = s.slide(i, x / s.scale);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    out
                })
                .flatten();
                if let (Some((a, v)), Some(proxy)) = (sent, with(|s| s.proxy.clone())) {
                    send(&proxy, &a, v);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP if with(|s| s.dragging.is_some()).unwrap_or(false) => {
                with(|s| s.dragging = None);
                let _ = ReleaseCapture();
                refresh();
                LRESULT(0)
            }
            WM_MOUSEMOVE | WM_MOUSELEAVE => {
                let (x, y) = at();
                with(|s| {
                    let hover = if msg == WM_MOUSELEAVE {
                        s.tracking = false;
                        None
                    } else {
                        if !s.tracking {
                            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                            let _ = TrackMouseEvent(&mut t);
                            s.tracking = true;
                        }
                        s.hit(x / s.scale, y / s.scale)
                    };
                    if hover != s.hover {
                        s.hover = hover;
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
                LRESULT(0)
            }
            WM_SETCURSOR => {
                let cursor = with(|s| match s.hover {
                    Some(Hit::Field(_)) => IDC_IBEAM,
                    Some(_) => IDC_HAND,
                    None => IDC_ARROW,
                })
                .unwrap_or(IDC_ARROW);
                let _ = SetCursor(LoadCursorW(None, cursor).ok());
                LRESULT(1)
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) & 0xffff) as i16 as f32;
                with(|s| {
                    if s.menu.is_none() && s.confirm.is_none() {
                        s.scroll = (s.scroll - delta / 120.0 * 80.0).clamp(0.0, s.max_scroll());
                        s.hover = None;
                        s.place();
                        s.place_edits();
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
                write_test();
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let (x, y) = at();
                let out = with(|s| (s.hit(x / s.scale, y / s.scale), s.menu.is_some() || s.confirm.is_some()));
                match out {
                    Some((Some(hit), _)) => clicked(hit),
                    Some((None, true)) => {
                        with(|s| {
                            s.menu = None;
                            s.confirm = None;
                        });
                        refresh();
                    }
                    Some((None, false)) => release(),
                    None => {}
                }
                LRESULT(0)
            }
            WM_KEYDOWN if wparam.0 == VK_ESCAPE.0 as usize => {
                let open = with(|s| s.menu.take().is_some() | s.confirm.take().is_some()).unwrap_or(false);
                if open {
                    refresh();
                } else {
                    run_act(Act::Close);
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/* ------------------------------------------------------------------ engine */

impl crate::Engine {
    /// Opens a native Orbit page when the native frame is on and the page has
    /// one; returns false to let the web panel open instead.
    pub(crate) fn page30(&mut self, address: &str, route: &str) -> bool {
        if !self.menus30() || !crate::frame30::active() || address.contains("?web") {
            return false;
        }
        let Some(def) = crate::pages30::find(route) else { return false };
        let view = address.split_once('#').map(|(_, h)| h.to_string()).unwrap_or_default();
        if route_open() == Some(route) {
            if !view.is_empty() {
                run_act(Act::View(view));
                return true;
            }
            // a drawer's button closes it again
            if def.drawer {
                close();
            }
            return true;
        }
        self.close_app();
        crate::panel30::close();
        let root = {
            use wry::WebViewExtWindows;
            unsafe { GetAncestor(self.chrome.hwnd(), GA_ROOT) }
        };
        open(Open {
            owner: root,
            proxy: self.proxy.clone(),
            def,
            state: self.panel_state(route),
            bounds: self.page_bounds30(def),
            scale: (self.window.scale_factor() * self.css23()) as f32,
            accent: crate::frame30::accent_of(&self.store.preferences.accent),
            view,
        });
        true
    }

    /// Keeps the native page over the page area.
    pub(crate) fn layout_page30(&self) {
        if let Some(route) = route_open() {
            if let Some(def) = crate::pages30::find(route) {
                place(self.page_bounds30(def), (self.window.scale_factor() * self.css23()) as f32);
            }
        }
    }

    fn page_bounds30(&self, def: &Def) -> (i32, i32, i32, i32) {
        if crate::popup_route(def.route) {
            use wry::WebViewExtWindows;
            let scale = self.window.scale_factor();
            let (x, y, w, _) = self.app_rect(def.route, false, false, false);
            // the popup shrinks to what it shows; it may grow to the window's bottom
            let room = self.window.inner_size().to_logical::<f64>(scale).height;
            let h = (room - y - self.shelf_height() - 12.0).max(80.0);
            let root = unsafe { GetAncestor(self.chrome.hwnd(), GA_ROOT) };
            let mut p = windows::Win32::Foundation::POINT { x: (x * scale).round() as i32, y: (y * scale).round() as i32 };
            unsafe {
                let _ = windows::Win32::Graphics::Gdi::ClientToScreen(root, &mut p);
            }
            return (p.x, p.y, (w * scale).round() as i32, (h * scale).round() as i32);
        }
        if def.drawer { self.history_bounds30() } else { self.downloads_bounds30() }
    }

    /// Feeds the open native page its state.
    pub(crate) fn sync_page30(&self) {
        if let Some(route) = route_open() {
            sync(&self.panel_state(route), crate::frame30::accent_of(&self.store.preferences.accent));
        }
    }
}

/// Whether a native full page (settings, history…) covers the tab: questions wait for it.
pub(crate) fn full_page_open() -> bool {
    crate::settings30::is_open()
        || crate::history30::is_open()
        || crate::downloads30::is_open()
        || crate::bookmarks30::is_open()
        || route_open().is_some_and(|r| !crate::popup_route(r))
}

pub(crate) fn route_open() -> Option<&'static str> {
    route()
}

