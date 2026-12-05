#![windows_subsystem = "windows"]

mod html;
mod ical;
mod model;
mod logo;
mod pic;
mod rich;
mod view;
mod zp;

use chrono::{Datelike, Duration, NaiveDate};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Layout, Margin, RichText, Sense,
    Stroke, Vec2,
};
use model::{
    Data, EndMode, Event, Freq, MONTHS, MonthlyMode, Occurrence, WEEKDAYS_SHORT, date_text, fmt_date,
    nth_weekday_label, parse_date, today, valid_time,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const ACCENT: Color32 = Color32::from_rgb(0x1b, 0x6e, 0xc2);
const ACCENT_DARK: Color32 = Color32::from_rgb(0x18, 0x61, 0xac);
const TEXT: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
const MUTED: Color32 = Color32::from_rgb(0x6c, 0x75, 0x7d);
const DANGER: Color32 = Color32::from_rgb(0xb0, 0x2a, 0x37);
const PANEL_BG: Color32 = Color32::from_rgb(0xf3, 0xf4, 0xf6);

fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

fn hex(s: &str) -> Option<Color32> {
    let s = s.trim();
    if s.eq_ignore_ascii_case("transparent") {
        return Some(Color32::TRANSPARENT);
    }
    let h = s.strip_prefix('#')?;
    let v = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    match h.len() {
        6 => Some(Color32::from_rgb(v(0)?, v(2)?, v(4)?)),
        3 => {
            let c = |i: usize| u8::from_str_radix(&h[i..i + 1].repeat(2), 16).ok();
            Some(Color32::from_rgb(c(0)?, c(1)?, c(2)?))
        }
        _ => None,
    }
}

fn to_hex(c: Color32) -> String {
    if c.a() == 0 {
        "transparent".into()
    } else {
        format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    List,
    Calendar,
    Settings,
}

struct EditState {
    ev: Event,
    is_new: bool,
    ds: String,
    de: String,
    until: String,
    new_exc: String,
    show_from: String,
    show_until: String,
    error: Option<String>,
    /// First occurrence shown in the series preview; None = not yet positioned.
    preview_from: Option<usize>,
}

impl EditState {
    fn new(ev: Event, is_new: bool) -> Self {
        Self {
            ds: fmt_date(ev.date_start),
            de: ev.date_end.map(fmt_date).unwrap_or_default(),
            until: ev.recurrence.until.map(fmt_date).unwrap_or_default(),
            new_exc: String::new(),
            show_from: ev.show_from.map(fmt_date).unwrap_or_default(),
            show_until: ev.show_until.map(fmt_date).unwrap_or_default(),
            error: None,
            preview_from: None,
            ev,
            is_new,
        }
    }
}

struct DayPopup {
    date: NaiveDate,
    pos: egui::Pos2,
}

/// The small dialog for a new calendar's or a renamed calendar's name.
struct CalDialog {
    rename: bool,
    name: String,
    error: Option<String>,
}

struct App {
    /// All calendars; the open one's working copy is `data` (written back by `sync`).
    store: model::Store,
    data: Data,
    cal_dialog: Option<CalDialog>,
    confirm_cal_delete: bool,
    path: PathBuf,
    persist: bool,
    selected: Option<usize>,
    tab: Tab,
    edit: Option<EditState>,
    confirm_delete: Option<usize>,
    f_venue: String,
    f_genre: String,
    f_from: String,
    f_to: String,
    search: String,
    cal: (i32, u32),
    popup: Option<DayPopup>,
    status: String,
    zp_open: bool,
    zp_view: zp::ZpView,
    about_open: bool,
    logo: egui::TextureHandle,
    /// Event pictures by file path: texture and width÷height (None = couldn't be read).
    pics: std::collections::HashMap<String, Option<(egui::TextureHandle, f32)>>,
    shot: Option<PathBuf>,
    frames: u32,
    shot_requested: bool,
    shot_done: Arc<AtomicBool>,
}

fn data_path() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("Veranstaltungen").join("veranstaltungen.json")
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, shot: Option<PathBuf>) -> Self {
        setup_style(&cc.egui_ctx);
        let path = data_path();
        let persist = shot.is_none();
        // Without a saved file there is no calendar and no sample events; the sample calendar
        // only appears in pictures taken with --screenshot.
        let store = if persist {
            let text = std::fs::read_to_string(&path).ok();
            // An old-format file is kept as a backup before the new format replaces it on saving.
            if text.as_deref().is_some_and(is_old_format) {
                let _ = backup_file(&path);
            }
            text.and_then(|s| model::Store::from_json(&s)).unwrap_or_default()
        } else {
            model::Store::sample()
        };
        let data = store.calendars.get(store.current).map(|c| c.data.clone()).unwrap_or_default();
        let selected = if data.events.is_empty() { None } else { Some(0) };
        let t = today();
        Self {
            store,
            data,
            cal_dialog: None,
            confirm_cal_delete: false,
            path,
            persist,
            selected,
            tab: Tab::List,
            edit: None,
            confirm_delete: None,
            f_venue: String::new(),
            f_genre: String::new(),
            f_from: String::new(),
            f_to: String::new(),
            search: String::new(),
            cal: (t.year(), t.month()),
            popup: None,
            status: String::new(),
            zp_open: false,
            zp_view: zp::ZpView::Both,
            about_open: false,
            logo: cc.egui_ctx.load_texture(
                "logo",
                egui::ColorImage::from_rgba_unmultiplied([128, 128], &logo::logo_rgba(128)),
                egui::TextureOptions::LINEAR,
            ),
            pics: std::collections::HashMap::new(),
            shot,
            frames: 0,
            shot_requested: false,
            shot_done: Arc::new(AtomicBool::new(false)),
        }
    }

    fn has_cal(&self) -> bool {
        !self.store.calendars.is_empty()
    }

    /// Write the open calendar's working copy back into the store.
    fn sync(&mut self) {
        let cur = self.store.current;
        if let Some(c) = self.store.calendars.get_mut(cur) {
            c.data = self.data.clone();
        }
    }

    /// Open another calendar (the current one is kept as it is).
    fn switch_to(&mut self, i: usize) {
        if i >= self.store.calendars.len() {
            return;
        }
        self.sync();
        self.store.current = i;
        self.data = self.store.calendars[i].data.clone();
        self.selected = if self.data.events.is_empty() { None } else { Some(0) };
        self.edit = None;
        self.popup = None;
        self.confirm_delete = None;
        self.f_venue.clear();
        self.f_genre.clear();
        self.f_from.clear();
        self.f_to.clear();
        self.search.clear();
        self.save();
        self.status = format!("Kalender „{}“ geöffnet.", self.store.calendars[i].name);
    }

    fn new_calendar(&mut self, name: &str) {
        self.sync();
        let settings = model::Settings { headline: name.to_string(), ..Default::default() };
        self.store.calendars.push(model::Calendar {
            name: name.to_string(),
            data: Data { events: Vec::new(), settings, next_id: 1 },
        });
        let i = self.store.calendars.len() - 1;
        self.store.current = i;
        self.data = self.store.calendars[i].data.clone();
        self.selected = None;
        self.edit = None;
        self.popup = None;
        self.save();
        self.status = format!("Kalender „{name}“ angelegt.");
    }

    fn rename_calendar(&mut self, name: &str) {
        let cur = self.store.current;
        if let Some(c) = self.store.calendars.get_mut(cur) {
            c.name = name.to_string();
        }
        self.save();
    }

    fn delete_calendar(&mut self) {
        if !self.has_cal() {
            return;
        }
        let cur = self.store.current;
        let name = self.store.calendars.remove(cur).name;
        self.store.current = cur.min(self.store.calendars.len().saturating_sub(1));
        self.data = self.store.calendars.get(self.store.current).map(|c| c.data.clone()).unwrap_or_default();
        self.selected = if self.data.events.is_empty() { None } else { Some(0) };
        self.edit = None;
        self.popup = None;
        self.confirm_delete = None;
        self.save();
        self.status = format!("Kalender „{name}“ gelöscht.");
    }

    /// Add the calendars of another ZP Kalender file (old or new format). Names already in use get
    /// " (2)", " (3)" … ; the first imported calendar is opened and offered for renaming.
    fn import_calendars(&mut self) {
        let Some(p) = rfd::FileDialog::new()
            .set_title("Kalender importieren")
            .add_filter("ZP-Kalender-Datei", &["json"])
            .pick_file()
        else {
            return;
        };
        let Some(imported) = std::fs::read_to_string(&p).ok().and_then(|s| model::Store::from_json(&s)) else {
            self.status = "Diese Datei enthält keinen Kalender.".into();
            return;
        };
        if imported.calendars.is_empty() {
            self.status = "Diese Datei enthält keine eigenen Termine.".into();
            return;
        }
        self.sync();
        let first = self.store.calendars.len();
        let count = imported.calendars.len();
        for mut c in imported.calendars {
            let base = if c.name.trim().is_empty() { "Importiert".to_string() } else { c.name.trim().to_string() };
            let mut name = base.clone();
            let mut k = 2;
            while self.store.calendars.iter().any(|x| x.name.eq_ignore_ascii_case(&name)) {
                name = format!("{base} ({k})");
                k += 1;
            }
            c.name = name;
            self.store.calendars.push(c);
        }
        self.switch_to(first);
        self.cal_dialog = Some(CalDialog { rename: true, name: self.current_name(), error: None });
        self.status = format!("{count} Kalender importiert – Name kann jetzt angepasst werden.");
    }

    fn current_name(&self) -> String {
        self.store.calendars.get(self.store.current).map(|c| c.name.clone()).unwrap_or_default()
    }

    fn save(&mut self) {
        if !self.persist {
            return;
        }
        self.sync();
        self.store.version = 2;
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match serde_json::to_string_pretty(&self.store) {
            Ok(s) => match std::fs::write(&self.path, s) {
                Ok(_) => self.status = "Gespeichert.".into(),
                Err(e) => self.status = format!("Speichern fehlgeschlagen: {e}"),
            },
            Err(e) => self.status = format!("Speichern fehlgeschlagen: {e}"),
        }
    }

    fn new_event(&mut self) {
        let ev = Event { id: self.data.next_id, ..Default::default() };
        self.edit = Some(EditState::new(ev, true));
    }

    fn open_edit(&mut self, idx: usize) {
        if let Some(ev) = self.data.events.get(idx) {
            self.selected = Some(idx);
            self.edit = Some(EditState::new(ev.clone(), false));
        }
    }

    /// Read the pictures of all events once (small copies, cached by file path).
    fn ensure_pics(&mut self, ctx: &egui::Context) {
        for ev in &self.data.events {
            let p = ev.image.trim();
            if p.is_empty() || self.pics.contains_key(p) {
                continue;
            }
            let entry = pic::load(p).map(|img| {
                let (w, h, rgba) = pic::rgba(&img, 160);
                let tex = ctx.load_texture(
                    format!("pic:{p}"),
                    egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba),
                    egui::TextureOptions::LINEAR,
                );
                (tex, pic::aspect(&img))
            });
            self.pics.insert(p.to_string(), entry);
        }
    }

    fn pic_of(&self, ev: &Event) -> Option<&(egui::TextureHandle, f32)> {
        self.pics.get(ev.image.trim()).and_then(|x| x.as_ref())
    }

    /// Copy an event and open the copy for editing (as a new event; nothing is saved until OK).
    /// The copy keeps all fields and the series rule, but not the cancelled dates of the original.
    fn copy_event(&mut self, idx: usize) {
        if let Some(ev) = self.data.events.get(idx) {
            let mut copy = ev.clone();
            copy.id = self.data.next_id.max(self.data.events.iter().map(|e| e.id).max().unwrap_or(0) + 1);
            copy.name = format!("{} (Kopie)", ev.name.trim());
            copy.recurrence.exceptions.clear();
            self.popup = None;
            self.edit = Some(EditState::new(copy, true));
            self.status = format!("Kopie von „{}“ – bitte anpassen und mit OK speichern.", ev.name.trim());
        }
    }

    fn toggle_cancel(&mut self, idx: usize, d: NaiveDate) {
        if let Some(ev) = self.data.events.get_mut(idx) {
            ev.recurrence.toggle_exception(d);
            let state = if ev.recurrence.is_excluded(d) { "fällt aus" } else { "findet wieder statt" };
            self.status = format!("{} am {} {}.", ev.name, fmt_date(d), state);
            self.save();
        }
    }

    fn export_ical_all(&mut self) {
        let t = today();
        let text = ical::calendar_for_events(self.data.events.iter().filter(|e| e.is_shown(t)));
        if let Some(p) = rfd::FileDialog::new()
            .set_title("iCalendar exportieren")
            .set_file_name(format!("{}.ics", safe_file_name(&self.current_name(), "Veranstaltungen")))
            .add_filter("iCalendar", &["ics"])
            .save_file()
        {
            self.status = match std::fs::write(&p, text) {
                Ok(_) => format!("Exportiert nach {}", p.display()),
                Err(e) => format!("Export fehlgeschlagen: {e}"),
            };
        }
    }

    fn export_ical_one(&mut self, occ: &Occurrence) {
        let ev = &self.data.events[occ.event];
        let text = ical::calendar_for_occurrence(ev, occ);
        let name = if ev.name.trim().is_empty() { "Veranstaltung".to_string() } else { ev.name.trim().to_string() };
        let safe: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).collect();
        if let Some(p) = rfd::FileDialog::new()
            .set_title("iCalendar-Download")
            .set_file_name(format!("{safe}.ics"))
            .add_filter("iCalendar", &["ics"])
            .save_file()
        {
            self.status = match std::fs::write(&p, text) {
                Ok(_) => format!("Gespeichert: {}", p.display()),
                Err(e) => format!("Speichern fehlgeschlagen: {e}"),
            };
        }
    }

    fn export_html(&mut self) {
        let text = html::page(&self.data, today());
        if let Some(p) = rfd::FileDialog::new()
            .set_title("Webseite exportieren")
            .set_file_name(format!("{}.html", safe_file_name(&self.current_name(), "veranstaltungen")))
            .add_filter("Webseite", &["html", "htm"])
            .save_file()
        {
            self.status = match std::fs::write(&p, text) {
                Ok(_) => format!("Webseite gespeichert: {}", p.display()),
                Err(e) => format!("Export fehlgeschlagen: {e}"),
            };
        }
    }

    // ------------------------------------------------------------------ toolbar & side panel

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            // The logo sits on a white tile so its blue parts stay visible on the blue header.
            let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
            ui.painter().rect_filled(r, 6.0, Color32::WHITE);
            egui::Image::new(&self.logo).paint_at(ui, r.shrink(2.0));
            ui.add_space(2.0);
            ui.label(RichText::new("ZP Kalender").family(bold()).size(18.0).color(Color32::WHITE));
            ui.label(RichText::new("Veranstaltungen mit Serienterminen").size(13.0).color(Color32::from_rgb(0xd6, 0xe6, 0xf7)));
        });
    }

    fn ribbon(&mut self, ui: &mut egui::Ui) {
        let has = self.has_cal();
        ui.horizontal(|ui| {
            if ui.add_enabled_ui(has, |ui| ribbon_button(ui, "➕", "Neue Veranstaltung")).inner.clicked() {
                self.new_event();
            }
            let has_sel = has && self.selected.is_some_and(|i| i < self.data.events.len());
            if ui.add_enabled_ui(has_sel, |ui| ribbon_button(ui, "✏", "Bearbeiten")).inner.clicked() {
                if let Some(i) = self.selected {
                    self.open_edit(i);
                }
            }
            if ui
                .add_enabled_ui(has_sel, |ui| ribbon_button(ui, "⎘", "Kopieren"))
                .inner
                .on_hover_text("Die gewählte Veranstaltung kopieren und die Kopie anpassen")
                .clicked()
            {
                if let Some(i) = self.selected {
                    self.copy_event(i);
                }
            }
            if ui.add_enabled_ui(has_sel, |ui| ribbon_button(ui, "🗑", "Löschen")).inner.clicked() {
                self.confirm_delete = self.selected;
            }
            ui.separator();
            if ui.add_enabled_ui(has, |ui| ribbon_button(ui, "📤", "iCalendar exportieren")).inner.clicked() {
                self.export_ical_all();
            }
            if ui.add_enabled_ui(has, |ui| ribbon_button(ui, "🌐", "Webseite exportieren")).inner.clicked() {
                self.export_html();
            }
            ui.separator();
            if ui.add_enabled_ui(has, |ui| ribbon_button(ui, "🧩", "In Zeta Producer einfügen")).inner.clicked() {
                self.zp_open = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ribbon_button(ui, "ℹ", "Info").on_hover_text("Wo das Programm und Ihre Termine liegen").clicked() {
                    self.about_open = true;
                }
            });
        });
    }

    fn side_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.label(RichText::new("Kalender").family(bold()).size(15.0));
        ui.add_space(2.0);
        let mut switch = None;
        let mut import_req = false;
        ui.horizontal(|ui| {
            let names: Vec<String> = self.store.calendars.iter().map(|c| c.name.clone()).collect();
            let shown = if names.is_empty() { "(kein Kalender)".to_string() } else { self.current_name() };
            egui::ComboBox::from_id_salt("calsel")
                .selected_text(shown)
                .width(170.0)
                .show_ui(ui, |ui| {
                    for (i, n) in names.iter().enumerate() {
                        if ui.selectable_label(i == self.store.current, n).clicked() && i != self.store.current {
                            switch = Some(i);
                        }
                    }
                });
            if ui.small_button("➕").on_hover_text("Neuen Kalender anlegen").clicked() {
                self.cal_dialog = Some(CalDialog { rename: false, name: String::new(), error: None });
            }
            let has = self.has_cal();
            if ui.add_enabled(has, egui::Button::new("✏").small()).on_hover_text("Kalender umbenennen").clicked() {
                self.cal_dialog = Some(CalDialog { rename: true, name: self.current_name(), error: None });
            }
            if ui.add_enabled(has, egui::Button::new("🗑").small()).on_hover_text("Kalender löschen").clicked() {
                self.confirm_cal_delete = true;
            }
        });
        if ui.small_button("📥 Kalender importieren …").on_hover_text("Kalender aus einer anderen ZP-Kalender-Datei übernehmen (auch alte Dateien)").clicked() {
            import_req = true;
        }
        if let Some(i) = switch {
            self.switch_to(i);
        }
        if import_req {
            self.import_calendars();
        }
        ui.add_space(8.0);
        if !self.has_cal() {
            ui.label(RichText::new("Noch kein Kalender angelegt.").color(MUTED));
            return;
        }
        ui.label(RichText::new("Veranstaltungen").family(bold()).size(15.0));
        ui.add_space(4.0);
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("🔍 Suchen …").desired_width(f32::INFINITY));
        ui.add_space(6.0);
        let mut order: Vec<usize> = (0..self.data.events.len()).collect();
        order.sort_by_key(|i| (self.data.events[*i].date_start, model::time_key(&self.data.events[*i].start)));
        let q = self.search.to_lowercase();
        let mut open = None;
        let mut copy_req = None;
        let mut delete_req = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for i in order {
                let ev = &self.data.events[i];
                if !q.is_empty()
                    && !ev.name.to_lowercase().contains(&q)
                    && !ev.venue.to_lowercase().contains(&q)
                    && !ev.genre.to_lowercase().contains(&q)
                {
                    continue;
                }
                let selected = self.selected == Some(i);
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 48.0), Sense::click());
                let painter = ui.painter_at(rect);
                if selected {
                    painter.rect_filled(rect, 4.0, Color32::from_rgb(0xdb, 0xe8, 0xf7));
                    painter.rect_filled(egui::Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())), 0.0, ACCENT);
                } else if resp.hovered() {
                    painter.rect_filled(rect, 4.0, Color32::from_rgb(0xe9, 0xec, 0xef));
                }
                let shown = ev.is_shown(today());
                let icon = if !shown {
                    "⊘"
                } else if ev.recurrence.is_series() {
                    "🔁"
                } else {
                    "📄"
                };
                painter.text(rect.min + Vec2::new(10.0, 14.0), Align2::LEFT_CENTER, icon, FontId::proportional(13.0), MUTED);
                let mut name = ev.name.clone();
                if name.is_empty() {
                    name = "(ohne Überschrift)".into();
                }
                painter.text(rect.min + Vec2::new(30.0, 14.0), Align2::LEFT_CENTER, name, FontId::new(14.0, bold()), TEXT);
                let sub = if !ev.active {
                    "Inaktiv – erscheint nicht in der Übersicht".to_string()
                } else if !shown {
                    "Zeitgesteuert – zurzeit nicht sichtbar".to_string()
                } else if ev.recurrence.is_series() {
                    format!("ab {} · {}", fmt_date(ev.date_start), ev.recurrence.describe(ev.date_start))
                } else {
                    let mut s = fmt_date(ev.date_start);
                    if let Some(e) = ev.date_end {
                        if e != ev.date_start {
                            s += &format!(" – {}", fmt_date(e));
                        }
                    }
                    if !ev.venue.is_empty() {
                        s += &format!(" · {}", ev.venue);
                    }
                    s
                };
                painter.text(rect.min + Vec2::new(30.0, 33.0), Align2::LEFT_CENTER, sub, FontId::proportional(12.0), MUTED);
                if resp.clicked() {
                    self.selected = Some(i);
                }
                if resp.double_clicked() {
                    open = Some(i);
                }
                resp.context_menu(|ui| {
                    if ui.button("✏  Bearbeiten").clicked() {
                        open = Some(i);
                        ui.close();
                    }
                    if ui.button("⎘  Kopieren und anpassen").clicked() {
                        copy_req = Some(i);
                        ui.close();
                    }
                    if ui.button("🗑  Löschen").clicked() {
                        delete_req = Some(i);
                        ui.close();
                    }
                });
                ui.add_space(2.0);
            }
            if self.data.events.is_empty() {
                ui.label(RichText::new("Noch keine Veranstaltungen. Legen Sie mit „Neue Veranstaltung“ die erste an.").color(MUTED));
            }
        });
        if let Some(i) = open {
            self.open_edit(i);
        }
        if let Some(i) = copy_req {
            self.selected = Some(i);
            self.copy_event(i);
        }
        if let Some(i) = delete_req {
            self.selected = Some(i);
            self.confirm_delete = Some(i);
        }
    }

    // ------------------------------------------------------------------ list view

    fn list_view(&mut self, ui: &mut egui::Ui) {
        let t = today();
        let st = self.data.settings.clone();
        let base = view::visible_occurrences(&self.data, t);

        let mut venues: Vec<String> =
            base.iter().map(|o| self.data.events[o.event].venue.trim().to_string()).filter(|s| !s.is_empty()).collect();
        venues.sort();
        venues.dedup();
        let mut genres: Vec<String> =
            base.iter().map(|o| self.data.events[o.event].genre.trim().to_string()).filter(|s| !s.is_empty()).collect();
        genres.sort();
        genres.dedup();

        let from = parse_date(&self.f_from);
        let to = parse_date(&self.f_to);
        let shown: Vec<&Occurrence> = base
            .iter()
            .filter(|o| {
                let ev = &self.data.events[o.event];
                (self.f_venue.is_empty() || ev.venue.trim() == self.f_venue)
                    && (self.f_genre.is_empty() || ev.genre.trim() == self.f_genre)
                    && from.is_none_or(|f| o.start >= f)
                    && to.is_none_or(|x| o.start <= x)
            })
            .collect();
        let filtered = !self.f_venue.is_empty() || !self.f_genre.is_empty() || !self.f_from.is_empty() || !self.f_to.is_empty();

        if st.show_filter {
            let fill = hex(&st.filterbackgroundcolor).unwrap_or(Color32::from_rgb(0xe7, 0xe7, 0xe7));
            egui::Frame::new()
                .fill(fill)
                .corner_radius(CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 })
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 20.0;
                        filter_combo(ui, "fv", &st.venuelabel, &st.selecttext, &mut self.f_venue, &venues);
                        filter_combo(ui, "fg", &st.genrelabel, &st.selecttext, &mut self.f_genre, &genres);
                        filter_date(ui, "Von Datum", &mut self.f_from);
                        filter_date(ui, "Bis Datum", &mut self.f_to);
                        if filtered {
                            ui.vertical(|ui| {
                                ui.add_space(20.0);
                                let b = egui::Button::new(RichText::new("Alles zeigen").color(Color32::WHITE))
                                    .fill(Color32::from_rgb(0x77, 0x77, 0x77))
                                    .min_size(Vec2::new(0.0, 28.0));
                                if ui.add(b).clicked() {
                                    self.f_venue.clear();
                                    self.f_genre.clear();
                                    self.f_from.clear();
                                    self.f_to.clear();
                                }
                            });
                        }
                    });
                });
        }

        let row_fill = hex(&st.tablerowcolor).unwrap_or(Color32::from_rgb(0xdb, 0xe2, 0xe8));
        let mut action: Option<(usize, NaiveDate, bool)> = None;
        let mut ical_occ: Option<Occurrence> = None;
        if shown.is_empty() {
            ui.add_space(6.0);
            let red = st.show_filter && !st.hide_passed;
            egui::Frame::new()
                .fill(if red { Color32::RED } else { Color32::TRANSPARENT })
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Es wurden keine Veranstaltungen gefunden.")
                            .family(bold())
                            .size(15.0)
                            .color(if red { Color32::WHITE } else { TEXT }),
                    );
                });
        }
        for o in shown {
            let ev = &self.data.events[o.event];
            ui.add_space(st.tablespacing as f32);
            egui::Frame::new().fill(row_fill).inner_margin(Margin::same(10)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let w = ui.available_width();
                ui.horizontal_top(|ui| {
                    let date_w = (w * 0.28).max(150.0);
                    ui.allocate_ui_with_layout(Vec2::new(date_w, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(date_w);
                        let mut rt = RichText::new(date_text(ev, o, "\n")).family(bold()).size(14.0).color(TEXT);
                        if o.cancelled {
                            rt = rt.strikethrough().color(MUTED);
                        }
                        ui.label(rt);
                        // Picture under the date and time, as high as the short description.
                        if let Some((tex, ar)) = self.pic_of(ev) {
                            let info_w = (w - date_w - w * 0.03 - 10.0).max(120.0);
                            let h = desc_height(ui, &ev.shortdescription, info_w);
                            ui.add_space(6.0);
                            show_pic(ui, tex, *ar, h, date_w);
                        }
                    });
                    ui.add_space(w * 0.03);
                    ui.vertical(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            let mut title = RichText::new(&ev.name).family(bold()).size(15.0).color(ACCENT_DARK);
                            if o.cancelled {
                                title = title.strikethrough().color(MUTED);
                            }
                            if ui.add(egui::Label::new(title).sense(Sense::click())).on_hover_text("Bearbeiten").clicked() {
                                action = Some((o.event, o.start, true));
                            }
                            if o.cancelled {
                                badge(ui, "fällt aus", DANGER);
                            }
                            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                                if st.icaldl && ui.small_button("📅").on_hover_text("iCalendar-Download").clicked() {
                                    ical_occ = Some(o.clone());
                                }
                                if o.is_series {
                                    let label = if o.cancelled { "↺ Findet statt" } else { "⊘ Fällt aus" };
                                    let tip = if o.cancelled {
                                        "Diesen einzelnen Termin wieder stattfinden lassen"
                                    } else {
                                        "Nur diesen einzelnen Termin der Serie ausfallen lassen"
                                    };
                                    if ui.small_button(label).on_hover_text(tip).clicked() {
                                        action = Some((o.event, o.start, false));
                                    }
                                }
                            });
                        });
                        if o.is_series {
                            ui.label(
                                RichText::new(format!("🔁 {}", ev.recurrence.describe(ev.date_start)))
                                    .italics()
                                    .size(12.0)
                                    .color(MUTED),
                            );
                        }
                        if !ev.shortdescription.trim().is_empty() {
                            ui.label(rich::layout(&ev.shortdescription, 14.0, TEXT, ACCENT_DARK, bold()));
                        }
                        if !ev.venue.trim().is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(format!("{}:", st.venuelabel)).color(TEXT));
                                if ev.venuelink.trim().is_empty() {
                                    ui.label(RichText::new(&ev.venue).color(TEXT));
                                } else {
                                    ui.hyperlink_to(&ev.venue, ev.venuelink.trim());
                                }
                            });
                        }
                        if !ev.genre.trim().is_empty() {
                            ui.label(RichText::new(format!("{}: {}", st.genrelabel, ev.genre)).color(TEXT));
                        }
                        if !ev.caption.trim().is_empty() {
                            ui.label(RichText::new(&ev.caption).italics().size(12.0).color(MUTED));
                        }
                    });
                });
            });
        }
        if let Some(o) = ical_occ {
            self.export_ical_one(&o);
        }
        if let Some((i, d, edit)) = action {
            if edit {
                self.open_edit(i);
            } else {
                self.toggle_cancel(i, d);
            }
        }
    }

    // ------------------------------------------------------------------ calendar view

    fn calendar_view(&mut self, ui: &mut egui::Ui) {
        let t = today();
        let mut st = self.data.settings.clone();
        // calendar.html:58-84 – an empty or zero "Monate zeigen" means 3, empty labels fall back.
        let n = if st.num_months == 0 { 3 } else { st.num_months.min(4) };
        if st.labelfree.trim().is_empty() {
            st.labelfree = "Spielfrei".into();
        }
        if st.labelbooked.trim().is_empty() {
            st.labelbooked = "Veranstaltung".into();
        }
        let (y0, m0) = self.cal;
        let months_ahead = ((y0 - t.year()) * 12 + m0 as i32 - t.month() as i32 + n as i32).max(0) as u32;
        let all = model::occurrences(&self.data.events, view::horizon(&self.data, t, months_ahead), t);
        let booked_bg = hex(&st.bgcolorbooked).unwrap_or(Color32::from_rgb(0xe6, 0xe6, 0xe6));
        let booked_fg = hex(&st.textcolorbooked).filter(|c| c.a() > 0).unwrap_or(TEXT);
        let link_fg = hex(&st.linkcolorbooked).filter(|c| c.a() > 0).unwrap_or(booked_fg);
        let free_bg = hex(&st.bgcolorfree).unwrap_or(Color32::TRANSPARENT);
        let free_fg = hex(&st.textcolorfree).filter(|c| c.a() > 0).unwrap_or(TEXT);
        let can_go_back = !(st.hide_passed && (y0, m0) <= (t.year(), t.month()));

        let mut nav: i32 = 0;
        let mut clicked: Option<(NaiveDate, egui::Pos2)> = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(28.0, 18.0);
            for c in 0..n {
                let total = y0 * 12 + m0 as i32 - 1 + c as i32;
                let (y, m) = (total.div_euclid(12), total.rem_euclid(12) as u32 + 1);
                let cell = Vec2::new(38.0, 32.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 0.0);
                    ui.set_width(cell.x * 7.0);
                    ui.horizontal(|ui| {
                        let back = c == 0 && can_go_back;
                        let (r, resp) = ui.allocate_exact_size(cell, if back { Sense::click() } else { Sense::hover() });
                        if back {
                            ui.painter().text(r.center(), Align2::CENTER_CENTER, "⟨", FontId::proportional(20.0), if resp.hovered() { ACCENT } else { TEXT });
                            if resp.on_hover_text("Vorheriger Monat").clicked() {
                                nav = -1;
                            }
                        }
                        let (r, _) = ui.allocate_exact_size(Vec2::new(cell.x * 5.0, cell.y), Sense::hover());
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, format!("{} {}", MONTHS[m as usize - 1], y), FontId::new(15.0, bold()), TEXT);
                        let fwd = c == n - 1;
                        let (r, resp) = ui.allocate_exact_size(cell, if fwd { Sense::click() } else { Sense::hover() });
                        if fwd {
                            ui.painter().text(r.center(), Align2::CENTER_CENTER, "⟩", FontId::proportional(20.0), if resp.hovered() { ACCENT } else { TEXT });
                            if resp.on_hover_text("Nächster Monat").clicked() {
                                nav = 1;
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        for wd in WEEKDAYS_SHORT {
                            let (r, _) = ui.allocate_exact_size(cell, Sense::hover());
                            ui.painter().text(r.center(), Align2::CENTER_CENTER, wd, FontId::new(13.0, bold()), MUTED);
                        }
                    });
                    let first = NaiveDate::from_ymd_opt(y, m, 1).unwrap();
                    let lead = first.weekday().num_days_from_monday() as i64;
                    let dim = model::days_in_month(y, m) as i64;
                    for row in 0..6 {
                        ui.horizontal(|ui| {
                            for col in 0..7 {
                                let idx = row * 7 + col - lead + 1;
                                if idx < 1 || idx > dim {
                                    ui.allocate_exact_size(cell, Sense::hover());
                                    continue;
                                }
                                let d = first + Duration::days(idx - 1);
                                let here: Vec<&Occurrence> = all.iter().filter(|o| o.covers(d)).collect();
                                let active = here.iter().filter(|o| !o.cancelled).count();
                                let any_series = here.iter().any(|o| !o.cancelled && o.is_series);
                                let only_cancelled = active == 0 && !here.is_empty() && st.show_cancelled;
                                let clickable = active > 0 || only_cancelled;
                                let (r, resp) = ui.allocate_exact_size(cell, if clickable { Sense::click() } else { Sense::hover() });
                                let inner = r.shrink(1.0);
                                let p = ui.painter();
                                let (bg, fg) = if active == 0 { (free_bg, free_fg) } else { (booked_bg, link_fg) };
                                p.rect_filled(inner, 2.0, bg);
                                if d == t {
                                    p.rect_stroke(inner, 2.0, Stroke::new(1.5, ACCENT), egui::StrokeKind::Inside);
                                }
                                if clickable && resp.hovered() {
                                    p.rect_stroke(inner, 2.0, Stroke::new(1.0, ACCENT_DARK), egui::StrokeKind::Inside);
                                }
                                let font = if active == 0 { FontId::proportional(14.0) } else { FontId::new(14.0, bold()) };
                                p.text(inner.center(), Align2::CENTER_CENTER, idx.to_string(), font, fg);
                                if only_cancelled {
                                    p.line_segment(
                                        [inner.left_bottom() + Vec2::new(8.0, -6.0), inner.right_bottom() + Vec2::new(-8.0, -6.0)],
                                        Stroke::new(2.0, DANGER),
                                    );
                                } else if any_series {
                                    p.circle_filled(inner.right_top() + Vec2::new(-5.0, 5.0), 2.5, ACCENT);
                                }
                                if !here.is_empty() && (active > 0 || st.show_cancelled) {
                                    let tip: Vec<String> = here
                                        .iter()
                                        .map(|o| {
                                            let ev = &self.data.events[o.event];
                                            let mut s = ev.name.clone();
                                            if !ev.genre.is_empty() {
                                                s += &format!(" ({})", ev.genre);
                                            }
                                            if !ev.venue.is_empty() {
                                                s += &format!(", {}", ev.venue);
                                            }
                                            if o.cancelled {
                                                s += " – fällt aus";
                                            }
                                            s
                                        })
                                        .collect();
                                    let resp = resp.on_hover_text(tip.join("; "));
                                    if resp.clicked() {
                                        clicked = Some((d, resp.rect.right_top()));
                                    }
                                }
                            }
                        });
                    }
                });
            }
        });
        if nav != 0 {
            let total = y0 * 12 + m0 as i32 - 1 + nav;
            self.cal = (total.div_euclid(12), total.rem_euclid(12) as u32 + 1);
            self.popup = None;
        }
        if let Some((d, pos)) = clicked {
            self.popup = Some(DayPopup { date: d, pos });
        }

        ui.add_space(12.0);
        if !st.hide_legend {
            ui.horizontal(|ui| {
                swatch(ui, free_bg);
                ui.label(format!("= {}", st.labelfree));
                ui.add_space(12.0);
                swatch(ui, booked_bg);
                ui.label(format!("= {}", st.labelbooked));
                ui.add_space(12.0);
                let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.0, ACCENT);
                ui.label("= Serientermin");
                if st.show_cancelled {
                    ui.add_space(12.0);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(18.0, 14.0), Sense::hover());
                    ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(2.0, DANGER));
                    ui.label("= fällt aus");
                }
            });
        }
        ui.add_space(6.0);
        if ui.button("Heute").clicked() {
            self.cal = (t.year(), t.month());
            self.popup = None;
        }

        if let Some(d) = self.popup.as_ref().map(|p| p.date) {
            if st.show_as_popup {
                self.day_popup_window(ui.ctx(), &all);
            } else {
                ui.add_space(10.0);
                egui::Frame::new().fill(booked_bg).inner_margin(Margin::same(12)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.day_details(ui, d, &all);
                });
            }
        }
    }

    fn day_popup_window(&mut self, ctx: &egui::Context, all: &[Occurrence]) {
        let Some(p) = &self.popup else { return };
        let (d, pos) = (p.date, p.pos);
        egui::Window::new(fmt_date(d))
            .id(egui::Id::new("daypopup"))
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .fixed_pos(pos + Vec2::new(4.0, 0.0))
            .constrain(true)
            .show(ctx, |ui| {
                ui.set_max_width(340.0);
                self.day_details(ui, d, all);
            });
    }

    fn day_details(&mut self, ui: &mut egui::Ui, d: NaiveDate, all: &[Occurrence]) {
        let st = self.data.settings.clone();
        let here: Vec<Occurrence> =
            all.iter().filter(|o| o.covers(d) && (st.show_cancelled || !o.cancelled)).cloned().collect();
        let mut action: Option<(usize, NaiveDate, bool)> = None;
        let mut copy_req: Option<usize> = None;
        let mut ical_occ = None;
        let lf = if st.show_as_popup { "\n" } else { " " };
        for (k, o) in here.iter().enumerate() {
            let ev = &self.data.events[o.event];
            if k > 0 {
                ui.separator();
            }
            ui.horizontal_wrapped(|ui| {
                let mut t = RichText::new(&ev.name).family(bold()).size(17.0).color(ACCENT_DARK);
                if o.cancelled {
                    t = t.strikethrough().color(MUTED);
                }
                ui.label(t);
                if o.cancelled {
                    badge(ui, "fällt aus", DANGER);
                }
            });
            ui.label(RichText::new(date_text(ev, o, lf)).color(TEXT));
            if o.is_series {
                ui.label(RichText::new(format!("🔁 {}", ev.recurrence.describe(ev.date_start))).italics().size(12.0).color(MUTED));
            }
            if !ev.venue.trim().is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{}:", st.venuelabel));
                    if ev.venuelink.trim().is_empty() {
                        ui.label(&ev.venue);
                    } else {
                        ui.hyperlink_to(&ev.venue, ev.venuelink.trim());
                    }
                });
            }
            if !ev.genre.trim().is_empty() {
                ui.label(format!("{}: {}", st.genrelabel, ev.genre));
            }
            if !ev.shortdescription.trim().is_empty() {
                ui.label(rich::layout(&ev.shortdescription, 14.0, TEXT, ACCENT_DARK, bold()));
            }
            // Details: the picture under the short description (8em = 112 px high), its caption below.
            if let Some((tex, ar)) = self.pic_of(ev) {
                ui.add_space(4.0);
                let avail = ui.available_width();
                show_pic(ui, tex, *ar, 112.0, avail);
            }
            if !ev.caption.trim().is_empty() {
                ui.label(RichText::new(&ev.caption).italics().size(12.0));
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if st.icaldl && ui.button("📅 iCalendar-Download").clicked() {
                    ical_occ = Some(o.clone());
                }
                if o.is_series {
                    let label = if o.cancelled { "↺ Findet wieder statt" } else { "⊘ Dieser Termin fällt aus" };
                    if ui.button(label).clicked() {
                        action = Some((o.event, o.start, false));
                    }
                }
                if ui.button("✏ Bearbeiten").clicked() {
                    action = Some((o.event, o.start, true));
                }
                if ui.button("⎘ Kopieren").on_hover_text("Diese Veranstaltung kopieren und die Kopie anpassen").clicked() {
                    copy_req = Some(o.event);
                }
            });
        }
        ui.add_space(6.0);
        if let Some(i) = copy_req {
            self.selected = Some(i);
            self.copy_event(i);
        }
        if ui.link("✕ Schließen").clicked() {
            self.popup = None;
        }
        if let Some(o) = ical_occ {
            self.export_ical_one(&o);
        }
        if let Some((i, day, edit)) = action {
            if edit {
                self.popup = None;
                self.open_edit(i);
            } else {
                self.toggle_cancel(i, day);
            }
        }
    }

    // ------------------------------------------------------------------ settings view

    fn settings_view(&mut self, ui: &mut egui::Ui) {
        let before = self.data.settings.clone();
        let st = &mut self.data.settings;
        section(ui, "Allgemein", |ui| {
            egui::Grid::new("s_general").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label("Überschrift:");
                ui.add(egui::TextEdit::singleline(&mut st.headline).desired_width(300.0));
                ui.end_row();
                ui.label("Text nach Überschrift:");
                ui.add(egui::TextEdit::multiline(&mut st.intro).desired_width(300.0).desired_rows(2));
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut st.hide_passed, "Vergangene Termine ausblenden");
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut st.icaldl, "iCalendar-Downloads");
                ui.end_row();
            });
        });
        section(ui, "Optionen Liste", |ui| {
            egui::Grid::new("s_list").num_columns(3).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label("");
                ui.checkbox(&mut st.show_filter, "Filter / Suche anzeigen");
                ui.end_row();
                ui.label("Hintergrundfarbe Filter:");
                color_field(ui, &mut st.filterbackgroundcolor);
                ui.end_row();
                ui.label("Hintergrundfarbe Tabellenreihen:");
                color_field(ui, &mut st.tablerowcolor);
                ui.end_row();
                ui.label("Linkfarbe (Ort, Links im Text):");
                color_field(ui, &mut st.linkcolor);
                info(ui, "Farbe der Links auf der Webseite und im Zeta-Producer-Baustein. Leer = Linkfarbe der Seite.");
                ui.end_row();
                ui.label("Abstand Tabellenreihen:");
                ui.add(egui::DragValue::new(&mut st.tablespacing).range(0..=60).suffix(" px"));
                ui.end_row();
                ui.label("Sortierung:");
                egui::ComboBox::from_id_salt("sort")
                    .selected_text(if st.sort_desc { "Absteigend" } else { "Aufsteigend" })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut st.sort_desc, false, "Aufsteigend");
                        ui.selectable_value(&mut st.sort_desc, true, "Absteigend");
                    });
                info(ui, "Veranstaltungen werden nach Datum sortiert. Bei \"Aufsteigend\", steht ein früheres Datum oben, bei \"Absteigend\" ist es umgekehrt.");
                ui.end_row();
                ui.label("Max. Veranstaltungen:");
                ui.add(egui::DragValue::new(&mut st.maxevents).range(0..=9999));
                info(ui, "Maximale Anzahl der in der Übersicht dargestellten Veranstaltungen. Null für \"ohne Limit\".");
                ui.end_row();
            });
        });
        section(ui, "Optionen Kalender", |ui| {
            egui::Grid::new("s_cal").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label("Monate zeigen:");
                ui.add(egui::DragValue::new(&mut st.num_months).range(1..=4));
                ui.end_row();
                ui.label("Textfarbe \"mit Veranstaltung\":");
                color_field(ui, &mut st.textcolorbooked);
                ui.end_row();
                ui.label("Linkfarbe \"mit Veranstaltung\":");
                color_field(ui, &mut st.linkcolorbooked);
                ui.end_row();
                ui.label("Hintergrundfarbe \"mit Veranstaltung\":");
                color_field(ui, &mut st.bgcolorbooked);
                ui.end_row();
                ui.label("Textfarbe \"frei\":");
                color_field(ui, &mut st.textcolorfree);
                ui.end_row();
                ui.label("Hintergrundfarbe \"frei\":");
                color_field(ui, &mut st.bgcolorfree);
                ui.end_row();
                ui.label("Bezeichnung für \"frei\":");
                ui.text_edit_singleline(&mut st.labelfree);
                ui.end_row();
                ui.label("Bezeichnung für \"mit Veranstaltung\":");
                ui.text_edit_singleline(&mut st.labelbooked);
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut st.show_as_popup, "Details als PopUp zeigen");
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut st.hide_legend, "Legende ausblenden");
                ui.end_row();
            });
        });
        section(ui, "Bezeichnungen", |ui| {
            egui::Grid::new("s_labels").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label("Bezeichnung für \"Ort\":");
                ui.text_edit_singleline(&mut st.venuelabel);
                ui.end_row();
                ui.label("Bezeichnung für \"Art\" / \"Genre\":");
                ui.text_edit_singleline(&mut st.genrelabel);
                ui.end_row();
                ui.label("Bezeichnung für \"Alle\" (Filtermenü):");
                ui.text_edit_singleline(&mut st.selecttext);
                ui.end_row();
            });
        });
        section(ui, "Serientermine (neu)", |ui| {
            egui::Grid::new("s_series").num_columns(3).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label("Serien ohne Ende anzeigen für:");
                ui.add(egui::DragValue::new(&mut st.horizon_months).range(1..=60).suffix(" Monate"));
                info(ui, "So weit im Voraus werden Serientermine ohne Enddatum in der Liste angezeigt.");
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut st.show_cancelled, "Ausgefallene Termine durchgestrichen anzeigen");
                ui.end_row();
            });
        });
        if self.data.settings != before {
            self.save();
        }
    }

    // ------------------------------------------------------------------ dialogs

    fn edit_window(&mut self, ctx: &egui::Context) {
        let Some(es) = self.edit.as_mut() else { return };
        let mut keep_open = true;
        let mut commit = false;
        let mut cancel = false;
        let title = if es.is_new { "Neue Veranstaltung" } else { "Veranstaltung bearbeiten" };
        egui::Window::new(title)
            .id(egui::Id::new("editwin"))
            .open(&mut keep_open)
            .collapsible(false)
            .resizable(true)
            .default_size([660.0, 720.0])
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height((ui.available_height() - 60.0).max(200.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        edit_fields(ui, es);
                        ui.add_space(10.0);
                        series_fields(ui, es);
                    });
                ui.separator();
                if let Some(e) = &es.error {
                    ui.label(RichText::new(e).color(DANGER));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Abbrechen").clicked() {
                        cancel = true;
                    }
                    let ok = egui::Button::new(RichText::new("    OK    ").color(Color32::WHITE)).fill(ACCENT);
                    if ui.add(ok).clicked() {
                        commit = true;
                    }
                });
            });
        if commit {
            if let Some(es) = self.edit.as_mut() {
                match validate(es) {
                    Ok(()) => {
                        let ev = es.ev.clone();
                        let is_new = es.is_new;
                        if is_new {
                            self.data.next_id = self.data.next_id.max(ev.id) + 1;
                            self.data.events.push(ev);
                            self.selected = Some(self.data.events.len() - 1);
                        } else if let Some(slot) = self.data.events.iter_mut().find(|e| e.id == ev.id) {
                            *slot = ev;
                        }
                        self.edit = None;
                        self.save();
                    }
                    Err(e) => es.error = Some(e),
                }
            }
        } else if cancel || !keep_open {
            self.edit = None;
        }
    }

    fn zp_window(&mut self, ctx: &egui::Context) {
        if !self.zp_open {
            return;
        }
        let mut open = true;
        let mut copy = false;
        let mut save = false;
        egui::Window::new("Termine in Zeta Producer anzeigen")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(560.0)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                ui.label("So erscheinen Ihre Termine (mit Serien und ausgefallenen Terminen) auf einer Seite Ihres Zeta-Producer-Projekts:");
                ui.add_space(6.0);
                let steps = [
                    "Unten die Darstellung wählen und auf „In die Zwischenablage kopieren“ klicken.",
                    "In Zeta Producer die Seite öffnen, auf der die Termine stehen sollen.",
                    "Einen neuen Baustein „Quelltext (HTML, PHP, JS…)“ einfügen.",
                    "In das Textfeld des Bausteins klicken, Strg+V drücken und mit OK speichern.",
                    "Vorschau ansehen und das Projekt wie gewohnt veröffentlichen.",
                ];
                for (i, s) in steps.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("{}.", i + 1)).family(bold()).color(ACCENT_DARK));
                        ui.label(*s);
                    });
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Vergangene Termine werden im Browser der Besucher automatisch ausgeblendet (wenn „Vergangene Termine ausblenden“ an ist), und der Kalender beginnt immer beim aktuellen Monat. Neue oder geänderte Termine erscheinen erst, wenn Sie den Baustein-Inhalt erneut einfügen und neu veröffentlichen.")
                        .size(12.0)
                        .color(MUTED),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label("Darstellung:");
                    for v in [zp::ZpView::Both, zp::ZpView::List, zp::ZpView::Calendar] {
                        ui.radio_value(&mut self.zp_view, v, v.label());
                    }
                });
                ui.add_space(4.0);
                let before = self.data.settings.clone();
                ui.horizontal(|ui| {
                    ui.label("Farbe der Tage mit Termin:");
                    color_field(ui, &mut self.data.settings.bgcolorbooked);
                    // Measured in the person's Zeta Producer calendar (attachments/picture-1.png).
                    if ui.button("Grün wie mein Zeta-Kalender").on_hover_text("#93B568").clicked() {
                        self.data.settings.bgcolorbooked = "#93B568".into();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Linkfarbe (Ort, Links im Text):");
                    color_field(ui, &mut self.data.settings.linkcolor);
                    if ui.button("Weiß").clicked() {
                        self.data.settings.linkcolor = "#FFFFFF".into();
                    }
                    ui.label(RichText::new("leer = Linkfarbe der Seite").size(12.0).color(MUTED));
                });
                ui.horizontal(|ui| {
                    ui.label("Schriftfarbe der Tage mit Termin:");
                    color_field(ui, &mut self.data.settings.textcolorbooked);
                    ui.label(RichText::new("leer = Textfarbe der Seite").size(12.0).color(MUTED));
                });
                if self.data.settings != before {
                    self.save();
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let b = egui::Button::new(RichText::new("📋  In die Zwischenablage kopieren").color(Color32::WHITE)).fill(ACCENT);
                    if ui.add(b).clicked() {
                        copy = true;
                    }
                    if ui.button("💾  Als Datei speichern …").clicked() {
                        save = true;
                    }
                });
            });
        if copy || save {
            let text = zp::snippet(&self.data, today(), self.zp_view);
            if copy {
                ctx.copy_text(text);
                self.status = "Kopiert – jetzt in Zeta Producer in den Baustein „Quelltext (HTML, PHP, JS…)“ einfügen.".into();
            } else if let Some(p) = rfd::FileDialog::new()
                .set_title("Baustein-Inhalt speichern")
                .set_file_name("veranstaltungen-zeta.html")
                .add_filter("HTML", &["html", "txt"])
                .save_file()
            {
                self.status = match std::fs::write(&p, text) {
                    Ok(_) => format!("Gespeichert: {}", p.display()),
                    Err(e) => format!("Speichern fehlgeschlagen: {e}"),
                };
            }
        }
        if !open {
            self.zp_open = false;
        }
    }

    fn about_window(&mut self, ctx: &egui::Context) {
        if !self.about_open {
            return;
        }
        let exe = std::env::current_exe().unwrap_or_default();
        let mut open = true;
        let mut action: Option<&'static str> = None;
        egui::Window::new("Info – ZP Kalender")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(560.0)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
                    egui::Image::new(&self.logo).paint_at(ui, r);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("ZP Kalender").family(bold()).size(20.0));
                        ui.label(RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION"))).color(MUTED));
                    });
                });
                ui.add_space(8.0);
                ui.label(RichText::new("Das Programm liegt hier:").family(bold()));
                ui.label(RichText::new(exe.display().to_string()).monospace().size(12.0));
                ui.add_space(6.0);
                ui.label(RichText::new("Ihre Termine und Einstellungen liegen hier:").family(bold()));
                ui.label(RichText::new(self.path.display().to_string()).monospace().size(12.0));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("📁  Programmordner öffnen").clicked() {
                        action = Some("folder");
                    }
                    if ui.button("🖥  Verknüpfung auf dem Desktop anlegen").clicked() {
                        action = Some("shortcut");
                    }
                    if ui.button("📁  Termin-Ordner öffnen").clicked() {
                        action = Some("data");
                    }
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Mit der Verknüpfung starten Sie ZP Kalender künftig per Doppelklick vom Desktop. Rechtsklick auf die Verknüpfung → „An Taskleiste anheften“ legt es zusätzlich in die Taskleiste.")
                        .size(12.0)
                        .color(MUTED),
                );
            });
        match action {
            Some("folder") => {
                let _ = std::process::Command::new("explorer").arg(format!("/select,{}", exe.display())).spawn();
            }
            Some("data") => {
                if let Some(dir) = self.path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                    let _ = std::process::Command::new("explorer").arg(dir).spawn();
                }
            }
            Some("shortcut") => {
                self.status = match make_desktop_shortcut(&exe) {
                    Ok(()) => "Verknüpfung „ZP Kalender“ auf dem Desktop angelegt.".into(),
                    Err(e) => format!("Verknüpfung konnte nicht angelegt werden: {e}"),
                };
            }
            _ => {}
        }
        if !open {
            self.about_open = false;
        }
    }

    fn calendar_windows(&mut self, ctx: &egui::Context) {
        if let Some(d) = self.cal_dialog.as_mut() {
            let mut decision: Option<bool> = None;
            let title = if d.rename { "Kalender umbenennen" } else { "Neuer Kalender" };
            egui::Window::new(title)
                .collapsible(false)
                .resizable(false)
                .pivot(Align2::CENTER_CENTER)
                .default_pos(ctx.content_rect().center())
                .show(ctx, |ui| {
                    ui.label("Name des Kalenders:");
                    let resp = ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(300.0).hint_text("z. B. Spieleabende 2027"));
                    resp.request_focus();
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        decision = Some(true);
                    }
                    if let Some(e) = &d.error {
                        ui.label(RichText::new(e).color(DANGER));
                    }
                    if !d.rename {
                        ui.label(RichText::new("Jeder Kalender hat eigene Termine und eigene Einstellungen der Übersicht.").size(12.0).color(MUTED));
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(RichText::new("    OK    ").color(Color32::WHITE)).fill(ACCENT)).clicked() {
                            decision = Some(true);
                        }
                        if ui.button("Abbrechen").clicked() {
                            decision = Some(false);
                        }
                    });
                });
            match decision {
                Some(true) => {
                    let name = d.name.trim().to_string();
                    let rename = d.rename;
                    let cur = self.store.current;
                    let taken = self
                        .store
                        .calendars
                        .iter()
                        .enumerate()
                        .any(|(i, c)| c.name.eq_ignore_ascii_case(&name) && !(rename && i == cur));
                    if name.is_empty() {
                        d.error = Some("Bitte geben Sie einen Namen ein.".into());
                    } else if taken {
                        d.error = Some("Einen Kalender mit diesem Namen gibt es schon.".into());
                    } else {
                        self.cal_dialog = None;
                        if rename {
                            self.rename_calendar(&name);
                        } else {
                            self.new_calendar(&name);
                        }
                    }
                }
                Some(false) => self.cal_dialog = None,
                None => {}
            }
        }
        if self.confirm_cal_delete {
            let name = self.current_name();
            let n = self.data.events.len();
            let mut decision = None;
            egui::Window::new("Kalender löschen")
                .collapsible(false)
                .resizable(false)
                .pivot(Align2::CENTER_CENTER)
                .default_pos(ctx.content_rect().center())
                .show(ctx, |ui| {
                    ui.label(format!("Möchten Sie den Kalender „{name}“ wirklich löschen?"));
                    ui.label(RichText::new(format!("Dabei werden auch seine {n} Veranstaltungen gelöscht.")).color(MUTED));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(RichText::new("Löschen").color(Color32::WHITE)).fill(DANGER)).clicked() {
                            decision = Some(true);
                        }
                        if ui.button("Abbrechen").clicked() {
                            decision = Some(false);
                        }
                    });
                });
            match decision {
                Some(true) => {
                    self.confirm_cal_delete = false;
                    self.delete_calendar();
                }
                Some(false) => self.confirm_cal_delete = false,
                None => {}
            }
        }
    }

    /// Shown instead of list/calendar while no calendar exists.
    fn welcome(&mut self, ui: &mut egui::Ui) {
        ui.add_space(60.0);
        ui.vertical_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(96.0), Sense::hover());
            egui::Image::new(&self.logo).paint_at(ui, r);
            ui.add_space(10.0);
            ui.label(RichText::new("Willkommen bei ZP Kalender").family(bold()).size(24.0).color(TEXT));
            ui.add_space(4.0);
            ui.label(RichText::new("Es gibt noch keinen Kalender. Legen Sie den ersten an – zum Beispiel einen für jeden Verein oder jede Website.").color(MUTED));
            ui.add_space(16.0);
            let b = egui::Button::new(RichText::new("➕  Ersten Kalender anlegen").size(16.0).color(Color32::WHITE))
                .fill(ACCENT)
                .min_size(Vec2::new(240.0, 40.0));
            if ui.add(b).clicked() {
                self.cal_dialog = Some(CalDialog { rename: false, name: String::new(), error: None });
            }
        });
    }

    fn delete_window(&mut self, ctx: &egui::Context) {
        let Some(i) = self.confirm_delete else { return };
        let Some(ev) = self.data.events.get(i) else {
            self.confirm_delete = None;
            return;
        };
        let name = ev.name.clone();
        let series = ev.recurrence.is_series();
        let mut decision = None;
        egui::Window::new("Löschen")
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                ui.label(format!("Möchten Sie die Veranstaltung „{}“ wirklich löschen?", name));
                if series {
                    ui.label(
                        RichText::new("Alle Termine dieser Serie werden gelöscht. Um nur einen einzelnen Termin zu streichen, lassen Sie ihn stattdessen ausfallen.")
                            .color(MUTED),
                    );
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new("Löschen").color(Color32::WHITE)).fill(DANGER)).clicked() {
                        decision = Some(true);
                    }
                    if ui.button("Abbrechen").clicked() {
                        decision = Some(false);
                    }
                });
            });
        match decision {
            Some(true) => {
                self.data.events.remove(i);
                self.selected = if self.data.events.is_empty() { None } else { Some(i.min(self.data.events.len() - 1)) };
                self.confirm_delete = None;
                self.popup = None;
                self.status = format!("„{}“ gelöscht.", name);
                self.save();
            }
            Some(false) => self.confirm_delete = None,
            None => {}
        }
    }
}

