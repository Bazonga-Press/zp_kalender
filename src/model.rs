//! Data model: events (Veranstaltungen), overview settings and the series (recurrence) rules.

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};

pub const WEEKDAYS_SHORT: [&str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
pub const WEEKDAYS_LONG: [&str; 7] = [
    "Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag",
];
pub const MONTHS: [&str; 12] = [
    "Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober",
    "November", "Dezember",
];

/// Most occurrences generated for one series.
pub const MAX_OCCURRENCES: usize = 1000;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Freq {
    #[default]
    None,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl Freq {
    pub fn label(self) -> &'static str {
        match self {
            Freq::None => "Keine (Einzeltermin)",
            Freq::Daily => "Täglich",
            Freq::Weekly => "Wöchentlich",
            Freq::Monthly => "Monatlich",
            Freq::Yearly => "Jährlich",
        }
    }
    pub fn unit(self, n: u32) -> &'static str {
        match (self, n == 1) {
            (Freq::Daily, true) => "Tag",
            (Freq::Daily, false) => "Tage",
            (Freq::Weekly, true) => "Woche",
            (Freq::Weekly, false) => "Wochen",
            (Freq::Monthly, true) => "Monat",
            (Freq::Monthly, false) => "Monate",
            (Freq::Yearly, true) => "Jahr",
            (Freq::Yearly, false) => "Jahre",
            _ => "",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MonthlyMode {
    /// Same day of the month (e.g. every 15th).
    #[default]
    DayOfMonth,
    /// Same n-th weekday (e.g. every 2nd Tuesday, or the last Friday).
    NthWeekday,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum EndMode {
    #[default]
    Never,
    Until,
    Count,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Recurrence {
    pub freq: Freq,
    pub interval: u32,
    /// Monday..Sunday; used for weekly series. None selected = weekday of the start date.
    pub weekdays: [bool; 7],
    pub monthly_mode: MonthlyMode,
    pub end_mode: EndMode,
    pub until: Option<NaiveDate>,
    pub count: u32,
    /// Single dates (occurrence start dates) that are cancelled.
    pub exceptions: Vec<NaiveDate>,
}

impl Default for Recurrence {
    fn default() -> Self {
        Self {
            freq: Freq::None,
            interval: 1,
            weekdays: [false; 7],
            monthly_mode: MonthlyMode::DayOfMonth,
            end_mode: EndMode::Never,
            until: None,
            count: 10,
            exceptions: Vec::new(),
        }
    }
}

impl Recurrence {
    pub fn is_series(&self) -> bool {
        self.freq != Freq::None
    }
    pub fn is_excluded(&self, d: NaiveDate) -> bool {
        self.exceptions.contains(&d)
    }
    pub fn toggle_exception(&mut self, d: NaiveDate) {
        if let Some(i) = self.exceptions.iter().position(|x| *x == d) {
            self.exceptions.remove(i);
        } else {
            self.exceptions.push(d);
            self.exceptions.sort();
        }
    }

    /// Plain-German description, e.g. "Alle 2 Wochen am Di, Do, bis 31.12.2027".
    pub fn describe(&self, start: NaiveDate) -> String {
        if !self.is_series() {
            return "Einzeltermin".into();
        }
        let n = self.interval.max(1);
        let mut s = if n == 1 {
            match self.freq {
                Freq::Daily => "Jeden Tag".to_string(),
                Freq::Weekly => "Jede Woche".to_string(),
                Freq::Monthly => "Jeden Monat".to_string(),
                Freq::Yearly => "Jedes Jahr".to_string(),
                Freq::None => String::new(),
            }
        } else if n == 2 && self.freq == Freq::Weekly {
            "Jede zweite Woche".to_string()
        } else {
            format!("Alle {} {}", n, self.freq.unit(n))
        };
        match self.freq {
            Freq::Weekly => {
                let days: Vec<&str> = self
                    .effective_weekdays(start)
                    .iter()
                    .enumerate()
                    .filter(|(_, on)| **on)
                    .map(|(i, _)| WEEKDAYS_SHORT[i])
                    .collect();
                s += &format!(" am {}", days.join(", "));
            }
            Freq::Monthly => match self.monthly_mode {
                MonthlyMode::DayOfMonth => s += &format!(" am {}.", start.day()),
                MonthlyMode::NthWeekday => s += &format!(" am {}", nth_weekday_label(start)),
            },
            Freq::Yearly => s += &format!(" am {}. {}", start.day(), MONTHS[start.month0() as usize]),
            _ => {}
        }
        match self.end_mode {
            EndMode::Never => {}
            EndMode::Until => {
                if let Some(u) = self.until {
                    s += &format!(", bis {}", fmt_date(u));
                }
            }
            EndMode::Count => s += &format!(", {} Termine", self.count.max(1)),
        }
        if !self.exceptions.is_empty() {
            s += &format!(" ({} fällt aus)", self.exceptions.len());
            if self.exceptions.len() > 1 {
                s = s.replace("fällt aus", "fallen aus");
            }
        }
        s
    }

    pub fn effective_weekdays(&self, start: NaiveDate) -> [bool; 7] {
        if self.weekdays.iter().any(|b| *b) {
            self.weekdays
        } else {
            let mut w = [false; 7];
            w[start.weekday().num_days_from_monday() as usize] = true;
            w
        }
    }

    /// All occurrence start dates from `start` up to and including `horizon`
    /// (and the series end), cancelled ones included. Count-limited series count cancelled ones too.
    pub fn dates(&self, start: NaiveDate, horizon: NaiveDate) -> Vec<NaiveDate> {
        let mut out = Vec::new();
        if !self.is_series() {
            out.push(start);
            return out;
        }
        let n = self.interval.max(1) as i64;
        let max_count = match self.end_mode {
            EndMode::Count => self.count.max(1) as usize,
            _ => MAX_OCCURRENCES,
        }
        .min(MAX_OCCURRENCES);
        let mut last = horizon;
        if self.end_mode == EndMode::Until {
            if let Some(u) = self.until {
                last = last.min(u);
            }
        }
        // For count-limited series, the horizon must not hide occurrences that exist; the
        // caller passes a horizon, but counting must start at the series start anyway.
        let push = |d: NaiveDate, out: &mut Vec<NaiveDate>| -> bool {
            if out.len() >= max_count || d > last {
                return false;
            }
            if d >= start {
                out.push(d);
            }
            true
        };
        let mut guard = 0;
        match self.freq {
            Freq::None => {}
            Freq::Daily => {
                let mut k = 0i64;
                while push(start + Duration::days(k * n), &mut out) {
                    k += 1;
                }
            }
            Freq::Weekly => {
                let days = self.effective_weekdays(start);
                let week0 = start - Duration::days(start.weekday().num_days_from_monday() as i64);
                let mut w = 0i64;
                'outer: loop {
                    let monday = week0 + Duration::weeks(w * n);
                    if monday > last {
                        break;
                    }
                    for (i, on) in days.iter().enumerate() {
                        if *on && !push(monday + Duration::days(i as i64), &mut out) {
                            break 'outer;
                        }
                    }
                    w += 1;
                    guard += 1;
                    if guard > 100_000 {
                        break;
                    }
                }
            }
            Freq::Monthly => {
                let mut k = 0i64;
                loop {
                    let (y, m) = add_months(start.year(), start.month(), k * n);
                    if NaiveDate::from_ymd_opt(y, m, 1).is_none_or(|d| d > last) {
                        break;
                    }
                    let d = match self.monthly_mode {
                        MonthlyMode::DayOfMonth => NaiveDate::from_ymd_opt(y, m, start.day()),
                        MonthlyMode::NthWeekday => nth_weekday_in_month(start, y, m),
                    };
                    if let Some(d) = d {
                        if !push(d, &mut out) {
                            break;
                        }
                    }
                    k += 1;
                    guard += 1;
                    if guard > 100_000 {
                        break;
                    }
                }
            }
            Freq::Yearly => {
                let mut k = 0i64;
                loop {
                    let y = start.year() + (k * n) as i32;
                    if NaiveDate::from_ymd_opt(y, 1, 1).is_none_or(|d| d > last) {
                        break;
                    }
                    if let Some(d) = NaiveDate::from_ymd_opt(y, start.month(), start.day()) {
                        if !push(d, &mut out) {
                            break;
                        }
                    }
                    k += 1;
                    guard += 1;
                    if guard > 10_000 {
                        break;
                    }
                }
            }
        }
        out
    }

}

fn add_months(y: i32, m: u32, k: i64) -> (i32, u32) {
    let total = y as i64 * 12 + (m as i64 - 1) + k;
    ((total.div_euclid(12)) as i32, (total.rem_euclid(12) + 1) as u32)
}

/// Which week of the month the start date is in: 1..4, or 5 = "last".
pub fn nth_of(start: NaiveDate) -> u32 {
    let nth = (start.day() - 1) / 7 + 1;
    let days_in_month = days_in_month(start.year(), start.month());
    if start.day() + 7 > days_in_month { 5 } else { nth }
}

pub fn nth_weekday_label(start: NaiveDate) -> String {
    let wd = WEEKDAYS_LONG[start.weekday().num_days_from_monday() as usize];
    match nth_of(start) {
        5 => format!("letzten {}", wd),
        n => format!("{}. {}", n, wd),
    }
}

fn nth_weekday_in_month(start: NaiveDate, y: i32, m: u32) -> Option<NaiveDate> {
    let wd: Weekday = start.weekday();
    let nth = nth_of(start);
    if nth == 5 {
        let last = NaiveDate::from_ymd_opt(y, m, days_in_month(y, m))?;
        let back = (last.weekday().num_days_from_monday() + 7 - wd.num_days_from_monday()) % 7;
        Some(last - Duration::days(back as i64))
    } else {
        NaiveDate::from_weekday_of_month_opt(y, m, wd, nth as u8)
    }
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    (NaiveDate::from_ymd_opt(ny, nm, 1).unwrap() - Duration::days(1)).day()
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Event {
    pub id: u64,
    pub name: String,
    pub date_start: NaiveDate,
    /// "HH:MM" or empty.
    pub start: String,
    pub date_end: Option<NaiveDate>,
    pub endt: String,
    pub venue: String,
    pub venuelink: String,
    pub genre: String,
    /// Picture file path (optional).
    pub image: String,
    pub caption: String,
    pub shortdescription: String,
    pub description: String,
    pub recurrence: Recurrence,
    /// "Aktiv": inactive events never appear in the overview
    /// (WebArticleManager.IsItemActive, token 0x06000daa → WebHelper.IsActive 0x06000df1).
    pub active: bool,
    /// "Anzeigen ab" (ActiveBegin), inclusive, compared by date only.
    pub show_from: Option<NaiveDate>,
    /// "Anzeigen bis" (ActiveEnd), inclusive, compared by date only.
    pub show_until: Option<NaiveDate>,
}

/// Dates count as "set" only strictly between 01.01.1900 and 01.01.8888
/// (DateTimeHelper.IsDateValid, ZetaProducer.RuntimeBase token 0x060000e3, bounds from .cctor 0x060000e4).
pub fn is_date_valid(d: NaiveDate) -> bool {
    d > NaiveDate::from_ymd_opt(1900, 1, 1).unwrap() && d < NaiveDate::from_ymd_opt(8888, 1, 1).unwrap()
}

/// WebHelper.IsActive / doIsActive (tokens 0x06000df1 / 0x06000df2): inactive ⇒ hidden;
/// begin and end ⇒ begin ≤ today ≤ end; only begin ⇒ begin ≤ today; only end ⇒ today ≤ end; none ⇒ shown.
pub fn is_shown(active: bool, from: Option<NaiveDate>, until: Option<NaiveDate>, today: NaiveDate) -> bool {
    if !active {
        return false;
    }
    let from = from.filter(|d| is_date_valid(*d));
    let until = until.filter(|d| is_date_valid(*d));
    match (from, until) {
        (Some(b), Some(e)) => b <= today && e >= today,
        (Some(b), None) => b <= today,
        (None, Some(e)) => e >= today,
        (None, None) => true,
    }
}

impl Default for Event {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            date_start: today(),
            start: String::new(),
            date_end: None,
            endt: String::new(),
            venue: String::new(),
            venuelink: String::new(),
            genre: String::new(),
            image: String::new(),
            caption: String::new(),
            shortdescription: String::new(),
            description: String::new(),
            recurrence: Recurrence::default(),
            active: true,
            show_from: None,
            show_until: None,
        }
    }
}

impl Event {
    pub fn is_shown(&self, today: NaiveDate) -> bool {
        is_shown(self.active, self.show_from, self.show_until, today)
    }

    /// Length in days beyond the start day (0 = one day).
    pub fn extra_days(&self) -> i64 {
        match self.date_end {
            Some(e) if e > self.date_start => (e - self.date_start).num_days(),
            _ => 0,
        }
    }
}

/// One concrete date of an event (a single event has one, a series many).
#[derive(Clone, Debug)]
pub struct Occurrence {
    pub event: usize,
    pub start: NaiveDate,
    pub end: Option<NaiveDate>,
    pub cancelled: bool,
    pub is_series: bool,
}

impl Occurrence {
    pub fn last_day(&self) -> NaiveDate {
        self.end.unwrap_or(self.start)
    }
    pub fn covers(&self, d: NaiveDate) -> bool {
        self.start <= d && d <= self.last_day()
    }
}

/// Every occurrence of every event up to `horizon`.
/// Only events that are shown today (active and within "Anzeigen ab/bis") take part, as
/// getMultiplePageSelectionArticles (token 0x06001e0d) keeps only IsItemActive articles.
pub fn occurrences(events: &[Event], horizon: NaiveDate, today: NaiveDate) -> Vec<Occurrence> {
    let mut out = Vec::new();
    for (i, ev) in events.iter().enumerate() {
        if !ev.is_shown(today) {
            continue;
        }
        let extra = ev.extra_days();
        for d in ev.recurrence.dates(ev.date_start, horizon) {
            let end = if ev.date_end.is_some() && ev.date_end != Some(ev.date_start) {
                Some(d + Duration::days(extra))
            } else {
                None
            };
            out.push(Occurrence {
                event: i,
                start: d,
                end,
                cancelled: ev.recurrence.is_excluded(d),
                is_series: ev.recurrence.is_series(),
            });
        }
    }
    out
}

/// Settings of the overview (Veranstaltungsübersicht) – defaults from the original widget.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub headline: String,
    pub intro: String,
    pub show_filter: bool,
    pub filterbackgroundcolor: String,
    pub tablerowcolor: String,
    pub tablespacing: u32,
    pub sort_desc: bool,
    pub maxevents: u32,
    pub num_months: u32,
    pub textcolorbooked: String,
    pub linkcolorbooked: String,
    pub bgcolorbooked: String,
    pub textcolorfree: String,
    pub bgcolorfree: String,
    pub labelfree: String,
    pub labelbooked: String,
    pub show_as_popup: bool,
    pub hide_legend: bool,
    pub venuelabel: String,
    pub genrelabel: String,
    pub selecttext: String,
    pub hide_passed: bool,
    pub icaldl: bool,
    /// New: how far ahead open-ended series are listed.
    pub horizon_months: u32,
    /// New: show cancelled dates (struck through) instead of hiding them.
    pub show_cancelled: bool,
    /// New: colour of links (Ort, links in the short description) on the web page and in the
    /// Zeta Producer block; empty = the site's own link colour.
    pub linkcolor: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            headline: "Veranstaltungen".into(),
            intro: String::new(),
            show_filter: true,
            filterbackgroundcolor: "#E7E7E7".into(),
            tablerowcolor: "#DBE2E8".into(),
            tablespacing: 5,
            sort_desc: false,
            maxevents: 0,
            num_months: 3,
            textcolorbooked: String::new(),
            linkcolorbooked: String::new(),
            bgcolorbooked: "#E6E6E6".into(),
            textcolorfree: "#333333".into(),
            bgcolorfree: "transparent".into(),
            labelfree: "Spielfrei".into(),
            labelbooked: "Veranstaltung".into(),
            show_as_popup: true,
            hide_legend: false,
            venuelabel: "Ort".into(),
            genrelabel: "Art".into(),
            selecttext: "Alle".into(),
            hide_passed: false,
            icaldl: true,
            horizon_months: 12,
            show_cancelled: true,
            linkcolor: "#FFFFFF".into(),
        }
    }
}

