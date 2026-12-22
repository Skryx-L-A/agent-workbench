# Vertrag `seite`, Teil Oberfläche: Gestalt der heutigen Werkbank (A157, A63, A118)

Stand 26.11.2026, Fassung 2. Sie ersetzt die Fassung vom 23.11.2026. Grundlage sind die Entscheide des Betreibers vom 26.11.2026
(`oberflaeche-entscheide-2026-11-26.md` in der Planung, außerhalb des Repos; Kennungen G1 bis G10, F1 bis F4, E1 bis E8). Jede Regel nennt ihren Entscheid.

Dieser Teil legt fest, **wie die Oberfläche aussieht, welche Bedienwege sie hat und was sie dafür vom Kern und vom Dienst braucht**. Das Verhalten
(Tastatur, Fokus, Vorleser, Text, Netz, Selektoren) legt `rust/spec/VERTRAEGE.md` in diesem Ordner fest (SE1 bis SE7). Beide Teile gelten zusammen.

## 0. Gegenstand und Grundsatz

1. **Zwei Ansichten, eine Liste der Bedienwege.** Es gibt zwei Ansichten mit derselben Gestalt, demselben Zustandskern und derselben Liste der Bedienwege
   (Abschnitt 2):
   - **App-Fenster** (egui), mit der Terminalansicht. Es ist die Oberfläche des Pilots (E5). Regeln dafür stehen in OF14.
   - **Browser-Ansicht** (Dioxus-web, Crate `rust/crates/ansicht/`, Ordner `rust/ansicht/`). Sie dient M1, also der Vorführung und Schritt I (E6).
     Nach M1 ruht sie bis nach dem Pilot.
2. **Grundsatz (Betreiber, wörtlich):** „ich finde das was sich von der jetzigen ansicht unterscheidet gefällt mir an der jetzigen ansicht besser“.
   Wo eine Ansicht von der heutigen Mac-App abweicht, gilt die heutige Mac-App. Ausdrückliche Ausnahmen sind die Farbwahl (OF3), die Einstellungen
   (OF9) und später die Verbrauchsansicht (F4).
3. **Vorlage** sind die Bilder der heutigen Mac-App in `the previous implementation/` (`haupt-orchestrator-*.png`, `haupt-worker-*.png`,
   `haupt-workerliste-*.png`, `inspektor-*.png`, `sitzungsfenster-*.png`, `einstellungen-*.png`). Ihr Code wird nicht übernommen, auch nicht der
   von Electron. Beide liefern nur Bedienwege, Maße, Farben und Texte.
4. **Pilot und danach:** Jeder Bedienweg trägt in Abschnitt 2 den Umfang **Pilot**, **nach dem Pilot** oder **entfällt**. Im Pilot ist nur zu sehen,
   was zum Pilot gehört und angebunden ist (OF8).
5. „Gemessen“ heißt: mit einem genannten Lauf belegt. „Hergeleitet“ heißt: aus Code oder Bild gelesen, ohne eigenen Lauf.

## 1. Regeln

### OF1 Aufbau wie die heutige Mac-App (A157; G3, G5, G7, G8)

1. Die Oberfläche hat drei Bereiche: die **Titelleiste** über der ganzen Breite, die **Leiste** links und die **Mitte**. Rechts liegt der **Inspektor**.
   Er ist einklappbar und in der Vorgabe zu (G5).
2. Die **Titelleiste** ist eine Zeile (G3):
   - links der Knopf zum Ein- und Ausblenden der Leiste;
   - dann der Projektname fett, darunter klein „Harness · Modell · Ordner“ der gewählten Sitzung (B02);
   - rechts die Statuspille „N laufen“ (B26), Orchestrator/Worker (B27), der Inspektor-Knopf (B04) und das Zahnrad (B28).
   - Das Freigabe-Abzeichen (B03) erscheint nur bei einer offenen Anfrage (G4).
   - Es gibt keinen eigenen Inhaltskopf und keine Brotkrume.
   - Der Umschalter Code/Agents erscheint erst mit der Agents-Ansicht nach dem Pilot (B01).
3. Die **Leiste** zeigt die Sitzungen nach Projektordner, mit dem Kopf und „+“ (B08), dem Projektnamen als kleiner grauer Überschrift mit Zahl (B09) und
   den Sitzungszeilen (B10). Im Fuß stehen „N Worker laufen“ (B22) und das Zahnrad (B23) (G8).
4. Die **Mitte** zeigt in der Ansicht „Orchestrator“ genau ein Terminal-Pane über die ganze Fläche. In der Ansicht „Worker“ zeigt sie die Panes
   der Worker der gewählten Sitzung gekachelt (B27, B30). Über dem Terminal steht keine Werkzeugzeile:
   - Den Tab-Streifen gibt es nur in der Ansicht „Worker“, und auch dort erst, wenn mehr Worker laufen, als eine Kachelform fasst (B30 bis B33, G7).
   - Die Editorzeile kommt nach dem Pilot (B58 bis B64).
   - **Kacheln** (Projektentscheid, 27.11.2026): jede Kachel 8 px Eckenrundung und 24 px Kopfzeile, zwischen zwei Kacheln 4 px Fuge im Grund der Bühne, die aktive Kachel 2 px Rahmen innen, nur wenn mehr als eine Kachel da ist; in hell und dunkel, gekachelt und gezoomt. Der Grund der Bühne hebt sich im dunklen Thema sichtbar vom Terminal ab: grau dunkel #292a2a (Grund der Leiste der heutigen App, gemessen; deren Fuge #1f2020 hat zum Terminal #1e1e1e nur 1,02:1), blauschwarz #1b1e22 (derselbe Abstand auf #101216), hell #ffffff. Der Rahmen nimmt unter macOS die Akzentfarbe des Systems (`AccentColor`, wo der Browser sie kennt), sonst den Akzent des Themas wie das App-Fenster: hell #3478f6, grau dunkel #5e94f8, blauschwarz #0070e0.
5. Der **Inspektor** hat Symbolreiter wie heute: Schild (Freigaben, B56), Ordner (B52), Uhr (Aktivität) und Blatt mit Lupe (Protokolle). Im Pilot gibt es
   nur Freigaben und Ordner (B51).
6. Das **Fenster „Sitzungen“** öffnet sich in der Oberfläche über „+“ (F1, B68). Es steht nie fest in einer Spalte.
7. **Gleiche Wörter:** Beide Ansichten nehmen ihre Wörter aus einer Tabelle, `rust/crates/ansicht/src/woerter.rs` (Modul `ansicht::woerter`). Wo die
   heutige App ein Wort hat, gilt es: „Programm“ statt „Harness“ an jedem sichtbaren Feld, „Denkstufe“ statt „Effort“ im Fenster „Sitzungen“, „Programme und Modelle“, „Beenden“ auch im Kontextmenü,
   die Schriftgröße in „Punkt“. Die Herkunft einer eigenen Wahl heißt in beiden Ansichten „du“ (Projektentscheid, 27.11.2026).
- Prüfmittel: Bilder 1280 px hell und dunkel neben den Vorlagebildern, Prüfung am Auge (OF13).

### OF2 Flächig, Maße wie heute (G1)

1. **Flächig:** Die Leiste ist eine abgesetzte Fläche mit eigenem Grund. Mitte und Inspektor schließen ohne Fuge und ohne Karte an. Es gibt keinen
   dunkleren Grund zwischen den Bereichen.
2. **Maße:** Höhe der Titelleiste, Breite der Leiste, Höhe von Sitzungszeile, Projektzeile und Pane-Kopf, Radien von Knöpfen, Feldern und gewählter
   Zeile, Innenränder und Abstände folgen den Vorlagebildern.
   - Die Werte stehen als Variablen an einer Stelle: in `ansicht.css` für die Browser-Ansicht und in einem Stilmodul für das App-Fenster.
     Beide Ansichten nutzen dieselben Zahlen.
   - Wer sie festlegt, misst sie an den Vorlagebildern. Die Bilder sind Retina, 2 Pixel sind 1 Punkt.
3. **Breiten ziehen:** Leiste und Inspektor lassen sich in der Breite ziehen (B24, B57). Die Grenzen sind: Leiste 180 bis 400 px, Inspektor 260 bis 560 px.
   Die Mitte behält mindestens 480 px. Die Breiten werden je Gerät gemerkt (L8).
- Prüfmittel: `gleichheit.sh` (Browser), Bilder 1280 px neben den Vorlagebildern, Prüfung am Auge.

### OF3 Farben: Vorgabe wie heute, alles wählbar (G2)

1. **Vorgabe wie heute:** Das dunkle Thema ist neutral grau ohne Blaustich, das Terminal ist in beiden Themen dunkel. Die Rollenfarben (`fenster`,
   `grund`, `leiste`, `erhoben`, `linie`, `schrift`, `gedaempft`, Akzent, Zustandsfarben) für grau dunkel und hell werden an den Vorlagebildern gemessen.
   Sie stehen als Variablen an derselben Stelle wie die Maße (OF2 Punkt 2).
2. **Drei Wahlen, frei mischbar** (Einstellungen, Seite Aussehen, B77):
   - Thema: wie das System, hell oder dunkel (Vorgabe: wie das System).
   - Farbsatz des dunklen Themas: grau (Vorgabe) oder blauschwarz.
   - Terminal: dunkel (Vorgabe), hell oder wie das Thema.
3. **Blauschwarz** sind die Rollenfarben der Fassung vom 23.11.2026: `fenster` #0b0d10, `grund` #101216, `leiste` #171a20, `erhoben` #1e232b,
   `linie` #262b34, `schrift` #d8dee9, `gedaempft` #8b93a1. Akzent und Zustandsfarben bleiben wie dort.