fn validate(es: &mut EditState) -> Result<(), String> {
    if es.ev.name.trim().is_empty() {
        return Err("Bitte geben Sie eine Überschrift ein.".into());
    }
    let ds = parse_date(&es.ds)
        .ok_or("Bitte geben Sie im Feld \"Datum Start\" ein Datum im Format TT.MM.JJJJ oder TT/MM/JJJJ ein.")?;
    if !valid_time(&es.ev.start) {
        return Err("Lassen Sie das Feld \"Uhrzeit Start\" leer oder geben Sie eine Uhrzeit im Format HH:MM ein.".into());
    }
    let de = if es.de.trim().is_empty() {
        None
    } else {
        Some(parse_date(&es.de).ok_or(
            "Lassen Sie das Feld \"Datum Ende\" leer oder geben Sie ein Datum im Format TT.MM.JJJJ oder TT/MM/JJJJ ein.",
        )?)
    };
    if !valid_time(&es.ev.endt) {
        return Err("Lassen Sie das Feld \"Uhrzeit Ende\" leer oder geben Sie eine Uhrzeit im Format HH:MM ein.".into());
    }
    if let Some(e) = de {
        if e < ds {
            return Err("\"Datum Ende\" liegt vor \"Datum Start\".".into());
        }
    }
    let r = &mut es.ev.recurrence;
    if r.is_series() && r.end_mode == EndMode::Until {
        let u = parse_date(&es.until).ok_or("Bitte geben Sie bei \"Ende am\" ein Datum im Format TT.MM.JJJJ ein.")?;
        if u < ds {
            return Err("Das Ende der Serie liegt vor \"Datum Start\".".into());
        }
        r.until = Some(u);
    }
    r.interval = r.interval.max(1);
    r.count = r.count.max(1);
    // "Anzeigen ab/bis" – doIsActive (token 0x06000df2) refuses a begin after the end.
    let opt_date = |s: &str, what: &str| -> Result<Option<NaiveDate>, String> {
        if s.trim().is_empty() {
            Ok(None)
        } else {
            parse_date(s)
                .map(Some)
                .ok_or(format!("Lassen Sie das Feld \"{what}\" leer oder geben Sie ein Datum im Format TT.MM.JJJJ ein."))
        }
    };
    let sf = opt_date(&es.show_from, "Anzeigen ab")?;
    let su = opt_date(&es.show_until, "Anzeigen bis")?;
    if let (Some(b), Some(e)) = (sf, su) {
        if b > e {
            return Err("\"Anzeigen ab\" muss vor oder gleich \"Anzeigen bis\" sein.".into());
        }
    }
    es.ev.show_from = sf;
    es.ev.show_until = su;
    es.ev.date_start = ds;
    es.ev.date_end = de;
    es.ev.start = es.ev.start.trim().to_string();
    es.ev.endt = es.ev.endt.trim().to_string();
    Ok(())
}

