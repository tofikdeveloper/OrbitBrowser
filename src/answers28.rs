//! Orbit 0.27: quick answers in the address bar. Arithmetic ("2+2*3",
//! "200 + 10%"), percentages ("15% z 240"), units ("10 km na mile"),
//! currencies ("100 usd na pln", with ECB rates) and the time in a city
//! ("godzina w Tokio"). Everything is worked out locally; only the daily
//! exchange rates are downloaded, and only when a currency is asked about.
use serde_json::{json, Value};
use std::collections::HashMap;

/// What the address bar can answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    Number { value: f64, detail: String, kind: &'static str },
    Unit { value: f64, unit: String, detail: String },
    Currency { amount: f64, from: String, to: String },
    Time { zone: &'static str, city: String },
}

fn normalize(q: &str) -> String {
    let lower = q.trim().trim_end_matches(['?', '=']).trim().to_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    let mut out = String::with_capacity(lower.len());
    for (i, &c) in chars.iter().enumerate() {
        let digit = |j: Option<&char>| j.is_some_and(|c| c.is_ascii_digit());
        match c {
            ',' if i > 0 && digit(chars.get(i - 1)) && digit(chars.get(i + 1)) => out.push('.'),
            '×' | '·' => out.push('*'),
            '÷' => out.push('/'),
            '−' | '–' => out.push('-'),
            '\u{a0}' => out.push(' '),
            _ => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/* ---------------- arithmetic ---------------- */

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Op(char),
    Open,
    Close,
    Pct,
    Sqrt,
    Pi,
}

fn tokenize(s: &str) -> Option<Vec<Tok>> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == ' ' {
            i += 1;
        } else if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(|c| c.is_ascii_digit())) {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            if text.matches('.').count() > 1 {
                return None;
            }
            out.push(Tok::Num(text.parse().ok()?));
        } else if "+-*/^".contains(c) {
            out.push(Tok::Op(c));
            i += 1;
        } else if c == 'x' && matches!(out.last(), Some(Tok::Num(_) | Tok::Close | Tok::Pct)) {
            out.push(Tok::Op('*'));
            i += 1;
        } else if c == '(' {
            out.push(Tok::Open);
            i += 1;
        } else if c == ')' {
            out.push(Tok::Close);
            i += 1;
        } else if c == '%' {
            out.push(Tok::Pct);
            i += 1;
        } else if c == '√' {
            out.push(Tok::Sqrt);
            i += 1;
        } else if c == 'π' {
            out.push(Tok::Pi);
            i += 1;
        } else if s[s.char_indices().nth(i)?.0..].starts_with("sqrt") {
            out.push(Tok::Sqrt);
            i += 4;
        } else if s[s.char_indices().nth(i)?.0..].starts_with("pi") {
            out.push(Tok::Pi);
            i += 2;
        } else {
            return None;
        }
    }
    Some(out)
}

struct Calc {
    toks: Vec<Tok>,
    at: usize,
    depth: usize,
}

impl Calc {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }
    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.at).cloned();
        self.at += 1;
        t
    }
    /// expr = term (('+'|'-') term)*; "a + b%" adds b percent of a.
    fn expr(&mut self) -> Option<f64> {
        let (mut v, pct) = self.term()?;
        if pct {
            v /= 100.0;
        }
        while let Some(Tok::Op(op @ ('+' | '-'))) = self.peek().cloned() {
            self.at += 1;
            let (r, pct) = self.term()?;
            let r = if pct { v * r / 100.0 } else { r };
            v = if op == '+' { v + r } else { v - r };
        }
        Some(v)
    }
    fn term(&mut self) -> Option<(f64, bool)> {
        let (mut v, mut pct) = self.factor()?;
        while let Some(Tok::Op(op @ ('*' | '/'))) = self.peek().cloned() {
            self.at += 1;
            if pct {
                v /= 100.0;
                pct = false;
            }
            let (r, rp) = self.factor()?;
            let r = if rp { r / 100.0 } else { r };
            v = if op == '*' { v * r } else { v / r };
        }
        Some((v, pct))
    }
    fn factor(&mut self) -> Option<(f64, bool)> {
        let (v, pct) = self.unary()?;
        if self.peek() == Some(&Tok::Op('^')) {
            self.at += 1;
            let base = if pct { v / 100.0 } else { v };
            let (e, ep) = self.factor()?;
            return Some((base.powf(if ep { e / 100.0 } else { e }), false));
        }
        Some((v, pct))
    }
    fn unary(&mut self) -> Option<(f64, bool)> {
        match self.peek() {
            Some(Tok::Op('-')) => {
                self.at += 1;
                let (v, p) = self.unary()?;
                Some((-v, p))
            }
            Some(Tok::Op('+')) => {
                self.at += 1;
                self.unary()
            }
            _ => {
                let v = self.primary()?;
                if self.peek() == Some(&Tok::Pct) {
                    self.at += 1;
                    return Some((v, true));
                }
                Some((v, false))
            }
        }
    }
    fn primary(&mut self) -> Option<f64> {
        self.depth += 1;
        if self.depth > 64 {
            return None;
        }
        let v = match self.next()? {
            Tok::Num(n) => n,
            Tok::Pi => std::f64::consts::PI,
            Tok::Open => {
                let v = self.expr()?;
                if self.next()? != Tok::Close {
                    return None;
                }
                v
            }
            Tok::Sqrt => {
                let (v, p) = self.unary()?;
                (if p { v / 100.0 } else { v }).sqrt()
            }
            _ => return None,
        };
        self.depth -= 1;
        Some(v)
    }
}

