//! iCalendar (.ics) export. Series are written as RRULE with EXDATE for cancelled dates.

use crate::model::{EndMode, Event, Freq, MonthlyMode, Occurrence, nth_of};
use chrono::{Datelike, Duration, NaiveDate};

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace('\n', "\\n")
}

fn strip_html(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

fn hm(s: &str) -> Option<(u32, u32)> {
    let p: Vec<&str> = s.trim().split(':').collect();
    if p.len() >= 2 {
        Some((p[0].parse().ok()?, p[1].parse().ok()?))
    } else {
        None
    }
}

fn dt(d: NaiveDate, t: (u32, u32)) -> String {
    format!("{}T{:02}{:02}00", d.format("%Y%m%d"), t.0.min(23), t.1)
}

fn fold(line: &str) -> String {
    // Lines longer than 75 octets are folded (RFC 5545 3.1).
    let mut out = String::new();
    let mut count = 0;
    for c in line.chars() {
        let len = c.len_utf8();
        if count + len > 74 {
            out.push_str("\r\n ");
            count = 1;
        }
        out.push(c);
        count += len;
    }
    out.push_str("\r\n");
    out
}

/// One VEVENT. With `only` set, just that single date is written (no series rule).
fn vevent(ev: &Event, only: Option<&Occurrence>) -> String {
    let mut lines: Vec<String> = Vec::new();
    let start_date = only.map(|o| o.start).unwrap_or(ev.date_start);
    let end_date = start_date + Duration::days(ev.extra_days());
    lines.push("BEGIN:VEVENT".into());
    lines.push(format!(
        "UID:{}-{}@veranstaltungen.local",
        ev.id,
        if only.is_some() { start_date.format("%Y%m%d").to_string() } else { "serie".into() }
    ));
    lines.push(format!("DTSTAMP:{}", chrono::Utc::now().format("%Y%m%dT%H%M%SZ")));
    let start_t = hm(&ev.start);
    match start_t {
        Some(t) => {
            lines.push(format!("DTSTART:{}", dt(start_date, t)));
            // As the original: without an end time the event lasts until 23:59 of its last day.
            let end_t = hm(&ev.endt).unwrap_or((23, 59));
            lines.push(format!("DTEND:{}", dt(end_date, end_t)));
        }
        None => {
            lines.push(format!("DTSTART;VALUE=DATE:{}", start_date.format("%Y%m%d")));
            lines.push(format!("DTEND;VALUE=DATE:{}", (end_date + Duration::days(1)).format("%Y%m%d")));
        }
    }
    lines.push(format!("SUMMARY:{}", esc(&strip_html(&ev.name))));
    let desc = crate::rich::to_plain(if ev.shortdescription.is_empty() { &ev.description } else { &ev.shortdescription });
    if !desc.trim().is_empty() {
        lines.push(format!("DESCRIPTION:{}", esc(desc.trim())));
    }
    if !ev.venue.trim().is_empty() {
        lines.push(format!("LOCATION:{}", esc(ev.venue.trim())));
    }
    if !ev.genre.trim().is_empty() {
        lines.push(format!("CATEGORIES:{}", esc(ev.genre.trim())));
    }
    if let Some(o) = only {
        if o.cancelled {
            lines.push("STATUS:CANCELLED".into());
        }
    }
    let r = &ev.recurrence;
    if only.is_none() && r.is_series() {
        let mut rule = match r.freq {
            Freq::Daily => "FREQ=DAILY".to_string(),
            Freq::Weekly => "FREQ=WEEKLY".to_string(),
            Freq::Monthly => "FREQ=MONTHLY".to_string(),
            Freq::Yearly => "FREQ=YEARLY".to_string(),
            Freq::None => String::new(),
        };
        if r.interval > 1 {
            rule += &format!(";INTERVAL={}", r.interval);
        }
        const BYDAY: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
        match r.freq {
            Freq::Weekly => {
                let days: Vec<&str> = r
                    .effective_weekdays(ev.date_start)
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| **b)
                    .map(|(i, _)| BYDAY[i])
                    .collect();
                rule += &format!(";BYDAY={};WKST=MO", days.join(","));
            }
            Freq::Monthly if r.monthly_mode == MonthlyMode::NthWeekday => {
                let n = nth_of(ev.date_start);
                let wd = BYDAY[ev.date_start.weekday().num_days_from_monday() as usize];
                rule += &format!(";BYDAY={}{}", if n == 5 { "-1".to_string() } else { n.to_string() }, wd);
            }
            _ => {}
        }
        match r.end_mode {
            EndMode::Never => {}
            EndMode::Count => rule += &format!(";COUNT={}", r.count.max(1)),
            EndMode::Until => {
                if let Some(u) = r.until {
                    match start_t {
                        Some(_) => rule += &format!(";UNTIL={}T235959", u.format("%Y%m%d")),
                        None => rule += &format!(";UNTIL={}", u.format("%Y%m%d")),
                    }
                }
            }
        }
        lines.push(format!("RRULE:{}", rule));
        for x in &r.exceptions {
            match start_t {
                Some(t) => lines.push(format!("EXDATE:{}", dt(*x, t))),
                None => lines.push(format!("EXDATE;VALUE=DATE:{}", x.format("%Y%m%d"))),
            }
        }
    }
    lines.push("END:VEVENT".into());
    lines.iter().map(|l| fold(l)).collect()
}

fn wrap(body: String) -> String {
    let mut s = String::new();
    s += "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//ZP Kalender//DE\r\nCALSCALE:GREGORIAN\r\n";
    s += &body;
    s += "END:VCALENDAR\r\n";
    s
}

pub fn calendar_for_events<'a>(events: impl Iterator<Item = &'a Event>) -> String {
    wrap(events.map(|e| vevent(e, None)).collect())
}

pub fn calendar_for_occurrence(ev: &Event, occ: &Occurrence) -> String {
    wrap(vevent(ev, Some(occ)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Recurrence;

    #[test]
    fn rrule_with_exdate() {
        let mut ev = Event {
            id: 7,
            name: "Probe, Chor".into(),
            date_start: NaiveDate::from_ymd_opt(2027, 1, 5).unwrap(),
            start: "19:00".into(),
            endt: "21:00".into(),
            recurrence: Recurrence { freq: Freq::Weekly, interval: 2, ..Default::default() },
            ..Default::default()
        };
        ev.recurrence.exceptions.push(NaiveDate::from_ymd_opt(2027, 2, 2).unwrap());
        let s = calendar_for_events(std::iter::once(&ev));
        assert!(s.contains("RRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=TU;WKST=MO\r\n"));
        assert!(s.contains("EXDATE:20270202T190000\r\n"));
        assert!(s.contains("SUMMARY:Probe\\, Chor\r\n"));
    }
}