4. **Helles Terminal** ist die Palette der Fassung vom 23.11.2026 (`ansicht.css:36-39`, Grund `erhoben`).
5. Jede Kombination hält einen Kontrast von mindestens 4,5:1 zwischen Schrift und Grund und mindestens 3:1 für Bedienelemente.
- Prüfmittel: Bilder aller sechs Kombinationen aus Thema und Terminal bei 1280 px, Kontrastmessung je Rollenfarbe (Liste im Ergebnis), Prüfung am Auge.

### OF4 Schrift

1. Grundschrift ist die Systemschrift in der Größe der Vorlage. Die Stufen sind Projektname in der Titelleiste, Grundtext und kleine Zusatzzeile.
   Im App-Fenster gilt das heute unter Windows: Segoe UI aus dem Ordner `Fonts` des Systems (OF14 Punkt 10). Unter macOS und Linux und in
   allen Bildern und Tests nimmt das Fenster seine festen Schriften (die von egui, den fetten Schnitt Ubuntu aus `rust/crates/fenster/schriften/`).
2. Terminal: `ui-monospace, SFMono-Regular, Menlo, monospace` im Browser, im App-Fenster eine mitgelieferte Monospace-Schrift mit Umlauten und
   Rahmenzeichen. Die Größe ist 13 px und in den Einstellungen wählbar; die Wahl zeigt sie in „Punkt“, 1 Punkt = 1 CSS-Pixel (Projektentscheid, 27.11.2026).
3. Die Browser-Ansicht lädt keine Schrift von außen (SE6 Punkt 1). Das App-Fenster lädt nichts aus dem Netz.
- Prüfmittel: Läufer des Vertrags `seite` (Netzregel), Bilder, Prüfung am Auge.

### OF5 Breite 1280 px

1. Bei 1280 px stehen Leiste und Mitte nebeneinander, bei offenem Inspektor auch der Inspektor.
2. Kein Text überdeckt einen anderen. Projektname und Herkunft in der Titelleiste enden vor den Knöpfen rechts und kürzen mit „…“.
3. Die Kurzmeldung (B67) steht unten mittig über dem Terminal und verdeckt keine Bedienelemente.
- Prüfmittel: Bilder 1280 px hell und dunkel, Inspektor offen und zu, Prüfung am Auge.

### OF6 Handybreite (Browser)

1. Die Handybreite bekommt bis nach dem Pilot keine neue Arbeit (F3: „handy kommt später, jetzt keine zeit darauf verwenden“).
2. Es gilt nur: Die Seite ist nie breiter als das Fenster, auch bei 360 px und 375 px (SE5 Punkt 1). Bedienziele außerhalb des Terminals sind
   mindestens 44 mal 44 px (SE5 Punkt 5). Unter 900 px steht alles in einer Spalte, und der Inspektor ist zu.
3. Nach dem Pilot kommt das Handy mit der Chat-Ansicht als Vorgabe (F3, B79).
- Prüfmittel: Läufer des Vertrags `seite` (`se5_schmal`, `se5_klemme`).

### OF7 Bedienwege

1. Jeder Bedienweg mit dem Umfang **Pilot** aus Abschnitt 2 hat in jeder Ansicht ein Element mit der Kennung `Bnn`.
   - In der Browser-Ansicht trägt es `data-bw="Bnn"`.
   - Im App-Fenster trägt es die Kennung als Element-ID im Barrierebaum.
2. Ein Bedienweg erscheint, sobald er angebunden ist und sein Anlass vorliegt. Beispiele: B03 bei einer offenen Anfrage, B34 ohne gewählte Sitzung,
   B42 bei offenem Dialog, B05 nach dem Ende des Stroms.
3. Bedienwege mit dem Umfang **nach dem Pilot** haben im Pilot kein Element. Bedienwege mit dem Umfang **entfällt** haben nie eines.
- Prüfmittel: Abgleich der Kennungen gegen Abschnitt 2, Zählung im echten Lauf, Prüfung am Auge.

### OF8 Nur, was funktioniert (G6)

1. Was nicht angebunden ist, steht nicht da. Es gibt keine Marke „noch nicht angebunden“, keinen gesperrten Platzhalter und keine halbtransparenten
   Knöpfe für fehlende Funktionen. Die Fassung vom 23.11.2026 (OF8, `.nna`, `NNA`) ist aufgehoben.
2. Ein Knopf, der nur nach dem Zustand nicht geht, ist sichtbar und gesperrt. Beispiel: „Beenden“ einer beendeten Sitzung. Er trägt einen Hinweis
   mit dem Grund, etwa „Sitzung ist beendet“.
3. Fehlt einer Ansicht eine Nachricht des Kerns, die ein Pilot-Bedienweg braucht (Abschnitt 4), so fehlt der Bedienweg im echten Lauf. Ausgenommen ist
   die Grundform (Spalte „Grundform“ in Abschnitt 2): Sie erscheint, nur ihre Teile aus der Lücke fehlen. Bilder zur
   Abnahme entstehen dann mit der Attrappe der Brücke, die die künftigen Nachrichten schickt. Jedes solche Bild trägt die Beschriftung
   „Attrappe, Zielzustand“ (OF13).
- Prüfmittel: Bilder, Abgleich gegen Abschnitt 2, Prüfung am Auge.

### OF9 Einstellungen: Nutzer und Admin getrennt, besser gestaltet (F2, E1, E2, E3)

1. **Zwei getrennte Bereiche:** die Einstellungen des Nutzers (B72) und die Admin-Einstellungen (B78). Den Admin-Bereich sieht nur, wer Admin ist.
2. **Wer Admin ist (E1):** Admin ist ein Konto aus der Liste in der Firmenvorgabe, also ein Benutzername am Rechner. Die IT legt die Liste an, ändern
   lässt sie sich nur mit Systemrechten. Ob ein Betrachter Admin ist, entscheidet der Dienst, nie die Ansicht (Abschnitt 4, L4).
3. **Nutzer (B72):**
   - Aussehen: die drei Wahlen aus OF3 und die Größe der Terminalschrift.
   - Sitzung: Vorgaben für neue Sitzungen, Harness und Modell aus der Freigabe der Admins, dazu die **Vorgabe des Efforts**.
   - Effort: Den Effort einer Sitzung stellt der Nutzer selbst ein, innerhalb der Grenzen der Admins (E2).
   - Regeln: Der Nutzer sieht jede wirksame Regel. Er darf sie für sich nur verschärfen (A26).
   - Maschinen und Programm zeigen nur Werte.
4. **Admin (B78):** Harnesses und Modelle je Stufe, Grenzen des Efforts je Stufe und Modell, Erlaubnisse, Aufsicht und Wachen, Routen und Datenklassen
   und alle Optionen (A30). Jede Änderung steht im Protokoll, mit Admin, Ebene, altem und neuem Wert und Zeit (A27).
   Die Seite „Aufsicht und Meldungen“ zeigt im Pilot die zwei Fristen einer Freigabe (`aufsicht.freigabefrist_ms`, `aufsicht.einloesefrist_ms`) und die
   Auskunft „Wirksamer Stand der Schutzschichten“ (Nachricht `Schutzstand`). Sie sagt nur Gemessenes, je mit Datum: den Probelauf des Einschlusses und das
   Einrichten des Halters bei der Installation, den letzten Start mit Ergebnis und die Zahl der freigegebenen Netzziele je Herkunft, nie einen Host. Ohne
   Messung steht „nicht bekannt“; nie „an“, keine Ampel, kein Häkchen. Die Auskunft ist nur zum Lesen; ohne die Nachricht des Dienstes fehlt sie (OF8 Punkt 3).
   Dazu kommt eine Tabelle nur zum Lesen, „Fristen je MCP-Server“ (Nachricht `Fristen`): je Server beide Fristen in Sekunden mit Herkunft „Firma“
   (Firmendatei) oder „Vorgabe“ (Katalog); ohne die Nachricht fehlt sie.
   Einen Schalter, der eine Prüfung vor der Ausführung abschaltet, gibt es in keiner Ansicht (Projektentscheid, 27.11.2026).
5. **Ebenen:** Regeln gelten auf den Ebenen Firma, Gruppe und Nutzer (A26). Jede Einstellung zeigt ihren **wirksamen Wert und seine Herkunft**, etwa
   „Firma“, „Gruppe Entwicklung“ oder „du“ (E3).
6. **Gestaltung (E3, Betreiber wörtlich):** „arbeite mehr visuell, mit symbolen und kurzen passenden beschreibungen, halte dich an desing standarts
   und an das was du denkst“. Daraus folgt:
   - Je Seite ein Symbol.
   - Gruppen mit Überschrift.
   - Je Einstellung eine Zeile mit Name, Schalter oder Wahl und einer Beschreibung von höchstens einer Zeile.
   - In den Einstellungen ist eine Wahl mit bis zu vier Werten in beiden Ansichten eine Segmentwahl, eine Wahl ab fünf Werten ein Ausklapper; das
     Fenster „Sitzungen“ behält seine Ausklapper wie die heutige App (Projektentscheid, 28.11.2026).
   - Keine Textabsätze.
   - Was gesperrt ist, nennt den Grund kurz, etwa „Vorgabe der Firma“.
   - Hier weicht die Gestalt ausdrücklich von der heutigen App ab.
7. **Vorgabe „aus“:** Jede Option der Admins hat die Vorgabe „aus“, bis ein Admin sie umstellt (A30, A31). Aussehen und Effort sind Wahlen, keine
   Optionen.