fn edit_fields(ui: &mut egui::Ui, es: &mut EditState) {
    egui::Grid::new("edit_grid").num_columns(3).spacing([10.0, 7.0]).min_col_width(120.0).show(ui, |ui| {
        ui.label("Überschrift:");
        ui.add(egui::TextEdit::singleline(&mut es.ev.name).desired_width(380.0));
        ui.end_row();
        ui.label("Datum Start:");
        date_input(ui, &mut es.ds);
        ui.end_row();
        ui.label("Uhrzeit Start:");
        ui.add(egui::TextEdit::singleline(&mut es.ev.start).desired_width(110.0).hint_text("HH:MM"));
        ui.end_row();
        ui.label("Datum Ende:");
        date_input(ui, &mut es.de);
        ui.end_row();
        ui.label("Uhrzeit Ende:");
        ui.add(egui::TextEdit::singleline(&mut es.ev.endt).desired_width(110.0).hint_text("HH:MM"));
        ui.end_row();
        ui.label("Ort:");
        ui.add(egui::TextEdit::singleline(&mut es.ev.venue).desired_width(200.0));
        ui.end_row();
        ui.label("Link zu Ort:");
        ui.add(egui::TextEdit::singleline(&mut es.ev.venuelink).desired_width(200.0).hint_text("https://…"));
        ui.end_row();
        ui.label("Art / Genre:");
        ui.add(egui::TextEdit::singleline(&mut es.ev.genre).desired_width(110.0));
        info(ui, "Zum Beispiel: Pop, Rock, Theater oder Konzert.");
        ui.end_row();
        ui.label("Bild:");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut es.ev.image).desired_width(260.0).hint_text("(kein Bild)"));
            if ui.button("Auswählen …").clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("Bilder", &["png", "jpg", "jpeg", "gif", "webp"]).pick_file() {
                    es.ev.image = p.display().to_string();
                }
            }
        });
        ui.end_row();
        ui.label("Bildunterschrift:");
        ui.add(egui::TextEdit::singleline(&mut es.ev.caption).desired_width(380.0));
        ui.end_row();
        ui.label("Kurzbeschreibung:");
        rich_field(ui, "shortdesc_edit", &mut es.ev.shortdescription, 4);
        info(ui, "Die Kurzbeschreibung wird in der Veranstaltungsübersicht angezeigt.");
        ui.end_row();
        ui.label("Beschreibung:");
        ui.add(egui::TextEdit::multiline(&mut es.ev.description).desired_width(380.0).desired_rows(5));
        info(ui, "Geben Sie hier eine Beschreibung der Veranstaltung ein.");
        ui.end_row();
        ui.label("Sichtbarkeit:");
        ui.checkbox(&mut es.ev.active, "Aktiv (in der Übersicht zeigen)");
        ui.end_row();
        ui.label("Anzeigen ab:");
        date_input(ui, &mut es.show_from);
        info(ui, "Leer lassen = sofort. Die Veranstaltung erscheint ab diesem Tag in der Übersicht.");
        ui.end_row();
        ui.label("Anzeigen bis:");
        date_input(ui, &mut es.show_until);
        info(ui, "Leer lassen = unbegrenzt. Die Veranstaltung erscheint bis einschließlich diesem Tag.");
        ui.end_row();
        let shown = model::is_shown(es.ev.active, parse_date(&es.show_from), parse_date(&es.show_until), today());
        ui.label("");
        ui.label(
            RichText::new(if shown { "✔ Wird heute in der Übersicht gezeigt." } else { "⊘ Wird heute nicht in der Übersicht gezeigt." })
                .size(12.0)
                .color(if shown { ACCENT_DARK } else { DANGER }),
        );
        ui.end_row();
    });
}