/// One calendar: its events and its overview settings.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Data {
    pub events: Vec<Event>,
    pub settings: Settings,
    pub next_id: u64,
}

/// A named calendar.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Calendar {
    pub name: String,
    pub data: Data,
}

/// Everything the program saves: any number of calendars and which one was open.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Store {
    pub version: u32,
    pub calendars: Vec<Calendar>,
    pub current: usize,
}

impl Store {
    /// Reads the saved file. Files from before calendars existed (one list of events) become
    /// one calendar named after their headline, so nothing is lost.
    pub fn from_json(text: &str) -> Option<Store> {
        let v: serde_json::Value = serde_json::from_str(text).ok()?;
        if v.get("calendars").is_some() {
            let mut s: Store = serde_json::from_value(v).ok()?;
            s.current = s.current.min(s.calendars.len().saturating_sub(1));
            return Some(s);
        }
        if v.get("events").is_some() {
            let mut data: Data = serde_json::from_value(v).ok()?;
            // Earlier versions put four sample events into a new file. Unchanged ones are test
            // data, not the person's: leave them out. Anything edited stays.
            data.events.retain(|e| !is_untouched_sample(e));
            if data.events.is_empty() && data.settings == Settings::default() {
                return Some(Store { version: 2, calendars: Vec::new(), current: 0 });
            }
            let name = if data.settings.headline.trim().is_empty() {
                "Veranstaltungen".to_string()
            } else {
                data.settings.headline.trim().to_string()
            };
            return Some(Store { version: 2, calendars: vec![Calendar { name, data }], current: 0 });
        }
        None
    }