8. Die Ansicht schreibt eine Einstellung nur über das Ereignis `EinstellungSetzen` (Abschnitt 4, L4). Ob es gilt, entscheidet der Dienst.
- Prüfmittel: Bilder der Seiten Aussehen, Sitzung, Harnesses und Modelle (als Nutzer und als Admin), ein Fall je Ablehnung (Nutzer lockert, Nichtadmin
  schreibt Adminwert), Prüfung am Auge.

### OF10 Nichts Rechtliches (A31)

1. Die Oberfläche stellt keine Frage nach Vertrag, Schulung, Einwilligung oder Rechtsgrundlage.
2. Sie zeigt keine Warnung, die den Ablauf anhält.
- Prüfmittel: Prüfung am Auge.

### OF11 Verhalten nach SE1 bis SE7

1. Die Browser-Ansicht besteht beide Fallsätze des Vertrags `seite` (sichtbar und verdeckt) im kopflosen Browser.
2. Die festen Selektoren von SE7 bleiben unverändert. Neue Kennungen sind in SE7 genannt. Keine neue Kennung beginnt mit `sitzung-` oder
   `terminal-zeile-`, außer den dort genannten.
- Prüfmittel: Läufer des Vertrags `seite`.

### OF12 Browser unter Windows und Safari unter macOS (A63)

1. Die Browser-Ansicht läuft für M1 unter Windows in Edge und Chrome und unter macOS in Safari.
2. Die Seite kommt von `wb-bruecke` über `ssh -L`. Sie lädt genau `index.html`, `ansicht.js` und `ansicht_bg.wasm` und verletzt die CSP nicht.
3. Es gelten OF1 bis OF8 und SE1 bis SE7 in jedem dieser Browser, mit der deutschen Belegung des Systems.
- Prüfplan wie in der Fassung vom 23.11.2026 (Windows-VM mit Edge und Chrome, Mac mit Safari, Läufer, echter Lauf je Browser, Tastatur, Bilder).
  Er ist noch nicht gemessen.

### OF13 Abnahme am Auge

1. Der Betreiber nimmt jede Ansicht am Auge ab. Grundlage sind die Bilder dieses Teils und die Prüfliste in `rust/spec/VERTRAEGE.md` Abschnitt 7.
2. Vor der Abnahme der Browser-Ansicht gibt es kein deb an die Firma, keine Aufnahme und keine Vorführung mit ihr. Für das App-Fenster gilt dasselbe
   vor dem Pilot.
3. Die Bilder zur Abnahme zeigen dunkel und hell bei 1280 px:
   - die Ansicht „Orchestrator“ mit Inspektor zu und offen (Reiter Freigaben und Ordner);
   - die Ansicht „Worker“ mit Kacheln und die Worker-Liste;
   - das Fenster „Sitzungen“ mit leerem Formular und mit gewählter beendeter Sitzung;
   - die Einstellungen Aussehen, Sitzung, Harnesses und Modelle, als Nutzer und als Admin.
   Bilder aus der Attrappe tragen die Beschriftung „Attrappe, Zielzustand“ (OF8 Punkt 3).
- Prüfmittel: Prüfung am Auge.

### OF14 App-Fenster (egui; E5)

1. Das App-Fenster ist die Oberfläche des Pilots. Es zeigt die Terminalansicht mit allen Bedienwegen des Umfangs Pilot (Abschnitt 2).
2. Es spricht mit dem Dienst über dieselben Nachrichten und Ereignisse wie die Browser-Ansicht (Vertrag `dienst`). Es nutzt den Weg des Dienstes für
   lokale Betrachter, ohne Brücke. Logik liegt im Zustandskern, nie in der Ansicht (Plan, Abschnitt Oberfläche).
3. Es läuft unter Windows, macOS und Linux. Zuerst kommt das System, auf dem das Pilotteam arbeitet.
4. **Tastatur:** Es schickt dieselben Ereignisse wie SE1, mit deutscher Belegung, toten Tasten, AltGr und Wahltaste. Einfügen geht als `Einfuegen`.
   Kopieren einer Auswahl im Terminal geht in die Zwischenablage des Systems (B38).
5. **Fokus:** Es gilt die Bereichsfolge aus SE2 Punkt 4: F6 und Umschalt+F6 wechseln zwischen Leiste, Terminal, Inspektor und Titelleiste.
6. **Vorleser:** Der Barrierebaum der Plattform (AccessKit) trägt dieselben Rollen und Namen wie SE3 Punkt 1 und dieselben Ansagen wie SE3 Punkt 3.
   Die Live-Region ist wie `#ansagen` der Browser-Ansicht ein höfliches Protokoll (Rolle `Log`, `Live::Polite`) ohne Namen. Jede Ansage ist ein
   eigener Knoten darunter (Rolle `Label`, Name und Wert der Text); die letzten 20 bleiben, wie in der Browser-Ansicht. Grund: Die Adapter von
   AccessKit melden eine Ansage, wenn ein Knoten einer Live-Region mit Namen dazukommt oder seinen Namen ändert (UI Automation
   `UIA_LiveRegionChangedEventId`, AT-SPI und macOS eine Ankündigung). Ein einziger Knoten mit wechselndem Namen verschluckte denselben Text
   zweimal hintereinander und jede zweite Ansage im selben Bild. Jede Sitzung der Liste `Sitzungen` ist ein Listeneintrag (Rolle `ListItem`)
   mit ihrem Knopf, wie `li` der Browser-Ansicht. Das Terminal liegt in keiner Live-Region.
   Gemessen ist der Barrierebaum über UI Automation (05.12.2026: 961 Bedienelemente in 20 Lagen, keines ohne Namen oder Rolle) und der Baum
   von egui in den Tests. Ein echter Bildschirmleser ist noch nicht gemessen: Das Messskript für NVDA in der Windows-VM liegt vor (Tasten Tab,
   F6, Umschalt+F6, eine Eingabe im Terminal; Auswertung der gesprochenen Zeilen im Log von NVDA), der Lauf ist offen.
7. **Gleicher Text:** SE4 gilt. Der Text jeder Zeile ist im App-Fenster und im Browser gleich.
8. Das Fenster merkt sich Größe, Lage, Breiten von Leiste und Inspektor, den Zustand des Inspektors und die Reihenfolge der Sitzungen je Gerät (L8).
9. **Start unter Windows:** Der erste Schritt ist die Härtung der Bibliothekssuche (`dllsuche::haerten`, Code 5, wenn sie nicht gesetzt
   werden kann). Der zweite Schritt prüft die Umgebungsvariable `GLUTIN_WGL_OPENGL_DLL`: Ist sie gesetzt, auch leer, endet
   das Fenster mit Code 78 und dem Satz „werkbank-fenster: Die Umgebungsvariable GLUTIN_WGL_OPENGL_DLL ist gesetzt. Sie wuerde die
   OpenGL-Bibliothek des Fensters ersetzen. Darum startet das Fenster nicht. Abhilfe: die Variable entfernen.“ auf stderr, mit
   demselben Meldungsfenster wie bei Code 69. Grund: glutin 0.32 lädt den dort genannten Namen statt `opengl32.dll`, auch mit Pfad aus
   einem beliebigen Ordner, und dagegen hilft die Härtung nicht. Das Fenster liest die Variable nur und entfernt sie nicht (Entscheid des
   Vertragsinhabers, 12.12.2026). Bietet das System kein nutzbares OpenGL 2.0, endet das Fenster mit Code 69 und dem Satz „werkbank-fenster: Dieses System
   bietet kein nutzbares OpenGL 2.0. Darum startet das Fenster nicht. Abhilfe: einen Grafiktreiber mit OpenGL 2.0 installieren.“ auf
   stderr; jeder andere Fehler von eframe bleibt Code 1. Den Satz zeigt zusätzlich ein Meldungsfenster, wenn alles gilt: Code 69 oder 78, stderr
   ist eine Konsole, und diese Konsole gehört nur diesem Prozess (so beim Start aus dem Explorer, dort schließt sie mit dem Prozess). Mit
   umgeleitetem stderr (Datei, Pipe) oder geteilter Konsole kommt kein Fenster, damit kein Skript auf einen Klick wartet (Entscheid des
   Orchestrators, 12.12.2026). Grenzfall, hergeleitet, nicht gemessen: Unter mintty oder msys meldet `is_terminal` eine Pipe als
   Terminal; hat der Prozess dort eine eigene versteckte Konsole, erscheint das Fenster. Im Bau `x86_64-pc-windows-msvc` lädt das
   Fenster `opengl32.dll`, `dwmapi.dll`, `uxtheme.dll` und `uiautomationcore.dll` verzögert, erst beim ersten Aufruf nach der
   Härtung, damit auch ihre eigenen Importe nur aus System32 kommen (`dllsuche::bau`, `rust/crates/fenster/build.rs`;
   Nachtrag „DLL-Suche im Dienstweg“ des Vertrags `windows-einschluss`, Punkt 8). Lädt ein verzögerter Import nicht, endet das
   Fenster mit einer SEH-Ausnahme des Delay-Helfers, fail closed, ohne festen Exitcode.