fn series_fields(ui: &mut egui::Ui, es: &mut EditState) {
    let start = parse_date(&es.ds).unwrap_or(es.ev.date_start);
    egui::Frame::new()
        .fill(Color32::from_rgb(0xf0, 0xf5, 0xfb))
        .stroke(Stroke::new(1.0, Color32::from_rgb(0xc8, 0xd9, 0xee)))
        .corner_radius(6)
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("🔁 Wiederholung (Serientermin)").family(bold()).size(15.0).color(ACCENT_DARK));
            ui.add_space(6.0);
            let r = &mut es.ev.recurrence;
            egui::Grid::new("series_grid").num_columns(2).spacing([10.0, 8.0]).min_col_width(120.0).show(ui, |ui| {
                ui.label("Wiederholen:");
                // "Alle zwei Wochen" is a ready-made choice: weekly with an interval of 2.
                let biweekly = r.freq == Freq::Weekly && r.interval == 2;
                let current = if biweekly { "Alle zwei Wochen (14-täglich)" } else { r.freq.label() };
                egui::ComboBox::from_id_salt("freq").selected_text(current).width(220.0).show_ui(ui, |ui| {
                    for f in [Freq::None, Freq::Daily, Freq::Weekly] {
                        let sel = r.freq == f && !(f == Freq::Weekly && biweekly);
                        if ui.selectable_label(sel, f.label()).clicked() {
                            r.freq = f;
                            if f == Freq::Weekly && r.interval == 2 {
                                r.interval = 1;
                            }
                        }
                    }
                    if ui.selectable_label(biweekly, "Alle zwei Wochen (14-täglich)").clicked() {
                        r.freq = Freq::Weekly;
                        r.interval = 2;
                    }
                    for f in [Freq::Monthly, Freq::Yearly] {
                        if ui.selectable_label(r.freq == f, f.label()).clicked() {
                            r.freq = f;
                        }
                    }
                });
                ui.end_row();
                if r.is_series() {
                    ui.label("Alle:");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut r.interval).range(1..=99));
                        ui.label(r.freq.unit(r.interval));
                    });
                    ui.end_row();
                    if r.freq == Freq::Weekly {
                        ui.label("Am:");
                        ui.horizontal(|ui| {
                            if !r.weekdays.iter().any(|b| *b) {
                                r.weekdays = r.effective_weekdays(start);
                            }
                            for (i, wd) in WEEKDAYS_SHORT.iter().enumerate() {
                                ui.toggle_value(&mut r.weekdays[i], *wd);
                            }
                        });
                        ui.end_row();
                    }
                    if r.freq == Freq::Monthly {
                        ui.label("Am:");
                        ui.vertical(|ui| {
                            ui.radio_value(&mut r.monthly_mode, MonthlyMode::DayOfMonth, format!("{}. Tag des Monats", start.day()));
                            ui.radio_value(&mut r.monthly_mode, MonthlyMode::NthWeekday, format!("{} des Monats", nth_weekday_label(start)));
                        });
                        ui.end_row();
                    }
                    ui.label("Ende:");
                    ui.vertical(|ui| {
                        ui.radio_value(&mut r.end_mode, EndMode::Never, "Nie");
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut r.end_mode, EndMode::Until, "Am");
                            ui.add_enabled(
                                r.end_mode == EndMode::Until,
                                egui::TextEdit::singleline(&mut es.until).desired_width(110.0).hint_text("TT.MM.JJJJ"),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut r.end_mode, EndMode::Count, "Nach");
                            ui.add_enabled(r.end_mode == EndMode::Count, egui::DragValue::new(&mut r.count).range(1..=999));
                            ui.label("Terminen");
                        });
                    });
                    ui.end_row();
                }
            });
            if !r.is_series() {
                ui.label(
                    RichText::new("Wählen Sie eine Wiederholung, um aus dieser Veranstaltung eine Serie zu machen. Einzelne Termine der Serie können Sie danach ausfallen lassen.")
                        .color(MUTED)
                        .size(12.0),
                );
                return;
            }
            if r.end_mode == EndMode::Until {
                r.until = parse_date(&es.until);
            }
            ui.add_space(4.0);
            ui.label(RichText::new(r.describe(start)).italics().color(ACCENT_DARK));
            ui.add_space(8.0);
            ui.label(RichText::new("Termine der Serie").family(bold()));
            ui.label(RichText::new("Haken entfernen = dieser einzelne Termin fällt aus.").size(12.0).color(MUTED));
            let t = today();
            let horizon = t.max(start) + Duration::days(366 * 5);
            let dates = r.dates(start, horizon);
            let page = 16;
            let from = *es
                .preview_from
                .get_or_insert_with(|| dates.iter().position(|d| *d >= t).unwrap_or(0).saturating_sub(2));
            let from = from.min(dates.len().saturating_sub(1));
            let mut toggle = None;
            egui::Grid::new("occ_grid").num_columns(4).spacing([18.0, 4.0]).show(ui, |ui| {
                for (k, d) in dates.iter().skip(from).take(page).enumerate() {
                    let mut on = !r.is_excluded(*d);
                    let wd = WEEKDAYS_SHORT[d.weekday().num_days_from_monday() as usize];
                    let mut text = RichText::new(format!("{}, {}", wd, fmt_date(*d)));
                    if !on {
                        text = text.strikethrough().color(DANGER);
                    } else if *d < t {
                        text = text.color(MUTED);
                    }
                    if ui.checkbox(&mut on, text).changed() {
                        toggle = Some(*d);
                    }
                    if k % 4 == 3 {
                        ui.end_row();
                    }
                }
            });
            if let Some(d) = toggle {
                r.toggle_exception(d);
            }
            ui.horizontal(|ui| {
                if ui.add_enabled(from > 0, egui::Button::new("◀ Frühere")).clicked() {
                    es.preview_from = Some(from.saturating_sub(page));
                }
                if ui.add_enabled(from + page < dates.len(), egui::Button::new("Spätere ▶")).clicked() {
                    es.preview_from = Some(from + page);
                }
                let note = if r.end_mode == EndMode::Never { " in den nächsten 5 Jahren" } else { "" };
                ui.label(RichText::new(format!("{} Termine{}", dates.len(), note)).size(12.0).color(MUTED));
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Termin ausfallen lassen am:");
                ui.add(egui::TextEdit::singleline(&mut es.new_exc).desired_width(100.0).hint_text("TT.MM.JJJJ"));
                if ui.button("Hinzufügen").clicked() {
                    match parse_date(&es.new_exc) {
                        Some(d) if dates.contains(&d) => {
                            if !r.is_excluded(d) {
                                r.toggle_exception(d);
                            }
                            es.new_exc.clear();
                            es.error = None;
                        }
                        Some(d) => es.error = Some(format!("Am {} gibt es keinen Termin dieser Serie.", fmt_date(d))),
                        None => es.error = Some("Bitte geben Sie das Datum im Format TT.MM.JJJJ ein.".into()),
                    }
                }
            });
            if !r.exceptions.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new("Ausgefallene Termine (klicken = findet wieder statt):").family(bold()));
                let mut remove = None;
                ui.horizontal_wrapped(|ui| {
                    for d in &r.exceptions {
                        let wd = WEEKDAYS_SHORT[d.weekday().num_days_from_monday() as usize];
                        if ui.button(format!("{}, {}  ✕", wd, fmt_date(*d))).on_hover_text("Termin findet wieder statt").clicked() {
                            remove = Some(*d);
                        }
                    }
                });
                if let Some(d) = remove {
                    r.toggle_exception(d);
                }
            }
        });
}