/// Works out an arithmetic expression; plain numbers are not answers.
pub fn calculate(q: &str) -> Option<f64> {
    let toks = tokenize(q)?;
    let binary = toks.windows(2).any(|w| matches!(w, [Tok::Num(_) | Tok::Close | Tok::Pct | Tok::Pi, Tok::Op(_)]))
        || toks.iter().any(|t| matches!(t, Tok::Sqrt | Tok::Pi));
    if !binary || toks.len() > 200 {
        return None;
    }
    let mut c = Calc { toks, at: 0, depth: 0 };
    let v = c.expr()?;
    (c.at == c.toks.len() && v.is_finite()).then_some(v)
}

/* ---------------- units ---------------- */

const CONNECTORS: [&str; 14] = [" na ", " to ", " in ", " into ", " w ", " we ", " en ", " a ", " в ", " во ", " nach ", " zu ", " -> ", " = "];

/// (category, factor to the base unit, label, aliases)
const UNITS: &[(&str, f64, &str, &[&str])] = &[
    ("len", 1.0, "m", &["m", "metr", "metry", "metrów", "metra", "meter", "meters", "metre", "metres", "metro", "metros", "м", "метр", "метра", "метров"]),
    ("len", 1000.0, "km", &["km", "kilometr", "kilometry", "kilometrów", "kilometra", "kilometer", "kilometers", "kilometre", "kilometres", "kilómetro", "kilómetros", "км", "километр", "километра", "километров"]),
    ("len", 0.01, "cm", &["cm", "centymetr", "centymetry", "centymetrów", "centimeter", "centimeters", "centímetro", "centímetros", "см", "сантиметр", "сантиметров", "zentimeter"]),
    ("len", 0.001, "mm", &["mm", "milimetr", "milimetry", "milimetrów", "millimeter", "millimeters", "milímetro", "milímetros", "мм", "миллиметр", "миллиметров"]),
    ("len", 1609.344, "mi", &["mi", "mila", "mile", "mil", "miles", "milla", "millas", "миля", "мили", "миль", "meile", "meilen"]),
    ("len", 0.3048, "ft", &["ft", "stopa", "stopy", "stóp", "foot", "feet", "pie", "pies", "фут", "фута", "футов", "fuß"]),
    ("len", 0.0254, "in", &["cal", "cale", "cali", "inch", "inches", "pulgada", "pulgadas", "дюйм", "дюйма", "дюймов", "zoll", "\""]),
    ("len", 0.9144, "yd", &["yd", "jard", "jardy", "jardów", "yard", "yards", "yarda", "yardas", "ярд", "ярда", "ярдов"]),
    ("mass", 1.0, "kg", &["kg", "kilogram", "kilogramy", "kilogramów", "kilo", "kilos", "kilogramo", "kilogramos", "кг", "килограмм", "килограмма", "килограммов", "kilogramm"]),
    ("mass", 0.001, "g", &["g", "gram", "gramy", "gramów", "grams", "gramo", "gramos", "г", "грамм", "грамма", "граммов", "gramm"]),
    ("mass", 1000.0, "t", &["t", "tona", "tony", "ton", "tonne", "tonnes", "tonelada", "toneladas", "тонна", "тонны", "тонн", "tonnen"]),
    ("mass", 0.45359237, "lb", &["lb", "lbs", "funt", "funty", "funtów", "pound", "pounds", "libra", "libras", "фунт", "фунта", "фунтов", "pfund"]),
    ("mass", 0.028349523125, "oz", &["oz", "uncja", "uncje", "uncji", "ounce", "ounces", "onza", "onzas", "унция", "унции", "унций", "unze", "unzen"]),
    ("vol", 1.0, "l", &["l", "litr", "litry", "litrów", "litra", "liter", "liters", "litre", "litres", "litro", "litros", "л", "литр", "литра", "литров"]),
    ("vol", 0.001, "ml", &["ml", "mililitr", "mililitry", "mililitrów", "milliliter", "milliliters", "mililitro", "mililitros", "мл", "миллилитр", "миллилитров"]),
    ("vol", 3.785411784, "gal", &["gal", "galon", "galony", "galonów", "gallon", "gallons", "galón", "galones", "галлон", "галлона", "галлонов", "gallone", "gallonen"]),
    ("speed", 1.0 / 3.6, "km/h", &["km/h", "kmh", "kph", "km/godz", "км/ч"]),
    ("speed", 0.44704, "mph", &["mph", "mil/h", "миль/ч"]),
    ("speed", 1.0, "m/s", &["m/s", "м/с"]),
    ("speed", 0.514444, "kn", &["kn", "węzeł", "węzły", "węzłów", "knot", "knots", "nudo", "nudos", "узел", "узлов", "knoten"]),
    ("data", 1e3, "KB", &["kb", "kilobajt", "kilobajty", "kilobajtów", "kilobyte", "kilobytes", "кб"]),
    ("data", 1e6, "MB", &["mb", "megabajt", "megabajty", "megabajtów", "megabyte", "megabytes", "мб"]),
    ("data", 1e9, "GB", &["gb", "gigabajt", "gigabajty", "gigabajtów", "gigabyte", "gigabytes", "гб"]),
    ("data", 1e12, "TB", &["tb", "terabajt", "terabajty", "terabajtów", "terabyte", "terabytes", "тб"]),
    ("data", 1024.0, "KiB", &["kib"]),
    ("data", 1048576.0, "MiB", &["mib"]),
    ("data", 1073741824.0, "GiB", &["gib"]),
    ("time", 1.0, "s", &["s", "sek", "sekunda", "sekundy", "sekund", "second", "seconds", "sec", "segundo", "segundos", "сек", "секунда", "секунды", "секунд", "sekunde", "sekunden"]),
    ("time", 60.0, "min", &["min", "minuta", "minuty", "minut", "minute", "minutes", "minuto", "minutos", "мин", "минута", "минуты", "минут", "minuten"]),
    ("time", 3600.0, "h", &["h", "godz", "godzina", "godziny", "godzin", "hour", "hours", "hora", "horas", "час", "часа", "часов", "stunde", "stunden"]),
    ("time", 86400.0, "d", &["dzień", "dni", "doba", "day", "days", "día", "días", "день", "дня", "дней", "tag", "tage"]),
    ("time", 604800.0, "tydz.", &["tydzień", "tygodnie", "tygodni", "week", "weeks", "semana", "semanas", "неделя", "недели", "недель", "woche", "wochen"]),
    ("temp", 0.0, "°C", &["c", "°c", "℃", "celsius", "stopni celsjusza", "stopnie celsjusza", "celsjusz", "celsjusza", "цельсий", "цельсия", "grad celsius"]),
    ("temp", 0.0, "°F", &["f", "°f", "℉", "fahrenheit", "fahrenheita", "stopni fahrenheita", "фаренгейт", "фаренгейта"]),
    ("temp", 0.0, "K", &["k", "kelvin", "kelwin", "kelwina", "kelvins", "кельвин", "кельвина"]),
];