10. **Systemschrift und Textgröße (Windows):** Grundschrift (proportional und fett) ist Segoe UI aus `<Windows-Ordner>\Fonts`
   (`segoeui.ttf`, `segoeuib.ttf`). Den Windows-Ordner nennt das System (`GetSystemWindowsDirectoryW`, `winsys::windows_ordner`), nie eine
   Umgebungsvariable. Das Fenster liest die Dateien nur und liefert sie nie mit. Es prüft vor egui, dass jede Datei eine einzelne
   TrueType- oder OpenType-Schrift mit den Tabellen `cmap`, `head`, `hhea`, `hmtx` und `maxp` innerhalb der Datei ist (höchstens 32 MiB);
   egui bricht sonst mit einer Panik ab. Fehlt die regelmäßige Datei oder ist sie nicht lesbar oder fehlerhaft, bleiben die festen
   Schriften, mit einer Zeile `werkbank-fenster: Systemschrift <Pfad> nicht genutzt: <Grund>` auf stderr; fehlt nur die fette, bleibt der
   fette Schnitt Ubuntu, ebenfalls mit einer Zeile. Das Fenster startet in jedem Fall. Die Terminalansicht behält ihre Monospace-Schrift
   (OF4 Punkt 2); Zeichen, die Segoe UI fehlen, kommen aus den festen Schriften dahinter.
   Die Textgröße ist die Einstellung „Text vergrößern“ (`HKCU\Software\Microsoft\Accessibility`, DWORD `TextScaleFactor`, 100 bis 225),
   nur gelesen (`winsys::textgroesse`). Das Fenster nimmt sie als Zoom von egui zusätzlich zur DPI-Skalierung, also für Schrift und Maße
   zusammen: Die Zeilen der Leiste und der Titelleiste haben feste Maße (OF2), und Schrift allein darin würde überlaufen. Ein anderer Wert
   und ein fehlender Wert sind der Faktor 1. Das Fenster liest den Wert beim Start und jedes Mal, wenn es den Fokus zurückbekommt; einen
   anders gesetzten Zoom behält es, bis sich die Einstellung ändert. Größe und Lage merkt es ohne den Zoom (L8), weil
   `egui-winit` beim Öffnen mit dem Zoom 1 rechnet.
   Offen, mit Grund:
   - `WM_SETTINGCHANGE`: winit gibt die Nachricht nicht heraus, ein eigener Haken am Fenster (Subclass) bräuchte `unsafe` im Crate `fenster`.
     Statt dessen gilt der Fokuswechsel; wer die Einstellung ändert, kommt über die Einstellungen von Windows zurück ins Fenster.
   - macOS: Die Systemschrift (SF Pro, `/System/Library/Fonts/SFNS.ttf`) ist eine variable Schrift mit eigener Achse für die optische Größe;
     welcher Schnitt in egui ohne Achsenwahl entsteht, ist nicht gemessen. Linux: Die Systemschrift nennt fontconfig, einen festen Ort gibt
     es nicht, und ein neues Crate dafür ist nicht vorgesehen. Beide behalten die festen Schriften.
   - Die Bilder von OF13 und die Schnappschüsse (`tests/schnappschuss.rs`) laufen mit den festen Schriften und dem Faktor 1: Nur
     `main.rs` lädt die Systemschrift und setzt die Textgröße; `fenster::einrichten`, `--bilder` und jeder Test tun es nie.
- Prüfmittel: ein Läufer für das Fenster, der die Fälle des Vertrags `seite` sinngemäß über den Barrierebaum der Plattform und künstliche Tasten fährt.
  Er ist noch zu bauen. Dazu Bilder wie OF13 und die Prüfliste `rust/spec/VERTRAEGE.md` Abschnitt 7. Für Punkt 6 die Tests des Barrierebaums
  (`rust/crates/fenster/src/fenster.rs`: eine Live-Region, jede Ansage ein Knoten, Listeneintrag je Sitzung) und das Messskript für NVDA in der
  Windows-VM (offen bis zum ersten Lauf). Für Punkt 10 die Tests von `rust/crates/fenster/src/systemschrift.rs` (Prüfung der Schriftdatei,
  Rückfall, Reihenfolge der Familien, Bereich der Textgröße) und von `fenster.rs` (Zoom beim Start und beim Fokus, gemerkte Größe ohne Zoom).

## 2. Bedienwege

Umfang: **P** Pilot, **N** nach dem Pilot, **E** entfällt. „Daten“ nennt die Lücke aus Abschnitt 4, die der Bedienweg braucht. „Grundform“ heißt:
Der Bedienweg erscheint schon vor seiner Lücke in der Form, die der Vertrag `seite` heute verlangt (SE2, SE3, SE6, SE7). Nur die Teile, die die Lücke
braucht, fehlen bis dahin, etwa die Worker-Zahl in B10 oder der Ordner in B02. Beide Ansichten lesen diese Spalte (OF8 Punkt 3).