// ---------------------------------------------------------------------- small widgets

fn ribbon_button(ui: &mut egui::Ui, icon: &str, label: &str) -> egui::Response {
    let b = egui::Button::new(RichText::new(format!("{icon}  {label}")).size(13.5).color(TEXT))
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::NONE)
        .min_size(Vec2::new(0.0, 32.0));
    ui.add(b)
}

fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new().fill(color).corner_radius(3).inner_margin(Margin::symmetric(6, 1)).show(ui, |ui| {
        ui.label(RichText::new(text).size(11.5).color(Color32::WHITE));
    });
}

fn swatch(ui: &mut egui::Ui, c: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
    ui.painter().rect_filled(r, 2.0, c);
    ui.painter().rect_stroke(r, 2.0, Stroke::new(1.0, Color32::from_gray(190)), egui::StrokeKind::Inside);
}

fn info(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new("ⓘ").color(ACCENT)).on_hover_text(text);
}

/// Put a "ZP Kalender" shortcut to this program on the Windows desktop (via Windows' own shortcut maker).
fn make_desktop_shortcut(exe: &std::path::Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let q = |s: String| s.replace('\'', "''");
        let target = q(exe.display().to_string());
        let dir = q(exe.parent().map(|p| p.display().to_string()).unwrap_or_default());
        let script = format!(
            "$s=(New-Object -ComObject WScript.Shell).CreateShortcut([Environment]::GetFolderPath('Desktop')+'\\ZP Kalender.lnk');\
             $s.TargetPath='{target}';$s.WorkingDirectory='{dir}';$s.IconLocation='{target},0';$s.Description='ZP Kalender';$s.Save()"
        );
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .creation_flags(0x0800_0000) // no console window
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        Err("nur unter Windows".into())
    }
}

