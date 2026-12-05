//! Formatted short descriptions. As in the original (the "Kurzbeschreibung" is an HTML editor
//! field in veranstaltung/widget.json:509-516 and is printed unescaped in eventoverview.html:117-122),
//! the text may carry simple formatting. Supported: line breaks, <b>/<strong>, <i>/<em>, <u>,
//! <a href>, <br>, <p>, <ul>/<ol>/<li>. Anything else is shown as typed.

use eframe::egui::{Color32, FontFamily, FontId, Stroke, text::LayoutJob, TextFormat};

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Text(String),
    Open(String, Option<String>), // tag, href
    Close(String),
    Br,
}

const TAGS: [&str; 12] = ["b", "strong", "i", "em", "u", "a", "br", "p", "ul", "ol", "li", "div"];

fn parse_tag(raw: &str) -> Option<Tok> {
    // raw is the inside of <...>
    let s = raw.trim();
    let (closing, body) = match s.strip_prefix('/') {
        Some(b) => (true, b.trim()),
        None => (false, s.trim_end_matches('/').trim()),
    };
    let name: String = body.chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
    if !TAGS.contains(&name.as_str()) {
        return None;
    }
    if name == "br" {
        return Some(Tok::Br);
    }
    if closing {
        return Some(Tok::Close(name));
    }
    let href = if name == "a" {
        let lower = body.to_ascii_lowercase();
        lower.find("href").and_then(|p| {
            let rest = &body[p + 4..];
            let rest = rest.trim_start().strip_prefix('=')?.trim_start();
            let (q, rest) = match rest.chars().next()? {
                '"' => ('"', &rest[1..]),
                '\'' => ('\'', &rest[1..]),
                _ => (' ', rest),
            };
            let end = rest.find(q).unwrap_or(rest.len());
            Some(rest[..end].to_string())
        })
    } else {
        None
    };
    Some(Tok::Open(name, href))
}

