//! A block of HTML for Zeta Producer's "Quelltext (HTML, PHP, JS…)" widget
//! (Packaging\Widgets\quelltext-(html)\standard.html prints the field "Text" unchanged).
//! It holds the list as plain HTML (works without JavaScript) and a small script that, in the
//! visitor's browser, hides passed dates, applies the maximum count and draws the month calendar,
//! so the page stays current between two publications.

use crate::model::{Data, MONTHS, Occurrence, date_text, occurrences, time_key};
use crate::view::horizon;
use chrono::NaiveDate;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ZpView {
    List,
    Calendar,
    Both,
}

impl ZpView {
    pub fn label(self) -> &'static str {
        match self {
            ZpView::List => "Liste",
            ZpView::Calendar => "Kalender",
            ZpView::Both => "Liste und Kalender",
        }
    }
}

fn enc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn color(s: &str, fallback: &str) -> String {
    let s = s.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("transparent") && fallback != "transparent" {
        fallback.to_string()
    } else {
        s.to_string()
    }
}

/// The short description.
fn desc_block(ev: &crate::model::Event) -> String {
    if ev.shortdescription.trim().is_empty() {
        String::new()
    } else {
        format!("<div class=\"zpvk-desc\">{}</div>\n", crate::rich::to_html(&ev.shortdescription))
    }
}

/// The event's picture, shown in the left (date) column under the date and time.
fn pic_block(ev: &crate::model::Event, pic: Option<f32>, event_idx: usize) -> String {
    match pic {
        None => String::new(),
        Some(ar) => format!(
            "<div class=\"zpvk-pic zpvk-pic-{event_idx}\" data-ar=\"{ar:.4}\" role=\"img\" aria-label=\"{}\" title=\"{}\"></div>",
            enc(if ev.caption.trim().is_empty() { &ev.name } else { &ev.caption }),
            enc(&ev.caption)
        ),
    }
}

/// "Link zu Ort" as a usable address: "www.…" gets "https://" in front, everything else stays.
fn link(s: &str) -> String {
    let s = s.trim();
    if s.to_ascii_lowercase().starts_with("www.") { format!("https://{s}") } else { s.to_string() }
}

/// A small calendar-with-arrow icon (own drawing) for the iCalendar download link.
const ICS_ICON: &str = "url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 20 20'%3E%3Crect x='2' y='4' width='16' height='14' rx='2' fill='none' stroke='%23333' stroke-width='1.6'/%3E%3Cpath d='M2 8h16M6 2v4M14 2v4' stroke='%23333' stroke-width='1.6'/%3E%3Cpath d='M10 10v5M7.5 12.5L10 15l2.5-2.5' stroke='%23333' stroke-width='1.4' fill='none'/%3E%3C/svg%3E\")";

fn js_str(s: &str) -> String {
    // A JSON string that is also safe inside <script>.
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()).replace("</", "<\\/")
}

/// All dates the block carries: shown events, 12 months beyond the overview horizon so the
/// calendar can be paged ahead; sorted like the overview.
/// The 1st of the month `d` is in.
fn month_start(d: NaiveDate) -> NaiveDate {
    use chrono::Datelike;
    NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap_or(d)
}

fn collect(data: &Data, today: NaiveDate) -> Vec<Occurrence> {
    let st = &data.settings;
    let mut v: Vec<Occurrence> = occurrences(&data.events, horizon(data, today, 12), today)
        .into_iter()
        .filter(|o| st.show_cancelled || !o.cancelled)
        // Dates that ended before the current month are never exported to Zeta Producer.
        .filter(|o| o.last_day() >= month_start(today))
        .collect();
    v.sort_by(|a, b| {
        let ka = (a.start, time_key(&data.events[a.event].start));
        let kb = (b.start, time_key(&data.events[b.event].start));
        let ord = ka.cmp(&kb).then(a.event.cmp(&b.event));
        if st.sort_desc { ord.reverse() } else { ord }
    });
    v
}