| Nr | Bedienweg | Umfang | Gestalt und Verhalten | Daten | Grundform | Entscheid |
|---|---|---|---|---|---|---|
| B01 | Umschalter Code / Agents | N | erscheint mit der Agents-Ansicht | – | – | G3, Pilot-Tabelle |
| B02 | Titelleiste: Projektname mit Herkunft | P | Projektname fett, darunter „Harness · Modell · Ordner“ der gewählten Sitzung | L5 | ja | G3 |
| B03 | Freigabe-Abzeichen | P | nur bei offener Anfrage, mit Zahl; öffnet den Inspektor im Reiter Freigaben | – | – | G4 |
| B04 | Inspektor ein- und ausklappen | P | Knopf rechts in der Titelleiste; Vorgabe zu; je Gerät gemerkt | L8 | ja | G5 |
| B05 | Warnleiste „Verbindung zum Kern fehlt“ | P | erscheint, wenn der Strom endet oder das Token fehlt; liegt über der Mitte und verschiebt nichts; nach dem Ende des Stroms mit dem Knopf „Neu laden“; dann sind alle Bedienelemente gesperrt, und jedes Terminal behält sein letztes Bild (Projektentscheid, 27.11.2026) | – | – | – |
| B06 | Freigabeleiste | E | geht in B56 auf | – | – | G4 |
| B07 | Meldung „Freigabe erteilt/abgelehnt“ | P | Zeile im Guard-Verlauf des Reiters Freigaben | L6 | – | G4 |
| B08 | Kopf der Leiste mit „+“ | P | öffnet das Fenster „Sitzungen“ mit leerem Formular | – | ja | F1 |
| B09 | Projektzeile | P | Projektname als kleine graue Überschrift, Zahl der Sitzungen rechts | L5 | – | G8 |
| B10 | Sitzungszeile | P | Punkt, Name, darunter „N Worker · Zustand“; gewählte Zeile grau; Klick schickt `Abo`; (29.11.) mit dem Feld `modellwahl` eine dritte, gedämpfte Zeile mit dem ruhigen Hinweis und der Grund als Tooltip (`rust/spec/VERTRAEGE.md`, Nachtrag 29.11.2026); (08.12.) Punkt und Zustand auch für „pausiert“ und „aus“, ein Klick auf eine pausierte Sitzung weckt sie (E10, E11, Nachtrag 08.12.2026) | L1, L5 | ja | G8 |
| B11 | „Fortsetzen“ | P | Kontextmenü und Fenster „Sitzungen“; bei beendeter Sitzung und (08.12.) bei „pausiert“ und „aus“, dort weckt es die Sitzung (E10, E11, Nachtrag 08.12.2026); nie für eine Sitzung mit opencode, im Fenster dann gesperrt mit Grund (Projektentscheid, 27.11.2026) | L3 | – | Pilot-Tabelle |
| B12 | „Namen ändern …“ | P | Kontextmenü; Name auch im Formular beim Start | L3 | – | Pilot-Tabelle |
| B14 | „Ordner im Finder zeigen“ | N | – | – | – | Pilot-Tabelle |
| B15 | „Sitzung schließen“ | P | schickt `Beenden`; bei beendeter Sitzung gesperrt mit Grund; (08.12.) bei „pausiert“ und „aus“ beendet es die ruhende Sitzung (E10, E11, Nachtrag 08.12.2026) | – | – | – |
| B16 | „Endgültig löschen …“ | P | nur bei beendeter Sitzung, nie bei „pausiert“ oder „aus“ (Nachtrag 08.12.2026), mit Rückfrage | L3 | – | Pilot-Tabelle |
| B17 | „Wiederbeleben …“ | P | bei abgestürzter Sitzung, nie mit opencode (Projektentscheid, 27.11.2026) | L3 | – | Pilot-Tabelle |
| B18 | Gesprächszeile in der Leiste | E | – | – | – | Projektentscheid 23.11., G8 |
| B19 | Umsortieren durch Ziehen | P | Reihenfolge der Sitzungen je Projekt, je Gerät gemerkt | L8 | – | Pilot-Tabelle |
| B20 | Maschinenkarte | N | – | – | – | Pilot-Tabelle |
| B21 | „heute“ im Fuß der Leiste | N | kommt mit der Verbrauchsansicht | – | – | F4, L7 |
| B22 | Zahl laufender Worker | P | „N Worker laufen“ im Fuß, Zahl fett | L1 | – | G8 |
| B23 | Zahnrad im Fuß der Leiste | P | öffnet die Einstellungen (B72) | – | ja | G8 |
| B24 | Breite der Leiste ziehen | P | OF2 Punkt 3 | L8 | – | Pilot-Tabelle |
| B25 | Inhaltskopf | E | geht in B02 auf | – | – | G3 |
| B26 | Statuspille „N laufen“ | P | in der Titelleiste, Punkt und Zahl; Klick öffnet die Worker-Liste (B29) als Blase | L1 | – | G3 |
| B27 | Orchestrator / Worker | P | in der Titelleiste; „Worker“ zeigt die Panes der Worker gekachelt | L1, L2 | – | Pilot-Tabelle |
| B28 | Zahnrad in der Titelleiste | P | öffnet die Einstellungen auf der Seite Sitzung | L4 | – | G3 |
| B29 | Worker-Liste | P | Blase unter der Pille: Worker der gewählten Sitzung mit Rolle, Modell und Zustand | L1 | – | Pilot-Tabelle |
| B30 | Worker-Tabs | P | erst, wenn mehr Worker laufen, als eine Kachelform fasst (6 je Tab) | L2 | – | G7 |
| B31 | Übersicht / Gekachelt / Gezoomt | P | mit B30 | L2 | – | G7 |
| B32 | Ordnen | P | mit B30 | L2 | – | G7 |
| B33 | Hinweis zur Kachelform | P | mit B30 | L2 | – | G7 |
| B34 | Leerzustand | P | Text ohne gewählte Sitzung, in Mitte und Leiste | – | – | – |
| B35 | Terminalbild | P | `terminal-raster`, `terminal-zeile-{n}`, `data-cursor` | – | – | – |
| B36 | Tastatur im Terminal | P | SE1, F6 nach SE2 Punkt 4 | – | – | – |
| B37 | Eingabezeile mit „Senden“ | N | kommt mit der Chat-Ansicht; im Pilot tippt man direkt ins Terminal | – | – | F3 |
| B38 | Kopieren und Einfügen | P | Einfügen schickt `Einfuegen`; Kopieren einer Auswahl im Terminal | – | – | – |
| B39 | Größe an die Fläche anpassen | P | `Abo` und `Groesse` je sichtbarem Pane, Klemme 2 Spalten | L2 | ja | – |
| B40 | Rückblick | N | – | – | – | G9 |
| B41 | Pane-Kopf | P | Punkt, Rolle in Akzentfarbe, Modell, rechts Vergrößern und Sprechblase in jedem Pane-Kopf; Sprechblase gesperrt wie heute, Ziel nach dem Pilot (Projektentscheid, 27.11.2026); „Tokens“ nach dem Pilot | L1 | ja | G9 |
| B42 | Dialoge der Harnesses | P | Leiste „Dialog offen“, Klick schickt `Antwort` | – | – | – |
| B51 | Reiter des Inspektors | P | Symbolreiter; im Pilot Freigaben und Ordner | – | ja | G4, G10 |
| B52 | Ordner-Blatt | P | wie heute: Pfad, darunter der Inhalt des Arbeitsordners | L9 | – | G10 |
| B53 | Inhaltssuche | P | Feld „Im Inhalt suchen“ unter dem Pfad | L9 | – | G10 |
| B54 | Aktivitäts-Blatt | N | – | – | – | Pilot-Tabelle |
| B55 | Protokolle-Blatt | N | – | – | – | Pilot-Tabelle |
| B56 | Freigaben-Blatt | P | wie heute: „Anträge“, „Angehaltene Worker“, „Guard-Verlauf“ mit Zahl; Freigeben, Ablehnen, Begründung, Zum Worker; ohne `Freigabe` in der `Ereignisliste` (Browser) statt der Knöpfe der Hinweis „Freigeben im App-Fenster“ (Projektentscheid, 27.11.2026) | L6 | ja | G4 |
| B57 | Breite des Inspektors ziehen | P | OF2 Punkt 3 | L8 | – | Pilot-Tabelle |
| B58 | Editor-Tab-Zeile | N | erscheint erst mit offener Datei | – | – | G7 |
| B59 | Datei öffnen | N | – | – | – | Pilot-Tabelle |
| B60 | Datei speichern | N | – | – | – | Pilot-Tabelle |
| B61 | An Orchestrator senden | N | – | – | – | Pilot-Tabelle |
| B62 | Schnellöffner Cmd+P | N | – | – | – | Pilot-Tabelle |
| B63 | Diff-Tab und Auftrag-Tab | N | – | – | – | Pilot-Tabelle |
| B64 | Editor ein- und ausklappen | N | – | – | – | Pilot-Tabelle |
| B66 | Meldung „Ergebnis da“ | N | – | – | – | Pilot-Tabelle |
| B67 | Kurzmeldung | P | unten mittig über dem Terminal, 4 s; Ansage über die Live-Region | – | – | – |
| B68 | Fenster „Sitzungen“ | P | wie heute, als Fenster in der Oberfläche: Liste aller bekannten Sitzungen nach Ordner, auch der beendeten; Formular mit Name und Effort (beide ab L10), Arbeitsordner, Harness, Modell, Route, Kunde und „Starten“; unten „Beenden“ und „Fortsetzen“ für die gewählte Sitzung; (29.11.) trägt die gewählte Sitzung das Feld `modellwahl`, steht unter der Liste „Start angepasst:“ mit dem Grund; (29.11.) bei Handybreite steht die Zeile der Sitzung im Fuß allein oben, „Beenden“, „Fortsetzen“ und „Schließen“ stehen darunter in voller Breite mit 8 px Lücke und brechen bei Bedarf um (`rust/spec/VERTRAEGE.md`, Nachtrag „Nicht gestartet“, Punkt 4) | L3, L5, L10 | ja | F1 |
| B69 | Modell und Effort beim Start | P | Modelle je Route aus `Startwahl`; Effort innerhalb der Grenzen der Admins, vorbelegt mit der Vorgabe des Nutzers; erlaubt die Route keinen Effort, steht statt des Felds der Grund „Bei dieser Route nicht wählbar“ (Projektentscheid, 27.11.2026); Kontextfenster nach dem Pilot | L10 | ja | E2 |
| B70 | Frühere Sitzungen | E | geht in B68 auf; „Modell wechseln“ nach dem Pilot | – | – | F1 |
| B71 | Meldung bei abgelehntem Start | P | `fehler`, `fehler-code`, `fehler-text`, Ansage; im Fenster „Sitzungen“ unter „Starten“; (29.11.) `modellwahl.kein_waehlbares_modell` mit einem Klartext je `grund` (`rust/spec/VERTRAEGE.md`, Nachtrag 29.11.2026); nach jeder Ablehnung holt die Seite das Feld mit der kleinsten Bewegung ganz in den Blick (`block: nearest`, Nachtrag 29.11.2026, Teil 2); (29.11.) die Überschrift `fehler-marke` heißt „Abgelehnt“ nach einer Antwort des Dienstes und „Nicht gestartet“, wenn die Seite den Start selbst ablehnt (Absenden ohne wählbares Modell, Ansage `Nicht gestartet: <Grund>`; `rust/spec/VERTRAEGE.md`, Nachtrag „Nicht gestartet“); (29.11.) ohne Antwort (kein Anschluss beim Start `netz`, anderer Status `http_<n>`, Rahmen 0x08) heißt sie „Keine Antwort“, der Text ist „Ob der Start ankam, zeigt die Liste der Sitzungen.“, die Ansage `Keine Antwort: <Text>` (`rust/spec/VERTRAEGE.md`, Nachtrag „Keine Antwort“) | – | ja | – |
| B72 | Einstellungen des Nutzers | P | OF9 Punkt 3, 5, 6 | L4 | ja | F2, E2, E3 |
| B73 | Verbrauchsansicht | N | neu nach F4 und E4: Verlauf als Grafik mit Hochrechnung, je Konto und Grenze, je Sitzung und Worker mit Modell und Effort, Kosten je Modell, sortierbar, über mehr als 30 Tage | – | – | F4, E4 |
| B75 | Anwendungsmenü | P | im App-Fenster das Menü des Systems; in der Browser-Ansicht kein eigener Knopf | – | – | G3 |
| B76 | Escape schließt Fenster und Blase | P | Escape schließt das Fenster „Sitzungen“, die Worker-Liste und das Kontextmenü; im Terminal gehört Escape dem Programm | – | – | – |
| B77 | Farbwahl | P | OF3 Punkt 2, Seite Aussehen | – | – | G2 |
| B78 | Admin-Einstellungen | P | OF9 Punkt 4 bis 7; nur für Admins sichtbar | L4 | – | F2, E1, E2 |
| B79 | Umschalter Chat / Terminal | N | Chat-Ansicht ähnlich Open WebUI; Vorgabe am PC Terminal, am Handy Chat, in den Einstellungen änderbar (A169) | – | – | F3 |
| B80 | Leiste ein- und ausblenden | P | Knopf links in der Titelleiste; je Gerät gemerkt | L8 | – | G3 |
| B81 | „Pausieren“ | P | Kontextmenü der Sitzungszeile und Menü „Sitzung“; nur bei laufender Sitzung; schickt `Pausieren`; gesperrt mit Grund, wenn sich die Sitzung nicht fortsetzen lässt (Nachtrag 08.12.2026) | L12 | – | E10 |
| B82 | „Abschalten“ | P | Kontextmenü der Sitzungszeile und Menü „Sitzung“; bei laufender und pausierter Sitzung; schickt `Abschalten`; gesperrt mit Grund wie B81 (Nachtrag 08.12.2026) | L12 | – | E11 |

Zählung: **Pilot 49, nach dem Pilot 18, entfällt 4, zusammen 71**, davon 13 mit Grundform. Nicht vergeben: B13 und B43 bis B50 (Gesprächsansicht der alten App, A169),
B65 (Startseite) und B74 (Erststart). Neu seit der Fassung vom 23.11.2026: B78, B79 und B80; seit dem Nachtrag 08.12.2026 B81 und B82
(E10, E11). alt: „Pilot 47, nach dem Pilot 18, entfällt 4, zusammen 69“.

## 3. Prüfmittel