fn unit(s: &str) -> Option<(&'static str, f64, &'static str)> {
    let s = s.trim();
    UNITS.iter().find(|u| u.3.contains(&s)).map(|u| (u.0, u.1, u.2))
}

/// Splits "10 km na mile" into (10, "km", "mile"), or (10, "km", "") without a target.
fn amount_and_rest(q: &str) -> Option<(f64, String, String)> {
    let mut q = q.to_string();
    // "$100", "€5", "£3" — a currency sign in front of the amount
    let mut prefix = String::new();
    for sign in ["$", "€", "£", "¥", "zł"] {
        if let Some(rest) = q.strip_prefix(sign) {
            prefix = sign.to_string();
            q = rest.trim_start().to_string();
            break;
        }
    }
    let end = q.char_indices().find(|(_, c)| !(c.is_ascii_digit() || *c == '.')).map_or(q.len(), |(i, _)| i);
    if end == 0 {
        return None;
    }
    let amount: f64 = q[..end].parse().ok()?;
    let rest = format!(" {} ", q[end..].trim());
    let (from, to) = CONNECTORS
        .iter()
        .filter_map(|c| rest.find(c).map(|i| (i, c)))
        .min_by_key(|(i, _)| *i)
        .map(|(i, c)| (rest[..i].trim().to_string(), rest[i + c.len()..].trim().to_string()))
        .unwrap_or_else(|| (rest.trim().to_string(), String::new()));
    let from = if prefix.is_empty() { from } else if from.is_empty() { prefix } else { return None };
    Some((amount, from, to))
}

fn temperature(v: f64, from: &str, to: &str) -> f64 {
    let c = match from {
        "°F" => (v - 32.0) * 5.0 / 9.0,
        "K" => v - 273.15,
        _ => v,
    };
    match to {
        "°F" => c * 9.0 / 5.0 + 32.0,
        "K" => c + 273.15,
        _ => c,
    }
}

/* ---------------- currencies ---------------- */