/// Before an old-format file is turned into the new format, keep a copy of it beside it
/// ("veranstaltungen-sicherung-JJJJMMTT-HHMMSS.json"). Returns the copy's path.
fn backup_file(path: &std::path::Path) -> Option<PathBuf> {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let target = path.with_file_name(format!("veranstaltungen-sicherung-{stamp}.json"));
    std::fs::copy(path, &target).ok().map(|_| target)
}

/// True when the saved text is in the format from before calendars existed.
fn is_old_format(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text)
        .map(|v| v.get("calendars").is_none() && v.get("events").is_some())
        .unwrap_or(false)
}

/// Turn an old calendar file into the program's file with one calendar called `name`
/// (backup first). Used once for the person's existing file: --convert-old <file> --name <name>.
fn convert_old(src: &std::path::Path, name: &str) -> Result<String, String> {
    let text = std::fs::read_to_string(src).map_err(|e| format!("Datei nicht lesbar: {e}"))?;
    if !is_old_format(&text) {
        return Err("Die Datei ist nicht im alten Format.".into());
    }
    let backup = backup_file(src).ok_or("Sicherungskopie konnte nicht angelegt werden.")?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let data: Data = serde_json::from_value(v).map_err(|e| e.to_string())?;
    let n = data.events.len();
    let store = model::Store {
        version: 2,
        calendars: vec![model::Calendar { name: name.to_string(), data }],
        current: 0,
    };
    let out = serde_json::to_string_pretty(&store).map_err(|e| e.to_string())?;
    let target = data_path();
    if let Some(dir) = target.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(&target, out).map_err(|e| format!("Speichern fehlgeschlagen: {e}"))?;
    Ok(format!("{n} Termine als Kalender „{name}“ übernommen; Sicherung: {}", backup.display()))
}