    /// A store with the sample calendar (only for pictures taken by --screenshot and for tests).
    pub fn sample() -> Store {
        Store {
            version: 2,
            calendars: vec![Calendar { name: "Beispielkalender".into(), data: sample_data() }],
            current: 0,
        }
    }
}

pub fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

pub fn fmt_date(d: NaiveDate) -> String {
    d.format("%d.%m.%Y").to_string()
}

/// Accepts TT.MM.JJJJ or TT/MM/JJJJ (as the original's validation), also D.M.JJJJ.
pub fn parse_date(s: &str) -> Option<NaiveDate> {
    let s = s.trim().replace('/', ".");
    let p: Vec<&str> = s.split('.').collect();
    if p.len() != 3 {
        return None;
    }
    let d: u32 = p[0].trim().parse().ok()?;
    let m: u32 = p[1].trim().parse().ok()?;
    let y: i32 = p[2].trim().parse().ok()?;
    // Four-digit year (widget regex [1-9]\d\d\d) and a date the program treats as set (IsDateValid).
    if !(1000..=9999).contains(&y) {
        return None;
    }
    NaiveDate::from_ymd_opt(y, m, d).filter(|x| is_date_valid(*x))
}

/// Empty or HH:MM (0–24 h, optional :SS), as the original's validation.
pub fn valid_time(s: &str) -> bool {
    let s = s.trim();
    if s.is_empty() {
        return true;
    }
    let p: Vec<&str> = s.split(':').collect();
    if p.len() < 2 || p.len() > 3 {
        return false;
    }
    let ok = |x: &str, max: u32| x.len() <= 2 && !x.is_empty() && x.parse::<u32>().is_ok_and(|v| v <= max);
    ok(p[0], 24) && p[1].len() == 2 && ok(p[1], 59) && (p.len() == 2 || (p[2].len() == 2 && ok(p[2], 59)))
}