/// Currencies with daily ECB reference rates.
pub const CURRENCIES: [&str; 30] = [
    "AUD", "BGN", "BRL", "CAD", "CHF", "CNY", "CZK", "DKK", "EUR", "GBP", "HKD", "HUF", "IDR", "ILS", "INR", "ISK", "JPY", "KRW", "MXN", "MYR",
    "NOK", "NZD", "PHP", "PLN", "RON", "SEK", "SGD", "THB", "TRY", "USD",
];

fn currency(s: &str) -> Option<&'static str> {
    let s = s.trim();
    if let Some(code) = CURRENCIES.iter().find(|c| c.eq_ignore_ascii_case(s)) {
        return Some(code);
    }
    const NAMES: &[(&str, &[&str])] = &[
        ("USD", &["$", "dolar", "dolary", "dolarów", "dolara", "dolar amerykański", "dollar", "dollars", "dólar", "dólares", "доллар", "доллара", "долларов", "доллары"]),
        ("EUR", &["€", "euro", "euros", "евро"]),
        ("PLN", &["zł", "zl", "złoty", "złote", "złotych", "zloty", "zlotys", "złotego", "злотый", "злотых", "злотые"]),
        ("GBP", &["£", "funt szterling", "funty szterlingi", "funtów szterlingów", "pound sterling", "pounds sterling", "libra esterlina", "libras esterlinas", "фунт стерлингов", "pfund sterling"]),
        ("CHF", &["frank", "franki", "franków", "frank szwajcarski", "swiss franc", "swiss francs", "franco suizo", "франк", "франков", "franken"]),
        ("JPY", &["¥", "jen", "jeny", "jenów", "yen", "yens", "иена", "иен", "йена"]),
        ("CZK", &["korona czeska", "korony czeskie", "koron czeskich", "kč", "czech koruna"]),
        ("SEK", &["korona szwedzka", "korony szwedzkie", "koron szwedzkich", "swedish krona"]),
        ("NOK", &["korona norweska", "korony norweskie", "koron norweskich", "norwegian krone"]),
        ("DKK", &["korona duńska", "korony duńskie", "koron duńskich", "danish krone"]),
        ("CNY", &["juan", "juany", "juanów", "yuan", "yuans", "юань", "юаней", "renminbi"]),
        ("HUF", &["forint", "forinty", "forintów", "форинт", "форинтов"]),
        ("TRY", &["lira turecka", "liry tureckie", "lir tureckich", "turkish lira", "лира", "лир"]),
        ("CAD", &["dolar kanadyjski", "dolary kanadyjskie", "dolarów kanadyjskich", "canadian dollar", "canadian dollars"]),
        ("AUD", &["dolar australijski", "dolary australijskie", "dolarów australijskich", "australian dollar", "australian dollars"]),
        ("INR", &["rupia", "rupie", "rupii", "rupee", "rupees", "рупия", "рупий"]),
        ("KRW", &["won", "wony", "wonów", "вона", "вон"]),
    ];
    NAMES.iter().find(|(_, names)| names.contains(&s)).map(|(code, _)| *code)
}

/// The currency of a "funt"/"pound" when the other side is money.
fn money(s: &str, other_is_money: bool) -> Option<&'static str> {
    currency(s).or_else(|| (other_is_money && ["funt", "funty", "funtów", "pound", "pounds", "libra", "libras", "фунт", "фунтов", "pfund"].contains(&s.trim())).then_some("GBP"))
}

fn home_currency(lang: &str, from: &str) -> &'static str {
    let home = match lang {
        "pl" => "PLN",
        "de" | "es" => "EUR",
        _ => "USD",
    };
    if home == from {
        if from == "EUR" { "USD" } else { "EUR" }
    } else {
        home
    }
}

/// Converts with ECB rates (base EUR).
pub fn convert(amount: f64, from: &str, to: &str, rates: &HashMap<String, f64>) -> Option<f64> {
    let rate = |c: &str| if c == "EUR" { Some(1.0) } else { rates.get(c).copied().filter(|r| *r > 0.0 && r.is_finite()) };
    Some(amount / rate(from)? * rate(to)?)
}

/// Rates from a Frankfurter (ECB) answer: {"base":"EUR","date":"…","rates":{…}}.
pub fn parse_rates(v: &Value) -> Option<(String, HashMap<String, f64>)> {
    if v["base"] != "EUR" {
        return None;
    }
    let date: String = v["date"].as_str()?.chars().filter(|c| c.is_ascii_digit() || *c == '-').take(10).collect();
    let rates: HashMap<String, f64> = v["rates"]
        .as_object()?
        .iter()
        .filter(|(k, _)| CURRENCIES.contains(&k.as_str()))
        .filter_map(|(k, r)| r.as_f64().filter(|r| *r > 0.0 && r.is_finite()).map(|r| (k.clone(), r)))
        .collect();
    (rates.len() >= 5).then_some((date, rates))
}

/* ---------------- time in a city ---------------- */