pub fn snippet(data: &Data, today: NaiveDate, view: ZpView) -> String {
    let st = &data.settings;
    let occ = collect(data, today);
    // One embedded copy per event with a picture (series dates share it): event index → width÷height.
    let mut pics: std::collections::HashMap<usize, f32> = std::collections::HashMap::new();
    let mut pic_css = String::new();
    for o in &occ {
        if pics.contains_key(&o.event) {
            continue;
        }
        if let Some(img) = crate::pic::load(&data.events[o.event].image) {
            if let Some(url) = crate::pic::data_url(&img) {
                pics.insert(o.event, crate::pic::aspect(&img));
                pic_css += &format!("PICSEL .zpvk-pic-{}{{background-image:url(\"{}\")}}\n", o.event, url);
            }
        }
    }
    let id = format!("zpvk{}", chrono::Local::now().format("%H%M%S"));
    let sel = format!("#{id}");
    let mut h = String::new();
    h += "<!-- Veranstaltungen: erzeugt vom Programm \"ZP Kalender\". Änderungen bitte dort machen und neu einfügen. -->\n";
    h += "<style>\n";
    h += &format!("{sel} .zpvk-filter{{background:{};padding:10px;border-radius:8px 8px 0 0;margin-bottom:5px}}\n", color(&st.filterbackgroundcolor, "#E7E7E7"));
    h += &format!("{sel} .zpvk-row{{background:{};margin-bottom:{}px;padding:10px;overflow:hidden}}\n", color(&st.tablerowcolor, "#DBE2E8"), st.tablespacing);
    h += &format!("{sel} .zpvk-date{{width:28%;float:left;font-weight:bolder}}{sel} .zpvk-info{{width:67%;float:right}}{sel} .zpvk-title{{font-weight:bolder}}\n");
    h += &format!("{sel} .zpvk-info p{{margin:0 0 .3em 0}}{sel} .zpvk-series{{font-size:smaller;font-style:italic;opacity:.8}}\n");
    h += &format!("{sel} .zpvk-cancelled{{opacity:.6}}{sel} .zpvk-cancelled .zpvk-date,{sel} .zpvk-cancelled .zpvk-title{{text-decoration:line-through}}\n");
    h += &format!("{sel} .zpvk-badge{{font-size:smaller;background:#b02a37;color:#fff;padding:1px 6px;border-radius:3px;margin-left:6px}}\n");
    // Same box rules as Zeta Producer's own calendar (veranstaltungsuebersicht/eventcalendar.less:137-228):
    // months side by side as inline tables of calc(100%/n - 30px), 15px apart, cells 14.28 % wide.
    h += &format!("{sel} .zpvk-cal{{margin:0 -15px}}\n");
    h += &format!("{sel} table.zpvk-month{{display:inline-table;vertical-align:top;width:calc(100% - 30px);min-width:196px;margin:0 15px;box-sizing:border-box;position:relative}}\n");
    h += &format!("{sel} table.zpvk-month:after{{content:\"\";display:block;height:1em}}\n");
    h += &format!("{sel} table.zpvk-month.m4{{width:calc(25% - 30px)}}{sel} table.zpvk-month.m3{{width:calc(33% - 30px)}}{sel} table.zpvk-month.m2{{width:calc(50% - 30px)}}\n");
    h += &format!("{sel} table.zpvk-month td{{padding:2px 4px;text-align:center;vertical-align:top;width:14.28%;max-width:14.28%}}{sel} table.zpvk-month th{{opacity:.8;font-weight:normal;text-align:center}}\n");
    h += &format!("{sel} table.zpvk-month td.zpvk-nav{{padding-left:0;padding-right:0;cursor:pointer;user-select:none;font-family:sans-serif;font-size:1.3em;line-height:1}}\n");
    h += &format!("@media screen and (max-width:944px){{{sel} table.zpvk-month.m4,{sel} table.zpvk-month.m2{{width:calc(50% - 30px)}}}}\n");
    h += &format!("@media screen and (max-width:718px){{{sel} table.zpvk-month.m3{{width:calc(50% - 30px)}}}}\n");
    h += &format!("@media screen and (max-width:492px){{{sel} table.zpvk-month.m4,{sel} table.zpvk-month.m3,{sel} table.zpvk-month.m2{{width:calc(100% - 30px)}}}}\n");
    h += &format!(
        "{sel} td.zpvk-booked{{background-color:{};color:{};cursor:pointer}}{sel} td.zpvk-free{{background-color:{};color:{}}}\n",
        color(&st.bgcolorbooked, "#E6E6E6"),
        color(&st.textcolorbooked, "inherit"),
        color(&st.bgcolorfree, "transparent"),
        color(&st.textcolorfree, "inherit")
    );
    h += &format!("{sel} .zpvk-legend{{clear:both}}{sel} .zpvk-legend span{{display:inline-block;width:1em;height:1em;border:1px solid;vertical-align:text-top}}{sel} .zpvk-legend span+span{{margin-left:1em}}\n");
    h += &format!("{sel} .zpvk-detail{{background:{};padding:12px;margin-top:8px}}{sel} .zpvk-detail h3{{margin:0 0 .3em 0}}\n", color(&st.bgcolorbooked, "#E6E6E6"));
    // Link colour chosen in the app (Ort and links in the short description, list and details).
    if !st.linkcolor.trim().is_empty() {
        h += &format!(
            "{sel} .zpvk-row a:not(.zpvk-ics),{sel} .zpvk-detail a:not(.zpvk-ics){{color:{c} !important;text-decoration-color:{c} !important}}\n",
            c = st.linkcolor.trim()
        );
    }
    // Picture left of the short description, exactly as high as that text (height set by the script;
    // 4em until then or without script).
    // Picture under the date and time in the left column, as high as the short description
    // (height set by the script; 4em until then or without script), never wider than the column.
    h += &format!("{sel} .zpvk-pic{{display:block;height:4em;width:5em;max-width:100%;margin-top:.5em;background-size:cover;background-position:center;background-repeat:no-repeat;border-radius:2px}}\n");
    h += &pic_css.replace("PICSEL", &sel);
    h += &format!("{sel} .zpvk-desc{{margin:0 0 .3em 0}}{sel} .zpvk-desc p{{margin:0 0 .3em 0}}{sel} .zpvk-desc ul,{sel} .zpvk-desc ol{{margin:.2em 0 .3em 1.2em;padding:0}}\n");
    // iCalendar icon like the original's a.icaldl (eventcalendar.less:83-97): 20×20, text hidden, floated right.
    h += &format!(
        "{sel} a.zpvk-ics{{float:right;display:inline-block;width:20px;height:20px;margin-left:6px;background:{ICS_ICON} no-repeat;background-size:20px 20px;text-indent:100%;white-space:nowrap;overflow:hidden;vertical-align:text-top;text-decoration:none;border:0}}\n"
    );
    h += &format!("{sel} .zpvk-detail a.zpvk-ics{{float:none;margin-left:0;margin-right:6px}}\n");
    h += &format!("@media (max-width:580px){{{sel} .zpvk-date,{sel} .zpvk-info{{float:none;width:100%}}}}\n");
    h += "</style>\n";
    h += &format!(
        "<div id=\"{id}\" class=\"zpvk-events\" data-hide-passed=\"{}\" data-max=\"{}\" data-months=\"{}\">\n",
        if st.hide_passed { 1 } else { 0 },
        st.maxevents,
        if st.num_months == 0 { 3 } else { st.num_months.min(4) }
    );
    if !st.intro.trim().is_empty() {
        h += &format!("<p>{}</p>\n", enc(&st.intro));
    }

    if view != ZpView::List {
        h += "<div class=\"zpvk-cal\"></div>\n";
        if !st.hide_legend {
            let free = if st.labelfree.trim().is_empty() { "Spielfrei" } else { st.labelfree.trim() };
            let booked = if st.labelbooked.trim().is_empty() { "Veranstaltung" } else { st.labelbooked.trim() };
            h += &format!(
                "<p class=\"zpvk-legend\"><span style=\"background:{}\"></span> = {} &nbsp; <span style=\"background:{}\"></span> = {}</p>\n",
                color(&st.bgcolorfree, "transparent"),
                enc(free),
                color(&st.bgcolorbooked, "#E6E6E6"),
                enc(booked)
            );
        }
        h += "<div class=\"zpvk-detail\" style=\"display:none\"></div>\n";
    }

    if view != ZpView::Calendar {
        h += "<div class=\"zpvk-list\">\n";
        for (i, o) in occ.iter().enumerate() {
            let ev = &data.events[o.event];
            h += &format!(
                "<div class=\"zpvk-row{}\" data-end=\"{}\">\n",
                if o.cancelled { " zpvk-cancelled" } else { "" },
                o.last_day().format("%Y-%m-%d")
            );
            h += &format!(
                "<div class=\"zpvk-date\">{}{}</div>\n",
                enc(&date_text(ev, o, "\n")).replace('\n', "<br>"),
                pic_block(ev, pics.get(&o.event).copied(), o.event)
            );
            h += "<div class=\"zpvk-info\">\n";
            h += &format!(
                "<p>{}<span class=\"zpvk-title\">{}</span>{}</p>\n",
                if st.icaldl {
                    format!("<a href=\"#\" class=\"zpvk-ics\" data-i=\"{i}\" title=\"iCalendar-Download\">iCalendar-Download</a>")
                } else {
                    String::new()
                },
                enc(&ev.name),
                if o.cancelled { "<span class=\"zpvk-badge\">fällt aus</span>" } else { "" }
            );
            if o.is_series {
                h += &format!("<p class=\"zpvk-series\">{}</p>\n", enc(&ev.recurrence.describe(ev.date_start)));
            }
            h += &desc_block(ev);
            if !ev.venue.trim().is_empty() {
                let v = if ev.venuelink.trim().is_empty() {
                    enc(&ev.venue)
                } else {
                    format!("<a href=\"{}\" target=\"_blank\" rel=\"noopener\">{}</a>", enc(&link(&ev.venuelink)), enc(&ev.venue))
                };
                h += &format!("<p>{}: {}</p>\n", enc(&st.venuelabel), v);
            }
            if !ev.genre.trim().is_empty() {
                h += &format!("<p>{}: {}</p>\n", enc(&st.genrelabel), enc(&ev.genre));
            }
            h += "</div>\n</div>\n";
        }
        h += "<p class=\"zpvk-none\" style=\"display:none\">Es wurden keine Veranstaltungen gefunden.</p>\n";
        if occ.is_empty() {
            h += "<p>Es wurden keine Veranstaltungen gefunden.</p>\n";
        }
        h += "</div>\n";
    }

    // Data for the calendar and the downloads:
    // [start, end, name, date text, venue, genre, short description (HTML), cancelled, venue link,
    //  start time, end time, index, short description (plain text for the .ics file)]
    let mut js_data = String::from("[");
    for (i, o) in occ.iter().enumerate() {
        let ev = &data.events[o.event];
        if i > 0 {
            js_data += ",";
        }
        let time = |t: &str| if crate::model::valid_time(t) { t.trim().to_string() } else { String::new() };
        js_data += &format!(
            "[{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}]",
            js_str(&o.start.format("%Y-%m-%d").to_string()),
            js_str(&o.last_day().format("%Y-%m-%d").to_string()),
            js_str(&ev.name),
            js_str(&date_text(ev, o, ", ")),
            js_str(&ev.venue),
            js_str(&ev.genre),
            js_str(&crate::rich::to_html(&ev.shortdescription)),
            if o.cancelled { 1 } else { 0 },
            js_str(&if ev.venuelink.trim().is_empty() { String::new() } else { link(&ev.venuelink) }),
            js_str(&time(&ev.start)),
            js_str(&time(&ev.endt)),
            i,
            js_str(&crate::rich::to_plain(&ev.shortdescription)),
            if pics.contains_key(&o.event) { o.event as i64 } else { -1 },
            format!("{:.4}", pics.get(&o.event).copied().unwrap_or(1.0))
        );
    }
    js_data += "]";
    let months: Vec<String> = MONTHS.iter().map(|m| js_str(m)).collect();

    // Like the original calendar.html the script is marked so Zeta Producer doesn't compress it.
    h += "<!-- ::ZETA-PRODUCER-NO-COMPRESSION:: -->\n<script>\n(function(){\n";
    h += &format!("var root=document.getElementById({});if(!root)return;\n", js_str(&id));
    h += &format!("var EV={js_data};\nvar MN=[{}];var WD=['Mo','Di','Mi','Do','Fr','Sa','So'];\n", months.join(","));
    h += &format!(
        "var LV={},LG={},ICS={};\n",
        js_str(&format!("{}:", st.venuelabel)),
        js_str(&format!("{}:", st.genrelabel)),
        if st.icaldl { 1 } else { 0 }
    );
    h += r##"function d(s){var a=s.split('-');return new Date(+a[0],a[1]-1,+a[2]);}
function e(s){var x=document.createElement('div');x.textContent=s;return x.innerHTML;}
var today=new Date();today.setHours(0,0,0,0);
var hide=root.getAttribute('data-hide-passed')==='1',max=parseInt(root.getAttribute('data-max'))||0,nm=parseInt(root.getAttribute('data-months'))||3;
// List: hide passed dates (end, else start, before today), then cut to the maximum count.
var rows=root.querySelectorAll('.zpvk-row'),shown=0;
// Dates that ended before the current month never show (the page may be visited months after publishing).
var som=new Date(today.getFullYear(),today.getMonth(),1);
for(var i=0;i<rows.length;i++){var r=rows[i];var end=d(r.getAttribute('data-end'));var gone=end<som||(hide&&end<today);if(!gone&&max>0&&shown>=max)gone=true;r.style.display=gone?'none':'';if(!gone)shown++;}
var none=root.querySelector('.zpvk-none');if(none&&rows.length&&!shown)none.style.display='';
// iCalendar download of one date (as the original: no end time ⇒ 23:59; no time at all ⇒ whole day).
function two(n){return(n<10?'0':'')+n;}
function ymd(s){return s.replace(/-/g,'');}
function esc(s){return String(s).replace(/\\/g,'\\\\').replace(/;/g,'\\;').replace(/,/g,'\\,').replace(/\r?\n/g,'\\n');}
function ics(x){var L=['BEGIN:VCALENDAR','VERSION:2.0','PRODID:-//ZP Kalender//DE','BEGIN:VEVENT'];var n=new Date();
L.push('UID:'+ymd(x[0])+'-'+x[11]+'-'+(x[2].length)+'@'+(location.hostname||'veranstaltungen'));
L.push('DTSTAMP:'+n.getUTCFullYear()+two(n.getUTCMonth()+1)+two(n.getUTCDate())+'T'+two(n.getUTCHours())+two(n.getUTCMinutes())+'00Z');
if(x[9]){var st=x[9].split(':'),et=(x[10]||'23:59').split(':');L.push('DTSTART:'+ymd(x[0])+'T'+two(+st[0])+st[1]+'00');L.push('DTEND:'+ymd(x[1])+'T'+two(+et[0])+et[1]+'00');}
else{var nd=d(x[1]);nd.setDate(nd.getDate()+1);L.push('DTSTART;VALUE=DATE:'+ymd(x[0]));L.push('DTEND;VALUE=DATE:'+nd.getFullYear()+two(nd.getMonth()+1)+two(nd.getDate()));}
L.push('SUMMARY:'+esc(x[2]));if(x[12])L.push('DESCRIPTION:'+esc(x[12]));if(x[4])L.push('LOCATION:'+esc(x[4]));if(x[8])L.push('URL:'+x[8]);
L.push('END:VEVENT','END:VCALENDAR');return L.join('\r\n')+'\r\n';}
function dl(x){var name=(x[2]||'Veranstaltung').replace(/[\\\/:*?"<>|]/g,'_')+'.ics';var blob=new Blob([ics(x)],{type:'text/calendar;charset=utf-8'});
if(window.navigator&&window.navigator.msSaveBlob){window.navigator.msSaveBlob(blob,name);return;}
var a=document.createElement('a');a.href=URL.createObjectURL(blob);a.download=name;document.body.appendChild(a);a.click();setTimeout(function(){URL.revokeObjectURL(a.href);a.remove();},500);}
function wire(scope){var ls=scope.querySelectorAll('a.zpvk-ics');for(var i=0;i<ls.length;i++){ls[i].onclick=function(ev){ev.preventDefault();ev.stopPropagation();dl(EV[parseInt(this.getAttribute('data-i'))]);};}}
wire(root);
// Pictures (left column, under the date): as high as the event's short description (at least 2em,
// 3em without text), width from the picture's shape, never wider than the column.
function fit(scope){var ps=scope.querySelectorAll('.zpvk-pic');for(var i=0;i<ps.length;i++){var p=ps[i];
var box=p.closest('.zpvk-row')||p.closest('.zpvk-ditem')||p.parentNode,t=box.querySelector('.zpvk-desc');
var ar=parseFloat(p.getAttribute('data-ar'))||1,fs=parseFloat(getComputedStyle(p.parentNode).fontSize)||16,h=t?t.offsetHeight:0;if(!h)h=3*fs;if(h<2*fs)h=2*fs;
if(p.classList.contains('zpvk-dpic'))h=8*fs;
var maxw=p.parentNode.clientWidth||h*ar,w=h*ar;if(w>maxw){w=maxw;h=w/ar;}p.style.height=h+'px';p.style.width=w+'px';}}
fit(root);window.addEventListener('resize',function(){fit(root);});
// Calendar.
var cal=root.querySelector('.zpvk-cal');if(!cal)return;var det=root.querySelector('.zpvk-detail');
var y0=today.getFullYear(),m0=today.getMonth();
function onDay(t){var r=[];for(var i=0;i<EV.length;i++){if(d(EV[i][0])<=t&&d(EV[i][1])>=t)r.push(EV[i]);}return r;}
function show(t){var r=onDay(t),h='';for(var i=0;i<r.length;i++){var x=r[i];h+='<div class="zpvk-ditem"><h3'+(x[7]?' style="text-decoration:line-through"':'')+'>'+e(x[2])+(x[7]?' <span class="zpvk-badge">fällt aus</span>':'')+'</h3><p>'+e(x[3])+'</p>';

if(x[4])h+='<p>'+e(LV)+' '+(x[8]?'<a href="'+e(x[8])+'" target="_blank" rel="noopener">'+e(x[4])+'</a>':e(x[4]))+'</p>';if(x[5])h+='<p>'+e(LG)+' '+e(x[5])+'</p>';if(x[6])h+='<div class="zpvk-desc">'+x[6]+'</div>';
// Details: the picture under the short description, 8em high (narrower containers make it smaller).
if(x[13]>=0)h+='<div class="zpvk-pic zpvk-dpic zpvk-pic-'+x[13]+'" data-ar="'+x[14]+'" role="img" aria-label="'+e(x[2])+'" style="margin:.4em 0 .5em 0"></div>';
if(ICS&&!x[7])h+='<p><a href="#" class="zpvk-ics" data-i="'+x[11]+'" title="iCalendar-Download">iCalendar-Download</a></p>';h+='</div>';}
h+='<p><a href="#" class="zpvk-close">✕ Schließen</a></p>';det.innerHTML=h;det.style.display='';det.querySelector('.zpvk-close').onclick=function(ev){ev.preventDefault();det.style.display='none';};wire(det);fit(det);}
function draw(){var h='';for(var c=0;c<nm;c++){var y=y0+Math.floor((m0+c)/12),m=(m0+c)%12;var first=new Date(y,m,1),lead=(first.getDay()+6)%7,dim=new Date(y,m+1,0).getDate();
h+='<table class="zpvk-month m'+nm+'"><tr><td class="zpvk-nav" data-n="-1">'+(c===0&&(y0*12+m0)>(today.getFullYear()*12+today.getMonth())?'&lang;':'')+'</td><td colspan="5"><b>'+MN[m]+' '+y+'</b></td><td class="zpvk-nav" data-n="1">'+(c===nm-1?'&rang;':'')+'</td></tr><tr>';
for(var w=0;w<7;w++)h+='<th>'+WD[w]+'</th>';h+='</tr>';
for(var row=0;row<6;row++){h+='<tr>';for(var col=0;col<7;col++){var n=row*7+col-lead+1;if(n<1||n>dim){h+='<td></td>';continue;}var t=new Date(y,m,n),r=onDay(t),b=false,tip=[];
for(var k=0;k<r.length;k++){if(!r[k][7])b=true;tip.push(r[k][2]+(r[k][5]?' ('+r[k][5]+')':'')+(r[k][4]?', '+r[k][4]:'')+(r[k][7]?' – fällt aus':''));}
var cls=(b?'zpvk-booked':'zpvk-free');h+='<td class="'+cls+'"'+(b?' data-t="'+t.getTime()+'" title="'+e(tip.join('; '))+'"':'')+'>'+n+'</td>';}h+='</tr>';}
h+='</table>';}cal.innerHTML=h;
var navs=cal.querySelectorAll('.zpvk-nav');for(var i=0;i<navs.length;i++){navs[i].onclick=function(){if(!this.textContent)return;var k=parseInt(this.getAttribute('data-n'));m0+=k;if(m0<0){m0=11;y0--;}if(m0>11){m0=0;y0++;}
// never page back before the current month
if(y0*12+m0<today.getFullYear()*12+today.getMonth()){y0=today.getFullYear();m0=today.getMonth();}det.style.display='none';draw();};}
var cells=cal.querySelectorAll('td[data-t]');for(var i=0;i<cells.length;i++){cells[i].onclick=function(){show(new Date(parseInt(this.getAttribute('data-t'))));};}}
draw();
})();
</script>
</div>
"##;
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippet_has_rows_script_and_no_raw_close_tag_in_data() {
        let mut data = crate::model::sample_data();
        data.events[0].name = "A </script> B".into();
        let t = crate::model::today();
        let s = snippet(&data, t, ZpView::Both);
        assert!(s.contains("class=\"zpvk-row"));
        assert!(s.contains("::ZETA-PRODUCER-NO-COMPRESSION::"));
        assert_eq!(s.matches("</script>").count(), 1);
    }
}
