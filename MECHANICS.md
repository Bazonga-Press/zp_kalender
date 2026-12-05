# Veranstaltungen – Regelblatt

Quelle: Zeta Producer 17.2.6. Angaben mit Funktionsadresse (native) bzw. Metadaten-Token (.NET)
oder Datei:Zeile (Bausteine).

## Mehrere Kalender (neu, Version 0.2.0)
* Beliebig viele Kalender, jeder mit eigenen Terminen und eigenen Einstellungen der Übersicht; Auswahl,
  Anlegen, Umbenennen und Löschen oben links. Namen müssen eindeutig sein (Groß-/Kleinschreibung egal).
* Ohne gespeicherte Datei gibt es keinen Kalender und keine Beispieltermine; das Programm zeigt eine
  Begrüßung mit „Ersten Kalender anlegen“. Beispieltermine erscheinen nur in Prüfbildern (--screenshot).
* Speicherformat 2: `{version, calendars:[{name, data:{events, settings, next_id}}], current}`.
  Eine Datei im alten Format wird zu einem Kalender „Veranstaltungen“ (bzw. der Überschrift);
  unveränderte Beispieltermine früherer Versionen (id 1–4, Name/Ort/Text wie erzeugt) werden dabei weggelassen.
  Bleiben weder Termine noch geänderte Einstellungen übrig, entsteht kein Kalender.
* Vor jeder Umstellung einer alten Datei legt das Programm daneben eine Sicherung an
  (`veranstaltungen-sicherung-JJJJMMTT-HHMMSS.json`).
* „Kalender importieren …“ übernimmt die Kalender einer anderen Datei (altes oder neues Format);
  belegte Namen bekommen „ (2)“, „ (3)“ …, danach lässt sich der Name gleich anpassen.
* Einmalige Umstellung mit Namen: `--convert-old <Datei> --name <Name>` (übernimmt alle Termine unverändert).

## Einbinden in Zeta Producer (neu)
* Der Baustein „Quelltext (HTML, PHP, JS…)“ gibt sein Feld `Text` unverändert aus
  (`Packaging\Widgets\quelltext-(html)\standard.html`: `article.value('Text')`). Die App erzeugt dafür
  einen Block: Liste als HTML + Skript (markiert mit `::ZETA-PRODUCER-NO-COMPRESSION::` wie calendar.html:132),
  das im Browser vergangene Termine ausblendet, die Max.-Anzahl anwendet und den Monatskalender ab dem
  aktuellen Monat zeichnet. Termine werden 12 Monate über den Serien-Horizont hinaus mitgegeben.
* Zeitraum im Block (Wunsch der Person): Termine, die vor dem aktuellen Monat endeten, werden nicht exportiert
  und im Browser auch später nie gezeigt (Stichtag = 1. des Monats, in dem die Seite angesehen wird).
  Der Kalender beginnt beim aktuellen Monat; zurückblättern geht nie vor den aktuellen Monat, vorblättern beliebig.
  Das Programm selbst zeigt weiterhin alle Monate.
* Kalender-Maße im Block wie Zeta Producers eigener Kalender (eventcalendar.less:137-228): Monate als
  `inline-table`, Breite `calc(33% - 30px)` bei 3 Monaten (25 % bei 4, 50 % bei 2), 15px Rand, Zellen 14,28 %
  breit mit 2px/4px Innenabstand, Tabellen mit Standard-Zellabstand, Termin-Tage in normaler Schrift und
  Seitentextfarbe, ab 944/718/492px Fensterbreite umbrechend.