const TIME_PREFIXES: [&str; 20] = [
    "która jest godzina w ", "która godzina w ", "ktora godzina w ", "godzina w ", "czas w ", "aktualna godzina w ",
    "what time is it in ", "current time in ", "time in ", "local time in ",
    "qué hora es en ", "que hora es en ", "hora en ",
    "который час в ", "сколько времени в ", "время в ",
    "wie spät ist es in ", "wie spat ist es in ", "uhrzeit in ", "zeit in ",
];

const CITIES: &[(&str, &[&str])] = &[
    ("Asia/Tokyo", &["tokio", "tokyo", "токио", "japonia", "japan", "japón", "япония", "osaka", "osace"]),
    ("America/New_York", &["nowy jork", "nowym jorku", "new york", "nueva york", "нью-йорк", "нью-йорке", "nyc", "miami", "boston", "waszyngton", "waszyngtonie", "washington", "toronto", "nowy york"]),
    ("America/Chicago", &["chicago", "чикаго", "dallas", "houston"]),
    ("America/Denver", &["denver", "денвер"]),
    ("America/Los_Angeles", &["los angeles", "lose angeles", "san francisco", "seattle", "vancouver", "лос-анджелес", "лос-анджелесе", "сан-франциско", "kalifornia", "california", "kaliforni"]),
    ("Pacific/Honolulu", &["honolulu", "hawaje", "hawaii", "гавайи"]),
    ("America/Anchorage", &["anchorage", "alaska", "alasce"]),
    ("America/Mexico_City", &["meksyk", "meksyku", "mexico city", "ciudad de méxico", "ciudad de mexico", "cdmx", "méxico", "mexico", "мехико"]),
    ("America/Bogota", &["bogota", "bogocie", "bogotá", "kolumbia", "colombia", "богота"]),
    ("America/Lima", &["lima", "limie", "peru", "perú", "лима"]),
    ("America/Santiago", &["santiago", "chile", "сантьяго"]),
    ("America/Sao_Paulo", &["são paulo", "sao paulo", "rio de janeiro", "brazylia", "brazylii", "brazil", "brasil", "сан-паулу", "бразилия"]),
    ("America/Argentina/Buenos_Aires", &["buenos aires", "argentyna", "argentynie", "argentina", "буэнос-айрес"]),
    ("Europe/London", &["londyn", "londynie", "london", "londres", "лондон", "лондоне", "anglia", "anglii", "wielka brytania", "wielkiej brytanii", "uk", "england", "edynburg", "edinburgh", "manchester"]),
    ("Europe/Dublin", &["dublin", "dublinie", "irlandia", "irlandii", "ireland", "дублин"]),
    ("Europe/Lisbon", &["lizbona", "lizbonie", "lisbon", "lisboa", "лиссабон", "lissabon", "portugalia", "portugalii", "portugal"]),
    ("Atlantic/Reykjavik", &["reykjavik", "reykjavíku", "reykjaviku", "islandia", "islandii", "iceland", "рейкьявик"]),
    ("Europe/Warsaw", &["warszawa", "warszawie", "warsaw", "varsovia", "варшава", "варшаве", "warschau", "kraków", "krakowie", "krakow", "gdańsk", "gdańsku", "wrocław", "wrocławiu", "poznań", "poznaniu", "łódź", "łodzi", "polska", "polsce", "poland", "polonia", "польша", "polen"]),
    ("Europe/Berlin", &["berlin", "berlinie", "берлин", "берлине", "niemcy", "niemczech", "germany", "alemania", "германия", "deutschland", "monachium", "munich", "münchen", "hamburg"]),
    ("Europe/Paris", &["paryż", "paryżu", "paryz", "paris", "parís", "париж", "париже", "francja", "francji", "france", "francia", "франция", "frankreich"]),
    ("Europe/Madrid", &["madryt", "madrycie", "madrid", "мадрид", "барселона", "barcelona", "barcelonie", "hiszpania", "hiszpanii", "spain", "españa", "испания", "spanien"]),
    ("Europe/Rome", &["rzym", "rzymie", "rome", "roma", "рим", "риме", "rom", "mediolan", "milan", "milano", "włochy", "włoszech", "italy", "italia", "италия", "italien"]),
    ("Europe/Amsterdam", &["amsterdam", "amsterdamie", "амстердам", "holandia", "holandii", "netherlands"]),
    ("Europe/Brussels", &["bruksela", "brukseli", "brussels", "bruselas", "брюссель", "brüssel", "belgia", "belgii"]),
    ("Europe/Zurich", &["zurych", "zurychu", "zurich", "zürich", "цюрих", "szwajcaria", "szwajcarii", "switzerland", "genewa", "geneva"]),
    ("Europe/Vienna", &["wiedeń", "wiedniu", "vienna", "viena", "вена", "wien", "austria", "austrii", "österreich"]),
    ("Europe/Prague", &["praga", "pradze", "prague", "praha", "прага", "prag", "czechy", "czechach"]),
    ("Europe/Budapest", &["budapeszt", "budapeszcie", "budapest", "будапешт", "węgry", "węgrzech"]),
    ("Europe/Stockholm", &["sztokholm", "sztokholmie", "stockholm", "estocolmo", "стокгольм", "szwecja", "szwecji", "sweden"]),
    ("Europe/Oslo", &["oslo", "осло", "norwegia", "norwegii", "norway"]),
    ("Europe/Copenhagen", &["kopenhaga", "kopenhadze", "copenhagen", "copenhague", "копенгаген", "kopenhagen", "dania", "danii", "denmark"]),
    ("Europe/Helsinki", &["helsinki", "хельсинки", "finlandia", "finlandii", "finland"]),
    ("Europe/Athens", &["ateny", "atenach", "athens", "atenas", "афины", "athen", "grecja", "grecji", "greece"]),
    ("Europe/Bucharest", &["bukareszt", "bukareszcie", "bucharest", "bucarest", "бухарест", "rumunia", "rumunii"]),
    ("Europe/Vilnius", &["wilno", "wilnie", "vilnius", "вильнюс", "litwa", "litwie"]),
    ("Europe/Riga", &["ryga", "rydze", "riga", "рига", "łotwa", "łotwie"]),
    ("Europe/Tallinn", &["tallinn", "tallinie", "таллин", "estonia", "estonii"]),
    ("Europe/Kyiv", &["kijów", "kijowie", "kijow", "kyiv", "kiev", "kiew", "киев", "киеве", "київ", "ukraina", "ukrainie", "ukraine", "lwów", "lwowie", "lviv"]),
    ("Europe/Minsk", &["mińsk", "mińsku", "minsk", "минск", "białoruś", "białorusi"]),
    ("Europe/Moscow", &["moskwa", "moskwie", "moscow", "moscú", "москва", "москве", "moskau", "petersburg", "sankt petersburg", "санкт-петербург", "rosja", "rosji", "russia", "россия"]),
    ("Europe/Istanbul", &["stambuł", "stambule", "istanbul", "estambul", "стамбул", "turcja", "turcji", "turkey", "türkei", "ankara"]),
    ("Africa/Cairo", &["kair", "kairze", "cairo", "el cairo", "каир", "kairo", "egipt", "egipcie", "egypt"]),
    ("Africa/Johannesburg", &["johannesburg", "kapsztad", "cape town", "йоханнесбург", "rpa"]),
    ("Africa/Lagos", &["lagos", "nigeria", "лагос"]),
    ("Africa/Nairobi", &["nairobi", "kenia", "kenya", "найроби"]),
    ("Asia/Jerusalem", &["jerozolima", "jerozolimie", "jerusalem", "tel awiw", "tel aviv", "иерусалим", "izrael", "izraelu", "israel"]),
    ("Asia/Dubai", &["dubaj", "dubaju", "dubai", "dubái", "дубай", "abu zabi", "abu dhabi", "zea", "uae"]),
    ("Asia/Kolkata", &["delhi", "nowe delhi", "new delhi", "mumbaj", "mumbai", "bombaj", "дели", "мумбаи", "indie", "indiach", "india", "индия", "bangalore"]),
    ("Asia/Bangkok", &["bangkok", "bangkoku", "бангкок", "tajlandia", "tajlandii", "thailand"]),
    ("Asia/Jakarta", &["dżakarta", "dżakarcie", "jakarta", "джакарта", "indonezja", "indonezji"]),
    ("Asia/Singapore", &["singapur", "singapurze", "singapore", "сингапур"]),
    ("Asia/Hong_Kong", &["hongkong", "hong kong", "hongkongu", "гонконг"]),
    ("Asia/Shanghai", &["pekin", "pekinie", "beijing", "pekín", "пекин", "peking", "szanghaj", "szanghaju", "shanghai", "шанхай", "chiny", "chinach", "china", "китай"]),
    ("Asia/Taipei", &["tajpej", "taipei", "тайбэй", "tajwan", "tajwanie", "taiwan"]),
    ("Asia/Manila", &["manila", "manili", "манила", "filipiny", "filipinach"]),
    ("Asia/Seoul", &["seul", "seulu", "seoul", "сеул", "korea", "korei", "south korea"]),
    ("Australia/Sydney", &["sydney", "sydnej", "sídney", "сидней", "melbourne", "australia", "australii", "австралия"]),
    ("Australia/Perth", &["perth", "перт"]),
    ("Pacific/Auckland", &["auckland", "nowa zelandia", "nowej zelandii", "new zealand", "окленд"]),
];

