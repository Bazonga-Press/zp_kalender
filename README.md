# ZP Kalender

Veranstaltungen verwalten – mit **Serienterminen** und **einzelnen Ausfällen** – und als Liste und
Monatskalender auf einer Website zeigen, zum Beispiel in einem Projekt von Zeta Producer.

ZP Kalender ist ein eigenständiges Windows-Programm. Es ist kein Produkt der Zeta Software GmbH und
enthält keinen Code von Zeta Producer.

## Was es kann

- Veranstaltungen anlegen, bearbeiten, kopieren und löschen: Datum und Uhrzeit, Ort mit Link,
  Art/Genre, Bild mit Bildunterschrift, Kurzbeschreibung mit Formatierung (fett, kursiv, Links, Listen)
- **Serientermine**: täglich, wöchentlich (Wochentage wählbar), alle zwei Wochen, monatlich (gleicher Tag
  oder z. B. „2. Samstag“, „letzter Freitag“), jährlich; Ende nie, an einem Datum oder nach N Terminen
- **Einzelne Termine ausfallen lassen** und wieder aufheben – im Dialog, in der Liste oder im Kalender
- Sichtbarkeit: aktiv/inaktiv, „Anzeigen ab“ / „Anzeigen bis“
- Liste mit Filter (Ort, Art, Von/Bis), Monatskalender mit 1–4 Monaten, Detailansicht
- Export als iCalendar-Datei (.ics, Serien mit Ausnahmen) und als eigenständige Webseite
- **In Zeta Producer einfügen**: erzeugt einen Block für den Baustein „Quelltext (HTML, PHP, JS…)“ mit
  Liste und Kalender; vergangene Monate werden ausgeblendet, Bilder werden eingebettet,
  Farben (Tage mit Termin, Links) sind einstellbar

## Herunterladen und starten

Unter **Releases** liegt die fertige Datei `ZP-Kalender.exe` (Windows 10/11, 64 Bit). Herunterladen,
doppelklicken – fertig. Über **Info** im Programm lässt sich eine Verknüpfung auf dem Desktop anlegen.

Ihre Termine speichert das Programm in `%APPDATA%\Veranstaltungen\veranstaltungen.json`.

## Selbst bauen

Benötigt: [Rust](https://rustup.rs) und die Visual-Studio-Build-Tools (C++) mit Windows SDK.

```
cargo build --release
```

Das Programm liegt danach in `target\release\zp-kalender.exe`. Das Programmsymbol wird beim Bauen mit
`rc.exe` aus dem Windows SDK eingebunden; fehlt es, entsteht das Programm ohne Datei-Symbol.

Prüfungen: `cargo test`

## Aufbau

| Datei | Inhalt |
|---|---|
| `src/model.rs` | Veranstaltungen, Einstellungen, Regeln der Serientermine |
| `src/view.rs` | welche Termine die Übersicht zeigt |
| `src/main.rs` | Fenster, Liste, Kalender, Dialoge |
| `src/zp.rs` | Block für Zeta Producer |
| `src/html.rs`, `src/ical.rs` | Webseiten- und iCalendar-Export |
| `src/rich.rs`, `src/pic.rs`, `src/logo.rs` | Formatierung, Bilder, Logo |
| `MECHANICS.md` | die Regeln im Einzelnen |

## Lizenz

MIT – siehe [LICENSE](LICENSE).