/// A name usable as a file name (characters Windows refuses become "_"); `fallback` when empty.
fn safe_file_name(name: &str, fallback: &str) -> String {
    let n: String = name.trim().chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).collect();
    if n.is_empty() { fallback.to_string() } else { n }
}

/// Byte offset of the n-th character.
fn byte_at(s: &str, chars: usize) -> usize {
    s.char_indices().nth(chars).map(|(b, _)| b).unwrap_or(s.len())
}

/// A multi-line text field with a small formatting bar (bold, italic, underline, link, list).
/// The marked text gets wrapped in simple tags that the overview, the web page and the
/// Zeta Producer block show as formatting; line breaks are kept as typed.
fn rich_field(ui: &mut egui::Ui, id_salt: &str, text: &mut String, rows: usize) {
    let id = ui.make_persistent_id(id_salt);
    ui.vertical(|ui| {
        let sel = egui::text_edit::TextEditState::load(ui.ctx(), id)
            .and_then(|s| s.cursor.char_range())
            .map(|r| {
                let (a, b) = (r.primary.index.0, r.secondary.index.0);
                (a.min(b), a.max(b))
            });
        let mut wrap: Option<(&str, &str)> = None;
        let mut list = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if ui.small_button(RichText::new(" F ").family(bold())).on_hover_text("Fett: Text markieren, dann klicken").clicked() {
                wrap = Some(("<b>", "</b>"));
            }
            if ui.small_button(RichText::new(" K ").italics()).on_hover_text("Kursiv").clicked() {
                wrap = Some(("<i>", "</i>"));
            }
            if ui.small_button(RichText::new(" U ").underline()).on_hover_text("Unterstrichen").clicked() {
                wrap = Some(("<u>", "</u>"));
            }
            if ui.small_button("🔗 Link").on_hover_text("Markierten Text verlinken – danach die Adresse nach href= eintragen").clicked() {
                wrap = Some(("<a href=\"https://\">", "</a>"));
            }
            if ui.small_button("• Liste").on_hover_text("Markierte Zeilen (oder alle) als Aufzählung").clicked() {
                list = true;
            }
            ui.label(RichText::new("Zeilenumbrüche bleiben erhalten").size(11.5).color(MUTED));
        });
        let (from, to) = sel.unwrap_or((text.chars().count(), text.chars().count()));
        let (fb, tb) = (byte_at(text, from), byte_at(text, to));
        if let Some((open, close)) = wrap {
            text.insert_str(tb, close);
            text.insert_str(fb, open);
        } else if list {
            let (fb, tb) = if fb == tb { (0, text.len()) } else { (fb, tb) };
            let items: Vec<String> =
                text[fb..tb].lines().filter(|l| !l.trim().is_empty()).map(|l| format!("<li>{}</li>", l.trim())).collect();
            if !items.is_empty() {
                let block = format!("<ul>\n{}\n</ul>", items.join("\n"));
                text.replace_range(fb..tb, &block);
            }
        }
        ui.add(egui::TextEdit::multiline(text).id(id).desired_width(380.0).desired_rows(rows));
        if text.contains('<') {
            egui::Frame::new()
                .fill(Color32::from_rgb(0xf6, 0xf7, 0xf9))
                .inner_margin(Margin::same(6))
                .corner_radius(4)
                .show(ui, |ui| {
                    ui.set_width(380.0);
                    ui.label(RichText::new("Vorschau:").size(11.5).color(MUTED));
                    ui.label(rich::layout(text, 13.5, TEXT, ACCENT_DARK, bold()));
                });
        }
    });
}

/// Height of the short description when laid out `width` wide (at least 32 px; 42 px without text).
fn desc_height(ui: &egui::Ui, text: &str, width: f32) -> f32 {
    if text.trim().is_empty() {
        return 42.0;
    }
    let mut job = rich::layout(text, 14.0, TEXT, ACCENT_DARK, bold());
    job.wrap.max_width = width.max(80.0);
    ui.painter().layout_job(job).size().y.max(32.0)
}

/// The event's picture, `h` high with its own shape, never wider than `max_w` (then lower).
fn show_pic(ui: &mut egui::Ui, tex: &egui::TextureHandle, ar: f32, h: f32, max_w: f32) {
    let mut size = Vec2::new(h * ar, h);
    if size.x > max_w {
        size = Vec2::new(max_w, max_w / ar.max(0.01));
    }
    ui.add(egui::Image::new(tex).fit_to_exact_size(size).corner_radius(2));
}

fn date_input(ui: &mut egui::Ui, s: &mut String) {
    ui.horizontal(|ui| {
        let ok = s.trim().is_empty() || parse_date(s).is_some();
        let mut te = egui::TextEdit::singleline(s).desired_width(110.0).hint_text("TT.MM.JJJJ");
        if !ok {
            te = te.text_color(DANGER);
        }
        ui.add(te);
        if let Some(d) = parse_date(s) {
            let wd = model::WEEKDAYS_LONG[d.weekday().num_days_from_monday() as usize];
            ui.label(RichText::new(wd).size(12.0).color(MUTED));
        }
        if ui.small_button("Heute").clicked() {
            *s = fmt_date(today());
        }
    });
}

fn color_field(ui: &mut egui::Ui, s: &mut String) {
    ui.horizontal(|ui| {
        let mut c = hex(s).unwrap_or(Color32::TRANSPARENT);
        if egui::color_picker::color_edit_button_srgba(ui, &mut c, egui::color_picker::Alpha::OnlyBlend).changed() {
            *s = to_hex(c);
        }
        ui.add(egui::TextEdit::singleline(s).desired_width(100.0).hint_text("(Standard)"));
    });
}