fn city_zone(name: &str) -> Option<&'static str> {
    let name = name.trim();
    CITIES.iter().find(|(_, names)| names.contains(&name)).map(|(zone, _)| *zone)
}

fn title_case(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/* ---------------- putting it together ---------------- */

fn percent_of(q: &str) -> Option<(f64, f64)> {
    let (pct, rest) = q.split_once('%')?;
    let pct: f64 = pct.trim().parse().ok()?;
    let rest = rest.trim();
    let whole = ["z ", "ze ", "of ", "de ", "от ", "von ", "из "].iter().find_map(|p| rest.strip_prefix(p))?;
    let whole: f64 = whole.trim().parse().ok()?;
    Some((pct, whole))
}

/// What the query asks, if Orbit can answer it.
pub fn ask(query: &str, lang: &str) -> Option<Ask> {
    if query.chars().count() > 120 {
        return None;
    }
    let q = normalize(query);
    if q.is_empty() || q.contains("://") {
        return None;
    }
    for p in TIME_PREFIXES {
        if let Some(city) = q.strip_prefix(p) {
            let zone = city_zone(city)?;
            return Some(Ask::Time { zone, city: title_case(city.trim()) });
        }
    }
    if let Some((pct, whole)) = percent_of(&q) {
        return Some(Ask::Number { value: whole * pct / 100.0, detail: query.trim().to_string(), kind: "percent" });
    }
    if let Some((amount, from, to)) = amount_and_rest(&q) {
        if let (Some(a), Some(b)) = (unit(&from), unit(&to)) {
            if a.0 == b.0 && a.2 != b.2 {
                let value = if a.0 == "temp" { temperature(amount, a.2, b.2) } else { amount * a.1 / b.1 };
                return Some(Ask::Unit { value, unit: b.2.to_string(), detail: format!("{} {} =", fmt_num(amount, 6, lang), a.2) });
            }
        }
        let money_from = currency(&from).is_some();
        let money_to = currency(&to).is_some();
        if let Some(from) = money(&from, money_to) {
            let to = if to.is_empty() { Some(home_currency(lang, from)) } else { money(&to, true) };
            if let Some(to) = to.filter(|t| *t != from) {
                return Some(Ask::Currency { amount, from: from.to_string(), to: to.to_string() });
            }
        }
        let _ = money_from;
    }
    let value = calculate(&q)?;
    Some(Ask::Number { value, detail: format!("{} =", query.trim()), kind: "calc" })
}

/// A number written the way the interface language writes it.
pub fn fmt_num(v: f64, decimals: usize, lang: &str) -> String {
    if v != 0.0 && (v.abs() >= 1e15 || v.abs() < 1e-6) {
        let s = format!("{v:.6e}");
        return if lang == "en" { s } else { s.replace('.', ",") };
    }
    let mut s = format!("{:.*}", decimals, v);
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if s == "-0" {
        s = "0".into();
    }
    let (sign, digits) = s.strip_prefix('-').map_or(("", s.as_str()), |d| ("-", d));
    let (int, frac) = digits.split_once('.').unwrap_or((digits, ""));
    let (group, point) = match lang {
        "en" => (",", "."),
        "de" | "es" => (".", ","),
        _ => ("\u{a0}", ","),
    };
    let mut grouped = String::new();
    let n = int.len();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (n - i) % 3 == 0 && n > 4 {
            grouped.push_str(group);
        }
        grouped.push(c);
    }
    if frac.is_empty() {
        format!("{sign}{grouped}")
    } else {
        format!("{sign}{grouped}{point}{frac}")
    }
}