/// Minutes since midnight for sorting; only HH:MM counts (as the original).
pub fn time_key(s: &str) -> u32 {
    let p: Vec<&str> = s.trim().split(':').collect();
    if p.len() == 2 && p[0].len() == 2 && p[1].len() == 2 {
        if let (Ok(h), Ok(m)) = (p[0].parse::<u32>(), p[1].parse::<u32>()) {
            return h * 60 + m;
        }
    }
    0
}

/// The date text of the list ("TT.MM.JJJJ\nHH:MM Uhr – HH:MM Uhr" or "… bis\n…").
pub fn date_text(ev: &Event, occ: &Occurrence, line_break: &str) -> String {
    let mut s = fmt_date(occ.start);
    match occ.end {
        None => {
            if !ev.start.trim().is_empty() {
                s += &format!("{}{} Uhr", line_break, ev.start.trim());
            }
            if !ev.endt.trim().is_empty() {
                s += &format!(" – {} Uhr", ev.endt.trim());
            }
        }
        Some(e) => {
            if !ev.start.trim().is_empty() {
                s += &format!(", {} Uhr", ev.start.trim());
            }
            s += &format!(" bis{}{}", line_break, fmt_date(e));
            if !ev.endt.trim().is_empty() {
                s += &format!(", {} Uhr", ev.endt.trim());
            }
        }
    }
    s
}