* Detailansicht (Klick auf einen Termintag) und Liste im Block: Ort als Link auf „Link zu Ort“
  („www.…“ bekommt https:// davor), dazu das iCalendar-Symbol (20×20, wie a.icaldl in eventcalendar.less:83-97),
  nur wenn „iCalendar-Downloads“ an ist. Die .ics-Datei für den einen Termin entsteht im Browser:
  mit Uhrzeit DTSTART/DTEND (ohne Endzeit 23:59 wie eventcalendar.js:699), ohne Uhrzeit ganztägig;
  Dateiname „<Name>.ics“ (eventcalendar.js:726); Ort als LOCATION, Link als URL.
* Kurzbeschreibung mit Formatierung wie im Original (dort HTML-Editorfeld, veranstaltung/widget.json:509-516,
  ungefiltert ausgegeben in eventoverview.html:117-122): Zeilenumbrüche bleiben erhalten; erlaubt sind
  <b>/<strong>, <i>/<em>, <u>, <a href> (http, https, mailto, www.; öffnet im neuen Tab), <br>, <p>, <ul>/<ol>/<li>.
  Alles andere wird als Text gezeigt. In der .ics-Datei steht der reine Text (Listen mit „• “).
* Bild (neu angeordnet): in der Liste in der linken Spalte unter Datum und Uhrzeit; in der Detailansicht
  (Klick auf einen Kalendertag) unter der Kurzbeschreibung, 8em (112 px) hoch, Bildunterschrift darunter.
  In der Liste so hoch wie die Kurzbeschreibung (mindestens 2em, ohne Text 3em), Breite aus dem Seitenverhältnis;
  ist es breiter als die Spalte, wird es auf Spaltenbreite verkleinert. Im Original stand ein
  140px breites Vorschaubild rechts (eventoverview.html:91, eventcalendar.less:101-104).
  Für Webseite und Zeta-Block wird eine verkleinerte Kopie (240px hoch, JPEG Qualität 80, PNG bei Transparenz)
  einmal je Veranstaltung in den Block eingebettet; die Höhe setzt ein kleines Skript (auch beim Ändern der Fenstergröße).
* Linkfarbe (neu, Einstellung „Linkfarbe (Ort, Links im Text)“, Standard Weiß #FFFFFF auf Wunsch der Person):
  gilt für alle Links in Liste und Detailansicht des Blocks (außer dem iCal-Symbol) und in der exportierten Webseite;
  leer = Linkfarbe der Seite.
* Name „ZP Kalender“, eigenes Logo (Kalenderblatt mit „ZP“, gezeichnet in src/logo.rs) als Fenster-, Kopf- und
  Programmsymbol (build.rs bindet es mit rc.exe aus dem Windows SDK ein). Die Termindaten bleiben am alten Ort
  (%APPDATA%\Veranstaltungen\veranstaltungen.json), damit nichts verloren geht.
* Termin-Farbe im Kalender der Person (gemessen in attachments/picture-1.png): #93B568, Schrift #575F66
  (= Textfarbe der Seite). Als Knopf „Grün wie mein Zeta-Kalender“ wählbar; Standard bleibt #E6E6E6 wie im Baustein.

## Was decompiliert wurde
* **producer.exe** (native, mit Ghidra gelesen): Funktion **0x1400024a0** ist der komplette
  Programmstart. Sie liest den fest eingetragenen Namen `producer.dll` (Daten 0x140027360), sucht
  `hostfxr.dll` und ruft `hostfxr_main_startupinfo` bzw. `hostfxr_main_bundle_startupinfo` auf.
  Es gibt in der exe keine Zeichenkette und keine Funktion zu Kalender, Datum oder Veranstaltung
  (Suche nach `calendar|kalender|veranstaltung|event|date`: nur Starter- und .NET-Texte,
  Evidence ev_97eb2cda…). Die exe startet also nur den .NET-Teil; im Nachbau gibt es davon nichts zu übernehmen.
* **ZetaProducer.RuntimeBusinessLogic.dll** und **ZetaProducer.RuntimeBase.dll** (.NET, IL gelesen):
  Die Regeln unten unter „Aus dem Programmcode“.
* Die Darstellung (Liste, Kalender, iCal) wird von den Bausteinen `Packaging\Widgets\veranstaltung` und
  `…\veranstaltungsuebersicht` (Vorlagen + `eventcalendar.js`) erzeugt, die das Programm ausführt.

## Aus dem Programmcode (.NET)
| Regel | Wert / Formel | Quelle | Im Nachbau |
|---|---|---|---|
| Datumsfeld-Ausgabe | leer ⇒ ""; sonst nur das **Datum** (`Value.Date.ToString("d")`, deutsch TT.MM.JJJJ), Uhrzeit verworfen | `WebStyleFieldDefinitionDateTime.FormatString`, Token 0x060027a7 | Datum als reines Tagesdatum, Uhrzeiten in eigenen Feldern; `fmt_date` |
| Uhrzeit beim Datumsfeld | nur bei Einstellung `alsoShowTime` | `get_AlsoShowTime` 0x060027a4 | Baustein setzt sie nicht ⇒ aus |
| `article.value(key, fallback)` | Standardwert **nur**, wenn das Feld nie gespeichert wurde; ein leer gespeichertes Feld bleibt leer | `WebArticleScriptObject.value` 0x06001e05 | leere Bezeichnungen „frei“/„mit Veranstaltung“ fallen wie in calendar.html:77-84 auf die Standardtexte zurück, andere leere Bezeichnungen bleiben leer |
| Welche Veranstaltungen die Übersicht nimmt | Artikel der gewählten Seiten, danach **nur aktive** (`Where(IsItemActive)`); ohne Sortierfeld bleibt die Reihenfolge der Datenbank, das Datum sortiert erst das Skript | `getMultiplePageSelectionArticles` 0x06001e0d, `WantSortByOrderPosition` 0x0600296b | `occurrences()` lässt nicht gezeigte Veranstaltungen weg; Sortierung wie eventcalendar.js |
| Aktiv | `IsItemActive = IsActive(article.IsActive, ActiveBegin, ActiveEnd)` | `WebArticleManager.IsItemActive` 0x06000daa | Feld „Aktiv“ |
| Zeitsteuerung | inaktiv ⇒ nie; Beginn+Ende ⇒ Beginn ≤ heute ≤ Ende; nur Beginn ⇒ Beginn ≤ heute; nur Ende ⇒ heute ≤ Ende; keins ⇒ immer. Alles nur nach **Datum** verglichen (`.Date`, `DateTime.Now.Date`), beide Grenzen einschließlich | `WebHelper.IsActive` 0x06000df1, `doIsActive` 0x06000df2 | `model::is_shown`, Felder „Anzeigen ab/bis“ |
| Beginn nach Ende | Fehler („Begin date … must be smaller or equal than end date …“) | `doIsActive` 0x06000df2 | Speichern wird mit Meldung verweigert |
| „Datum gesetzt“ | gültig nur wenn 01.01.1900 < Datum < 01.01.8888 (beides ausgeschlossen) | `DateTimeHelper.IsDateValid` 0x060000e3, Grenzen in `.cctor` 0x060000e4 | `model::is_date_valid`; Datumseingaben außerhalb werden abgelehnt |
| Fehlt das Seitenauswahl-Feld | „Kein Mehrfach-Seitenauswahl-Stil gefunden.“ | 0x06001e0d | entfällt (keine Seiten im Nachbau) |


## Veranstaltung (Felder) — veranstaltung/widget.json
| Feld | Regel | Quelle |
|---|---|---|
| Überschrift | Pflicht (`headlinerequired`) | widget.json:15 |
| Datum Start | Pflicht, Format TT.MM.JJJJ oder TT/MM/JJJJ | widget.json:137-150 |
| Uhrzeit Start | leer oder HH:MM (0-24 h) | widget.json:166 |
| Datum Ende | optional, TT.MM.JJJJ; „01.01.0001“ = leer | widget.json:200-206, calendar.html:151 |
| Uhrzeit Ende | leer oder HH:MM | widget.json:228 |
| Ort, Link zu Ort, Art/Genre, Bild, Bildunterschrift, Kurzbeschreibung, Beschreibung | frei | widget.json:254-560 |

## Veranstaltungsübersicht – Einstellungen — veranstaltungsuebersicht/widget.json
| Einstellung | Standard | Quelle |
|---|---|---|
| Darstellung | „Liste“ (Liste / Kalender / Liste ohne Links) | widget.json:126, 964-976 |
| Filter / Suche anzeigen | an | :207 |
| Hintergrundfarbe Filter | #E7E7E7 | :230 |
| Hintergrundfarbe Tabellenreihen | #DBE2E8 | :253 |
| Abstand Tabellenreihen | 5px | :300 |
| Sortierung | aufsteigend (früheres Datum oben) | :333, :342 |
| Max. Veranstaltungen | 0 = ohne Limit | :363 |
| Monate zeigen | 3 (1–4) | :471-478 |
| Hintergrundfarbe „mit Veranstaltung“ | #E6E6E6 | :544 |
| Textfarbe „frei“ | #333333 | :566 |
| Hintergrundfarbe „frei“ | transparent | :588 |
| Bezeichnung „frei“ / „mit Veranstaltung“ | „Spielfrei“ / „Veranstaltung“ | :611, :634 |
| Details als PopUp | an | :648 |
| Legende ausblenden | aus | :663 |
| Bezeichnung Ort / Art / Alle | „Ort“ / „Art“ / „Alle“ | :751, :774, :797 |
| Vergangene Termine ausblenden | aus | :922 |
| iCalendar-Downloads | an | :938 |

## Verhalten — eventcalendar.js / eventoverview.html / calendar.html
* **Datumstext Liste**: ohne Enddatum `TT.MM.JJJJ` + Zeilenumbruch + `HH:MM Uhr` (+ ` – HH:MM Uhr`);
  mit Enddatum `TT.MM.JJJJ, HH:MM Uhr bis` + Umbruch + `TT.MM.JJJJ, HH:MM Uhr` (eventoverview.html:100-101).
* **Sortierung** nach Datum + Uhrzeit (nur HH:MM gilt), danach erst Kürzung auf Max. Anzahl (eventcalendar.js:235-269).
* **Vergangene ausblenden**: Enddatum (sonst Startdatum) < heute ⇒ weg (eventcalendar.js:173-189).
* **Filter**: Ort und Art exakt, „Von/Bis Datum“ gegen das Startdatum; Auswahllisten zeigen nur Werte der
  sichtbaren Termine; „Alles zeigen“ setzt zurück; ohne Treffer: „Es wurden keine Veranstaltungen gefunden.“
  (eventcalendar.js:767-845).
* **Kalender**: Monatsnamen deutsch, Wochentage `Mo Di Mi Do Fr Sa So` (Woche beginnt Montag),
  „Monate zeigen“ Monate nebeneinander ab dem aktuellen Monat, Pfeil zurück am ersten / vor am letzten
  Monat; bei „vergangene ausblenden“ kein Zurück vor den aktuellen Monat (eventcalendar.js:339-491).
  Ein Tag gilt als belegt, wenn Start ≤ Tag ≤ Ende (ohne Ende: Start = Tag) (eventcalendar.js:541-583).
  Tooltip: „Name (Art), Ort; Name2 …“ (eventcalendar.js:385-402). Klick zeigt alle Veranstaltungen des Tages
  mit Datum, Ort, Art, Bildunterschrift, Kurzbeschreibung, iCalendar-Download, „✕ Schließen“; Esc schließt.
* **iCalendar**: ohne Uhrzeit Ende wird 23:59 angenommen, ohne Enddatum = Startdatum (eventcalendar.js:663-706);
  Dateiname `<Name>.ics`, Fallback „Veranstaltung“ (eventcalendar.js:726).

## Erweiterung (neu, nicht im Original): Serientermine
* Auswahl „Alle zwei Wochen (14-täglich)“ = wöchentlich mit Intervall 2 (z. B. jeden zweiten Mittwoch,
  gezählt ab der Woche von „Datum Start“); Beschreibung „Jede zweite Woche am …“.
* Wiederholung: keine / täglich / wöchentlich (Wochentage wählbar) / monatlich (am gleichen Tag
  oder am n-ten bzw. letzten Wochentag) / jährlich; „alle N“ (Intervall ≥ 1).
* Ende: nie / am Datum (einschließlich) / nach N Terminen. Ausgefallene Termine zählen bei
  „nach N Terminen“ mit (wie RRULE COUNT + EXDATE in RFC 5545).
* Monatlich „am 31.“ überspringt Monate ohne diesen Tag; jährlich am 29.02. nur in Schaltjahren (RFC 5545).
* Mehrtägige Termine behalten ihre Dauer bei jeder Wiederholung.
* Ausnahmen: einzelne Termine (Datum) fallen aus; sie lassen sich im Dialog, in der Liste und im Kalender
  setzen und wieder aufheben. Optional werden ausgefallene Termine durchgestrichen angezeigt.
* Serien ohne Ende werden 12 Monate im Voraus berechnet (einstellbar, *estimated*), höchstens 1000 Termine je Serie.
* iCalendar-Export schreibt Serien als RRULE mit EXDATE.