/// The omnibox row for an answer. Currency rows need the rates (None while
/// they are being downloaded).
pub fn row(ask: &Ask, lang: &str, rates: Option<&(String, HashMap<String, f64>)>) -> Value {
    match ask {
        Ask::Number { value, detail, kind } => {
            let text = fmt_num(*value, 10, lang);
            json!({"kind":"answer","type":kind,"title":text,"detail":detail,"copy":text})
        }
        Ask::Unit { value, unit, detail } => {
            let text = format!("{} {unit}", fmt_num(*value, 4, lang));
            json!({"kind":"answer","type":"unit","title":text,"detail":detail,"copy":text})
        }
        Ask::Currency { amount, from, to } => match rates.and_then(|(date, r)| convert(*amount, from, to, r).map(|v| (date, v))) {
            Some((date, v)) => {
                let text = format!("{} {to}", fmt_num(v, 2, lang));
                json!({"kind":"answer","type":"currency","title":text,"detail":format!("{} {from} =", fmt_num(*amount, 2, lang)),"date":date,"copy":text})
            }
            None => json!({"kind":"answer","type":"currency","title":"…","detail":format!("{} {from} → {to}", fmt_num(*amount, 2, lang)),"pending":rates.is_none()}),
        },
        Ask::Time { zone, city } => json!({"kind":"answer","type":"time","zone":zone,"city":city,"title":city,"detail":zone}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn num(q: &str) -> f64 {
        match ask(q, "pl") {
            Some(Ask::Number { value, .. }) => value,
            other => panic!("{q}: {other:?}"),
        }
    }

    #[test]
    fn arithmetic() {
        assert_eq!(num("2+2*3"), 8.0);
        assert_eq!(num("(2+2)*3"), 12.0);
        assert_eq!(num("2^10"), 1024.0);
        assert_eq!(num("1,5 * 4"), 6.0);
        assert_eq!(num("200 + 10%"), 220.0);
        assert_eq!(num("200 - 25%"), 150.0);
        assert_eq!(num("50% * 8"), 4.0);
        assert_eq!(num("10 / 4"), 2.5);
        assert_eq!(num("3 x 4"), 12.0);
        assert_eq!(num("-3 + 1"), -2.0);
        assert!((num("sqrt(16) + pi") - 7.14159).abs() < 1e-4);
        assert_eq!(num("2+2="), 4.0);
        for q in ["2024", "-5", "1/0", "2+", "(1+2", "hello", "a+b", "1..2+3", "x+1", "10%"] {
            assert!(ask(q, "pl").is_none(), "{q}");
        }
    }

    #[test]
    fn percentages() {
        assert_eq!(num("15% z 240"), 36.0);
        assert_eq!(num("15% of 240"), 36.0);
        assert_eq!(num("20 % de 50"), 10.0);
        assert_eq!(num("10% von 30"), 3.0);
    }

    #[test]
    fn units() {
        let u = |q: &str| match ask(q, "pl") {
            Some(Ask::Unit { value, unit, .. }) => (value, unit),
            other => panic!("{q}: {other:?}"),
        };
        let (v, unit) = u("10 km na mile");
        assert!((v - 6.2137).abs() < 1e-3 && unit == "mi");
        assert!((u("100 f to c").0 - 37.7778).abs() < 1e-3);
        assert!((u("0 °c na k").0 - 273.15).abs() < 1e-9);
        assert!((u("5 lb na kg").0 - 2.26796).abs() < 1e-4);
        assert!((u("1 gb in mb").0 - 1000.0).abs() < 1e-9);
        assert!((u("90 min na h").0 - 1.5).abs() < 1e-9);
        assert!((u("100 km/h to mph").0 - 62.137).abs() < 1e-2);
        assert!((u("3 stopy na cm").0 - 91.44).abs() < 1e-9);
        assert!(ask("10 km na kg", "pl").is_none());
    }

    #[test]
    fn currencies() {
        assert_eq!(ask("100 usd na pln", "pl"), Some(Ask::Currency { amount: 100.0, from: "USD".into(), to: "PLN".into() }));
        assert_eq!(ask("$20 to eur", "en"), Some(Ask::Currency { amount: 20.0, from: "USD".into(), to: "EUR".into() }));
        assert_eq!(ask("50 euro", "pl"), Some(Ask::Currency { amount: 50.0, from: "EUR".into(), to: "PLN".into() }));
        assert_eq!(ask("10 funtów na złote", "pl"), Some(Ask::Currency { amount: 10.0, from: "GBP".into(), to: "PLN".into() }));
        assert!(matches!(ask("10 funtów na kg", "pl"), Some(Ask::Unit { .. })));
        let (date, rates) = parse_rates(&json!({"base":"EUR","date":"2026-11-27","rates":{"USD":1.1,"PLN":4.4,"GBP":0.85,"JPY":160.0,"CHF":0.95,"XXX":1.0}})).unwrap();
        assert_eq!(date, "2026-11-27");
        assert!(!rates.contains_key("XXX"));
        assert!((convert(100.0, "USD", "PLN", &rates).unwrap() - 400.0).abs() < 1e-9);
        let r = row(&Ask::Currency { amount: 100.0, from: "USD".into(), to: "PLN".into() }, "pl", Some(&(date, rates)));
        assert_eq!(r["title"], "400 PLN");
        assert!(parse_rates(&json!({"base":"USD","rates":{}})).is_none());
    }

    #[test]
    fn time_in_cities() {
        assert_eq!(ask("Godzina w Tokio", "pl"), Some(Ask::Time { zone: "Asia/Tokyo", city: "Tokio".into() }));
        assert_eq!(ask("time in new york?", "en"), Some(Ask::Time { zone: "America/New_York", city: "New York".into() }));
        assert!(matches!(ask("время в москве", "ru"), Some(Ask::Time { zone: "Europe/Moscow", .. })));
        assert!(ask("godzina w atlantydzie", "pl").is_none());
    }

    #[test]
    fn numbers_are_written_like_the_language() {
        assert_eq!(fmt_num(1234567.5, 2, "pl"), "1\u{a0}234\u{a0}567,5");
        assert_eq!(fmt_num(1234567.5, 2, "en"), "1,234,567.5");
        assert_eq!(fmt_num(1234.0, 2, "pl"), "1234");
        assert_eq!(fmt_num(0.1 + 0.2, 10, "en"), "0.3");
        assert_eq!(fmt_num(-0.0000001, 2, "en"), "-1.000000e-7");
    }
}