| Prüfmittel | Wo | Regeln |
|---|---|---|
| Läufer des Vertrags `seite` | außerhalb des Repos; Fälle `rust/spec/seite/faelle/` | SE1 bis SE7, OF4, OF6, OF11, OF12 |
| Läufer des App-Fensters | noch zu bauen | OF14 |
| `gleichheit.sh` | `rust/ansicht/test/gleichheit.sh` | OF2 (Browser) |
| Bilder | Abschnitt OF13, aus einem echten Lauf oder aus der Attrappe mit Beschriftung | OF1 bis OF9, OF13 |
| Kontrastmessung | je Rollenfarbe und Kombination | OF3 Punkt 5 |
| Abgleich der Kennungen | `data-bw` und Element-IDs gegen Abschnitt 2 | OF7 |
| Prüfung am Auge | Prüfliste `rust/spec/VERTRAEGE.md` Abschnitt 7 und die Bilder | alle, abschließend OF13 |

## 4. Was die Oberfläche vom Kern und vom Dienst braucht

Die Lücken L1 bis L8 sind am 26.11.2026 im Code von `development` gefunden worden (hergeleitet), L9 bis L11 kamen beim Schreiben dieser Fassung dazu,
L12 mit dem Nachtrag 08.12.2026 (E10, E11).
Die Namen und Felder unten sind ein **Vorschlag** dieses Vertrags. Festgelegt werden sie in den Verträgen `zustandskern` und `dienst`, und zwar vor
dem Pilot (Projektentscheid, 26.11.2026). Bis dahin zeigt der echte Lauf die betroffenen Bedienwege nicht (OF8 Punkt 3).

| Nr | Was fehlt | Vorschlag | Bedienwege |
|---|---|---|---|
| L1 | `Agenten` und `Agentenzustand` nennen die Sitzung eines Workers nicht. Der Kern kennt sie (`zustandskern/src/kern.rs:226-231`). | Jeder Eintrag trägt `sitzung`, `rolle`, `modell`, `zustand` und `nr` (Nummer seines Rasters). | B10, B22, B26, B27, B29, B41 |
| L2 | Worker-Panes: Es gibt nur ein abonniertes Terminal je Betrachter. | `Abo` gilt je Raster (`nr`). Ein Betrachter hält mehrere Abos zugleich, je sichtbarem Pane eines, mit eigener `Groesse`. Die PTY folgt weiter nur dem Betrachter mit der letzten Eingabe (SE2 Punkt 7). | B27, B30 bis B33, B39 |
| L3 | Kein Ereignis für Fortsetzen, Wiederbeleben, Löschen und Namen ändern (`dienst/src/dienst.rs:53-64`). | Neue Ereignisse `Fortsetzen {sitzung}`, `Wiederbeleben {sitzung}`, `Loeschen {sitzung}` und `Umbenennen {sitzung, name}`. Antwort über die nächste `Sitzungsliste` oder eine `Ablehnung` mit festem Grund. | B11, B12, B16, B17, B68 |
| L4 | `EinstellungSetzen` und `RaumWechsel` werden im Lauf mit `nicht_im_lauf` abgelehnt (`dienst.rs:1242-1243`). Es gibt keine Ebene und keine Rolle Admin. | `EinstellungSetzen {schluessel, wert, bereich: "nutzer" oder "admin", ebene}` ist im Lauf erlaubt. Der Dienst prüft Admin über die Liste der Firmenvorgabe für das Konto des Betrachters (E1), Nutzer nur Verschärfung (A26). Eine Nachricht `Einstellungen` trägt je Schlüssel den wirksamen Wert, die Herkunft und ob der Betrachter ihn ändern darf. | B72, B78 |
| L5 | Die `Sitzungsliste` hat keinen Namen, keinen Ordner und keine beendeten Sitzungen früherer Läufe. | Jeder Eintrag trägt `name`, `ordner` (Arbeitsordner) und `projekt` (Anzeigename). Die Liste nennt alle bekannten Sitzungen, auch beendete. | B02, B09, B10, B68 |
| L6 | `Freigabe` ist erlaubt (`dienst.rs:60`). Ob der Weg bis zum Halter trägt, ist nicht geprüft. | Ein Fall Ende zu Ende: Anfrage, Freigeben, Ablehnen mit Begründung, Zeile im Guard-Verlauf. | B07, B56 |
| L7 | Keine Verbrauchsdaten im Strom. | Im Pilot nicht nötig: B21 und B73 kommen nach dem Pilot (F4). | – |
| L8 | Breiten, Zustand des Inspektors und Reihenfolge der Sitzungen. | Kein Protokoll. Gemerkt wird je Gerät: im Browser in `localStorage`, im App-Fenster in der Datei `fenster.json` des Nutzers: unter Windows `%LOCALAPPDATA%\agent-workbench\fenster.json` (den Ordner nennt das System, `winsys::lokale_appdaten`, nie die Umgebung; fehlt er, merkt das Fenster nichts. Herkunft: Entscheid des Orchestrators, 01.12.2026, neben den anderen Nutzerdaten des Pakets. alt: `%APPDATA%\Werkbank\fenster.json`), unter macOS `~/Library/Application Support/Werkbank/fenster.json`, unter Linux `$XDG_CONFIG_HOME/werkbank/fenster.json` (sonst `~/.config/werkbank/fenster.json`). Je Nutzer erst nach dem Pilot. | B04, B19, B24, B57 |
| L9 | Kein Weg, den Arbeitsordner einer Sitzung zu lesen oder zu durchsuchen. | `OrdnerLesen {sitzung, pfad}` und `InhaltSuchen {sitzung, muster}` mit den Antworten `Ordnerinhalt` und `Suchtreffer`. Der Dienst lässt nur Pfade unterhalb des Arbeitsordners zu und lehnt sonst mit festem Grund ab. | B52, B53 |
| L10 | `Startwahl` trägt keinen Effort, und die Start-Struktur hat kein Feld dafür. | `Startwahl` trägt je Route und Modell die erlaubten Efforts (Grenzen der Admins) und die Vorgabe des Nutzers. Die Start-Struktur bekommt `effort` und `name`. | B68, B69 |
| L11 | Das App-Fenster braucht einen Weg zum Dienst ohne Brücke (OF14 Punkt 2). | Ein lokaler Weg für Betrachter auf demselben Rechner (Unix-Socket, unter Windows eine Named Pipe) mit denselben Nachrichten und Ereignissen wie der Strom der Brücke. Das Konto des Betrachters liest der Dienst aus dem Verbindungspartner des Sockets, nie aus einer Angabe der Ansicht; daran hängt die Prüfung auf Admin (L4). | alle im App-Fenster |
| L12 | Es gibt keinen Zustand „pausiert“ und „aus“, kein Ereignis dafür und keinen Eingang für Nachrichten an eine Sitzung (E10, E11). | Ereignisse `Pausieren {sitzung}`, `Abschalten {sitzung}` und `Wecken {sitzung}`; `zustand` „pausiert“ und „aus“ in `Sitzungsliste`, `Agenten` und Bestand; die Zahl `eingang` der wartenden Nachrichten; `weckfehler` nach einem gescheiterten Aufwachen. Festgelegt im Vertrag `dienst`, Nachtrag 08.12.2026. Geschlossen ist L12, wenn die `Ereignisliste` alle drei Ereignisse nennt. | B10, B11, B81, B82 |
| L14 | Die Ansicht kennt weder den Status einer Route noch ihre Zone; eine gesperrte Route fehlt oder ist wählbar, und keine Sitzung nennt ihre Zone (A46, A129). | `Startwahl` Fassung 3 trägt je Route `status`, `grund`, `zone` und `waehlbar`; die `Sitzungsliste` trägt je Sitzung `zone` `{name, praefix}`; der Dienst lehnt einen Lauf über eine gesperrte Route und eine Zone ab, die die Klasse nicht sehen darf. Festgelegt im Vertrag `dienst`, Nachtrag 18.12.2026 „Routenlage“. Geschlossen ist L14 in der Ansicht, sobald eine `Startwahl` mit Status oder eine Sitzung mit Zone ankommt. | B68, B69 |

## 5. Übergang von der Fassung vom 23.11.2026

1. Die Browser-Ansicht von 2a wird nach dieser Fassung umgebaut. Bis dahin beschreibt die Fassung vom 23.11.2026 den gebauten Stand. Sie liegt
   in der Geschichte des Repos.
2. Die Fälle des Vertrags `seite`, die sich mit dieser Fassung ändern, nennt `rust/spec/VERTRAEGE.md` im Nachtrag vom 26.11.2026. Kein Fall wird gelöscht. Fälle
   für Bedienwege mit Umfang N bleiben erhalten und laufen erst wieder, wenn ihr Bedienweg kommt.
3. Die offenen Entscheidungen der Fassung vom 23.11.2026 (Abschnitt 4 a und b) sind entschieden: F1 und G8.

## Nachtrag 29.11.2026: Modellwahl beim Start

Der Dienst trägt an einer Sitzung, deren Start er angepasst hat, das Feld `modellwahl` in die `Sitzungsliste` ein (Vertrag `dienst`, Nachtrag
„Modellwahl beim Start (28.11.2026)“, Punkt 5). Ohne tragfähigen Rückfall lehnt er den Start mit `modellwahl.kein_waehlbares_modell` ab (Punkt 3a).
Die Seite zeigt beides ohne neue Fläche: in der Sitzungszeile (B10), im Fenster „Sitzungen“ (B68) und im Fehlerfeld (B71). Regel, Texte, Fälle und
Gegenproben stehen in `rust/spec/VERTRAEGE.md`, Nachtrag 29.11.2026.

- **Felder eines Eintrags der `Sitzungsliste`, die die Seite liest:** `id`, `harness`, `modell`, `route`, `kunde`, `zustand`, `code`, `nr` und mit L5
  `name`, `ordner`, `projekt`, `abgestuerzt`, `fortsetzung_von`, `fortgesetzt_als`; dazu (29.11.) `modellwahl` mit `hinweis`, `weg` und `wahl`.