fn tokens(s: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut rest = s;
    while let Some(lt) = rest.find('<') {
        let after = &rest[lt + 1..];
        if let Some(gt) = after.find('>') {
            if let Some(tok) = parse_tag(&after[..gt]) {
                text.push_str(&rest[..lt]);
                if !text.is_empty() {
                    out.push(Tok::Text(std::mem::take(&mut text)));
                }
                out.push(tok);
                rest = &after[gt + 1..];
                continue;
            }
        }
        text.push_str(&rest[..lt + 1]);
        rest = after;
    }
    text.push_str(rest);
    if !text.is_empty() {
        out.push(Tok::Text(text));
    }
    out
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A usable link address: http(s)/mailto as typed, "www.…" with https:// in front; anything else is dropped.
pub fn safe_href(h: &str) -> Option<String> {
    let h = h.trim();
    let l = h.to_ascii_lowercase();
    if l.starts_with("http://") || l.starts_with("https://") || l.starts_with("mailto:") {
        Some(h.to_string())
    } else if l.starts_with("www.") {
        Some(format!("https://{h}"))
    } else {
        None
    }
}

/// HTML for web pages: allowed tags kept (links open in a new tab), everything else escaped,
/// line breaks become <br> (except right next to list and paragraph tags).
pub fn to_html(s: &str) -> String {
    let s = s.replace("\r\n", "\n");
    let mut out = String::new();
    let mut last_block = true; // a line break right after a block tag is only layout in the source
    for t in tokens(&s) {
        match t {
            Tok::Text(x) => {
                let mut first = true;
                for line in x.split('\n') {
                    if !first {
                        if !last_block {
                            out += "<br>";
                        }
                        out += "\n";
                    }
                    if !line.is_empty() {
                        out += &esc(line);
                        last_block = false;
                    }
                    first = false;
                }
            }
            Tok::Br => {
                out += "<br>";
                last_block = true;
            }
            Tok::Open(name, href) => {
                if name == "a" {
                    match href.as_deref().and_then(safe_href) {
                        Some(h) => out += &format!("<a href=\"{}\" target=\"_blank\" rel=\"noopener\">", esc(&h)),
                        None => out += "<a>",
                    }
                    last_block = false;
                } else {
                    out += &format!("<{name}>");
                    last_block = matches!(name.as_str(), "p" | "ul" | "ol" | "li" | "div");
                }
            }
            Tok::Close(name) => {
                out += &format!("</{name}>");
                last_block = matches!(name.as_str(), "p" | "ul" | "ol" | "li" | "div");
            }
        }
    }
    out
}

/// Plain text (for calendar files): tags removed, breaks kept, list items with "• ".
pub fn to_plain(s: &str) -> String {
    let s = s.replace("\r\n", "\n");
    let mut out = String::new();
    for t in tokens(&s) {
        match t {
            Tok::Text(x) => out += &x,
            Tok::Br => out += "\n",
            Tok::Open(n, _) if n == "li" => {
                if !out.is_empty() && !out.ends_with('\n') {
                    out += "\n";
                }
                out += "• ";
            }
            Tok::Close(n) if matches!(n.as_str(), "p" | "li" | "div" | "ul" | "ol") => {
                if !out.ends_with('\n') {
                    out += "\n";
                }
            }
            _ => {}
        }
    }
    let lines: Vec<&str> = out.lines().map(|l| l.trim_end()).collect();
    lines.join("\n").trim().to_string()
}

/// For the program's own window: bold/italic/underline/links drawn, breaks and lists kept.
pub fn layout(s: &str, size: f32, color: Color32, link: Color32, bold: FontFamily) -> LayoutJob {
    let s = s.replace("\r\n", "\n");
    // First collect (text, bold, italic, underline, link) pieces, then build the layout.
    let mut job: Vec<(String, u32, u32, u32, u32)> = Vec::new();
    let (mut b, mut i, mut u, mut a) = (0u32, 0u32, 0u32, 0u32);
    let mut list_no: Vec<Option<u32>> = Vec::new();
    let push = |job: &mut Vec<(String, u32, u32, u32, u32)>, text: &str, b: u32, i: u32, u: u32, a: u32| {
        job.push((text.to_string(), b, i, u, a));
    };
    let ends_nl = |job: &Vec<(String, u32, u32, u32, u32)>| job.last().is_none_or(|p| p.0.ends_with('\n'));
    for t in tokens(&s) {
        match t {
            Tok::Text(x) => {
                // a line break right after a list/paragraph tag is only source layout
                let x = if ends_nl(&job) { x.trim_start_matches('\n').to_string() } else { x };
                if !x.is_empty() {
                    push(&mut job, &x, b, i, u, a);
                }
            }
            Tok::Br => push(&mut job, "\n", b, i, u, a),
            Tok::Open(n, _) => match n.as_str() {
                "b" | "strong" => b += 1,
                "i" | "em" => i += 1,
                "u" => u += 1,
                "a" => a += 1,
                "ul" => list_no.push(None),
                "ol" => list_no.push(Some(0)),
                "li" => {
                    if !ends_nl(&job) {
                        push(&mut job, "\n", 0, 0, 0, 0);
                    }
                    let marker = match list_no.last_mut() {
                        Some(Some(k)) => {
                            *k += 1;
                            format!("{}. ", k)
                        }
                        _ => "• ".to_string(),
                    };
                    push(&mut job, &format!("{}{}", "   ".repeat(list_no.len().saturating_sub(1)), marker), 0, 0, 0, 0);
                }
                "p" | "div" => {
                    if !ends_nl(&job) {
                        push(&mut job, "\n", 0, 0, 0, 0);
                    }
                }
                _ => {}
            },
            Tok::Close(n) => match n.as_str() {
                "b" | "strong" => b = b.saturating_sub(1),
                "i" | "em" => i = i.saturating_sub(1),
                "u" => u = u.saturating_sub(1),
                "a" => a = a.saturating_sub(1),
                "ul" | "ol" => {
                    list_no.pop();
                    if !ends_nl(&job) {
                        push(&mut job, "\n", 0, 0, 0, 0);
                    }
                }
                "p" | "div" | "li" => {
                    if !ends_nl(&job) {
                        push(&mut job, "\n", 0, 0, 0, 0);
                    }
                }
                _ => {}
            },
        }
    }
    // no trailing empty line
    while let Some(last) = job.last_mut() {
        let t = last.0.trim_end_matches('\n').to_string();
        if t.is_empty() {
            job.pop();
        } else {
            last.0 = t;
            break;
        }
    }
    let mut out = LayoutJob::default();
    for (text, b, i, u, a) in job {
        let mut f = TextFormat {
            font_id: if b > 0 { FontId::new(size, bold.clone()) } else { FontId::proportional(size) },
            color: if a > 0 { link } else { color },
            italics: i > 0,
            ..Default::default()
        };
        if u > 0 || a > 0 {
            f.underline = Stroke::new(1.0, if a > 0 { link } else { color });
        }
        out.append(&text, 0.0, f);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breaks_and_tags() {
        assert_eq!(to_html("Zeile 1\nZeile 2"), "Zeile 1<br>\nZeile 2");
        assert_eq!(to_html("<b>fett</b> & <script>x</script>"), "<b>fett</b> &amp; &lt;script&gt;x&lt;/script&gt;");
        assert_eq!(
            to_html("<a href=\"www.example.org\">hier</a>"),
            "<a href=\"https://www.example.org\" target=\"_blank\" rel=\"noopener\">hier</a>"
        );
        assert_eq!(to_html("<a href=\"javascript:alert(1)\">x</a>"), "<a>x</a>");
        assert_eq!(to_html("<ul>\n<li>a</li>\n<li>b</li>\n</ul>"), "<ul>\n<li>a</li>\n<li>b</li>\n</ul>");
        assert_eq!(to_plain("<b>A</b><br>B<ul><li>x</li><li>y</li></ul>"), "A\nB\n• x\n• y");
        assert_eq!(to_plain("a < b"), "a < b");
    }
}
