# Vertrag `seite`

Stand 20.11.2026 (Auftrag, 20.11.2026, Wort, 20.11.2026: die Messpunkte der Oberfläche werden Fälle für die
HTML-Seite des Durchstichs, parallel zum Bau). Ausführbarer Vertrag der Seite, die die Brücke unter `GET /` und `GET /seite.js` ausliefert
(Vertrag `bruecke` Abschnitt 5). Nachtrag 20.11.2026 (abgestimmt, dessen Drehbuch-Läufer die Seite Ende zu Ende bedient): feste
Selektoren `data-testid` als Pflicht (SE7), Token im Fragment als `#t=<token>`, Fehlerfeld mit Code und Text; der Rasterdekoder liegt künftig unter `rust/seite/`.
Gebaut sind eine **Attrappe** der Seite und ein **Läufer**. Die echte Seite gilt als vertragstreu, wenn sie beide
Fallsätze (sichtbar und verdeckt) im kopflosen Browser grün besteht.
„(V)“ heißt im Vertrag festgelegt (Abschnitt 5); „(H)“ heißt hergeleitet, ohne eigene Messung.
**Nachtrag 26.11.2026 (Entscheide des Betreibers, `rust/spec/VERTRAEGE.md` Fassung 2):** Das Startformular liegt im Fenster „Sitzungen“ hinter „+“. Die
Eingabezeile ruht bis nach dem Pilot. F6 wechselt zwischen Bereichen. Die Regeln gelten auch für das App-Fenster (`rust/spec/VERTRAEGE.md` OF14). Geänderte
Stellen tragen den Vermerk „(26.11.)“, die betroffenen Fälle stehen im Abschnitt „Nachtrag 26.11.2026“ am Ende.

Quellen: `BR` = `rust/spec/bruecke/VERTRAG.md`, `AB` = Vertrag `abbild` (außerhalb des Repos),
`VT` = `rust/spec/zustandskern/VERTRAG.md`, `RA` = `rust/spec/rasterauszug/VERTRAG.md`,
`DI` = `rust/spec/dienst/VERTRAG.md`, `EN` = der Entwurf der Ansicht (außerhalb des Repos),
`AN` = die Anforderungsliste (außerhalb des Repos) (A28, A46, A114, A118, A129).
Messpunkt der Stufe (Anforderung „Oberfläche“): „Prüfkatalog am Auge, mit Tastatur (deutsche Belegung mit Umlauten und toten Tasten), mit Vorleser und
im Handy-Browser. Der Text der Anzeige ist im Fenster und im Browser gleich.“

## 1. Schnitt

Die Seite ist eine HTML-Datei und eine Skriptdatei (`BR` Abschnitt 5). Sie liest Rahmen aus `GET /strom`, zeigt Sitzungsliste, Terminal,
Eingabezeile und Startformular und schickt Ereignisse der Ansicht an `POST /eingabe`. Dieser Vertrag legt fest, **was die Seite tut und
was ein Vorleser von ihr sieht**, nicht wie sie aussieht.

- **Ereignisse hinaus** sind die Ereignisse der Ansicht nach `VT` Abschnitt 4 ohne `betrachter` und `t` (wie `AB` AB6): `Abo`, `Groesse`, `Text`,
  `Taste`, `Einfuegen`. Die Seite übersetzt nie in Bytes (`VT` R1). Sie schickt jedes Ereignis als eigenes `POST /eingabe` mit dem Körper als
  JSON-Objekt, den Köpfen `Authorization: Bearer <token>`, `Content-Type: application/json` und `X-Verbindung: <kennung des Stroms>`.
- **Prüfpunkte im DOM** sind die festen Selektoren von SE7 (`data-testid`, Nachtrag). Das Terminal ist `terminal-raster`, seine Zeilen sind
  `terminal-zeile-<n>` (n ab 0, genau so viele wie das Raster Zeilen hat). Alles andere sucht der Läufer über Rollen und Namen des Barrierebaums.
- **Nicht Teil:** Aussehen, Farben, Schrift, Cursor-Darstellung, Markieren und Kopieren mit der Maus, Deflate (Abschnitt 8, Frage 1),
  mehrere sichtbare Terminals, Dialoge (`VT` R6), Routenanzeige (A46) und Zonenanzeige (A129). Diese kommen mit eigenen Fällen, sobald die Nachrichten
  im Strom des Durchstichs ankommen.
  (26.11.) Die Ansicht „Worker“ braucht mehrere sichtbare Terminals (`rust/spec/VERTRAEGE.md` B27, B30, Lücke L2). Ihre Fälle kommen, sobald die Verträge
  `zustandskern` und `dienst` mehrere Abos je Betrachter tragen. Bis dahin gilt dieser Vertrag für ein Terminal.

## 2. Aufruf des Läufers

```
node laeufer/se_lauf.mjs --seite <ordner mit index.html und seite.js> --faelle <ordner> [--fall <name> | --muster <präfix>] [--abbruch] [--laut] [--bericht <datei.json>]
```
- Umgebung: `SE_PLAYWRIGHT` (Ordner eines Pakets `playwright-core`; sonst sucht der Läufer unter `~/.npm/_npx/*/node_modules/`), `SE_CHROMIUM`
  (Programm `chrome-headless-shell`; sonst das neueste unter `~/Library/Caches/ms-playwright` am Mac, `~/.cache/ms-playwright` unter Linux).
- Der Läufer startet **einen** kopflosen Chromium (`headless: true`, kein Fenster) mit `--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE 127.0.0.1`
  (kein Name außer 127.0.0.1 löst auf) und je Fall einen neuen Browser-Kontext mit Fenstergröße, `isMobile`, `hasTouch` und `locale de-DE`.
- Je Fall startet er eine **Attrappe der Brücke** auf `127.0.0.1` an einem freien Port. Sie liefert die Seite mit dem `Content-Security-Policy` der
  Referenz von `BR` aus, öffnet den Strom (`X-Verbindung` 32 Hex, `X-Deflate: 0`, Abschnitt 8 Frage 1), schickt die Rahmen des Falls und schreibt jede
  Anfrage auf. Das Token ist je Fall neu (64 Hex aus dem Zufall), steht nur im Fragment der Adresse und nie im Fall.
- Die Seitenuhr ist eine **feste, falsche Uhr** (`page.clock.install`; Zeitgeber, `performance.now`, `requestAnimationFrame`). Sie läuft nur in den
  Schritten `Uhr` und beim Warten (je Durchgang 16 ms). Damit hängt kein Ergebnis von der Last der Maschine ab.
- Tasten gehen über CDP an die Seite (`Input.dispatchKeyEvent`, `Input.imeSetComposition`, `Input.insertText`), nie über das System. Einfügen ist
  ein künstliches `paste`-Ereignis mit eigenem `DataTransfer`; die echte Zwischenablage wird nie berührt.
- Exit 0: alle Fälle grün; 1: mindestens ein Fall rot (je Fall eine Zeile `ROT <fall>: <grund>`); 2: Aufbau gescheitert (kein Paket, kein Browser).

## 3. Fall

```json
{"name": "…", "regeln": ["SE1"], "datensatz": "A", "beschreibung": "…",
 "fenster": {"breite": 1024, "hoehe": 768, "mobil": false, "beruehrung": false},
 "starten": [{"status": 200, "antwort": {"sitzung": "…"}}],
 "schritte": [ … ]}
```
`fenster` (Vorgabe 1024 mal 768, ohne Handy) und `starten` (Antworten der Attrappe auf `POST /starten` der Reihe nach; danach 422 `start_form`) sind
freiwillig. Werte der Form `{"$zahl": [min, max]}` passen auf jede ganze Zahl in diesem Bereich (für Größen, die von der Schrift abhängen).
`ruht` (Nachtrag 26.11.2026) ist freiwillig. Am Fall heißt es `{"bedienwege": […], "grund": …}`: Der Läufer überspringt den Fall und zählt ihn als ruhend.
An einem Schritt nennt es den Bedienweg (etwa `"B37"`): Der Läufer überspringt nur diesen Schritt. Beides läuft wieder, wenn der Bedienweg kommt.

| `art` | Felder | Wirkung oder Prüfung |
|---|---|---|
| `Laden` | `ohne_token` (Vorgabe false) | öffnet `http://127.0.0.1:<port>/#t=<token>` (ohne Token ohne Fragment) |
| `Nachricht` | `nachricht` | Rahmen 0x06 mit dem JSON im Strom (`DI` Abschnitt 5) |
| `Ablehnung` | `grund`, `text` (freiwillig) | Rahmen 0x07 `{"grund": …}` (mit `text`, wie `DI` DI12 Punkt 4) im Strom |
| `Raster` | `hex` | Rahmen 0x05 mit diesen Bytes (Rasterrahmen nach `RA` RA9, ohne Deflate; die Sitzungsnummer steht im Rahmen) |
| `StromEnde` | – | die Attrappe beendet den Strom |
| `Taste` | `key`, `code`, `umschalter` (`umschalt`, `strg`, `alt`, `meta`), `vk`, `text` | `keyDown` (mit Text bei druckbarem `key`, sonst `rawKeyDown`) und `keyUp` über CDP |
| `Komposition` | `text` | `Input.imeSetComposition` (laufende Komposition, zum Beispiel nach einer toten Taste) |
| `Einsetzen` | `text` | `Input.insertText` (schließt eine laufende Komposition ab; sonst Text ohne Taste, wie eine Bildschirmtastatur) |
| `Einfuegen` | `text` | künstliches `paste` am fokussierten Element |
| `Zwischenablage` | `text` (Nachtrag 27.11.2026) | schreibt `text` in die Zwischenablage des Prüfbrowsers (Rechte `clipboard-read` und `clipboard-write` nur für die Seite); ein folgendes Umschalt+Einfg liest sie |
| `Fenster` | `breite`, `hoehe` | neue Fenstergröße |
| `Klick` | `ziel` `{rolle, name}` oder `{testid}` | Klick (mit `beruehrung` Tippen) auf genau ein Element dieser Rolle und dieses Namens oder dieses `data-testid` |
| `Waehle` | `testid`, `wert` | wählt im Auswahlfeld mit diesem `data-testid` die Option mit dieser Beschriftung |
| `Uhr` | `ms` | die Seitenuhr läuft `ms` weiter |
| `Warte` | `bis` `{"zeile": [i, text]}` | wartet (höchstens 4 s), bis Zeile i des Terminals diesen Text hat |
| `Ereignisse` | `erwartet`, `ausser` (Nachtrag 26.11.2026) | die Ereignisse an `/eingabe` seit der letzten Prüfung, genau diese in dieser Reihenfolge; Ereignisse mit einer `art` aus `ausser` (etwa `Groesse`) zählen nicht |
| `Starts` | `erwartet` | die Körper an `/starten` seit der letzten Prüfung |
| `Fokus` | `erwartet` `{rolle, name, name_beginnt, name_enthaelt, im_terminal, rahmen}` | Rolle und Name des fokussierten Elements im Barrierebaum; ob es im Terminal liegt; sichtbarer Rahmen (Vorgabe: Pflicht) |
| `Zeilen` | `erwartet` | Text jeder Zeile im DOM (`textContent`) **und** im Barrierebaum (Text der `StaticText`-Knoten unter der Zeile), genau diese Liste |
| `Ansagen` | `erwartet` oder `hoechstens`, `mindestens`, `letzte_enthaelt` | die Ansagen der Live-Regionen seit der letzten Prüfung |
| `Baum` | `erwartet` (Abschnitt 4, SE3), darin seit dem Nachtrag 26.11.2026 `dialog` `{name, modal, listbox, optionen, option_enthaelt}`, `knoepfe`, `fehlt` `[[rolle, name]]`, `formular.im_dialog` | Rollen, Namen, Live-Regionen; genau ein Dialog dieses Namens mit Liste und Optionen; jeder Knopf aus `knoepfe` genau einmal; kein Element aus `fehlt`; das Formular liegt im Dialog |
| `Layout` | `kein_waagerecht`, `ziele_mindestens` | Breite der Seite und Größe der Bedienziele |
| `Attribut` | `ziel`, `attribut`, `wert` | ein Attribut eines Elements |
| `Testid` | `testid`, `anzahl` (Vorgabe 1), `text`, `sichtbar`, `attribute` `{name: wert oder null}`, `optionen_enthaelt`, `wert` (Nachtrag 26.11.2026) | genau `anzahl` Elemente mit diesem `data-testid`; beim ersten Text (ohne Leerraum am Rand), Sichtbarkeit, Attribute (`null` heißt: fehlt), Optionen, Wert des Feldes; wartet höchstens 3 s |
| `Bedienwege` | `fehlen`, `kein_text` (Nachtrag 26.11.2026, OF7, OF8) | kein Element mit `data-bw` aus `fehlen`; der Text `kein_text` steht weder im Text der Seite noch in `title`, `aria-label` oder `placeholder` |
| `ImBlick` | `testid`, `frist` (ms, Vorgabe 3000; Nachtrag 29.11.2026, B71) | das erste Element mit diesem `data-testid` ist sichtbar und liegt ganz im Fenster und ganz in jeder Fläche davor, die abschneidet oder scrollt (Toleranz 1 px); der Läufer scrollt dafür nicht; wartet höchstens `frist` |
| `Luecke` | `testids`, `mindestens` (px; Nachtrag 29.11.2026 „Nicht gestartet“, B68) | jedes genannte Element ist da und sichtbar, sein Text ragt nicht aus ihm hinaus (Toleranz 1 px); zwei Elemente in derselben Reihe (sie überlappen sich senkrecht) haben waagerecht mindestens `mindestens` px Abstand, Kasten und Text zusammen gemessen; Elemente in verschiedenen Reihen überlappen sich nicht; wartet höchstens 3 s |

**Nach jedem Fall** prüft der Läufer immer (Netzregel, SE6): nur die Anfragen `GET /`, `GET /seite.js`, `GET /strom`, `POST /eingabe`, `POST /starten`,
ohne Abfrage im Ziel, keine Anfrage an eine andere Adresse, das Token nur im Kopf; genau ein Strom je `Laden` mit Token; jeder POST mit `Origin` und
`Content-Type: application/json`; jedes `/eingabe` mit der Kennung des Stroms und einem JSON-Objekt; keine Verletzung der CSP und kein Fehler im Skript der Seite.

Eine **Ansage** ist, was der Läufer in einer Live-Region (`aria-live` ungleich `off`, `role` `log`, `status` oder `alert`) ankommen sieht: jeder
hinzugefügte Knoten mit Text und jede Textänderung (Text ohne Leerraum am Rand). Gemessen wird damit, was die Seite einem Vorleser zum Ansagen gibt,
nicht, was ein echter Vorleser spricht (Abschnitt 7).

## 4. Regeln

### SE1 Tastatur (deutsche Belegung)

Gilt, solange der Fokus im Terminal steht und eine Sitzung abonniert ist. `s` ist die abonnierte Sitzung.
1. **Druckbare Zeichen** (ein `keydown`, dessen `key` genau ein Zeichen ist) gehen als `{"art": "Text", "sitzung": s, "text": key}`, ein Ereignis je Taste:
   Buchstaben, Ziffern, Leerzeichen, Umlaute und ß direkt (`ä` auf `Quote`, `ö` `Semicolon`, `ü` `BracketLeft`, `ß` `Minus`, groß mit Umschalt).