- **Gestalt:** Der Hinweis ist eine dritte Zeile in der Schrift und Farbe der zweiten (gedämpft, 11,5 px), ohne Farbe einer Warnung. Er kürzt sich mit
  „…“ wie die zweite Zeile, die Leiste behält ihre Breite. Im Fenster „Sitzungen“ steht der Grund in der Schrift des Hinweises unter der Liste
  (`fenster-hinweis`) und bricht um. Hell und dunkel folgen den bestehenden Farben. Das Fehlerfeld (B71) bricht bei Handybreite um: Ein langer
  Code wie `modellwahl.kein_waehlbares_modell` steht dann in einer eigenen Zeile rechts, der Text behält die Breite; bei 1280 px bleibt alles in einer
  Zeile wie bisher. Die Regel steht in `rust/ansicht/ansicht.css` (`.fehler`, `.fehler-text`, `.fehler-code`), nicht als Inline-Stil.
- **Fehlerfeld im Blick (Teil 2):** Nach jeder Ablehnung eines Starts und nach einer Ablehnung im Strom scrollt die Seite das Fehlerfeld selbst in den
  Blick, mit der kleinsten Bewegung (`scrollIntoView` mit `block: nearest`). Im Fenster „Sitzungen“ scrollt dabei die Formularspalte; ein schon
  sichtbares Feld bewegt sich nicht. Das Feld bleibt unter „Starten“. Begründung: Das hält Gestalt und Selektoren und wirkt auch nach Enter in einem
  oberen Feld, wo eine Meldung über „Starten“ selbst außer Sicht läge.
- **Ablehnungen, die die Seite mit eigenem Text zeigt:** `taste_unbekannt`, `sitzung_beendet`, `kein_abo`, `pane_busy`, `steuerzeichen_im_text`
  (SE3 Punkt 3) und (29.11.) `modellwahl.kein_waehlbares_modell` mit einem Text je `grund`. Jede andere Ablehnung mit `text` zeigt diesen, sonst ihren Code.

## Nachtrag 08.12.2026: Pausieren und Abschalten (E10, E11)

Grundlage sind die Entscheide E10 und E11 des Betreibers vom 06.12.2026 (`oberflaeche-entscheide-2026-11-26.md` in der Planung, Nachtrag
06.12.2026) und die Antworten des Orchestrators vom 08.12.2026 auf drei Fragen dieses Baus (Projektentscheid, 08.12.2026). Den Dienst legt der
Vertrag `dienst` fest (Nachtrag 08.12.2026, DI-R1 bis DI-R8). Wo dieser Nachtrag nichts sagt, gilt die Fassung oben unverändert.

1. **Zwei neue Zustände (E10, E11).** Eine Sitzung ist „läuft“, „pausiert“, „aus“ oder „beendet“. „pausiert“ und „aus“ heißen zusammen
   **ruhend**: Es läuft kein Prozess des Programms, das Gespräch bleibt fortsetzbar. Eine pausierte Sitzung wacht von selbst auf, wenn man sie
   anklickt oder eine direkte Nachricht für sie eintrifft (E10). Eine ausgeschaltete Sitzung wacht nie von selbst auf; Nachrichten warten im
   Eingang, zurück kommt sie nur über „Fortsetzen“ (E11). Die Seite liest den Zustand nur aus dem Feld `zustand` der `Sitzungsliste`, nie aus
   einem Code.
2. **Punkte (OF3, E10, E11).** Der Punkt der Sitzungszeile (B10) und der Liste im Fenster „Sitzungen“ ist:
   - „läuft“: voller Punkt in der Zustandsfarbe `laeuft`, wie bisher;
   - „pausiert“: voller Punkt in der neuen Zustandsfarbe `pausiert`, gelb, im hellen Farbsatz mit Rand (Punkt 3; E10);
   - „aus“: voller Punkt in der neuen Zustandsfarbe `aus`, rot (E11);
   - „beendet“: Ring wie bisher, gedämpft bei Code 0, sonst `tot`.
   Grund für den vollen Punkt: Der Ring heißt heute „beendet“. Eine ruhende Sitzung ist nicht beendet, sie wartet auf ihr Aufwachen. Gelb und Rot
   unterscheiden sich zusätzlich zur Farbe durch den Text der zweiten Zeile (Punkt 4), so trägt die Farbe die Bedeutung nie allein.
3. **Farben (OF3 Punkt 5).** Die Werte stehen bei den anderen Rollenfarben (OF2 Punkt 2). Jeder Punkt hält mindestens 3:1 gegen jeden Grund
   seines Farbsatzes (`grund`, `leiste`, `erhoben`, `wahl`, `inspektor`, `inspektor_kopf`, `kopf`, `kopf_aktiv`), wie die anderen
   Zustandsfarben. Im hellen Farbsatz ist der pausierte Punkt ein klares Gelb mit einem dunklen Rand von 1 px (`pausiert_rand`); dort trägt der
   Rand den Kontrast. Grund (Entscheid des Orchestrators, 08.12.2026): Ein Gelb, das selbst 3:1 gegen Weiß hält, liest sich als Ocker oder
   Oliv; verlangt ist ein gelber Punkt. In den dunklen Farbsätzen hält das Gelb den Kontrast selbst; der Punkt hat dort keinen Rand.

   | Farbsatz | `pausiert` (Füllung) | kleinster Kontrast | `pausiert_rand` | kleinster Kontrast | `aus` | kleinster Kontrast |
   |---|---|---|---|---|---|---|
   | hell | #f5c400 | 1,20:1 gegen `wahl`, 1,64:1 gegen `grund` (Hinweis) | #8f6f00 | 3,45:1 gegen `wahl` | #c62828 | 4,1:1 gegen `wahl` |
   | grau dunkel | #e3c341 | 5,23:1 gegen `inspektor` | kein Rand | | #f2736b | 3,2:1 gegen `inspektor` |
   | blauschwarz | #e3c341 | 8,56:1 gegen `wahl` | kein Rand | | #e5534b | 4,0:1 gegen `wahl` |

   Gemessen mit der Formel von WCAG 2.1 gegen die Rollenfarben von `rust/crates/fenster/src/gestalt.rs`; der Test der Kontrastpaare des
   App-Fensters prüft jedes Paar. Die gelbe Füllung des hellen Satzes führt er nur als Hinweis, ihren Rand gegen jeden Grund mit 3:1. Rand
   gegen Füllung: 2,88:1.
4. **Texte (OF1 Punkt 7, E10, E11).** Beide Ansichten nehmen die Wörter aus `ansicht::woerter`:
   - Zustand in der zweiten Zeile: „pausiert“ und „aus“, mit wartenden Nachrichten „pausiert · 2 im Eingang“ und „aus · 1 im Eingang“.
   - Bedienwege: „Pausieren“ (B81), „Abschalten“ (B82), „Fortsetzen“ (B11).
   - Gesperrt mit Grund: „Mit diesem Programm nicht fortsetzbar“ für opencode, „Sitzung lässt sich nicht pausieren“ für eine Sitzung ohne
     gespeicherten Start (die Sitzung aus `kind`).
   - Nach einem gescheiterten Aufwachen (Punkt 7) die dritte, gedämpfte Zeile „Aufwachen gescheitert“, der Code als Tooltip.
   - Ansagen für den Vorleser: „Sitzung <Kennung> pausiert“, „Sitzung <Kennung> aus“, „Sitzung <Kennung> wacht auf“; mit wartenden
     Nachrichten folgt die Zahl wie in der zweiten Zeile („Sitzung s-5 pausiert · 2 im Eingang“).
5. **Kontextmenü nach Zustand (E10, E11).** Das Kontextmenü der Sitzungszeile und das Menü „Sitzung“ des App-Fensters zeigen:

   | Zustand | Einträge |
   |---|---|
   | läuft | „Pausieren“, „Abschalten“, „Namen ändern …“, „Sitzung schließen“ |
   | pausiert | „Fortsetzen“, „Abschalten“, „Namen ändern …“, „Sitzung schließen“ |
   | aus | „Fortsetzen“, „Namen ändern …“, „Sitzung schließen“ |
   | beendet | wie bisher: „Fortsetzen“, „Namen ändern …“, „Sitzung schließen“ gesperrt, „Wiederbeleben …“, „Endgültig löschen …“ |

   „Pausieren“ und „Abschalten“ sind bei einer Sitzung, die sich nicht fortsetzen lässt, gesperrt und nennen den Grund (Punkt 4), wie B11 bei
   opencode. Grund (Antwort des Orchestrators, 08.12.2026): Ein ausgeblendeter Eintrag lässt offen, warum er fehlt. Ein Eintrag erscheint nur,
   wenn L12 geschlossen ist (OF8).

   **Lage des Kontextmenüs im App-Fenster** (Entscheid des Orchestrators, 08.12.2026): Das Menü steht neben seiner Zeile, mit dem Abstand der
   Leiste (`abstand`, 6 pt) rechts von ihr und oben bündig mit ihrem Grund; das gilt für die Maus und für die Tasten. Es verdeckt so keine
   Zeile der Leiste und klebt nicht am Fensterrand. Passt es nicht ins Fenster, schiebt das Fenster es hinein. Innen hat es den Rand `abstand`;
   der Text eines Eintrags und die Hinweise darunter beginnen 15 pt vom Rand des Menüs, wo der Punkt einer Zeile der Leiste beginnt
   (`zeile_punkt`). Grund: Bisher stand das Menü an der unteren linken Ecke der Zeile oder am Zeiger, ohne Abstand zum Fensterrand, mit dem
   Text bei etwa 7 pt, und es verdeckte die Zeilen darunter. Mit E10 und E11 ist es der Hauptweg zu einer Sitzung. Kein Bedienweg und kein
   Bildtest schrieb das alte Maß fest; `tests/laeufer.rs` prüft die neue Lage.