fn filter_combo(ui: &mut egui::Ui, id: &str, label: &str, all: &str, value: &mut String, items: &[String]) {
    if items.is_empty() && value.is_empty() {
        return;
    }
    ui.vertical(|ui| {
        let italic = items.len() < 2;
        ui.label(if italic { RichText::new(label).italics() } else { RichText::new(label) });
        let shown = if value.is_empty() { all.to_string() } else { value.clone() };
        egui::ComboBox::from_id_salt(id).selected_text(shown).width(126.0).show_ui(ui, |ui| {
            ui.selectable_value(value, String::new(), all);
            for it in items {
                ui.selectable_value(value, it.clone(), it);
            }
        });
    });
}

fn filter_date(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.vertical(|ui| {
        ui.label(label);
        let ok = value.trim().is_empty() || parse_date(value).is_some();
        let mut te = egui::TextEdit::singleline(value).desired_width(126.0).hint_text("TT.MM.JJJJ");
        if !ok {
            te = te.text_color(DANGER);
        }
        ui.add(te);
    });
}

fn section(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1.0, Color32::from_rgb(0xde, 0xe2, 0xe6)))
        .corner_radius(6)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).family(bold()).size(15.0).color(ACCENT_DARK));
            ui.add_space(6.0);
            add(ui);
        });
    ui.add_space(10.0);
}

fn tab_button(ui: &mut egui::Ui, current: &mut Tab, tab: Tab, label: &str) {
    let selected = *current == tab;
    let text = RichText::new(label)
        .size(14.0)
        .family(if selected { bold() } else { FontFamily::Proportional })
        .color(if selected { ACCENT_DARK } else { TEXT });
    let resp = ui.add(egui::Button::new(text).fill(Color32::TRANSPARENT).stroke(Stroke::NONE).min_size(Vec2::new(90.0, 32.0)));
    if selected {
        let r = resp.rect;
        ui.painter().line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(3.0, ACCENT));
    }
    if resp.clicked() {
        *current = tab;
    }
}

fn setup_style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut bold_list = Vec::new();
    if let Ok(bytes) = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
        fonts.font_data.insert("segoe".into(), Arc::new(egui::FontData::from_owned(bytes)));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "segoe".into());
    }
    if let Ok(bytes) = std::fs::read("C:\\Windows\\Fonts\\segoeuib.ttf") {
        fonts.font_data.insert("segoe-bold".into(), Arc::new(egui::FontData::from_owned(bytes)));
        bold_list.push("segoe-bold".to_string());
    }
    if let Ok(bytes) = std::fs::read("C:\\Windows\\Fonts\\seguisym.ttf") {
        fonts.font_data.insert("segoe-sym".into(), Arc::new(egui::FontData::from_owned(bytes)));
        fonts.families.entry(FontFamily::Proportional).or_default().push("segoe-sym".into());
    }
    let prop = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    bold_list.extend(prop);
    fonts.families.insert(bold(), bold_list);
    ctx.set_fonts(fonts);

    ctx.global_style_mut(|style| {
        style.visuals = egui::Visuals::light();
        style.visuals.panel_fill = Color32::WHITE;
        style.visuals.window_fill = Color32::WHITE;
        style.visuals.selection.bg_fill = Color32::from_rgb(0xbf, 0xd7, 0xf2);
        style.visuals.hyperlink_color = ACCENT_DARK;
        style.visuals.widgets.noninteractive.fg_stroke.color = TEXT;
        style.visuals.widgets.inactive.fg_stroke.color = TEXT;
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(10.0, 4.0);
        for (ts, id) in style.text_styles.iter_mut() {
            match ts {
                egui::TextStyle::Body | egui::TextStyle::Button => id.size = 14.0,
                egui::TextStyle::Small => id.size = 12.0,
                egui::TextStyle::Heading => id.size = 22.0,
                _ => {}
            }
        }
    });
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.frames += 1;
        if let Some(path) = self.shot.clone() {
            ctx.request_repaint();
            if self.frames >= 120 && !self.shot_requested {
                self.shot_requested = true;
                let done = self.shot_done.clone();
                ctx.request_screenshot(move |img| {
                    let (w, h) = (img.size[0] as u32, img.size[1] as u32);
                    let mut buf = Vec::with_capacity((w * h * 4) as usize);
                    for p in &img.pixels {
                        buf.extend_from_slice(&[p.r(), p.g(), p.b(), 255]);
                    }
                    if let Some(dir) = path.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    let _ = image::save_buffer(&path, &buf, w, h, image::ColorType::Rgba8);
                    done.store(true, Ordering::SeqCst);
                });
            }
            if self.shot_done.load(Ordering::SeqCst) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.popup = None;
        }
        self.ensure_pics(&ctx);

        egui::Panel::top("header")
            .frame(egui::Frame::new().fill(ACCENT).inner_margin(Margin::symmetric(10, 8)))
            .show(ui, |ui| self.toolbar(ui));
        egui::Panel::top("ribbon")
            .frame(
                egui::Frame::new()
                    .fill(PANEL_BG)
                    .inner_margin(Margin::symmetric(8, 4))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(0xde, 0xe2, 0xe6))),
            )
            .show(ui, |ui| self.ribbon(ui));
        egui::Panel::bottom("status")
            .frame(egui::Frame::new().fill(PANEL_BG).inner_margin(Margin::symmetric(10, 4)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let occ = view::visible_occurrences(&self.data, today());
                    let series = self.data.events.iter().filter(|e| e.recurrence.is_series()).count();
                    let cancelled: usize = self.data.events.iter().map(|e| e.recurrence.exceptions.len()).sum();
                    ui.label(
                        RichText::new(format!(
                            "{} Veranstaltungen · davon {} Serien · {} Termine in der Übersicht · {} ausgefallen",
                            self.data.events.len(),
                            series,
                            occ.len(),
                            cancelled
                        ))
                        .size(12.0)
                        .color(MUTED),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(&self.status).size(12.0).color(MUTED));
                    });
                });
            });
        egui::Panel::left("events")
            .resizable(true)
            .default_size(300.0)
            .frame(
                egui::Frame::new()
                    .fill(PANEL_BG)
                    .inner_margin(Margin::symmetric(10, 6))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(0xde, 0xe2, 0xe6))),
            )
            .show(ui, |ui| self.side_panel(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(Margin::symmetric(24, 12)))
            .show(ui, |ui| {
                if !self.has_cal() {
                    self.welcome(ui);
                    return;
                }
                ui.horizontal(|ui| {
                    tab_button(ui, &mut self.tab, Tab::List, "☰  Liste");
                    tab_button(ui, &mut self.tab, Tab::Calendar, "📅  Kalender");
                    tab_button(ui, &mut self.tab, Tab::Settings, "⚙  Einstellungen der Übersicht");
                });
                ui.separator();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let w = ui.available_width().min(980.0);
                    ui.set_max_width(w);
                    if self.tab != Tab::Settings {
                        let st = &self.data.settings;
                        ui.add_space(6.0);
                        ui.label(RichText::new(&st.headline).family(bold()).size(24.0).color(TEXT));
                        if !st.intro.trim().is_empty() {
                            ui.label(RichText::new(&st.intro).color(TEXT));
                        }
                        ui.add_space(8.0);
                    }
                    match self.tab {
                        Tab::List => self.list_view(ui),
                        Tab::Calendar => self.calendar_view(ui),
                        Tab::Settings => self.settings_view(ui),
                    }
                    ui.add_space(20.0);
                });
            });

        self.edit_window(&ctx);
        self.delete_window(&ctx);
        self.zp_window(&ctx);
        self.about_window(&ctx);
        self.calendar_windows(&ctx);
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let shot = arg("--screenshot").map(PathBuf::from);
    // Optional start view (also handy for checking pictures): --tab liste|kalender|einstellungen, --edit <n>.
    let start_tab = match arg("--tab").as_deref() {
        Some("kalender") | Some("calendar") => Tab::Calendar,
        Some("einstellungen") | Some("settings") => Tab::Settings,
        _ => Tab::List,
    };
    let start_edit: Option<usize> = arg("--edit").and_then(|s| s.parse().ok());
    let start_copy: Option<usize> = arg("--copy").and_then(|s| s.parse().ok());
    let start_zeta = args.iter().any(|a| a == "--zeta");
    let start_info = args.iter().any(|a| a == "--info");
    let start_empty = args.iter().any(|a| a == "--empty");
    let sample_image = arg("--sample-image");
    // One-off: turn an old calendar file into a named calendar, write a result note and exit.
    if let Some(src) = arg("--convert-old") {
        let name = arg("--name").unwrap_or_else(|| "Veranstaltungen".into());
        let msg = match convert_old(std::path::Path::new(&src), &name) {
            Ok(m) => format!("OK: {m}"),
            Err(e) => format!("FEHLER: {e}"),
        };
        if let Some(note) = arg("--result") {
            let _ = std::fs::write(note, msg);
        }
        return Ok(());
    }
    // Test aid: save the logo as a picture and exit.
    if let Some(out) = arg("--logo") {
        let _ = image::save_buffer(out, &logo::logo_rgba(256), 256, 256, image::ColorType::Rgba8);
        return Ok(());
    }
    // Test aid: write the Zeta Producer block (with the sample data) into a page and exit.
    if let Some(out) = arg("--zeta-snippet") {
        let mut sample = model::sample_data();
        if let Some(c) = arg("--booked-color") {
            sample.settings.bgcolorbooked = c;
        }
        sample.events[0].venuelink = "www.example.org".into();
        if let Some(p) = arg("--sample-image") {
            sample.events[0].image = p;
        }
        sample.events[0].shortdescription =
            "Offener Spieleabend für alle.\nNeue Gesichter sind <b>willkommen</b>!\n<ul>\n<li>Brettspiele</li>\n<li>Kartenspiele</li>\n</ul>".into();
        let body = zp::snippet(&sample, today(), zp::ZpView::Both);
        let click = "<script>setTimeout(function(){var c=document.querySelector('td.zpvk-booked');if(c)c.click();},50);</script>";
        let page = format!("<!DOCTYPE html><html lang=\"de\"><head><meta charset=\"utf-8\"></head><body style=\"font-family:Segoe UI,Arial;color:#575F66;max-width:900px;margin:20px auto\"><h2>Veranstaltungen</h2>\n{body}{click}</body></html>");
        let _ = std::fs::write(out, page);
        return Ok(());
    }

    let mut vp = egui::ViewportBuilder::default()
        .with_title("ZP Kalender")
        .with_icon(Arc::new(egui::IconData { rgba: logo::logo_rgba(64), width: 64, height: 64 }))
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([900.0, 600.0]);
    if shot.is_some() {
        vp = vp.with_active(false);
        #[cfg(windows)]
        {
            vp = vp.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let options = eframe::NativeOptions { viewport: vp, ..Default::default() };
    eframe::run_native(
        "ZP Kalender",
        options,
        Box::new(move |cc| {
            let mut app = App::new(cc, shot);
            app.tab = start_tab;
            if let Some(i) = start_edit {
                app.open_edit(i);
            }
            if start_empty && !app.persist {
                app.store = model::Store::default();
                app.data = Data::default();
                app.selected = None;
            }
            app.zp_open = start_zeta;
            app.about_open = start_info;
            if let Some(p) = &sample_image {
                if !app.persist && !app.data.events.is_empty() {
                    app.data.events[0].image = p.clone();
                }
            }
            if let Some(i) = start_copy {
                app.copy_event(i);
            }
            Ok(Box::new(app))
        }),
    )
}