2. **AltGr- und Wahltasten-Zeichen** sind Text (V): Ein druckbarer `key` mit `alt` (Mac, Wahltaste: `@` L, `€` E, `{` 8, `[` 5, `]` 6, `}` 9,
   `\` Umschalt+7, `~` N, `|` 7) oder mit `strg` und `alt` zusammen (Windows und Linux, AltGr: `@` Q, `€` E, `{` 7, `[` 8, `]` 9, `}` 0, `\` ß-Taste,
   `~` +-Taste, `|` <-Taste) geht als `Text` mit diesem Zeichen, nie als `Taste`.
3. **Tote Tasten und Komposition:** Ein `keydown` mit `key` `Dead` oder `Process`, mit `isComposing` oder mit `keyCode` 229 schickt nichts. Eine laufende
   Komposition (`compositionstart`, `compositionupdate`, `input` mit `isComposing`) schickt **nichts**. Erst das Ergebnis (`compositionend` oder das
   abschließende `insertText`) geht als **ein** `Text`: `^` plus `e` gibt `ê`, `´` plus `e` gibt `é`, `` ` `` plus `e` gibt `è`; tote Taste plus Leerzeichen gibt
   das Zeichen selbst (`^`, `´`, `` ` ``); tote Taste plus Konsonant gibt beide Zeichen in einem Text (`^x`). Ein Ergebnis geht genau einmal hinaus.
4. **Eingesetzter Text ohne Taste** (`input` mit `inputType` `insertText`, etwa von einer Bildschirmtastatur oder einer Diktierfunktion) geht als ein `Text`.
5. **Benannte Tasten** gehen als `{"art": "Taste", "sitzung": s, "taste": t, "umschalter": [...]}` mit den Namen von `VT` R1: `Enter`, `Tab`, `Escape`,
   `Ruecktaste`, `Entf`, `Hoch`, `Runter`, `Links`, `Rechts`, `Pos1`, `Ende`, `BildAuf`, `BildAb`. **Umschalt+Enter** ist `Taste Enter` mit `["umschalt"]`
   (der Kern macht daraus `ESC CR`, A114); Umschalt+Tab ist `Taste Tab` mit `["umschalt"]`.
6. **Strg und Alt mit Buchstaben:** Strg plus Buchstabe ist `Taste <buchstabe klein>` mit `["strg"]` (Strg+C, Strg+D, Strg+L); Alt plus ein Buchstabe a bis z,
   den die Belegung unverändert liefert (Linux, Windows), ist `Taste <buchstabe>` mit `["alt"]`; Strg plus Alt plus Buchstabe ist `["strg", "alt"]`.
   Benannte Tasten mit Umschaltern gehen ebenso (Strg+Links, Alt+Rechts, Alt+Rücktaste). Was der Kern davon nicht kennt, lehnt er ab (`taste_unbekannt`);
   die Seite filtert nicht.
7. **Reihenfolge der Umschalter** (V): immer `umschalt`, `strg`, `alt`, jeder höchstens einmal.
8. **Dem Browser bleiben** (V): jede Kombination mit `meta` (Befehlstaste), Strg+V und jede Kombination aus Strg und Umschalt mit Buchstaben (Kopieren und
   Einfügen im Terminal unter Linux). Die Seite schickt dafür nichts und verhindert nichts.
9. Jede Taste, für die die Seite ein Ereignis schickt, verhindert die Standardwirkung (`preventDefault`): kein Zeichen landet zusätzlich im
   Eingabeelement, Tab bewegt den Fokus nicht, Bild auf und ab rollen die Seite nicht.
10. **Einfügen** (`paste` im Terminal) geht als `{"art": "Einfuegen", "sitzung": s, "text": <text/plain>}` mit dem Text **unverändert**; Zeilenumbrüche,
    Klammermarken und Bracketed Paste macht der Kern (`VT` R1). Leeres Einfügen schickt nichts. Einfügen geht nie als `Text`.
11. Die Seite schickt die Ereignisse **in der Reihenfolge der Eingabe, eins nach dem anderen** (V): das nächste `POST /eingabe` erst nach der Antwort auf das vorige.
12. Steht der Fokus nicht im Terminal, schicken Tasten keine Ereignisse. Felder sammeln ihren Text selbst. (26.11.) Die Eingabezeile (SE5 Punkt 3) ruht
    bis nach dem Pilot.
13. **Umschalt+Einfg und Strg+Einfg** (Projektentscheid, 27.11.2026): Umschalt+Einfg ist Einfügen wie Strg+V und geht als `Einfuegen` mit dem Text
    (Punkt 10), nie als `Taste`. Strg+Einfg kopiert die Auswahl und schickt nichts an das Programm. Beide gehören dem Browser: Die Seite schickt beim
    `keydown` nichts und verhindert nichts; im Browser liefert Umschalt+Einfg das Ereignis `paste`. Fall: `se1_einfg`.

### SE2 Fokus

1. **Nach dem Laden** (V): Nennt die erste `Sitzungsliste` eine laufende Sitzung, abonniert die Seite die erste laufende und setzt den Fokus ins
   Terminal. (26.11.) Nennt sie keine, steht der Fokus auf dem Knopf „+“ (`neue-sitzung`, Name `Neue Sitzung`). Danach bewegt die Seite den Fokus
   nur auf eine Handlung hin.
2. **Tab-Stopps** außerhalb des Terminals, in dieser Reihenfolge (V, 26.11.):
   - die Knöpfe der Titelleiste von links nach rechts;
   - der Knopf „+“, dann je Sitzung ein Knopf der Sitzungsliste (Listenfolge), dann das Zahnrad im Fuß der Leiste;
   - das Terminal (in der Ansicht „Worker“ jedes sichtbare Pane in Kachelfolge);
   - bei offenem Inspektor seine Reiter und danach sein Inhalt.
   Umschalt+Tab geht rückwärts. In das Terminal kommt man mit Tab und Umschalt+Tab wie in jeden anderen Halt.
   **Fenster „Sitzungen“** (26.11., SE2 gilt ab dem Öffnen): Ist es offen, bleibt der Fokus in ihm. Tab und Umschalt+Tab laufen nur durch seine Halte,
   in dieser Reihenfolge: die Liste der Sitzungen, `Name` (ab L10), `Arbeitsordner`, `Harness`, `Modell`, `Effort` (ab L10), `Route`, `Kunde`, der Knopf `Starten`,
   die Knöpfe `Beenden` und `Fortsetzen` der gewählten Sitzung und der Knopf `Schließen`. Beim Öffnen über „+“ steht der Fokus im ersten Feld des Formulars (`Name`, vor L10 `Arbeitsordner`).
   (27.11.) `Name` steht da, sobald der Dienst Fassung 2 der Start-Struktur trägt, erkennbar an `fassung: 2` der `Startwahl`; er hängt nicht an der Route. `Effort` steht da, sobald die gewählte Route Efforts trägt (für den gewählten Harness ein nicht leeres `erlaubt`), und fehlt bei einer Route ohne Efforts; dann schickt der Start kein Effort (`effort: null`).
   Escape und `Schließen` schließen das Fenster, und der Fokus geht zurück auf „+“.
3. **Im Terminal gehören Tab und Umschalt+Tab dem Programm** (SE1 Punkt 5); der Fokus bleibt.
4. **Bereiche wechseln** (V, 26.11.): Die Bereiche sind Titelleiste, Leiste, Terminal und Inspektor (wenn offen), in dieser Folge, im Kreis.
   **F6** setzt den Fokus auf den ersten Halt des nächsten Bereichs, **Umschalt+F6** auf den des vorigen.
   - Vom Terminal aus führt F6 in den Inspektor oder, wenn er zu ist, in die Titelleiste. Umschalt+F6 führt auf den Knopf der gewählten Sitzung.
   - F6 geht nie an das Programm. Das Terminal nennt das in seiner Beschreibung (`aria-describedby`).
   - Maus und Tippen gehen wie immer.
5. **Wahl einer Sitzung** (Knopf der Liste, auch mit Enter): Die Seite schickt `{"art": "Abo", "sitzung": alt, "an": false}` für die bisherige,
   dann `Abo` an für die neue (mit Größe, SE5), zeigt deren Raster (Sitzungsnummer nach `DI` DI12 Punkt 5: das Feld `nr` ihres Eintrags der letzten `Sitzungsliste`; Nachtrag P25 23.11.2026: nie die Ziffern der Kennung. Bei `nr: null` gehört kein Rahmen zu ihr; bekommt eine Nummer eine andere Sitzung, vergisst die Seite das Bild darunter)
   und setzt den Fokus ins Terminal. Eingaben gehen danach an die neue Sitzung.
6. **Sichtbarer Fokusrahmen** (V): Das fokussierte Element hat einen Umriss (`outline-style` nicht `none`, Breite mindestens 2 px) oder einen Schatten;
   liegt der Fokus im Terminal, trägt das Element `terminal-raster` den Rahmen. Geprüft an jedem Halt der Tab-Folge.
7. **Welche Sitzung die Seite zeigt (Nachtrag 22.11.2026, Wunsch; drei Regeln, die Läufer und Rekorder kennen müssen):**
   - **Beim Laden** wählt die Seite selbst die erste Sitzung mit `zustand` `laeuft` aus der ersten `Sitzungsliste` und schickt dafür `Abo` mit ihrer gemessenen Größe (Punkt 1).
     Nennt die erste Liste keine laufende Sitzung, wählt sie keine.
   - **In eine danach neu gestartete Sitzung wechselt sie nicht**, auch nicht nach `Gestartet` (Abschnitt „Projektentscheide nach dem Bau der Seite“, Punkt 4). Wer die neue Sitzung sehen will, wählt sie
     mit dem Knopf der Liste (Punkt 5).
   - **Ein Klick auf die schon gewählte Sitzung sendet nichts**; er setzt nur den Fokus ins Terminal.
   - Abgrenzung (Kern, Vertrag `zustandskern`): Ein `Abo` ändert nur den Stand des Betrachters, nicht die Größe der PTY. Die PTY folgt der gemeldeten Größe eines Betrachters,
     sobald dieser Betrachter eine Eingabe macht, oder sofort bei `Groesse`, wenn er die letzte Eingabe gab.
   - Gelesen im Code von `development`: `rust/crates/ansicht/src/kern.rs:452-462` (erste Liste) und `:468-470` (gewählte Sitzung),
     `rust/crates/zustandskern/src/ereignis.rs:182-205` (`Abo`), `:233-235` (`Groesse`) und `:312-318` (Eingabe).

### SE3 Vorleser

1. **Rollen und Namen** (gemessen im Barrierebaum von Chromium, `Accessibility.getFullAXTree`):
   - Sitzungsliste: Rolle `list` mit Namen `Sitzungen`, je Sitzung ein `listitem` mit einem `button`, dessen Name die Kennung und den Zustand nennt
     (`läuft` oder `beendet · Code <n>`).
     (29.11.) Trägt der Eintrag das Feld `modellwahl`, endet der Name mit dem ruhigen Hinweis (Nachtrag 29.11.2026); ohne das Feld bleibt er, wie er ist.
   - (26.11.) Fenster „Sitzungen“: Rolle `dialog` mit Namen `Sitzungen`, modal. Darin die Liste aller bekannten Sitzungen (Rolle `listbox`, Name
     `Bekannte Sitzungen`) und das Startformular: Rolle `form` mit Namen `Sitzung starten`. `Name` (ab L10) und `Arbeitsordner` sind `textbox`, `Harness`,
     `Modell`, `Effort` (ab L10), `Route` und `Kunde` sind Auswahlfelder (Rolle `combobox`); der Knopf heißt `Starten`. Der Knopf „+“ heißt `Neue Sitzung`.
   - Terminal: genau ein fokussierbares Element der Rolle `textbox`, dessen Name mit `Terminal` beginnt und die Kennung der Sitzung enthält (Empfehlung:
     ein `textarea` mit `aria-roledescription="Terminal"`, Abschnitt 8 Frage 3). Die Zeilen liegen als Text im Barrierebaum (nicht `aria-hidden`).
   - Eingabezeile: `textbox` `Eingabe` und `button` `Senden`. (26.11.) Ruht bis nach dem Pilot (SE5 Punkt 3).
   - Kein Bedienelement (Rollen `button`, `textbox`, `link`, `checkbox`, `combobox`, `listbox`, `option`, `radio`, `slider`, `spinbutton`, `switch`, `tab`,
     `menuitem`, `searchbox`) ohne Namen.
2. **Live-Regionen:** eine oder zwei (V: eine höfliche für Ausgabe und Zustand, wahlweise eine dringliche für Ablehnungen). Das Terminal und seine Zeilen
   liegen **in keiner** Live-Region.
3. **Was angesagt wird** (V, je genau ein Text):
   - **Neue Zeilen der Ausgabe:** Nach einem Rasterrahmen ohne Marke Groesse (`RA` RA9) sammelt die Seite die Zeilen, die der Rahmen setzt, deren Text
     nicht leer ist und die nicht die Zeile des Cursors (nach dem Rahmen) sind. Ein **Vollbild sagt nichts an.** Ist seit der letzten Ausgabe-Ansage
     mindestens 1000 ms (Seitenuhr) vergangen, sagt die Seite die Sammlung sofort an; sonst am Ende der Sperrzeit. Der Text sind die Zeilen der Sammlung
     nach Index, höchstens die letzten 5, getrennt durch `\n`. Also: eine neue Zeile ja, nicht jedes Bild; das Echo in der Zeile des Cursors nicht.
   - **Ablehnung** (Rahmen 0x07 oder Antwort 422 auf `/starten`): sofort `Abgelehnt: <text>`. Trägt die Ablehnung ein Feld `text` (fester Text der
     Prüfstelle, `start.*`, `DI` DI12 Punkt 4), ist das der Text. Sonst: `taste_unbekannt` „Taste nicht belegt“, `sitzung_beendet` „Sitzung beendet“,
     `kein_abo` „kein Abo“, `pane_busy` „Dialog offen“, `steuerzeichen_im_text` „Steuerzeichen im Text“; jeder andere Grund mit seinem Code.
     Derselbe Code und Text stehen im Fehlerfeld (SE7).
     (29.11.) Ausnahme: Bei `code` `modellwahl.kein_waehlbares_modell` ist der Text der Klartext je `grund` aus dem Nachtrag 29.11.2026, nicht das Feld
     `text` des Dienstes.
   - **Sitzung beendet:** beim Übergang einer Sitzung von `laeuft` auf `beendet` in der `Sitzungsliste`, einmal je Übergang: `Sitzung <id> beendet, Code <code>`.
     Die erste Liste nach dem Laden sagt nichts an.
   - **Verbindung getrennt:** wenn der Strom endet.
   - **Start:** Antwort 200 auf `/starten`: `Sitzung <id> gestartet`.
     (29.11.) Kein Anschluss beim Start, ein anderer Status als 200 und 422 und der Rahmen 0x08: `Keine Antwort: Ob der Start ankam, zeigt die Liste der
     Sitzungen.` (Nachtrag „Keine Antwort“).
   - **Zwischenablage:** Nachricht `Hinweis` mit `hinweis` `osc52_geschrieben`: genau einmal `Das Programm hat in die Zwischenablage geschrieben`. Andere
     Hinweise (Titel) sagen nichts an.
   - **Zu groß (Nachtrag 23.11.2026):** Der Dienst lässt eine zu große Nachricht nicht hinaus und schickt statt ihrer einen `Hinweis`
     mit festem Grund (`DI` DI3, Abschnitt 8 Punkt 19). Die Seite sagt genau einmal an: `zwischenablage_zu_gross` „Die Zwischenablage des Programms
     war zu groß und wurde nicht übertragen“, `nachricht_zu_gross` „Eine Nachricht war zu groß und wurde nicht übertragen“. Wie bei `osc52_geschrieben`
     gilt das nur für einen `Hinweis` ohne `sitzung` oder mit der Kennung der gezeigten Sitzung; die Kurzmeldung (`rust/spec/VERTRAEGE.md` B67) zeigt denselben Text.
     Ein unbekannter Grund sagt nichts an.
   - Sonst nichts (keine Ansage für Abo, Größe, Vollbild, Fokuswechsel).
4. Ohne Flut: Unter Dauerausgabe gibt es höchstens eine Ausgabe-Ansage je 1000 ms; der Fall `se3_dauerausgabe` erlaubt höchstens `dauer/10 + 2` Ansagen
   bei `dauer` Bildern im Abstand von 100 ms, mindestens 2, die letzte nennt die letzte Zeile.

### SE4 Gleicher Text

1. Für jede Zeile i des Rasters der gezeigten Sitzung ist der Text des Elements `terminal-zeile-<i>` (DOM `textContent`) **gleich** dem Text der
   Zeile des Abbilds: die Texte ihrer Läufe aneinandergehängt (Zeilenform ohne Stile, `RA` Abschnitt 4). Dasselbe gilt für den Text im Barrierebaum.
2. Die Seite zeigt **genau so viele** Zeilen wie das Raster, leere eingeschlossen (leerer Text).
3. Keine Umwandlung (V): keine Normalisierung (NFD bleibt NFD, das kombinierende Zeichen bleibt hinter seinem Grundzeichen), kein Ersatz von U+00A0,
   Leerzeichen innen und vorn bleiben (die Zeilenform hat am Ende im Vorgabestil keine). Beispiel `umlaute` aus `AB` AB7 ist ein Fall.
4. Rahmen mit Verschiebung (M2, `RA` RA7) ergeben dieselben Zeilen wie das Abbild nach `RA` RA10.

### SE5 Handy-Browser

1. **Keine waagerechte Seitenleiste:** Die Seite ist nie breiter als das Fenster, auch bei 360 und 375 px und mit einer Zeile, die breiter ist als das
   Fenster (das Terminal rollt dann in sich).
2. **Klemme** (V, wie `AB` AB6): Die Seite misst ihre Größe aus der Fläche des Terminals und meldet nie weniger als **2 Spalten** und nie weniger als
   1 Zeile (höchstens 1000 und 1000), im `Abo` und in jedem `Groesse`. Sie meldet eine Größe nur, wenn sie sich gegenüber der zuletzt für diese Sitzung
   gemeldeten ändert. Die Felder von `Groesse` (`sitzung`, `spalten`, `zeilen`, alle Pflicht) legt der Vertrag `dienst` fest, Abschnitt DI3, Punkt „Felder von
   `Groesse`“ (Nachtrag 22.11.2026).
3. **Bildschirmtastatur:** Die Eingabezeile (`textbox` `Eingabe`, Knopf `Senden`) sammelt Text samt Komposition und schickt beim Absenden (Enter im Feld
   oder `Senden`) `Text` mit dem Inhalt (wenn nicht leer) und danach `Taste Enter`; dann ist sie leer. Vorher schickt sie nichts. Sie ist auf jeder Breite da.
   (26.11.) **Ruht bis nach dem Pilot.** Die Eingabezeile kommt mit der Chat-Ansicht (`rust/spec/VERTRAEGE.md` B37, B79, Entscheid F3). Dann gilt dieser Punkt
   wieder unverändert.
4. Eingabezeile und Terminal tragen `autocapitalize="off"` und `spellcheck="false"`; die Eingabezeile `enterkeyhint="send"`. (26.11.) Für das Terminal
   gilt das weiter, für die Eingabezeile ab ihrer Rückkehr.
5. **Bedienziele** außerhalb des Terminals sind bei schmaler Breite mindestens 44 mal 44 px (H: Richtwert der Plattformen für Tippziele).

### SE6 Netz und Start

1. Die Seite liest das Token aus dem Fragment `#t=<token>` (64 Kleinbuchstaben-Hex) und ruft nur `GET /strom`, `POST /eingabe` und `POST /starten`
   desselben Ursprungs, ohne Abfrage im Ziel, mit dem Token nur im Kopf `Authorization: Bearer <token>` (`BR` BR2, BR4). Sie ruft kein Symbol (`/favicon.ico`) ab (V: `<link rel="icon" href="data:,">`), keine fremde Adresse
   und keine Schrift von außen. Sie verletzt die CSP der Brücke nicht.
2. Ohne Token im Fragment ruft sie nichts außer sich selbst.
3. **Startformular:** Absenden schickt `POST /starten` mit `{"fassung": 1, "harness", "modell", "route", "kunde", "arbeitsordner"}`: die gewählten Werte,
   der Text des Arbeitsordners, beim Eintrag „ohne Kunde“ `"kunde": null` (Form der Start-Struktur nach `DI` DI12 Punkt 3). Antwort und Ansage in SE3,
   Fehlerfeld in SE7. Ein Erfolg blendet das Fehlerfeld aus.
   (26.11.) Sobald der Vertrag `dienst` die Felder `name` und `effort` trägt (`rust/spec/VERTRAEGE.md` Abschnitt 4, L10), schickt die Seite `"fassung": 2` mit
   `name` (Text, leer erlaubt) und `effort` (der gewählte Eintrag von `effort-wahl`). Bis dahin bleibt es bei Fassung 1, und das Feld `Effort` fehlt.
4. **`Startwahl` und Modell** (Nachtrag 20.11.2026): Die Nachricht `Startwahl` (Rahmen 0x06) trägt je Route `{"schluessel", "art", "klasse", "modell"}`;
   `modell` ist der Text der Route oder `null` (fehlt es oder ist es kein nicht leerer Text, gilt es wie `null`). Mit der ersten `Startwahl` füllt die Seite
   `harness-wahl` (die Namen der Harness), `route-wahl` (die Schlüssel), `kunde-wahl` (die Kunden, dazu **zuletzt** „ohne Kunde“ mit dem Wert `""`, auch wenn
   `null` in der Liste weiter vorn steht oder fehlt) und `modell-wahl`. Eine Wahl bleibt, wenn es ihren Eintrag nach der Nachricht noch gibt; sonst gilt der erste
   Eintrag, bei `kunde-wahl` „ohne Kunde“. `modell-wahl` bleibt ein Auswahlfeld mit **genau einem** Eintrag: dem Modell der gewählten Route, bei `null` dem Eintrag
   `auto`; er ist gewählt. Ein Wechsel der Route wechselt den Eintrag; eine spätere `Startwahl` ersetzt alle Einträge. `POST /starten` trägt als `modell` genau den
   gewählten Eintrag. Die festen Beispiel-Einträge von `modell-wahl` gelten nur bis zur ersten `Startwahl`; ein Wechsel der Route ändert sie vorher nicht.
5. **Deflate:** Meldet der Strom `X-Deflate: 1`, sind die Nutzlasten der Rasterrahmen (Art 5) gepackt, mit einem Deflate-Kontext je Verbindung (`RA` RA11).
   Nach `inflate_fehler` oder `rahmen_zu_gross` zeigt die Seite den Code im Fehlerfeld (`fehler-code`) mit dem Text „Bild der Verbindung nicht lesbar“, bricht den Strom
   ab und sagt „Verbindung getrennt“ an.

### SE7 Feste Selektoren (Nachtrag 20.11.2026, Pflicht)

Jedes `data-testid` steht **genau einmal** auf der Seite, ist unabhängig von Sprache und sichtbarem Text und ändert sich nicht mit der Gestaltung.
1. `sitzung-liste` (die Liste); darin je Sitzung ein Eintrag `sitzung-<kennung>` (der bedienbare Knopf) mit `data-zustand="laeuft"` oder `"beendet"`,
   bei `beendet` dazu `data-code="<code>"` (bei `laeuft` fehlt `data-code`). Die Attribute folgen jeder neuen `Sitzungsliste`.
   (08.12.) Eine ruhende Sitzung hat `data-zustand="pausiert"` oder `"aus"`, ohne `data-code` (E10, E11; `rust/spec/VERTRAEGE.md`, Nachtrag 08.12.2026).
2. Startformular: `harness-wahl`, `modell-wahl`, `route-wahl`, `kunde-wahl` (Auswahlfelder; `kunde-wahl` hat den Eintrag „ohne Kunde“, der `null` schickt),
   `arbeitsordner-eingabe`, `sitzung-start` (Knopf).
   (26.11.) Dazu kommen `neue-sitzung` (Knopf „+“), `sitzungen-fenster` (das Fenster), `name-eingabe` und `effort-wahl` (beide sobald L10 gilt; vorher fehlen sie nach `rust/spec/VERTRAEGE.md` OF8),
   `sitzung-beenden` und `sitzung-fortsetzen` (Knöpfe für die gewählte Sitzung) und `sitzungen-schliessen`. Kennungen in einem Fenster oder einer Blase
   stehen genau einmal, solange es offen ist, und fehlen, solange es zu ist.
   (27.11.) `name-eingabe` steht ab einer `Startwahl` mit `fassung: 2`, gleich welche Route gewählt ist; `effort-wahl` steht nur, solange die gewählte Route Efforts trägt, und fehlt bei einer Route ohne Efforts.
   Weitere neue Kennungen (26.11.): `inspektor` (der Bereich, nur wenn offen), `inspektor-umschalter`, `ansicht-umschalter` (Orchestrator/Worker),
   `worker-liste` (Blase), `freigaben-blatt`, `ordner-blatt`, `einstellungen` und `admin-einstellungen` (nur für Admins).
   (29.11.) `sitzung-hinweis-<kennung>` (der ruhige Hinweis in der Zeile, nur mit dem Feld `modellwahl`) und `sitzung-modellgrund` (der Grund im
   Fenster „Sitzungen“, nur solange die gewählte Sitzung das Feld trägt).
3. `terminal-raster`: das Raster als Text im DOM (kein Canvas), mit `data-cursor="<zeile>,<spalte>,<sichtbar>"` (V: `sichtbar` als `true` oder `false`;
   ohne Cursor im Abbild `0,0,false`), darin je Zeile `terminal-zeile-<n>`, n ab 0 in Zeilenfolge, genau so viele wie das Raster Zeilen hat.
4. `eingabe` (Feld der Eingabezeile) und `eingabe-senden` (Knopf). (26.11.) Ruhen mit der Eingabezeile bis nach dem Pilot.
5. `fehler` mit den Kindern `fehler-code` (Code der Ablehnung, unverändert) und `fehler-text` (Text nach SE3 Punkt 3). Der Rahmen 0x08 `Fehler` `{"fehler": "<code>"}` setzt das Fehlerfeld ebenso: Code unverändert, Text
   „Verbindung mit Fehler beendet“ (29.11.: Text „Ob der Start ankam, zeigt die Liste der Sitzungen.“ unter der Überschrift „Keine Antwort“, Nachtrag
   „Keine Antwort“). Vor der ersten Ablehnung ist
   `fehler` da, aber nicht sichtbar; nach einer Ablehnung sichtbar mit Code und Text der letzten.

## 5. Festgelegt im Vertrag

1. Prüfpunkte sind die festen Selektoren von SE7; sonst nur Rollen und Namen.
2. AltGr- und Wahltasten-Zeichen sind Text; Alt plus unveränderter Buchstabe ist eine Taste. Auf dem Mac sind damit Wortsprünge über Alt+Buchstabe
   nicht erreichbar (die Wahltaste liefert ein Zeichen); Alt+Links und Alt+Rechts gehen.
3. Reihenfolge der Umschalter `umschalt`, `strg`, `alt`.
4. Meta, Strg+V und Strg+Umschalt+Buchstabe gehören dem Browser.
5. Ereignisse der Reihe nach, eins nach dem anderen.
6. Fokus nach dem Laden ins Terminal der ersten laufenden Sitzung, sonst auf „+“ (26.11.).
7. Tab-Folge wie SE2 Punkt 2, im Fenster „Sitzungen“ nur durch seine Halte; F6 und Umschalt+F6 wechseln die Bereiche (26.11.).
8. Wechsel der Sitzung mit `Abo` aus (`an` false), dann `Abo` an.
9. Ansagen wie SE3 Punkt 3; Sperrzeit 1000 ms; höchstens 5 Zeilen je Ansage; Texte der Gründe.
10. Keine Normalisierung des Textes.
11. Klemme 2 Spalten, keine doppelte Größe.
12. Eingabezeile schickt `Text` und `Taste Enter` erst beim Absenden (ruht bis nach dem Pilot, 26.11.).
13. Kein Abruf eines Symbols; nur drei Routen mit Token.
14. Feste Selektoren SE7; `data-cursor` mit `true`/`false`; Fehlerfeld zeigt die letzte Ablehnung; „ohne Kunde“ schickt `null`.
15. Umschalt+Einfg fügt ein (`Einfuegen`, nie `Taste`); Strg+Einfg kopiert und schickt nichts (27.11.).

## 6. Gegenproben (Mutanten)

Jeder Mutant schaltet sich in einer Kopie der Attrappe mit der Zeile `const MUTANT = '<name>';` zu. `gegenprobe.sh` prüft, dass seine Liste gleich der
Liste in `attrappe/seite.js` ist, dass die Attrappe beide Sätze grün besteht und dass jeder Mutant mindestens einen Fall rot macht.

| Mutant | Regel | Änderung |
|---|---|---|
| `komposition_zwischenstand` | SE1.3 | jeder Zwischenstand der Komposition geht als Text |
| `komposition_doppelt` | SE1.3 | das Ergebnis der Komposition geht zweimal |
| `umschalt_enter_cr` | SE1.5 | Umschalt+Enter geht als Enter ohne `umschalt` |
| `altgr_als_taste` | SE1.2 | AltGr- und Wahltasten-Zeichen gehen als Taste mit Umschaltern |
| `umlaut_als_taste` | SE1.1 | Umlaute gehen als Taste |
| `strg_c_als_text` | SE1.6 | Strg+Buchstabe geht als Text |
| `umschalter_sortiert` | SE1.7 | die Umschalter sind alphabetisch sortiert |
| `einfuegen_als_text` | SE1.10 | Einfügen geht als Text |
| `fokus_tab_verlaesst` | SE2.3 | Tab im Terminal bewegt den Fokus |
| `f6_fehlt` | SE2.4 | F6 verlässt das Terminal nicht |
| `fokus_start_dokument` | SE2.1 | nach dem Laden kein Fokus im Terminal |
| `fokus_rahmen_fehlt` | SE2.6 | kein sichtbarer Fokusrahmen |
| `liste_ohne_namen` | SE3.1 | die Sitzungsliste hat keinen Namen |
| `zustand_im_namen_fehlt` | SE3.1 | der Knopf einer Sitzung nennt ihren Zustand nicht |
| `live_terminal` | SE3.2 | die Zeilen des Terminals liegen in einer Live-Region |
| `ansage_jedes_bild` | SE3.3 | jedes Bild sagt alle Zeilen an |
| `ansage_ablehnung_fehlt` | SE3.3 | eine Ablehnung wird nicht angesagt |
| `ansage_beendet_fehlt` | SE3.3 | das Ende einer Sitzung wird nicht angesagt |
| `ansage_beendet_jede_liste` | SE3.3 | jede Liste mit beendeter Sitzung sagt das Ende an |
| `umlaut_nfc` | SE4.3 | die Seite normalisiert den Text nach NFC |
| `zeilen_ohne_leer` | SE4.2 | leere Zeilen fehlen |
| `waagerecht` | SE5.1 | die Seite ist mindestens 900 px breit |
| `spalten_nicht_geklemmt` | SE5.2 | die Seite meldet auch weniger als 2 Spalten |
| `groesse_doppelt` | SE5.2 | die Seite meldet dieselbe Größe noch einmal |
| `eingabezeile_sofort` | SE5.3 | die Eingabezeile schickt jedes Zeichen sofort |
| `autocapitalize_an` | SE5.4 | die Eingabezeile schreibt groß |
| `ziele_klein` | SE5.5 | Knöpfe und Felder sind 20 px hoch |
| `netz_fremde_route` | SE6.1 | die Seite ruft `/favicon.ico` ab |
| `token_in_url` | SE6.1 | das Token steht auch in der Abfrage von `/strom` |
| `token_ganzes_fragment` | SE6.1 | die Seite nimmt das ganze Fragment (mit `t=`) als Token |
| `zeile_testid_ab_eins` | SE7.3 | die Zeilen sind ab 1 statt ab 0 gezählt |
| `cursor_attribut_fehlt` | SE7.3 | `data-cursor` folgt dem Cursor nicht |
| `zustand_attribut_falsch` | SE7.1 | `data-zustand` sagt immer `laeuft`, `data-code` fehlt |
| `kunde_ohne_null` | SE6.3 | „ohne Kunde“ schickt `""` statt `null` |
| `fehler_code_fehlt` | SE7.5 | das Fehlerfeld zeigt den Code nicht |
| `startwahl_ignoriert` | SE6.4 | die Seite liest `Startwahl` nicht |
| `harness_nicht_gefuellt` | SE6.4 | `harness-wahl` bleibt unverändert |
| `route_nicht_gefuellt` | SE6.4 | `route-wahl` bleibt unverändert |
| `kunde_nicht_gefuellt` | SE6.4 | `kunde-wahl` bleibt unverändert |
| `kunde_ohne_kunde_zuerst` | SE6.4 | „ohne Kunde“ steht vor den Kunden |
| `modell_folgt_route_nicht` | SE6.4 | das Modell ist immer das der ersten Route |
| `modell_ohne_auto` | SE6.4 | eine Route ohne Modell ergibt einen leeren Eintrag statt `auto` |
| `modell_beispiele_bleiben` | SE6.4 | die Beispiel-Einträge bleiben nach der `Startwahl` |
| `modell_im_start_falsch` | SE6.4 | `/starten` trägt das Modell der ersten Route statt des gewählten |
| `hinweis_ohne_ansage` | SE3.3 | `osc52_geschrieben` wird nicht angesagt |
| `hinweis_doppelt` | SE3.3 | `osc52_geschrieben` wird zweimal angesagt |
| `hinweis_titel_angesagt` | SE3.3 | ein Hinweis zum Titel wird angesagt |
| `zu_gross_still` | SE3.3 | `zwischenablage_zu_gross` und `nachricht_zu_gross` werden nicht angesagt (Nachtrag 23.11.2026) |
| `zu_gross_fremde_sitzung` | SE3.3 | ein Hinweis zu groß für eine andere Sitzung wird angesagt (Nachtrag 23.11.2026) |
| `hinweis_unbekannt_angesagt` | SE3.3 | ein unbekannter Hinweis wird angesagt (Nachtrag 23.11.2026) |
| `fehler_rahmen_ignoriert` | SE7.5 | der Rahmen `Fehler` setzt das Fehlerfeld nicht |
| `fehler_rahmen_ohne_text` | SE7.5 | der Rahmen `Fehler` setzt den Text nicht |
| `deflate_ignoriert` | SE6.5 | gepackte Rahmen werden als ungepackt gelesen |
| `deflate_kontext_je_rahmen` | SE6.5 | der Deflate-Kontext beginnt mit jedem Rahmen neu |
| `deflate_fehler_still` | SE6.5 | nach `inflate_fehler` bleiben Fehlerfeld und Abbruch aus |
| `fokusfalle_fehlt` | SE2 | Tab verlässt das offene Fenster „Sitzungen“ (Nachtrag 26.11.2026) |
| `f6_ueberspringt_inspektor` | SE2.4 | F6 vom Terminal springt am offenen Inspektor vorbei (Nachtrag 26.11.2026) |
| `platzhalter_sichtbar` | OF8 | ein Bedienweg mit Umfang N steht im Baum (Nachtrag 26.11.2026) |
| `name_ohne_l10` | SE2.2 | das Feld `Name` steht vor L10 im Fenster „Sitzungen“, der Fokus darin (Nachtrag 27.11.2026) |
| `name_an_route` | SE2.2 | `Name` erscheint nur mit einer Route, die Efforts trägt, statt mit `Startwahl` Fassung 2 (Nachtrag 27.11.2026) |
| `effort_an_fassung` | SE2.2 | `Effort` erscheint mit `Startwahl` Fassung 2 auch auf einer Route ohne Efforts (Nachtrag 27.11.2026) |
| `effort_fehlt_ohne_efforts` | SE6.3 | die Start-Struktur trägt auf einer Route ohne Efforts einen Effort statt `null` (Nachtrag 27.11.2026) |
| `leiste_ohne_b80` | OF8 | der Knopf „Leiste ein- und ausblenden“ trägt kein `data-bw` `B80` (Nachtrag 27.11.2026) |
| `umschalt_einfg_als_taste` | SE1.13 | Umschalt+Einfg geht als `Taste` statt als `Einfuegen` (Nachtrag 27.11.2026) |
| `strg_einfg_sendet` | SE1.13 | Strg+Einfg schickt ein Ereignis an das Programm (Nachtrag 27.11.2026) |
| `ereignisliste_ignoriert` | OF8 | die Seite liest die `Ereignisliste` nicht; Bedienwege von L3, L6 und L9 fehlen trotz Liste (Nachtrag 27.11.2026, Ereignisliste) |
| `ereignisliste_fassung_egal` | OF8 | eine `Ereignisliste` mit anderer `fassung` gilt wie Fassung 1 (Nachtrag 27.11.2026, Ereignisliste) |
| `l3_ohne_liste` | OF8 | Fortsetzen, Namen ändern und Endgültig löschen stehen im Menü ohne die Ereignisse von L3 in der Liste (Nachtrag 27.11.2026, Ereignisliste) |
| `ordner_ohne_liste` | OF8 | der Reiter Ordner steht ohne `OrdnerLesen` und `InhaltSuchen` in der Liste (Nachtrag 27.11.2026, Ereignisliste) |
| `freigabe_ohne_liste` | OF8 | Freigeben und Ablehnen stehen am Antrag ohne `Freigabe` in der Liste (Nachtrag 27.11.2026, Ereignisliste) |
| `freigabe_mit_nachweis` | SE6 | das Ereignis `Freigabe` trägt ein Feld `nachweis` (Nachtrag 27.11.2026, Ereignisliste) |
| `loeschen_ohne_rueckfrage` | OF8 | „Endgültig löschen …“ im Menü schickt `Loeschen` ohne die Rückfrage (Nachtrag 27.11.2026, Ereignisliste) |
| `loeschen_ohne_bestaetigung` | SE6 | `Loeschen` trägt keine `bestaetigung` (Nachtrag 27.11.2026, Ereignisliste) |

`eingabezeile_sofort` ruht mit der Eingabezeile (Nachtrag 26.11.2026); `gegenprobe.sh` führt ihn in der Liste `RUHEND` und zählt ihn nicht als überlebt.

## 7. Prüfliste für die Abnahme am Auge (kein Lauf)

Am Mac mit VoiceOver (Safari und Chrome), am Handy mit TalkBack (Chrome, Android) und VoiceOver (Safari, iOS). Je Punkt: gehört, gesehen, Abweichung.
1. Laden mit einer laufenden Sitzung: VoiceOver nennt „Terminal <id>“ und die Beschreibung mit F6. Der Fokusrahmen ist sichtbar.
2. Sitzungsliste mit dem Rotor (Mac) oder Wischen (Handy): „Sitzungen, Liste, 2 Objekte“; jeder Knopf nennt Kennung und „läuft“ oder „beendet · Code …“.
3. Startformular (26.11.: im Fenster „Sitzungen“ hinter „+“): Das Fenster wird als Dialog „Sitzungen“ angesagt, jedes Feld mit seiner Beschriftung; „Starten“ ist ein Knopf; Escape schließt es, und der Fokus steht wieder auf „+“.
4. Im Terminal tippen: Umlaute, `^` plus `e`, `´` plus `e`, AltGr/Wahltaste `@ € { } [ ] \ ~ |` kommen im Programm richtig an; VoiceOver liest das Echo
   nicht doppelt vor.
5. Tab im Terminal bewegt den Fokus nicht; F6 führt in den nächsten Bereich (Inspektor oder Titelleiste), Umschalt+F6 auf den Knopf der gewählten Sitzung (26.11.). Prüfen, dass der Browser F6 an die Seite gibt (Safari, Chrome, Firefox) und dass das App-Fenster F6 nie an das Programm gibt.
6. Eine Ausgabe von 3 Zeilen wird einmal angesagt; eine Dauerausgabe von 30 s flutet nicht (höchstens eine Ansage je Sekunde) und unterbricht das Tippen nicht.
7. Eine Ablehnung (unbekannte Taste) und „Sitzung … beendet“ werden angesagt.
8. Handy: Die Eingabezeile öffnet die Bildschirmtastatur ohne Großschreibung; die Taste „Senden“ der Tastatur schickt; Diktat landet in der Eingabezeile;
   keine waagerechte Leiste bei Hochformat; Tippziele lassen sich treffen. (26.11.) Ruht bis nach dem Pilot, außer „keine waagerechte Leiste“ und „Tippziele“.
9. Der Text im Terminal ist im egui-Fenster und im Browser gleich (Beispiel `umlaute`, mit Auge verglichen).
10. Vergrößern auf 200 % (Mac) und große Schrift (Handy): nichts wird abgeschnitten, keine waagerechte Leiste.

## 8. Fragen und offene Punkte

1. **Deflate.** Die Seite erfährt heute nicht, ob der Dienst Deflate nutzt (`DI` Startdatei `deflate`, Vorgabe true; `BR` reicht die Bytes nur durch).
   Vorschlag: Die Brücke liest `deflate` aus der Startdatei des Dienstes und setzt den Kopf `X-Deflate: 0|1` am Strom; die Attrappe der Brücke im Läufer
   sendet `X-Deflate: 0`. Gegenvorschlag: eine Nachricht des Dienstes am Anfang des Stroms. Alle Fälle laufen heute ohne Deflate; die Attrappe kann kein Deflate.
2. **F6 zum Verlassen des Terminals.** Empfehlung F6/Umschalt+F6 (übliche Taste für den Wechsel zwischen Bereichen, für das Programm ohne Bedeutung im Kern).
   Am Auge zu prüfen, ob jeder Browser F6 an die Seite gibt (Prüfliste Punkt 5). Gegenvorschlag: Strg+F6 oder Esc zweimal schnell (stört vim).
3. **Rolle des Terminals.** Empfehlung `textbox` (ein `textarea` mit `aria-roledescription="Terminal"`): nimmt Komposition und Bildschirmtastatur an und wird
   von VoiceOver und TalkBack als Eingabefeld angesagt. Gegenvorschlag `application` (Tasten gehen am Vorleser vorbei, auf dem Handy schwach unterstützt).
4. **Wahltaste auf dem Mac.** Die Wahltaste liefert Zeichen (Punkt 5.2); „Wahltaste als Meta“ wie im Terminal des Mac fehlt. Soll es eine Einstellung geben?
5. **Hinweise des Kerns** (`osc52_geschrieben`, Titel) haben keine Ansage. Ansagen oder still?
6. **Ansage-Regel** (1000 ms, 5 Zeilen, Vollbild still, Cursorzeile still) ist ein Vorschlag ohne Messung mit Vorleser; die Prüfliste klärt sie.
7. **Text der Ablehnung beim Start.** `BR` antwortet auf `/starten` mit 422 `{"grund"}` ohne `text`; die Prüfstelle `start` liefert aber einen festen Text
   (`DI` DI12 Punkt 4), den das Fehlerfeld zeigen soll. Vorschlag: `BR` reicht `text` in der 422 unverändert mit. Der Fall `se6_starten` hat eine 422 mit und eine ohne `text`.
8. **Woher kommen die Einträge der Auswahlfelder** (Harness, Modell, Route, Kunde)? Vorschlag: aus den Nachrichten `Routen` und `Einstellungen` des Raumkerns.
   Die Attrappe hat feste Einträge; die Fälle wählen nur Werte, die dort stehen.
9. **Einfügen „als Text“.** Der Auftrag nennt Einfügen „als `Text`, Bracketed Paste wie im Kern“. Der Vertrag schickt `Einfuegen` (wie `AB` AB6 und `VT` R1),
   weil nur `Einfuegen` die Klammermarken und die Wandlung der Zeilenumbrüche im Kern bekommt und `Text` Zeilenumbrüche als `steuerzeichen_im_text` ablehnt.
10. **Format von `data-cursor`** (`true`/`false` statt `1`/`0`) ist eine Wahl dieses Vertrags; die Vorführung bestätigt sie für den Drehbuch-Läufer.

## 9. Dateien

- `rust/spec/VERTRAEGE.md` (dieser), `faelle_bauen.py` (außerhalb des Repos; baut beide Sätze; die Rasterrahmen mit `referenz/ra_ref.py`, unveränderte Kopie aus
  der Referenz des Vertrags `rasterauszug` (außerhalb des Repos), SHA-256 `44ce41badb6f6732b503f7bc1355f32202d9a360602857386c2317ca2cd37065`).
- `rust/spec/seite/faelle/` (Datensatz A, sichtbar), `verdeckt/faelle/` (außerhalb des Repos; Datensatz B: andere Sitzungen, Harness, Größen, Texte, Reihenfolgen, Fenster; der
  der Bau sieht ihn nicht).
- Außerhalb des Repos: `laeufer/se_lauf.mjs` (Läufer mit Attrappe der Brücke), `attrappe/index.html` und `attrappe/seite.js` (Attrappe der Seite), `gegenprobe.sh`, `protokoll/` (Läufe).

## Projektentscheide zu Abschnitt 8 (20.11.2026, nach Abnahme des Vertrags)

1. Deflate: Die Brücke setzt am Ereignisstrom `X-Deflate: 0|1` (an den Vertrag `bruecke` gegeben). Fälle mit Deflate folgen, sobald die Brücke es trägt.
2. F6 und Umschalt+F6 verlassen das Terminal: angenommen. Ob jeder Browser F6 an die Seite gibt, prüft die Abnahme am Auge.
3. Rolle des Terminals: `textbox` (`textarea` mit `aria-roledescription`), nicht `application`: angenommen.
4. Wahltaste am Mac: Vorgabe bleibt „liefert Zeichen“ (deutsche Belegung braucht sie für `@`, `[`, `{`). „Wahltaste als Meta“ ist später eine
   Einstellung, nicht im Durchstich.
5. Hinweise des Kerns: Ein Schreiben in die Zwischenablage aus dem Programm (`osc52_geschrieben`) wird einmal höflich angesagt, weil der Mensch es
   wissen soll; Titeländerungen bleiben still.
6. Ansage-Regel (1000 ms, 5 Zeilen): bleibt Vorschlag; die Abnahme am Auge mit VoiceOver misst sie.
7. Ablehnung beim Start: Die Brücke reicht `code` und `text` (an den Vertrag `bruecke` gegeben); `fehler-code` und `fehler-text` zeigen beides.
8. Startwahl: Der Dienst schickt die Nachricht `Startwahl` (Harness-Tabelle, Routen, Kunden aus der Einstellungsdatei; an den Vertrag `dienst` gegeben).
9. Einfügen als `Einfuegen` nach `AB` AB6 und `VT` R1: angenommen.
10. `data-cursor` mit `true`/`false`: mit der Vorführung bestätigt.

## Nachtrag 20.11.2026

Sechs neue Fälle je Satz (Fälle 35 bis 40, beide Sätze je 40): `se6_startwahl`, `se6_modell_auto`, `se3_hinweis_osc52`, `se3_fehler_rahmen`, `se4_deflate`,
`se4_deflate_fehler`. Der Läufer kennt dazu den Fallschlüssel `deflate` (der Strom meldet `X-Deflate: 1`), den Schritt `Fehler` (Rahmen 0x08) und in `Testid`
die Felder `optionen` (genau diese Liste) und `gewaehlt`. Die Attrappe der Seite liest `Startwahl`, `Hinweis`, `Fehler` und gepackte Rahmen (eigener kleiner
Inflater mit Kontext). Die Fälle mit Deflate packen mit `ra_ref.Verbindung(True).verpacken`. Alle 34 früheren Fallateien blieben Byte für Byte gleich.

## Projektentscheide nach dem Bau der Seite (20.11.2026)

Die gebaute Seite (Zweig, Stand vom 20.11.2026) besteht beide Fallsätze im kopflosen Browser am Mac ohne Wiederholung: 34 von 34 sichtbar
und 34 von 34 verdeckt. Zu ihren offenen Punkten:

1. **Modelle im Startformular:** `Startwahl` trägt heute keine Modelle, und die Einstellungsdatei der Fassung 1 kennt keine. Das Feld `modell-wahl`
   bleibt ein Auswahlfeld mit Beispiel-Einträgen. Mit Fassung 2 der Verträge `start` und `einstellungen` (Modell je Route) bekommt `Startwahl` die Modelle je
   Route. Dann füllt die Seite `modell-wahl` daraus. Das kommt als ein Nachtrag zusammen mit dem Nachtrag der `start.*`-Codes.
2. **Feste Beispiel-Einträge bis zur ersten `Startwahl`:** Sie bleiben, solange die Fälle keine `Startwahl` schicken. Der Nachtrag aus Punkt 1 ergänzt
   Fälle mit `Startwahl`. Danach fallen die festen Einträge weg.
3. **Kein Fall prüft bisher** `Startwahl`, `Hinweis` (`osc52_geschrieben`), `X-Deflate: 1` und den Rahmen `Fehler`. Fälle dafür kommen mit demselben
   Nachtrag; `X-Deflate: 1` braucht dazu Deflate in der Attrappe des Läufers.
4. **Kein selbsttätiges Neuverbinden** und **kein selbsttätiger Wechsel** in eine neu gestartete Sitzung: Beides gilt so. Der Fokus folgt nur einer
   Handlung (SE2.1). Ein Knopf „Neu verbinden“ ist nicht Teil des Durchstichs.

## Nachtrag 26.11.2026: Folgen der Entscheide für Fälle und Mutanten

Grundlage: `rust/spec/VERTRAEGE.md` Fassung 2 (Entscheide G1 bis G10, F1 bis F4, E1 bis E8). Kein Fall und kein Mutant wird gelöscht. Was ruht, bleibt
im Fallsatz und läuft wieder, wenn sein Bedienweg kommt. Fallbau, Läufer und Attrappe der Seite (außerhalb des Repos) werden nachgezogen,
bevor die umgebaute Browser-Ansicht gegen die Fälle läuft.

**Fälle, die sich ändern** (sichtbarer Satz, der verdeckte entsprechend):

| Fall | Änderung | Regel |
|---|---|---|
| `se2_start_ohne_sitzung` | Fokus nach dem Laden auf „+“ (`neue-sitzung`) statt auf `Harness` | SE2.1 |
| `se2_tab_folge` | neue Tab-Folge ohne Eingabezeile und ohne festes Startformular; ein zweiter Teil prüft die Halte im Fenster „Sitzungen“ und die Rückkehr auf „+“ | SE2.2 |
| `se2_wechsel` | F6 und Umschalt+F6 nach der Bereichsfolge, wo der Fall sie nutzt | SE2.4 |
| `se3_baum` | Dialog `Sitzungen` mit `listbox` und `form`; keine Eingabezeile; Knopf `Neue Sitzung` | SE3.1 |
| `se6_starten`, `se6_startwahl`, `se6_modell_auto` | vor dem Absenden „+“ klicken; Felder im Fenster; die Start-Struktur bleibt Fassung 1, bis L10 gilt | SE6.3, SE6.4 |
| `se7_selektoren` | neue Kennungen aus SE7 Punkt 2; `eingabe` und `eingabe-senden` fehlen im Pilot | SE7.2, SE7.4 |

**Fälle, die ruhen** (bis die Eingabezeile mit der Chat-Ansicht zurückkommt, B37 und B79): `se5_eingabezeile`. Von `se5_tastatur_attribute` ruht nur
der Teil der Eingabezeile, der Teil des Terminals läuft weiter.

**Mutanten, die ruhen**, mit ihren Fällen: `eingabezeile_sofort` (SE5.3) und der Teil von `autocapitalize_an` für die Eingabezeile (SE5.4).
`f6_fehlt` (SE2.4) und `fokus_start_dokument` (SE2.1) bleiben und prüfen die neue Form.

**Neue Fälle** (vor dem Bau als ausstehend geführt, erst nach dem Umbau grün):
- `se2_sitzungen_fenster`: Öffnen über „+“, Fokus im ersten Feld des Formulars, Fokusfalle im Fenster, Escape schließt und der Fokus steht auf „+“.
- `se2_bereiche`: F6 und Umschalt+F6 durch Titelleiste, Leiste, Terminal und Inspektor, mit offenem und geschlossenem Inspektor.
- `se7_nur_angebunden`: keine Kennung eines Bedienwegs mit Umfang N im Baum (`rust/spec/VERTRAEGE.md` OF7, OF8).
- Dazu die neuen Mutanten `fokusfalle_fehlt` (Tab verlässt das offene Fenster), `f6_ueberspringt_inspektor` (F6 vom Terminal springt am offenen Inspektor
  vorbei) und `platzhalter_sichtbar` (ein Bedienweg mit Umfang N steht im Baum).

Fälle für die Lücken L1 bis L11 (`rust/spec/VERTRAEGE.md` Abschnitt 4) kommen mit den Nachträgen der Verträge `zustandskern` und `dienst`.

## Nachtrag 27.11.2026: Fälle zur Ereignisliste der Verbindung

Grundlage: Vertrag `dienst`, „Nachtrag 27.11.2026: Ereignisse des Dienstes beim Verbinden“ (DI-E5). Die Seite zeigt einen Bedienweg der Lücken
L3, L6 (Entscheiden) und L9 nur, wenn die `Ereignisliste` der Verbindung sein Ereignis nennt (`rust/spec/VERTRAEGE.md` OF8). Kein Fall wird gelöscht; je Satz
kommen vier Fälle dazu, die Mutanten stehen in Abschnitt 6.

| Fall | Prüfung | Regel |
|---|---|---|
| `se9_ereignisse_sitzung` | Liste mit den Ereignissen von L3, ohne `Freigabe`: das Menü der beendeten Sitzung (Umschalt+F10) nennt Fortsetzen, Namen ändern und Endgültig löschen; `Loeschen` mit `bestaetigung` erst nach der Rückfrage; ein Antrag steht ohne Knöpfe | OF8, SE2 |
| `se9_ereignisse_freigabe` | Liste mit `Freigabe`: Freigeben und Ablehnen stehen am Antrag; `Freigabe` ohne `nachweis`; ohne L3 fehlen Fortsetzen und Endgültig löschen | OF8, SE6 |
| `se9_ereignisse_ordner` | Liste mit `OrdnerLesen` und `InhaltSuchen`, Sitzung mit `ordner`: der Reiter Ordner steht und schickt `OrdnerLesen` mit leerem `pfad` | OF8 |
| `se9_ereignisse_fehlen` | ohne Liste (Satz B) oder mit `fassung: 2` (Satz A): kein Bedienweg von L3, kein Reiter Ordner, keine Knöpfe am Antrag | OF8 |

Die Rückfrage beim Löschen sagt: „Die Sitzung verschwindet aus der Liste. Dein Gespräch wird mit gelöscht. Arbeitsordner und Protokoll bleiben
erhalten.“ (Vertrag `dienst` DI-E4).

## Nachtrag 29.11.2026: Modellwahl beim Start

Grundlage: Vertrag `dienst`, Nachtrag „Modellwahl beim Start (28.11.2026)“, Punkte 3, 3a und 5, und Vertrag `modellwahl`, Abschnitt 5. Der Dienst
entscheidet beim Start eines Menschen den Rückfall und trägt ihn an der Sitzung in die `Sitzungsliste` ein. Kein bestehender Fall und keine bestehende
Erwartung ändert sich; die neuen Fälle heißen `se10_modellwahl_*`.

**Regel.**

1. **Feld der Liste.** Ein Eintrag der `Sitzungsliste` kann `modellwahl: {"hinweis": <Hinweis>, "weg": "ohne_effort" | "neutraler_effort"}` tragen,
   nach der Wahl der Werkbank dazu `"wahl": "werkbank"`. Ohne das Feld, und wenn es kein Objekt ist, zeigt die Seite die Sitzung wie bisher: kein Hinweis,
   kein `title`, derselbe Name.
2. **Ruhiger Hinweis.** Mit dem Feld trägt die Zeile der Sitzung (B10) eine dritte, gedämpfte Zeile `sitzung-hinweis-<kennung>` mit dem kurzen Hinweis.
   Der Name des Knopfs endet mit `, <kurzer Hinweis>`. Keine neue Fläche, keine Ansage und keine Kurzmeldung.
3. **Grund auf Nachfrage.** Der Grund im Klartext steht als `title` am Knopf der Zeile (Tooltip; im Barrierebaum die Beschreibung) und im Fenster
   „Sitzungen“ (B68): Ist dort eine Sitzung mit dem Feld gewählt, steht unter der Liste `sitzung-modellgrund` mit „Start angepasst: <Grund>“. Die Option
   der Sitzung in der Liste endet mit ` · <kurzer Hinweis>`.
4. **Grund.** Der Grund besteht aus dem Satz des Hinweises (unbekannt: der allgemeine Satz), nach der Wahl der Werkbank dem Satz
   „Modell von der Werkbank gewählt.“ und dem Satz des Wegs (unbekannt: keiner), getrennt durch ein Leerzeichen.
5. **Ablehnung.** Die Ablehnung `{"grund": <Hinweis>, "code": "modellwahl.kein_waehlbares_modell", "text": "kein waehlbares Modell"}` (Antwort 422 auf
   `/starten` oder Rahmen 0x07) erscheint wie jede Ablehnung nach SE3 Punkt 3 und SE7 Punkt 5: Ansage `Abgelehnt: <Text>`, Fehlerfeld sichtbar,
   `fehler-code` der Code unverändert. Der Text ist der Klartext je `grund`; ein unbekannter oder fehlender `grund` gibt den allgemeinen Text.
6. **Nie ein roher Wert.** Weder ein Hinweis noch ein Weg noch der `text` des Dienstes erscheinen als Text, `title` oder Name. Nur `fehler-code` trägt
   den Code der Ablehnung, wie bei jeder Ablehnung.
7. Die Wörter stehen in `rust/crates/ansicht/src/woerter.rs`, die Regel in `rust/crates/ansicht/src/modellwahl.rs`. Das App-Fenster liest dieselben
   Wörter; ob und wo es den Hinweis zeigt, ist offen (Bedarf an das Crate `fenster`).

**Texte (wörtlich).**

| Lage | Text |
|---|---|
| kurzer Hinweis | „Von der Werkbank angepasst“ |
| kurzer Hinweis mit `wahl: werkbank` | „Modell von der Werkbank gewählt“ |
| Überschrift im Fenster | „Start angepasst:“ |
| `modellwahl.nicht_geprueft` | „Die Werkbank konnte die Modelle noch nicht prüfen.“ |
| `modellwahl.keine_waehlbar` | „Gerade ist kein Modell wählbar.“ |
| `modellwahl.modell_nicht_waehlbar` | „Das gewählte Modell ist nicht wählbar.“ |
| `modellwahl.effort_nicht_waehlbar` | „Die gewählte Denkstufe ist bei diesem Modell nicht wählbar.“ |
| unbekannter Hinweis | „Die Werkbank hat Modell oder Denkstufe angepasst.“ |
| `wahl: werkbank` | „Modell von der Werkbank gewählt.“ |
| Weg `ohne_effort` | „Die Denkstufe ist die Vorgabe des Programms.“ |
| Weg `neutraler_effort` | „Die Denkstufe ist aus.“ |
| Ablehnung, `grund` `modellwahl.nicht_geprueft` | „Kein Modell wählbar: Die Werkbank konnte die Modelle noch nicht prüfen. Bitte später noch einmal starten.“ |
| Ablehnung, `grund` `modellwahl.keine_waehlbar` | „Kein Modell wählbar: Für dieses Programm ist gerade keines verfügbar.“ |
| Ablehnung, `grund` `modellwahl.modell_nicht_waehlbar` | „Kein Modell wählbar: Das gewählte Modell ist nicht wählbar, und kein anderes passt.“ |
| Ablehnung, `grund` `modellwahl.effort_nicht_waehlbar` | „Kein Modell wählbar: Kein Modell passt zur gewählten Denkstufe.“ |
| Ablehnung, anderer oder fehlender `grund` | „Kein Modell wählbar. Die Sitzung wurde nicht gestartet.“ |

Beispiel: `{"hinweis": "modellwahl.modell_nicht_waehlbar", "weg": "ohne_effort", "wahl": "werkbank"}` gibt den Grund „Das gewählte Modell ist nicht
wählbar. Modell von der Werkbank gewählt. Die Denkstufe ist die Vorgabe des Programms.“

**Fälle** (sichtbarer Satz; seit Teil 2 steht je Fall eine Fassung mit Datensatz B im verdeckten Satz des Vertragspakets):

| Fall | Prüfung | Regel |
|---|---|---|
| `se10_modellwahl_nicht_geprueft` | Hinweis `modellwahl.nicht_geprueft`, Weg `ohne_effort`: kurzer Hinweis, `title`, Name, Grund im Fenster; kein roher Wert | SE3, SE7 |
| `se10_modellwahl_keine_waehlbar` | Hinweis `modellwahl.keine_waehlbar`, Weg `neutraler_effort`, ebenso | SE3, SE7 |
| `se10_modellwahl_modell_nicht_waehlbar` | Hinweis `modellwahl.modell_nicht_waehlbar`, Weg `ohne_effort`, ebenso | SE3, SE7 |
| `se10_modellwahl_effort_nicht_waehlbar` | Hinweis `modellwahl.effort_nicht_waehlbar`, Weg `neutraler_effort`, ebenso | SE3, SE7 |
| `se10_modellwahl_wege` | beide Wege mit demselben Hinweis an zwei Sitzungen, je ein eigener Satz | SE3, SE7 |
| `se10_modellwahl_werkbank` | `wahl: werkbank`: kurzer Hinweis „Modell von der Werkbank gewählt“, der Grund nennt die Wahl | SE3, SE7 |
| `se10_modellwahl_unbekannt` | unbekannte Werte: allgemeiner Satz, kein Satz zum Weg, kein roher Wert | SE3, SE7 |
| `se10_modellwahl_ohne_feld` | ohne Feld wie bisher (kein Hinweis, kein `title`, Name gleich); ein Feld, das kein Objekt ist, bleibt still; eine spätere Liste ohne Feld nimmt den Hinweis weg | SE3, SE7 |
| `se10_modellwahl_kein_modell` | die Ablehnung je `grund` (vier Hinweise und ein unbekannter): Ansage, Fehlerfeld, `fehler-code` unverändert, Klartext; weder `grund` noch der Text des Dienstes erscheinen | SE3, SE7 |

**Gegenproben** (Mutanten der Ansicht, nicht der Attrappe; je eine Kopie des Crates `ansicht`, gebaut nach `rust/ansicht/bauen.sh --aus`). Jeder Mutant
macht Einheitstests des Crates und Fälle `se10_*` rot; die gemessenen Zeilen stehen im Ergebnis des Baus.

| Mutant | Regel | Änderung | rot (gemessen 29.11.2026) |
|---|---|---|---|
| `hinweis_verschluckt` | Punkt 1 bis 3 | das Feld `modellwahl` wird nicht gelesen, die Seite zeigt nichts | 3 Einheitstests (`the_field_modellwahl_stands_per_session_and_a_list_without_it_clears_it`, `each_hint_and_way_has_its_own_sentence`, `the_choice_of_the_workbench_has_its_own_hint`); 8 von 9 Fällen `se10_*`, je Schritt 3 „`sitzung-hinweis-…`: 0 Elemente statt 1“ |
| `roher_code` | Punkt 5, 6 | die Ablehnung zeigt den `grund` als Text, der Grund an der Sitzung den Hinweis als Code | 4 Einheitstests, darunter `the_rejection_without_a_choosable_model_has_a_text_per_reason`; 8 von 9 Fällen `se10_*`, etwa `se10_modellwahl_kein_modell` Schritt 9 (Ansage `Abgelehnt: modellwahl.nicht_geprueft`) |
| `ablehnung_still` | Punkt 5 | die Ablehnung `modellwahl.kein_waehlbares_modell` erscheint nicht (keine Ansage, kein Fehlerfeld) | 1 Einheitstest (`the_rejection_without_a_choosable_model_has_a_text_per_reason`); `se10_modellwahl_kein_modell` Schritt 9 (Ansagen leer) |

Seit Teil 2 kennt die Attrappe der Seite (Vertragspaket, außerhalb des Repos) das Feld und die Ablehnung. Sie besteht die Fälle `se10_*` in beiden Sätzen;
dieselben drei Mutanten stehen dort auch als Mutanten der Attrappe (`gegenprobe.sh`).

### Teil 2: Fehlerfeld im Blick

**Regel.**

8. **Ganz im Blick.** Nach jeder Ablehnung eines Starts (Antwort 422 auf `/starten`, jeder Code, auch `modellwahl.kein_waehlbares_modell`), nach einem
   gescheiterten Start (keine Verbindung, anderer Status) und nach einer Ablehnung im Strom (Rahmen 0x07) liegt das Fehlerfeld `fehler` ganz im Blick,
   ohne dass der Mensch scrollt: im Fenster und in jeder Fläche davor, die abschneidet oder scrollt. Das gilt im Fenster „Sitzungen“ (B68, B71) und auf
   der Bühne, bei 1280 × 800 und bei Handybreite.
9. **Kleinste Bewegung.** Die Seite holt das Feld selbst in den Blick (`scrollIntoView` mit `block: nearest` und `inline: nearest`, ohne Animation).
   Ein schon sichtbares Feld bewegt sich nicht. Kommt dieselbe Ablehnung noch einmal, holt die Seite das Feld wieder in den Blick.
10. **Entscheidung.** Das Feld bleibt unter „Starten“. Begründung: Das hält Gestalt und Selektoren und wirkt auch nach Enter in einem oberen Feld, wo eine
    Meldung über „Starten“ selbst außer Sicht läge.
11. Im Crate zählt `Kern::fehler_nr` die Ablehnungen; die Oberfläche scrollt, wenn die Zahl nach einem Schritt gewachsen ist. `Wirkung` bleibt, wie sie ist,
    weil das Crate `fenster` sie vollständig abgleicht.

Der Läufer prüft das mit dem Schritt `ImBlick` (Abschnitt Schritte); er scrollt dafür selbst nicht.

**Fälle:**

| Fall | Prüfung | Regel |
|---|---|---|
| `se10_ablehnung_im_blick_breit` | 1280 × 800, Fenster „Sitzungen“: nach „Starten“ die Ablehnung `modellwahl.kein_waehlbares_modell`, nach Enter im Feld „Arbeitsordner“ die Ablehnung `start.harness_unbekannt`; je Ansage, Fehlerfeld, Code und Text, `ImBlick` | SE3, SE7 |
| `se10_ablehnung_im_blick_handy` | dasselbe bei 375 × 667 mit Berührung; danach Escape und eine Ablehnung im Strom (`taste_unbekannt`), das Fehlerfeld der Bühne `ImBlick` | SE3, SE5, SE7 |

**Gegenproben:**

| Mutant | Regel | Änderung | rot (gemessen 29.11.2026) |
|---|---|---|---|
| `ablehnung_ausser_sicht` | Punkt 8, 9 | `Kern::fehler_nr` wächst nicht, die Seite scrollt nach einer Ablehnung nicht | 1 Einheitstest (`every_rejection_of_a_start_asks_to_bring_the_error_field_into_sight`); `se10_ablehnung_im_blick_breit` Schritt 11 („ImBlick fehler: unten 13 px ausser Sicht (form#start.fenster-spalte.form-spalte)“) und `se10_ablehnung_im_blick_handy` Schritt 13 (unten 18 px außer Sicht im Fenster, 104 px in der Formularspalte) |
| `ablehnung_ausser_sicht_ansicht` | Punkt 9 | dasselbe allein in der Oberfläche: der Kern zählt, die Seite scrollt nie | keine Einheitstests (die Regel liegt im DOM); dieselben zwei Fälle, dieselben Schritte |

Als Mutant der Attrappe heißt `ablehnung_ausser_sicht`: Die Attrappe scrollt das Fehlerfeld nicht in den Blick. Er macht
`se10_ablehnung_im_blick_handy` Schritt 27 rot (das Fehlerfeld der Bühne nach der Ablehnung im Strom liegt unten 189 px außer Sicht); im Fenster der
Attrappe passt das Feld auch ohne Scrollen in den Blick.

## Nachtrag 29.11.2026: Kein `auto` im Feld „Modell“ (SE6.4)

Grundlage: Entscheid des Orchestrators vom 29.11.2026, kein Modellname mit `auto` als eigenem Glied ist je wählbar; Vertrag `dienst`,
„Nachtrag: Kein Modell mit `auto` als Glied und wählbare Modelle in der `Startwahl` (29.11.2026)“, Punkt 3 (Feld `modelle`); Vertrag 1,
Abschnitt „Modell `auto`“ („Fehlt `modell` an der Cloud-Route, füllt die Seite nicht `auto` ein“). Dieser Nachtrag ändert SE6.4; sonst gilt
alles unverändert.

1. **Feld „Modell“ (`modell-wahl`).** Trägt die gewählte Route ein Modell, bleibt es der eine Eintrag. Trägt sie keines, bietet das Feld die
   Namen aus `routen[].modelle` der `Startwahl` für den gewählten Harness an, in ihrer Reihenfolge; die Wahl bleibt, wenn es ihren Eintrag
   noch gibt, sonst ist der erste gewählt. Ein Name mit `auto` als eigenem Glied steht nie dort; die Seite lässt ihn als zweite Linie weg,
   obwohl der Dienst ihn nie schickt. Gibt es keinen Namen (das Feld fehlt, der Harness fehlt darin, oder die Liste ist leer), steht dort
   genau ein Eintrag „kein Modell“ mit leerem Wert. Ein Wechsel der Route oder des Harness füllt das Feld neu.
   alt: „`modell-wahl` bleibt ein Auswahlfeld mit **genau einem** Eintrag: dem Modell der gewählten Route, bei `null` dem Eintrag `auto`; er
   ist gewählt.“
2. **Absenden ohne Modell.** Steht nur „kein Modell“ im Feld, schickt Absenden kein `POST /starten`. Das Fehlerfeld zeigt den Code
   `modellwahl.kein_waehlbares_modell` (der Code des Dienstes für dasselbe Ende) und den Text „Für diese Route ist gerade kein Modell
   wählbar“; die Ansage sagt den Text, und das Fehlerfeld kommt wie nach einer Ablehnung ins Blickfeld (B71, `Kern::fehler_nr`). Ein Start trägt nie `auto` und nie `null` als Modell. Gebaut: `Startform::modell_fehlt`,
   `Kern::kein_modell` (`rust/crates/ansicht/src/start.rs`, `kern.rs`; die Prüfung im Absenden in `fenster.rs`).
3. **Geänderte Fälle.** In `se6_modell_auto` und `se6_route_ohne_effort` sind nur die `auto`-Schritte geändert: Ein Schritt `Testid` für
   `modell-wahl` mit dem Eintrag `auto` erwartet jetzt den Eintrag „kein Modell“, und ein Schritt `Starts` mit einem Start mit `modell`
   `auto` erwartet jetzt keinen Start (`[]`). Name und Beschreibung der Fälle sind unverändert. Alle anderen Fälle bleiben Byte für Byte
   gleich. alt: Die Schritte erwarteten den Eintrag `auto` und einen Start mit `"modell": "auto"`.
4. **Neue Fälle** (je Satz): `se6_modelle_der_route` (die Namen der Route für den gewählten Harness, das erste gewählt, kein Name mit
   `auto`-Glied, ein Harness ohne Namen zeigt „kein Modell“, der Start trägt das gewählte Modell) und `se6_kein_modell_sendet_nichts`
   (leere Liste: kein Start, Fehlerfeld mit Code und Text, Ansage; danach startet eine Route mit Modell).
5. **Mutanten.** `modell_ohne_auto` heißt jetzt `modell_doch_auto`: Eine Route ohne wählbares Modell zeigt den Eintrag `auto` statt „kein
   Modell“ und schickt damit einen Start mit `auto`. alt: „`modell_ohne_auto` | SE6.4 | eine Route ohne Modell ergibt einen leeren Eintrag
   statt `auto`“. Neu: `leer_sendet` (Absenden ohne wählbares Modell schickt doch einen Start) und `modelle_ignoriert` (die Seite liest
   `routen[].modelle` nicht). Kein Mutant fällt weg.

## Nachtrag 29.11.2026: „Nicht gestartet“ und der Fuß des Fensters bei Handybreite

Grundlage: Entscheid des Orchestrators vom 29.11.2026: Lehnt die Seite selbst ab, steht im Fehlerfeld nicht „Abgelehnt“, sondern „Nicht gestartet“
und der Grund; „Abgelehnt“ bleibt für Antworten des Dienstes. Dazu der Befund, dass bei 375 px im Fuß des Fensters „Sitzungen“ die Texte von
„Beenden“, „Fortsetzen“ und „Schließen“ aus ihren Knöpfen ragen und ohne Lücke aneinanderstoßen. Dieser Nachtrag ändert SE3 Punkt 3, den Nachtrag
„Kein `auto` im Feld „Modell“ (SE6.4)“ Punkt 2 und B68, B71 in `rust/spec/VERTRAEGE.md`; sonst gilt alles unverändert.

**Regel.**

1. **Überschrift des Fehlerfelds.** Das Fehlerfeld `fehler` trägt vor Code und Text eine Überschrift `fehler-marke` (für den Vorleser verborgen, wie
   bisher). Sie heißt „Abgelehnt“, wenn der Dienst geantwortet hat: Antwort 422 auf `/starten` (jeder Code, auch
   `modellwahl.kein_waehlbares_modell`), Rahmen 0x07, jede andere Antwort und jedes andere Ende, das bisher das Fehlerfeld füllt. Sie heißt
   „Nicht gestartet“, wenn die Seite den Start selbst ablehnt und nichts an den Dienst geht.
2. **Eigene Ablehnungen der Seite.** Heute gibt es genau eine: Absenden, wenn im Feld „Modell“ nur „kein Modell“ steht (SE6.4, Punkt 2 des Nachtrags
   „Kein `auto`“). Das Fehlerfeld zeigt „Nicht gestartet“, den Grund „Für diese Route ist gerade kein Modell wählbar“ und den Code
   `modellwahl.kein_waehlbares_modell`; die Ansage ist `Nicht gestartet: Für diese Route ist gerade kein Modell wählbar`. Das Feld kommt wie bisher
   ganz in den Blick (B71, Regel 8 und 9).
   alt (Nachtrag „Kein `auto`“, Punkt 2): „die Ansage sagt den Text“, also `Für diese Route ist gerade kein Modell wählbar` ohne Vorsatz, unter der
   Überschrift „Abgelehnt“.
3. **Was keine eigene Ablehnung ist.** Gesucht im Code der Seite nach jedem Weg ins Fehlerfeld ohne Antwort 422 und ohne Rahmen 0x07: kein
   Anschluss beim Start (Code `netz`, Text „Start gescheitert“), ein anderer Status (`http_<n>`), Rahmen 0x08 („Verbindung mit Fehler beendet“) und ein
   nicht lesbares Bild (`inflate_fehler`, `rahmen_zu_gross`, SE6 Punkt 5). Keiner davon lehnt einen Start der Seite ab: Bei `netz` kann der Dienst den
   Start schon erhalten haben, die übrigen betreffen eine laufende Verbindung. Sie behalten Überschrift, Text und Ansage wie bisher; ob sie eine eigene
   Überschrift bekommen, ist offen (Abschnitt 8, Punkt 11).
4. **Fuß des Fensters „Sitzungen“ bei Handybreite** (bis 900 px, B68). Die Zeile der gewählten Sitzung (`fenster-info`) steht allein in der ersten
   Reihe und kürzt sich mit „…“. „Beenden“, „Fortsetzen“ und „Schließen“ stehen darunter rechts, jeder in der vollen Breite seines Textes, mit 8 px
   Lücke. Passt eine Reihe nicht, bricht sie zwischen zwei Knöpfen um. Nichts ist quer scrollbar, kein Text ragt aus seinem Knopf. Bei 1280 px bleibt
   der Fuß, wie er ist. Die Regel steht in `rust/ansicht/ansicht.css` (`.fenster-fuss` in der Regel für Handybreite).
5. Die Wörter stehen in `rust/crates/ansicht/src/woerter.rs` (`ABGELEHNT`, `NICHT_GESTARTET`), die Wahl der Überschrift in `Kern::fehler_marke`
   (`rust/crates/ansicht/src/kern.rs`). Das App-Fenster zeigt dieselbe Überschrift aus `Kern::fehler_marke` vor Text und Code. alt: „Das
   App-Fenster zeigt keine Überschrift und bleibt, wie es ist.“

**Texte (wörtlich).**

| Lage | Überschrift `fehler-marke` | Ansage |
|---|---|---|
| Antwort des Dienstes (422, Rahmen 0x07) | „Abgelehnt“ | `Abgelehnt: <Text>` (unverändert) |
| Absenden ohne wählbares Modell | „Nicht gestartet“ | `Nicht gestartet: Für diese Route ist gerade kein Modell wählbar` |

**Geänderter Fall** (Grund: Entscheid des Orchestrators vom 29.11.2026, eigene Ablehnung heißt „Nicht gestartet“):

- `se6_kein_modell_sendet_nichts`, Schritt 13 (`Ansagen`): alt `["Für diese Route ist gerade kein Modell wählbar"]`, neu
  `["Nicht gestartet: Für diese Route ist gerade kein Modell wählbar"]`. Neu ist Schritt 17 (`Testid` `fehler-marke` mit dem Text „Nicht gestartet“);
  die Schritte danach rücken um eins. Name und Beschreibung bleiben. Alle anderen Fälle bleiben Byte für Byte gleich.

**Neue Fälle** (je Satz):

| Fall | Prüfung | Regel |
|---|---|---|
| `se10_nicht_gestartet_oder_abgelehnt` | eigene Ablehnung („Nicht gestartet“, Ansage, kein Start, `ImBlick`), danach eine Antwort 422 des Dienstes mit demselben Code („Abgelehnt“), wieder die eigene Ablehnung, ein Rahmen 0x07 („Abgelehnt“) und ein Erfolg, der das Feld ausblendet | SE3, SE6, SE7 |
| `se5_fuss_handy` | 375 × 667 mit Berührung und der Ereignisliste des Dienstes (damit „Fortsetzen“ da ist): Fuß des Fensters ohne gewählte Sitzung und mit einer laufenden, danach bei 360 px; je `Luecke` (mindestens 4 px) und `Layout` ohne Querscrollen | SE5, SE7 |

**Gegenproben** (Mutanten der Ansicht, je ein eigener Bau nach `rust/ansicht/bauen.sh --aus`, und gleichnamige Mutanten der Attrappe):

| Mutant | Regel | Änderung | rot (gemessen 29.11.2026) |
|---|---|---|---|
| `selbst_abgelehnt` | Punkt 1, 2 | die Seite zeigt „Abgelehnt“ für die eigene Ablehnung (Überschrift und Ansage) | 2 Einheitstests (`without_a_model_the_error_field_says_so`, `only_a_refusal_of_the_view_itself_is_not_started_every_answer_of_the_service_is_rejected`); `se6_kein_modell_sendet_nichts` Schritt 13 und `se10_nicht_gestartet_oder_abgelehnt` Schritt 12 (Ansage `Abgelehnt: Für diese Route ist gerade kein Modell wählbar`) |
| `dienst_nicht_gestartet` | Punkt 1 | eine Antwort des Dienstes zeigt „Nicht gestartet“ | 1 Einheitstest (`only_a_refusal_of_the_view_itself_is_not_started_every_answer_of_the_service_is_rejected`); `se10_nicht_gestartet_oder_abgelehnt` Schritt 22 („`fehler-marke`: Text „Nicht gestartet“ statt „Abgelehnt““) |
| `fuss_ohne_luecke` | Punkt 4 | der Fuß ohne die Regel für Handybreite (Ansicht) oder mit schrumpfenden Knöpfen ohne Lücke (Attrappe) | keine Einheitstests (die Regel liegt im CSS); `se5_fuss_handy` Schritt 6 (die Texte der drei Knöpfe ragen 20, 27 und 24 px hinaus, Abstand −12 und −19 px statt mindestens 4 px) |

Offener Punkt 11 (Abschnitt 8, hier geführt): Überschrift für `netz`, `http_<n>`, Rahmen 0x08 und ein nicht lesbares Bild. Heute „Abgelehnt“, obwohl
dort kein Dienst einen Start ablehnt; „Nicht gestartet“ wäre bei `netz` womöglich falsch, weil der Start den Dienst erreicht haben kann.

## Nachtrag 29.11.2026: „Keine Antwort“

Grundlage: Entscheid des Orchestrators vom 29.11.2026 zum offenen Punkt 11: Bei einem Netzfehler beim Start (`netz`, Status 0), bei `http_<n>` und beim
Rahmen 0x08 steht im Fehlerfeld weder „Abgelehnt“ noch „Nicht gestartet“, denn niemand hat abgelehnt. Dort steht „Keine Antwort“ mit dem Satz, dass
die Liste der Sitzungen zeigt, ob der Start ankam. Dieser Nachtrag ändert SE3 Punkt 3, SE7 Punkt 5, Punkt 1 und 3 des Nachtrags „Nicht gestartet“
und B71 in `rust/spec/VERTRAEGE.md`; sonst gilt alles unverändert. Der offene Punkt 11 ist damit entschieden.

**Regel.**

1. **Keine Antwort.** Kein Anschluss beim Start (`fetch` scheitert, Code `netz`), ein anderer Status von `/starten` als 200 und 422 (Code `http_<n>`)
   und der Rahmen 0x08 `Fehler` (Code aus `fehler`) zeigen im Fehlerfeld die Überschrift `fehler-marke` „Keine Antwort“, den Code unverändert und den
   Text „Ob der Start ankam, zeigt die Liste der Sitzungen.“ Die Ansage ist `Keine Antwort: Ob der Start ankam, zeigt die Liste der Sitzungen.` Das
   Feld kommt wie nach einer Ablehnung ganz in den Blick (B71, `Kern::fehler_nr`), auch nach dem Rahmen 0x08.
   alt: Text „Start gescheitert“ und Ansage `Start gescheitert` (`netz`, `http_<n>`); beim Rahmen 0x08 Text „Verbindung mit Fehler beendet“ ohne Ansage
   und ohne Bewegung ins Blickfeld; Überschrift in allen drei Fällen „Abgelehnt“.
2. **Antworten des Dienstes** (422 auf `/starten`, Rahmen 0x07) bleiben „Abgelehnt“ mit Ansage `Abgelehnt: <Text>`; die eigene Ablehnung der Seite
   bleibt „Nicht gestartet“. Ein Rahmen 0x08 ohne Feld `fehler` ändert nichts.
3. **Nicht lesbares Bild** (`inflate_fehler`, `rahmen_zu_gross`, SE6 Punkt 5): unverändert. Überschrift „Abgelehnt“, Text „Bild der Verbindung nicht
   lesbar“, der Strom bricht ab, Ansage „Verbindung getrennt“. Grund: Das Bild ist keine Antwort auf einen Start. Der Satz zur Liste der Sitzungen
   führte dort in die Irre, und es kam etwas an, nur nicht lesbar; „Keine Antwort“ wäre ebenso ungenau wie „Abgelehnt“. Eine eigene Überschrift
   dafür ist eine neue Frage (Abschnitt 8, Punkt 12).
4. Die Wörter stehen in `rust/crates/ansicht/src/woerter.rs` (`KEINE_ANTWORT`, `OB_DER_START_ANKAM`), der Weg in `Kern::keine_antwort`
   (`rust/crates/ansicht/src/kern.rs`, aus `Kern::start_antwort` und dem Rahmen 0x08). Das App-Fenster zeigt dieselbe Überschrift aus
   `Kern::fehler_marke` vor Text und Code. alt: „Das App-Fenster zeigt keine Überschrift; es zeigt den neuen Text mit dem Code wie bisher
   („{text} ({code})“).“

**Texte (wörtlich).**

| Lage | Überschrift `fehler-marke` | Text `fehler-text` | Ansage |
|---|---|---|---|
| kein Anschluss beim Start (`netz`), anderer Status (`http_<n>`), Rahmen 0x08 | „Keine Antwort“ | „Ob der Start ankam, zeigt die Liste der Sitzungen.“ | `Keine Antwort: Ob der Start ankam, zeigt die Liste der Sitzungen.` |
| Antwort des Dienstes (422, Rahmen 0x07) | „Abgelehnt“ | Text der Ablehnung (SE3 Punkt 3) | `Abgelehnt: <Text>` (unverändert) |
| Absenden ohne wählbares Modell | „Nicht gestartet“ | „Für diese Route ist gerade kein Modell wählbar“ | `Nicht gestartet: Für diese Route ist gerade kein Modell wählbar` (unverändert) |
| nicht lesbares Bild | „Abgelehnt“ | „Bild der Verbindung nicht lesbar“ | `Verbindung getrennt` (unverändert) |

**Läufer.** Ein Eintrag `{"status": 0}` in `starten` bricht die Verbindung von `POST /starten` ohne Antwort ab; die Seite sieht einen Netzfehler.
Der Start zählt in `Starts`, weil er den Dienst erreicht hat.

**Geänderter Fall** (Grund: Entscheid des Orchestrators vom 29.11.2026, der Rahmen 0x08 heißt „Keine Antwort“):

- `se3_fehler_rahmen`: Schritt 7 (`Testid` `fehler-text`) alt „Verbindung mit Fehler beendet“, neu „Ob der Start ankam, zeigt die Liste der
  Sitzungen.“. Neu sind Schritt 8 (`Testid` `fehler-marke` „Keine Antwort“), Schritt 9 (`Ansagen` `["Keine Antwort: Ob der Start ankam, zeigt die
  Liste der Sitzungen."]`) und Schritt 10 (`ImBlick` `fehler`); `StromEnde` und die Ansage „Verbindung getrennt“ rücken auf 11 und 12. Die
  Beschreibung nennt Überschrift und Ansage. Alle anderen Fälle bleiben Byte für Byte gleich; kein anderer Fall prüft `netz`, `http_<n>` oder den
  Rahmen 0x08.

**Neue Fälle** (je Satz):

| Fall | Prüfung | Regel |
|---|---|---|
| `se10_keine_antwort_netz` | bei 375 × 667 mit Berührung: ein Start, dessen Verbindung ohne Antwort abbricht (der Start ging hinaus; „Keine Antwort“, Code `netz`, Satz, Ansage, `ImBlick`), danach eine Antwort 422 („Abgelehnt“) und ein Erfolg, der das Feld ausblendet | SE3, SE6, SE7 |
| `se10_keine_antwort_http` | ein Start mit Status 503 („Keine Antwort“, Code `http_503`, Satz, Ansage, `ImBlick`), nach dem Schließen des Fensters ein Rahmen 0x07 („Abgelehnt“) und ein Rahmen 0x08 („Keine Antwort“ mit seinem Code, Satz, Ansage, `ImBlick`) | SE3, SE6, SE7 |

**Gegenproben** (Mutanten der Ansicht, je ein eigener Bau nach `rust/ansicht/bauen.sh --aus`, und gleichnamige Mutanten der Attrappe):

| Mutant | Regel | Änderung | rot (gemessen 29.11.2026) |
|---|---|---|---|
| `netz_abgelehnt` | Punkt 1 | ein Netzfehler (und jede andere fehlende Antwort) zeigt „Abgelehnt“, Überschrift und Ansage | 2 Einheitstests (`without_an_answer_the_error_field_says_keine_antwort_and_points_to_the_list`, `only_a_refusal_of_the_view_itself_is_not_started_every_answer_of_the_service_is_rejected`); `se10_keine_antwort_netz` Schritt 12 und `se10_keine_antwort_http` Schritt 11 (Ansage `Abgelehnt: Ob der Start ankam, zeigt die Liste der Sitzungen.`), `se3_fehler_rahmen` Schritt 8 („`fehler-marke`: Text „Abgelehnt“ statt „Keine Antwort““) |
| `antwort_keine_antwort` | Punkt 2 | eine Antwort des Dienstes zeigt „Keine Antwort“ | dieselben 2 Einheitstests; `se10_keine_antwort_netz` Schritt 21, `se10_keine_antwort_http` Schritt 20 und `se10_nicht_gestartet_oder_abgelehnt` Schritt 22 („`fehler-marke`: Text „Keine Antwort“ statt „Abgelehnt““) |

Die bestehenden Mutanten `fehler_rahmen_ignoriert` und `fehler_rahmen_ohne_text` der Attrappe gelten weiter; sie werden in
`se3_fehler_rahmen` und `se10_keine_antwort_http` rot.

Offener Punkt 12 (Abschnitt 8, hier geführt): eigene Überschrift für ein nicht lesbares Bild (`inflate_fehler`, `rahmen_zu_gross`); heute „Abgelehnt“.

## Nachtrag 29.11.2026: Start-Kennung (SE6 Punkt 6)

Grundlage: Vertrag `bruecke`, Abschnitt 19, und Vertrag `dienst`, Nachtrag „Start-Kennung“. Ein doppelter Start wäre ein zweiter Agent ohne Wissen
der Person; Brücke und Dienst nehmen dieselbe Kennung darum nur einmal an und geben beim zweiten Mal dieselbe Antwort.

**SE6 Punkt 6 (neu).** Jedes `POST /starten` trägt den Kopf **`X-Start-Kennung`**: 32 Kleinbuchstaben-Hex aus 16 Byte Zufall des Browsers
(`crypto.getRandomValues`). Die Seite erzeugt die Kennung **einmal je Start**:
1. Sie behält die Kennung, solange der Start keine **entschiedene** Antwort hat: keine Antwort (`netz`) oder ein Status außer 200 und 422. Schickt
   die Person denselben Start noch einmal (dieselbe Start-Struktur), wiederholt die Seite dieselbe Anfrage mit derselben Kennung. Kam der erste
   Start an, bekommt die Wiederholung seine Antwort, und keine zweite Sitzung entsteht.
2. Nach einer Antwort 200 oder 422 ist die Kennung verbraucht: derselbe Inhalt noch einmal ist ein neuer Start mit neuer Kennung.
3. Eine geänderte Start-Struktur bekommt eine neue Kennung, auch ohne entschiedene Antwort davor.
4. Gibt der Browser keinen Zufall, geht der Start ohne Kopf hinaus, wie vor dem Nachtrag.
Fehlerfeld, Ansagen und Texte ändern sich nicht. Die Kennung steht nie in der Adresse und nie im Körper.

**Läufer.** Die Attrappe der Brücke schreibt den Kopf `X-Start-Kennung` jedes `POST /starten` auf (`null` ohne Kopf). Neuer Schritt:

| `art` | Felder | Prüfung |
|---|---|---|
| `StartKennungen` | `erwartet` (Liste von Marken oder `null`) | die Kennungen der Starts seit der letzten Prüfung als Muster: gleiche Marke heißt gleiche Kennung, verschiedene Marken verschiedene Kennungen, jede Kennung 32 Kleinbuchstaben-Hex; `null` heißt ohne Kopf; wartet höchstens 3 s auf die Zahl der Starts |

**Neuer Fall** (die bestehenden Fälle bleiben Byte für Byte gleich):

| Fall | Prüfung | Regel |
|---|---|---|
| `se11_start_kennung` | sieben Starts mit den Antworten keine, 503, 200, 200, keine, keine, 422: die ersten drei mit derselben Kennung, der vierte (nach 200) mit neuer, der fünfte mit neuer, der sechste nach geändertem Arbeitsordner mit neuer, der siebte (derselbe geänderte Start) wieder mit der sechsten; Muster `a a a b c d d` | SE6 |

Fassung B (verdeckt) prüft dasselbe bei 390 × 844 mit Berührung, Status 502 und anderen Werten.

**Gegenproben** (Mutanten der Ansicht, je ein eigener Bau nach `rust/ansicht/bauen.sh --aus`, und gleichnamige Mutanten der Attrappe):

| Mutant | Änderung |
|---|---|
| `kennung_neu_je_klick` | die Seite erzeugt beim Wiederholen derselben Anfrage eine neue Kennung |
| `kennung_bleibt` | die Kennung bleibt auch nach einer entschiedenen Antwort |
| `kennung_fehlt` (nur Attrappe) | der Start geht ohne Kopf hinaus |

Rot (gemessen 29.11.2026): `kennung_neu_je_klick` macht den Einheitstest `without_a_decided_answer_the_same_start_keeps_its_identifier` rot und
`se11_start_kennung` Schritt 41 („Start 2: Marke a hat eine neue Kennung; Start 3: Marke a hat eine neue Kennung; Start 7: Marke d hat eine neue
Kennung“); `kennung_bleibt` denselben Einheitstest und Schritt 41 („Start 4: dieselbe Kennung wie Marke a statt einer neuen (b)“). Die Attrappe:
`Gegenprobe: 69 Mutanten, 0 ueberlebt, 0 Aufbaufehler`.

## Nachtrag 29.11.2026: Die Start-Kennung ist Pflicht (SE6 Punkt 6)

Grundlage: Vertrag `bruecke` Abschnitt 20 und Vertrag `dienst`, Nachtrag „Die Start-Kennung ist Pflicht“. Projektentscheid vom 29.11.2026: Ohne
Kennung lehnen Brücke und Dienst den Start ab (mit dem Zug der Pflicht, Vertrag `bruecke` Abschnitt 20). Die Seite startet ohne Zufall schon ab
diesem Nachtrag nicht mehr. Das ändert SE6 Punkt 6, Unterpunkt 4:

- alt: „4. Gibt der Browser keinen Zufall, geht der Start ohne Kopf hinaus, wie vor dem Nachtrag.“
- neu: 4. Gibt der Browser keinen Zufall (`crypto.getRandomValues` fehlt oder wirft), geht **kein** `POST /starten` hinaus. Das Fehlerfeld zeigt
  unter der Überschrift „Nicht gestartet“ den Code `start_kennung.kein_zufall` mit dem Text „Kein Zufall für die Start-Kennung“, und angesagt
  wird „Nicht gestartet: Kein Zufall für die Start-Kennung“. Das Fehlerfeld kommt in den Blick wie bei einer Ablehnung (B71). Die Seite merkt sich
  keine Kennung; gibt der Browser später Zufall, ist der nächste Start ein gewöhnlicher Start.
- **Bau.** Die öffentliche Methode `Kern::kein_zufall` (`rust/crates/ansicht/src/kern.rs`, nach dem Vorbild von `Kern::kein_modell`) füllt das
  Fehlerfeld und gibt die Ansage; Code und Text sind `ansicht::woerter::KEIN_ZUFALL_CODE` und `ansicht::woerter::KEIN_ZUFALL`.
- **App-Fenster.** Das App-Fenster (`rust/crates/fenster`) verhält sich ohne Zufall des Systems ebenso und nimmt dieselbe Methode und dieselben
  Wörter. alt (Kommentar in `rust/crates/fenster/src/fenster.rs`): „Without randomness of the system the start goes without it.“

**Läufer.** Neuer Schlüssel des Falls: `ohne_zufall` (`true`): Vor dem Laden der Seite ersetzt der Läufer `crypto.getRandomValues` durch eine
Funktion, die wirft. Dass kein Start kam, prüfen die bestehenden Schritte `Starts` mit `erwartet` `[]` und `StartKennungen` mit `[]`.

**Neuer Fall** (die bestehenden Fälle bleiben Byte für Byte gleich):

| Fall | Prüfung | Regel |
|---|---|---|
| `se11_start_ohne_zufall` | ohne Zufall zweimal „Starten“: kein `POST /starten`, das Fehlerfeld zeigt „Nicht gestartet“ mit `start_kennung.kein_zufall` und dem Text, die Ansage nennt ihn | SE6 |

Fassung B (verdeckt) prüft dasselbe bei 390 × 844 mit Berührung.

**Gegenprobe** `ohne_zufall_gestartet` (Mutant der Ansicht und gleichnamiger Mutant der Attrappe): Ohne Zufall geht der Start trotzdem hinaus,
mit oder ohne Kopf. Rot werden müssen der Einheitstest `without_randomness_there_is_no_start` und `se11_start_ohne_zufall`.

## Nachtrag 16.12.2026: Client des App-Fensters (DI-L11)

Grundlage: Vertrag `dienst`, DI-L11 Punkte 1 bis 10 und der dortige Nachtrag zum Kanalnamen; Vertrag `peerkanal` Fassung 1, Abschnitt „Client
verbinden“ und Nachtrag „Unix-Seite“; `rust/spec/VERTRAEGE.md` OF14 Punkt 2 und Lücke L11. Entscheid des Orchestrators vom 16.12.2026: Der Client steht in
diesem Vertrag, weil der Vertrag `dienst` nur die Seite des Servers festlegt und das App-Fenster eine Ansicht dieses Vertrags ist. Den Kanalnamen
legt allein der Nachtrag zum Kanalnamen in DI-L11 fest; dieser Abschnitt verweist nur darauf.

1. **Start.** `werkbank-fenster` ohne Argument verbindet sich über den lokalen Weg. `werkbank-fenster --startdatei <datei>` nimmt eine andere
   Startdatei des Dienstes. Die Attrappen (`--attrappe`, `--bilder`) bleiben unverändert und nutzen den lokalen Weg nie.
2. **Ort.** Unter Linux und macOS ist der Weg `<socket.ordner>/fenster.sock`. `socket.ordner` kommt aus der Startdatei des Dienstes; ohne
   `--startdatei` ist das `/etc/werkbank/kern.json`, die Datei des Pakets für Linux. Unter Windows ist der Weg `\\.\pipe\` mit dem Kanal nach dem
   Nachtrag zum Kanalnamen. Der Kanal kommt aus `peerkanal::kanal::fenster`, die eine Quelle für das Fenster und für den Schreiber der Startdatei; `kanal_windows` des
   Fensters ruft `peerkanal::kanal::fenster_windows`. Die Funktion hasht die eigene SID genau so, wie `winsys::Sid::text` sie liefert (großes `S`,
   dezimal), ohne Kleinschreibung. Unter Linux und macOS gibt `peerkanal::kanal::fenster` den Namen `fenster` zurück, den das Fenster als
   `KANAL_UNIX` nimmt. alt: Das Fenster bildet den Namen selbst nach derselben Regel: sha256 über die eigene SID genau so, wie
   `winsys::Sid::text` sie liefert (großes `S`, dezimal), ohne Kleinschreibung (mit `formate::kette::sha256_hex`). Prüfwert: `S-1-5-21-1-2-3-1001` ergibt
   `werkbank-fenster-c169ebe52e9c0ba4`. Unter Windows liest das Fenster ohne `--startdatei` die Startdatei aus Punkt 10.
3. **Abgleich mit der Startdatei.** Liest das Fenster eine Startdatei, muss `lokal.kanal` der selbst gebildete Name sein. Fehlt `lokal`, gibt es
   keinen lokalen Weg. In beiden Fällen geht kein Byte an einen Server.
4. **Ordner (Unix).** Das Fenster legt den Ordner nie an und ändert ihn nie. Es prüft nur: ein Ordner, kein Link, Besitzer die eigene effektive
   uid, Modus genau 0700 (wie DI2 Punkte 1 bis 3). Fehlt der Ordner, läuft kein Dienst.
5. **Prüfung des Servers vor dem ersten Rahmen** (DI-L11 Punkt 3). Das Fenster verbindet mit `peerkanal::verbinden` und der erwarteten Kennung des
   eigenen Kontos: unter Linux die effektive uid aus `/proc/self/status` (Zeile `Uid:`, zweite Zahl), vom Kernel gelesen, nie aus der Umgebung;
   unter Windows die `TokenUser`-SID des eigenen Tokens (`peerkanal::eigene_sid`). `peerkanal` vergleicht sie unter Unix mit der uid des Servers
   aus `SO_PEERCRED` oder `LOCAL_PEERCRED`, unter Windows mit dem Besitzer der Pipe-Instanz. Vor dieser Prüfung geht kein Byte hinaus, auch kein
   Hallo. Lässt sich eine Kennung nicht bestimmen, gilt sie als falsch (fail closed).
6. **Danach** spricht die Verbindung die Rahmen dieses Vertrags und des Vertrags `dienst` (Abschnitt 5): Ereignisse der Ansicht als Art 1, vom
   Dienst die Arten 5 bis 8, wie der Strom der Brücke. Rasterrahmen sind gepackt, wie `deflate` der Startdatei sagt; fehlt der Schlüssel, gilt die
   Vorgabe `true` des Vertrags `dienst`. Welche Bedienwege das Fenster zeigt, folgt wie in der Browser-Ansicht aus den Nachrichten des
   Dienstes (`Kern::luecken`), dazu L11 selbst (OF8).
7. **Meldung bei Ablehnung.** Jede Ablehnung endet vor dem Fenster mit genau einer Zeile auf stderr in der Form
   `werkbank-fenster: <Satz> (Code <Code>)` und einem eigenen Exitcode. Unter Windows zeigt dieselbe Zeile das Meldungsfenster von OF14 Punkt 9,
   bei Code 75 und 77 unter denselben Bedingungen wie bei Code 69. Es gibt keinen Knopf, der den Dienst startet; den Dienst startet das Paket
   (unter Linux die Benutzer-Unit, unter Windows der Eintrag bei der Anmeldung).

| Code | Exit | Anlass | Satz |
|---|---|---|---|
| `lokal.startdatei` | 2 | Startdatei fehlt, ist nicht lesbar, größer als 65 536 Byte oder ohne gültiges `socket.ordner` (Unix) | Die Startdatei des Dienstes fehlt, ist nicht lesbar oder ungueltig. Darum verbindet sich das Fenster nicht. |
| `lokal.fehlt` | 2 | die Startdatei hat kein `lokal`; unter Windows auch: die Startdatei aus Punkt 10 oder ein Ordner darüber fehlt | Die Startdatei des Dienstes fehlt oder nennt keinen lokalen Weg. Darum verbindet sich das Fenster nicht. |
| `lokal.startdatei_rechte` | 77 | Windows: die Startdatei aus Punkt 10 ist nicht so geschützt, wie das Paket sie anlegt | Die Startdatei des Dienstes ist nicht so geschuetzt, wie das Paket sie anlegt. Darum verbindet sich das Fenster nicht. |
| `lokal.nicht_erreichbar` | 75 | kein Ordner, kein Socket, keine Pipe (`pk.nicht_erreichbar`) | Der Dienst laeuft nicht. Melde dich ab und wieder an. |
| `lokal.kanal_abweichend` | 77 | `lokal.kanal` ist nicht der eigene Name | Die Startdatei des Dienstes nennt einen anderen Kanal als das Fenster. Darum verbindet sich das Fenster nicht. |
| `lokal.eigene_kennung` | 77 | die eigene uid oder SID ist nicht messbar | Das Fenster kann die Kennung des eigenen Kontos nicht bestimmen. Darum verbindet es sich nicht. |
| `lokal.ordner_rechte` | 77 | der Ordner ist kein eigener Ordner 0700 oder ein Link | Der Ordner des lokalen Wegs gehoert nicht allein dem eigenen Konto. Darum verbindet sich das Fenster nicht. |
| `lokal.zugriff_verweigert` | 77 | `pk.zugriff_verweigert` | Das System verweigert den Zugriff auf den lokalen Weg. Darum verbindet sich das Fenster nicht. |
| `lokal.server_unmessbar` | 77 | `pk.server_unmessbar` | Die Kennung des Dienstes laesst sich nicht pruefen. Darum verbindet sich das Fenster nicht. |
| `lokal.falscher_server` | 77 | `pk.falscher_server`, auch ein vorbelegter Name eines anderen Kontos | Am lokalen Weg wartet ein Programm eines anderen Kontos. Darum verbindet sich das Fenster nicht. |
| `lokal.abgewiesen` | 77 | `pk.abgewiesen`: der Dienst schloss nach dem Hallo ohne Antwort | Der Dienst hat die Verbindung des Fensters abgewiesen. Darum verbindet sich das Fenster nicht. |

   Jeder andere Code von `peerkanal` gilt als `lokal.nicht_erreichbar`; auch dann geht kein Rahmen hinaus. Die Sätze sind ASCII wie die übrigen
   Zeilen des Fensters auf stderr. Grund für zwei Exitcodes: 75 (`EX_TEMPFAIL`) heißt „später noch einmal“, 77 (`EX_NOPERM`) heißt „eine Prüfung
   lehnt ab“; ein Skript unterscheidet so einen fehlenden Dienst von einem fremden Server.
8. **Grenze.** Ein vorbelegter Name unter Windows ist ein Ausfall, kein Durchgriff: Der Dienst endet dann mit Exitcode 3, und das Fenster meldet
   `lokal.falscher_server` oder `lokal.zugriff_verweigert`. Unter macOS misst das Fenster die eigene uid in diesem Stand nicht; es meldet
   `lokal.eigene_kennung` (fail closed), bis `peerkanal` eine Auskunft für die eigene uid hat.
9. **Prüfung.** Einheitstests in `rust/crates/fenster/src/lokal.rs` mit einem Server von `peerkanal` in einem Ordner 0700 unter dem
   Temp-Ordner des Systems, nie im Arbeitsbaum: der eigene Server (Verbindung, erste Nachricht kommt an, das erste Ereignis kommt als Art 1 an),
   ein Server mit anderer Kennung und ein vorbelegter Name (beide `lokal.falscher_server`, beim Server kommt kein Byte an), kein Server
   (`lokal.nicht_erreichbar`), Ordnerrechte, Startdatei und Kanal sowie der Prüfwert des Kanals. Einen Server eines fremden Kontos stellt ein
   Konto nicht her; die Tests nennen dafür eine andere erwartete Kennung (Naht `lokal::verbinden`), wie die Tests von `peerkanal`.

10. **Startdatei unter Windows** (Nachtrag 16.12.2026, Entscheid des Orchestrators vom 16.12.2026). Den Ort legt der Vertrag `paket` fest; sein
    Inhaber bestätigt ihn dort. Ohne `--startdatei` liest das Fenster `<ProgramData>\agent-workbench\lauf\<SID>\kern.json`, den Ordner der
    Person, in dem auch `lauf.json` liegt.
    - `<ProgramData>` kommt aus `winsys::programmdaten`, `<SID>` aus der `TokenUser`-SID des eigenen Tokens (`winsys::eigene_sid`, Text
      `winsys::Sid::text`). Beides kommt nie aus der Umgebung oder einem Argument. `lauf` bildet denselben Ordner auf demselben Weg
      (`lauf/src/ablauf_win.rs`, `ort`). `winsys::programmdaten` liest den Rohwert der Registry statt `SHGetKnownFolderPath(FOLDERID_ProgramData)`:
      Dieser Aufruf folgt `%SystemDrive%` des Prozesses (gemessen in einer VM am 02.12.2026, Doku von `winsys::programmdaten`).
    - Die SID von `winsys` muss die SID sein, die das Fenster vom Server erwartet (`peerkanal::eigene_sid`). Weichen beide ab, meldet das Fenster
      `lokal.eigene_kennung`.
    - Prüfung wie bei den Dateien von `lauf`: die Ebene `<ProgramData>\agent-workbench` mit `winsys::eltern_oeffnen`, der Ordner der Person und die
      Datei mit `winsys::verwaltet_oeffnen` (kein Reparse-Punkt, keine Umlenkung, dasselbe Volume wie der Ordner von Windows, Besitzer die
      Administratoren oder `SYSTEM`, die Person liest nur). Ebene und Ordner bleiben offen, bis die Datei gelesen ist. Zusätzlich muss die Liste
      der Datei genau die des Pakets sein: geschützt und genau `(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<SID>)`, ohne Flags, ohne vierten Eintrag.
    - Ablehnungen: Fehlt die Datei, der Ordner der Person oder die Ebene, meldet das Fenster `lokal.fehlt` (Exit 2). Jeder Befund der Prüfung
      (Besitzer, Liste, Umlenkung, Volume, Art) ist `lokal.startdatei_rechte` (Exit 77). Jeder andere Fehler ist `lokal.startdatei` (Exit 2). In
      jedem Fall geht kein Byte an einen Server.
    - **Warum `lokal.fehlt` und nicht die Vorgabe `deflate: true`:** Das Paket legt die Datei an, bevor der Dienst startet. Fehlt sie, lief der
      Dienst nicht in der Form des Pakets, und ein Wert für `deflate` wäre geraten. Mit der Vorgabe könnten die Raster falsch ankommen, ohne dass
      eine Prüfung anschlägt. Ein Fehlen ist also kein Grund, ohne Datei zu verbinden (fail closed).
    - **Warum ein eigener Code mit Exit 77:** Ein Befund an Besitzer oder Liste ist eine Prüfung, die ablehnt, wie `lokal.ordner_rechte` unter Unix.
      Ein Skript unterscheidet so eine fehlende Installation (2) von einer veränderten Datei (77).
    - Mit `--startdatei` liest das Fenster die genannte Datei ohne diese Prüfung, wie bisher. Die Prüfung des Servers aus Punkt 5 gilt auch dann.
    - Prüfung: Einheitstests in `lokal.rs` (`mod windows_datei`) mit einem System des Tests nach dem Muster von `lauf` laufen auf jedem System: eine
      gute Datei, ein falscher Besitzer und jede abweichende Liste, eine fehlende Datei und ein abweichender Kanal. Unter Windows prüft
      `mod pipe` zusätzlich die echten Aufrufe von `winsys` an einem Ordner unter dem Temp-Ordner: Eine fehlende Ebene ergibt `lokal.fehlt`, und
      Dateien des eigenen Kontos ergeben `lokal.startdatei_rechte`. Unter Unix ändert sich nichts.