6. **Klick (E10, E11).** Ein Klick auf eine pausierte Sitzung wählt sie wie bisher (`Abo`, letztes Bild) und schickt `Wecken`. Ein Klick auf eine
   ausgeschaltete Sitzung wählt sie nur; sie bleibt aus. Grund: Der Dienst, nicht die Ansicht, entscheidet über das Aufwachen; darum ist
   `Wecken` ein eigenes Ereignis und kein `Fortsetzen` (DI-R4).
7. **Aufwachen und Faltung (E10, E11).** Aufwachen ist ein Fortsetzen mit neuer Kennung (Vertrag `dienst`, DI-R5). Bis `lauf` meldet, dass das
   Programm läuft, zeigt die Liste die alte Zeile mit ihrem Zustand. Danach steht an derselben Stelle die neue Kennung mit demselben Namen und
   „läuft“; die alte Kennung ist aus der Liste verschwunden. Die Ansicht folgt: War die alte Sitzung gewählt, wählt sie die neue (`Abo` an) ohne
   `Abo` aus für die verschwundene; die gemerkte Reihenfolge (B19, L8) nimmt die neue Kennung an die Stelle der alten. Scheitert das
   Aufwachen, bleibt die Zeile in ihrem Zustand und zeigt den Hinweis aus Punkt 4.
8. **Sichtbarkeit (E10, E11).** Eine ruhende Sitzung steht immer in der linken Liste und im Fenster „Sitzungen“. Sie zählt nie als beendet:
   Ein Filter für beendete Sitzungen blendet sie nie aus, und die Obergrenze der beendeten Einträge (P26) nimmt sie nie heraus. Befund dieses
   Baus (hergeleitet aus dem Code von `development`): Beide Ansichten haben heute keinen Filter für beendete Sitzungen, und „Sitzung schließen“
   (B15) nimmt eine Sitzung nicht aus der Liste, sie steht danach als „beendet“ darin. Die Regel gilt darum für einen späteren Filter. Was
   „Schließen nimmt die Sitzung aus der Liste“ (E10, E11) für beendete Zeilen heißt, ist eine offene Entscheidung (OPEN 1).
9. **„Sitzung schließen“ (B15).** Bei „pausiert“ und „aus“ schickt B15 `Beenden`; die Sitzung wird „beendet“, wartende Nachrichten verfallen
   (DI-R6). Endet das Kind der Sitzung noch, lehnt der Dienst mit `sitzung_endet` ab (Punkt 10). „Endgültig löschen …“ (B16) bleibt beendeten
   Sitzungen vorbehalten.
10. **Ablehnungen mit eigenem Text.** Die Seite zeigt `schon_pausiert` („Sitzung ist schon pausiert“), `schon_aus` („Sitzung ist schon aus“),
    `sitzung_aus` („Sitzung ist aus“), `sitzung_ruht` („Sitzung ruht“), `sitzung_endet` („Sitzung endet noch“) und `zu_viele_ruhend`
    („Zu viele ruhende Sitzungen“) mit diesen Texten; jede andere Ablehnung wie bisher.
11. **Browser-Ansicht.** Sie ruht nach M1 (Abschnitt 0 Punkt 1). Sie bekommt nur, was der gemeinsame Zustandskern und die gemeinsame Liste der
    Bedienwege mitbringen: den Zustand der Zeile (`data-zustand="pausiert"` oder `"aus"`, ohne `data-code`, Vertrag `seite` SE7) und ihren
    Text. „Sitzung schließen“ bleibt bei einer ruhenden Sitzung offen, „Endgültig löschen …“ fehlt. Ihr Punkt in Gelb und Rot, das Wecken beim
    Klick und ihr Kontextmenü mit B81 und B82 kommen erst mit ihrem nächsten Umbau.
12. **Prüfmittel.** Die Tabellen von Abschnitt 2 im Läufer des App-Fensters und in `ansicht::bedienwege` (71 Zeilen); der Läufer des Fensters
    sieht B81 und B82 im Zielzustand; Einheitstests des Zustandskerns (Zustand, Text, `Wecken` beim Klick, Faltung); `kontrastpaare`; Bilder
    aus der Attrappe mit der Beschriftung „Attrappe, Zielzustand“: die Liste mit je einer Sitzung „läuft“, „pausiert“, „aus“ und „beendet“, das
    offene Kontextmenü einer laufenden und einer pausierten Sitzung, hell und dunkel; Prüfung am Auge (OF13).

OPEN 1: E10 und E11 sagen „Schließen nimmt eine Sitzung weiterhin aus der Liste“. Im Produkt bleibt eine geschlossene Sitzung als „beendet“
stehen (Punkt 8). Ob „Schließen“ eine beendete Zeile künftig ausblendet und wo sie dann erscheint, entscheidet der Betreiber.
OPEN 2: Die echte Einlieferung von Nachrichten in den Eingang kommt mit dem Nachrichtenweg (Vertrag `dienst`, DI-R7). Bis dahin zeigt die
Seite die Zahl, die der Dienst schickt.

## Nachtrag 18.12.2026: Routen und Zonen beim Start und in der Sitzung (A46, A129, Lücke L14)

Grundlage: A46 und A129; Entscheide des Orchestrators vom 17.12.2026: A180 bleibt endgültig, es gibt keine neue Seite „Routen“. Die
Anzeige liegt im Formular „Sitzung starten“ (B68, B69) und in der Zeile der laufenden Sitzung. Nachrichten: `Startwahl` Fassung 3
(Vertrag `start`, Nachtrag 18.12.2026) und das Feld `zone` der `Sitzungsliste` (Vertrag `dienst`, Nachtrag 18.12.2026 „Routenlage“).
Code: `crates/ansicht/src/routen.rs` (gemeinsame Texte), `start.rs`, `kern.rs`, `fenster.rs`, `oberflaeche.rs`; App-Fenster
`crates/fenster/src/fenster.rs`.

1. **Routenwähler.** Jede Route der `Startwahl` bleibt im Wähler „Route“ stehen, auch eine gesperrte. Eine Route mit `status` liest die
   Ansicht in jeder Fassung. Der Eintrag lautet „<Route> · <Status> · <Grund> · Zone <Name> [<Präfix>]“, Teile mit dem Trenner „ · “.
   Status und Grund stehen nur bei einer nicht wählbaren Route; der Status heißt „gesperrt“, „in Evaluierung“ oder „Status unbekannt“,
   eine freie, aber nicht wählbare Route heißt „gesperrt“. Ohne Zone fehlt der letzte Teil. Beispiele: „r2 · gesperrt · Vertrag in
   Prüfung · Zone Z4 [PUBLIC]“, „rl · Zone Z1 [LOCAL]“.
2. **Nicht wählbar.** Eine Route mit `waehlbar` `false` oder einem anderen Status als `frei` ist gesperrt: im Browser eine Option mit
   `disabled` und `data-gesperrt`, im App-Fenster ein gesperrter Eintrag mit der Klasse `route-gesperrt` (Barrierefreiheit: nicht
   aktivierbar). Ein Klick darauf ändert die Wahl nicht. Vorgewählt ist die erste wählbare Route.
3. **Keine Route wählbar.** Ist keine Route wählbar, ist „Starten“ im App-Fenster gesperrt, mit dem Grund „Keine Route wählbar“ als
   Beschreibung. Im Browser schickt „Starten“ nichts; das Fehlerfeld zeigt den Code `route_gesperrt` und den Text „Keine Route wählbar“,
   die Ansage lautet „Nicht gestartet: Keine Route wählbar“.
4. **Modellwähler.** Ein Modell trägt die Zone der gewählten Route vor dem Namen und die Route danach: „[<Präfix>] <Modell> (<Route>)“,
   etwa „[LOCAL] qwen3-coder (rl)“ (Vorlage der Firma, Format „[Zone] Modell (Route)“). Ohne Zone bleibt der Eintrag wie bisher.
5. **Laufende Sitzung.** Trägt die Sitzung `zone`, steht hinter dem Zustand „ · Zone <Name> [<Präfix>]“, in der zweiten Zeile der
   Sitzungszeile und im Namen für die Barrierefreiheit, etwa „läuft · Zone Z1 [LOCAL]“.
6. **Ablehnung.** Die Ablehnung des Dienstes zeigt die Ansicht wie jede andere (SE3, Nachtrag „Nicht gestartet“): Code und Text, etwa
   `zone_klasse` „Zone Z4 [PUBLIC] darf die Klasse kundendaten nicht sehen, Regel: nur öffentliche“.
7. **Gleichheit.** Browser und App-Fenster nehmen alle Texte aus `ansicht::routen` und `ansicht::woerter`; der Test
   `crates/fenster/tests/routen_bilder.rs` vergleicht die Einträge des App-Fensters mit den Texten der gemeinsamen `Startform`.
8. **Bilder.** „Attrappe, Zielzustand“: `routen-<lage>-<thema>.png` für die Lagen `formular`, `wahl-offen`, `ablehnung` und `leiste`,
   je hell und dunkel, erzeugt mit `FENSTER_BILDER` aus der Attrappe (wie `modellwahl_bilder.rs`).

OPEN 3: Eigene Fälle unter `faelle/` für L14 fehlen; der Läufer dieser Fälle liegt außerhalb des Repos. Die Prüfung steht bis dahin in den
Einheitstests von `ansicht` und im Test des App-Fensters.
