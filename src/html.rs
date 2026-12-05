//! Export of the overview as a standalone web page (list + calendar), in the spirit of the
//! original "Veranstaltungsübersicht" output.

use crate::model::{Data, MONTHS, WEEKDAYS_SHORT, date_text, days_in_month, fmt_date};
use crate::view::visible_occurrences;
use chrono::{Datelike, NaiveDate};

fn enc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn color(s: &str, fallback: &str) -> String {
    if s.trim().is_empty() { fallback.to_string() } else { s.trim().to_string() }
}

pub fn page(data: &Data, today: NaiveDate) -> String {
    let st = &data.settings;
    let occ = visible_occurrences(data, today);
    // One embedded picture per event (see pic.rs), shown left of the short description.
    let mut pics: std::collections::HashMap<usize, f32> = std::collections::HashMap::new();
    let mut pic_css = String::new();
    for o in &occ {
        if pics.contains_key(&o.event) {
            continue;
        }
        if let Some(img) = crate::pic::load(&data.events[o.event].image) {
            if let Some(url) = crate::pic::data_url(&img) {
                pics.insert(o.event, crate::pic::aspect(&img));
                pic_css += &format!(".pic-{}{{background-image:url(\"{}\")}}\n", o.event, url);
            }
        }
    }
    let mut h = String::new();
    h += "<!DOCTYPE html>\n<html lang=\"de\">\n<head>\n<meta charset=\"utf-8\">\n";
    h += "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n";
    h += &format!("<title>{}</title>\n<style>\n", enc(&st.headline));
    h += "body{font-family:Segoe UI,Roboto,Arial,sans-serif;color:#333;max-width:980px;margin:2em auto;padding:0 15px;line-height:1.45}\n";
    h += &format!(".filter{{background:{};padding:10px;border-radius:8px 8px 0 0}}\n", color(&st.filterbackgroundcolor, "#E7E7E7"));
    h += &format!(".event{{background:{};margin-bottom:{}px;padding:10px;overflow:hidden}}\n", color(&st.tablerowcolor, "#DBE2E8"), st.tablespacing);
    h += ".eventdate{width:28%;float:left;font-weight:bolder}.eventinfo{width:67%;float:right}.eventinfo .title{font-weight:bolder}\n";
    if !st.linkcolor.trim().is_empty() {
        h += &format!(".event a{{color:{}}}\n", st.linkcolor.trim());
    }
    h += ".cancelled{opacity:.55}.cancelled .eventdate,.cancelled .title{text-decoration:line-through}.badge{font-size:smaller;background:#b02a37;color:#fff;padding:1px 6px;border-radius:3px;margin-left:6px}\n";
    h += ".series{font-size:smaller;font-style:italic}\n";
    h += ".pic{display:block;height:4em;width:5em;max-width:100%;margin-top:.5em;background-size:cover;background-position:center;border-radius:2px}\n";
    h += &pic_css;
    h += ".cal{display:flex;flex-wrap:wrap;gap:20px;margin-top:2em}table.month{border-collapse:collapse;text-align:center}table.month td,table.month th{width:2.2em;height:2em}\n";
    h += &format!("td.withevent{{background:{};color:{}}}td.available{{background:{};color:{}}}\n",
        color(&st.bgcolorbooked, "#E6E6E6"), color(&st.textcolorbooked, "inherit"),
        color(&st.bgcolorfree, "transparent"), color(&st.textcolorfree, "inherit"));
    h += ".legend span{display:inline-block;width:1em;height:1em;border:1px solid #ccc;vertical-align:middle}\n";
    h += "@media (max-width:580px){.eventdate,.eventinfo{float:none;width:100%}}\n</style>\n</head>\n<body>\n";
    h += &format!("<h2>{}</h2>\n", enc(&st.headline));
    if !st.intro.trim().is_empty() {
        h += &format!("<p>{}</p>\n", enc(&st.intro));
    }
    h += "<div class=\"eventOverview\">\n";
    if occ.is_empty() {
        h += "<div class=\"error\">Es wurden keine Veranstaltungen gefunden.</div>\n";
    }
    for o in &occ {
        let ev = &data.events[o.event];
        h += &format!("<div class=\"event{}\">\n", if o.cancelled { " cancelled" } else { "" });
        // Picture under the date and time (left column).
        let pic = match pics.get(&o.event) {
            Some(ar) => format!(
                "<div class=\"pic pic-{}\" data-ar=\"{ar:.4}\" role=\"img\" aria-label=\"{}\"></div>",
                o.event,
                enc(if ev.caption.trim().is_empty() { &ev.name } else { &ev.caption })
            ),
            None => String::new(),
        };
        h += &format!("<div class=\"eventdate\">{}{pic}</div>\n", enc(&date_text(ev, o, "\n")).replace('\n', "<br>"));
        h += "<div class=\"eventinfo\">\n";
        h += &format!("<p><span class=\"title\">{}</span>{}</p>\n", enc(&ev.name),
            if o.cancelled { "<span class=\"badge\">fällt aus</span>" } else { "" });
        if o.is_series {
            h += &format!("<p class=\"series\">{}</p>\n", enc(&ev.recurrence.describe(ev.date_start)));
        }
        if !ev.shortdescription.trim().is_empty() {
            h += &format!("<div class=\"desc\"><p>{}</p></div>\n", crate::rich::to_html(&ev.shortdescription));
        }
        if !ev.venue.trim().is_empty() {
            let v = if ev.venuelink.trim().is_empty() {
                enc(&ev.venue)
            } else {
                format!("<a href=\"{}\" target=\"_blank\" rel=\"noopener\">{}</a>", enc(&ev.venuelink), enc(&ev.venue))
            };
            h += &format!("<p><span class=\"venuelabel\">{}:</span> {}</p>\n", enc(&st.venuelabel), v);
        }
        if !ev.genre.trim().is_empty() {
            h += &format!("<p><span class=\"genrelabel\">{}:</span> {}</p>\n", enc(&st.genrelabel), enc(&ev.genre));
        }
        h += "</div>\n</div>\n";
    }
    h += "</div>\n<div class=\"cal\">\n";
    let all = crate::model::occurrences(&data.events, crate::view::horizon(data, today, 4), today);
    let (mut y, mut m) = (today.year(), today.month());
    for _ in 0..st.num_months.clamp(1, 4) {
        h += &format!("<table class=\"month\"><tr><th colspan=\"7\">{} {}</th></tr><tr>", MONTHS[m as usize - 1], y);
        for w in WEEKDAYS_SHORT {
            h += &format!("<th>{}</th>", w);
        }
        h += "</tr><tr>";
        let first = NaiveDate::from_ymd_opt(y, m, 1).unwrap();
        let lead = first.weekday().num_days_from_monday();
        for _ in 0..lead {
            h += "<td></td>";
        }
        let dim = days_in_month(y, m);
        for day in 1..=dim {
            let d = NaiveDate::from_ymd_opt(y, m, day).unwrap();
            let names: Vec<String> = all
                .iter()
                .filter(|o| !o.cancelled && o.covers(d))
                .map(|o| data.events[o.event].name.clone())
                .collect();
            if names.is_empty() {
                h += &format!("<td class=\"available\">{}</td>", day);
            } else {
                h += &format!("<td class=\"withevent\" title=\"{}\">{}</td>", enc(&names.join("; ")), day);
            }
            if (lead + day) % 7 == 0 && day != dim {
                h += "</tr><tr>";
            }
        }
        h += "</tr></table>\n";
        if m == 12 { y += 1; m = 1; } else { m += 1; }
    }
    h += "</div>\n";
    if !st.hide_legend {
        h += &format!(
            "<p class=\"legend\"><span style=\"background:{}\"></span> = {} &nbsp; <span style=\"background:{}\"></span> = {}</p>\n",
            color(&st.bgcolorfree, "transparent"), enc(&st.labelfree), color(&st.bgcolorbooked, "#E6E6E6"), enc(&st.labelbooked)
        );
    }
    h += &format!("<p style=\"font-size:smaller;color:#777\">Stand: {}</p>\n", fmt_date(today));
    // Pictures as high as the text next to them.
    h += "<script>(function(){function fit(){var ps=document.querySelectorAll('.pic');for(var i=0;i<ps.length;i++){var p=ps[i],box=p.closest('.event'),t=box?box.querySelector('.desc'):null;var ar=parseFloat(p.getAttribute('data-ar'))||1,fs=parseFloat(getComputedStyle(p.parentNode).fontSize)||16,h=t?t.offsetHeight:0;if(!h)h=3*fs;if(h<2*fs)h=2*fs;var mw=p.parentNode.clientWidth||h*ar,w=h*ar;if(w>mw){w=mw;h=w/ar;}p.style.height=h+'px';p.style.width=w+'px';}}fit();window.addEventListener('resize',fit);})();</script>\n";
    h += "</body>\n</html>\n";
    h
}