/// A sample event exactly as earlier versions created it (same id, name, place and text).
fn is_untouched_sample(e: &Event) -> bool {
    const SAMPLES: [(u64, &str, &str, &[&str]); 4] = [
        (
            1,
            "Spieleabend",
            "Gemeindehaus",
            &[
                "Offener Spieleabend für alle – neue Gesichter sind willkommen.",
                "Offener Spieleabend für alle.\nNeue Gesichter sind <b>herzlich willkommen</b>!",
            ],
        ),
        (2, "Flohmarkt", "Marktplatz", &["Stöbern, tauschen, verkaufen."]),
        (3, "Sommerfest", "Stadtpark", &["Drei Tage Musik, Essen und Spiele."]),
        (4, "Jahreshauptversammlung", "Gemeindehaus", &["Berichte, Wahlen und Ausblick."]),
    ];
    SAMPLES.iter().any(|(id, name, venue, texts)| {
        e.id == *id
            && e.name == *name
            && e.venue == *venue
            && texts.contains(&e.shortdescription.as_str())
            && e.description.is_empty()
            && e.venuelink.is_empty()
            && e.image.is_empty()
    })
}

pub fn sample_data() -> Data {
    let t = today();
    let first_of_month = NaiveDate::from_ymd_opt(t.year(), t.month(), 1).unwrap();
    // Next Tuesday on or after the 1st of this month.
    let tue = first_of_month
        + Duration::days(((7 + 1 - first_of_month.weekday().num_days_from_monday() as i64) % 7) as i64);
    let mut weekly = Recurrence { freq: Freq::Weekly, interval: 1, ..Default::default() };
    weekly.weekdays[1] = true;
    weekly.exceptions.push(tue + Duration::weeks(2));
    let monthly = Recurrence {
        freq: Freq::Monthly,
        monthly_mode: MonthlyMode::NthWeekday,
        end_mode: EndMode::Count,
        count: 8,
        ..Default::default()
    };
    let sat = first_of_month
        + Duration::days(((7 + 5 - first_of_month.weekday().num_days_from_monday() as i64) % 7) as i64);
    let events = vec![
        Event {
            id: 1,
            name: "Spieleabend".into(),
            date_start: tue,
            start: "19:00".into(),
            endt: "22:30".into(),
            venue: "Gemeindehaus".into(),
            genre: "Treffen".into(),
            shortdescription: "Offener Spieleabend für alle.\nNeue Gesichter sind <b>herzlich willkommen</b>!".into(),
            recurrence: weekly,
            ..Default::default()
        },
        Event {
            id: 2,
            name: "Flohmarkt".into(),
            date_start: sat + Duration::weeks(1),
            start: "10:00".into(),
            endt: "16:00".into(),
            venue: "Marktplatz".into(),
            genre: "Markt".into(),
            shortdescription: "Stöbern, tauschen, verkaufen.".into(),
            recurrence: monthly,
            ..Default::default()
        },
        Event {
            id: 3,
            name: "Sommerfest".into(),
            date_start: t + Duration::days(40),
            date_end: Some(t + Duration::days(42)),
            start: "14:00".into(),
            endt: "23:00".into(),
            venue: "Stadtpark".into(),
            genre: "Fest".into(),
            shortdescription: "Drei Tage Musik, Essen und Spiele.".into(),
            ..Default::default()
        },
        Event {
            id: 4,
            name: "Jahreshauptversammlung".into(),
            date_start: t + Duration::days(12),
            start: "18:30".into(),
            venue: "Gemeindehaus".into(),
            genre: "Versammlung".into(),
            shortdescription: "Berichte, Wahlen und Ausblick.".into(),
            ..Default::default()
        },
    ];
    Data { events, settings: Settings::default(), next_id: 5 }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn weekly_with_exception_and_count() {
        let mut r = Recurrence { freq: Freq::Weekly, end_mode: EndMode::Count, count: 4, ..Default::default() };
        r.weekdays[1] = true; // Tue
        r.weekdays[3] = true; // Thu
        r.exceptions.push(d(2027, 1, 7));
        let ds = r.dates(d(2027, 1, 5), d(2030, 1, 1));
        assert_eq!(ds, vec![d(2027, 1, 5), d(2027, 1, 7), d(2027, 1, 12), d(2027, 1, 14)]);
        assert!(r.is_excluded(d(2027, 1, 7)));
    }

    #[test]
    fn every_second_wednesday() {
        let mut r = Recurrence { freq: Freq::Weekly, interval: 2, end_mode: EndMode::Count, count: 3, ..Default::default() };
        r.weekdays[2] = true; // Wed
        // 06.01.2027 is a Wednesday.
        assert_eq!(r.dates(d(2027, 1, 6), d(2030, 1, 1)), vec![d(2027, 1, 6), d(2027, 1, 20), d(2027, 2, 3)]);
        assert!(r.describe(d(2027, 1, 6)).starts_with("Jede zweite Woche am Mi"));
    }

    #[test]
    fn monthly_31st_skips_short_months() {
        let r = Recurrence { freq: Freq::Monthly, end_mode: EndMode::Count, count: 3, ..Default::default() };
        let ds = r.dates(d(2027, 1, 31), d(2030, 1, 1));
        assert_eq!(ds, vec![d(2027, 1, 31), d(2027, 3, 31), d(2027, 5, 31)]);
    }

    #[test]
    fn monthly_last_friday() {
        let r = Recurrence {
            freq: Freq::Monthly,
            monthly_mode: MonthlyMode::NthWeekday,
            end_mode: EndMode::Count,
            count: 2,
            ..Default::default()
        };
        // 29.01.2027 is the last Friday of January 2027.
        let ds = r.dates(d(2027, 1, 29), d(2030, 1, 1));
        assert_eq!(ds, vec![d(2027, 1, 29), d(2027, 2, 26)]);
    }

    #[test]
    fn daily_until() {
        let r = Recurrence {
            freq: Freq::Daily,
            interval: 2,
            end_mode: EndMode::Until,
            until: Some(d(2027, 1, 7)),
            ..Default::default()
        };
        assert_eq!(r.dates(d(2027, 1, 1), d(2030, 1, 1)), vec![d(2027, 1, 1), d(2027, 1, 3), d(2027, 1, 5), d(2027, 1, 7)]);
    }

    #[test]
    fn old_file_becomes_one_calendar() {
        // only untouched sample events and default settings: no calendar at all
        let old = serde_json::to_string(&sample_data()).unwrap();
        assert!(Store::from_json(&old).unwrap().calendars.is_empty());
        // an own event and an edited sample stay, untouched samples go
        let mut d = sample_data();
        d.events[2].shortdescription = "Geändert".into();
        d.events.push(Event { id: 5, name: "Eigener Termin".into(), ..Default::default() });
        let s = Store::from_json(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(s.calendars.len(), 1);
        assert_eq!(s.calendars[0].name, "Veranstaltungen");
        let names: Vec<&str> = s.calendars[0].data.events.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["Sommerfest", "Eigener Termin"]);
        let new = serde_json::to_string(&s).unwrap();
        assert_eq!(Store::from_json(&new).unwrap().calendars[0].data.events.len(), 2);
        let empty = Store::from_json("{\"version\":2,\"calendars\":[],\"current\":0}").unwrap();
        assert!(empty.calendars.is_empty());
    }

    #[test]
    fn shown_like_is_active() {
        let t = d(2027, 3, 10);
        assert!(is_shown(true, None, None, t));
        assert!(!is_shown(false, None, None, t));
        assert!(is_shown(true, Some(t), Some(t), t)); // inclusive on both ends
        assert!(!is_shown(true, Some(d(2027, 3, 11)), None, t));
        assert!(!is_shown(true, None, Some(d(2027, 3, 9)), t));
        assert!(is_shown(true, Some(d(1900, 1, 1)), None, t)); // 01.01.1900 counts as "not set"
        assert_eq!(parse_date("01.01.1900"), None);
        assert_eq!(parse_date("01.01.8888"), None);
    }

    #[test]
    fn parse_and_time() {
        assert_eq!(parse_date("05/03/2027"), Some(d(2027, 3, 5)));
        assert!(valid_time("19:30"));
        assert!(!valid_time("19.30"));
        assert_eq!(time_key("09:05"), 545);
    }
}
