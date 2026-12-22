# Vertrag `dienst`

Stand 19.11.2026 (Teil B); **Nachtrag 20.11.2026**; **Nachtrag 20.11.2026 (Durchstich)**: ein Dienst, mehrere Sitzungen, DI12 (alle Änderungen tragen „DI12“ oder „Nachtrag 20.11.2026“); **Nachtrag 20.11.2026**: Der Dienst prüft die Start-Struktur mit dem Crate `start` (Stufen 1 bis 17) und liest die Einstellungen mit dem Crate `einstellungen`; `Startwahl` trägt `modell` je Route und die Harness-Tabelle mit `copilot` (DI12 Punkte 3, 4 und 10). **Nachtrag 21.11.2026 (Zeitannahmen)**: Fälle und Kindprogramme ohne Zeitannahme (Abschnitt 15). **Nachtrag 21.11.2026**: Das Sitzungsende räumt auf (DI12 Punkt 12, Abschnitt „Projektentscheide zum Sitzungsende“); neuer Fall `di12_starten_groesste` („Weggefallene Prüfung“). **Nachtrag 22.11.2026**: Der Dienst ist unter Linux der Subreaper seiner Sitzungen und beendet die Waisen einer beendeten Sitzung (Abschnitt 17). **Nachtrag 22.11.2026**: `lauf` meldet seinen Code und Grund über den Socket `meldung.sock` an den Dienst, der Aufruf von `lauf` trägt `--meldung <pfad>` (Abschnitt 18; DI12 Punkte 3, 5 und 9). **Nachtrag 10.12.2026 (V; alt: „Entwurf zur Durchsicht“)**: Meldekanal des Gate, Socket `gate.sock` nur mit dem Schalter `lauf.gate_kanal` (Abschnitt 22; DI12 Punkte 1, 3 und 9). Jede Änderung des Nachtrags 20.11. trägt „Nachtrag 20.11.2026“ im Text und ihre Herkunft:
„Projektentscheid, 19.11.2026 F2 bis F5“ (Entscheidungen nach dem Cursor-Nachtrag und zu Teil B, Entwurf Abschnitt 11), „Cursor-Nachtrag“ (Cursor in `Ausgabe`, Verträge `traeger` TR2/TR3 und `zustandskern` R15) und „Projektentscheid, 20.11.2026“ (kleinste Größe 2 Spalten). Ausführbarer Vertrag des neuen Crates `dienst` und des Programms `wb-dienst`
(Teil des Plans zur Ansicht (außerhalb des Repos), Abschnitt 5). Grundlage sind die Projektentscheide (Entwurf
Abschnitt 7 und 8), die Verträge `zustandskern` (`VT`), `rasterauszug` (`RA`) und `traeger` (`TR`) und die Schrittweise API des Kerns
(`Sitzungskern`, `rust/crates/zustandskern/src/schritt.rs`).
Gebaut ist nur die Python-Referenz. Ein Rust-Bau gilt als vertragstreu, wenn er beide Fallsätze grün besteht (sichtbar und verdeckt).
„(H)“ heißt hergeleitet; „(V)“ heißt im Vertrag festgelegt, siehe Abschnitt 8.

Quellen: `VT` = `rust/spec/zustandskern/VERTRAG.md`, `RA` = `rust/spec/rasterauszug/VERTRAG.md`,
`TR` = `rust/spec/traeger/VERTRAG.md`, `EN` = der Entwurf oben.

## 1. Schnitt

Der Dienst hält **eine Sitzung** (mit `lauf` in der Startdatei beliebig viele, bis zu 8 gleichzeitig: DI12): ein Kind in einer PTY (über `traeger`), den `Sitzungskern`, je Betrachter einen Auszug (über `rasterauszug`),
eine Uhr und einen Unix-Socket. Er **übersetzt nur**: Jede Regel des Kerns bleibt im Kern, jede Regel des Rasterauszugs im Rasterauszug, jede des Trägers
im Träger. Der Dienst entscheidet nichts über Eingaben, Größen, OSC 52, Bündelung oder Rückstau; er reicht Ereignisse an den Kern, führt dessen Wirkungen
aus und macht aus seinen Nachrichten Rahmen auf dem Socket.

**`wb-dienst` ist ein Programm des Durchstichs** (Projektentscheid 6, `EN` Abschnitt 7; Nachtrag **Projektentscheid, 20.11.2026**: gilt „wird nicht ausgerollt“ für den Probelauf nicht mehr): Es wird nicht im Alltag des Betreibers gestartet, **läuft aber im Probelauf-Paket als Dienst des Benutzers** (`systemd --user`), nie als root-Dienst: ohne Root, ohne Fähigkeiten, ohne `unsafe` (unter Unix; unter Windows nur in `src/sys/windows.rs`, Abschnitt 21, Nachtrag 01.12.2026), ohne Netzwerk-Socket (der Dienst bleibt ohne TCP, die Brücke ist ein eigener Prozess).
Sein 0700-Ordner liegt unter `$XDG_RUNTIME_DIR/werkbank/` (je Benutzer, 0700, von systemd angelegt; Namen im Vertrag `bruecke`, Abschnitt 2). Die Person
steht in der Startdatei, der Socket hat nur Ordner- und Dateirechte (keine Prüfung des Gegenübers; die Peer-Prüfung kommt aus der Plattformschicht, `EN`
Abschnitt 6 Punkt 6). **Die fehlende Peer-Prüfung bleibt benannt: Im Probelauf ist der Ordner 0700 unter `$XDG_RUNTIME_DIR` die Grenze** (Projektentscheid, 20.11.2026). Das README des Crates sagt das in den ersten Zeilen.

Öffentliche API (Vorgabe für den Bau; die Außentests sehen nur das Programm und den Socket; Namen dürfen abweichen, das Verhalten nicht):

```
Startdatei::lesen(&Path) -> Result<Startdatei, StartFehler>     // DI1, Exitcode 2
rechte_pruefen(&Startdatei) -> Result<(), StartFehler>           // DI2, Exitcode 3
Dienst::neu(Startdatei) -> Result<Dienst, StartFehler>            // bindet den Socket, startet das Kind (Exitcode 1 oder 4)
Dienst::laufen(&mut self) -> i32                                  // Ereignisschleife bis SIGTERM oder SIGINT; Exitcode 0
```

Der Dienst nutzt Fäden und `std` (kein `tokio`, kein `axum`, kein `tungstenite`; `EN` Abschnitt 2). Kein TCP-Hörer (A120). Kein `unsafe` (unter Unix; unter Windows nur in `src/sys/windows.rs`, Abschnitt 21, Nachtrag 01.12.2026).
Die Referenz ist ein einfädiges Python-Programm; ein Bau darf Fäden benutzen, wenn die beobachtbare Folge nach DI4 bis DI8 dieselbe bleibt.

## 2. Aufruf

- `wb-dienst <startdatei.json>`: läuft, bis SIGTERM oder SIGINT eintrifft. Dann: Betrachter schließen, Socket-Datei entfernen, Kind beenden
  (SIGHUP, bis zu 1 s warten, dann SIGKILL, dann `waitpid`), Exitcode 0. Das Kindende allein beendet den Dienst nicht (DI8).
- `wb-dienst --version` (Entscheid des Orchestrators, 03.12.2026; Paket-Vertrag OPEN 50 und 52): genau dieses eine Argument gibt eine
  Zeile `wb-dienst <fassung>` auf stdout aus, Exitcode 0, stderr leer; in Lieferbau und Prüfbau gleich. `<fassung>` ist die Fassung des
  Crates `dienst`; der Paketbau hält sie gleich der Fassung des Pakets (`bau.py msi` endet sonst mit 65). Das Argument wird nie als
  Startdatei gelesen; eine Startdatei dieses Namens erreicht man über einen Pfad (`./--version`). Mit einem weiteren Argument gilt der
  Fehler des Aufrufs (2). Unter Windows steht der Aufruf nach dem Härten der DLL-Suche (Abschnitt 21e). Tests: `tests/fassung.rs`.
- `wb-dienst --kind <name> [argumente]`: führt ein **festes Kindprogramm** aus (Abschnitt 7, DI8). Es ist Teil des Programms (wie `tr --kind`); der Prüfclient setzt
  den Platzhalter `@dienst` in `kind.argv` auf den Pfad des Programms.
- Exitcodes beim Start (Reihenfolge der Prüfung: 2, dann 3, dann Kind, dann Bind):
  - **2** Aufruf oder Startdatei ungültig (DI1),
  - **3** Rechte am Ordner oder am Socket-Pfad (DI2),
  - **4** das Kind lässt sich nicht starten (Programm fehlt oder nicht ausführbar, Arbeitsverzeichnis fehlt; die Referenz meldet das über eine Röhre mit `CLOEXEC`),
  - **1** der Socket lässt sich aus einem anderen Grund nicht binden (kein Fall; das schon gestartete Kind wird dann beendet).
  Bei jedem Exitcode ungleich 0 beim Start steht **genau eine** nicht leere Zeile auf stderr, die mit `wb-dienst: ` beginnt; stdout bleibt leer; es bleibt keine Socket-Datei zurück.
  Nach einem Startfehler läuft kein Kind und kein Hörer.
- Keine Eingabe löst eine Panik aus.

## 3. Startdatei (DI1)

```json
{"socket":     {"ordner": "/abs/pfad", "name": "dienst.sock"},
 "betrachter": {"person": "anna", "raum": "raum-nord", "ansicht": "fenster"},
 "kind":       {"argv": ["/abs/programm", "arg"], "env": {"TERM": "xterm-256color"}, "cwd": "/"},
 "groesse":    [40, 10],
 "ruecklauf":  2000,
 "deflate":    true,
 "pruefmodus": false,
 "warteschlange_max": 33554432,
 "anfang":     {"personen": {…}, "sitzungen": [{"id": "s-alpha", …}], "regeln": {…}}}
```

- Pflicht: `socket`, `betrachter`, `kind`, `groesse`, `anfang` (mit dem neuen Schlüssel `lauf` sind `kind` und `groesse` nur zusammen oder gar nicht da, DI12). Vorgaben: `ruecklauf` 2000, `deflate` true, `pruefmodus` false, `socket.name` `dienst.sock`, `kind.cwd` `/`, `warteschlange_max` 33 554 432 (Nachtrag 20.11.2026, Projektentscheid, 19.11.2026 F4).
  **Jeder andere Schlüssel** auf der obersten Ebene, in `socket`, `betrachter` und `kind` ist ungültig (Tippfehler sollen auffallen).
- `socket.ordner`: absoluter Pfad, nicht `/`, ohne NUL. `socket.name`: ein einfacher Dateiname, nicht leer, nicht `.` oder `..`, ohne `/`, ohne Anfang `..`, höchstens 64 Byte.
  Der Pfad `ordner/name` hat höchstens **100 Byte** (Grenze von `sun_path` am Mac); mehr ist ungültig (Exitcode 2, nicht 3).
- `betrachter`: genau `person`, `raum`, `ansicht` (alle Text; `ansicht` ist `fenster` oder `browser`). `person` muss in `anfang.personen` stehen. Das ist die einzige Identität: Jeder
  Betrachter, der sich verbindet, ist diese Person in diesem Raum (`EN` Abschnitt 1: keine Anmeldung).
- `kind`: `argv` (1 bis 256 Texte, je 1 bis 4096 Byte, ohne NUL, `argv[0]` ein **absoluter Pfad**), `env` (höchstens 256 Einträge, Name nicht leer und ohne `=`, Werte Texte), `cwd` (absolut).
  Die Umgebung des Kindes ist **genau** `env` (`env_clear`), nichts sonst.
- `groesse`: `[spalten, zeilen]`, ganze Zahlen; **Spalten 2 bis 1000, Zeilen 1 bis 1000** (ein Wahrheitswert ist keine Zahl). Eine Größe mit **einer Spalte ist ungültig** (Exitcode 2; Nachtrag 20.11.2026, Projektentscheid, 20.11.2026: kleinste Größe 2 Spalten für die ganze Sitzung, Kern, PTY und Raster). Die kleinste Spaltenzahl steht in der Referenz an **einer** Stelle (`KLEINSTE_SPALTEN`; Startdatei, Ereignisse und Träger-Modell lesen dort). Die Verträge `zustandskern`, `traeger` und `rasterauszug` nennen noch „1 bis 1000“; ein eigener Nachtrag zieht sie nach. Bis dahin lehnt der Dienst Größen mit einer Spalte selbst ab (DI4). `ruecklauf`: ganze Zahl 0 bis 100 000 (Einstellung des Trägers, `TR` TR4).
  `deflate` und `pruefmodus`: Wahrheitswerte. `warteschlange_max` (Nachtrag 20.11.2026, nur zum Prüfen): ganze Zahl von 1 bis 33 554 432, **nur mit `pruefmodus` true**, sonst und bei jedem anderen Wert Exitcode 2. Sie senkt die Obergrenze der Warteschlange (DI5) für Fälle, die die Grenze Byte für Byte erreichen; ohne den Schlüssel gilt im Betrieb und im Prüfmodus 33 554 432.
- `anfang`: ein Objekt nach `VT` Abschnitt 3 mit **genau einer** Sitzung (`sitzungen` hat einen Eintrag mit Text `id`). Der Eintrag darf `zeilen`, `stand`, `bracketed_paste`, `invers` und `cursor` **nicht** nennen (sie gehören
  dem Träger; der Dienst setzt sie beim Neubau, DI6; `cursor` seit Nachtrag 20.11.2026, Projektentscheid, 19.11.2026 F2: den Anfangscursor setzt der Dienst, DI11). Nennt er `groesse`, muss sie gleich `groesse` oben sein. `anfang` muss `Sitzungskern::neu` annehmen.
- Die Datei hat höchstens **1 048 576 Byte**, ist UTF-8, ein JSON-Objekt, höchstens **128 Ebenen** tief, ohne `NaN` und `Infinity`. Eine Datei, die fehlt oder sich nicht lesen lässt: Exitcode 2.
- Alle Fehler dieses Abschnitts: Exitcode 2 mit einer Zeile auf stderr.

## 4. Rechte und Socket (DI2) — Sicherheitsstelle, das Projekt liest sie selbst

1. Der **Ordner** `socket.ordner` muss mit `lstat` ein Ordner sein: Fehlt er, ist er ein symbolischer Link (auch auf einen guten Ordner) oder ist er kein Ordner: Exitcode 3. Der Dienst legt den Ordner nie an.
2. Der Besitzer des Ordners muss der **effektive Benutzer** des Dienstes sein, sonst Exitcode 3. (Im Test herstellbar: ein Ordner eines anderen Benutzers mit Modus 0700, am Mac `/var/audit`, auf Linux `/var/lib/private` oder `/etc/ssl/private`; ein Lauf als `root` kann den Fall nicht herstellen.)
3. Der Modus des Ordners (`st_mode & 07777`) muss **genau 0700** sein. Jeder andere Wert ist Exitcode 3: 0750, 0755, 0777, 0701, 0770, 0600, 0500, 2700, 1700.
4. Der Socket-Pfad darf **nicht bestehen**: Jeder Eintrag mit diesem Namen (Datei, Socket, Ordner, auch ein hängender Link) ist Exitcode 3. Der Dienst ersetzt und löscht nie etwas, das schon da ist.
5. Der Socket hat den Modus **genau 0600**. Der Ordner mit 0700 macht die Zeit zwischen `bind` und `chmod` ungefährlich; wer `umask` nicht setzen kann, setzt den Modus gleich nach dem Binden.
6. **Kein TCP-Hörer, kein UDP, kein Netz-Socket irgendeiner Art.** Der Prüfclient zählt die Netz-Sockets des Dienstes mit `lsof -nP -a -p <pid> -i` und erwartet 0.
7. Nach SIGTERM oder SIGINT: die Socket-Datei ist weg, das Kind ist beendet, Exitcode 0. Bei einem Absturz bleibt die Datei stehen; der nächste Start lehnt sie nach Punkt 4 ab und der Betreiber räumt sie auf.
8. Der Dienst prüft das Gegenüber eines Betrügers nicht (keine Peer-Prüfung). Wer den Ordner betreten darf, darf sprechen.
9. **Admin-Urteil nur im eigenen Prozess** (Nachtrag 28.11.2026). Der Dienst läuft als der Nutzer, und Prüfmodus und Startdatei stehen in dessen Hand. Darum gilt sein Urteil, wer Admin ist und welche Firmenvorgabe gilt, nur in seinem eigenen Prozess (Anzeige, `setzen`). Keine Stelle außerhalb des Kontos traut ihm:
   - Der Schreibhelfer `werkbank-vorgabe` misst die Gegenseite am Socket selbst (H1, `rust/crates/vorgabe-helfer/src/bedienen.rs`, `partner::messen`), lehnt einen Prozess in der Einheit eines Laufs ab (H2), liest die Firmenvorgabe selbst aus der Datei mit Eigner `werkbank-vorgabe` (H3, H4) und prüft die gemessene uid gegen deren `admins` (H5, `rust/crates/vorgabe-helfer/src/helfer.rs`, `ablauf`), bevor er das erste Byte der Anfrage liest. Was der Dienst über Admins denkt, liest er nie.
   - Die Stelle liest die Regeln der Admins für Worker selbst aus der Datei von root, nur über Deskriptoren (`rust/crates/stelle/src/huelle/vorgabe.rs`), nie aus einer Nachricht des Dienstes.
   - Der Halter kennt keine Admins.
   - Ein Dienst im Prüfmodus oder mit einer veränderten Startdatei ändert deshalb weder die Firmenvorgabe noch eine Regel der Stelle. Grenze: Ist der Nutzer selbst Admin, darf jeder seiner Prozesse außerhalb jedes Einschlusses über den Helfer schreiben; Agenten der Werkbank laufen darum nur im Einschluss (DI-L11 Punkt 5).

## 5. Protokoll über den Socket (DI3 bis DI5)

Ein **Rahmen** ist `[n: u32 big endian][art: u8][nutzlast: n − 1 Byte]`. `n` zählt die Art und die Nutzlast, ist also mindestens 1.

| Richtung | Art | Name | Nutzlast |
|---|---|---|---|
| hinein | `0x01` | `Ereignis` | JSON-Objekt, ein Ereignis der Ansicht ohne `t` und ohne `betrachter` (unten) |
| hinein | `0x10` | `Uhr` | JSON `{"t": ganze Zahl ≥ 0}` (nur im Prüfmodus, DI9) |
| hinein | `0x11` | `Stumm` | JSON `{"an": bool}` (nur im Prüfmodus) |
| hinein | `0x12` | `Zustand` | leer (nur im Prüfmodus) |
| hinein | `0x13` | `Kernfehler` | leer (nur im Prüfmodus) |
| hinaus | `0x05` | `Raster` | die Bytes eines Rasterrahmens auf der Leitung nach `RA` (mit Deflate, wenn `deflate`), Sitzungsnummer **0** |
| hinaus | `0x06` | `Nachricht` | JSON-Objekt, jede Nachricht des Kerns außer `Abzug` und `Rasteraenderung` |
| hinaus | `0x07` | `Ablehnung` | JSON `{"grund": "<grund des Kerns>"}` |
| hinaus | `0x08` | `Fehler` | JSON `{"fehler": "<code>"}`, danach endet die Verbindung |
| hinaus | `0x11` | `Stumm` | leer, die Quittung auf `Stumm` (DI9) |
| hinaus | `0x12` | `Zustand` | JSON, Antwort auf `Zustand` (DI9) |

Die Nutzlast von `Raster` ist dieselbe, die der Browser später über WebSocket bekommt (`EN` Abschnitt 2). Der Rahmen nach `RA` beginnt in seinen entpackten Bytes selbst mit der Art 5; das ist die Art des Rasterrahmens, nicht die des Rahmens auf dem Socket.

### DI3 Rahmung und Fehler

- Die Rahmen dürfen in beliebigen Stücken ankommen (ein Rahmen in mehreren Lesevorgängen, mehrere Rahmen in einem); der Dienst setzt sie zusammen.
- Höchstens `n = 1 048 576` hinein. Ist `n` größer, endet die Verbindung mit `rahmen_zu_gross`, **sobald die vier Byte des Kopfes da sind** (der Dienst wartet die Nutzlast nicht ab). `n = 0`: `laenge_ungueltig`.
- **Grenze hinaus (Nachtrag 23.11.2026, Projektentscheid, 23.11.2026):** Ein Rahmen `Raster` hat höchstens `n = 16 777 217`: die Art und höchstens `RAHMEN_MAX` = 16 777 216 Byte des Rahmens nach `RA` (`rust/crates/rasterauszug/src/rahmen.rs:34`). Die Grenze gilt für den Rahmen vor Deflate, denn der Empfänger entpackt höchstens so viel (`RA` RA11, „Entpackt ein Rahmen zu mehr als 16 777 216 Byte“), und für die Bytes auf der Leitung (`RA` RA11, „Ohne Deflate gilt dieselbe Obergrenze“; mit Deflate hält sie `n` auf dem Socket in der Grenze). Das Crate `rasterauszug` begrenzt nur den Empfang; sein Kodierer schreibt einen Rahmen jeder Länge. Vor diesem Nachtrag hielt der Dienst die Grenze nicht: Er reihte jeden Rahmen des Kodierers ein (`rust/crates/dienst/src/dienst.rs:921`), und der Empfänger brach mit `rahmen_zu_gross` ab (mit Deflate ist sein Empfänger danach unbrauchbar). Ein `Abzug` von 1000 × 1000 Zellen mit eigenem Truecolor-Stil je Zelle und einem Zeichen aus vier Byte ist länger als `RAHMEN_MAX` (gemessen am Mac 23.11.2026: 16 987 373 Byte vor Deflate, also `n` = 16 987 374 ohne Deflate; mit Deflate 6 851 251 Byte auf der Leitung, der Empfänger entpackt aber zu mehr als `RAHMEN_MAX` und bricht ab). **Der Dienst prüft darum vor dem Einreihen** (`rust/crates/dienst/src/betrachter.rs`, `Raster::nimm`): Ist der Rahmen vor Deflate oder sind die Bytes auf der Leitung länger als `RAHMEN_MAX`, ist das der Fehler `raster_rahmen_zu_gross` nach DI3, wie jeder Fehler des Auszugs (`dienst.rs:923`): ein Rahmen `Fehler`, die Verbindung endet, andere Betrachter und der Kern bleiben. Der Rahmen vor Deflate wird zuerst geprüft, ein zu langer Rahmen geht nie durch Deflate. Fälle: `ein_rasterrahmen_ueber_rahmen_max_ist_rahmen_zu_gross` und `ein_kleiner_rasterrahmen_bleibt_wie_im_crate` in `betrachter.rs`. **Grenze hinaus für `Nachricht` (Nachtrag 23.11.2026, Projektentscheid, 23.11.2026, Option b):** Ein Rahmen `Nachricht` hat auf dem Socket **als Ganzes höchstens `RAHMEN_MAX` = 16 777 216 Byte**: Kopf (4 Byte), Art (1 Byte) und der JSON-Text des Dienstes mit allen Escapes (`json.rs`), also höchstens 16 777 211 Byte JSON. Gezählt werden die Bytes, die der Dienst wirklich schreibt, keine Schätzung. Der einzige Weg einer Nachricht des Kerns hinaus ist `nachricht_an` (`rust/crates/dienst/src/dienst.rs:928`), für Nachrichten des Raumkerns wie der Sitzungskerne, auch `Zwischenablage`. Die Grenze ist strenger als bei `Raster` (dort `n` bis `RAHMEN_MAX` + 1), weil der Auftrag den ganzen Rahmen nennt; jeder Empfänger mit der Grenze `RAHMEN_MAX` für `n` oder für die Nutzlast liest ihn. **Eine längere Nachricht geht nicht hinaus** (`rust/crates/dienst/src/betrachter.rs`, `json_rahmen`, seit dem Nachtrag zu allen JSON-Rahmen unten; vorher `nachricht_rahmen`). Der Betrachter bekommt stattdessen einen Rahmen `Nachricht` `{"art": "Hinweis", "hinweis": "<grund>", "sitzung": …, "t": …}`; `sitzung` und `t` stammen aus der Nachricht, wenn sie Text oder Zahl sind, sonst fehlen sie. Der Hinweis enthält kein Byte des Inhalts. Die Gründe stehen in Abschnitt 8 Punkt 19. **Die Verbindung bleibt**: Der Betrachter hat keinen Fehler gemacht, darum ist es kein Fehler dieses Abschnitts; der Kern erfährt nichts, die Meldung `Socket` folgt wie sonst. Die Grenze des Kerns `osc52_grenze` (Vorgabe 100 000 Byte roh, ohne Höchstwert, `rust/crates/zustandskern/src/regel.rs:32`) kann eine einzelne Zwischenablage über diese Grenze bringen (Base64: 4/3 der rohen Byte); die 35 MB von `di5_grenze_betrieb` sind die Summe vieler Nachrichten, keine einzelne. Fälle: `eine_ablage_an_der_grenze_geht_hinaus` (genau 16 777 216 Byte, geht unverändert hinaus), `eine_ablage_knapp_ueber_der_grenze_gibt_den_grund` (16 777 217 Byte, ohne und mit Escape: der feste Grund) und `eine_andere_nachricht_ueber_der_grenze_gibt_den_grund` in `betrachter.rs`. **Geänderte Erwartung:** alt: eine Nachricht jeder Länge ging als Rahmen `Nachricht` hinaus; neu: über 16 777 216 Byte Rahmen kommt der `Hinweis` mit festem Grund, die Verbindung bleibt; Grund: Projektentscheid, 23.11.2026 (kein Rahmen über `RAHMEN_MAX`, kein stiller Verlust). Kein Außenfall ändert sich (hergeleitet: keiner erzeugt eine einzelne Nachricht dieser Größe). **Grenze hinaus für alle JSON-Rahmen (Nachtrag 23.11.2026, Projektentscheid, 23.11.2026):** Dieselbe Grenze und dieselbe Zählweise gelten für **jeden** Rahmen hinaus mit JSON: `Nachricht`, `Ablehnung`, `Fehler` und `Zustand`. Ein Rahmen hat als Ganzes höchstens `RAHMEN_MAX` = 16 777 216 Byte (Kopf, Art, JSON-Text mit Escapes). Alle vier baut eine einzige Stelle, `json_rahmen` (`rust/crates/dienst/src/betrachter.rs`); `dienst.rs` ruft sie für `Ablehnung` (`ablehnen`), `Fehler` (`fehler`), `Nachricht` (`nachricht_an`) und `Zustand` (DI9) und bindet `json.rs` selbst nicht mehr ein. Der Fall `nur_hier_wird_json_gerahmt` prüft, dass keine andere Datei des Crates `json::bytes` aufruft, also kein JSON-Rahmen an der Grenze vorbei hinausgeht. `Raster` begrenzt `Raster::nimm` (oben), `Stumm` ist leer. Ist ein JSON-Rahmen länger, geht er nicht hinaus; der Betrachter bekommt stattdessen einen kurzen Rahmen derselben Art mit festem Grund und ohne ein Byte des Inhalts, und **die Verbindung bleibt**: bei `Nachricht` der `Hinweis` oben; bei `Zustand` `{"art": "Hinweis", "hinweis": "zustand_zu_gross"}` in einem Rahmen `Zustand` (dieselbe Form); bei `Ablehnung` `{"grund": "ablehnung_zu_gross"}`; bei `Fehler` `{"fehler": "fehler_zu_gross"}` (danach endet die Verbindung wie bei jedem `Fehler`). Die Gründe stehen in Abschnitt 8 Punkt 20. `Zustand` kann die Grenze erreichen: Er trägt `traeger_zeilen` (DI9), bei 1000 × 1000 Zellen mit Zeichen aus vier Byte schon ohne Stil mehr als 4 000 000 Byte, mit Stil je Zelle mehr als `RAHMEN_MAX` (hergeleitet aus dem gemessenen `Abzug` oben). **`Ablehnung` und `Fehler` erreichen die Grenze nie** (hergeleitet aus dem Code, Stand 23.11.2026): Eine `Ablehnung` trägt nur feste Wörter, entweder den Grund des Kerns, der `&'static str` ist (`rust/crates/zustandskern/src/kern.rs:26`, eingetragen `kern.rs:364`, weitergereicht `dienst.rs:655-656`), oder Wörter des Dienstes (`dienst.rs:1088`, `:1093`, `:1101`), oder die Ablehnung von `Starten` mit `grund`, `code` und `text` (`rust/crates/dienst/src/starten.rs:58-59`), deren Werte feste Texte sind (`starten.rs:40-46` mit `text_zu` `:64`, `starten.rs:49-55` mit `rust/crates/start/src/fehler.rs:46` und `:70`, beide `&'static str`). Ein `Fehler` trägt nur `{"fehler": <code>}` (`dienst.rs:905`); der Code ist ein Wort im Quelltext, ein Code von `KopfFehler` (`rahmen.rs`, `code`) oder `raster_` mit einem Code des Auszugs (`dienst.rs:923`, `rust/crates/rasterauszug/src/fehler.rs:102`, `&'static str`). Die gemeinsame Prüfung gilt für beide trotzdem. Fälle in `betrachter.rs`: `ein_zustand_an_und_knapp_ueber_der_grenze` (genau 16 777 216 Byte gehen unverändert hinaus, 16 777 217 Byte ergeben `zustand_zu_gross`, je ohne und mit Escape; die Daten entstehen zur Laufzeit), `ablehnung_und_fehler_ueber_der_grenze_geben_den_grund` und `nur_hier_wird_json_gerahmt`. Gegenprobe im Rust-Bau: Die Prüfung in `json_rahmen` aus, dann sind die Fälle über der Grenze rot; `ablehnen` baut den Rahmen wieder selbst mit `json::bytes`, dann ist `nur_hier_wird_json_gerahmt` rot (gemessen am 23.11.2026 mit je einer der beiden Änderungen). **Geänderte Erwartung:** alt: `Ablehnung`, `Fehler` und `Zustand` gingen in jeder Länge hinaus; neu: über 16 777 216 Byte Rahmen kommt derselbe Rahmen mit festem Grund; Grund: Projektentscheid, 23.11.2026, alle JSON-Rahmen zugleich zu begrenzen, kein Rahmen hinaus über `RAHMEN_MAX`. Kein Außenfall ändert sich (hergeleitet: keiner erzeugt einen dieser Rahmen in dieser Größe).
- Ein vollständiger Rahmen mit unbekannter Art: `art_unbekannt`. Eine Art des Prüfmodus ohne `pruefmodus`: `art_nicht_erlaubt`.
- Die Nutzlast eines `Ereignis` muss UTF-8 sein und ein JSON-Objekt (`NaN` und `Infinity` sind kein JSON): sonst `json_ungueltig`. Ist sie JSON, aber kein Objekt oder ohne Text `art`: `ereignis_ungueltig`.
  **Nachtrag 25.11.2026 (Tiefe):** Eine Nutzlast hat höchstens 127 Ebenen, sonst `json_ungueltig`. Einzige Ausnahme ist das Ereignis `Starten`: Es darf 128 Ebenen tief sein, weil die Brücke einen Körper bis 127 Ebenen in der Hülle `{"art": "Starten", "start": …}` weiterreicht (Vertrag `bruecke`, BR4). Jedes Glied für sich hat wieder höchstens 127 Ebenen; die Prüfung der Start-Struktur folgt danach wie sonst.
- Erlaubte Arten der Ansicht: `Abo`, `Groesse`, `Text`, `Taste`, `Einfuegen`, `Antwort`, `Freigabe`, `RouteWaehlen`, `EinstellungSetzen`, `RaumWechsel` (`VT` Abschnitt 4, Zeilen „Ansicht“ ohne `Verbinden` und `Trennen`).
  **Jede andere Art** (Träger, Kern, Stelle, Gateway, Uhr, auch `Verbinden`, `Trennen`, `Takt`, `Socket`, `Kindende`, `Ausgabe`): `art_nicht_erlaubt`. Ein Client darf nie das Ereignis eines anderen Absenders erfinden.
- Nennt das Ereignis `t` oder `betrachter`: `feld_verboten`. Der Dienst setzt beides (DI4, DI7).
- Prüffolge für einen vollständigen Rahmen: Art bekannt, Prüfart erlaubt, JSON, Objekt mit `art`, Art erlaubt, kein `t`, kein `betrachter`.
- **Jeder Fehler dieses Abschnitts beendet die Verbindung** (V): Der Dienst meldet `Trennen` an den Kern (der Betrachter ist sofort weg), hängt **einen** Rahmen `Fehler` hinter die schon wartenden Rahmen, liest nichts mehr von dieser Verbindung und schließt sie, sobald die Warteschlange geschrieben ist.
  Andere Betrachter und der Kern bleiben unberührt.
- Eine Verbindung, die mitten in einem Rahmen endet, ist ein einfaches Trennen (kein `Fehler`-Rahmen, kein Absturz).
- **Ablehnungen des Kerns** sind keine Fehler: Lehnt der Kern ein Ereignis ab (`taste_unbekannt`, `steuerzeichen_im_text`, `sitzung_beendet`, …), schickt der Dienst `Ablehnung` **nur an den Sender**, nach den Nachrichten desselben Schritts, und die Verbindung bleibt.
  Ablehnungen von Ereignissen, die der Dienst selbst gab (Träger, Takt, Socket), erreichen keinen Betrachter.
- **Größe mit einer Spalte (Nachtrag 20.11.2026, Projektentscheid, 20.11.2026):** Trägt ein `Abo` (mit `spalten`) oder `Groesse` eine ganze Zahl `spalten` kleiner als 2, lehnt der Dienst es ab, **bevor** der Kern es sieht: `Ablehnung` mit dem Grund `groesse_ungueltig` nur an den Sender, die Verbindung bleibt, der Kern bekommt nichts (derselbe Grund wie im Kern für Größen außerhalb des Bereichs; bis der Nachtrag zum Kern 2 Spalten selbst verlangt, steht die Prüfung hier). Das Träger-Modell lehnt eine Größe mit einer Spalte selbst ab und klemmt nie still.
- **Felder von `Groesse` (Nachtrag 22.11.2026, Projektentscheid, 22.11.2026):** Die Ansicht schickt `{"art": "Groesse", "sitzung": <Kennung>, "spalten": <ganze Zahl>, "zeilen": <ganze Zahl>}`.
  `sitzung`, `spalten` und `zeilen` sind Pflicht, `zeilen` gehört dazu. Die Felder sind die der Zeile `Groesse` in `VT` Abschnitt 4 ohne `betrachter`; `betrachter` und `t`
  setzt der Dienst (`dienst.rs:1035-1036`, `ereignis_rahmen`). Gelesen im Code von `development` vom 22.11.2026:
  - `spalten` kleiner als 2: `groesse_ungueltig` vom Dienst, bevor der Kern es sieht (Punkt oben, `dienst.rs:1039-1044`, `ereignis_rahmen`).
  - Ohne `Abo` dieses Betrachters auf die Sitzung: `kein_abo`. Fehlt `spalten` oder `zeilen`, oder liegt `spalten` nicht in 2 bis 1000 oder `zeilen` nicht in 1 bis 1000:
    `groesse_ungueltig` vom Kern (`zustandskern/src/ereignis.rs:222-237`, `:87-100`, Grenzen `kern.rs:15-20`).
  - Im Modus `lauf` ohne bekannte `sitzung`: `sitzung_unbekannt` (`dienst.rs:1048-1056`).
  - Wirkung: Der Kern merkt sich die gemeldete Größe des Betrachters und setzt sie nur, wenn dieser Betrachter die letzte Eingabe gab (`ereignis.rs:233-235`). Der Dienst
    merkt sie sich für DI6 nur bei bestehendem `Abo` (`dienst.rs:185-190`, `abo_nachfuehren`).
- Die Wirkungen `protokoll`, `an_stelle` und `abfragen` des Kerns gibt der Dienst in dieser Stufe nicht weiter (V; kein Gateway, keine Stelle, keine Abfrage).

## 6. Fall und Ergebnis des Prüfclients (DI10)

Der **Prüfclient** (`pruefclient.py`, Python 3 mit Standardbibliothek; Dekoder ist `referenz/ra_ref.py`, die Referenz des anderen Vertrags, nie ein Mutant) liest einen Fall, schreibt die Startdatei, startet `DI_BIN`, spricht als ein oder mehrere Betrachter über den Socket und schreibt **eine** JSON-Zeile.
Umgebung: `DI_BIN` (Pflicht), `DI_TMP` (Ordner für die Wegwerf-Ordner, Vorgabe `/tmp`; der Socket-Pfad bleibt unter 100 Byte), `DI_REF_DIR` (Ordner mit `ra_ref.py`). Unter Windows setzt der Prüfclient `SystemRoot` in `lauf.env` und `kind.env` der Startdatei aus seiner eigenen Umgebung, auch über einen Wert des Falls (Pflicht, Abschnitt 21g). Er gibt `REF_GEGENPROBE` nur an den Dienst weiter. Exit 0: Ergebnis geschrieben; 2: Fall ungültig; 3: Umgebung falsch (kein `DI_BIN`, kein `lsof`).

```json
{"name": "…", "regeln": ["DI3"], "datensatz": "A", "beschreibung": "…",
 "ordner": {"art": "verzeichnis|fehlt|link|datei|absolut", "modus": "0700", "absolut": ["/var/audit", "/var/lib/private"], "socket_vorher": "datei|link"},
 "start": { …Startdatei… }, "start_roh": "…", "start_auffuellen": 0, "kind_pruefen": false,
 "schritte": [ … ]}
```

- Jeder Fall hat einen Wegwerf-Ordner `/tmp/di-XXXXXXXX/` (Modus 0700) und darin den Socket-Ordner `o` (Modus nach `ordner.modus`, `fehlt`: nicht angelegt; `link`: Link auf einen guten Ordner; `datei`: eine Datei; `absolut`: der erste Ordner der Liste, der einem anderen Benutzer gehört und den Modus 0700 hat, nicht angelegt).
  `socket_vorher` legt vor dem Start eine Datei oder einen hängenden Link am Socket-Pfad an. Am Ende wird alles gelöscht.
- In `start` und `start_roh` ersetzt der Prüfclient `@ordner` (Pfad des Socket-Ordners) und `@dienst` (absoluter Pfad von `DI_BIN`). `start_roh` ist der Text der Startdatei (für ungültige Dateien); `start_auffuellen` hängt so viele Leerzeichen an (gültiges JSON, aber eine größere Datei).
- `kind_pruefen`: Der Prüfclient merkt sich die letzte Zeile `PID=<n>` im Abbild und prüft nach dem Ende, ob dieser Prozess weg ist.
- `limit` (Nachtrag 21.11.2026): die Obergrenze in Sekunden für den ganzen Fall, wenn er so viel feste CPU-Arbeit hat, dass eine ausgelastete Maschine ihn weit dehnt (`di5_grenze_betrieb`: 35 MB Zwischenablage durch Kern und Träger, 19 s bei 16 Kernen unter Last 50, über 60 s bei Last 110). Der Läufer nimmt das Größere aus `DI_ZEIT` und `limit`. Sie beendet nur das Warten auf einen Zustand, der nicht kommt; ein Fall wird durch sie nie grün.

**Schritte** (je Schritt ein Ergebnis, in der Reihenfolge):

| `art` | Felder | Wirkung |
|---|---|---|
| `Verbinden` | `betrachter` (Name im Fall, nicht der des Dienstes), `deflate` (Vorgabe wie die Startdatei), `lesen` (Vorgabe true; Nachtrag 20.11.2026) | verbindet (Wiederholung bis 5 s), wartet auf das erste Rahmen oder das Ende. Mit `lesen` false liest der Prüfclient von diesem Betrachter nichts und wartet nicht (DI5: ein Betrachter, der nichts abnimmt). Ergebnis `{"ok": true}` |
| `Lesen` | `betrachter`, `an` (Vorgabe true) | beginnt oder beendet das Lesen eines Betrachters (Nachtrag 20.11.2026). Ergebnis `{"ok": true}` |
| `Ereignis` | `betrachter`, `ereignis` | sendet einen Rahmen `Ereignis` |
| `Rahmen` | `betrachter`, `art_rahmen` (Name oder Zahl), `json` oder `hex`, `auffuellen_bis` | sendet einen beliebigen Rahmen; `auffuellen_bis` füllt die Nutzlast mit Leerzeichen bis zur Rahmenlänge `n` |
| `Roh` | `betrachter`, `hex` | schreibt rohe Byte (für Kopf und Teilrahmen) |
| `Uhr`, `Stumm`, `Kernfehler` | `betrachter` (Vorgabe: der erste), `t` / `an` | sendet den Rahmen des Prüfmodus |
| `Trennen` | `betrachter` | schließt die Verbindung von der Seite des Clients |
| `Pause` | `sekunden` | liest nebenbei; nur als Atempause zwischen Teilen eines Rahmens |
| `Warte` | `betrachter`, `bis`, `frist` (Vorgabe 20 s), `takt` | wartet, bis die Bedingung gilt: `{"text": s}` (eine Zeile des Abbilds enthält s, Klartext ohne Stil), `{"kindende": true}` (letzte `Sitzungsliste` zeigt einen Zustand ungleich `laeuft`), `{"titel": s}`, `{"nachricht": {Feld: Wert}}` (Teilvergleich einer Nachricht seit dem letzten `Zustand`), `{"ablehnung": grund}`, `{"fehler": code}`, `{"getrennt": true}`, `{"cursor": [zeile, spalte, sichtbar]}` (das Abbild zeigt diesen Cursor; Nachtrag 20.11.2026). Fehler: `{"ok": false, "fehler": "zeit"}` oder `"getrennt"`. `takt` > 0 im Prüfmodus: bei 20 ms ohne Rahmen schickt der Prüfclient eine `Uhr` um `takt` ms weiter |
| `Zustand` | `betrachter`, `mit_t`, `ohne_nachrichten`, `nachrichten_aus`, `voll`, `grenze` | im Prüfmodus: sendet `Zustand` und liest bis zur Antwort (eine **Schranke**: alles, was der Dienst vorher an diesen Betrachter geschickt hat, ist gelesen). Sonst liest er bis 150 ms Ruhe |

**Ergebnis** insgesamt: `{"start": {…}, "ergebnisse": […], "ende": {…}}`.
- `start`: ist der Start gescheitert: `{"ok": false, "exitcode": n, "stderr_zeilen": z, "stderr_beginn": bool, "socket_da": bool}` (`stderr_beginn`: erste Zeile beginnt mit `wb-dienst: `). Sonst `{"ok": true, "ordner_modus": "0700", "socket_modus": "0600", "netz_sockets": 0}`.
- `ergebnisse`: bei gescheitertem Start leer.
- `ende`: `{"exitcode": …, "socket_entfernt": bool, "kind_beendet": bool|null}` nach SIGTERM (10 s Frist, sonst `"kill"`), und, wenn der Fall `"protokoll": true` trägt, `"protokoll": [{"betrachter": "b2", "grund": "rueckstau_gerissen"}, …]`: die Zeilen des Protokolls des Dienstes (stderr, DI5) der Form `wb-dienst: betrachter <name> getrennt: <grund> (…)`, in der Reihenfolge, ohne die Zahlen (Nachtrag 20.11.2026). Trägt der Fall `"geheim": [Wort, …]`, steht dazu `"protokoll_ohne_inhalt": bool`: wahr, wenn keines der Wörter (auch nicht in Base64) in einer Zeile von stderr steht (Projektentscheid, 20.11.2026).
- Ergebnis von `Zustand`: `{"ok": true, "abbild": {"nr", "groesse", "invers", "cursor": [zeile, spalte, sichtbar], "zeilen": ["<Zeilenform>", …]} | null, "nachrichten": […] oder eine Zahl, "ablehnungen": […], "fehler": […], "abbild_fehler": […], "getrennt": bool, "antwort": <Antwort des Dienstes> | null}`.
  `nachrichten_aus` setzt `nachrichten` auf `null` (die Zahl hängt im Betrieb vom Kernelpuffer ab, DI5). `nachrichten` sind die Nachrichten (Art 6) **seit dem letzten `Zustand` dieses Betrachters**, ohne das Feld `t`, außer bei `mit_t`; danach sind die Listen leer. `abbild_fehler` nennt den Code, wenn der Dekoder einen Rahmen abgelehnt hat.
  **Nicht verglichen** wird, was von der Stückelung der PTY abhängt (`TR` TR12): kein Rahmenbyte, kein `stand`, keine Zahl der Rahmen. **Der Cursor wird verglichen** (Nachtrag 20.11.2026, Cursor-Nachtrag: der Träger meldet ihn in `Ausgabe`, DI11): `abbild.cursor` und `kern.sitzungen[].cursor`; Letzterer hängt wie `zustand` und `code` davon ab, ob die Ausgabe schon angekommen ist, und wird darum ohne `voll` entfernt. Die Zahl der Byte in der Warteschlange (`dienst.betrachter.<n>.warteschlange`, `ausstehend`) hängt von den Rahmenbyte ab; der Rahmen `Rasteraenderung` trägt seit dem Cursor `cursor` in jedem Rahmen, in dem er sich ändert (`RA`), darum sind die Zahlen der Fälle `di5_stumm_*` um 3 bis 6 Byte je Bild größer als vor dem Nachtrag.
  `dienst.warteschlange_max` (die Grenze, DI5) steht in der Antwort **nur**, wenn der Schritt `grenze` trägt (sonst entfernt der Prüfclient es).
- Verglichen wird das **Abbild nach Ruhe**, die Folge der übrigen Nachrichten, Ablehnungen, Fehler, Exitcodes, Rechte und der Zustand des Dienstes (DI9).
- Jeder Fall wartet vor einem Vergleich auf ein Ende, das von der Zeit nicht abhängt: Das Kind startet **nie von selbst** (DI8: erst nach einem Startbyte des Clients), und jede Ausgabe, die der Fall prüft, hat eine Marke, auf die er wartet.

## 7. Regeln

### DI4 Betrachter

- Jede Verbindung, die der Dienst annimmt, ist ein Betrachter mit dem Namen `b<n>`; `n` zählt ab 1 in der Reihenfolge des Annehmens und wird **nie** wieder vergeben.
- Beim Annehmen gibt der Dienst dem Kern `Verbinden` mit `betrachter`, `person`, `raum`, `ansicht` aus der Startdatei. Dann gehen die Nachrichten des Kerns hinaus (`Einstellungen`, `Routen`, `Sitzungsliste`, `Anfragen`, `Agenten`). Ein Raster kommt erst nach einem `Abo` (`VT` R4).
- Jedes Ereignis der Ansicht geht mit `betrachter` gleich dem Namen der Verbindung und `t` gleich der Uhr (DI7) an den Kern. Der Dienst merkt sich das letzte angenommene `Abo` (und `Groesse`) mit der gemeldeten Größe des Betrachters (für DI6).
- **Nachrichten aus dem Kern** (in Reihenfolge des Kerns je Betrachter): `Abzug` und `Rasteraenderung` gehen durch `Verbindung::nimm(0, …)` des Betrachters (`RA` RA5 bis RA13, Sitzungsnummer 0, ein Kontext je Verbindung, `deflate` nach der Startdatei) und werden, wenn ein Rahmen entsteht, als Art 5 geschickt; entsteht keiner, wird nichts geschickt. Alle anderen gehen als Art 6. Lehnt `nimm` eine Nachricht ab, ist das ein Fehler des Dienstes: `Fehler` mit dem Code `raster_<code>` und Ende der Verbindung.
- Reihenfolge der Wirkungen eines Schritts: erst `groessen`, dann `pty` (DI8), dann die Nachrichten je Betrachter nach Nummer des Betrachters, dann die `Ablehnung` an den Sender.
- **Größenwechsel mit mehreren Betrachtern (Nachtrag 21.11.2026):** Die Ereignisse, die der Träger für eine neue Größe meldet (abgeschnittene oder umbrochene Zeilen, Cursor), gibt der Dienst erst **nach** den Nachrichten und der `Ablehnung` desselben Schritts an den Kern (sie sind der nächste Schritt). So bekommt jeder Betrachter zuerst den `Abzug` für die neue Größe und danach die `Rasteraenderung` gegen diesen. Ein Größenwechsel beendet keine Verbindung: kein `Fehler` `raster_luecke`, `raster_cursor_ungueltig` oder `raster_kein_abzug` für einen Größenwechsel, auch nicht bei zwei `Groesse` hintereinander oder bei Betrachtern mit verschiedener gemeldeter Größe. Ein echter Fehler im Strom bleibt ein Fehler (DI4, `RA` RA12).
- **Trennen** (Ende der Verbindung, Lesefehler, Schreibfehler, nach einem Fehler nach DI3): `Trennen` an den Kern, höchstens einmal je Betrachter. Der Auszug des Betrachters endet mit der Verbindung. Ein neuer Betrachter braucht ein neues `Abo` und bekommt einen vollen Abzug (`VT` R4, `RA` RA13).
- Die Sitzung überlebt jeden Betrachter. Keine Verbindung und keine Trennung ändert die Sitzung oder das Kind.

### DI5 Rückstau (`VT` R14)

- Jeder Betrachter hat eine **Warteschlange** der Rahmen, die der Dienst für ihn angenommen und der Socket noch nicht abgenommen hat. Geschrieben wird nicht blockierend, ein Rahmen darf teilweise geschrieben werden, der Rest bleibt vorn in der Schlange, die Reihenfolge bleibt. Der Dienst blockiert nie an einem Betrachter.
- **`ausstehend`** eines Betrachters ist die Zahl der Byte der Warteschlange: Summe der **ganzen Rahmen auf dem Socket** (Kopf von 5 Byte plus Nutzlast) für alle nicht oder nur teilweise geschriebenen Rahmen (bei einem teilweise geschriebenen Rahmen der Rest). Die Byte im Kernelpuffer des Sockets zählen **nicht** (offener Messpunkt, Abschnitt 10). Rahmen `Ablehnung`, `Fehler` und `Zustand` zählen mit, lösen aber keine Meldung aus.
- **Meldung `Socket`:** Nach **jeder Nachricht des Kerns**, die der Dienst für einen Betrachter behandelt (auch wenn kein Rahmen entstand), und nach **jedem Schreiben, das die Schlange verkürzt hat**, wenn sie davor nicht leer war, gibt der Dienst dem Kern ein Ereignis `Socket` mit `betrachter` und `ausstehend` (Wert in diesem Augenblick, nach dem Versuch zu schreiben) (V).
  Die Meldungen gehen **breitenweise**: Sie warten, bis alle Nachrichten des laufenden Schritts behandelt sind, und werden dann der Reihe nach gegeben; deren Nachrichten kommen hinter die schon geplanten (so bleibt die Folge `von`/`stand` des Kerns je Betrachter unverändert). Eine Meldung für einen schon getrennten Betrachter entfällt.
- Der Dienst verwirft nie ein Rahmen der Schlange. Ob ein Bild verfällt, entscheidet allein der Kern nach `ausstehend` (`VT` R14 Punkt 2).
- Ein langsamer Betrachter bremst keinen anderen (V): Solange ein Betrachter nichts abnimmt, laufen Kern, Träger und alle anderen Betrachter weiter.
- **Prüfmodus `Stumm`:** Ein stummer Betrachter bekommt nie ein Byte geschrieben (der Kernelpuffer gilt als 0 Byte groß). Alles bleibt in seiner Schlange, `ausstehend` wächst, der Kern lässt Bilder verfallen. Mit `Stumm` aus schreibt der Dienst die Schlange, meldet und der Kern holt nach (`VT` R14 Punkt 3): Das Abbild des Betrachters wird vollständig, ohne Lücke.
  Der Rahmen `Zustand` geht wie jeder Rahmen durch die Schlange; ein stummer Betrachter bekommt die Antwort erst nach `Stumm` aus (der Prüfclient nimmt für die Schranke einen anderen Betrachter).

- **Harte Obergrenze (Nachtrag 20.11.2026, Projektentscheid, 19.11.2026 F4):** Je Betrachter gilt die Obergrenze **33 554 432 Byte** für `ausstehend` (die Byte der Warteschlange, gezählt wie oben; der Kernelpuffer zählt nicht). Sie ist ein Sicherheitsnetz neben R14, nicht dessen Ersatz.
  - **Wann:** Nach jedem Rahmen, den der Dienst in die Schlange gelegt und für den er das Schreiben versucht hat, ist die Schlange **größer** als die Grenze (`ausstehend` > Grenze). Genau die Grenze gilt noch; ein Byte darüber trennt.
  - **Was:** Der Dienst verwirft die Schlange, meldet `Trennen` an den Kern (der Betrachter ist sofort weg), schließt den Socket (kein `Fehler`-Rahmen: die Schlange ist voll und wird nicht mehr geschrieben) und schreibt **eine Zeile** in sein Protokoll, das ist stderr: `wb-dienst: betrachter <name> getrennt: rueckstau_gerissen (ausstehend <n> Byte, Grenze <m> Byte)`. Der Prüfclient wertet nur Name und Grund aus (`ende.protokoll`); die Zahlen hängen im Betrieb vom Kernelpuffer ab. Andere Betrachter, der Kern und das Kind bleiben unberührt. Beides ist bestätigt (Projektentscheid, 20.11.2026): Trennen **ohne** `Fehler`-Rahmen, Protokoll des Dienstes ist stderr.
  - **Die Protokollzeile enthält keine Inhalte der Sitzung** (Projektentscheid, 20.11.2026, Auflage): nur den Namen des Betrachters, den Grund und die Zahlen; keine Byte aus Zeilen, Titel, Zwischenablage, Eingaben oder der Startdatei. Der Prüfclient prüft das mit dem Fall-Feld `geheim` (Wörter, die in der Sitzung vorkommen, auch in Base64): `ende.protokoll_ohne_inhalt` muss wahr sein (Fälle `di5_grenze_drueber` mit Titel und Zeilen, `di5_grenze_betrieb` mit Zwischenablage; Mutant `stau_grenze_protokoll_mit_inhalt`).
  - **Neuverbinden:** Der getrennte Betrachter verbindet sich neu, wie jeder andere, mit neuem Namen (`b<n>` wird nie wieder vergeben, DI4); nach dem `Abo` bekommt er einen **vollen Abzug** (`VT` R4, `RA` RA13), das Abbild gleicht dem des Trägers.
  - **Wie ein Fall die Grenze erreicht, ohne die Maschine zu fragen:** (1) Im Prüfmodus senkt die Startdatei `warteschlange_max` die Grenze; ein `Stumm` gestellter Betrachter nimmt nichts ab (Kernelpuffer 0 Byte), die Rahmen der Bilder, die der Fall der Reihe nach auslöst, sind Rasterrahmen ohne Deflate (feste Byte nach `RA`, nicht JSON). Die Fälle `di5_grenze_genau` (Schlange genau gleich der Grenze: bleibt) und `di5_grenze_drueber` (Grenze um ein Byte kleiner: trennt) stehen auf der Länge, die die Referenz misst; ein Bau mit anderen Rahmenbytes fällt dort rot. (2) **Der Wert im Betrieb steht fest:** Ohne `warteschlange_max` gilt 33 554 432 (der Fall `di5_grenze_vorgabe` liest ihn mit `Zustand` und `grenze` aus der Antwort `dienst.warteschlange_max`); der Fall `di5_grenze_betrieb` läuft **ohne Prüfmodus** und mit der echten Grenze: Ein Betrachter, der nie liest, bekommt Inhalte der Zwischenablage (OSC 52, je 90 000 Byte, 292 Stück, zusammen mehr als die Grenze plus jeder Kernelpuffer) und wird getrennt, ein lesender Betrachter bleibt, der neue Betrachter bekommt das volle Abbild. Die Zahl der Rahmen bis zum Trennen hängt dort vom Kernelpuffer ab und wird nicht verglichen.

### DI6 Fehler im Kern (`VT` Abschnitt 7 Punkt 27)

Gibt ein Schritt des Sitzungskerns einen Fehler (`Err`, etwa über der Grenze von 33 554 432 Byte Nachrichten je Schritt), ist der Kern verbraucht. Der Dienst **baut ihn neu** und geht so vor (V):
1. `Sitzungskern::neu` mit `anfang` der Startdatei, dabei in der Sitzung `groesse` = die jetzige Größe des Trägers, `zeilen` = die Zeilen, die der Träger dem Kern zuletzt gemeldet hat, `stand` = der letzte `stand` des Trägers, `bracketed_paste` und `invers` = die Modi des Trägers.
2. Ist das Kind schon zu Ende: `Kindende` mit dem Code.
3. Für jeden Betrachter in der Reihenfolge der Nummern: `Verbinden` (gleicher Name, gleiche Person), und hatte er ein Abo: `Abo` mit seiner zuletzt gemeldeten Größe.
4. Die Wirkungen des Fehlerschritts gehen **verloren** (der Fehler hat sie nie ausgegeben); die letzte Eingabe geht verloren.
1a. (Nachtrag 20.11.2026, Projektentscheid, 19.11.2026 F2, **berichtigt am 20.11.2026**) In `anfang.sitzungen[0]` steht außerdem `cursor`: **der Cursor, den der Träger dem Kern zuletzt gemeldet hat** (anfangs `[0, 0, true]`, DI11), dieselbe Quelle und derselbe Zeitpunkt wie `zeilen` und `stand`. Der Wortlaut „aus `zustand`“ am 19.11.2026 F2 gilt nicht mehr: Der `cursor` aus `zustand` des alten Kerns weicht ab, wenn eine Synchronisierung (DEC 2026) wartet, denn der Kern hält Zeilen **und** Cursor bis zur Freigabe zurück; der neue Kern bekommt dann Zeilen und Cursor des Trägers, beide vom selben Zeitpunkt (Fall `di6_kernfehler_sync`, Mutant `kernfehler_cursor_aus_zustand`). Ohne den Cursor zeigte jeder Betrachter bis zur nächsten `Ausgabe` einen unsichtbaren Cursor (`RA` R6).
Jeder Betrachter bekommt dann die Nachrichten des Verbindens (`Einstellungen`, `Routen`, `Sitzungsliste` mit dem jetzigen Zustand, `Anfragen`, `Agenten`) und einen **vollen Abzug**, als hätte er neu abonniert; sein Auszug (`RA`) nimmt den Abzug an, gleich welchen Stand er hatte. Sein Abbild gleicht danach dem des Trägers, **auch im Cursor**. Die Verbindungen bleiben.

### DI7 Uhr (`VT` Abschnitt 1)

- **Betrieb (`pruefmodus` false):** Die Uhr ist monoton, in ganzen ms seit dem Start, nie fallend. Jedes Ereignis trägt die Uhr. Der Dienst ruft den Kern an `naechste_frist()`: Ist sie fällig, gibt er ein `Takt` mit der jetzigen Zeit. Die Schleife wartet höchstens bis zur nächsten Frist. Ein gebündeltes Bild (R5) kommt also ohne Zutun eines Clients an.
- **Prüfmodus:** Die Uhr beginnt bei 0 und ändert sich **nur** durch einen Rahmen `Uhr` (jeder Betrachter darf ihn senden). `t` ist eine ganze Zahl ab 0 und nicht kleiner als die jetzige Uhr, sonst `uhr_faellt` (Fehler nach DI3, die Uhr bleibt). Der Dienst setzt die Uhr, gibt dem Kern ein `Takt` mit `t` und führt die Wirkungen aus. Der Dienst weckt sich im Prüfmodus nie selbst für Zeitgeber.
  Nutzlast ungleich `{"t": n}` (Zahl mit Bruch, Text, negativ, weitere Schlüssel, kein Objekt): `uhr_ungueltig`.
- Das Feld `t` aller Ereignisse des Dienstes (Verbinden, Trennen, Ereignisse der Ansicht, des Trägers, `Socket`, `Takt`) ist die Uhr in diesem Augenblick. Die Uhr geht nie zurück.

### DI8 Kind

- Der Dienst startet das Kind **nach** Prüfung der Startdatei und der Rechte und **vor** dem Binden des Sockets (so gibt es nie einen Socket, solange ein Startfehler des Kindes noch möglich ist; ein Prüfclient, der auf den Socket wartet, sieht nie einen Dienst, der gleich mit Exitcode 4 endet). Das Kind liest nichts, bevor der Dienst die PTY liest; es schreibt in den PTY-Puffer. Es läuft in einer PTY von der Größe `groesse`, in einer eigenen Sitzung mit der PTY als Steuerterminal, mit `argv`, **genau** der Umgebung `env` und dem Arbeitsverzeichnis `cwd`. Es bekommt keine weitere Variable.
- Die Ausgabe der PTY geht stückweise an den Träger (`TR` TR2). Dessen Ereignisse gehen mit `sitzung` und `t` an den Kern. Das Ende des Kindes meldet er **nach** der letzten Ausgabe als `Kindende` mit `code`: dem Exitcode (0 bis 255) oder, endet das Kind durch ein Signal, **128 plus die Signalnummer** (`TR` Abschnitt 7 Punkt 11). Danach bleibt die Sitzung lesbar; der Kern lehnt Eingaben mit `sitzung_beendet` ab; der Dienst läuft weiter.
- Die Wirkung `pty` des Kerns schreibt die Bytes **unverändert** an den Master der PTY (kein Umwandeln, kein Ergänzen), nicht blockierend (ein volles Eingabepuffer lässt den Rest in einer Schlange warten). Eingaben sind PTY-Byte nach `VT` R1; der Dienst kennt keine Taste.
- Die Wirkung `groessen` setzt die Größe der PTY (`TIOCSWINSZ`) **und** gibt sie dem Träger. Das geschieht **vor** dem Schreiben der `pty`-Bytes desselben Schritts, so dass das Kind nach einer Eingabe schon die neue Größe liest (V; `VT` R3: nur der Kern setzt die Größe). Die Ereignisse des Trägers nach der Größenänderung (`TR` TR3) gehen an den Kern.
- Der Dienst führt kein `GroessenFolge` aus (der Kern lehnt es ab, `VT` R3).
- **Feste Kindprogramme** (`wb-dienst --kind <name> …`; Standardbibliothek, ohne Hilfsprogramme; **Nachtrag 24.11.2026**: nur im Prüfbau, also mit dem Merkmal `pruefbau`; der Lieferbau kennt `--kind` nicht, behandelt es wie jedes unbekannte Argument und enthält keinen Code der Kindprogramme): Jedes setzt das Terminal auf roh ohne Echo, schreibt `BEREIT` mit `\r\n`, liest **ein Startbyte** und handelt dann. So läuft keine Ausgabe vor dem Betrachter und keine Folge hängt vom Zeitverhalten ab. Der Fall wartet auf `BEREIT` und schickt dann das Startbyte (ein `Text` `g`).
  - `ausgabe <hex>`: schreibt die Byte, endet mit 0.
  - `geteilt <hex1> <hex2> [s]`: schreibt die ersten Byte, wartet 3 ms, schreibt die zweiten (zwei getrennte Lesevorgänge der PTY; die zweite Ausgabe liegt in der Bündelungsfrist der ersten); mit `s` wartet es danach so lange, sonst endet es.
  - `ausgabewarte <hex> <s>`: schreibt die Byte und wartet s Sekunden (das Kind endet nicht von selbst).
  - `ende <code>`: endet mit dem Code. `signal <nr>`: sendet sich selbst das Signal.
  - `zeilen <n>`: schreibt `Z000001` bis `Z<n>` (6 Ziffern), je mit `\r\n`, endet mit 0.
  - `eingabe <n>`: liest `n` weitere Byte, schreibt `EINGABE <hex>`.
  - `klammer <n>`: schreibt `ESC[?2004h` und `KLAMMER`, liest `n` Byte, schreibt `EINGABE <hex>`.
  - `bilder <n>`: je weiteres Byte ein Bild (`ESC[H`, vier Zeilen `Bild kkkk Zeile j ` plus 40 mal `x`), nach einem weiteren Byte `ENDE`; mit einem zweiten Argument wartet es danach so viele Sekunden.
  - `groesse`: schreibt `GROESSE <zeilen> <spalten>` (aus der PTY gelesen).
  - `umgebung <NAME…>`: schreibt je Name `NAME=<Wert>` oder `NAME=-`, dann `CWD=<Pfad>` und `ANZAHL=<Zahl der Variablen>` ohne `CPATH`, `LIBRARY_PATH`, `MANPATH`, `SDKROOT` und `__CF_USER_TEXT_ENCODING` (das Python des Xcode-Wrappers am Mac fügt sie ein; ein Rust-Kind kennt sie nicht).
  - Nachtrag 20.11.2026: `still <s>`: schreibt **nichts** (auch kein `BEREIT`) und liest nichts, wartet s Sekunden (der Anfangscursor vor jeder Ausgabe, DI11). `stufen <hex1> [<hex2> …]`: wie jedes Kind nach `BEREIT` und dem Startbyte schreibt es die Byte `hex1`; jedes weitere Stück schreibt es erst nach **einem weiteren Byte** vom Client (so trifft jedes Stück einzeln beim Träger ein, ohne Zeitverhalten); nach dem letzten endet es mit 0 (Cursorschritte, DECTCEM, Umbruch, DI11). `fuellen [@<hex>] <n1> [<n2> …]`: mit `@<hex>` schreibt es **nach dem Startbyte und vor dem ersten Bild** diese Byte (ein Titel für die Prüfung der Protokollzeile; Nachtrag 21.11.2026: früher vor `BEREIT` nach einer Wartezeit von 300 ms, jetzt ohne Zeitannahme, denn der Betrachter hat `BEREIT` gesehen); je Bild (das erste nach dem Startbyte, jedes weitere nach einem Byte) schreibt es `ESC[H` und `n_k` mal einen Buchstaben (`a`, `b`, …, der Buchstabe wechselt je Bild), nach einem letzten Byte `ESC[2;1H` und `ENDE` (Bilder von bekannter Größe für die Obergrenze, DI5). `osc52viele <n> <b> [wort]`: schreibt `n` Folgen `ESC]52;c;<base64 von b Byte>BEL` (je 120 000 Zeichen bei b = 90 000; die Byte beginnen mit `wort`, sonst `k`), dann `ENDE` (der Betrieb mit der echten Obergrenze, DI5).
  - `titel <text>`: schreibt OSC 2 und `fertig`. `warte <s>`: ignoriert SIGHUP, schreibt `PID=<n>`, wartet s Sekunden (nur SIGKILL beendet es: der Dienst muss es nach SIGHUP und 1 s Wartezeit mit SIGKILL beenden).
- Die Fälle benutzen nur Ausgaben, die der Träger ohne Umbruch und ohne breite Zeichen darstellt (einfacher Text, `\r\n`, SGR, `ESC[H`, `ESC[2J`, die Modi 5, 2004 und 2026, OSC 0, 2 und 52). Die Referenz ersetzt den Träger durch ein kleines Modell dafür (Abschnitt 9, Stichprobe). Das Modell wurde im Nachtrag 20.11.2026 an `tr-ref` nachgemessen und an zwei Stellen berichtigt (beide fielen erst bei 2 und 3 Spalten auf): Ein Zeilenvorschub (`LF`) lässt den ausstehenden Umbruch stehen, und „Zeile ab Cursor löschen“ (`ESC[K`) löscht bei ausstehendem Umbruch nichts. Das Modell lehnt eine Größe mit weniger als 2 Spalten ab (`ValueError`, kein stilles Klemmen; Nachtrag 20.11.2026, Projektentscheid, 20.11.2026) und liest eine OSC-Zeichenfolge in einem Stück (sie darf 120 000 Zeichen haben).

### DI9 Prüfmodus

`pruefmodus` schaltet die Rahmen `Uhr`, `Stumm`, `Zustand` und `Kernfehler` und die eingespeiste Uhr (DI7) frei. Ohne ihn sind sie `art_nicht_erlaubt`. Er ist für Prüfläufe; im Alltag ist er aus.
- `Stumm` (`{"an": bool}`; sonst `stumm_ungueltig`): DI5. Der Dienst quittiert mit einem leeren Rahmen `0x11`: bei `an` **vor** dem Stummschalten (er erreicht den Betrachter noch), bei `aus` **hinter** der geschriebenen Schlange. Der Prüfclient wartet im Schritt `Stumm` auf die Quittung (5 s); so ist die Reihenfolge gegenüber den Rahmen anderer Betrachter festgelegt. `Kernfehler`: der Dienst verhält sich, als hätte der nächste Schritt des Kerns einen Fehler gegeben, und baut sofort neu (DI6).
- `Zustand` antwortet mit `{"kern": {"sitzungen": [{id, titel, zustand, code, groesse, letzte_eingabe, dialog, bracketed_paste, invers, cursor}], "betrachter": {Name: {person, raum, abos, ausstehend, verfallen, rueckstand}}},
  "dienst": {"betrachter": {Name: {"warteschlange": Byte, "stumm": bool}}, "kind": {"ende": bool, "code": null|n}, "kernbau": Zahl der Kerne bisher, "traeger_zeilen": [Zeilenform…], "warteschlange_max": Byte}}`.
  Das ist der Zustand des Kerns (`Sitzungskern::zustand`) ohne `stand` und der Zustand des Dienstes. `kernbau` ist 1 nach dem Start.
  Der Prüfclient **entfernt** aus der Antwort `dienst.traeger_zeilen`, `dienst.kind` und je Sitzung `zustand`, `code` und `cursor`, es sei denn, der Schritt `Zustand` trägt `voll`: Diese Werte hängen davon ab, ob Ausgabe und Kindende schon angekommen sind. Ein Fall mit `voll` wartet vorher darauf.

### DI11 Cursor (Nachtrag 20.11.2026, Projektentscheid, 19.11.2026 F2, Cursor-Nachtrag)

Quelle: `VT` R15 (der Kern führt den Cursor je Sitzung und reicht ihn durch), `TR` TR2 und TR3 (`Ausgabe` trägt `cursor` immer), Projektentscheid, 19.11.2026.
1. **Anfangscursor.** Der Dienst baut den Kern beim Start mit `anfang.sitzungen[0].cursor` gleich **`[0, 0, true]`**, immer, auch wenn das Kind noch nichts geschrieben hat. Der erste `Abzug` eines Betrachters trägt ihn; der Auszug (`RA`) zeigt `(0, 0, sichtbar)` statt `(0, 0, unsichtbar)`. Die Startdatei darf `cursor` nicht nennen (DI1).
2. **Meldung des Trägers.** Der Träger meldet `Ausgabe` **immer mit** `cursor` (`[zeile, spalte, sichtbar]`), auch bei einem reinen Cursorschritt (keine Zeile ändert sich). Eine `Ausgabe` entsteht, wenn eine Zeile **oder der Cursor** von der letzten Meldung abweicht; `[0, 0, true]` gilt als gemeldet. Das Träger-Modell der Referenz setzt das für die festen Kindprogramme um: Stelle (`zeile`, `spalte`; ausstehender Umbruch bleibt auf der letzten Spalte), `sichtbar` nach DECTCEM (`ESC[?25l` und `ESC[?25h`).
3. **Größenänderung.** Der Träger klemmt den zuletzt gemeldeten Cursor auf die neue Größe (`[min(zeile, zeilen − 1), min(spalte, spalten − 1), sichtbar]`, wie der Kern, `VT` R15 Punkt 8), bevor er vergleicht (`TR` TR3). **Bekannte Grenze des Träger-Modells (gemessen gegen `tr-ref`, Nachtrag 20.11.2026; Projektentscheid, 20.11.2026: das Festschreiben des Verhaltens von `alacritty_terminal` macht der Nachtrag zu `traeger` und `zustandskern`, im Vertrag `dienst` steht nur der Verweis, dass das Modell hier vereinfacht):** Schrumpfen die Spalten und steht der Cursor rechts vom neuen Rand, bricht `alacritty_terminal` ihn um (Spalte minus neue Breite, die Zeilen wandern mit); das Modell klemmt nur. Davon hängt **kein Fall** ab: Die Fälle der Größenänderung halten den Cursor links vom neuen Rand (`di11_cursor_groesse`). Ein Bau mit dem echten Träger zeigt in diesem Randfall den Cursor von `alacritty_terminal` (Vertrag `traeger` TR3).
4. **Neubau.** Siehe DI6 (1a): der Cursor des Trägers geht als `anfang.sitzungen[0].cursor` mit (Projektentscheid, 20.11.2026); jeder Betrachter sieht ihn im vollen Abzug, ob sichtbar oder nicht, auch bei wartender Synchronisierung (`di6_kernfehler_sync`: das Abbild vor dem Fehler zeigt noch den alten Stand, danach Zeilen und Cursor des Trägers).
5. **Was der Prüfclient vergleicht.** `abbild.cursor` (`[zeile, spalte, sichtbar]`) und `kern.sitzungen[].cursor` in der Antwort `Zustand`. Der Schritt `Warte` kennt `{"cursor": [z, s, sichtbar]}` und wartet, bis das Abbild den Cursor zeigt; damit sind reine Cursorschritte ohne Textmarke prüfbar.
6. **Abhängigkeit von der kleinsten Spaltenzahl (Projektentscheid, 20.11.2026).** Von der kleinsten Spaltenzahl 2 hängen ab: `di1_start_eine_spalte` (Exitcode 2), `di1_start_zwei_spalten` (2 Spalten gelten, das Abbild bricht nach jedem Zeichenpaar um), `di4_groesse_eine_spalte` (Ablehnung `groesse_ungueltig`). Alle Fälle des Cursors (`di11_*`) benutzen mindestens 20 Spalten.

### DI12 Ein Dienst, mehrere Sitzungen (Nachtrag 20.11.2026)

Herkunft: „Projektentscheid, 20.11.2026 (a)“ (Pflicht), Nachträge 20.11.2026 (Start-Struktur höchstens 4096 Byte, `sitzung` vergibt der Dienst), (Prüfstelle `start`) und (the maintainers Vertrag 1, `lauf.einstellungen`).
**Alle Regeln DI1 bis DI11 gelten unverändert, wenn die Startdatei kein `lauf` hat (Einzelbetrieb): 97 sichtbare und 75 verdeckte alte Fälle bleiben Byte für Byte gleich und grün.**
Die Brücke (`rust/spec/bruecke/`) ist der Gegenstand des Vertrags `bruecke`; sie nutzt `Starten`, `Gestartet`, `Ablehnung` und die Rahmen dieses Vertrags.

1. **Startdatei.** Neuer optionaler Schlüssel `lauf`: `{"programm": "/abs/pfad", "env": {…}, "groesse": [spalten, zeilen], "einstellungen": "/abs/pfad"}`. Genau diese vier Schlüssel (dazu optional `sitzungen`, Punkt 13, `ziellisten` und `laufzeit`, Punkt 15, `marker_datei` und `marker_ordner`, Punkt 14, und `nummer_max`, nur mit `pruefmodus`, siehe unten; Nachtrag 10.12.2026: `gate_kanal`, Abschnitt 22 Punkt 1);
   `programm` und `einstellungen` absolute Pfade ohne NUL (höchstens 4096 Byte), `env` wie `kind.env`, `groesse` wie `groesse` (Spalten 2 bis 1000, Zeilen 1 bis 1000).
   **`lauf.einstellungen`** (Nachtrag) ist der Pfad der Einstellungsdatei (Vertrag 2). Der Dienst liest ihn **nur aus der Startdatei**, nie aus der Anfrage der Ansicht, nie über `argv`.
   - Mit `lauf` sind `kind` und `groesse` **optional, aber nur zusammen**: beide oder keines (sonst Exitcode 2). Ohne beide startet der Dienst mit **null** Sitzungen; `anfang.sitzungen` fehlt dann oder ist leer (sonst Exitcode 2).
     Mit beiden startet er eine erste Sitzung aus `kind` wie bisher (Kennung aus `anfang.sitzungen[0].id`), die mit `lauf` **nicht** die Form `s-<n>` haben darf (sonst Exitcode 2; die Kennungen von `Starten` gehören dem Dienst).
   - `lauf.nummer_max` (ganze Zahl 1 bis 999 999 999, **nur mit `pruefmodus`**, sonst Exitcode 2) senkt die Zahl der Kennungen, die `Starten` insgesamt vergibt (Vorgabe 999 999 999; bis zum Nachtrag P25 1 bis 255, Vorgabe 255); nur zum Prüfen, wie `warteschlange_max`.
   - `lauf.rahmen_max` (ganze Zahl 1 bis 255, **nur mit `pruefmodus`**, sonst Exitcode 2; Nachtrag P25, Abschnitt 19) senkt die Zahl der Rasternummern der Sitzungen von `Starten` (Vorgabe 255); nur zum Prüfen.
   - Ohne `lauf` ist `Starten` (und `Beenden`) keine erlaubte Art: Fehler `art_nicht_erlaubt` (DI3), die Verbindung endet.
2. **Je Sitzung ein eigener Satz** aus Träger, `Sitzungskern` (mit genau dieser einen Sitzung, `VT` unverändert), Kind und PTY. Der Auszug je Betrachter ist **ein** `Verbindung` je Betrachter (ein Deflate-Kontext, `RA`), der den Zustand je Sitzungsnummer
   hält; Betrachter mit Abo auf zwei Sitzungen haben zwei Bilder in derselben Verbindung. Dazu gibt es einen **Raumkern** (ein Kern ohne Sitzung), der die Nachrichten `Einstellungen`, `Routen`, `Anfragen`, `Agenten` liefert.
   - `Verbinden`, `Trennen` und `Takt` gehen an **alle** Kerne (Raumkern zuerst, dann die Sitzungen in der Reihenfolge ihres Starts); ein Betrachter, der sich verbindet, ist in jedem Kern verbunden, und `Socket` (DI5) geht mit derselben Zahl `ausstehend` an alle Kerne.
   - Von den Nachrichten der Kerne gehen `Einstellungen`, `Routen`, `Anfragen`, `Agenten` und `Leeren` **nur vom Raumkern** an die Betrachter; die `Sitzungsliste` der Kerne wird nie weitergegeben, der Dienst schickt seine eigene (Punkt 5). Alle anderen
     Nachrichten (`Abzug`, `Rasteraenderung`, `Nachricht`, `Zwischenablage`, `Hinweis`, `Dialog`, …) kommen aus dem Kern der Sitzung, auf die sie sich beziehen.
   - **Sitzungsnummer** (`RA`, ein Byte, „Rasternummer“): die Sitzung aus `kind` hat die Nummer **0**, eine Sitzung von `Starten` eine Nummer von 1 bis 255. Die Rasterrahmen tragen sie. **Nachtrag P25 (Abschnitt 19):** Die Rasternummer ist von der Kennung getrennt. Die Sitzung `s-<n>` hat die Nummer n nur, solange n höchstens 255 ist und n in diesem Lauf noch nie vergeben war; welche Nummer eine Sitzung trägt, sagt allein das Feld `nr` der `Sitzungsliste` (Punkt 5). Wer die Nummer aus der Kennung ableitet, liest falsche Rahmen.
3. **Route `Starten`** (Ereignis der Ansicht `{"art": "Starten", "start": {…}}`; keine anderen Schlüssel, sonst `Ablehnung start_form`). Der Dienst entscheidet selbst; der Kern sieht das Ereignis nie. Prüffolge (die erste Verletzung antwortet, nichts startet):
   1. **Prüfung der Start-Struktur, Stufen 1 bis 13** an **einer** Stelle (`start_form`, Punkt 4; Nachtrag): Die Struktur kommt als JSON-Wert; der Dienst gibt dem Crate `start` ihre **kanonische Form** (kompakt, Schlüssel sortiert, UTF-8, nicht-ASCII ohne `\u`-Ersatz) und ruft `start::lesen_anfrage`. Die Stufen, ihre Codes und festen Texte stehen in the maintainers Vertrag 1
      (`rust/spec/start/README.md`); die niedrigste verletzte Stufe antwortet. Verletzung: `Ablehnung` mit `grund` **`start_pruefung`**, `code` `start.<code>` und dem festen Text der Stufe (unten und Punkt 4). **Nachtrag A85 (04.12.2026):** `projekt` ist ein optionaler Schlüssel der Start-Struktur (Vertrag 1, Abschnitt „Feld `projekt`“). Der Dienst prüft ihn über das Crate wie die übrigen Stufen (Form: Stufen 7 und 9) und schreibt ihn unverändert in `start.json`; ohne Projekt fehlt das Feld dort. Die Referenz kennt den Schlüssel ebenso (`dienst_ref.py`). Die Startwahl bleibt unverändert. Test: `starten::tests::das_projekt_geht_durch_die_pruefung_in_die_start_json`.
   2. **Einstellungsdatei lesbar:** `lauf.einstellungen` ist eine reguläre Datei von höchstens **65 536 Byte**, die das Crate `einstellungen` nach Vertrag 2 liest (vorher: ein JSON-Objekt bis 1 048 576 Byte). Sonst `Ablehnung einst_unlesbar` (der Dienst gibt den `einst.*`-Code nicht weiter). **Die Referenz** liest die Datei nur so weit, wie sie die Felder braucht (`fassung` 1 oder 2, `routen` mit den Texten `schluessel`, `art`, `klasse` und in Fassung 2 dem Text `modell`, `kunden` mit dem Text `schluessel`); die Fälle benutzen nur Dateien, die das Crate liest, oder offensichtlich kaputte (kein Objekt, `routen` keine Liste).
      **Prüfung gegen die Einstellungen, Stufen 14 bis 17** (`start::pruefen`): gleich danach (nach der `Startwahl`, Punkt 10; vor Zahl, Nummer, Ordner und Kind). Verletzung wie bei 1. Die Form (Stufen 1 bis 13) wird **vor** der Einstellungsdatei geprüft: bei falscher Form und unlesbarer Datei antwortet die Stufe.
   3. **Zahl:** höchstens **8 Sitzungen laufen gleichzeitig** (`zustand` `laeuft`); beendete zählen nicht. Sonst `Ablehnung zu_viele_sitzungen`.
   4. **Nummer:** `n = (bisher vergebene Nummern) + 1`; `n` größer als `nummer_max` (999 999 999; bis zum Nachtrag P25: 255): `Ablehnung nummern_erschoepft`. Kennungen sind `s-1`, `s-2`, … **deterministisch und nie wiederverwendet** (auch nicht nach dem Ende); eine abgelehnte oder gescheiterte `Starten` verbraucht keine Nummer. **Mit `lauf.sitzungen` überspringt der Dienst Nummern, deren Eintrag besteht (Punkt 13).**
      **Rasternummer (Nachtrag P25, Abschnitt 19):** Danach wählt der Dienst die Rasternummer der neuen Sitzung: zuerst eine in diesem Lauf nie vergebene (n selbst, wenn n höchstens `rahmen_max` ist, sonst die kleinste), dann von den freien die der Sitzung, die **am längsten beendet** ist. Frei ist eine Nummer, wenn ihre Sitzung beendet ist und kein Betrachter sie abonniert. Ist keine Nummer zu haben: `Ablehnung nummern_erschoepft`, und keine Kennung wird verbraucht.
   5. **Ordner und Datei:** im Ordner des Dienstes (`socket.ordner`, 0700) ein Unterordner **`<kennung>`** mit Modus **genau 0700** (der Dienst legt ihn an und räumt ihn auf; besteht der Name schon, ersetzt oder löscht der Dienst nichts: `Ablehnung start_ordner`),
      darin die Datei **`start.json`** mit Modus **genau 0600** (exklusiv angelegt). **Inhalt:** die Start-Struktur der Anfrage **mit eingesetztem `sitzung`** (= die Kennung), alle anderen Felder **unverändert**. Die Referenz schreibt die kanonische Form;
      der Bau schreibt, was `start::schreiben` ausgibt, das `lesen_datei` wieder annimmt; verglichen wird der **gelesene Inhalt** (das feste Kind gibt ihn kanonisch aus), nicht die Bytes.
   6. **Kind:** in einer neuen PTY der Größe `lauf.groesse`, eigene Sitzung, die PTY als Steuerterminal, mit **`argv = [lauf.programm, "--meldung", <pfad von meldung.sock>, <pfad der start.json>]`** (genau vier Einträge, beide Pfade absolut; Abschnitt 18; mit `lauf.gate_kanal` `true` und angelegtem `gate.sock` sechs Einträge, beim Worker sieben, nach Abschnitt 22 Punkt 3, Nachtrag 10.12.2026, alt: „sechs Einträge nach Abschnitt 22 Punkt 3“; Nachtrag 22.11.2026, vorher `[lauf.programm, <pfad der start.json>]`, genau zwei Einträge), der Umgebung **genau `lauf.env`** (nichts sonst), dem Arbeitsverzeichnis **`/`**. Lässt es sich nicht starten
      (Programm fehlt, nicht ausführbar): `Ablehnung programm_nicht_startbar`, der Unterordner wird entfernt, keine Nummer verbraucht.
   7. **Antwort:** Alle Betrachter bekommen die neue `Sitzungsliste` (Punkt 5); **danach** bekommt nur der Absender die Nachricht `Gestartet {"sitzung": "<kennung>"}` (Rahmen Art 6). Für jeden schon verbundenen Betrachter hat der Dienst vorher `Verbinden` an den neuen Kern gegeben.
   Die Gründe sind **feste Wörter**: `start_pruefung` (Stufen 1 bis 17 der Prüfstelle `start`, Punkt 4), `start_form` (nur die Form des **Ereignisses** `Starten`: kein `start`, ein fremder Schlüssel, ohne `lauf`), `einst_unlesbar`, `zu_viele_sitzungen`, `nummern_erschoepft`, `start_ordner`, `programm_nicht_startbar`, `meldung_kanal` (nur der Bau, Abschnitt 18), `dienst.systemroot` (nur unter Windows, Abschnitt 21g). `Ablehnung` ist der Rahmen 0x07, nur an den Sender (DI3). **Jede Ablehnung von `Starten` trägt (Nachtrag 20.11.2026) `grund`, `code` und `text`:**
   `{"grund": "<wort>", "code": "<wort>", "text": "<fester Text>"}`. In der Referenz sind `code` und `grund` für die Gründe des Dienstes dasselbe Wort; bei `start_pruefung` ist `code` der Code der Stufe (`start.<code>`) und `text` der feste Text der Stufe aus the maintainers Vertrag 1, **unverändert** (Nachtrag; vorher stand der Code auch in `grund`). Die Texte der Referenz: `start_form` „Start hat falsche Form“, `einst_unlesbar` „Einstellungsdatei nicht lesbar“,
   `zu_viele_sitzungen` „Zu viele Sitzungen“, `nummern_erschoepft` „Keine Sitzungsnummer frei“, `start_ordner` „Ordner der Sitzung nicht anlegbar“, `programm_nicht_startbar` „Programm nicht startbar“, `meldung_kanal` „Meldekanal der Sitzung nicht anlegbar“ (nur der Bau), `dienst.systemroot` „SystemRoot fehlt oder weicht ab“ (nur unter Windows, Abschnitt 21g), `git_ohne_zweig` „Repo der Person steht auf keinem Zweig“ und `git_nicht_lesbar` „Zweig des Repos der Person nicht lesbar“ (nur unter Unix, Nachtrag 15.12.2026 „Feld `git` der Startdatei“), `git_agentenordner` „Ordner des Agenten nicht anlegbar“ und `git_agent_laeuft` „Fuer diesen Ordner laeuft schon ein Agent“ (nur unter Unix, Nachtrag 15.12.2026 „Eigener Ordner des Agenten“). Die Brücke gibt `code` und `text` unverändert an die Seite (Vertrag `bruecke`). Die Ablehnungen des Kerns und die übrigen des Dienstes (`Beenden`, Routing) tragen nur `grund`.
4. **Prüfstelle `start` (Nachträge; gebaut im Nachtrag).** Der Dienst ruft **vor dem Start des Kindes** an der einen Stelle (`start_form`, Punkt 3.1) `start::lesen_anfrage` und nach dem Lesen der Einstellungen (Punkt 3.2) `start::pruefen(start, einstellungen)`; die Einstellungen liest er mit `einstellungen::lesen` aus `lauf.einstellungen`.
   Bei einem Fehler schickt er `Ablehnung {"grund": "start_pruefung", "code": "start.<code>", "text": "<fester Text>"}`: Code und Text sind die der Prüfstelle, **unverändert**, der Dienst führt keine eigene Liste; dann startet kein Kind. Die Datei `start.json` schreibt er mit `start::schreiben` (Startdatei = Anfrage mit eingesetztem `sitzung`, in der Form von Vertrag 1); das Startprogramm prüft danach noch einmal (zweite Linie).
   Der Pfad der Einstellungsdatei und der Pfad der Startdatei kommen **nie** aus der Anfrage der Ansicht (`start.schluessel_unbekannt` ist die Antwort der Prüfstelle).
   **Stufen, die der Dienst prüft:** alle Stufen von Vertrag 1, die eine Anfrage erreichen kann: 1 `zu_gross`, 2 `json_ungueltig` (hier nur: die Struktur ist kein Objekt; Byte-Fehler wie BOM, doppelter Schlüssel oder Syntaxfehler gibt es nicht, weil der Rahmen schon geparst ist), 3 `sitzung_nicht_erlaubt`, 4 `marker_nicht_erlaubt`, 5 `schluessel_unbekannt`, 6 `schluessel_fehlt`, 7 `typ_falsch`, 8 `fassung_unbekannt`, 9 `kennung_form`, 10 `modell_form`, 11 `ordner_ungueltig`, 13 `harness_unbekannt`, 14 `route_unbekannt`, 15 `modell_route`, 16 `kunde_unbekannt`, 16a `kunde_route_gesperrt`, 17 `harness_route_unvertraeglich`. Stufe 16a (Kundenachse, Entscheid des Orchestrators, 04.12.2026) fragt das Tor `darf` für den Kunden des Starts; ein Worker erbt Route und Kunde seines Orchestrators (Abschnitt `Anfordern`) und durchläuft dieselbe Stufe, ein gesperrter Kunde bleibt also auch für den Worker gesperrt. Der Grund des Tors steht nicht in der `Ablehnung`. alt: „16 `kunde_unbekannt`, 17 `harness_route_unvertraeglich`.“ Stufe 12 `marker_form` erreicht eine Anfrage nie (`marker` endet an Stufe 4).
   **Stufen, die „Lauf starten“ prüft** (Schritte des Aufrufs in Vertrag 1, nicht der Dienst, weil sie Dateisystem, Marker, Einschluss oder Prozesse brauchen): Schritt 0 (TLS-Umgebung), 1 (Argumente), 2 (Startdatei: Eigentümer, Modus 0600), 3 (Einstellungsdatei nach Vertrag 2 mit allen `einst.*`-Codes), 4 (zweite Prüfung der Datei), 4a (lokale Route ohne `ziel` oder `modell`), 5 (Arbeitsordner existiert), 5a (Zählordner der Marker), 5b (Ordnermarke), 6 (Einschluss), 7, 7a0 und 7a (Suche, Zielliste, Modellweg), 8 (exec des Harness). Dem Dienst fehlt für sie die Grundlage: Er prüft nur die Start-Struktur und die Einstellungsdatei, nicht den Rechner.
   **Orakel (`orakel_start.py`):** Die Referenz (`start_lesen_roh`, `stufen_pruefen`) läuft gegen alle 64 Fälle der Form `anfrage` in `rust/spec/start/faelle` mit 100 % Übereinstimmung von Gültigkeit und Code (64 von 64); die Tabelle der 17 Codes und festen Texte der Referenz gleicht der des Vertrags 1. Die Fälle der Formen `datei` (24) und `aufruf` (112) gehören nicht dazu: der Dienst liest nur Anfragen, und der Aufruf ist ein Programm für sich.
   **Gegen das Crate:** Jeder Fall des Dienstes mit einer Ablehnung `start_pruefung` läuft in Rust gegen das echte Crate; dessen Antwort muss die Erwartung des Falls treffen. Der Dienst gibt dem Crate die **kanonische Form** der Struktur; Zahlen außerhalb von `i64` und `u64` sind für den Rust-Leser Gleitkommazahlen (die Referenz bildet das nach, `zahlen_klein`).
5. **`Sitzungsliste`** (Nachricht an **alle** Betrachter): `{"art": "Sitzungsliste", "sitzungen": [ {"id", "harness", "modell", "route", "kunde", "zustand", "nr", ("code"), ("grund")} … ]}` in der Reihenfolge des Starts, die Sitzung aus `kind` zuerst. **`nr`** (Nachtrag P25, Abschnitt 19) ist die Rasternummer der Sitzung (0 bis 255, die Sitzung aus `kind` 0) oder `null`, sobald eine spätere Sitzung ihre Nummer bekommen hat. `harness`, `modell`, `route`, `kunde` sind die Texte der Start-Struktur;
   ist ein Feld kein Text (`kunde: null`, fehlt, Zahl), steht `""`. Für die Sitzung aus `kind` stehen alle vier als `""`. `zustand` ist `laeuft` oder `beendet`; bei `beendet` steht `code` (der `code` aus `Kindende`, DI8, mit Abschnitt 18 der Code der Zeile von `lauf`, wenn sie gültig war), sonst fehlt der Schlüssel. `grund` (Text) steht nur bei `beendet` und nur, wenn `lauf` eine gültige Zeile gemeldet hat (dann der `grund` der Zeile) oder die Meldung ungültig war (`lauf.meldung_ungueltig`); sonst fehlt der Schlüssel (Abschnitt 18; Nachtrag 22.11.2026). Die Liste kommt
   **beim Verbinden** (an der Stelle, an der der Kern seine Liste schickt: zwischen `Routen` und `Anfragen`) und **nach jeder Änderung** (Start einer Sitzung, `Kindende`). Der Raumkern gibt nie eine eigene Liste weiter. Beendete Sitzungen bleiben in der Liste.
6. **`Beenden`** (Ereignis der Ansicht `{"art": "Beenden", "sitzung": "<id>"}`; andere Schlüssel oder eine nicht-Text `sitzung`: `Ablehnung beenden_form`): Unbekannte Sitzung: `Ablehnung sitzung_unbekannt`; schon beendete: `Ablehnung sitzung_beendet` (derselbe Grund wie der Kern für eine Eingabe).
   Sonst beendet der Dienst das Kind **wie beim Dienstende**: SIGHUP, bis zu 1 s warten, dann SIGKILL, `waitpid`. Der Dienst blockiert dabei nicht (die Frist läuft in der Schleife). Die Sitzung **bleibt** mit `beendet` in der Liste; `code` ist der Code des Kindes
   (129 bei SIGHUP, 137 bei SIGKILL, DI8). Ein Kindende von selbst setzt die Sitzung ebenso auf `beendet`. Die anderen Sitzungen bleiben unberührt. `Beenden` hat keine eigene Antwort (die Liste ist die Antwort).
7. **Abo, Eingabe und alle anderen Ereignisse einer Sitzung** tragen `sitzung` und gehen an den Kern **dieser** Sitzung (`Abo`, `Groesse`, `Text`, `Taste`, `Einfuegen`, `Antwort`, `Freigabe`, `RouteWaehlen`); ein Betrachter kann mehrere Sitzungen abonnieren.
   Fehlt `sitzung`, ist sie kein Text oder unbekannt: `Ablehnung sitzung_unbekannt` (vom Dienst, der Kern sieht nichts). Die Wirkungen `pty` und `groessen` eines Kerns gelten nur für die PTY und den Träger **seiner** Sitzung; eine Eingabe an eine Sitzung erreicht nie das Kind einer anderen.
   **Im Lauf lehnt der Dienst `RaumWechsel` und `EinstellungSetzen` selbst ab** (`Ablehnung nicht_im_lauf`; ein Betrachter bleibt in seinem Raum, die Einstellungen sind die der Startdatei), und der Rahmen `Kernfehler` des Prüfmodus ist `art_nicht_erlaubt`. Der Neubau eines Kerns je Sitzung nach DI6 ist
   Pflicht des Baus (Abschnitt 11), ohne Außenfall. `Socket`, `Takt`, `Uhr`, `Stumm` und der Rückstau (DI5, DI7, DI9) gelten für den Dienst als Ganzes; die Obergrenze der Warteschlange gilt je Betrachter über alle Sitzungen.
   **`Zustand` im Lauf** (DI9): `kern.sitzungen` führt die Sitzungen in der Reihenfolge des Starts; `kern.betrachter.<n>` hat die `abos` aller Kerne (in der Reihenfolge der Sitzungen), `verfallen` als Summe, `ausstehend` vom Raumkern; `dienst.kind` und `dienst.traeger_zeilen` sind je Sitzung ein Objekt (der Prüfclient entfernt sie ohne `voll`);
   neu: `dienst.nummern` (Kennung → Nummer), `dienst.gestartet` (Zahl der vergebenen Nummern); `dienst.kernbau` ist die Zahl aller Kerne (Raumkern und Sitzungen).
8. **Dienstende** (DI2 Punkt 7): beendet **alle** Kinder (SIGHUP an alle, bis zu 1 s gemeinsam, dann SIGKILL, `waitpid`) und entfernt **alle Unterordner**, die der Dienst für `Starten` angelegt hat (mit `start.json`). Ein Ordner, der schon vor dem Start da war, bleibt.
9. **Feste Kindprogramme für `lauf`** (Prüfmittel; Teil des Programms wie `--kind`): `wb-dienst --kind lauf <argv des Kindes …>`. Weil `lauf.programm` ein einzelner Pfad mit `argv = [programm, start.json]` ist, schreibt der Prüfclient für `@laufkind` einen kleinen
   Wrapper (`#!/usr/bin/python3 -I`, führt `<DI_BIN> --kind lauf <seine argv>` aus; die Umgebung bleibt, wie der Dienst sie gab; Nachtrag 22.11.2026: Mit Abschnitt 18 steht vor der Startdatei das Paar `--meldung <pfad>`, mit Abschnitt 22 dahinter, nach einem `--worker`, wahlweise das Paar `--gate-kanal <pfad>`; beide Paare und `--worker` lässt das feste Kindprogramm weg (alt: „mit Abschnitt 22 dahinter wahlweise das Paar `--gate-kanal <pfad>`; beide Paare lässt das feste Kindprogramm weg“), bevor es die Startdatei liest und `ARGV=<Zahl>` zählt, so dass die Fälle unverändert bleiben). Das Kind tut nach `BEREIT` und dem Startbyte, was der Plan der **Umgebung** (`KIND_PLAN`, ein JSON-Objekt Kennung → Eintrag, `"*"` für alle) für die Kennung
   sagt, die in der `start.json` steht: `bericht` (schreibt `START=<kanonischer Inhalt>`, `MODI=<Modus der Datei>/<Modus des Ordners>`, `NAME=<ordnername>/<dateiname>`, `ARGV=<Zahl>/<Name von argv[0]>`, `ENV=<kanonische Umgebung ohne die Variablen des Dienstes von DI8 und ohne KIND_PLAN>`, `CWD=<Pfad>`, `ENDE`),
   `marke` (`MARKE <text>`, wartet `sek`), `eingabe` (`MARKE <text>`, liest `n` Byte, schreibt `EINGABE <hex>`), `ende` (endet mit `code`), `warte` (ignoriert SIGHUP, schreibt `PID=<n>`, wartet `sek`), `groesse` (schreibt `GROESSE <zeilen> <spalten>`). Der Prüfclient meldet `abbilder`
   (je Sitzungsnummer), `{"liste": …}` und `{"text": …, "nr": n}` als Bedingungen für `Warte`, `ordner_pruefen` und `kinder_pruefen` am Ende (Unterordner weg, alle gemeldeten PIDs beendet) und ersetzt `@einstellungen` durch den Pfad der Kopie der Vorführdatei.
10. **Nachricht `Startwahl`** (Nachtrag 20.11.2026; nur im Lauf): Der Dienst schickt jedem Betrachter **beim Verbinden als letzte Nachricht** des Verbindens (nach `Einstellungen`, `Routen`, `Sitzungsliste`, `Anfragen`, `Agenten`) und **nach jeder Änderung** (Rahmen Art 6) die Daten, die die Seite für das Startformular braucht:
    `{"art": "Startwahl", "fassung": 1, "harness": [{"name", "art", "routenart"}…], "routen": [{"schluessel", "art", "klasse", "modell"}…], "kunden": ["<schluessel>"…, null]}`.
    - `harness`: die Harness-Tabelle von the maintainers Vertrag 1 (Fassung 1 mit Nachtrag 20.11.2026), in dieser Reihenfolge: `{"name": "claude", "art": "cloud", "routenart": "cloud"}`, `{"name": "copilot", "art": "cloud", "routenart": "cloud"}`, `{"name": "pi", "art": "lokal", "routenart": "lokal"}`, `{"name": "opencode", "art": "lokal", "routenart": "lokal"}` (Nachtrag: `copilot` neu; Nachtrag 27.11.2026, Projektentscheid, 27.11.2026: `opencode` neu als dritter Pilot-Harness, lokal; `art`: Cloud- oder lokaler Harness; `routenart`: die erlaubte Routenart). Das Crate `start` gibt die Tabelle nicht heraus; der Dienst hält sie als Konstante, und ein Test prüft jede Zeile gegen das Crate.
    - `routen`: die Routen der Einstellungsdatei **in der Reihenfolge der Datei**, je **nur** `schluessel`, `art`, `klasse` und **`modell`** (Nachtrag, Projektentscheid, 20.11.2026: der Text der Route oder `null`; bei Einstellungen der Fassung 1 und bei einer Cloud-Route ohne `modell` ist er `null`). **Kein Ziel, kein Netzziel, keine Adresse, kein Schlüssel, kein Pfad**: alles andere im Eintrag bleibt weg. `kunden`: die Schlüssel der Kunden in der Reihenfolge der Datei, **zuletzt `null`** („ohne Kunde“).
    - **Quelle ist nur `lauf.einstellungen`** aus der Startdatei. Der Dienst liest die Datei beim **Verbinden** eines Betrachters und bei **jedem `Starten`**. Eine Datei, die er nicht lesen kann (keine reguläre Datei, mehr als 65 536 Byte, vom Crate `einstellungen` abgelehnt), ergibt **keine** `Startwahl`
      (und bei `Starten` `einst_unlesbar`). **Wann sie kommt:** Beim Verbinden bekommt der **neue** Betrachter sie; unterscheidet sich der Inhalt vom zuletzt gesendeten (oder wurde noch keiner gesendet), bekommen sie **alle** Betrachter. Bei jedem `Starten` (nach der Form, vor der Liste) bekommen alle Betrachter eine neue, **wenn sich der Inhalt geändert hat**; bei gleichem Inhalt kommt keine.
    - Die Brücke reicht die Nachricht unverändert durch (Rahmen im Strom, `bruecke` Abschnitt 5). Die Prüfung der Einstellungsdatei nach Vertrag 2 (`einst.*`) gehört dem Crate `einstellungen`; die Referenz liest nur die genannten Felder. Ändert sich nur das `modell` einer Route, ist der Inhalt ein anderer: alle Betrachter bekommen beim nächsten `Starten` eine neue `Startwahl`.
11. **Offene Fragen:** (1) die Prüfstelle (Punkt 4); (2) Nummer 0 für die Sitzung aus `kind` und `n` für `s-<n>`; höchstens 255 Nummern je Lauf des Dienstes; (3) ein eigener Raumkern und die Regel „nur der Raumkern liefert `Einstellungen`, `Routen`, `Anfragen`, `Agenten`“;
    (4) `RaumWechsel` und `EinstellungSetzen` sind im Lauf abgelehnt; (5) die Liste kommt **vor** `Gestartet`; (6) beendete Sitzungen bleiben in der Liste und zählen nicht zu den 8; (7) `lauf.einstellungen` wird bei **jedem** `Starten` gelesen.
12. **Sitzungsende räumt auf** (Nachtrag 21.11.2026; Herkunft: Projektentscheid, 21.11.2026, Vertrag 1 `rust/spec/start/README.md` Zeilen 696 bis 704). Der Dienst räumt die Dateien einer Sitzung an **einer** Stelle auf (eine Funktion „Sitzungsende räumt auf“, Kommentar `SECURITY`), die von drei Wegen gerufen wird:
    dem **Kindende** (normales Ende, gescheiterter Start von „Lauf starten“ mit 64 bis 78, Signal, `Beenden` über das Kindende) **vor** der neuen `Sitzungsliste`, so dass ein Betrachter, der `beendet` sieht, den Ordner nicht mehr findet, und dem **Dienstende** (nach dem Ende der Kinder). Die Sitzung bleibt mit `code` in der Liste. Ein zweiter Aufruf findet nichts. **Zuerst die Signale, dann das Löschen.**
    - **Signal** (nur Linux): SIGTERM an die **Prozessgruppe** der PID aus `suche.pid` und aus `modellweg.pid` (je Datei, in dieser Reihenfolge). Die Datei muss eine **reguläre Datei** im eigenen Sitzungsordner sein (kein Link, per `lstat` und mit gleichem Gerät und gleicher Inode nach dem Öffnen geprüft), höchstens 11 Byte, ihr Inhalt **genau eine Dezimalzahl von 1 bis 10 Ziffern und ein `\n`** (kein Vorzeichen, kein Leerzeichen, kein zweiter Zeilenumbruch), Wert 2 bis 2 147 483 647.
      Der Prozess muss **leben** (kein Zombie), **Sitzungsleiter** sein (Sitzungskennung und Gruppe gleich seiner PID), nicht das Kind selbst und nicht der Dienst, kein eigenes Kind des Dienstes (das Kind einer anderen Sitzung, das sein Träger noch nicht eingesammelt hat), sein **Elternprozess muss der Dienst sein** (Feld 4 von `/proc/<pid>/stat`), und er muss **nach dem Kind der Sitzung gestartet** sein. (Nachtrag 23.11.2026, P23: **Zugehörigkeit über den Elternprozess.** Die Helfer sind Kinder des Kindes der Sitzung. Am Sitzungsende ist dieses Kind beendet, und der Kern hat seine lebenden Kinder dem Dienst als Subreaper übergeben (Abschnitt 17). Ein Prozess, der die PID eines toten Helfers geerbt hat, etwa eine neue Shell der Person oder ein später gestarteter Sitzungsleiter derselben Kennung, hat einen anderen Elternprozess und bekommt kein Signal. Ein adoptiertes Kind kann nur der Dienst einsammeln, und er sammelt nur in seiner eigenen Schleife ein, nie zwischen Prüfung und Signal; der pidfd hält die Identität vom ersten Lesen der PID-Datei bis zum Signal. Der Dienst liest die PID-Datei erst am Sitzungsende: Ein früheres Lesen bräuchte als Beleg das lebende Kind als Elternprozess, und ein Kind, das wie im Fall `di12_sende_signal` Millisekunden nach dem Schreiben endet, käme jedem Takt zuvor; der Beleg am Ende wäre also ohnehin nötig. Ohne diesen Beleg geht kein Signal. Grenze: Eine Waise einer anderen, schon beendeten Sitzung desselben Dienstes hat ebenfalls den Dienst als Elternprozess; sie gehört zum Dienst, nicht zu einem fremden Programm. Schritt II: Zugehörigkeit über eine Gruppe je Sitzung (etwa eine cgroup je Sitzung), damit auch diese Grenze fällt; offen (Projektentscheid, 23.11.2026).) Die Startzeit (Feld 22 von `/proc/<pid>/stat`) zählt in Takten von 10 ms; der Dienst hält Startzeit und PID des Kindes beim Start der Sitzung fest. Der Prozess gilt als später gestartet, wenn seine Startzeit **größer** ist, **oder** wenn sie **gleich** ist und seine PID **größer** als die PID des Kindes (Nachtrag 22.11.2026: Ein Helfer, den das Kind im selben Takt wie den eigenen Start erzeugt, bekam sonst kein Signal. Grund der PID-Regel: Der Kern vergibt PIDs aufsteigend und fängt erst nach dem ganzen PID-Raum von vorn an, was in 10 ms keine Maschine schafft; also ist im selben Takt die größere PID der spätere Start). Eine kleinere oder gleiche Startzeit mit kleinerer PID zählt nicht. **Unter Linux gilt diese Reihenfolge gegen die Wiederverwendung einer PID:** zuerst `pidfd_open` der PID aus der Datei, dann die Prüfung der Felder von `/proc/<pid>/stat`, dann die Frage, ob der Prozess hinter dem pidfd inzwischen beendet ist (ein pidfd ist lesbar, sobald sein Prozess endete; dann kein Signal), erst danach das Signal. Das Signal geht an die **Prozessgruppe** mit der Nummer der geprüften PID. Die Gruppe gehört zur geprüften Identität: Der Prozess ist Gruppenleiter (Gruppe gleich seiner PID), und der Kern gibt eine Gruppennummer nicht an einen anderen Prozess, solange irgendein Prozess der Gruppe lebt; die Nummer kommt erst wieder, wenn der ganze PID-Raum durchlaufen ist. Zwischen Prüfung und Signal benennt die Nummer also keine andere Gruppe. **Im Zweifel kein Signal** (auch wenn Startzeit oder PID des Kindes unbekannt ist oder `pidfd_open` scheitert); die Dateien werden trotzdem gelöscht. Unter macOS gibt es weder `/proc` noch einen pidfd: Dort geht nie ein Signal, das ist die Grenze (siehe den Punkt „macOS“ unten). (Nachtrag 23.11.2026: macOS hat keine gleichwertige Sicherung. `proc_pidinfo` nennt Elternprozess und Startzeit, hält aber keine Identität, und `kqueue` mit `EVFILT_PROC` meldet nur das Ende einer PID; zwischen Prüfung und `killpg` bliebe die Nummer ungebunden. Schritt II braucht dort eine eigene Entscheidung.)
    - **Löschen** folgt keiner Verknüpfung und wirkt nur unter dem eigenen Ordner `s-<n>`: der Ordner wird mit `lstat` geprüft (ein Name, der nicht `s-<Ziffern>` ist, wird nicht angefasst), ein Link oder eine Datei an der Stelle des Ordners wird selbst entfernt, in einem Ordner wird alles entfernt, ein Link darin als Link, **nie sein Ziel**.
    - **macOS** (Entscheid des Orchestrators, 03.12.2026): **Das Wächteramt gilt, es ist noch nicht gebaut.** Am Sitzungsende beendet der Dienst unter macOS die Prozessgruppe des Laufs und jeden Prozess mit dem Merkmal des Laufs (SIGTERM, nach der Frist von 5 s SIGKILL); die Regel steht in `rust/spec/macos-einschluss/README.md`, Abschnitt „Prozessende“, Zusage M15, und nicht in diesem Vertrag. Bis der Wächter gebaut ist, startet unter macOS kein Lauf mit Einschluss: Schritt 6 von „Lauf starten“ endet dort vor dem ersten Kind mit 69 und `lauf.einschluss_fehlt` (fail closed). Heute löscht der Dienst unter macOS darum nur die Dateien und signalisiert weder die Gruppen aus den PID-Dateien noch eine Waise. Das Ende des Kindes der Sitzung (DI8, `Beenden`: SIGHUP, nach 1 s SIGKILL) ist davon getrennt und gilt unverändert. alt: „nur die Dateien werden gelöscht; das Signal folgt in Schritt II (offen, siehe unten)“. Die Fälle, die das Signal prüfen, tragen das im Prüfclient: ohne `/proc` (nicht Linux) lässt der Prüfclient die Marker `*.term` aus dem Ergebnis des Schritts `Ordner` und aus `ordner_inhalt` heraus, und der Fall prüft nur die Dateien. Die Erwartung ist **eine** (Linux), die Plattform steht im Prüfclient, nicht je Maschine im Fall.
    - **Abgrenzung:** „Lauf starten“ entfernt den CA-Schlüssel bei eigenem Abbruch vor dem `exec` selbst; der Dienst räumt unabhängig davon, keine Seite verlässt sich auf die andere.
    - **Prüfmittel:** der Schritt `Ordner` des Prüfclients (Inhalt des Socket-Ordners jetzt; `warte_auf`, `pause`, `lesen`; Ziffern im gelesenen Inhalt werden zu `#`), das Fallfeld `vorzeuge` (ein Sitzungsleiter, den der Prüfclient **vor** dem Dienst startet, PID in `<base>/vorzeuge.pid`, Marker `vorzeuge.term`), das Fallfeld `ende_warte` (Sekunden vor `ordner_inhalt` am Ende), das feste Kindprogramm `zeuge` (ignoriert SIGHUP, schreibt bei SIGTERM `TERM` in `<ordner>/zeuge.term`, endet nach 6 s selbst) und die Pläne `scheitern` (schreibt `suche.pid`, `modellweg.pid`, `ca.key`, `bundle.pem` und endet mit 78) und `raeumen` (`pid`: `leiter` | `gruppenleiter` | `vor` | `keine`; `form`: `ok` | `ohne_zeilenende` | `leerzeichen` | `zwei_zeilen`; `datei`; `ziel`: `link`; `inhalt`; `links`; `sek`; `code`; schreibt am Ende `FERTIG`) des festen Kindes `lauf`.
13. **Keine Kennung, deren Ordner noch besteht** (Nachtrag 21.11.2026; Herkunft: Projektentscheid, 21.11.2026 nach dem an earlier test run: „Lauf starten“ legt je Sitzung `<sitzungen>/<sitzung>` an und lehnt mit `lauf.sitzung_belegt` ab, wenn er besteht; nach einem Neustart zählte der Dienst wieder ab `s-1`).
    - **Startdatei:** `lauf` erlaubt zusätzlich den optionalen Schlüssel `sitzungen` (in beiden Betriebsarten): Text von 1 bis 4096 Byte, ohne NUL, **absoluter** Pfad, geprüft wie `lauf.einstellungen`. Jeder andere Wert: Exitcode 2 mit der Zeile `lauf.sitzungen muss ein absoluter Pfad sein`. Ohne den Schlüssel bleibt alles wie vorher. Der Dienst liest den Ort **nur** aus seiner Startdatei, nie aus `lauf.json`.
    - **Vergabe bei `Starten`:** Der Dienst nimmt `n = (bisher vergebene Nummern) + 1` wie bisher. Ist `lauf.sitzungen` gesetzt, prüft er `<lauf.sitzungen>/s-<n>` mit `lstat` (folgt keiner Verknüpfung): fehlt der Eintrag (`NotFound`, auch wenn `lauf.sitzungen` selbst fehlt), ist die Kennung frei;
      besteht ein Eintrag **gleich welcher Art** (Ordner, Datei, Verknüpfung, auch eine tote), ist sie belegt und der Dienst prüft `n + 1`; **jeder andere Fehler** (etwa keine Rechte) ist `Ablehnung start_ordner`, nichts wird angelegt und keine Nummer verbraucht.
      `nummer_max` (und die Grenze 255) gilt für **jedes geprüfte** `n`: wird sie überschritten, `Ablehnung nummern_erschoepft`. Die Reihenfolge der übrigen Prüfungen bleibt (Punkt 3: Form, Einstellungen, Stufen, Zahl 8, dann die Nummer). **`naechste` (die Zahl der vergebenen Nummern, `dienst.gestartet`) wird wie bisher erst nach einem gelungenen Start gesetzt**, auf das vergebene `n`; Überspringen setzt nichts.
    - Der eigene Ordner `<socket.ordner>/s-<n>` bleibt wie bisher (Punkt 5): besteht er, `Ablehnung start_ordner` (Fall `di12_starten_ordner_vorhanden`); er wird für die Wahl der Nummer **nicht** gelesen. Der Dienst legt unter `lauf.sitzungen` **nichts an und löscht dort nichts**, schickt dort kein Signal.
    - **Grenze (H):** Ordner, die nach einem Absturz oder Stromausfall unter `lauf.sitzungen` liegen bleiben, belegen ihre Nummer, bis sie jemand entfernt; je Lauf des Dienstes gibt es höchstens 255 Nummern. Das Aufräumen solcher Rückstände beim Dienststart (mit PID-Schutz) ist ein offener Punkt für Schritt II.
    - **Prüfmittel:** das Fallfeld `sitzungen` des Prüfclients: `{"vorher": [{"name": "s-1", "art": "ordner" | "datei" | "link_tot" | "link_ordner"}, …], "fehlt": true (der Ordner wird nicht angelegt), "modus": "0000" (Modus des Ordners nach dem Anlegen der Einträge)}`. Der Prüfclient legt `lauf.sitzungen` als eigenen Wegwerfordner des Falls an (`<base>/sitzungen`), setzt `@sitzungen` in der Startdatei auf seinen Pfad und gibt am Ende `ende.sitzungen_inhalt` (die Namen darin, sortiert) aus. Ein Fall mit Modus `0000` setzt einen Lauf **nicht als Superuser** voraus (der lstat als Superuser scheitert nicht).
14. **Marker im Probelauf** (Nachtrag 21.11.2026, mit den Nachträgen 1 und 2; Herkunft: Vertrag 1 `rust/spec/start/README.md`, Abschnitt „Marker“; an earlier test run, Cloud-Route, Zählung `MP-2C5`; Auflagen, 21.11.2026).
    - **Zwei Schlüssel in `lauf`** (beide optional, in beiden Betriebsarten, je Text von 1 bis 4096 Byte, ohne NUL, absoluter Pfad, geprüft wie `lauf.einstellungen`): **`marker_datei`** (die Datei der Marker) und **`marker_ordner`** (der Zählordner). Jeder andere Wert:
      Exitcode 2 mit der Zeile `lauf.marker_datei muss ein absoluter Pfad sein` bzw. `lauf.marker_ordner muss ein absoluter Pfad sein`. Ohne die Schlüssel gilt alles wie vorher; die alten Fälle bleiben gleich.
    - **Die Datei ist nur für den Probelauf gedacht.** Im Paket schreibt `postinst` den festen Pfad `/run/user/<uid>/werkbank-probelauf/marker.json` in `lauf.marker_datei`; der **Läufer** (`werkbank-probelauf`) **legt die Datei nur im Probelauf an und entfernt sie am Ende**. Ihr Ordner gehört dem Nutzer.
      **Aus der Datei, die der Nutzer schreiben kann, kommt nur die Liste. Der Zählordner kommt aus der Startdatei (`lauf.marker_ordner`, die nur root schreibt); `postinst` schreibt ihn (eigener Ordner 0700 unter dem Zustandsordner des Nutzers).** Der Dienst legt den Zählordner nicht an und prüft ihn nicht
      weiter (das tut „Lauf starten“, Schritt 5a des Vertrags 1).
    - **Lesen: genau einmal beim Start des Dienstes**, nach der Startdatei und der Rechteprüfung, vor dem Socket; danach nie wieder (auch nicht, wenn die Datei sich ändert oder verschwindet; es gilt der Stand vom Start).
      1. **Der Elternordner** wird mit `O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC` geöffnet. **Fehlt er** (`NotFound`), gibt es keine Marker (Normalfall, kein Fehler). Jeder andere Fehler ist ungültig (Grund `ordner`, auch eine Verknüpfung). Der Eigentümer muss die eigene Kennung sein (`ordner_eigentuemer`), der Modus **genau 0700** (`ordner_modus`).
      2. **Die Datei** wird relativ zum Ordner mit `openat(…, O_RDONLY | O_NOFOLLOW | O_CLOEXEC)` geöffnet. **Fehlt sie** (`NotFound`): keine Marker (Normalfall, auch wenn `lauf.marker_ordner` gesetzt ist). Das Öffnen geschieht **mit `O_NONBLOCK`** (bei einer regulären Datei ohne Wirkung): Eine FIFO an der Stelle der Datei würde sonst das Öffnen zum Lesen bis zu einem Schreiber blockieren und den Start des Dienstes anhalten; so öffnet sie sofort und `fstat` lehnt sie mit `datei_art` ab. (Der Elternordner wird mit `O_DIRECTORY` geöffnet: Eine FIFO dort ergibt `ENOTDIR`, also Grund `ordner`, kein Warten.) Eine Verknüpfung: `datei_verknuepfung`; anderer Fehler: `datei_unlesbar`. Per `fstat` am offenen Deskriptor:
         eine reguläre Datei (`datei_art`), eigener Eigentümer (`datei_eigentuemer`), Modus **genau 0600** (`datei_modus`). Gelesen werden **höchstens 4096 Byte**; mehr ist `zu_gross` (4096 Byte gehen, 4097 nicht).
      3. **Inhalt:** UTF-8 (`kein_utf8`), JSON (`kein_json`), ein Objekt mit **genau** dem Schlüssel `liste`, einer Liste von Texten (jede Abweichung, auch ein Schlüssel `ordner` oder ein anderer, ist `form`). Die Form der Liste (1 bis 16 Marker, je 1 bis 32 Zeichen aus `A-Z`, `0-9`, `-`, kein Doppel) prüft allein das Crate `start`
         (`start::Marker::neu`); der Dienst hat keine eigene Formprüfung (die Referenz hat eigenen Code, die Fälle halten beide gleich).
      4. **Zusammensetzen:** Mit gültiger Liste baut der Dienst `start::Marker::neu(liste, lauf.marker_ordner)`. **Fehlt `lauf.marker_ordner`**, oder lehnt `Marker::neu` den Ordner ab (etwa `//` oder `..`): Exitcode 2, der Dienst startet nicht (Zeile `lauf.marker_ordner fehlt, die Marker-Datei braucht ihn` bzw. `lauf.marker_ordner ungueltig`).
         **Fehlt die Datei**, gibt es keine Marker, auch wenn `lauf.marker_ordner` gesetzt ist.
      5. **Jede Abweichung** (Schritte 1 bis 3) ist Exitcode 2 mit einer Zeile `lauf.marker_datei ungueltig: <fester Grund>` (Gründe: `pfad`, `ordner`, `ordner_eigentuemer`, `ordner_modus`, `datei_verknuepfung`, `datei_unlesbar`, `datei_art`, `datei_eigentuemer`, `datei_modus`, `zu_gross`, `kein_utf8`, `kein_json`, `form`); **die Zeile enthält weder den Pfad noch den Inhalt**. Der Dienst startet dann nicht.
    - **Start:** Mit gelesenen Markern schreibt der Dienst bei **jedem** `Starten` `marker` in die `start.json` (`Startanfrage::mit_sitzung(kennung, Some(marker))`), gleich dem Stand vom Start; ohne Marker steht `marker` in keiner `start.json` (`mit_sitzung(kennung, None)`).
      **Die Marker wirken nur auf Zählung und Bericht:** der Dienst nutzt sie für nichts anderes als für `mit_sitzung`; keine Prüfung des Starts, keine Route, keine Klasse, kein Ziel hängt davon ab.
    - **Anfrage der Ansicht:** Eine `Starten`-Anfrage mit `marker` bleibt abgelehnt (`Ablehnung start_pruefung`, `start.marker_nicht_erlaubt`, Stufe 4), **auch** wenn der Dienst Marker trägt; die Anfrage kann den Wert des Dienstes nie ersetzen, und es wird nichts angelegt.
    - **Prüfmittel:** das Fallfeld `marker_datei` des Prüfclients: `{"art": "datei" (Vorgabe) | "fehlt" (Ordner, keine Datei) | "ordner_fehlt" | "link" (die Datei ist eine Verknüpfung) | "fifo" (eine FIFO an der Stelle der Datei) | "ordner_link", "inhalt": <JSON-Wert> | "roh": <Text> | "hex": <Byte als Hex>, "auffuellen": <Byte Leerzeichen>, "modus": "0600", "ordner_modus": "0700"}`;
      der Prüfclient legt `<base>/mk/marker.json` an und setzt `@marker_datei` in der Startdatei auf den Pfad; der Schritt `{"art": "MarkerDatei", "inhalt": …}` schreibt die Datei nach dem Start neu. Das feste Kindprogramm `bericht` gibt den gelesenen Inhalt der `start.json` aus, so dass `marker` im Ergebnis steht oder fehlt.
      Ein fremder Eigentümer ist in den Fällen nicht prüfbar (ohne Superuser); er ist im Bau ein Einheitstest über die Kennungen von Ordner und Datei (`lesen_mit`).
15. **Keine Kennung, deren Zielliste noch liegt** (Nachtrag 21.11.2026; Herkunft: an earlier test run, Projektentscheid, 21.11.2026: `werkbank-lauf` legt je Cloud-Sitzung `<zustand>/sitzungen/s-<n>.zielliste.json` an und lässt sie mit Absicht liegen, weil die Schlüsselsuche sie nach der Sitzung braucht; nach einem Neustart zählt der Kern wieder ab `s-1`, und ein zweiter Lauf scheitert mit Code 73, weil die liegende Datei nicht überschrieben wird. Projektentscheid: Der Kern vergibt keine Kennung, deren Zielliste noch liegt).
    - **Startdatei:** `lauf` erlaubt zusätzlich die optionalen Schlüssel `ziellisten` und `laufzeit` (in beiden Betriebsarten): je Text von 1 bis 4096 Byte, ohne NUL, **absoluter** Pfad, geprüft wie `lauf.sitzungen`. Jeder andere Wert: Exitcode 2 mit der Zeile `lauf.ziellisten muss ein absoluter Pfad sein` bzw.
      `lauf.laufzeit muss ein absoluter Pfad sein`. Das Paket schreibt `lauf.ziellisten` als `$DATEN/<nutzer>/sitzungen` und `lauf.laufzeit` als `$DATEN/l/<uid>` (genau den Wert `laufzeit` aus `lauf.json`; eigene Paketschritte). Ohne die Schlüssel bleibt alles wie vorher.
    - **Vergabe bei `Starten` (Nachtrag 2: der Kern überspringt eine Nummer, wenn IRGENDEINE ihrer Dateien liegt):** Eine Nummer `n` ist **nur frei, wenn `lstat` für JEDEN dieser Einträge `NotFound` ergibt**; jeder andere Erfolg (Datei, Ordner, Verweis, toter Verweis) belegt sie, jeder andere Fehler
      lehnt den Start ab (`Ablehnung start_ordner`, nichts wird angelegt, keine Nummer verbraucht). **Ein Eintrag zählt nur, wenn sein Schlüssel gesetzt ist** (ohne den Schlüssel gibt es den Eintrag nicht; ein fehlender Ordner ergibt `NotFound`, die Nummer ist dann frei):

      | Eintrag | Schlüssel | Anleger |
      |---|---|---|
      | `<lauf.sitzungen>/s-<n>` | `lauf.sitzungen` | `werkbank-lauf`, Sitzungsordner |
      | `<lauf.laufzeit>/s-<n>` | `lauf.laufzeit` | `werkbank-lauf`, Socket-Ordner (Anlegen mit `exklusiv`: eine liegende Datei lässt die nächste Sitzung mit derselben Kennung mit Code 69 scheitern) |
      | `<lauf.ziellisten>/s-<n>.zielliste.json` | `lauf.ziellisten` | `werkbank-lauf`, Zielliste (bleibt mit Absicht liegen; Code 73) |
      | `<lauf.marker_ordner>/s-<n>.suche.json` und `<lauf.marker_ordner>/s-<n>.modellweg.json` | `lauf.marker_ordner` | die Zähldateien von Suche und Modellweg |
      | `<lauf.gespraeche>/s-<n>` | `lauf.gespraeche` | `werkbank-lauf`, Gespräch des Harness (Nachtrag 27.11.2026) |

      Die Namen sind genau so (`s-<n>` ohne den Zusatz oder ein Teil davon belegt in `lauf.ziellisten` oder `lauf.marker_ordner` nichts). **Die Einträge stehen im Bau an genau einer Stelle** (`starten.rs`, die Funktion `eintraege_der_nummer`): Kommt später ein Eintrag dazu, ist das eine Zeile plus ein Fall.
      Die Einträge werden in der Reihenfolge der Tabelle gelesen; der erste Eintrag, der liegt, beantwortet (ein Fehler bei einem späteren Eintrag zählt dann nicht). `nummer_max` (und 255) gilt für jedes geprüfte `n`; `nummern_erschoepft` bleibt die Antwort, wenn keine Nummer frei ist. `naechste` wird wie bisher erst nach einem gelungenen Start gesetzt.
    - **Der Dienst legt in keinem dieser Ordner etwas an und liest dort keine Datei. Er entfernt dort nichts, außer der einen Zielliste nach Punkt 15a und dem einen verwaisten Socket-Ordner nach Punkt 15b** (Regel 4 von DI12 Punkt 13 gilt sonst auch hier; Nachtrag 03.12.2026, alt: „Er entfernt dort nichts, außer der einen Zielliste nach Punkt 15a“). Zum Prüfen von Punkt 15b öffnet er im Socket-Ordner den Ordner und verbindet sich mit dessen Sockets; eine Datei liest er dort nicht.
    - **Gespräche (Nachtrag 27.11.2026).** Herkunft, gemessen: Nach einem Neustart des Dienstes bekam ein Start wieder `s-1` und endete mit 73 `lauf.sitzung_belegt`, weil `gespraeche/s-1` vom ersten Lauf noch lag. Ab Stufe B legt jeder Start von `werkbank-lauf` `gespraeche/<sitzung>/` an, auch mit Fassung 1.
      Regel: `lauf.gespraeche` (optional, DI-E4 Punkt 2, geprüft wie `lauf.bestand`) ist die letzte Zeile der Tabelle. Besteht `<lauf.gespraeche>/s-<n>` in irgendeiner Art, auch als Verweis oder toter Verweis, ist `n` belegt und wird übersprungen wie eine liegende Zielliste. Der Dienst sieht nur mit `lstat` nach und folgt nie einem Verweis.
      Punkt 15a räumt kein Gespräch; eine Zielliste neben einem Gespräch derselben Nummer bleibt liegen. Der Dienst legt unter `lauf.gespraeche` nichts an und liest dort nichts; er entfernt dort nur beim `Loeschen` nach DI-E4.
      Fall `di12_gespraech_belegt` (Gespräche `s-1`, `s-3` und ein fremdes `s-9` liegen; vergeben werden `s-2`, `s-4` bis `s-8` und `s-10`, nichts dort ändert sich), Mutant `gespraeche_vergabe_ungeprueft`. Der neue Schritt `GespraechAnlegen {"sitzung"}` des Prüfclients legt ein Gespräch wie das Fall-Feld `gespraeche` an, aber erst im Lauf.
      Die Fälle `die4_loeschen_gespraech`, `die4_loeschen_gespraeche_unsicher` und `die4_loeschen_gespraech_fortgesetzt` legen die Gespräche ihrer Sitzungen deshalb mit diesem Schritt nach `Gestartet` an, wie `werkbank-lauf` ab Stufe B. Vor dem Start bleibt nur der fremde Eintrag. Ihre Erwartungen ändern sich nur um die Ergebnisse der neuen Schritte.

15a. **Die alte Zielliste der gesuchten Nummer räumt der Kern beim Vergeben** (Nachtrag 23.11.2026). Anlass: Nur der Läufer räumt eine Zielliste. Im Betrieb ohne Läufer bliebe je Cloud-Sitzung eine Liste liegen. Nach einem Neustart des Kerns würden die Listen Nummer um Nummer belegen, bis `nummern_erschoepft` jeden Start ablehnt.
    - **Der Projektentscheid vom 21.11.2026 gilt weiter:** Eine liegende Liste belegt ihre Nummer. Nur die eigene reguläre Liste einer früheren Nummer räumt der Kern beim Vergeben.
    - **Wann:** Bei `Starten` ergibt die Prüfung nach Punkt 15, dass `n` belegt ist. Der Kern fragt nur nach Nummern über `naechste`. Eine Liste dieser Nummer stammt deshalb aus einem früheren Lauf des Kerns oder aus einem Start außerhalb des Kerns. Die Listen der Sitzungen dieses Laufs bleiben liegen, denn der Läufer liest sie nach seinen Sitzungen (`werkbank-modellweg suche --zielliste`).
    - **Bedingungen, alle zugleich:** `lauf.ziellisten` ist gesetzt. Jeder andere Eintrag von `n` aus der Tabelle in Punkt 15 ergibt mit `lstat` `NotFound` (Sitzungsordner, Socket-Ordner, beide Zähldateien). Der Ordner `lauf.ziellisten` öffnet sich mit `openat(AT_FDCWD, …, O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC)` und gehört laut `fstat` dem eigenen Nutzer. `fstatat(<Deskriptor>, "s-<n>.zielliste.json", AT_SYMLINK_NOFOLLOW)` zeigt eine reguläre Datei des eigenen Nutzers.
    - **Wie:** Der Kern entfernt die Liste mit `unlinkat(<Deskriptor>, "s-<n>.zielliste.json", 0)`, nie über einen Pfad. Danach prüft er `n` nach Punkt 15 erneut. Ist `n` jetzt frei, vergibt er `n`; sonst geht die Suche mit `n + 1` weiter wie bisher.
    - **Was weiter belegt:** ein Verweis (auch ein toter), ein Ordner, eine Datei eines fremden Nutzers, eine Liste neben einem anderen Eintrag derselben Nummer und jede Liste unter einem Ordner `lauf.ziellisten`, der ein Verweis ist oder einem anderen Nutzer gehört. In jedem Zweifel entfernt der Kern nichts. Ein Fehler beim Entfernen ändert die Antwort nicht: Die Nummer bleibt belegt.
    - **Kennung, nicht Rahmennummer:** Die Regel arbeitet auf der Zahl der Kennung `s-<n>` und setzt keine Obergrenze voraus. Eine Trennung von Kennung und Rahmennummer ändert an ihr nichts.
    - **Mit der Rasternummer nach P25 (Nachtrag 24.11.2026):** Die Kennung zählt nach einem Neustart wieder ab `s-1`; dort vergibt der Kern eine Kennung einer beendeten Sitzung eines früheren Laufs neu, und nur dort räumt er nach diesem Punkt. Die Neuvergabe einer Rasternummer (Abschnitt 19) berührt keine Datei. Ist keine Rasternummer frei, lehnt der Kern mit `nummern_erschoepft` ab, bevor er eine Kennung sucht: Ein abgelehnter Start räumt keine Liste. Die Erwartungen der vier geänderten Fälle tragen `nr` gleich der Zahl der neuen Kennung. Fall `mehrere.rs` `neustart_vergibt_kennung_mit_alter_zielliste_und_rasternummer_getrennt` prüft beides zugleich.
    - **Bau:** `starten.rs`, Funktionen `alte_zielliste_raeumen` und `nummer_vergebbar`. Die Schleife der Nummer in `dienst.rs` fragt `nummer_vergebbar` statt `kennung_belegt`.
    - **Geänderte Fälle (alt -> neu):** `di12_zielliste_belegt_datei` s-2 -> s-1, die Liste ist danach geräumt. `di12_zielliste_zwei` s-3 -> s-1, die Liste von s-2 bleibt. `di12_zielliste_luecke` zweiter Start s-3 -> s-2. `di12_zielliste_und_sitzungsordner` s-3 -> s-2. `di12_zielliste_nummer_max`: Der Aufbau von s-1 wird von einer Datei zu einem Ordner, damit der Fall weiter `nummern_erschoepft` prüft. Die Erwartung bleibt. Der Test `mehrere.rs` `nach_dem_neustart_keine_kennung_deren_zielliste_liegt` heißt jetzt `nach_dem_neustart_raeumt_der_dienst_die_alte_zielliste_der_nummer`. Nach dem Neustart vergibt der Kern wieder s-1, und das Kind schreibt eine neue Liste ohne Code 73.
    - **Unverändert:** `di12_nummer_alle_fuenf`, `di12_nummer_zielliste_link_tot`, `di12_zielliste_belegt_link`, `di12_zielliste_belegt_link_tot`, `di12_zielliste_belegt_ordner`, `di12_zielliste_ohne_rechte`, `di12_zielliste_falscher_name`, `di12_zielliste_ohne_schluessel` und `di12_zielliste_ordner_fehlt`.
    - **Einheitstest:** `eine_alte_eigene_zielliste_allein_wird_geraeumt` in `starten.rs` prüft Liste allein, Verweis, toten Verweis, Ordner, je einen anderen Eintrag der Nummer, einen fehlenden Schlüssel, einen verlinkten Ordner `lauf.ziellisten` und eine Nummer über 255. Die fremde uid lässt sich ohne Superuser nicht prüfen; das ist offen. Der Prüfclient kennt keinen verlinkten Ordner `lauf.ziellisten`, deshalb gibt es dafür noch keinen Außenfall.
    - **Mutanten:** Der Löschcode wird nur im Einschluss mutiert (Projektentscheid, 22.11.2026).
    - **Prüfmittel:** die Fallfelder `ziellisten`, `laufzeit` und `marker_zaehl` des Prüfclients wie `sitzungen` (`vorher`: Einträge `{name, art}` mit dem ganzen Dateinamen, `fehlt`, `modus`); `@ziellisten`, `@laufzeit` und `@marker_zaehl` in der Startdatei; `ende.<Feld>_inhalt` (die Namen darin, sortiert). Ein Fall mit Modus `0000` setzt einen Lauf nicht als Superuser voraus.

15b. **Den verwaisten Socket-Ordner der gesuchten Nummer räumt der Kern beim Vergeben** (Nachtrag 03.12.2026; Herkunft: Entscheid des Orchestrators, 03.12.2026, Befund 5 im Vertrag 1, `rust/spec/start/README.md`, Abschnitt „Dateien je Sitzung ausserhalb des Sitzungsordners“: „Der Kern prüft `<laufzeit>/<sitzung>` wie den Sitzungsordner, … Löschen nur über Deskriptor“).
    - **Anlass:** Endet der Wächter von `werkbank-lauf` mit SIGKILL und lebt der Lauf nicht mehr, räumt niemand `<lauf.laufzeit>/s-<n>`. Nach einem Neustart zählt der Kern wieder ab `s-1`. Mit `lauf.laufzeit` belegte der Ordner seine Nummer nach Punkt 15 bis zu einem Eingriff von Hand; ohne den Schlüssel vergab der Kern die Nummer, und „Lauf starten“ endete in Schritt 7 mit 69 `lauf.suche_fehlt`, weil der Ordner exklusiv entsteht. Das Paket schreibt `lauf.laufzeit` immer (Punkt 15).
    - **Der Schlüssel ist `lauf.laufzeit`** (Punkt 15, seit dem Nachtrag 21.11.2026 neben `lauf.ziellisten`). Es gibt keinen neuen Schlüssel der Startdatei und keinen neuen Grund einer Ablehnung: Was nicht verwaist ist, belegt seine Nummer weiter nach Punkt 15, und der Kern prüft `n + 1`. Ein Fehler beim Lesen bleibt `Ablehnung start_ordner` (Punkt 15).
    - **Wann:** wie Punkt 15a. Bei `Starten` ergibt die Prüfung nach Punkt 15, dass `n` belegt ist; der Kern fragt nur nach Nummern über `naechste`. Zuerst prüft er den Socket-Ordner nach diesem Punkt, dann die Zielliste nach Punkt 15a; hat er etwas entfernt, prüft er `n` nach Punkt 15 erneut.
    - **Verwaist heißt, alle Bedingungen zugleich:**
      1. `lauf.laufzeit` ist gesetzt. Jeder Eintrag von `n` aus der Tabelle in Punkt 15 außer dem Socket-Ordner und der Zielliste ergibt mit `lstat` `NotFound` (Sitzungsordner, Zähldateien, Gespräch). Grund: Ein laufender Lauf hält ab Schritt 8 sein Gespräch und seinen Sitzungsordner; der Wächter entfernt den Socket-Ordner zuletzt. Die Zielliste bleibt nach jeder Sitzung mit Absicht liegen und sagt nichts über einen lebenden Lauf.
      2. Der Ordner `lauf.laufzeit` öffnet sich mit `openat(AT_FDCWD, …, O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC)` und gehört laut `fstat` dem eigenen Nutzer.
      3. `fstatat(<Deskriptor>, "s-<n>", AT_SYMLINK_NOFOLLOW)` zeigt einen Ordner des eigenen Nutzers mit Modus **genau 0700**, wie „Lauf starten“ ihn in Schritt 7 anlegt. `openat(<Deskriptor>, "s-<n>", O_DIRECTORY | O_NOFOLLOW)` öffnet denselben Ordner (gleiches Gerät, gleiche Inode).
      4. Der Ordner ist leer oder enthält nur Sockets des eigenen Nutzers mit den Namen `such.sock`, `modell.sock` und `anfr.sock` (die Namen, die „Lauf starten“, die Suche, der Modellweg und der Halteprozess dort binden). Ein anderer Name, eine Datei, ein Ordner oder ein Verweis darin ist nicht verwaist.
      5. **Kein lebender Besitzer:** Für jeden Socket ergibt `connect` die Antwort `ECONNREFUSED` (niemand hört). Eine Suche oder ein Modellweg, der seinen Wächter überlebt hat, hört noch; der Ordner bleibt. Jede andere Antwort ist ein Zweifel.
      Grund der Regel: Die Frage nur über `naechste` schließt jede Sitzung dieses Laufs des Kerns aus, Bedingung 1 jeden Lauf ab Schritt 8; Bedingungen 2 bis 4 lassen nur zu, was „Lauf starten“ selbst anlegt (Vertrag 1, Schritt 7 und Halteprozess); Bedingung 5 prüft den Besitzer am Socket selbst, ohne PID-Datei.
      **Grenze:** Ein Lauf außerhalb dieses Kerns (ein früherer Kern, ein Start von Hand) zwischen dem Anlegen des Ordners in Schritt 7 und dem Binden von `such.sock` hat einen leeren Ordner ohne Hörer. Diesen Ordner räumt der Kern; der Lauf scheitert dann beim Binden mit 69. Das Fenster ist so schmal wie bei Punkt 15a, der Fall ist dieselbe Grenze (ein Start außerhalb des Kerns).
    - **Wie, nur über Deskriptoren:** `unlinkat(<Deskriptor des Ordners s-<n>>, <Name>, 0)` für jeden geprüften Socket, dann `unlinkat(<Deskriptor von lauf.laufzeit>, "s-<n>", AT_REMOVEDIR)`. Kein Löschen über einen Pfad, kein Folgen eines Verweises. Kam zwischen Prüfung und Löschen ein Eintrag dazu, scheitert der letzte Aufruf, und der Ordner bleibt. In jedem Zweifel entfernt der Kern nichts; ein Fehler beim Entfernen ändert die Antwort nicht: Die Nummer bleibt belegt.
    - **Was weiter belegt:** ein Verweis (auch ein toter) an der Stelle des Ordners, eine Datei, ein Ordner mit fremdem Inhalt, mit einem Unterordner, mit einer regulären Datei unter einem der drei Namen, mit Modus ungleich 0700, ein Ordner mit lebendem Hörer, ein Ordner neben einem anderen Eintrag derselben Nummer und jeder Ordner unter einem `lauf.laufzeit`, das ein Verweis ist oder einem anderen Nutzer gehört.
    - **Windows** (Abschnitt 21): „Lauf starten“ führt dort nur die Schritte 0 bis 2 aus (`rust/crates/lauf/src/lib.rs`) und legt nie einen Socket-Ordner an. Der Kern entfernt dort nichts; ein Eintrag belegt seine Nummer nach Punkt 15.
    - **Bau:** `starten.rs`, Funktionen `alter_socketordner_raeumen` (Namen in `SOCKETORDNER_NAMEN`) und `nummer_vergebbar`; unter Windows `sys/windows.rs`, `alter_socketordner_raeumen` (entfernt nichts).
    - **Geänderte Fälle (alt -> neu):** `di12_nummer_laufzeit_belegt`: Der Ordner `s-1` enthält jetzt die fremde Datei `notiz.txt` und einen toten Socket `such.sock`, damit der Fall weiter das Belegen prüft. Die Erwartung bleibt (vorher: ein leerer Ordner, den Punkt 15b räumen würde). Neuer Fall `di12_laufzeit_socketordner_verwaist`: Ordner `s-1` mit den toten Sockets `such.sock` und `modell.sock`; vergeben wird `s-1`, `ende.laufzeit_inhalt` ist leer. Unverändert: `di12_nummer_laufzeit_link_tot`, `di12_nummer_laufzeit_ohne_rechte`, `di12_nummer_laufzeit_ohne_schluessel`, `di12_nummer_alle_fuenf`, `di12_nummer_zwei_ordner`.
    - **Tests:** Einheitstest `ein_verwaister_socketordner_wird_geraeumt_alles_andere_bleibt` in `starten.rs` (tote Sockets, leer, fremde Datei, toter Socket unter fremdem Namen, Unterordner, Datei unter Socket-Namen, Datei mit Modus 0700 an der Stelle, Modus 0755, Verweis auf einen Ordner, toter Verweis, Datei an der Stelle, Verweis im Ordner, lebender Hörer, je ein anderer Eintrag der Nummer, Zielliste daneben, fehlender Schlüssel, verlinkter Ordner `lauf.laufzeit`, Nummer über 255). Ablauftests `tests/socketordner.rs`: Neustart nach einem Lauf, der den Ordner liegen ließ (vergeben wird wieder `s-1`, Code 0); ohne `lauf.laufzeit` endet das Kind am alten Ordner mit 69; ein lebender Hörer hält Ordner und Nummer (vergeben wird `s-2`). Die fremde uid lässt sich ohne Superuser nicht prüfen; das ist offen.
    - **Prüfmittel:** Ein Eintrag `{"art": "ordner"}` in `vorher` der Fallfelder darf `inhalt` tragen: eine Liste `{name, art}` mit `art` `datei` oder `socket` (gebunden und geschlossen: die Datei bleibt, niemand hört).

## 8. Festgelegt im Vertrag

Der Plan lässt diese Fragen offen; der Vertrag entscheidet klein:

1. Eine Sitzung, eine Person in der Startdatei für alle Betrachter (`EN` Abschnitt 1). Die Sitzungsnummer des Rasterauszugs ist immer 0.
2. Der Rahmen auf dem Socket hat eine eigene Art; die Nutzlast `Raster` ist der Rahmen nach `RA` (nach Deflate). Alles andere ist JSON.
3. Fehler im Protokoll beenden die Verbindung mit einem `Fehler`-Rahmen; Ablehnungen des Kerns beenden sie nie.
4. Ein Client kann nur Ereignisse der Ansicht geben; `t` und `betrachter` setzt der Dienst, ein Client, der sie nennt, hat einen Fehler gemacht.
5. `ausstehend` zählt die Byte der Schlange des Dienstes mit Kopf von 5 Byte je Rahmen, nicht den Kernelpuffer (Risiko 7, offen).
6. Die Meldung `Socket` je Nachricht und je verkürzendem Schreiben; die Meldungen laufen breitenweise, damit die Folge des Kerns bleibt.
7. Der Dienst startet nie von selbst ein Kind außerhalb der Startdatei und nie ohne die Rechteprüfung; das Kind startet vor dem Binden.
8. Der Neubau des Kerns (DI6) nimmt den Stand des Trägers, nicht den der Startdatei.
9. Die Uhr im Prüfmodus kommt nur von Clients; sie geht nie zurück.
10. Ordner: genau 0700, Besitzer der effektive Benutzer, kein Link; Socket: genau 0600; der Socket-Pfad darf nicht bestehen; der Dienst räumt nur auf, was er selbst angelegt hat.
11. Rechte werden vor dem Kind und vor dem Binden geprüft. Ein Startfehler hinterlässt nichts (kein Kind, kein Socket).
12. Zahl der Betrachter, Größe der Warteschlange und Last sind nicht Teil der Außentests (P4, P5 misst ein späterer Schritt mit dem Läufer).
13. (Nachtrag 20.11.2026) Obergrenze der Warteschlange 33 554 432 Byte je Betrachter, Trennen mit Zeile im Protokoll (stderr), kein Fehlerrahmen; volles Abbild beim Neuverbinden (Projektentscheid, 19.11.2026 F4).
14. (Nachtrag 20.11.2026) Anfangscursor `[0, 0, true]` immer; beim Neubau der Cursor des Trägers (Projektentscheid, 19.11.2026 F2).
15. (Nachtrag 20.11.2026) Kleinste Größe 2 Spalten, an einer Stelle; Größen mit einer Spalte lehnt der Dienst ab (Projektentscheid, 20.11.2026).
16. (Nachtrag 20.11.2026) `geteuid`: siehe Abschnitt 11 (Projektentscheid, 19.11.2026 F5).
17. (Nachtrag 20.11.2026, DI12) Ein Dienst, mehrere Sitzungen: Raumkern und ein Kern je Sitzung, Sitzungsnummer 0 für `kind` und `n` für `s-<n>`, die Liste führt der Dienst, `Starten` und `Beenden` sind Ereignisse des Dienstes, die Prüfstelle `start` ruft der Bau (DI12 Punkt 4).
18. (Nachtrag 22.11.2026) `lauf` meldet Code und Grund über einen Socket im Ordner der Sitzung; der Dienst wertet eine einzige, streng geformte Zeile beim Kindende (Abschnitt 18).
19. (Nachtrag 23.11.2026, Projektentscheid, 23.11.2026) Gründe des Dienstes im `Hinweis` statt einer zu langen Nachricht (DI3, Grenze hinaus für `Nachricht`): `zwischenablage_zu_gross` für eine Nachricht `Zwischenablage`, `nachricht_zu_gross` für jede andere. Es sind feste Wörter; die Verbindung bleibt.
20. (Nachtrag 23.11.2026, Projektentscheid, 23.11.2026) Gründe des Dienstes statt eines zu langen JSON-Rahmens hinaus (DI3, Grenze hinaus für alle JSON-Rahmen): `zustand_zu_gross` im `Hinweis` eines Rahmens `Zustand`, `ablehnung_zu_gross` als `grund` eines Rahmens `Ablehnung`, `fehler_zu_gross` als `fehler` eines Rahmens `Fehler`. Es sind feste Wörter. Nur `zustand_zu_gross` kann vorkommen; die anderen beiden schließen die Lücke der gemeinsamen Prüfung (hergeleitet: `Ablehnung` und `Fehler` erreichen die Grenze nie). Die Verbindung bleibt außer nach `Fehler`.
21. (Nachtrag 26.11.2026, Ordner lesen und durchsuchen, L9) Gründe der Ablehnung von `OrdnerLesen` und `InhaltSuchen`: `form_ungueltig`, `sitzung_unbekannt`, `fremder_kundenraum`, `pfad_ungueltig`, `muster_ungueltig`, `grenze`, `klasse_gesperrt`, `pfad_ausserhalb`, `nicht_lesbar` und `plattform_gesperrt`. Es sind feste Wörter im Rahmen `Ablehnung`; sie nennen keinen Pfad, keinen Namen und kein Muster. Die Bedeutung und die Reihenfolge stehen im Abschnitt „Nachtrag 26.11.2026: Ordner lesen und durchsuchen (L9)“.
22. (Nachtrag 27.11.2026, Kanal zur Stelle, L6, Nr. 98) Neue Gründe der Ablehnung: `stelle_antwort_ungueltig` (die Stelle antwortete, aber nicht in der festen Form), `lauf_stelle_ungueltig` (Startdatei, Exitcode 2), `anfordern_offen` (zweite Anforderung eines Laufs vor der Antwort), `freigabe_nur_lokal` (`Freigabe` über `dienst.sock`), `konto_ohne_person` (das gemessene Konto hat kein Pseudonym) und `schluessel_fehlt` (die Schlüsseldatei fehlt oder ist nicht 0600 mit 32 Byte). Die Bedeutung steht im Abschnitt „Nachtrag 27.11.2026: Kanal zur Stelle (L6, Nr. 98)“.
23. (Nachtrag 10.12.2026, Entwurf) Der Meldekanal des Gate ist ein eigener Socket `gate.sock` je Sitzung, nur mit dem Schalter `lauf.gate_kanal`; jede Verbindung gilt als `agent`, der Dienst zählt nur Zeilen der Form von Vertrag `gate` 15.1 und schreibt nichts davon in die Kette (Abschnitt 22). Ein Scheitern beim Anlegen hält den Start nicht auf.

## 9. Gegenproben (Mutanten)

Jeder Mutant schaltet sich in der Referenz mit `REF_GEGENPROBE=<name>` zu. `gegenprobe.sh` prüft, dass diese Liste und `dienst_ref.py --gegenproben` gleich sind und dass jeder Mutant auf **mindestens einen** Fall in einem der beiden Sätze rot macht.
Zwei Mutanten sind wegen des Zeitverhaltens zu zwei Läufen gedacht und verlassen sich auf eine Frist (`proto_laenge_ohne_grenze`, `monoton_ohne_takt`); `pty_vor_groesse` schreibt das Byte vor der Größe mit einer Lücke von 150 ms (ein Bau mit falscher Reihenfolge fällt nur mit hoher Wahrscheinlichkeit auf, nicht sicher).

| Mutant | Regel | Änderung |
|---|---|---|
| `start_unbekannter_schluessel_ok` | DI1 | ein unbekannter Schlüssel der Startdatei wird übergangen |
| `start_groesse_1001_ok` | DI1 | die Größe 1001 wird angenommen |
| `start_ruecklauf_ohne_grenze` | DI1 | ruecklauf über 100 000 wird angenommen |
| `start_mehrere_sitzungen_ok` | DI1 | mehrere Sitzungen in `anfang` werden angenommen |
| `start_relativer_pfad_ok` | DI1 | `kind.argv[0]` darf relativ sein |
| `start_datei_ohne_grenze` | DI1 | die Größe der Startdatei wird nicht begrenzt |
| `start_socketname_pfad_ok` | DI1 | `socket.name` darf `/` enthalten |
| `start_traegerfeld_ok` | DI1 | `zeilen`, `stand`, `bracketed_paste`, `invers` in der Sitzung werden angenommen |
| `rechte_modus_nicht_geprueft` | DI2 | der Modus des Ordners wird nicht geprüft |
| `rechte_0750_ok` | DI2 | nur die Rechte für andere werden geprüft (0750 und 0500 gehen) |
| `rechte_ordner_anlegen` | DI2 | ein fehlender Ordner wird mit 0700 angelegt |
| `rechte_link_folgen` | DI2 | ein symbolischer Link als Ordner wird verfolgt |
| `rechte_socket_ersetzen` | DI2 | ein vorhandener Socket-Pfad wird gelöscht und ersetzt |
| `rechte_socket_modus_umask` | DI2 | der Socket hat Modus 0666 statt 0600 |
| `rechte_besitzer_nicht_geprueft` | DI2 | der Besitzer des Ordners wird nicht geprüft |
| `rechte_tcp_hoerer` | DI2 | der Dienst öffnet zusätzlich einen TCP-Hörer auf 127.0.0.1 |
| `rechte_socket_bleibt` | DI2 | nach SIGTERM bleibt die Socket-Datei stehen |
| `proto_laenge_ohne_grenze` | DI3 | die Rahmenlänge ist nicht begrenzt (der Dienst wartet die Nutzlast ab) |
| `proto_laenge_null_ok` | DI3 | Länge 0 wird ohne Fehler übergangen |
| `proto_unbekannte_art_ignoriert` | DI3 | eine unbekannte Rahmenart wird übergangen |
| `proto_json_fehler_bleibt` | DI3 | ungültiges JSON wird übergangen, die Verbindung bleibt |
| `proto_t_vom_client` | DI3 | ein Client darf `t` setzen |
| `proto_betrachter_vom_client` | DI3 | ein Client darf `betrachter` setzen |
| `proto_traegerereignis_ok` | DI3 | Ereignisse des Trägers und des Kerns (`Ausgabe`, `Kindende`, `Socket`, `Modus`, `Titel`, `Zwischenablage`, `Takt`) werden von Clients angenommen |
| `proto_verbinden_ok` | DI3 | `Verbinden` und `Trennen` werden von Clients angenommen |
| `proto_pruef_ohne_modus` | DI3 | Rahmen des Prüfmodus gehen auch ohne `pruefmodus` |
| `proto_fehler_ohne_trennen` | DI3 | nach einem Fehler bleibt die Verbindung offen |
| `proto_ablehnung_verschluckt` | DI3 | Ablehnungen des Kerns gehen an niemanden |
| `proto_ablehnung_an_alle` | DI3 | Ablehnungen gehen an alle Betrachter statt an den Sender |
| `proto_abgeschnitten_absturz` | DI3 | ein abgeschnittener Rahmen am Ende der Verbindung bringt den Dienst zum Absturz |
| `betr_name_wiederverwenden` | DI4 | der kleinste freie Name wird wieder vergeben |
| `betr_trennen_nicht_gemeldet` | DI4 | das Ende einer Verbindung geht nicht als `Trennen` an den Kern |
| `betr_deflate_ignoriert` | DI4 | `deflate` der Startdatei wirkt nicht (die Rahmen gehen ohne Deflate) |
| `betr_nr_eins` | DI4 | die Sitzungsnummer des Rasterauszugs ist 1 statt 0 |
| `stau_nicht_gemeldet` | DI5 | der Dienst gibt dem Kern nie ein `Socket` |
| `stau_ohne_kopf` | DI5 | `ausstehend` zählt den Kopf von 5 Byte je Rahmen nicht |
| `stau_stumm_ignoriert` | DI5 | der Rahmen `Stumm` wirkt nicht |
| `stau_alles_blockiert` | DI5 | solange ein Betrachter stumm ist, geht an keinen etwas hinaus |
| `stau_warteschlange_verwerfen` | DI5 | Rahmen für einen stummen Betrachter werden verworfen statt aufbewahrt |
| `stau_bericht_nur_wachsen` | DI5 | `Socket` kommt nur bei wachsender Schlange, nicht nach dem Schreiben |
| `stau_ohne_leerbericht` | DI5 | nach dem Leeren der Schlange kommt kein `Socket` mit 0 |
| `kernfehler_ohne_neubau` | DI6 | `Kernfehler` hat keine Wirkung (der Kern wird nicht neu gebaut) |
| `kernfehler_kein_abo` | DI6 | nach dem Neubau gibt es kein `Abo`, also keinen Abzug |
| `kernfehler_leerer_schirm` | DI6 | der neue Kern startet mit leerem Schirm statt mit dem Stand des Trägers |
| `kernfehler_betrachter_verloren` | DI6 | nach dem Neubau kennt der Kern keinen Betrachter |
| `uhr_ignoriert` | DI7 | der Rahmen `Uhr` ändert die Uhr nicht |
| `uhr_rueckwaerts_ok` | DI7 | die Uhr darf zurückgehen |
| `uhr_ohne_takt` | DI7 | `Uhr` setzt die Zeit, gibt dem Kern aber kein `Takt` |
| `uhr_echtzeit` | DI7 | im Prüfmodus gilt die echte Uhr statt der eingespeisten |
| `monoton_ohne_takt` | DI7 | im Betrieb gibt der Dienst dem Kern an `naechste_frist` kein `Takt` |
| `kind_code_plus_eins` | DI8 | `Kindende` meldet den Code plus 1 |
| `kind_signal_roh` | DI8 | ein Kind, das durch ein Signal endet, meldet die Signalnummer statt 128 plus Nummer |
| `kind_env_erweitert` | DI8 | das Kind bekommt eine zusätzliche Umgebungsvariable |
| `kind_cwd_nicht_gesetzt` | DI8 | das Arbeitsverzeichnis des Kindes ist das des Dienstes |
| `pty_vor_groesse` | DI8 | die Bytes der Eingabe gehen vor der neuen Größe an die PTY (Lücke von 150 ms) |
| `groesse_pty_nicht` | DI8 | die PTY behält ihre Größe, nur der Träger ändert sie |
| `groesse_ereignis_sofort` | DI4 | die Ereignisse des Trägers für eine neue Größe gehen vor den Nachrichten des Schritts an den Kern (der Betrachter bekommt die Änderung vor dem `Abzug`, danach fehlt ihm der Stand) |
| `eingabe_cr_zu_lf` | DI8 | CR wird auf dem Weg zur PTY zu LF |
| `kind_bleibt_am_leben` | DI8 | nach SIGTERM wird das Kind nicht beendet |
| `start_eine_spalte_ok` | DI1 | eine Größe mit einer Spalte in der Startdatei wird angenommen (Nachtrag 20.11.2026, Projektentscheid, 20.11.2026) |
| `groesse_eine_spalte_durchlassen` | DI4 | `Abo` und `Groesse` mit einer Spalte gehen an den Kern, das Träger-Modell nimmt sie an (Nachtrag 20.11.2026) |
| `start_wmax_ohne_pruefmodus_ok` | DI1 | `warteschlange_max` wird auch ohne `pruefmodus` angenommen (Nachtrag 20.11.2026, Projektentscheid, 19.11.2026 F4) |
| `start_wmax_ueber_grenze_ok` | DI1 | `warteschlange_max` über 33 554 432 wird angenommen |
| `stau_grenze_fehlt` | DI5 | die Obergrenze der Warteschlange fehlt (Nachtrag 20.11.2026) |
| `stau_grenze_ein_byte_frueh` | DI5 | getrennt wird schon bei genau der Grenze (`>=` statt `>`) |
| `stau_grenze_ein_byte_spaet` | DI5 | getrennt wird erst ein Byte nach der Grenze (`> Grenze + 1`) |
| `stau_grenze_nur_pruefmodus` | DI5 | im Betrieb (ohne `pruefmodus`) gilt keine Obergrenze |
| `stau_grenze_vorgabe_klein` | DI5 | die Grenze ohne `warteschlange_max` ist 16 777 216 statt 33 554 432 |
| `stau_grenze_ohne_trennen` | DI5 | der Dienst schließt den Betrachter, meldet dem Kern aber kein `Trennen` |
| `stau_grenze_kein_protokoll` | DI5 | der Dienst schreibt keine Zeile in sein Protokoll |
| `stau_grenze_alle_trennen` | DI5 | die Obergrenze trennt alle Betrachter statt des einen |
| `stau_neuverbinden_ohne_abzug` | DI5 | der erste Betrachter nach dem Trennen bekommt auf sein `Abo` keinen Abzug (der Dienst gibt das `Abo` nicht weiter) |
| `anfang_cursor_fehlt` | DI11 | der Dienst gibt dem Kern keinen Anfangscursor mit (Nachtrag 20.11.2026, Projektentscheid, 19.11.2026 F2) |
| `anfang_cursor_unsichtbar` | DI11 | der Anfangscursor ist `[0, 0, false]` |
| `start_cursorfeld_ok` | DI1, DI11 | `anfang.sitzungen[].cursor` in der Startdatei wird angenommen |
| `kernfehler_cursor_anfang` | DI6, DI11 | der neue Kern bekommt den Anfangscursor statt des Cursors des Trägers |
| `kernfehler_cursor_fehlt` | DI6, DI11 | der neue Kern bekommt keinen Cursor |
| `traeger_cursor_fehlt` | DI11 | die `Ausgabe` des Trägers trägt keinen `cursor` |
| `traeger_cursor_nur_zeilen` | DI11 | ein reiner Cursorschritt (keine Zeile ändert sich) wird nicht gemeldet |
| `traeger_cursor_sichtbar_fehlt` | DI11 | DECTCEM (`?25l`, `?25h`) ändert `sichtbar` nicht |
| `traeger_cursor_umbruch_sofort` | DI11 | nach dem Zeichen in der letzten Spalte steht der Cursor schon in der nächsten Zeile (kein ausstehender Umbruch) |
| `kernfehler_cursor_aus_zustand` | DI6, DI11 | der neue Kern bekommt den `cursor` aus `zustand` des alten Kerns statt des Trägers (bei wartender Synchronisierung der alte Stand; Projektentscheid, 20.11.2026) |
| `stau_grenze_protokoll_mit_inhalt` | DI5 | die Protokollzeile nennt zusätzlich den Titel der Sitzung (Projektentscheid, 20.11.2026) |
| `traeger_groesse_zeilen_oben` | DI11 | beim Verkleinern der Zeilen behält das Träger-Modell die oberen Zeilen statt der unteren (der Cursor wird nur geklemmt, die Zeilen wandern nicht mit) |
| `lauf_starten_ohne_lauf_ablehnung` | DI12 | ohne `lauf` wird `Starten` oder `Beenden` mit `Ablehnung start_form` beantwortet statt mit dem Fehler `art_nicht_erlaubt` (Nachtrag 20.11.2026, Projektentscheid, 20.11.2026 (a)) |
| `lauf_unbekannter_schluessel_ok` | DI1, DI12 | ein unbekannter Schlüssel in `lauf` wird übergangen |
| `lauf_programm_relativ_ok` | DI1, DI12 | `lauf.programm` darf ein relativer Pfad sein |
| `lauf_eine_spalte_ok` | DI1, DI12 | `lauf.groesse` mit einer Spalte wird angenommen |
| `lauf_kind_id_kollision_ok` | DI1, DI12 | die Sitzung aus `kind` darf mit `lauf` eine Kennung der Form `s-<n>` tragen |
| `lauf_groesse_ohne_kind_ok` | DI1, DI12 | `groesse` ohne `kind` wird mit `lauf` angenommen |
| `starten_form_nicht_objekt_ok` | DI12 | eine Start-Struktur, die kein Objekt ist, wird wie ein leeres Objekt behandelt (Stufe 2 fehlt) |
| `starten_gross_ok` | DI12 | die Start-Struktur ist nicht auf 4096 Byte begrenzt (Stufe 1 fehlt) |
| `starten_grenze_frueh` | DI12 | schon 4096 Byte sind zu groß (`>=` statt `>`) |
| `starten_fassung_nicht_geprueft` | DI12 | `fassung` wird nicht auf die Zahl 1 geprüft (Stufe 8 fehlt) |
| `starten_fassung_bool_ok` | DI12 | `fassung` gleich `true` gilt als 1 (Stufe 7) |
| `starten_sitzung_ok` | DI12 | eine mitgeschickte `sitzung` wird angenommen (und überschrieben; Stufe 3 fehlt) |
| `starten_fremdfeld_ok` | DI12 | ein fremder Schlüssel im Ereignis `Starten` wird übergangen |
| `starten_datei_modus_offen` | DI12 | die `start.json` hat den Modus 0644 statt 0600 |
| `starten_ordner_modus_offen` | DI12 | der Unterordner der Sitzung hat den Modus 0755 statt 0700 |
| `starten_argv_zusatz` | DI12 | das Kind bekommt ein drittes Argument |
| `starten_env_erweitert` | DI12 | das Kind bekommt eine zusätzliche Umgebungsvariable |
| `starten_groesse_vom_kind` | DI12 | die PTY hat die Größe von `groesse` (Sitzung aus `kind`) statt `lauf.groesse` |
| `starten_cwd_ordner` | DI12 | das Arbeitsverzeichnis des Kindes ist der Unterordner der Sitzung statt `/` |
| `starten_ordner_ersetzen` | DI12 | ein schon bestehender Unterordner `s-<n>` wird gelöscht und ersetzt |
| `starten_datei_ohne_sitzung` | DI12 | der Dienst setzt `sitzung` nicht in die geschriebene `start.json` |
| `sitzung_id_wieder` | DI12 | die kleinste nicht laufende Kennung wird wieder vergeben |
| `sitzung_neunte_ok` | DI12 | eine neunte gleichzeitige Sitzung wird angenommen |
| `sitzung_achte_abgelehnt` | DI12 | schon die achte gleichzeitige Sitzung wird abgelehnt |
| `sitzung_beendete_zaehlen` | DI12 | beendete Sitzungen zählen zu den höchstens 8 |
| `sitzung_nr_null` | DI12, DI4 | alle Rasterrahmen tragen die Nummer 0 |
| `sitzung_nr_zu_gross_ok` | DI12 | die Grenze der Nummern (`nummer_max`) wird nicht geprüft |
| `starten_fehler_trotzdem_gestartet` | DI12 | nach `programm_nicht_startbar` kommt zusätzlich `Gestartet` |
| `starten_nr_verbraucht` | DI12 | ein gescheitertes `Starten` verbraucht die Nummer |
| `gestartet_an_alle` | DI12 | `Gestartet` geht an alle Betrachter statt nur an den Sender |
| `gestartet_vor_liste` | DI12 | `Gestartet` kommt vor der `Sitzungsliste` |
| `liste_nicht_nach_aenderung` | DI12 | die `Sitzungsliste` kommt nur beim Verbinden, nicht nach Start und Kindende |
| `liste_ohne_code` | DI12 | bei `beendet` fehlt der `code` |
| `liste_felder_leer` | DI12 | `harness`, `modell`, `route`, `kunde` sind in der Liste immer leer |
| `liste_nur_sender` | DI12 | nach `Starten` geht die Liste nur an den Sender |
| `liste_beim_verbinden_fehlt` | DI12 | beim Verbinden fehlt die Sitzungsliste |
| `beenden_ohne_signal` | DI12 | `Beenden` sendet kein SIGHUP |
| `beenden_kein_sigkill` | DI12 | nach `Beenden` folgt auch bei einem Kind, das SIGHUP ignoriert, kein SIGKILL |
| `beenden_entfernt_sitzung` | DI12 | eine beendete Sitzung verschwindet aus der Liste |
| `beenden_unbekannt_still` | DI12 | `Beenden` einer unbekannten Sitzung bleibt ohne Antwort |
| `beenden_beendete_ok` | DI12 | `Beenden` einer schon beendeten Sitzung bleibt ohne Antwort |
| `eingabe_an_alle_sitzungen` | DI12 | Eingaben gehen an die PTY aller Sitzungen |
| `abo_immer_erste_sitzung` | DI12 | ein `Abo` geht immer an die erste Sitzung |
| `lauf_raumwechsel_ok` | DI12 | `RaumWechsel` und `EinstellungSetzen` werden im Lauf an den Kern gegeben statt abgelehnt |
| `ende_kinder_bleiben` | DI12 | das Dienstende beendet die Kinder der Sitzungen von `Starten` nicht |
| `ende_ordner_bleiben` | DI12 | das Dienstende räumt die Unterordner der Sitzungen nicht auf |
| `lauf_kernfehler_ok` | DI12, DI9 | der Rahmen `Kernfehler` wird im Lauf angenommen (ohne Wirkung) |
| `lauf_einstellungen_nicht_pflicht` | DI1, DI12 | `lauf.einstellungen` darf fehlen (Nachtrag 20.11.2026) |
| `lauf_einstellungen_relativ_ok` | DI1, DI12 | `lauf.einstellungen` darf ein relativer Pfad sein |
| `starten_einst_nicht_gelesen` | DI12 | `Starten` liest die Einstellungsdatei nicht |
| `ablehnung_ohne_code` | DI12 | die `Ablehnung` von `Starten` trägt kein Feld `code` (Nachtrag 20.11.2026) |
| `ablehnung_ohne_text` | DI12 | die `Ablehnung` von `Starten` trägt kein Feld `text` |
| `startwahl_fehlt` | DI12 | der Dienst schickt nie eine `Startwahl` |
| `startwahl_nicht_beim_verbinden` | DI12 | die `Startwahl` kommt nicht beim Verbinden |
| `startwahl_nicht_nach_aenderung` | DI12 | eine geänderte Einstellungsdatei führt beim nächsten `Starten` zu keiner neuen `Startwahl` |
| `startwahl_nur_sender` | DI12 | die neue `Startwahl` nach einer Änderung geht nur an den Absender von `Starten` |
| `startwahl_mit_adresse` | DI12 | die Routen der `Startwahl` tragen alle Felder des Eintrags der Einstellungsdatei (Adresse, Schlüsseldatei) |
| `startwahl_ohne_ohne_kunde` | DI12 | in `kunden` fehlt `null` („ohne Kunde“) |
| `startwahl_harness_falsch` | DI12 | die Harness-Tabelle der `Startwahl` nennt für `claude` die Routenart `lokal` |
| `startwahl_trotz_unlesbar` | DI12 | bei nicht lesbarer Einstellungsdatei schickt der Dienst eine leere `Startwahl` |
| `startwahl_routen_sortiert` | DI12 | die Routen der `Startwahl` stehen nach Schlüssel sortiert statt in der Reihenfolge der Datei |
| `stufe_04_marker_ok` | DI12 | ein Schlüssel `marker` in der Anfrage wird angenommen (Stufe 4 fehlt) |
| `stufe_05_unbekannt_ok` | DI12 | ein unbekannter Schlüssel in der Start-Struktur wird angenommen (Stufe 5 fehlt) |
| `stufe_06_fehlt_ok` | DI12 | ein fehlender Pflichtschlüssel wird übergangen (Stufe 6 fehlt) |
| `stufe_07_typ_ok` | DI12 | der JSON-Typ der Werte wird nicht geprüft (Stufe 7 fehlt) |
| `stufe_09_kennung_ok` | DI12 | die Form von `harness`, `route` und `kunde` wird nicht geprüft (Stufe 9 fehlt) |
| `stufe_09_kennung_laenge_ok` | DI12 | eine Kennung darf bis 201 Zeichen lang sein statt 64 |
| `stufe_09_kennung_gross_ok` | DI12 | eine Kennung darf Großbuchstaben tragen |
| `stufe_10_modell_ok` | DI12 | die Form von `modell` wird nicht geprüft (Stufe 10 fehlt) |
| `stufe_10_modell_laenge_ok` | DI12 | `modell` darf länger als 128 Zeichen sein |
| `stufe_10_modell_leer_ok` | DI12 | ein leeres `modell` wird angenommen |
| `stufe_10_modell_zeichen_ok` | DI12 | `modell` darf ein Leerzeichen tragen |
| `stufe_11_ordner_ok` | DI12 | `arbeitsordner` wird nicht geprüft (Stufe 11 fehlt) |
| `stufe_11_ordner_relativ_ok` | DI12 | ein relativer `arbeitsordner` wird angenommen |
| `stufe_11_ordner_laenge_ok` | DI12 | ein `arbeitsordner` bis 2048 Byte wird angenommen statt bis 1024 |
| `stufe_11_ordner_punkt_ok` | DI12 | ein `arbeitsordner` mit Segment `.` oder `..` wird angenommen |
| `stufe_11_ordner_c1_ok` | DI12 | DEL und die C1-Steuerzeichen U+0080 bis U+009F im `arbeitsordner` werden angenommen |
| `stufe_11_ordner_doppel_ok` | DI12 | ein `arbeitsordner` mit `//` wird angenommen |
| `stufe_11_ordner_ende_ok` | DI12 | ein `arbeitsordner` mit `/` am Ende (auch die Wurzel `/`) wird angenommen |
| `stufe_13_harness_ok` | DI12 | ein Harness außerhalb der Tabelle wird angenommen (Stufe 13 fehlt) |
| `stufe_13_copilot_unbekannt` | DI12 | `copilot` steht nicht in der Harness-Tabelle |
| `stufe_14_route_ok` | DI12 | eine Route, die nicht in der Einstellungsdatei steht, wird angenommen (Stufe 14 fehlt) |
| `stufe_15_modell_ok` | DI12 | das `modell` der Route wird nicht gegen das der Anfrage geprüft (Stufe 15 fehlt) |
| `stufe_15_cloud_ignoriert` | DI12 | das `modell` einer Cloud-Route wird ignoriert (nur lokale Routen prüfen Stufe 15) |
| `stufe_16_kunde_ok` | DI12 | ein Kunde, der nicht in der Einstellungsdatei steht, wird angenommen (Stufe 16 fehlt) |
| `stufe_16_null_unbekannt` | DI12 | `kunde` gleich `null` gilt als unbekannter Kunde |
| `stufe_17_art_ok` | DI12 | die Art der Route wird nicht gegen den Harness geprüft (Stufe 17 fehlt) |
| `stufe_17_copilot_lokal` | DI12 | `copilot` gilt als Harness für lokale Routen |
| `stufen_hoechste_zuerst` | DI12 | bei mehreren Verletzungen antwortet die höchste Stufe statt der niedrigsten |
| `stufen_14_bis_17_umgekehrt` | DI12 | die Stufen 14 bis 17 werden in der Reihenfolge 17, 16, 15, 14 geprüft |
| `stufen_14_bis_17_fehlen` | DI12 | die Stufen 14 bis 17 werden nicht geprüft |
| `einst_vor_form` | DI12 | die Einstellungsdatei wird vor der Form der Start-Struktur gelesen (bei beidem falsch antwortet `einst_unlesbar`) |
| `startwahl_ohne_modell` | DI12 | die Routen der `Startwahl` tragen kein Feld `modell` |
| `startwahl_modell_leer` | DI12 | `modell` ist `""` statt `null`, wenn die Route keines trägt |
| `startwahl_modell_ignoriert` | DI12 | `modell` der `Startwahl` ist immer `null` |
| `startwahl_modell_fassung1_erfunden` | DI12 | bei Einstellungen der Fassung 1 steht `modell` `auto` statt `null` |
| `startwahl_ohne_copilot` | DI12 | die Harness-Tabelle der `Startwahl` nennt `copilot` nicht |
| `start_grund_code` | DI12 | `grund` einer Ablehnung der Prüfstelle ist der Code der Stufe statt `start_pruefung` |
| `start_code_ohne_praefix` | DI12 | `code` trägt die Stufe ohne das Präfix `start.` |
| `start_text_form` | DI12 | der Text der Ablehnung der Prüfstelle ist immer der der Form (`Start hat falsche Form`) |
| `ende_nur_bei_normalem_ende` | DI12 | das Sitzungsende räumt nur bei Code 0 auf (ein gescheiterter Start lässt den Ordner stehen) (Nachtrag 21.11.2026) |
| `ende_sitzung_ohne_loeschen` | DI12 | das Kindende löscht den Sitzungsordner nicht (erst das Dienstende) (Nachtrag 21.11.2026) |
| `ende_loeschen_folgt_link` | DI12 | das Löschen folgt einem Link im Sitzungsordner und löscht sein Ziel (Nachtrag 21.11.2026) |
| `ende_signal_ohne_leiter` | DI12 | das Signal geht auch an einen Prozess, der kein Sitzungsleiter ist (Gruppenleiter der Sitzung des Kindes) (Nachtrag 21.11.2026) |
| `ende_signal_ohne_startzeit` | DI12 | das Signal geht auch an einen Prozess, der vor dem Kind gestartet wurde (Nachtrag 21.11.2026) |
| `ende_signal_nach_loeschen` | DI12 | die Reihenfolge ist vertauscht: erst löschen, dann signalisieren (die PID-Dateien sind weg) (Nachtrag 21.11.2026) |
| `ende_signal_link_folgen` | DI12 | eine PID-Datei, die ein Link ist, wird gelesen und ihre PID signalisiert (Nachtrag 21.11.2026) |
| `ende_signal_ohne_zeilenende` | DI12 | die PID-Datei darf Leerzeichen, fehlenden oder zweiten Zeilenumbruch haben (`int(text.strip())`) (Nachtrag 21.11.2026) |
| `ende_dienstende_ohne_signal` | DI12 | das Dienstende löscht die Ordner, schickt aber kein Signal (Nachtrag 21.11.2026) |
| `ende_signal_keine` | DI12 | das Sitzungsende schickt nie ein Signal (nur Löschen) (Nachtrag 21.11.2026). Unter macOS schickt das Sitzungsende heute tatsächlich kein Signal, weil das Wächteramt dort gilt, aber noch nicht gebaut ist (DI12 Punkt 12; Entscheid des Orchestrators, 03.12.2026); der Fall prüft dort nur die Dateien. Mit dem Wächter entfällt diese Ausnahme |
| `starten_datei_name` | DI12 | die Datei der Sitzung heißt `start.txt` statt `start.json` (Nachtrag 21.11.2026, Auflage) |
| `sitzungen_pruefung_fehlt` | DI12 | der Dienst prüft `lauf.sitzungen` nicht und vergibt `s-1`, auch wenn der Eintrag besteht (Nachtrag 21.11.2026) |
| `sitzungen_stat_statt_lstat` | DI12 | `stat` statt `lstat`: eine tote Verknüpfung gilt als frei (Nachtrag 21.11.2026) |
| `sitzungen_nur_ordner` | DI12 | nur ein Ordner belegt die Nummer, eine Datei oder Verknüpfung nicht (Nachtrag 21.11.2026) |
| `sitzungen_fehler_gilt_frei` | DI12 | jeder Fehler des `lstat` gilt als frei, auch „keine Rechte“ (statt `start_ordner`) (Nachtrag 21.11.2026) |
| `sitzungen_socket_ordner_geprueft` | DI12 | geprüft wird `socket.ordner` statt `lauf.sitzungen` (Nachtrag 21.11.2026) |
| `sitzungen_nummer_max_nicht_beim_ueberspringen` | DI12 | `nummer_max` gilt nur für die erste geprüfte Nummer, nicht für übersprungene (Nachtrag 21.11.2026) |
| `sitzungen_relativ_ok` | DI12 | ein relativer Pfad in `lauf.sitzungen` wird angenommen (Nachtrag 21.11.2026) |
| `sitzungen_naechste_beim_ueberspringen` | DI12 | schon das Überspringen setzt die Zahl der vergebenen Nummern (`dienst.gestartet`), auch wenn der Start danach scheitert (Nachtrag 21.11.2026) |
| `marker_ordner_ungeprueft` | DI12 | der Elternordner der Marker-Datei wird auf Eigentümer und Modus nicht geprüft (Nachtrag 21.11.2026) |
| `marker_ordner_nofollow_fehlt` | DI12 | der Elternordner wird auch als Verknüpfung geöffnet (ohne `O_NOFOLLOW`) (Nachtrag 21.11.2026) |
| `marker_datei_nofollow_fehlt` | DI12 | die Marker-Datei wird auch als Verknüpfung geöffnet (ohne `O_NOFOLLOW`) (Nachtrag 21.11.2026) |
| `marker_modus_ungeprueft` | DI12 | der Modus der Marker-Datei wird nicht geprüft (Nachtrag 21.11.2026) |
| `marker_groesse_ungeprueft` | DI12 | die Größe der Marker-Datei wird nicht begrenzt (Nachtrag 21.11.2026) |
| `marker_fehlt_ist_fehler` | DI12 | eine fehlende Marker-Datei ist ein Fehler (Exitcode 2) statt keine Marker (Nachtrag 21.11.2026) |
| `marker_je_start_neu_gelesen` | DI12 | die Marker-Datei wird bei jedem `Starten` neu gelesen statt einmal beim Start (Nachtrag 21.11.2026) |
| `marker_nie_gesetzt` | DI12 | der Dienst schreibt `marker` nie in die `start.json`, auch mit Markern (Nachtrag 21.11.2026) |
| `marker_nur_erste_sitzung` | DI12 | nur die erste Sitzung bekommt `marker`, die späteren nicht (Nachtrag 21.11.2026) |
| `marker_ohne_datei` | DI12 | ohne Marker-Datei schreibt der Dienst trotzdem ein `marker` in die `start.json` (Nachtrag 21.11.2026) |
| `marker_anfrage_ersetzt` | DI12 | ein `marker` der Anfrage wird angenommen und ersetzt den des Dienstes (Nachtrag 21.11.2026) |
| `marker_form_uebersprungen` | DI12 | die Form der Marker-Datei und des Zählordners wird nicht geprüft, jedes Objekt gilt (Nachtrag 21.11.2026) |
| `marker_siebzehn_ok` | DI12 | die Liste der Marker darf 17 Einträge haben (Nachtrag 21.11.2026) |
| `marker_komma_ok` | DI12 | ein Marker darf ein Komma enthalten (Nachtrag 21.11.2026) |
| `marker_liste_kein_array_ok` | DI12 | ein `liste`, das kein Array ist (ein Text oder eine Zahl), wird als Liste mit einem Eintrag angenommen (Nachtrag 21.11.2026) |
| `marker_liste_leer_ok` | DI12 | eine leere Liste wird angenommen (Nachtrag 21.11.2026) |
| `ziellisten_pruefung_fehlt` | DI12 | der Dienst prüft `lauf.ziellisten` nicht und vergibt `s-1`, auch wenn die Zielliste liegt (Nachtrag 21.11.2026) |
| `ziellisten_stat_statt_lstat` | DI12 | `stat` statt `lstat` bei der Zielliste: ein toter Verweis gilt als frei (Nachtrag 21.11.2026) |
| `ziellisten_falscher_name` | DI12 | geprüft wird `s-<n>` statt `s-<n>.zielliste.json` (Nachtrag 21.11.2026) |
| `ziellisten_fehler_gilt_frei` | DI12 | jeder Fehler des `lstat` der Zielliste gilt als frei, auch „keine Rechte“ (statt `start_ordner`) (Nachtrag 21.11.2026) |
| `ziellisten_nur_regulaer` | DI12 | nur eine reguläre Datei belegt die Nummer, ein Verweis oder Ordner nicht (Nachtrag 21.11.2026) |
| `ziellisten_ohne_pfadpruefung` | DI12 | `lauf.ziellisten` wird ohne Pfadprüfung angenommen (relativ, leer, kein Text) (Nachtrag 21.11.2026) |
| `laufzeit_nicht_geprueft` | DI12 | der Socket-Ordner unter `lauf.laufzeit` belegt die Nummer nicht (Nachtrag 2, Projektentscheid, 21.11.2026) |
| `zaehldatei_nur_suche` | DI12 | nur `s-<n>.suche.json` belegt die Nummer, `s-<n>.modellweg.json` nicht (Nachtrag 2, Projektentscheid, 21.11.2026) |
| `zaehldatei_ohne_marker_ordner` | DI12 | die Zähldateien werden in einem falschen Ordner gesucht (in `lauf.sitzungen` oder `lauf.ziellisten`) statt in `lauf.marker_ordner` (Nachtrag 2, Projektentscheid, 21.11.2026) |
| `eintrag_fehlt_ist_frei` | DI12 | die Nummer gilt schon als frei, wenn ein Eintrag fehlt (UND und ODER vertauscht) statt erst, wenn alle fehlen (Nachtrag 2, Projektentscheid, 21.11.2026) |
| `gespraeche_vergabe_ungeprueft` | DI12 | der Dienst prüft `lauf.gespraeche` bei der Vergabe nicht und vergibt `s-1`, auch wenn das Gespräch liegt (Nachtrag 27.11.2026) |
| `laufzeit_ohne_pfadpruefung` | DI12 | `lauf.laufzeit` wird ohne Pfadprüfung angenommen (Nachtrag 2, Projektentscheid, 21.11.2026) |
| `marker_ordner_aus_datei` | DI12 | der Zählordner darf aus der Marker-Datei kommen (Schlüssel `ordner` erlaubt und genutzt) statt aus `lauf.marker_ordner` (Nachtrag 21.11.2026, Auflage) |
| `marker_nonblock_fehlt` | DI12 | die Marker-Datei wird ohne `O_NONBLOCK` geöffnet: eine FIFO an ihrer Stelle hält den Start des Dienstes an (der Fall endet rot durch die Zeitgrenze) (Nachtrag 21.11.2026, Nachtrag 3) |
| `marker_ordner_fehlt_uebergangen` | DI12 | ein fehlendes `lauf.marker_ordner` bei gültiger Liste wird übergangen (keine Marker, kein Fehler) (Nachtrag 21.11.2026, Auflage) |

**Gegenprobe der Grenze hinaus (Nachtrag 23.11.2026):** `raster_ohne_grenze_hinaus`, Regel DI3: `Raster::nimm` (`rust/crates/dienst/src/betrachter.rs`) reiht einen Rasterrahmen über `RAHMEN_MAX` ein, vor und nach Deflate. Er steht nicht in der Tabelle oben: `gegenprobe.sh` verlangt für jeden Mutanten der Tabelle einen roten Außenfall, und kein Außenfall erzeugt einen Rasterrahmen dieser Größe (hergeleitet). Die Gegenprobe läuft im Rust-Bau: Beide Prüfungen in `Raster::nimm` aus, dann ist `ein_rasterrahmen_ueber_rahmen_max_ist_rahmen_zu_gross` rot (gemessen am 23.11.2026 mit beiden Prüfungen ausgeschaltet).

**Mutanten der Sicherheitszüge (Nachtrag 25.11.2026):** `cargo mutants` 27.1.0 mit `-p dienst --all-features`, die volle Suite des Crates je Mutant, begrenzt auf die Funktionen der drei Züge vom 23.11.2026. Die Läufe unter Linux liefen in einem Einschluss (eigene PID-Sicht, nur der Wegwerfordner schreibbar), weil Mutanten von Lösch- und Signalcode sonst fremde Prozesse treffen könnten.

- Helfer-Identität (`rust/crates/dienst/src/aufraeumen.rs`, ganze Datei, Linux): 71 Mutanten, 68 gefangen, 3 nicht übersetzbar (`Some(Default::default())` für Typen ohne `Default`), keiner überlebt.
- Startfehler, Subreaper und Socketmodus (`waisen.rs`: `subreaper_werden`, `kinder_lesbar`, `ist_subreaper`, `kinder_verwerfen`, `start_verwerfen`; `dienst.rs` die Prüfung `kinder_lesbar` in `Dienst::neu_mit`; `meldung.rs` `modus_setzen`; `rechte.rs` `socket_modus_setzen`), Linux: 33 Mutanten, im ersten Lauf 21 gefangen und 12 überlebt. Drei Überlebende berührten eine Zusage, für sie gibt es neue Fälle (Gegenprobe je rot): `OFlags::NOFOLLOW | OFlags::CLOEXEC` zu `&` in `modus_setzen` und `socket_modus_setzen` lässt wegen der Rangfolge von `&` vor `|` das `O_NOFOLLOW` weg, das Öffnen folgt einem Link und ändert den Modus eines anderen Sockets (Fälle `ein_link_auf_einen_anderen_socket_aendert_dessen_modus_nicht` in `meldung.rs` und `rechte.rs`); `kinder_lesbar` gibt immer `true` (Fall `tests/kinder_lesbar.rs`: der Dienst als pid 1 eines eigenen Nutzer-, Mount- und PID-Namensraums, ein `tmpfs` über `/proc/1/task` verdeckt die `children`-Datei, der Start endet mit 1 und dem festen Text; ohne `tmpfs` endet derselbe Aufruf mit 4 am fehlenden Kind). Im zweiten Lauf 24 gefangen, 9 überlebt. Die 9 sind gleichwertig oder unter Linux nicht übersetzt: `|` zu `^` zwischen getrennten Bits (`OFlags` in Zeile 54 und 192, `Mode::RUSR | Mode::WUSR`) gibt denselben Wert; `&&` zu `||` in der Prüfung nach dem Setzen (`meldung.rs:80`, `rechte.rs:218`) ändert unter Linux nichts, weil der Deskriptor vorher schon als Socket geprüft und der Modus über ihn gesetzt ist (nur ein Tausch zwischen Setzen und Prüfung könnte es zeigen); `rechte.rs:211` steht im Zweig außerhalb von Linux.
- macOS-Peer (`meldung.rs`, `Meldung::gegenseite_gut`, macOS) und die macOS-Zweige von `modus_setzen` und `socket_modus_setzen`: 17 Mutanten, 15 gefangen, 2 überlebt, beide gleichwertig (`Mode::RUSR | Mode::WUSR` zu `^`). Für den Arm `ENOTCONN` erzeugt `cargo mutants` keinen Mutanten; ihn deckt die Gegenprobe „ENOTCONN streng“ vom 23.11.2026.

**Mutanten mit dem Prüfbau (Nachtrag 25.11.2026):** Der zweite Lauf von `rust/gates.sh` (`cargo mutants -p dienst --features pruefbau --no-shuffle`, `cargo-mutants` 27.1.0, unter Linux im Einschluss) ergab über das ganze Crate 1064 Mutanten, davon 965 gefangen, 75 nicht übersetzbar, 7 im Zeitlimit (jede eine Endlosschleife: `annahme` nimmt jeden Fehler als „nochmal“, `abgenommen` leert die Schlange nie, oder die Jagd in `Waisen::alle_beenden` endet nie; der zugehörige Einheitstest war jeweils schon rot) und 17 überlebt; vier davon in `betrachter.rs` (die Grenze `RAHMEN_MAX` in `Raster::nimm` vor und nach Deflate, `Raster::vergessen`) fangen jetzt die Fälle `ein_rasterrahmen_von_genau_rahmen_max_geht_hinaus` und `nach_vergessen_hat_die_nummer_kein_vorbild`, neun sind die oben genannten gleichwertigen Mutanten von `modus_setzen` und `socket_modus_setzen`, zwei sind gleichwertig, weil die Schlange `arbeit` am Ende jeder Runde leer ist (`entfernte_wegnehmen`) und weil das Ergebnis „keine Nummer frei“ von `rahmennummer` nicht von der Kennung abhängt (`starten`), und zwei stehen im macOS-Zweig von `Meldung::gegenseite_gut` und werden unter Linux nicht übersetzt.

**Mutanten der Änderungen seither (Nachtrag 25.11.2026):** Derselbe zweite Lauf mit den Ausnahmen `gleichwertig` aus `rust/gates.sh`, begrenzt mit `--in-diff` auf die Änderungen in `rust/crates/dienst/src` seit dem Lauf darüber, ergab 127 Mutanten, davon 72 gefangen, 4 nicht übersetzbar, 1 im Zeitlimit (eine Endlosschleife in `leer`, der Einheitstest war schon rot) und 50 überlebt; einer davon (`socket_lesen` weist unter Linux einen `socket.name` mit `\` oder `:` ab, gegen Abschnitt 21 Punkt 10) fängt jetzt der Fall `socketname_mit_backslash_oder_doppelpunkt_nur_unter_windows_ungueltig`, vier in `json.rs` zeigten toten Code (den Wächter auf den Rekursionsfehler in `ereignis_lesen` und den Zweig für das leere Objekt in `objekt_je_glied`: `objekt_je_glied` liest dieselbe Syntax wie `serde_json`, und eine leere Karte ohne `art` ergibt nie ein `Starten`), der jetzt fehlt, mit dem Fall `flacher_fehler_mit_art_starten_und_leeres_objekt`, und 45 stehen in Code hinter `cfg(windows)`, den Linux nicht übersetzt; der Lauf über `startdatei.rs` und `json.rs` danach ergab 216 Mutanten, 208 gefangen, 7 nicht übersetzbar, 1 im Zeitlimit (`leer`) und keinen Überlebenden.

## 10. Offene Punkte

- **Kernelpuffer des Unix-Sockets (Risiko 7).** `ausstehend` zählt den Sendepuffer des Dienstes. Am Mac hat der Kernelpuffer 8192 Byte (`sysctl net.local.stream.sendspace`, `EN`), auf Linux rund 212 992. Wie sich das zur Grenze 16 384 verhält und ob die Meldung reicht, **misst ein späterer Schritt** (P5, Läufer ohne Fenster); der Vertrag prüft den Mechanismus nur mit `Stumm`, das den Kernelpuffer als 0 Byte nimmt.
- **Cursor: entschieden und eingearbeitet** (Nachtrag 20.11.2026, Projektentscheid, 19.11.2026 F2, Cursor-Nachtrag): DI11 und DI6 Punkt 1a. Der Träger meldet den Cursor in `Ausgabe`, der Dienst gibt `[0, 0, true]` als Anfangscursor und beim Neubau den des Trägers mit; die Außentests vergleichen ihn.
- **Stand der Kopie von `zk_ref.py`: erneuert** (Nachtrag 20.11.2026): Die Kopie in `referenz/` ist die Fassung `57ac460e…` (mit dem Mutanten `cursor_umgeht_deckel`), die heutige Referenz des Vertrags `zustandskern`. Bei einer Änderung der Regeln ist die Kopie wieder zu erneuern und `faelle_bauen.py` neu zu fahren.
- **Neubau und Synchronisierung (DEC 2026): entschieden** (Projektentscheid, 20.11.2026): Der Cursor des Neubaus ist der des Trägers, dieselbe Quelle wie `zeilen` und `stand` (DI6 Punkt 1a), Fall `di6_kernfehler_sync`.
- **Kleinste Größe in den Verträgen des Kerns, des Trägers und des Rasterauszugs** steht noch auf 1 Spalte; der Dienst lehnt eine Spalte selbst ab (DI3). Die Doppelprüfung im Dienst **bleibt** (Projektentscheid, 20.11.2026), auch nach dem Nachtrag der drei Verträge (die Ablehnung des Kerns trägt denselben Grund).
- **Peer-Prüfung** (Risiko 6) fehlt: `std` hat keinen Aufruf dafür, `unsafe` ist verboten. `wb-dienst` bleibt ein Prüfprogramm.
- **Effektive Benutzerkennung: entschieden** (Nachtrag 20.11.2026, Projektentscheid, 19.11.2026 F5): `rustix` 1.1.6 direkt mit dem Merkmal `process`, siehe Abschnitt 11.
- **Harte Obergrenze der Warteschlange: entschieden und eingearbeitet** (Nachtrag 20.11.2026, Projektentscheid, 19.11.2026 F4): DI5. Trennen ohne `Fehler`-Rahmen (die Schlange ist voll), Zeile im Protokoll. Offen bleibt die Messung P5 (Kernelpuffer, Risiko 7), sie ändert die Grenze nicht.
- **Fäden.** Ein Bau mit Fäden braucht eine Reihenfolge der Ereignisse (ein Kanal zum Kernfaden); die Fälle bestimmen sie über die Schranke `Zustand`.
- **`protokoll`, `an_stelle`, `abfragen`** des Kerns gibt der Dienst nicht weiter (Gateway, Stelle und Abfrage sind nicht im Umfang).
- **Träger in der Referenz.** Die Referenz benutzt ein kleines Modell statt `alacritty_terminal` (Abschnitt 7 DI8). Die Stichprobe gegen die Rust-Referenz des Trägers steht im Messbericht.
- **Pflicht der Start-Kennung** (Nachtrag „Start-Kennung“, 29.11.2026): Ohne `kennung` bleibt `Starten` ein eigener Start je Ereignis. Ob die Kennung Pflicht wird, entscheidet das Projekt, sobald jeder Client sie sendet.
- **`neu` nach einer Ablehnung in H4 (Nachtrag 04.12.2026, DI-P3 Punkt 9).** Der Inhalt fehlt dem Dienst, `neu` ist dann `null`; die
  Änderung gehört dem Crate `vorgabe-leser`.
- **Pflichtendatei schreiben (Nachtrag 04.12.2026, DI-P2).** Wartet auf G4 des Vertrags `gate`, der den Ort der Regeldatei des Gate
  festlegt; die Pflichtendatei liegt daneben (Entscheid P1).
- **Plattform.** Der Fall `fremder Besitzer` braucht einen Ordner mit 0700 eines anderen Benutzers (`/var/audit` am Mac, `/var/lib/private` auf Linux; die Liste steht im Fall) und läuft nicht als `root`. Der Prüfclient braucht `lsof`. Windows ist nicht Teil.

## 11. Pflichten des Baus außerhalb der Außentests

- README des Crates: `wb-dienst` ist ein Programm des Durchstichs (Abschnitt 1); im Probelauf ein Benutzerdienst.
- **Benutzerdienst (Projektentscheid, 20.11.2026):** `wb-dienst` läuft als Dienst des Benutzers (`systemd --user`), nie als root; **kein `unsafe`, kein Root, keine Fähigkeiten (`capabilities`), kein Netzwerk-Socket** (`AF_UNIX` genügt). Die Einheit des Pakets setzt `RuntimeDirectory=werkbank` mit `RuntimeDirectoryMode=0700`. **Nachtrag 18.12.2026:** Die Einheit des Kern-Dienstes setzt **kein** `NoNewPrivileges` (Vertrag `paket`, `werkbank-kern.service`): Unter dem Flag weist AppArmor den Profilwechsel des Starters nach `bwrap` ab; der Einschluss setzt es für den Harness. alt: „und `NoNewPrivileges=yes`.“
  Die **Startdatei** ist Installationskonfiguration: Das Paket legt sie an (nicht die Ansicht) und trägt `lauf.programm`, `lauf.einstellungen`, `socket.ordner` ein (die Werte sind Sache des Pakets); der Dienst liest diese Pfade aus keiner anderen Quelle.
- Kein `unsafe`, keine Panik auf Eingaben, `cargo deny` nach `rust/deny.toml`, keine neue Abhängigkeit außer `rustix` für `geteuid`.
- **`geteuid` über `rustix` (Nachtrag 20.11.2026, Projektentscheid, 19.11.2026 F5):** `rustix` **1.1.6** als **direkte** Abhängigkeit des Crates `dienst`, mit dem Merkmal `process` (schon in der `Cargo.lock`; kein `unsafe` im eigenen Code). Der **Grund steht in `Cargo.toml`** (am Eintrag: `std` hat keinen Aufruf für die effektive Benutzerkennung, DI2 Punkt 2 braucht sie, `unsafe` ist verboten); die **Stückliste** des Produkts und die **Vermerke** (Hinweise zu Lizenzen und Abhängigkeiten) werden vom Bau nachgezogen. `deny.toml` bleibt gültig, wenn `cargo deny` mit dem neuen Eintrag grün bleibt. Die Frage (Crate oder andere Prüfung) ist damit entschieden.
- Obergrenze der Warteschlange (DI5, Nachtrag 20.11.2026): die Außenfälle `di5_grenze_*` bestehen; zusätzlich ein Test des Baus, dass ein Betrachter, der nie liest, bei Dauerlast getrennt wird und die Zeile ins Protokoll kommt.
- Test der Grenze der Nachrichten je Schritt (33 554 432 Byte): Der Fehler führt zu DI6 (die Außentests lösen DI6 nur über `Kernfehler` aus).
- Messung P4 (Auszug im Dienst: B2, V1, C1 gegen den Dienst) und P5 (Rückstau mit dem echten Kernelpuffer, zwei Betrachter) als Läufer auf einer ruhigen Messmaschine, nicht in `gates.sh test`.
- Ein Test, dass mehrere Fäden dieselbe Folge geben wie die Referenz (Bau mit Fäden).
- **DI12:** der Aufruf der Prüfstelle `start` (Crate `start`: `lesen_anfrage`, `pruefen`) vor dem Start des Kindes an der Stelle von DI12 Punkt 3.1 und 3.2, mit dem Code und dem Text unverändert in der `Ablehnung`; **der Neubau des Kerns je Sitzung** nach DI6 (ein Fehler eines Kerns baut nur diesen Kern neu und
  gibt jedem Betrachter mit Abo auf diese Sitzung einen vollen Abzug); ein Test, dass `SIGKILL` nach `Beenden` auch einen Kindprozess trifft, der `SIGHUP` ignoriert; ein Test der Nummern und Kennungen (nie wiederverwendet, Grenze `nummer_max`); die Unterordner der Sitzungen werden beim Dienstende
  aufgeräumt, auch nach einem Absturz einer Sitzung; der Dienst bleibt ohne TCP (kein Hörer, auch nicht für die Brücke).

## 12. Dateien

- `referenz/dienst_ref.py` (ausführbar, `#!/usr/bin/python3 -I`; das ist `DI_BIN` der Referenz), `referenz/zk_ref.py` und `referenz/ra_ref.py` (unveränderte Kopien der Referenzen der Verträge `zustandskern` und `rasterauszug`; `sha256` stehen im Bericht).
  Die Referenz führt wirklich aus: Socket, PTY, Kind, Uhr, Rahmung, Deflate, Rechte. Sie übernimmt: die Logik des Kerns (`zk_ref.Kern`), den Auszug und den Dekoder (`ra_ref.Verbindung`), die Zeilenform (`ra_ref`). Sie ersetzt: den Träger durch ein Modell der festen Kindprogramme.
- `pruefclient.py`, `test_aussen.py` (Läufer mit `DI_BIN` und `DI_FAELLE`), `faelle_bauen.py` (alle Erwartungen aus der Referenz; jeder Fall läuft zweimal, die Ergebnisse müssen gleich sein), `gegenprobe.sh`.
- `aussentests/{faelle,erwartet}/` (sichtbar, Datensatz A) und `verdeckt/{faelle,erwartet}/` (Datensatz B: andere Namen, Räume, Größen, Texte, Zahlen, Grenzen). Die Fälle `di12_*` gehören zu DI12 (Nachtrag 20.11.2026).
- `einstellungen/vorfuehrung.json` (Nachtrag 20.11.2026): Kopie der Vorführ-Einstellungsdatei aus the maintainers Vertrag 2; die Fälle mit `lauf` nennen sie über den Platzhalter `@einstellungen`.

## Projektentscheide nach der Abnahme von DI12 (20.11.2026)

Abgenommen nach eigener Prüfung: 136 sichtbare und 111 verdeckte Fälle, 0 gleiche
Hashes, die 194 und 150 alten Dateien Byte für Byte gleich, 145 Mutanten in einem Lauf mit 0 grün geblieben.

1. **Prüfstelle `start`:** Die Referenz prüft nur die Form (`start_form`). Die volle Prüfung kommt aus der Crate `start` im Bau. Das Projekt baut sie
   nicht als Referenz nach. Die Fälle mit `start.*`-Codes kommen als kleiner Nachtrag, sobald das Crate gemergt ist.
2. **Mehrere Sitzungen:** Die Regeln aus DI12 gelten: Nummer 0 für `kind`, n für `s-<n>`, höchstens 255 Nummern je Lauf, ein Raumkern, `RaumWechsel` und
   `EinstellungSetzen` im Lauf abgelehnt, die Liste vor `Gestartet`, beendete Sitzungen in der Liste ohne Zählung zu den 8, die Einstellungsdatei bei
   jedem `Starten` gelesen.
3. **`Startwahl`:** Zeitpunkt und Form gelten (beim Verbinden und bei geändertem Inhalt). Der Vertrag `seite` nimmt `Startwahl` so (dort Abschnitt 8,
   Entscheidung 8). Der Seiten-Bau richtet die Wahlfelder danach aus.
4. **`grund` und `code`:** `code` ist mit dem Crate `start` der Code `start.<code>`, `grund` bleibt das kurze Wort.
5. **Unstabiler alter Fall `di11_cursor_groesse` (verdeckt):** Er bleibt unverändert, bis ein eigener kleiner Nachtrag eine Wartebedingung ergänzt.
   Bei der Abnahme eines Baus gilt bis dahin: Ein einzelnes Rot dieses Falls unter Last wird einmal ohne Last wiederholt und mit beiden Läufen
   gemeldet.

## Projektentscheide zur Prüfung über das Crate `start` (21.11.2026)

1. **`copilot` in der Harness-Tabelle der `Startwahl`:** gilt. Vertrag 1 führt `copilot`, und die Vorführung läuft damit.
2. **`einst_unlesbar`** bleibt der eine feste Grund für jede Einstellungsdatei, die das Crate `einstellungen` ablehnt. Die Seite braucht den Code der
   Stufe nicht.
3. **Obergrenze der Einstellungsdatei** ist 65 536 Byte, wie Stufe 1 von Vertrag 2.
4. **Bekannte Zeitannahmen** in alten Fällen (`di11_cursor_groesse`, `di7_monoton_buendel`, Wartezeit des Kindprogramms `lauf`) werden in einem eigenen
   Schritt zeitunabhängig.

## Projektentscheide zum Sitzungsende (21.11.2026)

1. **Sitzungsende räumt auf:** DI12 Punkt 12. Der Dienst räumt an einer Stelle auf (Kindende vor der Liste, Dienstende nach dem Ende der Kinder): erst SIGTERM an die Gruppe der PID aus `suche.pid` und `modellweg.pid` (nur Linux, nur mit dem PID-Schutz), dann Löschen ohne Verknüpfung zu folgen. Unter macOS gilt das Wächteramt, ist aber noch nicht gebaut; bis dahin startet dort kein Lauf mit Einschluss, und der Dienst löscht dort nur die Dateien (Entscheid des Orchestrators, 03.12.2026; Wortlaut in DI12 Punkt 12). alt: „Unter macOS nur die Dateien; das Signal ist Schritt II und **offen**.“
2. **Plattform der Fälle:** Eine Erwartung (Linux). Ohne `/proc` lässt der Prüfclient die Marker `*.term` aus dem Ergebnis weg; die Fälle prüfen dann nur die Dateien.
3. **Geänderte Erwartungen:** keine Datei der 578 alten Fälle- und Erwartungsdateien (157 und 132 Fälle, je mit Erwartung) hat sich geändert (`cmp`: 578 verglichen, 0 abweichend). Im Rust-Test `tests/mehrere.rs` (`ordner_der_sitzungen_rechte_inhalt_und_aufraeumen_auch_nach_dem_absturz`) stand die Erwartung „der Ordner einer beendeten Sitzung bleibt bis zum Dienstende“; sie lautet jetzt „der Ordner ist nach dem Ende der Sitzung weg, der Ordner der laufenden Sitzung bleibt“. Grund: Punkt 12.

### Weggefallene Prüfung

Zuvor trug der Fall `di12_starten_grenze` (sichtbar und verdeckt) mit seiner Eingabe von 4096 Byte die Zeilen `MODI=0600/0700` und `NAME=s-1/start.json`; seit dem Crate `start` lehnt der Dienst diese Eingabe ab (Stufe 5, `start.schluessel_unbekannt`), so dass die beiden Zeilen nur noch in `di12_starten_bericht` standen. Der neue Fall `di12_starten_groesste` (sichtbar und verdeckt) trägt sie wieder mit der größten Start-Struktur, die das Crate `start` annimmt (Route und Kunde mit 64 Zeichen, `modell` mit 128 Zeichen, `arbeitsordner` mit 1024 Byte, höchstens 4096 Byte kanonisch): die Sitzung startet, das Kind meldet Inhalt, Modus und Name der Datei. Rot machen ihn die Mutanten `starten_datei_modus_offen` und `starten_ordner_modus_offen` (falscher Modus) und `starten_datei_name` (falscher Name).

## 15. Nachtrag Zeitannahmen (21.11.2026): Fälle ohne Zeitannahme

Jeder Fall war unter Last mindestens einmal rot, weil er auf eine Zeit statt auf einen Zustand baute. Regel: Ein Fall wartet auf einen Zustand; eine Frist ist nur die Obergrenze dieses Wartens. Geändert (je Satz sichtbar und verdeckt; die Erwartungen werden von der Referenz neu gebaut):

1. `di11_cursor_groesse`: Der Fall wartet auf das Kindende, bevor er `Groesse` sendet. Vorher kam `Kindende` oder die Antwort auf `Groesse` zuerst, je nach Zeitpunkt (das Kind endet sofort nach seiner Ausgabe). Die Erwartung nennt `Kindende` schon immer vor `Groesse`; sie ändert sich nur um den zusätzlichen Schritt.
2. `di7_monoton_buendel`: echte Uhr bleibt (nur sie fängt den Mutanten `Dienst::bis_frist -> None`). Der Fall setzt die Bildrate auf 1 je Sekunde (Bündelungsabstand 1 s statt 16 ms) und sendet das zweite Stück erst, wenn das erste auf dem Bild steht (Kind `stufen`, ein Byte vom Client je Stück). So liegt das zweite Stück immer in der Bündelungsfrist des ersten und kommt nur durch den Zeitgeber des Dienstes an; vorher trennten 3 ms im Kind beide Stücke, und unter Last lag das zweite hinter der Frist.
3. `di5_grenze_genau`, `di5_grenze_drueber` und die Kalibrierung dazu: `fuellen @<hex>` schreibt den Titel nach dem Startbyte statt nach 300 ms vor `BEREIT`. Die Obergrenze wird aus derselben Folge neu eingemessen (`warteschlange_max` ist jetzt 407 und 406 statt 240 und 239 in A; der Titel steht jetzt auch als Sitzungsliste in der Warteschlange).
4. `di12_sitzungen_acht`, `di12_starten_grenze`, `di12_starten_stufen_gueltig`, `di12_nummern_erschoepft`: Das Kind `lauf` wartet **nicht mehr** 1 s vor `BEREIT`. Die Fälle erwarteten stillschweigend, dass die Kinder noch nichts gezeigt hatten. Jetzt wartet der Fall je Sitzung auf `BEREIT` (Abo, dann `{"text": "BEREIT", "nr": k}`), und die Erwartung zeigt den echten Zustand (Cursor 1, 0 und `BEREIT`).
5. `di5_grenze_betrieb`: Der Fall bleibt in Menge und Inhalt gleich (die Grenze 33 554 432 Byte lässt sich nur mit dieser Menge erreichen). Neu ist `limit` 400 für den Fall und 300, 200 und 60 s als Obergrenzen der drei Wartestellen (vorher 60, 40, 10 s).
6. `di12_startwahl_modell_aenderung` (verdeckt): Das Starten des Satzes B war abgelehnt (das Modell der lokalen Route war geändert), und der Fall wartete zweimal 30 s auf ein `Gestartet`, das nie kam (die Erwartung enthielt zwei `zeit`). Das Starten nennt jetzt das neue Modell und wird angenommen.

Neu im Läufer: das Fallfeld `limit` (Abschnitt 6).

Nachtrag 2 (21.11.2026, Nachtrag 9 zu den Zeitannahmen): Dieselbe Regel gilt für die Fälle der Kennung, der Ziellisten und der Nummern aus der Arbeitskopie.
Jeder Fall `di12_kennung_*`, `di12_zielliste_*` und `di12_nummer_*`, der nach einem Start den Zustand `voll` liest, abonniert die Sitzung und wartet, bis ihr Bild `BEREIT` zeigt (`starte_bereit`), bevor er den Zustand liest. Vorher erwartete er in der ersten Zeile des Trägers `""`; ob das Kind `BEREIT` schon geschrieben hatte, hing von seinem Tempo ab (Torlauf auf dem Linux-Baurechner: `"BEREIT" statt ""` in `di12_kennung_luecke` und `di12_kennung_zwei_belegt`). `voll` bleibt, die Regeln von DI12 (Punkte 13 bis 15) werden wie vorher geprüft; in den Erwartungen steht jetzt `BEREIT` in der Trägerzeile der gestarteten Sitzung. `di12_nummern_im_rahmen` wartet zusätzlich auf das Ende der Sitzung aus `kind` (die Liste mit `code` 0), die er stillschweigend annahm. 30 Fälle und Erwartungen je Satz geändert, keiner kam hinzu oder fiel weg.

## Projektentscheide zur Kennung nach einem Neustart (21.11.2026)

Ordner, die nach einem Absturz oder Stromausfall unter `lauf.sitzungen` liegen bleiben, belegen ihre Nummer, bis sie jemand entfernt; je Lauf des Dienstes gibt es
höchstens 255 Nummern. Das Aufräumen solcher Rückstände beim Dienststart (mit PID-Schutz) ist ein offener Punkt für Schritt II.

1. **Regel:** DI12 Punkt 13. `lauf.sitzungen` ist optional; die Prüfung ist ein `lstat` je Nummer, jeder Eintrag belegt, ein anderer Fehler als „fehlt“ ist `start_ordner`.
2. **Gemessen (Referenz):** Ein fehlender Ordner `lauf.sitzungen` ist frei (der `lstat` meldet `NotFound`), auch wenn der Ordner selbst fehlt. Ein Modus 0000 des Ordners liefert beim `lstat` eines Eintrags `EACCES`, nur für einen Lauf, der nicht Superuser ist.
3. **Zahl der Nummern:** Übersprungene Nummern zählen zur Grenze: Bei `nummer_max` 2 mit `s-1` und `s-2` belegt ist die Antwort `nummern_erschoepft`.
4. **`dienst.gestartet`** (die Zahl der vergebenen Nummern, `naechste`) bleibt beim Überspringen unverändert; erst ein gelungener Start setzt sie.

## Projektentscheide zu den Markern des Probelaufs (21.11.2026)

1. **Regel:** DI12 Punkt 14. Die Marker kommen aus einer Datei (`lauf.marker_datei`), die der Dienst genau einmal beim Start liest; aus dieser Datei, die der Nutzer schreiben kann, kommt nur die Liste. Der Zählordner kommt aus der Startdatei (`lauf.marker_ordner`).
2. **Fehlender Ordner:** Fehlt der Elternordner der Datei, gibt es keine Marker (wie bei einer fehlenden Datei): Der Dienst läuft auch außerhalb des Probelaufs, in dem der Ordner `/run/user/<uid>/werkbank-probelauf` nicht besteht. Das ist festgelegt (V), das Projekt hatte nur „fehlt die Datei“ genannt.
3. **Nur Zählung und Bericht:** Marker wirken auf nichts außer `mit_sitzung` (Punkt 14, „Start“).
4. **Mutanten:** 19 neue (`marker_*`). Der Eigentümer von Ordner und Datei ist in den Fällen nicht prüfbar; er ist ein Einheitstest im Bau (`lesen_mit`).

## Projektentscheide zu den Ziellisten (21.11.2026)

1. **Regel:** DI12 Punkt 15. `lauf.ziellisten` (optional) macht eine Nummer belegt, deren `s-<n>.zielliste.json` noch liegt; geprüft mit `lstat`, jeder Eintrag belegt, nur `NotFound` gibt frei. Der Dienst legt dort nichts an und liest nichts. Seit dem 23.11. entfernt er dort nur die eigene reguläre Liste einer früheren Nummer beim Vergeben (Punkt 15a).
2. **Reihenfolge:** Die Prüfung von `lauf.sitzungen` kommt vor der von `lauf.ziellisten`; ein Fehler beim zweiten Eintrag zählt nur, wenn der erste die Nummer nicht schon belegt hat.
3. **Mutanten:** 6 neue (`ziellisten_*`) und, mit Nachtrag 2, 5 neue (`laufzeit_*`, `zaehldatei_*`, `eintrag_fehlt_ist_frei`).
4. **Nachtrag 2 (Projektentscheid):** Jede Datei der Nummer belegt sie (Tabelle in Punkt 15); `lauf.laufzeit` ist neu, `lauf.marker_ordner` belegt mit den zwei Zähldateien.

## 16. Kernabbild-Grenze 1/1 (21.11.2026; Schritt 2a, Zweig, Stand vom 21.11.2026)

Ein Programm der Werkbank, das ein Geheimnis im Speicher hält, darf kein Kernabbild hinterlassen. Unter Ubuntu gibt der Kern ein Abbild über eine Pipe an `apport` oder `systemd-coredump`; die Grenze 0 allein hält das nicht auf (gemessen im Probelauf 6: ein Prozess, der abgezogen werden konnte, hinterließ einen Bericht mit dem Geheimnis im Speicher, einer, der nicht abgezogen werden konnte, keinen). Der Dienst schirmt sich deshalb selbst ab; die Regeln stehen im Crate `kernabbild` und gelten für `wb-dienst` und `wb-bruecke` gleich.

1. **Erster Schritt des Dienstwegs.** `programm` ruft `abschirmen` auf, nach den Weichen `--exec` und `--kind` und der Prüfung des Aufrufs, vor `signale_anmelden`, vor dem Socket und vor jedem Faden. Es ist die erste Handlung, bevor ein Geheimnis gelesen wird. Das Kind ist nach seinem `exec` wieder abzugsfähig (seine `/proc`-Dateien gehören dem Nutzer); es schützt nur die geerbte Grenze 1/1.
2. **Was `abschirmen` tut.** (a) Unter Linux `prctl(PR_SET_DUMPABLE, 0)`: der Prozess ist nicht abziehbar, seine `/proc/<pid>`-Dateien gehören root. (b) Auf jedem System `RLIMIT_CORE` weich 1 und hart 1. Schlägt `prctl` oder `setrlimit` fehl, endet der Start (fail closed, Gründe in Punkt 4).
3. **Die Werte.** 1 und nicht 0: bei einem Muster mit Pipe hört der Kern an der Grenze 1 auf, bei einem Dateimuster liegt 1 Byte unter der kleinsten Größe eines Abbilds. Eine harte 0 könnte ein Kind ohne root nicht wieder anheben; kein Programm setzt die harte Grenze auf 0. Von `/proc/sys/kernel/core_pattern` werden höchstens 4096 Byte gelesen.
4. **Falltabelle von `entscheiden(harte_grenze, muster)`** (die reine Entscheidung; `lage` und `lage_mit` geben sie ohne Wirkung zurück). Das Muster wird nur gelesen, wenn die harte Grenze 0 ist.

| harte Grenze | Muster | Entscheidung |
|---|---|---|
| nicht 0 (auch unbegrenzt) | wird nicht angesehen | weiter, Grenze 1/1 wird gesetzt |
| 0 | fehlt (macOS) | weiter ohne Setzen, Hinweis `MusterFehlt` |
| 0 | beginnt nicht mit `\|` (Dateimuster) | weiter ohne Setzen, Hinweis `MusterDatei` |
| 0 | beginnt mit `\|` (Pipe) | Abbruch `kernabbild.muster_pipe` |
| 0 | nicht lesbar | Abbruch `kernabbild.muster_nicht_lesbar` |

   Dazu die zwei Abbrüche des Setzens: `kernabbild.abzug_sperren` (`prctl` verweigert) und `kernabbild.grenze_setzen` (`setrlimit` verweigert). Die Gründe sind feste Texte ohne Pfad und ohne Inhalt.
5. **Ausgabe und Exitcode.** Ein Hinweis ist eine Zeile auf der Fehlerausgabe, `wb-dienst: kernabbild: ...`; der Dienst läuft weiter. Ein Abbruch ist eine Zeile `wb-dienst: Kernabbild nicht abschirmbar: <Grund> (<Abhilfe>)` auf der Fehlerausgabe und **Exitcode 5**. Die 5 gehört nur diesem Schritt (die Codes des Starts sind 1 bis 4, 64 gehört der Hülle und dem Kindprogramm); sie wird sonst von nichts genutzt oder ausgewertet.
6. **Beobachtung im Nutzer-Namensraum (Regel für die Prüfstellen).** Ein Prozess mit `PR_SET_DUMPABLE 0` ist für `lsof` desselben Nutzers unsichtbar (gemessen auf Linux: `lsof -i` und `-U` je 0 Zeilen, `/proc/<pid>/fd` gibt `Permission denied`). Eine Prüfung „keine Netz-Sockets“ wäre dann grün, ohne etwas zu sehen. Darum startet der Prüfclient den Dienst unter Linux in `unshare -Ur -- setpriv --bounding-set=-all --inh-caps=-all --` (kein Fork: beide führen per `exec` aus, `proc.pid` bleibt die PID des Dienstes). Der Beobachter bleibt außerhalb, mit demselben Nutzer; er besitzt den Namensraum und sieht den Prozess. **Positivkontrolle zuerst:** Der Prüfclient prüft, ob `lsof` den Prozess sieht (und ob `unshare` und `setpriv` gehen); sieht er ihn nicht, endet der Lauf mit `Umgebung` und einem Grund, also rot, nie grün. Auf anderen Systemen als Linux gibt es kein `PR_SET_DUMPABLE`, also keinen Vorspann. `DI_NS=aus` (ohne Namensraum) ist eine Gegenprobe der Tests, nie eine Einstellung des Produkts: der Dienst ist dann für `lsof` blind, und die Positivkontrolle muss den Lauf beenden.
7. **Der Namensraum ändert an den Fällen nichts** (gemessen in Schritt 2a): Die uid im Namensraum ist 0 und entspricht der echten uid des Nutzers; Eigentümer von Socket-Ordner und Socket, `geteuid`, Modus 0700 und `getpeereid` stimmen weiter überein, DI2 bleibt gleich. Jeder bestehende Fall und jede Erwartung ist unverändert (`cmp`); nur `pruefclient.py` ändert sich (Diffs: Byte für Byte gleich `rust/crates/dienst/tests/werkzeug/pruefclient.py` im Stand vom 21.11.2026).
8. **Kein neuer Fall.** Die Regeln 1 bis 5 werden im Bau durch Rust-Tests und Mutanten gehalten (Einheitstests in `dienst/src/abschirmung.rs` und im Crate, Test `dienst/tests/abschirmung.rs`: stat gehört root, `Max core file size 1 1`, das Kind erbt 1/1; `cargo mutants --in-diff`: 36 Mutanten, 0 verpasst), nicht durch Fälle von außen: Die Entscheidung bei harter Grenze 0 hängt vom `core_pattern` des Wirts ab, das ein Fall nicht festlegen kann, und die Referenz `dienst_ref.py` kennt den Schritt nicht (sie ist ein Python-Modell des Protokolls, kein Programm mit Speicher). Die Regel 6 halten die Tests `dienst/tests/beobachtung.rs` (der Dienst ist sichtbar, 0 Netz-Sockets; ein zusätzlicher TCP-Socket macht die Prüfung rot; ohne Namensraum endet die Positivkontrolle rot). Damit bleibt keine Regel dieses Abschnitts ohne Prüfung; im Vertrag `dienst` fehlt kein Fall.
9. **Verweise.** Die Verweise auf diesen Abschnitt aus den Verträgen `einschluss` und `anmelden` und aus dem Läufer setzen deren Eigentümer; hier sind sie nur genannt.

**Nachtrag 01.12.2026: Windows (Entscheid des Orchestrators E5).** Unter Linux und macOS ändert sich nichts.

10. **Regel unter Windows.** Unter Windows gibt es weder `prctl` noch `RLIMIT_CORE`; ein Abbild entsteht dort über Windows Error Reporting (`WerFault`, `LocalDumps`). Der erste Schritt des Dienstwegs (Punkt 1, an derselben Stelle) ist darum `WerAddExcludedApplication(<Dateiname des eigenen Programms>, FALSE)` (`kernabbild_abschirmen` in `src/sys/windows.rs`): der Schlüssel der Person, ohne Administrator, weil `wb-dienst` als die Person läuft. `wer.dll` kommt nur aus `System32` (`LoadLibraryExW` mit `LOAD_LIBRARY_SEARCH_SYSTEM32`). Scheitert die Bibliothek, die Funktion oder der Aufruf, endet der Start mit **Exitcode 5** und genau der Zeile `wb-dienst: Kernabbild nicht abschirmbar: kernabbild.wer_ausschluss (Windows Error Reporting did not exclude the program; the program must not run without it)` (fail closed, Form von Punkt 5). Dasselbe gilt für `wb-bruecke` (Vertrag `bruecke`, Abschnitt 17 Punkt 15). **Schlüssel je Programm (Entscheid des Orchestrators, 01.12.2026).** Das Paket für Windows (MSI) setzt `HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\<Programm>` mit `DumpCount` 0 (`REG_DWORD`). Nach dem Ausschluss prüft das Programm lesend, dass der Schlüssel mit dem Dateinamen des eigenen Programms steht und `DumpCount` als `REG_DWORD` 0 trägt (`RegGetValueW`, kein Administrator). Sonst endet der Start mit **Exitcode 5** und einer Zeile `<programm>: Kernabbild nicht abschirmbar: <grund> (the key LocalDumps of the program with DumpCount 0 is missing; the installer sets it)`; `<grund>` ist `kernabbild.localdumps_fehlt` (Schlüssel oder Wert fehlt), `kernabbild.localdumps_typ` (anderer Typ) oder `kernabbild.localdumps_wert` (anderer Wert). `WerAddExcludedApplication` bleibt; `WerRegisterExcludedMemoryBlock` wird nicht gebaut. Grenze: Ein Administrator kann den Schlüssel ändern; das liegt über der Person. **Eine Fassung (Nachtrag 02.12.2026).** Ausschluss und Startprüfung kommen aus dem Crate `winsys` (Vertrag `windows-einschluss`, Zusage W15): Der ausgelieferte Bau ruft genau `winsys::kernabbild_abschirmen`, und `kernabbild_abschirmen` in `src/sys/windows.rs` macht aus einer Ablehnung die Zeile von `winsys::Kernabbildfehler::zeile` für `wb-dienst` und Exitcode 5 (`winsys::KERNABBILD_EXIT`). Codes, Zeilen, Exitcode und Stelle bleiben unverändert. Der Prüfbau ruft ohne Schalter denselben Schritt; mit `ohne_ausschluss` oder `ohne_schluessel_pruefung` ruft er die Teile einzeln (`winsys::wer_ausschliessen`, `winsys::localdumps_lesen` mit `winsys::dumpcount_urteil`). `wb-bruecke` ruft denselben Schritt. alt: „eine eigene Fassung in `src/sys/windows.rs` (`RegGetValueW` mit `RRF_RT_ANY` und 16 Byte, eigenes Urteil `schluessel_entscheid`)“.
11. **Prüfung.** Fälle des Baus (Windows): `der_ausschluss_aus_windows_error_reporting_endet_fail_closed_und_gelingt_hier` und `der_schluessel_localdumps_muss_dumpcount_0_tragen`. VM-Tests (Prüfbau, `#[ignore]`): `vm_e5_kanarie_in_abbild_und_bericht` und `vm_e5_startpruefung_des_schluessels`. Außentest: `vm-w15-fall` und `vm-w15-gegenprobe` im Vertrag `windows-einschluss` (Zusage W15). Nur der Prüfbau liest die Variable `WB_PRUEF_KERNABBILD` (`ohne_ausschluss` lässt den Aufruf weg, `ohne_schluessel_pruefung` die Startprüfung des Schlüssels, `kanarie` legt einen Kanarienwert auf den Heap, `absturz` endet nach dem Schritt mit einem Zugriffsfehler); der ausgelieferte Bau kennt sie nicht.
12. alt (Abschnitt 21 Punkt 7): „`kernabbild` hat unter Windows keine Abschirmung; der Dienst startet ohne sie.“
13. **Messstand (01.12.2026).** Mit gesetztem Ausschluss und `LocalDumps` (`DumpType` 2) entstand beim Absturz des Prüfbaus ein volles Abbild unter `CrashDumps` (gemessen in der Windows-VM). Punkt 10 verhindert also allein kein Abbild. Messung mit Kanarienwert (01.12.2026, Windows-VM, Absturz des Prüfbaus): Ohne `LocalDumps` entstand kein Abbild; der Bericht in `ReportQueue` (nur ohne Ausschluss) enthielt den Kanarienwert nicht. Mit `LocalDumps` global (`DumpType` 2) enthielt das volle Abbild den Kanarienwert. Mit dem Schlüssel je Programm und `DumpCount` 0 entstand kein Abbild. `WerRegisterExcludedMemoryBlock` auf den Kanarienwert verhinderte ihn im Abbild unter `LocalDumps` nicht. Daraus folgt der Schlüssel je Programm in Punkt 10. Gemessen 01.12.2026 unter einem Standardkonto (Windows-VM, interaktive Anmeldung, ausgelieferter Bau): Ohne den Schlüssel endet `wb-dienst` mit 5 und `kernabbild.localdumps_fehlt`; mit `DumpCount` 0 (`REG_DWORD`) besteht die Prüfung, und der Start endet erst an der fehlenden Startdatei (2). Das Lesen braucht also keinen Administrator.

## 17. Subreaper und Waisen einer Sitzung (22.11.2026; Zweig)

Anlass (gemessen, 21.11.2026): `bwrap` 0.12.0 setzt das Todessignal seines inneren Prozesses erst in `do_init` (`bubblewrap.c:610`). Ein SIGKILL an `werkbank-lauf` in dessen ersten Millisekunden ließ deshalb in 128 von 300 Runden Prozesse zurück, die unter PID 1 weiterliefen. Der Dienst ist darum unter Linux der Subreaper seiner Sitzungen: Jede Waise unter einer Sitzung kommt zu ihm, er sammelt sie ein und beendet am Ende der Sitzung die Waisen dieser Sitzung. Die Regeln stehen im Modul `rust/crates/dienst/src/waisen.rs`.

1. **Stelle im Dienstweg (nur Linux).** `programm` ruft `waisen::subreaper_werden` direkt nach `kernabbild::abschirmen` auf, vor `signale_anmelden`, vor dem Socket und vor dem ersten Kind (`rust/crates/dienst/src/lib.rs:83`). Es setzt `PR_SET_CHILD_SUBREAPER` über `rustix::process::set_child_subreaper` (Merkmal `process`, kein `unsafe`, keine neue Abhängigkeit). Wird der Aufruf verweigert, endet der Start mit **Exitcode 1** und genau einer Zeile `wb-dienst: Subreaper: <Art>` auf der Fehlerausgabe (wie ein Fehler beim Anmelden der Signale; die Codes 2 bis 5 bleiben unverändert). Nachtrag 23.11.2026 (Befund N1): Ist der Dienst Subreaper, prüft `Dienst::neu` vor dem Socket und vor dem ersten Kind einmal, dass `/proc/thread-self/children` (gleich `/proc/self/task/<tid>/children`) lesbar ist; fehlt die Datei (ein Kernel ohne `CONFIG_PROC_CHILDREN`, ein `/proc` mit `hidepid` oder ohne `task`), endet der Start mit **Exitcode 1** und genau der Zeile `wb-dienst: Subreaper: children fehlt` (fail closed: ohne die Datei endete jede Jagd stumm nach dem ersten Blick).
2. **macOS und andere Systeme: dieses Modul tut dort nichts.** Dort gibt es keinen Subreaper und keinen pidfd. Das Modul setzt nichts, sammelt nichts ein und signalisiert keiner Waise. Unter macOS (Entscheid des Orchestrators, 03.12.2026) beendet am Sitzungsende nicht dieses Modul die Prozesse eines Laufs, sondern der Wächter über das Merkmal des Laufs (`rust/spec/macos-einschluss/README.md`, Zusage M15, DI12 Punkt 12). Der Wächter ist noch nicht gebaut; bis dahin startet unter macOS kein Lauf mit Einschluss (Schritt 6 endet mit 69 und `lauf.einschluss_fehlt`). Für andere Systeme als Linux, macOS und Windows bleibt es dabei, dass der Dienst keiner Waise ein Signal schickt. alt: „**macOS und andere Systeme: alles wie bisher.** Dort gibt es keinen Subreaper und keinen pidfd. Der Dienst setzt nichts, sammelt nichts ein und signalisiert keiner Waise; jede Funktion des Moduls tut dort nichts. Das ist eine Regel, keine Lücke dieses Nachtrags.“
3. **Nur adoptierte Prozesse einsammeln.** Die eigenen Kinder des Dienstes sind die Kinder der Sitzungen; ihr Ende liest `traeger::Kind` (`try_wait`, `wait`). Der Dienst ruft nie `waitpid(-1)` und nie `waitid(P_ALL)`. Gewählter Weg: Er liest die Kinder des Prozesses aus `/proc/self/task/<tid>/children` (alle Fäden), lässt jede PID eines eigenen Kindes aus, das sein Träger noch nicht eingesammelt hat, öffnet für jede andere PID einen pidfd, prüft danach den Prozess und sammelt ihn mit `waitid(P_PIDFD, WEXITED | WNOHANG)` ein, wenn er beendet ist. So berührt der Aufruf genau diesen Prozess. Das Ende eines eigenen Kindes sieht der Dienst mit `WNOWAIT` auf dessen pidfd, der direkt nach dem Start geöffnet wird; der Status bleibt dem Träger. Grund der Wahl: `waitid(P_ALL, WNOWAIT)` liefert immer dasselbe erste Kind und sieht dahinter liegende Zombies nicht; die Aufzählung sieht jedes Kind. Ein adoptiertes Kind kann nur der Dienst einsammeln, also bleibt seine PID an den Prozess des pidfd gebunden, solange die Prüfung läuft.
4. **Takt.** Der Dienst sieht höchstens alle 100 ms nach seinen Kindern, während einer Jagd (Punkt 5) alle 5 ms. Nur wenn das Setzen in Punkt 1 gelang, sammelt er ein und jagt; ein Test, der den Dienst in seinem eigenen Prozess laufen lässt, ist kein Subreaper, und das Ende der Kinder anderer Tests geht den Dienst nichts an.
5. **Am Ende einer Sitzung beendet der Dienst nur deren Waisen.** Die Kennung der Sitzung (sid) ist die PID des Kindes der Sitzung (`werkbank-lauf`, Sitzungsleiter in der PTY). Die Jagd beginnt, sobald dieses Kind beendet ist (`WNOWAIT`), spätestens mit `Kindende`, einmal je Sitzung. Grund für den frühen Beginn: Eine Waise, die die PTY offen hält, hielte sonst die Ausgabe offen, und `Kindende` käme nie. `Kindende` kommt deshalb erst, wenn die Waisen, die die PTY halten, beendet sind, mit dem Code des Kindes. Je Prozess gilt diese Reihenfolge gegen die Wiederverwendung einer PID: zuerst `pidfd_open`, dann die Prüfung von `/proc/<pid>/stat` (Feld 4 ist die PID des Dienstes, Feld 3 ist kein Zombie, Feld 6 ist die sid der Sitzung), dann `pidfd_send_signal` über diesen pidfd. Ein Prozess, der die Prüfung nicht besteht, bekommt kein Signal.
6. **Folge wie bei `Beenden` (DI12 Punkt 6):** SIGHUP, bis zu 1 s Wartezeit, dann SIGKILL, wiederholt bis der Prozess beendet und eingesammelt ist. Begründete Abweichung: Ein Prozess, der erst während der Jagd adoptiert wird (ein Enkel, dessen Elternteil gerade endete), bekommt sofort SIGHUP und SIGKILL zum selben Zeitpunkt wie die anderen, also unter Umständen weniger als 1 s nach seinem SIGHUP. Eine Jagd endet, wenn ein Blick keinen Prozess ihrer Sitzung mehr fand (weder lebend noch in diesem Blick eingesammelt), spätestens nach 10 s. Ein Prozess, der danach noch lebt (etwa im Zustand `D`), bleibt bis zum Dienstende.
7. **Eigene Sitzung bleibt stehen.** Wächter, Suche und Modellweg rufen `setsid` und haben eine eigene sid. Der Dienst signalisiert ihnen nie; er sammelt sie nur ein, wenn sie beendet sind. Ihr SIGTERM bleibt bei DI12 Punkt 12 (PID-Dateien) und beim Wächter.
8. **Dienstende.** Nach dem Ende der Kinder (DI8) gilt dieselbe Folge für die Waisen aller Sitzungen, vor dem Entfernen der Ordner (DI12 Punkt 12). Scheitert ein Kern nach dem Start eines Kindes in `Starten`, jagt der Dienst auch die Waisen dieses Kindes. Nachtrag 23.11.2026 (Befund M1): Scheitert `Dienst::neu` nach dem Start des Kindes aus `kind` (Kern, Socket, nicht blockierend, Wecksocket, Bereitschaft), beendet der Dienst das Kind und jagt danach die Waisen dieses Kindes mit der ganzen Folge (Punkt 6, höchstens 10 s), bevor er mit dem Startfehler endet; Exitcode und Zeile des Startfehlers bleiben unverändert. Beide Wege nutzen dieselbe Hilfe (`waisen::kinder_verwerfen`; der Startweg über `waisen::start_verwerfen`), die die PID des Kindes vor seinem Ende nimmt.
9. **Grenzen.** (a) Nur Linux (Punkt 2). (b) Wird die PID einer beendeten Sitzung während ihrer Jagd neu an ein Kind einer laufenden Sitzung vergeben, endet die Jagd sofort; der Linux-Kernel vergibt eine PID erst neu, wenn kein Prozess sie mehr als sid trägt (hergeleitet aus dem Kernel, nicht gemessen). (c) Ein Enkel unter einem lebenden Prozess, der nicht der Dienst ist (etwa unter dem Wächter), ist kein Kind des Dienstes und wird nicht erreicht. (d) Ein SIGKILL an den Dienst selbst lässt seine Waisen an den nächsten Subreaper darüber gehen (hergeleitet: im Paket `systemd --user`, das beim Stoppen der Einheit die Kontrollgruppe beendet); das ist nicht Gegenstand dieses Abschnitts.
10. **Prüfmittel. Kein neuer Fall.** Der Prüfclient kann keine Waise einer Sitzung erzeugen und die Prozesstabelle des Dienstes nicht von außen beurteilen, ohne ein Zeitverhalten anzunehmen; die Referenz `dienst_ref.py` ist ein Modell des Protokolls ohne Prozessbaum, und die Fälle laufen auch am Mac, wo Punkt 2 gilt. Die Regeln halten Rust-Tests und Mutanten:
    - `rust/crates/dienst/tests/waisen.rs` (Linux, das echte `wb-dienst`): `ein_eigenes_kind_und_eine_waise_enden_zugleich_der_code_stimmt_und_die_waise_ist_geerntet` (fünf Runden: `Kindende` mit Code 7, die Waise ist eingesammelt, kein Zombie), `die_waisen_einer_beendeten_sitzung_enden_mit_sighup_und_sigkill_ein_eigenes_setsid_bleibt` (eine Waise außerhalb der Vordergrundgruppe endet durch SIGHUP in unter 800 ms, eine SIGHUP-taube endet frühestens nach 900 ms durch SIGKILL, `Kindende` mit Code 3, der Wächter mit eigenem `setsid` lebt mit dem Dienst als Elternteil weiter und wird nach seinem Ende eingesammelt), `das_dienstende_beendet_die_waisen_jeder_sitzung`.
    - Einheitstests in `rust/crates/dienst/src/waisen.rs` (Felder von `stat`, `children`, Folge SIGHUP und SIGKILL, Höchstdauer, neu vergebene PID, der Blick mit `WNOWAIT` lässt den Status dem Eigentümer, der Testprozess ist nie Subreaper). Nachtrag 23.11.2026: `start_verwerfen_beendet_auch_die_waisen_des_kindes` (Linux; der Test startet das Testprogramm mit nur sich selbst neu, wird dort Subreaper, startet ein SIGHUP-taubes Kind mit einer SIGHUP-tauben Waise und prüft, dass die Hilfe aus Punkt 8 auch die Waise beendet und einsammelt) und `ohne_subreaper_gilt_die_children_datei_als_lesbar`. Der Startfehler selbst ist über das Programm nicht zeitfrei erreichbar (der Kern prüft beim Bau keine Grenze, und das Kind bekommt SIGHUP Mikrosekunden nach seinem Start); die Anbindung der fünf Zweige hält der Text von `Dienst::neu`.
    - `cargo mutants -p dienst --in-diff` im Einschluss und die Nachstellung von `fenster.py` mit dem echten `wb-dienst` (Ergebnis).
11. **Bestehende Fälle und Erwartungen** sind Byte für Byte unverändert (`cmp` aller Dateien unter `aussentests/` und `verdeckt/`, Ergebnis); nur dieser Abschnitt und die Kopfzeile sind neu.

## 18. Meldung von `lauf` an den Dienst (22.11.2026; Zweig)

Anlass (Befund B24, Vertrag `start`, OPEN 3): Der Dienst konnte die Codes 64 bis 78 von `werkbank-lauf` nicht vom Code des Harness unterscheiden. Die Form ist abgestimmt, das Projekt baut die Seite von `lauf`. Ein vererbter Deskriptor geht nicht: Der Träger (`portable-pty` 0.9.0) schließt im Kind vor dem `exec` jeden Deskriptor über 2, und ein eigenes `pre_exec` brauchte `unsafe`. Darum meldet `lauf` über einen Socket, den es über einen Pfad erreicht. Die Regeln stehen im Modul `rust/crates/dienst/src/meldung.rs` und in dessen Anbindung (`sitzung.rs`, `dienst.rs`). Sie gelten nur für Sitzungen aus `Starten` (DI12); die Sitzung aus `kind` hat keinen Meldekanal und ihr Kind bekommt keine Option.

1. **Kanal.** Vor dem Start des Kindes legt der Dienst im Ordner der Sitzung (`<socket.ordner>/<kennung>`, DI12 Punkt 3.5) einen Unix-Stream-Socket **`meldung.sock`** an: gebunden, Modus **genau 0600** (gesetzt zwischen `bind` und `listen`, so dass niemand mit einem anderen Modus verbinden kann), nicht blockierend, `listen`. Nachtrag 23.11.2026 (Befund N3): Der Modus wird am Namen selbst gesetzt, ohne einem Link zu folgen. Unter Linux öffnet der Dienst den Namen mit `O_PATH | O_NOFOLLOW`, verlangt einen Socket und setzt den Modus über `/proc/self/fd/<n>`; anderswo setzt er ihn mit `fchmodat(…, AT_SYMLINK_NOFOLLOW)`. Danach prüft er mit `lstat`, dass der Name ein Socket mit Modus 0600 ist. Sonst lehnt er den Start mit `meldung_kanal` ab; das Ziel eines Links bleibt unverändert. Ist der Pfad länger als **100 Byte** (die Grenze von DI1 für den Socket des Dienstes, die `sun_path` des Mac), oder lässt sich der Socket aus einem anderen Grund nicht anlegen, **lehnt der Dienst den Start ab**: `Ablehnung meldung_kanal`, `code` ebenso, `text` „Meldekanal der Sitzung nicht anlegbar“. Der Unterordner wird entfernt, das Programm nicht gestartet, keine Nummer verbraucht (fail closed). Der Dienst entfernt den Socket am Ende der Sitzung mit deren Ordner, wie bisher durch Deskriptoren (DI12 Punkt 12, `loeschen.rs`), und löscht nichts über einen Pfad.
2. **Aufruf.** Das Kind der Sitzung bekommt `argv = [lauf.programm, "--meldung", <pfad von meldung.sock>, <pfad der start.json>]` (genau vier Einträge, beide Pfade absolut), sonst unverändert: die Umgebung genau `lauf.env`, das Arbeitsverzeichnis `/` (DI12 Punkt 3.6). Vorher war `argv = [lauf.programm, <pfad der start.json>]` (genau zwei Einträge). Ein `lauf`, das die Option nicht bekommt, verhält sich wie bisher (Sache von `lauf`). Nachtrag 12.12.2026 (Befund in der Windows-VM: `lauf` endete mit dem Code 64, `lauf.aufruf`, weil beide Pfade ohne Laufwerk kamen): **Unter Windows heißt absolut: mit dem Laufwerk des Arbeitsordners des Dienstes.** Der Dienst bildet beide Pfade aus `socket.ordner` in der Form `/…` (Abschnitt 21 Punkt 10) und gibt sie `lauf` so, wie Windows sie liest, auf dem Laufwerk des Arbeitsordners (`/t/k/o\s-1\meldung.sock` wird `C:\t\k\o\s-1\meldung.sock`; `std::path::absolute`, `sys::lauf_pfad` in `src/sys/windows.rs`). `lauf.programm` bleibt in der Form der Startdatei: Es ist das Programm des Starts, `lauf` liest es nicht als Argument. Unter Linux und macOS ändert sich nichts. alt: Unter Windows gingen die beiden Pfade in der Form der Startdatei an `lauf`.
3. **Annahme.** Der Dienst nimmt **genau eine** Verbindung an, in jeder Runde seiner Schleife und ohne zu blockieren. Er prüft die Gegenseite: **dieselbe uid wie der Dienst und die pid des eigenen Kindes dieser Sitzung**; die pid ist die des Prozesses, der `connect` aufrief. Unter Linux mit `SO_PEERCRED` (`rustix::net::sockopt::socket_peercred`, Merkmal `net` war schon da, kein `unsafe`). Unter macOS (23.11.2026) mit `nix` 0.28.0, Merkmal `socket`, nur unter macOS: `getsockopt` mit `LocalPeerCred` (`LOCAL_PEERCRED`, die effektive uid) und `LocalPeerPid` (`LOCAL_PEERPID`, die pid); das `unsafe` liegt in `nix`, der Dienst hat keines. Scheitert die uid, schließt der Dienst die Verbindung. Hat die Gegenseite ihr Ende vor dem `accept` schon geschlossen, antwortet macOS bei der pid mit `ENOTCONN` (gemessen, macOS 26.5.1); dann entscheidet allein die uid, damit eine Zeile kurz vor dem Ende von `lauf` nicht verloren geht (Punkt 5). Jeder andere Fehler der pid schließt die Verbindung. **Jede andere Verbindung schließt der Dienst sofort und liest nichts von ihr;** die erste Verbindung, die die Prüfung besteht, wird die eine, danach schließt der Dienst den Hörer, so dass eine weitere Verbindung am Socket scheitert (`ECONNREFUSED`).
4. **Zeile.** Der Dienst liest **höchstens 128 Byte** und blockiert nie. Gültig ist nur `<code> <grund>\n`: `code` eine ganze Zahl von 1 bis 255 in einfacher Dezimalform (nur Ziffern, kein Vorzeichen, keine führende Null), genau ein Leerzeichen, `grund` aus `[a-z0-9_.]` mit 1 bis 64 Zeichen, genau ein `\n`, **nichts danach**. Alles andere ist ungültig: kein Zeilenende in 128 Byte, eine unvollständige Zeile, Daten nach der Zeile, eine andere Form (auch `\r\n`, zwei Leerzeichen, ein Code 0 oder 256, ein `grund` mit Großbuchstaben, Bindestrich oder 65 Zeichen).
5. **Auswertung beim Kindende.** Beim Ende des Kindes (`Kindende`, DI8) **liest der Dienst den Socket zuerst leer** (nimmt an, was wartet, und liest) **und wertet erst dann das Ende aus.** So geht eine Zeile, die `lauf` kurz vor seinem Ende schreibt, nicht verloren. Vier Ausgänge:
   - **Zeile empfangen und gültig:** Die Sitzung endet **mit dem Code der Zeile** (nicht mit dem des Kindes). Dieser Code geht in `Kindende` an den Kern, in die Sitzungsliste (`code`) und in `Zustand` (`dienst.kind.<id>.code`), und die Sitzungsliste trägt das Feld **`grund`** (DI12 Punkt 5).
   - **Zeile empfangen, aber ungültig:** Fail closed, ein gescheiterter Start: Die Sitzung endet mit dem **festen Code 70** (`EX_SOFTWARE`) und dem `grund` **`lauf.meldung_ungueltig`** in der Sitzungsliste, gleich mit welchem Code das Kind endet, auch mit 0 (Projektentscheid, 22.11.2026: ein gescheiterter Start sieht nie wie ein Erfolg aus).
   - **Verbindung ohne Daten (EOF oder stumm):** Der Starter läuft; der Code des Kindendes gehört dem Starter oder dem Harness, es gibt keinen `grund`.
   - **Keine Verbindung bis zum Kindende:** `lauf` scheiterte vor dem `connect`; der Code des Kindendes gehört `lauf`, es gibt keinen `grund`.
   Eine Zeile wird erst beim Ende des Kindes gewertet; bis dahin läuft die Sitzung wie jede andere, der Dienst beendet sie nicht wegen einer Meldung.
6. **Grenzen.** (a) Stirbt `lauf` **nach dem `connect` und vor dem Trampolin an SIGKILL**, sieht der Dienst EOF ohne Daten; das Kindende trägt das Signal, es gibt keinen `grund`. (Nachtrag 23.11.2026, Befund R-B2 eines Reviews:) Diese Grenze gilt für **jedes Ende durch ein Signal** in diesem Fenster, nicht nur für SIGKILL, also auch für SIGABRT (`abort`, ein Fehler beim Belegen von Speicher, eine Panik während einer Panik) und für SIGSEGV, SIGTERM oder SIGHUP. Jedes Mal sieht der Dienst EOF ohne Daten, das Kindende trägt das Signal, und es gibt keinen `grund`. `panic = "abort"` steht in `rust/Cargo.toml:36` nur im Profil `ansicht` (die Browser-Ansicht für `wasm32`); in einem Bau mit diesem Profil endet jede Panik mit SIGABRT. Im Profil `release` wickelt eine Panik ab, und der Prozess endet mit dem Code 101 ohne Signal; das ist dann der Ausgang „Verbindung ohne Daten“ mit dem Code 101 (hergeleitet aus der Profilangabe, nicht gemessen). (b) **Die Prüfung von uid und pid gibt es unter Linux und macOS** (Punkt 3; unter macOS gemessen am 23.11.2026 mit den Tests aus Punkt 8). Unter macOS gilt eine Ausnahme: Hat die Gegenseite vor dem `accept` geschlossen, gibt es keine pid, und es zählt allein die uid. Ein anderer Prozess desselben Nutzers, der sich verbindet, eine Zeile schreibt und schließt, bevor der Dienst annimmt, wird dort angenommen. Auf anderen Systemen gibt es keine gemessene Prüfung der Gegenseite; **dort lässt sich der Dienst nicht bauen** (`compile_error!` in `rust/crates/dienst/src/meldung.rs`, Projektentscheid, 27.11.2026). Vorher nahm er dort die erste Verbindung an (fail open). Der Einheitstest `kein_zweig_fuer_fremde_systeme_laesst_durch` liest alle Quellen des Crates: Kein Zweig `cfg(not(any(…)))` darf eine Prüfung mit `true` oder `Ok(())` bestehen lassen, und der Meldekanal muss die Sperre tragen. Ein Bau für ein fremdes Ziel ist nicht gemessen, weil auf den Bauwirten kein solches Ziel installiert ist. (c) Dieselbe uid genügt nicht: Ein anderer Prozess desselben Nutzers wird unter Linux immer und unter macOS bei offener Verbindung an der pid erkannt. (d) Der Dienst prüft nicht, ob der `grund` zu einem Code von `werkbank-lauf` gehört; die Tabelle gehört dem Vertrag `start`.
7. **Festes Kindprogramm.** `wb-dienst --kind lauf <argv des Kindes …>` (DI12 Punkt 9) lässt das Paar `--meldung <pfad>` hinter dem Programm weg, bevor es die Startdatei liest und `ARGV=<Zahl>` zählt. So bleiben alle Fälle und Erwartungen unverändert; die Referenz `dienst_ref.py` ist ein Protokollmodell ohne Prozesse und startet das Kind ohne das Paar.
8. **Prüfmittel. Kein neuer Außenfall:** Der Prüfclient kann weder einen Socket in den Ordner einer Sitzung legen noch die Gegenseite eines Sockets nach pid beurteilen, und die Referenz kennt den Kanal nicht (wie bei Abschnitt 17). Die Regeln halten Rust-Tests und Mutanten:
   - `rust/crates/dienst/tests/meldung.rs` (Linux und macOS, das echte `wb-dienst`, ein Skript spielt `lauf`): `lauf_bekommt_die_option_meldung_vor_der_startdatei_und_der_socket_ist_0600`, `eine_zeile_gibt_den_code_und_den_grund_der_sitzung` (Zeile `69 lauf.harness_fehlt`, Zeile mit Code 1 bei Programmende 0, Grenzen der Form, der Kern bekommt denselben Code), `eof_ohne_daten_laesst_den_code_beim_starter` (Verbindung über ein `exec` gehalten), `ohne_verbindung_gehoert_der_code_lauf`, `stirbt_lauf_nach_dem_connect_an_sigkill_sieht_der_dienst_eof_und_das_signal`, `jede_andere_zeile_ist_lauf_meldung_ungueltig_mit_dem_festen_code_70` (15 ungültige Formen, darunter 200 Byte ohne Zeilenende und Daten nach der Zeile), `ein_fremder_prozess_der_sich_zuerst_verbindet_wird_geschlossen_und_ein_zweiter_nach_lauf_auch`, `ein_zu_langer_pfad_lehnt_den_start_ab_und_laesst_nichts_zurueck`.
   - Einheitstests in `rust/crates/dienst/src/meldung.rs`: die Form der Zeile mit ihren Grenzen, `binden_legt_den_socket_mit_0600_an_und_ein_langer_pfad_scheitert` (100 Byte binden, 101 nicht), `am_ende_wird_zuerst_gelesen_dann_ausgewertet`, `die_vier_ausgaenge_am_ende`, `nie_mehr_als_128_byte_werden_gelesen`, `eine_fremde_pid_wird_geschlossen_und_die_richtige_danach_angenommen`, seit 23.11.2026 `modus_setzen_folgt_keinem_link` (ein Link an Stelle des Sockets scheitert, sein Ziel behält den Modus 0644; eine Datei und ein fehlender Name scheitern ebenso), `die_verbindung_des_kindes_zaehlt_eine_andere_pid_und_eine_andere_uid_nicht` (ein echter Kindprozess, Linux und macOS); in `sitzung.rs` `kind_von_lauf_hat_vier_argumente_und_wurzel`; in `kindprogramm.rs` `die_meldung_vor_der_startdatei_wird_weggelassen`.
   - `cargo mutants -p dienst --in-diff` im Einschluss (Ergebnis).
9. **Bestehende Fälle und Erwartungen** sind Byte für Byte unverändert (`cmp` aller Dateien unter `aussentests/` und `verdeckt/`, Ergebnis). Geändert sind der Text dieses Abschnitts, die Kopfzeile, DI12 Punkt 3 (Ziffer 6 und die Gründe der Ablehnung), Punkt 5 (Feld `grund`) und Punkt 9 (das feste Kindprogramm) und Abschnitt 8 Punkt 18. Keine Erwartung eines Falls ändert sich, weil das feste Kindprogramm das Paar weglässt (Punkt 7).
10. **Verweise.** Der Vertrag `start` verweist auf diesen Abschnitt (Abschnitt „Meldung von `lauf`“, nicht auf eine Rust-Datei); den Eintrag dort setzt dessen Eigentümer.

### Nachtrag 28.11.2026: `laeuft` und Anforderungen über den Meldeweg (Stufe 1)

Anlass: `lauf` meldet nach einem gelungenen `exec` des Trampolins in den Starter die Zeile `laeuft\n` und reicht danach über dieselbe Verbindung Anforderungen eines Workers weiter (Vertrag `start`, Abschnitt „Worker anfordern“, Projektentscheid 27.11.2026). Bis zu diesem Nachtrag galt `laeuft` als ungültige Zeile (Code 70, `lauf.meldung_ungueltig`), und jeder gelungene Start endete so. Die Regeln stehen in `rust/crates/dienst/src/meldung.rs` (`Meldeweg`) und in dessen Anbindung (`sitzung.rs`, `dienst.rs`). Punkt 3 (Annahme der einen Verbindung, Prüfung von uid und pid) bleibt unverändert. Der Dienst liest nie blockierend und nie über die Grenzen dieses Nachtrags hinaus.

1. **`laeuft`.** Die Zeile `laeuft\n` (genau 7 Byte) ist höchstens einmal gültig und nur als erste Zeile. Davor gilt die Code-Zeile von Punkt 4 wie bisher (`<code> <grund>\n`, höchstens 128 Byte, nichts danach). Eine Code-Zeile mit `laeuft` danach ist eine Zeile mit Daten danach und damit ungültig. `laeuft` ohne Zeilenende, mit einem Leerzeichen, mit `\r\n` oder in Großschreibung ist keine `laeuft`-Zeile; sie wird als Code-Zeile gewertet und ist ungültig. Kommen in derselben Lesung nach `laeuft\n` weitere Byte, sind sie der Anfang der Anforderungen.
2. **Anforderungen.** Nach `laeuft` gelten nur Zeilen `anfordern <rolle> <harness> <modell> <effort>\n`, je höchstens 256 Byte mit dem LF. Die Zeile hat genau fünf Felder, getrennt durch je ein Leerzeichen. `rolle`, `harness` und `effort` haben die Kennungsform `^[a-z0-9][a-z0-9._-]{0,63}$`. `modell` hat die Form von Vertrag 1: 1 bis 128 Zeichen aus `[A-Za-z0-9._:/@+-]`. Jede andere Zeile nach `laeuft` verwirft der Dienst ohne Antwort: eine Code-Zeile, ein zweites `laeuft`, eine leere Zeile, eine falsche Form und eine zu lange Zeile. Bei einer zu langen Zeile verwirft er auch ihren Rest bis zum nächsten LF; der Rest zählt nicht als eigene Zeile. Der Dienst zählt die verworfenen Zeilen und schreibt beim Kindende nur ihre Zahl in sein Protokoll (stderr), nie einen Inhalt: `wb-dienst: meldung <kennung> verworfen: <n> Zeilen`. Eine verworfene Zeile beendet die Sitzung nicht und ändert ihren Code nicht.
3. **Eine offene Anforderung je Lauf.** Eine gültige Anforderung ist offen, bis ihre Antwort ganz geschrieben ist. Eine zweite gültige Zeile, die vor dieser Antwort kommt, bekommt `abgelehnt anfordern_offen\n`. Der Dienst schreibt die Antworten am Ende jeder Runde seiner Schleife. Zwei gültige Zeilen, die in derselben Runde ankommen, ergeben daher `abgelehnt stelle_nicht_erreichbar` und `abgelehnt anfordern_offen`.
4. **Stufe 1.** Jede gültige Anforderung, die nicht nach Punkt 3 abgelehnt wird, bekommt sofort `abgelehnt stelle_nicht_erreichbar\n` (fail closed). Der Kanal zur Stelle ist noch nicht da. Der Dienst antwortet in dieser Stufe nie `frei` und startet nie einen Worker. Die Anfrage an die Stelle (`worker.anfordern`) und der Start nach `frei` kommen in Stufe 2 mit dem Nachtrag „Kanal zur Stelle (L6, Nr. 98)“, Punkt 10.
5. **Ende.** EOF nach `laeuft` heißt nur „keine Anforderungen mehr“. Beim Kindende liest der Dienst den Socket wie in Punkt 5 zuerst leer. Kam `laeuft`, gilt der Code des Kindes ohne `grund`, wie beim Ausgang „Verbindung ohne Daten“. Eine noch nicht beendete Zeile und ungelesene Anforderungen verwirft er dann. Ein `lauf` ohne `laeuft` (EOF ohne Daten) bleibt gültig wie bisher. Nach dem Kindende schließt der Dienst die Verbindung; der Halteprozess von `lauf` endet damit.
6. **Grenzen des Lesens und Schreibens.** Vor `laeuft` liest der Dienst höchstens 128 Byte wie bisher. Nach `laeuft` liest er je Runde höchstens 1024 Byte in Stücken von höchstens 256 Byte. Warten 512 Byte Antworten oder mehr, weil die Gegenseite sie nicht liest, liest er nichts weiter. Er schreibt ohne zu blockieren. Scheitert das Schreiben anders als mit `WouldBlock` oder `Interrupted`, endet die Verbindung, und wartende Antworten verfallen.
7. **Prüfmittel.** Einheitstests in `rust/crates/dienst/src/meldung.rs`: `die_form_der_anforderung`, `laeuft_sind_genau_sieben_byte_als_erste_zeile`, `vor_laeuft_gilt_die_code_zeile` (128 Byte ohne Zeilenende, eine Code-Zeile mit `laeuft` danach, 128 Byte, die mit `laeuft\n` beginnen), `eine_anforderung_hat_hoechstens_256_byte` (256 Byte gültig, 257 Byte verworfen), `nach_laeuft_wird_jede_andere_zeile_verworfen` (Code-Zeile und zweites `laeuft` nach `laeuft`), `zwei_anforderungen_vor_der_antwort`, `eof_nach_laeuft`, `nach_laeuft_wird_je_runde_begrenzt_gelesen`, `ein_voller_puffer_der_gegenseite_beendet_die_verbindung_nicht`, `ein_fehler_beim_schreiben_beendet_die_verbindung` (nur Linux), `die_bedeutung_eines_schreibens` und `die_antwort_kommt_auf_derselben_verbindung`. In `rust/crates/dienst/tests/meldung.rs` spielt ein Skript `lauf` mit dem echten `wb-dienst`: `nach_laeuft_bekommt_jede_gueltige_anforderung_eine_ablehnung_und_nie_frei` (gültige und ungültige Anforderungen, die Antworten, Code 0 ohne `grund`, die Zahl im Protokoll ohne Inhalt) und `nach_laeuft_gilt_der_code_des_kindes_ohne_grund` (dazu: eine Protokollzeile nur, wenn Zeilen verworfen wurden). Den Weg mit dem echten `lauf` prüft dessen Kreuztest `rust/crates/lauf/tests/kreuz.rs`.
8. **Gegenproben-Mutanten.** Jeder dieser Mutanten muss mindestens einen Fall aus Punkt 7 rot machen:
   - `laeuft_als_code`: Der Dienst erkennt `laeuft` nicht und wertet die Zeile als Code-Zeile (Code 70).
   - `anfordern_frei_ohne_stelle`: Der Dienst antwortet auf eine gültige Anforderung `frei <kennung>` statt `abgelehnt stelle_nicht_erreichbar`.
   - `zweite_anforderung_offen`: Der Dienst prüft nicht, ob eine Anforderung offen ist, und lehnt eine zweite nie mit `anfordern_offen` ab.
   - `zeile_ohne_grenze_nach_laeuft`: Der Dienst begrenzt eine Zeile nach `laeuft` nicht auf 256 Byte.

### Nachtrag 11.12.2026: Quittung der Meldezeile (Entscheid des Orchestrators, 11.12.2026, Weg b)

Anlass: Unter Windows kann `lauf` nach dem Senden einer Fehlerzeile enden, bevor der Dienst sie gelesen hat. `lauf` wartet darum auf dem Fehlerweg auf eine Quittung des Dienstes. Der Nachtrag ist bindend für `dienst` und `lauf`. Die Regeln des Dienstes stehen in `rust/crates/dienst/src/meldung.rs` (`Meldeweg::quittieren`, `QUITTUNG`). Punkt 3 (Annahme und Prüfung der Gegenseite), Punkt 4 (Form der Zeile) und Punkt 5 (Auswertung beim Kindende) bleiben unverändert.

1. **Wann.** Der Dienst liest auf der Meldeverbindung eine vollständige Zeile `<code> <grund>\n`, die die Form von Punkt 4 genau erfüllt (Zeile gültig), als erste und einzige Zeile vor `laeuft\n`. Danach schreibt er einmal die Quittung. Auf `laeuft\n`, auf eine ungültige oder unvollständige Zeile und nach `laeuft\n` schreibt er keine Quittung. Der Dienst erkennt die gültige Zeile während des Laufs, in jeder Runde seiner Schleife nach dem Lesen, nicht erst beim Kindende.
2. **Bytes.** Die Quittung sind genau die 9 Byte `quittung\n` (ASCII, ohne weitere Daten). `lauf` wertet nur genau diese 9 Byte als Quittung. Alles andere gilt als keine Quittung: andere Byte, weniger, mehr oder das Ende der Verbindung.
3. **Dienst.** Kann der Dienst die Quittung nicht schreiben (Verbindung zu, Gegenseite weg, `EPIPE`), ist das kein Fehler des Dienstes. Die Wertung der Zeile bleibt unverändert, und die Verbindung bleibt, wie sie ist. Er schreibt ohne zu blockieren, im bestehenden Schreibweg (`geschrieben_als`). Ist der Puffer der Gegenseite voll, schreibt er den Rest in den folgenden Runden. Unter Unix beendet `EPIPE` den Dienst nicht: Die Laufzeit von Rust setzt `SIGPIPE` vor `main` auf „ignorieren“, und der Schreibfehler kommt als Fehler zurück (`Geschrieben::Ende`). Der Test `epipe_bei_der_quittung_ist_kein_fehler` belegt das unter Linux.
4. **`lauf`.** Nach dem Senden einer Fehlerzeile wartet `lauf` auf die Quittung, höchstens `QUITTUNG_FRIST` = 5 s (Konstante). Mit Quittung, Ende der Verbindung oder nach der Frist endet `lauf` mit demselben Code wie heute. Die Frist gilt nur für den Fehlerweg. Nach `laeuft\n` wartet `lauf` nie auf eine Quittung.
5. **Plattformen.** Das Protokoll ist auf allen Plattformen dasselbe (Linux, macOS, Windows). Unter Unix ändert sich nur, dass `lauf` auf dem Fehlerweg bis zur Quittung wartet. Die Prüfung der Gegenseite bleibt, wie sie ist. Ein alter Dienst ohne Quittung verlängert den Fehlerweg von `lauf` um höchstens 5 s.
6. **Gegenseite.** Die Prüfung der Gegenseite wird nicht gelockert. Unter Windows kommt die Zeile an, weil `lauf` beim `accept` noch lebt.
7. **Fälle** (je Seite mit Gegenprobe):
   - `lauf` endet mit 66 vor dem Kind, die Meldung kommt an, `lauf_endete_vor_dem_kind` ist `true`. Gegenprobe: Ohne Warten ist der Fall unter Windows rot.
   - Dienst ohne Quittung: `lauf` endet nach der Frist mit demselben Code.
   - Falsche Byte: keine Quittung.
   - Gültige Zeile: genau eine Quittung. Ungültige Zeile und `laeuft`: keine.
8. **Prüfmittel des Dienstes.** Einheitstests in `rust/crates/dienst/src/meldung.rs`:
   - Im Modul `quittung_tests`, über ein verbundenes Paar und auf allen drei Systemen, unter Windows im VM-Satz:
     - `eine_gueltige_zeile_bekommt_genau_eine_quittung`: genau 9 Byte, über 100 Runden nur einmal, die Wertung bleibt der gemeldete Code.
     - `keine_quittung_ohne_gueltige_zeile`: `laeuft`, ein Großbuchstabe im `grund`, Code 0, eine Code-Zeile mit `laeuft` danach und eine Zeile ohne LF bekommen keine Quittung. Gegenprobe auf demselben Weg: Nach `laeuft` kommt die Antwort auf eine Anforderung an.
     - `eine_geschlossene_gegenseite_aendert_die_wertung_nicht`: Die Wertung bleibt dieselbe wie ohne Quittung.
   - Unter Linux `epipe_bei_der_quittung_ist_kein_fehler`: Die Gegenseite hat ihre Leseseite geschlossen. Der Prozess lebt weiter, die Verbindung bleibt, und die Wertung ist der gemeldete Code.
9. **Grenzen des Wartens von `lauf`.**
   - Nach genau 9 Byte endet das Warten von `lauf` sofort. Ein zehntes Byte zählt nur, wenn es in derselben Lesung kommt.
   - Unter Linux wartet nach der Übergabe der Halteprozess, nicht der Hauptprozess (`rust/spec/start`).
   - Unter Windows ist die Frist von 5 s zugleich das Fenster für `accept`. Nimmt der Dienst später an, geht die Zeile wie heute verloren (fail closed).

## 19. Nachtrag P25: Kennung und Rasternummer getrennt (23.11.2026; Projektentscheid, 23.11.2026)

1. **Anlass.** Ein Lauf des Dienstes vergab höchstens 255 Nummern; der 256. Start endete mit `nummern_erschoepft` (Fall `mehr_als_255_starts_in_einem_lauf`, rot vor diesem Nachtrag). Im Betrieb läuft der Dienst lange.
2. **Kennung.** Die Kennung `s-<n>` kommt aus dem Zähler `naechste` (`dienst.gestartet`) und wird nie wiederverwendet (Punkt 4). Die Grenze ist `KENNUNG_MAX` = 999 999 999: neun Ziffern, die Form `^s-[0-9]{1,9}$`, die die Ziellisten (`messen.py`) und der Vertrag `start` prüfen. Ordner `s-<n>`, Ziellisten, Laufzeit, Markerdateien, Signalziele, Protokoll und Sitzungsliste folgen der Kennung.
3. **Rasternummer.** Die Nummer im Rasterrahmen bleibt ein Byte (`RA`, Rahmenformat unverändert). Die Sitzung aus `kind` hat 0; die Sitzungen von `Starten` teilen sich 1 bis 255 (`NUMMER_MAX`, im Prüfmodus `lauf.rahmen_max`).
4. **Frei** ist eine Nummer, wenn ihre Sitzung beendet ist und kein Betrachter sie abonniert (`Abo` an ohne späteres `Abo` aus und ohne Trennen). Eine abonnierte Nummer wird nie vergeben. Es gibt keine Uhr und keine Frist.
5. **Vergabe nur bei Bedarf** (bei `Starten`, nach der Prüfung der Kennung, vor Ordner und Kind): zuerst eine in diesem Lauf nie vergebene Nummer, dann die freie Nummer der Sitzung, die am längsten beendet ist (Reihenfolge der `Kindende`). Erst dann zeigt der alte Eintrag `nr: null`, und jede Verbindung vergisst die Nummer (`RA` R13); der erste Rahmen der neuen Sitzung ist ein Vollbild. Ist keine Nummer zu haben, endet der Start mit `Ablehnung nummern_erschoepft`, Code und Text wie in Punkt 3 („Keine Sitzungsnummer frei“).
6. **Grenze:** Eine beendete Sitzung bleibt in der Liste (Punkt 5, Mutant `beenden_entfernt_sitzung`). Sie ist **nicht mehr live ansehbar, sobald ihre Nummer neu vergeben ist**: ein `Abo` (an) auf eine Sitzung mit `nr: null` lehnt der Dienst mit `{"grund": "sitzung_ohne_nummer"}` (Rahmen 0x07) ab, und ihr Kern schickt keine Rasterrahmen mehr. Bis dahin zeigt sie ihr letztes Bild.
7. **Zustand:** `dienst.nummern` (Kennung → Rasternummer) zeigt `null` für eine Sitzung ohne Nummer.
8. **Leser der Nummer.** Ansicht (`rust/crates/ansicht/src/kern.rs`, `nr_der`) und alte Seite (`rust/seite/seite-main.js`, `nrIn`) lesen die Nummer aus dem Feld `nr` der letzten Liste, nie aus der Kennung; bekommt eine Nummer eine andere Sitzung, vergisst ihr Empfänger das Bild darunter. Der Läufer (`rust/spec/vorfuehrung/laeufer/drehbuchlib/bruecke.py:31`) folgt im selben Merge-Fenster.
9. **Fälle des Baus** (`rust/crates/dienst/tests/mehrere.rs`): `mehr_als_255_starts_in_einem_lauf` (257 Starts, `s-256` bekommt 1, `s-257` 2), `nummer_bleibt_bis_zur_neuvergabe_in_der_reihenfolge_des_endes` (Rahmengrenze 2: eine früh beendete Sitzung behält Nummer und Bild; die am längsten beendete wird zuerst neu vergeben; `sitzung_ohne_nummer`; Vollbild nach der Neuvergabe), `abonnierte_nummer_wird_nie_vergeben` (Rahmengrenze 1: `nummern_erschoepft`, nach `Abo` aus gelingt der Start). Einheitstest `rahmennummer_nie_vergeben_dann_am_laengsten_beendet` (`starten.rs`) mit der Grenze `KENNUNG_MAX`.
10. **Außentests.** Jede Erwartung mit einer `Sitzungsliste` trägt jetzt `nr`. Keine andere Erwartung ändert sich.

## 20. Nachtrag P26: Träger beim Kindende frei, höchstens 256 beendete Einträge (23.11.2026; Projektentscheid, 23.11.2026)

1. **Anlass.** Jede beendete Sitzung behielt ihren Träger bis zum Dienstende: den PTY-Master (zwei Deskriptoren `/dev/ptmx`) und den schreibenden Faden. Am Mac (systemweit `kern.tty.ptmx_max` 511) lehnte ein Lauf nach etwa 400 bis 450 beendeten Sitzungen jeden weiteren `Starten` mit `programm_nicht_startbar` ab (Messung vom 23.11.2026, Lauf 1).
2. **Träger frei (Teil 1).** Sobald der Dienst `Kindende` einer Sitzung verarbeitet hat (Code, Grund, Aufräumen, Punkt 12), gibt er ihren Träger zurück: Die Schreibschlange schließt (der schreibende Faden endet mit seiner Kopie des Masters), der PTY-Master schließt, der lesende Faden ist eingesammelt, das Kind ist schon eingesammelt (`traeger::Kind::freigeben`). Eintrag, Kern, letztes Bild (`dienst.traeger_zeilen`), Code, Grund und Rasternummer bleiben (Punkt 5, Abschnitt 19).
   - Eine Größe an eine beendete Sitzung ändert weiter das Bild des Trägers und den Kern; ein `TIOCSWINSZ` entfällt, weil keine PTY mehr da ist. Eingaben lehnt der Kern wie bisher mit `sitzung_beendet` ab; Bytes, die dennoch ankämen, verwirft der Träger.
   - `Beenden`, `kill_ab`, Waisenjagd (`blick`, `kind_zeit`) und Dienstende (Punkt 8) sehen die Sitzung unverändert als beendet; das Dienstende sammelt nur noch Träger ohne PTY ein.
   - Keine beobachtbare Erwartung ändert sich durch Teil 1.
3. **Obergrenze (Teil 2).** Die `Sitzungsliste` hält höchstens **256** beendete Sitzungen von `Starten` (`BEENDET_MAX`; im Prüfmodus darf `lauf.beendet_max` von 1 bis 256 sie verkleinern, wie `lauf.rahmen_max`, sonst Exitcode 2 mit `lauf.beendet_max`). Punkt 5 gilt mit dieser Einschränkung.
   - **Beim Ende selbst fällt die eigene Sitzung nie heraus** (Mutant `beenden_entfernt_sitzung` gilt weiter). Hebt ein Ende die Zahl über die Grenze, nimmt der Dienst die Sitzung heraus, die **am längsten beendet** ist (Reihenfolge der `Kindende`) und **die kein Betrachter abonniert** (Abschnitt 19 Punkt 4). Sind alle älteren abonniert, bleibt die Liste länger, bis ein späteres Ende einen freien Eintrag findet; ein `Abo` aus allein nimmt nichts heraus.
   - Die Liste nach diesem Ende zeigt den Eintrag schon nicht mehr. Am Ende der Runde der Schleife verwirft der Dienst die Sitzung ganz: Kern, letztes Bild, Eintrag in `dienst.kind`, `dienst.traeger_zeilen` und `dienst.nummern`. Ihre Kennung wird nie wiederverwendet (Abschnitt 19 Punkt 2); jedes Ereignis mit ihr wird mit `sitzung_unbekannt` abgelehnt.
   - Hatte sie noch eine Rasternummer, gilt die Nummer wieder als **nie vergeben** (Abschnitt 19 Punkt 5), und jede Verbindung vergisst sie (`RA` R13).
   - Ordner, Ziellisten und Marker: Den Ordner `<kennung>` hat das Ende der Sitzung schon entfernt (Punkt 12). Ziellisten und Markerzähler gehören der Kennung und ändern sich durch das Herausnehmen nicht.
   - Waisen: Die Jagd einer Sitzung beginnt bei ihrem Ende (Abschnitt 17). Eine herausgenommene Sitzung fehlt in der Liste der Sitzungsleiter, deren Waisen das Dienstende noch einmal beendet (hergeleitet: nur Waisen, die eine Jagd schon überlebt haben).
4. **Geänderte Erwartungen.** Alt: Eine beendete Sitzung bleibt bis zum Dienstende in Liste und Zustand. Neu: höchstens 256 beendete bleiben, die am längsten beendete freie fällt beim nächsten Ende heraus. Grund: Die Liste wuchs ohne Grenze (145 Byte je Eintrag; ab etwa 7200 Einträgen 502 der Brücke, hergeleitet aus derselben Messung). Keine Erwartungsdatei der Außentests ändert sich. Im Fall des Baus `mehr_als_255_starts_in_einem_lauf` (`mehrere.rs`, Abschnitt 19 Punkt 9) fehlt `s-1` nach 257 Enden in der Liste (alt `nr: null`, neu kein Eintrag).
5. **Fälle des Baus.** `rust/crates/dienst/tests/traeger_frei.rs` (`beendete_sitzungen_geben_pty_und_faeden_zurueck_und_behalten_bild_und_code`: 24 beendete Sitzungen, `/dev/ptmx` und Fäden wachsen nicht, Bild und Code bleiben), `rust/crates/dienst/tests/liste_grenze.rs` (257 beendete mit der Vorgabe; ein abonnierter alter Eintrag bleibt; das eigene Ende fällt nicht heraus), Einheitstests `freigeben_erst_nach_dem_ende_und_das_bild_bleibt` (`traeger`) und `lauf_beendet_max_nur_im_pruefmodus_von_1_bis_256` (`startdatei.rs`).

## 21. Nachtrag 25.11.2026: Plattform Windows (Durchstich B)

Stand des Baus: abgenommen 25.11.2026. `wb-dienst` läuft unter Windows 11 (Build 26300, x64, Ziel `x86_64-pc-windows-gnu`). Unter Linux und macOS ändert sich nichts: Jede Windows-Stelle steht unter `cfg(windows)` oder in einer eigenen Datei (`rechte_windows.rs`, `loeschen_windows.rs`, `sys/windows.rs`). **Dieser Nachtrag weicht an zwei Stellen von Projektentscheiden ab und braucht eine Entscheidung, bevor er gilt:** Punkt 1 (`unsafe` im Modul `sys`, gegen Abschnitt 11 „kein `unsafe`“) und Punkt 7 (keine Kernabbild-Grenze, gegen Abschnitt 16).

**Nachtrag 01.12.2026: Beide Abweichungen sind entschieden; der Nachtrag gilt.** alt: „Dieser Nachtrag weicht an zwei Stellen von Projektentscheiden ab und braucht eine Entscheidung, bevor er gilt“. Es gelten:
- **`unsafe` nur im Modul `sys`** (Punkt 1). Entscheid des Orchestrators, 25.11.2026, bei der Abnahme dieses Nachtrags: `unsafe` nur in `src/sys/windows.rs`, `unsafe_code = "deny"` statt `forbid`, je Block ein SAFETY-Kommentar. Dazu Punkt 17 (Windows-Code nur in `src/sys/windows.rs`, Projektentscheid, 25.11.2026). Abschnitt 11 („Kein `unsafe`“) gilt für alle anderen Module und unter Unix unverändert.
- **Kernabbild unter Windows** (Punkt 7). Entscheid des Orchestrators E5: Ausschluss aus Windows Error Reporting beim Start, Exitcode 5, wenn er scheitert. Die Regel steht in Abschnitt 16 Punkt 10; Punkt 7 ist alt.

1. **`unsafe` nur in `src/sys/windows.rs`.** `std` hat unter Windows weder `AF_UNIX` noch Zugriffslisten, und keine Abhängigkeit des Crates bietet beides ohne `unsafe` (`rustix` 1.1.6 kennt `SocketAddrUnix` nur unter Unix). Das Modul erklärt die nötigen Win32-Aufrufe selbst (`ws2_32`, `advapi32`, `kernel32`, `bcrypt` ist nur in `bruecke`); es kommt kein Paket hinzu. Die Lints des Crates sind die des Workspace mit `unsafe_code = "deny"` statt `forbid`, damit nur dieses Modul es erlauben kann (wie im Crate `peerkanal`). Unter Unix enthält das Crate weiter kein `unsafe`.
2. **Socket: `AF_UNIX`, keine Named Pipe.** Gemessen am 25.11.2026 in der Windows-VM: `bind` legt im Ordner einen Eintrag an (Reparse-Punkt mit dem Tag `IO_REPARSE_TAG_AF_UNIX`), `bind` auf einen bestehenden Pfad (Socket oder Datei) scheitert mit `WSAEADDRINUSE`, der Eintrag bleibt nach `closesocket`, bis er entfernt wird; `WSAPoll` meldet Hörer und Verbindung bereit; `SIO_AF_UNIX_GETPEERPID` nennt den Prozess der Gegenseite. Ein gewöhnlicher zweiter Benutzer bekommt `WSAEACCES`, wenn die Zugriffsliste des Eintrags oder des Ordners ihn nicht nennt, und verbindet sich, wenn sie ihn nennt. Eine Named Pipe lässt sich nicht mit `WSAPoll` warten (`WSAENOTSOCK`) und liegt nicht in einem Ordner; DI2 Punkte 1, 4 und 7 hätten keinen Gegenstand. Die Plattformschicht mit Peer-Prüfung über eine Named Pipe (Crate `peerkanal`) bleibt davon unberührt.
3. **DI2 mit Zugriffslisten.** Der Ordner (Punkte 1 bis 3): ein Ordner, kein Reparse-Punkt (kein Link, keine Junction), Besitzer ist der eigene Benutzer (SID), die Liste ist geschützt (kein geerbter Eintrag), und jeder erlaubende Eintrag nennt den eigenen Benutzer oder `SYSTEM`; ein verbietender Eintrag stört nicht. Das ist die Entsprechung von 0700 (`SYSTEM` entspricht `root`). Die Prüfung läuft am geöffneten Griff; der Dienst hält den Ordner ohne `FILE_SHARE_DELETE` offen bis zum Ende, niemand kann ihn umbenennen, verschieben oder löschen. Der Socket-Pfad (Punkt 4) darf nicht bestehen. Der Eintrag des Sockets (Punkt 5) bekommt den eigenen Benutzer als Besitzer und eine geschützte Liste mit genau einem Eintrag, voller Zugriff für den eigenen Benutzer (Entsprechung von 0600); der Dienst liest sie zurück und beendet sich sonst mit Code 1. Punkt 6 gilt unverändert: kein TCP, kein UDP.
4. **Abweichungen von DI2 unter Windows.** (a) Ein Prozess mit erhöhtem Administrator-Token und `SeBackupPrivilege` oder `SeRestorePrivilege` verbindet sich trotz der Liste (gemessen); das entspricht `root` unter Unix. (b) Ein erhöhter Prozess legt Ordner mit dem Besitzer `Administrators` an; der Dienst lehnt einen solchen Ordner mit Code 3 ab, bis der Besitzer der eigene Benutzer ist. (c) Unter `loeschen_windows.rs` geht das Entfernen über den Pfad unter dem gehaltenen Ordner, nicht über `openat`; `std::fs::remove_dir_all` folgt keinem Link und keiner Junction. (d) **Der Dienst legt `socket.ordner` beim Start selbst an (Entscheid des Orchestrators, 16.12.2026; Abweichung von DI2 Punkt 1 nur für Windows).** Liegt an diesem Pfad nichts (`NotFound`), legt der Dienst den Ordner als die Person mit `winsys::eigen_anlegen` an: Besitzer die Person, eine geschützte Liste ohne geerbten Eintrag, die der Aufruf am Griff zurückliest. Danach gilt die Prüfung von Punkt 3 am Griff wie bei jedem Start. Ein Eintrag am Pfad, gleich welcher Art (fremder Besitzer, offene Liste, Datei, Reparse-Punkt), wird nie angefasst und nie repariert; die Prüfung von Punkt 3 beendet den Start dann mit Exitcode 3. Scheitert das Anlegen, endet der Start mit Exitcode 3 und der Zeile `wb-dienst: Ordner des Sockets nicht anlegbar: <code>`, `<code>` einer von `socket_ordner.eltern_fehlt`, `socket_ordner.form`, `socket_ordner.umgelenkt`, `socket_ordner.zurueckgelesen` und `socket_ordner.nicht_anlegbar`. Angelegt wird nur der Ordner `socket.ordner` der gelesenen Startdatei; jeder andere Ordner nach DI2 (etwa der Ordner von `lauf.bestand`) wird nur geprüft. Gebaut in `socket_ordner_anlegen` (`src/sys/windows.rs`), Fälle `sys::windows::socket_ordner_tests` (Windows, VM). Unter Linux und macOS gilt DI2 Punkt 1 unverändert: Ein fehlender Ordner beendet den Start mit Exitcode 3. Hinweis: `winsys::eigen_anlegen` schreibt genau einen Eintrag, vollen Zugriff der Person mit `(OI)(CI)`, und keinen Eintrag für `SYSTEM`; die Prüfung von Punkt 3 nimmt diese Liste an.
5. **Signale.** SIGTERM und SIGINT sind unter Windows die Konsolenereignisse `CTRL_BREAK_EVENT` und `CTRL_C_EVENT` (über `signal-hook`, sichere Schnittstelle). Der Aufrufer startet den Dienst in einer eigenen Prozessgruppe (`CREATE_NEW_PROCESS_GROUP`) an derselben Konsole und schickt `CTRL_BREAK_EVENT`; das Ende ist dann wie in Abschnitt 2 (Socket weg, Kind beendet, Code 0). `TerminateProcess` lässt sich nicht abfangen und entspricht SIGKILL: Der Eintrag des Sockets bleibt, der nächste Start lehnt ihn nach DI2 Punkt 4 ab.
6. **Kind (DI8).** Das Kind läuft in einer Pseudokonsole (`ConPTY`, über `traeger`). `portable-pty` setzt `SHELL` nur unter Unix, und der Träger leert die Umgebung; darum startet das Programm unter Windows direkt, ohne die Hülle `--exec`, und die Umgebung ist genau `kind.env`. `kind.env` und `lauf.env` müssen unter Windows `SystemRoot` nennen (Abschnitt 21g); der Dienst setzt nichts ein. Ein Programm braucht unter Windows kein Ausführungsbit, jede Datei gilt als Programm. Es gibt kein SIGHUP und kein SIGKILL: `Beenden` (DI12 Punkt 6) schickt nichts; das Kind endet, wenn der Dienst die Pseudokonsole schließt (Sitzungsende, Dienstende). Ein Kind, das trotz geschlossener Pseudokonsole weiterläuft, beendet der Dienst nicht (offen, Job-Objekt).
7. **Kernabbild (Abschnitt 16).** `kernabbild` hat unter Windows keine Abschirmung; der Dienst startet ohne sie. Das ist eine Abweichung von Abschnitt 16 (dort Code 5) und braucht eine Entscheidung. **Nachtrag 01.12.2026:** alt; es gilt Abschnitt 16 Punkt 10 (Ausschluss aus Windows Error Reporting, sonst Exitcode 5).
8. **Subreaper und Waisen (Abschnitt 17), Signale ans Ende einer Sitzung (DI12 Punkt 12).** Wie unter macOS: kein Subreaper, kein Signal; die Dateien der Sitzung werden trotzdem entfernt. Eine PID-Datei liest der Dienst unter Windows nicht (ohne Gerät und Inode in `std` gibt es keinen Beleg, dass die geöffnete Datei die geprüfte ist).
9. **`lauf` (DI12, Abschnitte 18 bis 20).** Die Sitzungsordner `<kennung>` und `start.json` entstehen neu mit der geschützten Liste des eigenen Benutzers (0700, 0600). Der Socket `meldung.sock` hat dieselbe Liste wie der Socket des Dienstes; die Gegenseite muss der Prozess des Kindes sein (`SIO_AF_UNIX_GETPEERPID`), den Benutzer prüft die Liste. Die Marker-Datei prüft Ordner und Datei über die Listen mit denselben Gründen wie unter Unix. Eine alte Zielliste (DI12 Punkt 15a) entfernt der Dienst nur, wenn Ordner und Datei dem eigenen Benutzer gehören und ihre Listen geschützt sind.
10. **Pfade.** Die Startdatei behält Pfade mit `/` am Anfang; Windows liest sie auf dem Laufwerk des Arbeitsordners (`/t/o` ist `C:\t\o`). Ein Pfad mit Laufwerksbuchstaben ist weiter ungültig. `socket.name` darf unter Windows zusätzlich weder `\` noch `:` enthalten. Der Pfad des Sockets braucht weniger als 108 Byte (`sun_path` von Windows).
11. **Schreiben (DI5).** Ein nicht blockierender `AF_UNIX`-Socket nimmt unter Windows zwei Aufrufe von `send` ganz an, gleich welcher Größe (gemessen: zweimal 4 000 000 Byte, zweimal 65 536 Byte), danach `WSAEWOULDBLOCK`. Der Dienst gibt darum je Aufruf höchstens 65 536 Byte; im System liegen dann höchstens 128 KiB, die `ausstehend` nicht zählt (wie der Kernelpuffer unter Unix, Abschnitt 10).
12. **Weitere gemessene Abweichungen.** (a) Ein Ordner ohne Rechte des eigenen Benutzers (`lauf.sitzungen`, `lauf.laufzeit`, `lauf.ziellisten` mit Modus 0000) sperrt `lstat` darunter nicht wie unter Unix: Windows meldet für einen fehlenden Namen `NotFound`, der Dienst sah die Nummer als frei (gemessen als erhöhter Administrator). Behoben durch den Nachtrag 25.11.2026 in Abschnitt 21b. (b) ConPTY gibt eine Ausgabe des Kindes in mehreren Stücken weiter, zuerst das Verbergen des Cursors; im Prüfmodus mit stehender Uhr wartet der Rest auf die nächste Uhr (hergeleitet aus dem Abbild mit verborgenem Cursor in `di5_stumm_ein_bild`). Mit laufender Uhr folgt der Rest im nächsten Bild. (c) Ein Kind endet unter Windows nie durch ein Signal; `Kindende` trägt immer einen Exitcode (Fall `di8_kindende_signal`).
13. **Prüfmittel.** Die Außenfälle laufen mit einer Windows-Kopie des Prüfclients (AF_UNIX über `ctypes`, die Modi als Listen, `CTRL_BREAK_EVENT`, `netstat` statt `lsof`). `netstat` zeigt keinen `AF_UNIX`-Socket; die Positivkontrolle von `lsof` entfällt. Die festen Kindprogramme setzen den Rohmodus der Konsole selbst (`SetConsoleMode`, die Entsprechung von `stty raw -echo`); ein Kindprogramm `laufkind.exe` (Kopie von `wb-dienst.exe`, Prüfbau) ersetzt das Skript mit `exec`. Die festen Kindprogramme berichten Pfade und den Programmnamen in der Form der Startdatei (ohne Laufwerk, mit `/`, ohne `.exe`). Der Fall `di8_umgebung_cwd` braucht in der VM den Ordner `C:\usr` (sein `cwd` ist `/usr`). Der Fall `di2_ordner_fremd` nimmt unter Windows `C:\System Volume Information` (Besitzer `SYSTEM`); der Fall `di12_marker_ungueltig_fifo` ist unter Windows nicht anwendbar (kein FIFO). Ergebnis der Außenfälle unter Windows: siehe Punkt 14.
14. **Ergebnis unter Windows (gemessen am 25.11.2026, Windows 11 26H2 in einer VM, Prüfbau, drei Läufer gleichzeitig).** Sichtbarer Satz: 260 von 275 grün; verdeckter Satz: 227 von 244 grün. Die roten Fälle des sichtbaren Satzes: `Beenden` ohne Wirkung (Punkt 6; `di12_beenden`, `di12_beenden_ruhe`, `di12_sende_beenden`, `di12_nummern_erschoepft`, `di12_sitzungen_acht`), Ordner ohne Rechte (Punkt 12 a; `di12_kennung_ohne_rechte`, `di12_nummer_laufzeit_ohne_rechte`, `di12_nummer_zaehl_ohne_rechte`, `di12_zielliste_ohne_rechte`), kein Signal (Punkt 12 c; `di8_kindende_signal`), Stücke der Ausgabe im Prüfmodus (Punkt 12 b; `di5_stumm_nachholen`), nicht anwendbar (`di12_marker_ungueltig_fifo`, `di12_sende_fremd_vor_dem_kind`: kein FIFO, keine eigene Sitzung für den Zeugen vor dem Dienst) und unter Last (`di3_ablehnung_nur_sender`, `di12_sende_pid_link`, `di5_stumm_ein_bild`; allein wiederholt grün). Einmal erreichte der Vorspann-Titel von ConPTY den Kern als Titel einer Sitzung (W7 des Trägers; hergeleitet aus dem Titel, der dem Programmpfad gleicht).
15. **Offen: Windows Error Reporting (Projektentscheid, 25.11.2026).** Vor jeder Auslieferung unter Windows wird Windows Error Reporting für die Programme ausgeschlossen. **Nachtrag 01.12.2026:** gebaut, Abschnitt 16 Punkt 10; offen bleibt der Schlüssel `LocalDumps` je Programm im Paket (MSI).
16. **Offen: Mutanten der Windows-Stellen (Projektentscheid, 25.11.2026).** Das Tor `mutants` lässt `src/sys/windows.rs` aus (`rust/.cargo/mutants.toml`, `exclude_globs`), weil es hinter `cfg(windows)` steht und unter Linux nie übersetzt wird. Vor jeder Auslieferung unter Windows laufen die Mutanten dieser Stellen in der Windows-Prüfmaschine; überlebt einer, ist die Auslieferung gesperrt.
17. **Windows-Code nur in `src/sys/windows.rs` (Projektentscheid, 25.11.2026).** Aller Windows-Code des Crates `dienst` steht in `src/sys/windows.rs`. Die Zweige `cfg(windows)` der übrigen Module rufen nur eine Funktion von dort auf oder importieren sie, ohne eigene Logik, Vergleiche oder Rechnungen; unter Unix ändert sich kein Code. Grund: Das Tor `mutants` nimmt `crates/*/src/sys/windows.rs` aus (Punkt 16), und `cargo-mutants` wertet `cfg` nicht aus. Ein Mutant hinter `cfg(windows)` in einer anderen Datei überlebt unter Linux und macht das Tor rot. Auch ein Testmodul für Windows zählt dazu: `cargo-mutants` überspringt `cfg(all(test, windows, ..))` nicht und mutiert seine Hilfsfunktionen; darum stehen die Fälle von 21a Punkt 4 in `src/sys/windows.rs`. Erlaubt außerhalb von `src/sys/` sind nur diese Ausnahmen: die beiden ganzen Dateien `rechte_windows.rs` und `loeschen_windows.rs`, die `lib.rs` mit `cfg_attr(windows, path = ..)` einsetzt (gemessen: `cargo mutants --list` führt keinen ihrer Mutanten, weil es `cfg_attr` nicht auswertet und für das Modul die Unix-Datei liest), und der Ausdruck `cfg!(windows)` in `socket_lesen` von `startdatei.rs` (Punkt 10; Linux übersetzt ihn, der Fall `socketname_mit_backslash_oder_doppelpunkt_nur_unter_windows_ungueltig` fängt ihn) samt diesem Fall. **Prüfung:** `rust/crates/dienst/tests/sys_regel.rs` liest die Quellen und meldet jede Stelle außerhalb von `src/sys/`, die nicht eine der festen kurzen Formen hat (ein `use` aus `sys`, ein Aufruf `sys::name(..)` mit Namen als Argumenten, ein Block oder eine Funktion mit genau diesem Aufruf, ein Feld vom Typ aus `sys`; die Regel steht im Kopf der Datei). Gegenprobe: Der Test baut aus den echten Quellen Fassungen mit einer eingesetzten Zeile mit Logik (Vergleich, Verzweigung, Rechnung, zweiter Aufruf, Closure, ein fremdes `use`, ein Testmodul mit Logik) und verlangt je einen Fund; in `starten.rs` eingesetzt macht die Zeile `#[cfg(windows)] const X: bool = 1 > 0;` den Test rot.
18. **Arbeitsordner unter Windows (Nachtrag 30.11.2026, Projektentscheid, 30.11.2026).** Punkt 10 gilt für die Startdatei des Dienstes unverändert. Dieser Punkt regelt nur `arbeitsordner` und die Pfade der Start-Struktur.
    - **Regel.** Unter Windows ist `arbeitsordner` ein Windows-Pfad nach der Regel des Vertrags `windows-einschluss` (Abschnitt „Windows-Pfad in der Startdatei“): Laufwerksbuchstabe, Doppelpunkt, `\` und mindestens ein Segment, höchstens 1024 Byte. Jedes Laufwerk ist erlaubt (`C:\…`, `D:\…`). Die Regel gilt für jede Start-Struktur, die durch `start_form` geht: das Ereignis `Starten` (Fassungen 1 und 2), die Start-Struktur eines Workers aus `anfordern` und die Start-Struktur eines Rückfalls.
    - **Ablehnung.** Ein POSIX-Pfad (`/…`) unter Windows ist ungültig. Der Dienst lehnt den Start in `start_form` ab: Grund `start_pruefung`, Code `start.ordner_ungueltig`, Text `Arbeitsordner ungueltig` (Vertrag 1, Stufe 11). Unter Linux und macOS gilt weiter die POSIX-Regel; dort ist ein Windows-Pfad `start.ordner_ungueltig`.
    - **Andere Pfade der Start-Struktur.** Die Start-Struktur hat außer `arbeitsordner` keinen Pfad. `marker.ordner` steht nur in der Startdatei einer Sitzung (`<kennung>/start.json`); das Crate `start` prüft ihn weiter nach der POSIX-Regel.
    - **Startdatei des Dienstes und Startdatei der Sitzung.** Die Pfade der Startdatei des Dienstes (`socket.ordner`, `kind.argv[0]`, `kind.cwd`, `lauf.programm`, `lauf.einstellungen` und die übrigen `lauf.*`) behalten die Form `/…` nach Punkt 10. Grund: Der Dienst liest sie selbst auf dem Laufwerk seines Arbeitsordners, sie gehen nicht durch `start_form`, und dieser Entscheid ändert sie nicht. In `<kennung>/start.json` übernimmt der Dienst `arbeitsordner` unverändert aus der Start-Struktur, unter Windows also in Windows-Form; `marker.ordner` bleibt in der Form `/…`.
    - **Fälle.** Die Fälle im Repo bleiben Byte für Byte gleich und nennen POSIX-Pfade. Das Windows-Paket setzt in seinen Kopien die Windows-Form desselben Ordners ein, auch in den Erwartungen (`rust/spec/dienst/windows/pfadform.py`, Kopf der Datei). Der Fall `di12_starten_ordner_fremde_form` nennt den Ordner in der Form des anderen Systems: im Repo `C:\…` und `D:\…`, unter Linux und macOS ungültig; das Windows-Paket setzt dafür die POSIX-Form ein, unter Windows ungültig.

### 21a. Nachtrag 25.11.2026: `Beenden`, Kindcode und Job-Objekt unter Windows

Stand: abgenommen 25.11.2026. Dieser Nachtrag ersetzt die Sätze zu `Beenden` und zum Job-Objekt in Punkt 6 und den Punkt 12 (c), soweit sie dem hier Gesagten widersprechen. Unter Linux und macOS ändert sich nichts: `Beenden` schickt SIGHUP, nach bis zu 1 s SIGKILL, das Dienstende ebenso, dann `waitpid`.

1. **`Beenden` (DI12 Punkt 6) unter Windows.** Der Dienst beendet das Kind sofort über den Träger (`Kind::beenden`, `TerminateProcess`; Nachtrag 25.11.2026 im Vertrag `traeger`). Die Frist von 1 s in der Schleife bleibt: Läuft das Kind danach noch, ruft der Dienst `Kind::beenden` noch einmal. Ein Kind kann das Ende unter Windows nicht abfangen oder ignorieren.
2. **Code unter Windows.** Ein so beendetes Kind meldet `Kindende` mit dem Code **129**, wie ein Kind nach SIGHUP unter Unix (128 plus 1). Grund: Die Fälle `di12_beenden_ruhe`, `di12_sende_beenden`, `di12_nummern_erschoepft` und `di12_sitzungen_acht` erwarten nach `Beenden` 129; mit diesem Code gelten sie unter Windows unverändert, und ein Betrachter sieht auf jedem System denselben Code für ein verlangtes Ende. Der Code 137 (SIGKILL nach einem ignorierten SIGHUP) entsteht unter Windows nie.
3. **Dienstende (Abschnitt 2, DI8).** Der Dienst beendet jedes laufende Kind über `Kind::beenden`, wartet wie unter Unix bis zu 1 s auf alle zusammen und sammelt sie dann ein.
4. **Job-Objekt je Sitzung.** (Der Nachtrag 29.11.2026 unten teilt den Job für einen Lauf im Einschluss in zwei Jobs. Er gilt seit der bestandenen Vorprobe dort, 29.11.2026; alt: „Er gilt erst nach der Vorprobe dort; bis dahin gilt dieser Punkt unverändert.“) Jedes Kind (die Sitzung aus `kind` und jede Sitzung aus `Starten`) kommt direkt nach seinem Start in ein eigenes Job-Objekt mit `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`; jeder Prozess, den das Kind danach startet, ist ebenfalls darin. Der Griff des Jobs ist nicht vererbbar. Der Dienst schließt ihn am Ende der Sitzung (Kindende) und am Dienstende; das System beendet dann jeden Prozess, der noch im Job ist. Endet der Dienst auf andere Weise (Absturz, `TerminateProcess`), schließt das System seine Griffe und beendet die Prozesse der Jobs ebenso. Lässt sich der Job nicht anlegen oder ein laufendes Kind nicht aufnehmen, lehnt der Dienst den Start ab (fail closed) und beendet das schon gestartete Kind: Die Sitzung aus `kind` ist ein Startfehler nach DI8 (Exitcode 4, eine Zeile auf stderr, kein Socket, kein Kind); eine Sitzung aus `Starten` wird mit `programm_nicht_startbar` abgelehnt, ihr Ordner `<kennung>` entfernt, Kennung und Rasternummer bleiben frei. Die Start-Kennung des Ereignisses (Nachtrag „Die Start-Kennung ist Pflicht“) gilt danach als abgelehnt, nicht als offen: Eine Wiederholung bekommt dieselbe Ablehnung und startet nichts (Nachtrag 10.12.2026; alt: Die Ablehnung ging nur an den Betrachter, die Start-Kennung blieb offen, und eine Wiederholung bekam nie eine Antwort). Hat das Kind schon geendet, bevor es in den Job kam, läuft die Sitzung ohne Job weiter und meldet ihr Ende wie sonst; ein Prozess, den es vorher gestartet hat, fällt unter Punkt 5. Fälle des Baus (Windows, Prüfbau, `JOB_VERWEIGERN` in `src/sys/windows.rs` lässt das Anlegen des Jobs scheitern): `ohne_job_startet_der_dienst_nicht_und_das_kind_endet` und `ohne_job_lehnt_der_dienst_starten_ab_und_das_kind_endet` (`src/sys/windows.rs`, Modul `dienst_tests`; er verlangt für die Start-Kennung `Abgelehnt` mit `programm_nicht_startbar`, auch nach einer Wiederholung); beide prüfen denselben Start auch ohne den Fehler.
5. **Wettlauf zwischen Start und Job (offen).** Zwischen dem Start des Kindes durch `portable-pty` und seiner Aufnahme in den Job läuft das Kind schon. Ein Prozess, den es in dieser Zeit startet, ist nicht im Job und kann den Dienst überleben. `portable-pty` 0.9.0 startet das Kind nicht angehalten und nimmt keine Job-Liste beim Start an; schließen ließe sich die Lücke nur mit einem eigenen Start des Kindes. **Projektentscheid, 25.11.2026:** Die Lücke wird vor jeder Auslieferung unter Windows geschlossen, über einen Starter. Der Starter ist `wb-dienst` selbst: Er wartet, bis `IsProcessInJob` ihn im Job der Sitzung zeigt, und startet erst dann das Programm. `Meldung` prüft dann, dass die Gegenseite im Job der Sitzung steht, und `Beenden` beendet den Job. Bis dahin bleibt der Punkt offen; es wird nichts gebaut. Welcher Job mit „Job der Sitzung“ gemeint ist, wenn es zwei gibt, legt der Nachtrag 29.11.2026 unten fest (Punkt 5 dort).
6. **Abweichungen, die bleiben.** (a) `di12_beenden` erwartet für ein Kind, das SIGHUP ignoriert, den Code 137; unter Windows meldet es 129 (Punkt 2). (b) `di8_kindende_signal` erwartet 143 (SIGTERM); unter Windows gibt es kein Signal, das Kind endet mit einem Exitcode. Beide Fälle unter `erwartet/` bleiben unverändert; unter Windows sind sie nicht anwendbar.
7. **Ergebnis unter Windows (gemessen am 25.11.2026, Windows 11 26H2 in einer VM, Prüfbau, drei Läufer gleichzeitig), vorher (development) und nachher.** Sichtbarer Satz: 261 und 265 von 275 grün; verdeckter Satz: 228 und 230 von 244; Brücke: 62 und 62 von 62. Nachher grün: `di12_beenden_ruhe`, `di12_sende_beenden`, `di12_nummern_erschoepft`, `di12_sitzungen_acht`. `di12_beenden` scheitert nur am Schritt, der 137 erwartet (Punkt 6 a). Nach der Runde mit development liefen in der VM fünf Zeugen `laufkind` weiter und nach der Brücke mit development ein weiteres `laufkind`; nach den Runden mit diesem Nachtrag keiner. Unter Last rot, allein wiederholt grün: `di12_sende_pid_form`, `di12_sende_links_im_ordner` (Exitcode des Dienstes `0xC0000142`), `di12_sitzungen_acht` und `di3_ablehnung_nur_sender` im verdeckten Satz (Titel des Vorspanns, Punkt 14), `di5_grenze_genau`. Allein wiederholt weiter rot wie vorher: `di5_stumm_nachholen`, `di5_stumm_ein_bild` (Punkt 12 b).

#### 21a Punkt 4, Nachtrag 29.11.2026: Sicherheits-Job beim Plattformdienst, Aufräum-Job beim Dienst

Stand: **Projektentscheid, 29.11.2026 (Entscheid des Orchestrators). Die Vorprobe (Punkt 8) ist am 29.11.2026 bestanden; der Nachtrag gilt.** Nicht gebaut. Die Sätze, die dieser Nachtrag ersetzt, stehen in Punkt 7 als `alt:`. alt: „unter Vorbehalt der Vorprobe (Punkt 8). Nicht gebaut. Bis die Vorprobe gemessen und bestanden ist, gelten Punkt 4 und Punkt 5 oben unverändert“. Grund des Entscheids: Die Grenze eines Laufs liegt bei einem Konto, das die Person nicht ist, und das Aufräumen nach einem Absturz des Dienstes bleibt erhalten. Damit löst der Nachtrag den Widerspruch zwischen Punkt 4 und dem Vertrag `rust/spec/windows-einschluss/README.md`, Abschnitt „Bausteine und Rechte“ (Job-Handle nur beim Plattformdienst; nicht Starter, Agent, Modellweg). In diesem Nachtrag heißt „Dienst“ `wb-dienst` und „Plattformdienst“ der Dienst des Vertrags `windows-einschluss`.

1. **Geltung.** Der Nachtrag gilt für eine Sitzung unter Windows, deren Programm als Agent im Einschluss läuft (Vertrag `windows-einschluss`, Lauf mit `lauf_start`). Für eine Sitzung ohne Einschluss gibt es keinen Sicherheits-Job; dort gilt nur der Aufräum-Job nach Punkt 2.
2. **Zwei Jobs, beide mit `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.**
   - **Sicherheits-Job (innen).** Ihn legt der Plattformdienst mit `lauf_start` an, und nur er hält seinen Griff (ohne `BREAKAWAY_OK`). Er ist die Grenze des Laufs: `peer`, die Erlaubnisse je Lauf und die Zusagen W5, W6 und W10 des Vertrags `windows-einschluss` beziehen sich auf ihn. Der Dienst hält keinen Griff auf ihn und öffnet ihn nicht.
   - **Aufräum-Job (außen).** Ihn legt der Dienst je Sitzung an wie in Punkt 4 (Griff nicht vererbbar, fail closed beim Anlegen und Aufnehmen, dieselben Fälle des Baus). Er ist keine Sicherheitsgrenze. Er sorgt nur dafür, dass kein Prozess der Sitzung den Dienst überlebt.
   - **Verschachtelt.** Der Sicherheits-Job ist ein Kind des Aufräum-Jobs: Der Agent liegt schon im Aufräum-Job, wenn der Plattformdienst ihn dem Sicherheits-Job zuweist (hergeleitet aus der Beschreibung verschachtelter Jobs unter Windows, nicht gemessen).
3. **Reihenfolge der Aufnahme.**
   1. `portable-pty` startet den Starter aus Punkt 5 in der Pseudokonsole.
   2. Der Dienst nimmt den Starter in den Aufräum-Job auf (`Kind::prozess_griff`, Vertrag `traeger`).
   3. Der Starter wartet, bis `IsProcessInJob` ihn im Aufräum-Job zeigt. Ohne diese Antwort startet er nie ein Programm (fail closed).
   4. Der Agent entsteht angehalten (`CREATE_SUSPENDED`, Vertrag `windows-einschluss`, Schritt 8a). Er erbt den Aufräum-Job vom ersten Augenblick an.
   5. `lauf_start` an den Plattformdienst: Er legt den Sicherheits-Job an und weist ihm den angehaltenen Agenten zu. Erst nach `{"ok":true}` läuft der Agent weiter (`ResumeThread`, Schritt 8b dort). Sonst wird der Agent beendet, bevor er läuft, und der Lauf endet mit dem Fehler des Einschlusses.
   6. Der Starter wartet auf das Ende des Agenten und gibt dessen Exitcode als eigenen zurück (Schritt 8c dort).
   Für die Sitzung aus `kind` führt der Starter aus Punkt 5 die Schritte 4 bis 6 selbst aus. Für die Sitzung aus `Starten` startet der Starter das Programm „Lauf starten“, und dieses startet für die Schritte 4 bis 6 einen zweiten Starter in der Form `geerbt` (Nachtrag 30.11.2026 unten). Die Reihenfolge gilt in beiden Fällen, denn jeder Prozess nach Schritt 3 liegt im Aufräum-Job. alt: „Ob der Starter aus Punkt 5 die Schritte 4 bis 6 selbst ausführt oder dafür das Programm „Lauf starten“ des Vertrags `windows-einschluss` startet, legt dieser Nachtrag nicht fest.“
4. **Ende der Sitzung, `Beenden`, Dienstende.** Der Dienst schließt den Aufräum-Job am Kindende und am Dienstende wie in Punkt 4. `Beenden` beendet den Aufräum-Job; der Code nach `Beenden` bleibt 129 (Punkt 2). Mit dem Aufräum-Job enden hergeleitet auch alle Prozesse im Sicherheits-Job. Einen geleerten Sicherheits-Job räumt der Plattformdienst ab, auch ohne `lauf_ende` (Vertrag `windows-einschluss`, Steuer-Pipe).
5. **`Job der Sitzung` in Punkt 5.** Gemeint ist der Aufräum-Job. Der Starter wartet auf ihn, und `Meldung` prüft, dass die Gegenseite in ihm steht; den Griff dafür hält nur der Dienst. Die Trennung zweier Läufe derselben AppContainer-SID trägt der Sicherheits-Job beim Plattformdienst, nicht dieser Vergleich.
6. **Absturz.**
   - **Des Dienstes** (Absturz, `TerminateProcess`): Das System schließt seine Griffe. Der Aufräum-Job endet, und mit ihm hergeleitet jeder Prozess darin, auch der Agent und seine Kinder im Sicherheits-Job. Der Plattformdienst findet den Sicherheits-Job leer und räumt ihn und die Erlaubnisse des Laufs ab. Stürzt der Dienst vor Schritt 5 ab, endet der angehaltene Agent mit dem Aufräum-Job, ohne gelaufen zu sein.
   - **Des Plattformdienstes:** Das System schließt seinen Griff. Der Sicherheits-Job endet, und mit ihm der Agent und jeder Prozess darin (Zusage W5 des Vertrags `windows-einschluss`, dort für einen einzelnen Job gemessen, verschachtelt nicht gemessen). Der Starter liegt nicht im Sicherheits-Job und lebt weiter. Er sieht das Ende des Agenten und endet selbst; der Aufräum-Job schließt am Kindende. Der Agent trägt dann den Exitcode 0 (gemessen in der Vorprobe, Punkt 8: 20 von 20 Läufen dieses Falls); darum meldet die Sitzung kein normales Ende, sondern `beendet_einschluss` nach Punkt 9. alt: „die Sitzung meldet `Kindende` wie sonst […] Welchen Exitcode der Agent dann trägt, ist nicht gemessen.“ Scheitert `lauf_start`, weil der Plattformdienst fehlt, läuft der Agent nie (Schritt 5).
7. **Geänderte Sätze (gelten seit der Vorprobe, 29.11.2026; alt: „gelten erst nach der Vorprobe“).**
   - Punkt 4, alt: Der Job des Dienstes je Sitzung ist der einzige Job, und das Kind des Trägers liegt direkt darin. Neu: Für einen Lauf im Einschluss gibt es zwei Jobs nach Punkt 2; das Kind des Trägers ist der Starter, der Job des Dienstes ist der Aufräum-Job.
   - Punkt 5, alt: „Job der Sitzung“ für den einen Job, und `Beenden` beendet „den Job“. Neu: Punkt 5 dieses Nachtrags; `Beenden` beendet den Aufräum-Job (Punkt 4 dieses Nachtrags).
   - Keine Erwartungsdatei unter `erwartet/` ändert sich. Die Fälle des Baus aus Punkt 4 gelten für den Aufräum-Job weiter.
8. **Vorbehalt: Vorprobe.** Der Nachtrag gilt erst, wenn eine Vorprobe in der Windows-VM ihn bestätigt hat. Aufbau: Ein Programm im AppContainer, vom Starter in einer Pseudokonsole gestartet, läuft in verschachtelten Jobs (Aufräum-Job außen, Sicherheits-Job innen, beide `KILL_ON_JOB_CLOSE`). Gemessen werden die Ausgabe am Träger, `Kindende` und das Ende aller Enkel, nach dem Ende jedes der beiden Jobs. Bestätigt die Vorprobe den Aufbau nicht, gilt Punkt 4 weiter, und die Frage, wer den Job hält, braucht einen neuen Projektentscheid. Neue Fälle des Baus entstehen erst mit der Vorprobe aus dem, was sie misst.
   **Ergebnis (gemessen am 29.11.2026, Windows 11 Build 26300 in einer VM, 100 Läufe, 50 allein und 50 unter Last, je 10 Läufe je Modus):** Die Vorprobe bestätigt den Aufbau in allen acht gemessenen Größen; kein Prozess überlebte das Ende eines der beiden Jobs. Endet der Sicherheits-Job durch das Ende des Plattformdienstes, tragen Agent und Starter den Exitcode 0 (20 von 20 Läufen; Folge: Punkt 9). **Grenze der Probe (offen):** Alle Rollen liefen unter einem Konto, und die Zuweisung zum Sicherheits-Job lief über einen benannten Job, nicht über die Steuer-Pipe. Gemessen wird das mit getrennten Konten, sobald der Plattformdienst unter eigenem Konto läuft.
9. **Ende durch das Schließen des Sicherheits-Jobs (Entscheid des Orchestrators, 29.11.2026).** Ein Lauf, den das Schließen des Sicherheits-Jobs beendet hat, erscheint nie als normales Ende mit 0. Grund: Gemessen trägt der Agent dann den Exitcode 0 (Punkt 8); ein abgebrochener Lauf sähe sonst aus wie ein gelungener.
   - **Prüfung beim Ende des Agenten.** Der Starter (Punkt 5, `wb-dienst` selbst) fragt nach dem Ende des Agenten und vor `lauf_ende` den Plattformdienst mit `lauf_zustand` (Vertrag `windows-einschluss`, Steuer-Pipe). Nur die Antwort `{"ok":true,"zustand":"leer"}` ist ein normales Ende: Der Sicherheits-Job war bis zum Ende des Agenten offen und hat sich geleert, weil seine Prozesse von selbst endeten. Dann gibt der Starter den Exitcode des Agenten zurück. Jede andere Lage ist ein Abbruch durch den Einschluss, und der Starter endet mit dem festen Code **125**: Die Pipe lässt sich nicht öffnen oder antwortet nicht in ihrer Lesefrist (der Plattformdienst lebt nicht mehr), die Antwort ist `zustand` `geschlossen` oder `offen`, ein Fehler (etwa `dienst.sitzung_unbekannt`) oder hat eine andere Form. Unklar ist ein Abbruch (fail closed). Danach schickt der Starter `lauf_ende` wie bisher (Schritt 8c dort); dessen Antwort ändert den Code nicht mehr.
   - **Meldung des Dienstes.** Endet der Starter eines Laufs im Einschluss (Punkt 1) mit 125, endet die Sitzung mit `code` 125 und `grund` `beendet_einschluss`: in `Kindende`, in der Sitzungsliste (DI12 Punkt 5) und in `Zustand`, wie bei einer gültigen Zeile von `lauf` (Abschnitt 18). Eine gültige Zeile von `lauf` geht dem nicht vor, denn `lauf` sieht das Schließen des Jobs nicht. Ohne Einschluss hat der Code 125 keine eigene Bedeutung, und die Sitzung meldet ihn ohne `grund`.
   - **Wahl von 125:** außerhalb der Codes von „Lauf starten“ (64 bis 78), unter den Codes nach einem Signal (128 und mehr) und nicht 126 oder 127 (Programm nicht ausführbar oder nicht gefunden).
   - **Fälle des Baus** (Windows, Prüfbau, in der VM gemessen): Der Plattformdienst endet während des Laufs → `code` 125, `grund` `beendet_einschluss`; der Plattformdienst schließt den Sicherheits-Job selbst → ebenso; der Agent endet von selbst mit 0 → `code` 0 ohne `grund`; der Agent endet von selbst mit 3 → `code` 3 ohne `grund`. Gegenprobe: Eine Fassung ohne die Prüfung meldet in den ersten beiden Fällen `code` 0.
   - Stand: Projektentscheid, nicht gebaut. Das Gegenstück beim Plattformdienst (`lauf_zustand`, das Ende je Lauf bis `lauf_ende`) steht im Vertrag `windows-einschluss`, Abschnitt „Steuer-Pipe des Plattformdienstes“.

#### 21a Punkte 5 und 9, Nachtrag 29.11.2026: Starter gebaut

Stand: **gebaut 29.11.2026** für die Sitzung aus `kind`. Dieser Nachtrag ersetzt in Punkt 5 den Satz „Bis dahin bleibt der Punkt offen; es wird nichts gebaut.“ und in Punkt 9 den Satz „Stand: Projektentscheid, nicht gebaut.“, soweit es um die Sitzung aus `kind` geht. Unter Linux und macOS ändert sich nichts außer Punkt 7 dieses Nachtrags. Aller Windows-Code steht in `src/sys/windows.rs` (Abschnitt 21 Punkt 17); außerhalb stehen nur die kurzen Formen von `tests/sys_regel.rs`.

1. **Feste Form des Starters.** `portable-pty` startet unter Windows jedes Kind des Dienstes als `<wb-dienst> --starter <pid des Dienstes> [--einschluss <appcontainer> <ordner> <sitzung> <ports>] -- <programm> <argumente…>`. `<ports>` sind die Sitzungsports, durch `,` getrennt. Der Dienst baut die Form (`kind_argv`), der Starter nimmt nur sie an. Jede andere Form endet mit Exit 64 und der Zeile `wb-dienst: Starter: Aufruf`. Der Starter ruft wie jedes Programm von `wb-dienst` zuerst `SetDefaultDllDirectories` (Abschnitt 21e).
2. **Warten auf den Aufräum-Job.** Der Starter wartet höchstens 10 s, bis sein innerster Job ein Aufräum-Job des Dienstes ist: `IsProcessInJob` ist wahr, der Job hat `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, seine Prozessliste nennt den Starter und nicht den Dienst. Die Prozessliste zählt nur ganz (Nachtrag 29.11.2026, Review): Nennt sie weniger Kennungen als zugewiesene Prozesse (`NumberOfProcessIdsInList` kleiner als `NumberOfAssignedProcesses`, das dokumentierte Zeichen einer verkürzten Liste) oder scheitert die Abfrage mit `ERROR_MORE_DATA` (beobachtet, nicht dokumentiert), vergrößert der Starter den Puffer und fragt erneut, höchstens bis 262144 Einträge. Darüber gilt der Job nicht als Aufräum-Job, und der Starter wartet weiter bis zu seiner Frist (124). Ein Ausschnitt der Liste wird nie geprüft. Der Dienst tritt nie in den Job einer Sitzung ein; ein Job, den der Starter vom Dienst geerbt hat, enthält den Dienst und zählt darum nicht. Ohne diese Antwort endet der Starter mit dem festen Code **124** und der Zeile `wb-dienst: Starter: kein Job`; das Programm entsteht nie (fail closed).
3. **Programm.** Der Starter erzeugt das Programm angehalten (`CREATE_SUSPENDED`), ohne vererbte Griffe, mit seiner eigenen Umgebung und seinem Arbeitsordner (genau `kind.env` und `kind.cwd`) und an seiner Pseudokonsole. `portable-pty` startet den Starter mit ungültigen Standardgriffen; das Programm erreicht seine Konsole trotzdem, Ausgabe und Eingabe (gemessen: Fall `Eingabe`, und ein Mutant, der `CONIN$`/`CONOUT$` nicht zu Standardgriffen machte, bestand alle Fälle). Darum setzt der Starter keine Standardgriffe. In der Befehlszeile steht das Programm mit `\` statt `/`: `cmd.exe` beendet den Programmnamen an einem `/` und liest den Rest als Schalter (gemessen: `/Windows/System32/cmd.exe /k rem x` gibt „The syntax of the command is incorrect.“). Die Argumente quotiert der Starter wie `portable-pty` 0.9.0. Das Programm erbt den Aufräum-Job vom ersten Augenblick an. Ohne Einschluss setzt der Starter es sofort fort, wartet auf sein Ende und endet mit dessen Exitcode (alle 32 Bit). Scheitert `CreateProcessW`, endet er mit **127** und der Zeile `wb-dienst: Starter: Programm nicht startbar`. Scheitert das Fortsetzen (`ResumeThread` gibt `(DWORD) -1`), lief das Programm nie: Der Starter beendet es und endet ebenso mit **127** und derselben Zeile (Nachtrag 29.11.2026, Review H1); im Einschluss schickt er vorher `lauf_ende` (Punkt 8). Beendet der Starter ein Programm (`TerminateProcess`), wartet er auf dessen Ende höchstens 5 s, nie unbegrenzt; scheitert das Beenden oder endet das Programm in dieser Zeit nicht, endet der Starter trotzdem mit seinem Code, und das Programm endet mit dem Aufräum-Job (Punkt 5). Ein Konsolenereignis (Strg+C bei verarbeiteter Eingabe) fängt der Starter ab und läuft weiter; das Programm entscheidet selbst.
4. **`Meldung`.** Die Gegenseite des Meldekanals ist gut, wenn ihr Prozess der Starter ist oder in den Aufräum-Job der Sitzung kam. Der Dienst liest dafür die Nachrichten `JOB_OBJECT_MSG_NEW_PROCESS` des Abschlussports des Jobs. Eine pid bleibt nach dem Ende ihres Prozesses in der Liste, damit eine Zeile, die `lauf` kurz vor seinem Ende schreibt, nicht verloren geht (Abschnitt 18 Punkt 5).
5. **`Beenden`, Kindende, Dienstende.** `Beenden` beendet den Starter über den Träger (Code 129). Sobald der Griff des Starters signalisiert ist, beendet der Dienst den Aufräum-Job (`TerminateJobObject`, `jobs_nach_starterende`); am Kindende und am Dienstende schließt er ihn wie bisher. Grund: Unter ConPTY meldet der Träger `Kindende` erst, wenn die Ausgabe endet, und ein Programm, das noch an der Konsole hängt, hielt sie offen (gemessen: unter Last endete eine Sitzung nach `Beenden` nicht binnen 30 s). Damit beendet `Beenden` den Aufräum-Job (Nachtrag zu Punkt 4, dort Punkt 4). Der Starter endet mit `TerminateProcess` auf sich selbst statt mit `ExitProcess`: `GetExitCodeProcess` liefert den Code schon während `ExitProcess`, und ein Schließen der Pseudokonsole in diesem Fenster ersetzte den Code (gemessen: `0xC000013A` statt 125 in 2 von etwa 100 Läufen im Einschluss).
6. **Einschluss in der Startdatei.** `kind.einschluss` ist ein Objekt mit genau `appcontainer` (`wb.` und 32 kleine Hexzeichen), `ordner` (64 kleine Hexzeichen) und `ports` (1 bis 4 verschiedene Ganzzahlen von 1 bis 65535). Die Kennung des Laufs ist die Kennung der Sitzung. Jede andere Form ist `Startdatei ungueltig: kind.einschluss` (Code 2).
7. **Unter Linux und macOS** ist eine gültige `kind.einschluss` `Startdatei ungueltig: kind.einschluss nur unter Windows` (Code 2): Ein verlangter Einschluss wird dort nie still ausgelassen.
8. **Lauf im Einschluss (Punkt 3 Schritte 4 bis 6).**
   - Der Starter bildet die SID des AppContainers aus dem Namen. Er erzeugt den Agenten angehalten mit `SECURITY_CAPABILITIES` ohne Fähigkeiten. Die Sicherheitsbeschreibung des Prozesses erlaubt der Person, `SYSTEM` und dem AppContainer alles und dem Plattformdienst (`NT SERVICE\wb-plattform`) nur `0x101` (Vertrag `windows-einschluss`, Schritt 8a). **Nachtrag 01.12.2026:** alt; es gelten dem AppContainer nichts (Abschnitt 21f Punkt 1) und dem Plattformdienst `0x1101` (Nachtrag 30.11.2026 unten, Punkt 1). Lässt sich das Konto des Plattformdienstes nicht auflösen oder der Agent nicht erzeugen, endet der Starter mit **69** und der Zeile `lauf.einschluss_fehlt: Einschluss nicht verfuegbar`.
   - **Nachtrag 01.12.2026 (Entscheid des Orchestrators, 01.12.2026): Vorgabe-Zugriffsliste des Agenten-Tokens.** Vor `lauf_start` setzt der Starter die Vorgabe-Zugriffsliste des Tokens des angehaltenen Agenten (`SetTokenInformation`, `TokenDefaultDacl`): die bisherige Vorgabe plus genau ein Eintrag `0x1000` für die Dienst-SID des Plattformdienstes. Die Maske ist genau `0x1000`; nie ein `GENERIC_*`-Recht und nie eine Maske, die auf Prozessen ein Speicherrecht ergibt (`0x8`, `0x10`, `0x20`) oder auf Fäden mehr als `0x1000`. Der Starter liest die Liste zurück; sie muss genau diesen einen Eintrag für die Dienst-SID tragen (`vorgabe_gut`). Hat der Token keine Vorgabe, scheitert ein Aufruf oder fehlt der Eintrag, beendet der Starter den Agenten und endet mit 69 und `lauf.einschluss_fehlt: Einschluss nicht verfuegbar` (fail closed). Grund: Kinder und Enkel des Agenten bekommen ihre Zugriffsliste aus dieser Vorgabe (Person, `SYSTEM`, Logon-SID, AppContainer-SID), ohne Dienst-SID; `peer` konnte sie nicht öffnen und lehnte jede Modellverbindung eines Kindes ab (gemessen in der Windows-VM, 01.12.2026). Prüfbau-Schalter `ohne_vorgabe_dacl` (Gegenprobe); Fall des Baus `die_vorgabe_des_agenten_traegt_den_dienst` mit der Gegenprobe `vorgabe_dacl_ohne_dienst`. Messstand und Wirkung je Objektart: Vertrag `windows-einschluss`, Nachtrag 01.12.2026 „Funde der Prüfrunde“, Punkt 4.
   - **Nachtrag 01.12.2026 (Entscheid des Orchestrators, 01.12.2026): Token des Agenten verengt.** Nach der Vorgabe-Zugriffsliste setzt der Starter den Eintrag der AppContainer-SID im Token des Agenten auf genau `TOKEN_QUERY | TOKEN_QUERY_SOURCE | READ_CONTROL` und liest ihn zurück, sonst 69 (Abschnitt 21f Punkt 4). Damit entfernt der Agent den Eintrag der Vorgabe nicht mehr (gemessen in der Windows-VM, 01.12.2026).
   - Dann `lauf_start` mit `ordner`, `sitzung`, `pid` und `ports`. Nur genau `{"ok":true}` setzt den Agenten fort. Jede andere Antwort, keine Antwort und eine fehlende Pipe beenden den Agenten, bevor er läuft, und der Starter endet mit 69 und derselben Zeile.
   - Jede Anfrage an die Steuer-Pipe ist eine neue Verbindung mit `SECURITY_IDENTIFICATION`. Die Pipe muss dem Konto des Plattformdienstes gehören (Besitzer der Instanz, A115), sonst gilt sie als fehlend. Der Starter schickt eine Zeile und wartet höchstens 3 s auf eine Zeile von höchstens 4096 Byte, nach deren LF nichts mehr kommt.
   - **Nachtrag 01.12.2026 (Entscheid des Orchestrators, 01.12.2026): Leserecht des Plattformdienstes nur bis zur Antwort.** Die Sicherheitsbeschreibung des angehaltenen Agenten erlaubt dem Plattformdienst bis zur Antwort auf `lauf_start` `0x1111` (zusätzlich `PROCESS_VM_READ`, für das Feld `PEB.Ldr` der Stufe 12, Vertrag `windows-einschluss`). alt: `0x1101`. Nach `{"ok":true}` und vor dem Fortsetzen setzt der Starter die Liste ganz und geschützt auf `0x1101` für den Dienst und liest sie zurück. Scheitert das, beendet er den Agenten, schickt `lauf_ende` und endet mit **123** und der Zeile `wb-dienst: Starter: Leserecht des Dienstes nicht entzogen`; der Agent lief nie (fail closed). Wahl von 123: neben 124 und 125, außerhalb der Codes von „Lauf starten“ (64 bis 78), nicht 126 oder 127. Prüfbau-Schalter `entzug_scheitert`; Fall `aufruf-entzug-scheitert`.
   - Scheitert nach `{"ok":true}` das Fortsetzen des Agenten, beendet der Starter ihn, schickt `lauf_ende` und endet mit 127 und der Zeile `wb-dienst: Starter: Programm nicht startbar` (Punkt 3); der Agent lief nie.
   - Nach dem Ende des Agenten folgt `lauf_zustand`. Nur genau `{"ok":true,"zustand":"leer"}` lässt den Exitcode des Agenten stehen, sonst endet der Starter mit 125 (Punkt 9). Danach folgt `lauf_ende`; dessen Antwort ändert nichts.
9. **Meldung des Dienstes (Punkt 9).** Endet der Starter einer Sitzung mit `kind.einschluss` mit 125, endet die Sitzung mit `code` 125 und `grund` `beendet_einschluss`, auch nach einer gültigen Zeile von `lauf`. Ohne Einschluss bleibt 125 ein gewöhnlicher Code ohne `grund`.
10. **Prüfbau.** Nur mit dem Feature `pruefbau` liest der Starter `WB_PRUEF_STEUER_PIPE` (eine andere Pipe, die dem eigenen Konto gehört; der Plattformdienst ist dann das eigene Konto) und `WB_PRUEF_STARTER` mit den Gegenproben `ohne_pruefung`, `fortsetzen_vor_ok` und `ohne_jobwarten` und dem Schalter `ohne_beschreibung`, dazu den Schaltern `fortsetzen_scheitert` und `beenden_scheitert` (`ResumeThread` bzw. `TerminateProcess` bekommen keinen Griff und scheitern echt) (der Agent bekommt die Sicherheitsbeschreibung seines Tokens; nur zur Diagnose). `JOB_VERZOEGERN` verzögert die Aufnahme in den Aufräum-Job um 500 ms, damit ein Starter, der nicht wartet, sichtbar wird. Der Prüfbau schreibt dazu je Schritt des Einschlusses eine Zeile `wb-dienst: Starter: <schritt>: <ergebnis>` auf stderr (in die Pseudokonsole). Der ausgelieferte Bau kennt keinen dieser Schalter und schreibt keine dieser Zeilen.
11. **Fälle des Baus** (Windows, Prüfbau, `src/sys/windows.rs`, Modul `dienst_tests`, Test `die_faelle_des_starters_im_einschluss_und_ohne`). Eine Attrappe des Plattformdienstes im Testcode bedient eine eigene Named Pipe mit `lauf_start`, `lauf_zustand` und `lauf_ende` nach dem Vertrag `windows-einschluss` (Schalter: Pipe fehlt, antwortet nicht, `lauf_start` scheitert, `zustand` `offen` oder `geschlossen`, Fehler `dienst.sitzung_unbekannt`). Agent und Zeugen sind `cmd.exe` aus `System32`; ein Zeuge läuft in einer eigenen Konsole. Erwartet: Plattformdienst endet → 125 `beendet_einschluss`; er schließt den Sicherheits-Job selbst → ebenso; Agent endet mit 0 → 0 ohne `grund`; mit 3 → 3 ohne `grund`; `Beenden` → 129; ein Enkel aus den ersten Millisekunden endet mit dem Aufräum-Job, mit und ohne Einschluss (im Einschluss ist der Sicherheits-Job dann `offen` → 125); `lauf_start` scheitert, die Pipe fehlt oder antwortet nicht → 69, und der Agent läuft nie; `offen`, `geschlossen` und ein Fehler nach einem Ende mit 0 → 125; ohne Einschluss liest das Programm `cmd /k` die Zeile `exit 4`, die der Test eintippt → 4 (Fall `Eingabe`, Nachtrag 29.11.2026). Das Fortsetzen scheitert, ohne und mit Einschluss → 127, das Programm lief nie, im Einschluss folgen auf `lauf_start` nur `lauf_ende`; `lauf_start` und das Beenden scheitern → 69 binnen der Frist des Beendens, der angehaltene Agent endet mit dem Aufräum-Job (Fälle `FortsetzenScheitert`, `FortsetzenScheitertImEinschluss`, `BeendenScheitert`, Review H1). Nach jedem Lauf lebt kein Prozess mit der Marke des Laufs.
12. **Messung (29.11.2026, Windows 11 Build 26300 in einer VM, Konto mit Administratorrechten über ssh, Prüfbau `x86_64-pc-windows-gnu`).** Alle Rollen liefen unter einem Konto; die Attrappe ersetzt den Plattformdienst.
    - Fälle: die 13 Fälle aus Punkt 11 (ohne `Eingabe`) je einmal grün, dazu die zwei Fälle aus 21a Punkt 4 (jetzt mit Starter) und die Einheitstests des Moduls, 10 von 10 Tests grün, auch ohne `--test-threads=1` (die Tests mit Kindern halten eine gemeinsame Sperre, höchstens drei Kinder zugleich).
    - Abnahme mit Zeugen auf dem Endstand: 50 Läufe allein (90 s) und 50 Läufe neben vier Rechenprozessen auf vier Kernen (82 s), je zehn Läufe der fünf Fälle mit Zeugen. Kein Prozess der Marke und kein Prozess des Sicherheits-Jobs überlebte einen Lauf. Ein Zeuge musste in keinem Lauf neu angestoßen werden.
    - Gegenproben, je einzeln rot, die Kontrolle ohne Schalter grün: `ohne_pruefung` im Fall „Plattformdienst endet“ gibt `code` 0 statt 125 (`left: (Some(0), None)`, `right: (Some(125), Some("beendet_einschluss"))`), ebenso im Fall „schließt den Job selbst“; `fortsetzen_vor_ok` im Fall „`lauf_start` scheitert“ zeigt `LAEUFT` auf dem Schirm („the agent never ran“); `ohne_jobwarten` lässt den Zeugen mit eigener Konsole überleben (ein `cmd.exe` mit der Marke nach dem Lauf).
    - Befunde des Baus: ConPTY lässt den Starter erst laufen, wenn der Träger `ESC[6n` beantwortet hat; ein Test muss den Dienst darum treiben, bevor er Prozesse zählt. `CreateProcessW` mit AppContainer endet ohne `USERPROFILE`, `LOCALAPPDATA` und verwandte Variablen in `kind.env` mit Fehler 203 (`ERROR_ENVVAR_NOT_FOUND`). Ein Kind, das `cmd /c` im AppContainer direkt startet, endet mit „Access is denied.“, auch ohne die Sicherheitsbeschreibung aus Punkt 8 (Prüfbau-Schalter `ohne_beschreibung`); eines aus `start /b` entsteht, in einem von 41 Läufen aber nicht (der Fall gibt die Zeile dann noch einmal ein); ein neues Konsolenfenster (`start /min`) entsteht im AppContainer nicht. Die Befehlszeile eines Prozesses im AppContainer liest `Get-CimInstance` nicht; die Fälle zählen Agent und Zeugen darum im Sicherheits-Job.
    - Außenfälle des Dienstes (Paket aus `rust/spec/dienst/windows/` vom Stand vor dem Bau, drei Läufer gleichzeitig): vorher (Prüfbau von `development` ohne Starter) 304 grün, 24 rot, 4 nicht anwendbar von 332; nachher (Endstand) 309 grün, 19 rot, 4 nicht anwendbar. Kein Fall, der vorher grün war, ist nachher rot. In einem Lauf eines Zwischenstands war `die5_liste_einmal` unter drei Läufern rot (Ende des Dienstes `kill` statt 0); einzeln war der Fall vorher und nachher je 5 von 5 grün.
13. **Offen.** (a) Eine Sitzung aus `Starten` hat noch keinen Einschluss: Ordner-Schlüssel und Sitzungsports eines Laufs braucht die Start-Struktur, und das AppContainer-Profil legt „Lauf starten“ an (Vertrag `windows-einschluss`, Schritte 6d und 7b). (b) Der Agent bekommt `kind.env`; die feste Umgebung des Agenten nach dem Vertrag `windows-einschluss` setzt der Starter nicht. (c) Den Besitzer der Pipe des echten Plattformdienstes und die Rechte `0x101` unter getrenntem Konto misst erst ein Plattformdienst unter eigenem Konto. (d) Die Mutanten von `src/sys/windows.rs` (Abschnitt 21 Punkt 16): erledigt durch Punkt 14. alt: „laufen noch nicht: In der VM ist keine Rust-Werkzeugkette, und eine Installation dort ist nicht freigegeben.“ (e) Warum `cmd /c` im AppContainer ein Kind nicht starten darf, ist nicht getrennt; es betrifft das Programm im Einschluss, nicht den Starter.
    Offene Punkte aus dem Sicherheits-Review (Nachtrag 29.11.2026), vor Stufe 2 zu klären:
    - (f) **Wiederverwendung einer pid (Punkt 4).** **Nachtrag 01.12.2026:** geschlossen durch Abschnitt 21f Punkt 2; der Rest dieses Punkts ist alt. Eine pid aus `JOB_OBJECT_MSG_NEW_PROCESS` bleibt nach dem Ende ihres Prozesses gute Gegenseite von `Meldung`, und der Dienst hält keinen Griff auf diese Prozesse. Die Seite `JOBOBJECT_ASSOCIATE_COMPLETION_PORT` sagt unter „Remarks“: „Note that for messages that return a process identifier, you cannot guarantee that this process is still active or that the identifier has not been recycled (assigned to a new process after termination) unless you maintain an open handle to the process.“ Ein Prozess, der eine wiederverwendete pid erhält, kann damit Zeilen von `lauf` für die Sitzung schreiben, sofern er unter dem eigenen Konto läuft: Der Socket lässt nur dieses Konto zu. Nicht gemessen. Dieselbe Seite sagt, die Zustellung der Nachrichten sei nicht zugesagt („their delivery to the completion port is not guaranteed“); eine verlorene Nachricht weist eine berechtigte Meldung ab (fail closed).
    - (g) **Was die Startdatei bestimmt (Punkt 8).** Die Umgebung des Agenten ist `kind.env` (Punkt (b)). Ebenso kommen `appcontainer`, `ordner`, `ports` und `sitzung` von `lauf_start` aus der Startdatei. Welchen Ordnerschlüssel und welche Ports der Plattformdienst für den Lauf öffnet, wählt also, wer die Startdatei schreibt. `sitzung` ist `anfang.sitzungen[0].id` und in der Startdatei auf keine Form eingeschränkt. Ob eine fremde Kennung an der Steuer-Pipe etwas bewirkt, entscheidet allein der Plattformdienst.
    - (h) **125 ist mehrdeutig (Punkt 9).** Endet der Agent selbst mit 125, meldet der Dienst `beendet_einschluss`: Der Rohcode des Trägers unterscheidet 125 des Agenten nicht von 125 des Starters. Dasselbe gilt für die festen Codes 64, 69, 124 und 127, wenn das Programm selbst mit ihnen endet.
    - (i) **`GA` für den AppContainer auf dem Agentenprozess (Punkt 8).** Die Beschreibung gibt dem AppContainer vollen Zugriff auf den Prozess des Agenten. Der Agent braucht ihn für sich selbst nicht (ein Prozess erreicht sich über `GetCurrentProcess`), und zwei Läufe unter derselben AppContainer-SID hätten damit vollen Zugriff aufeinander. Heute hat jeder Lauf den Namen aus seiner Startdatei; dass zwei Läufe einen Namen teilen, schließt nichts in diesem Crate aus. Vor Stufe 2 ist die Maske zu begründen oder zu verengen und dann zu messen.
    - (j) **Eine Sitzung aus `Starten` trägt keinen `kind.einschluss` und braucht keinen (Projektentscheid 30.11.2026).** Ihr Kind ist der Starter nach Vertrag 1, der unter Windows Ordner-Schlüssel, AppContainer und Sitzungsports selbst bildet und `lauf_start` selbst schickt (Vertrag `windows-einschluss`, Schritte 6a bis 8c). Der Dienst startet ihn ohne `--einschluss`. Zugesichert ist der Einschluss der Sitzung aus `Starten` durch den Starter: Ohne Einschluss startet er keinen Agenten: Unter Windows endet er heute vor Schritt 0 mit Exit 2 (der Crate `lauf` ist dort leer), nach dem Bau des Wegs unter Windows in Schritt 6 mit 69 `lauf.einschluss_fehlt`; unter macOS endet er in Schritt 6 mit 69 (Berichtigung 30.11.2026; alt: „Er endet ohne Einschluss mit 69 `lauf.einschluss_fehlt` und startet keinen Agenten.“). Der Dienst prüft nicht, dass `lauf.programm` dieser Starter ist; die Startdatei gehört dem Betreiber (unter Linux schreibt das Paket den Starter des Pakets ein, unter Windows gibt es noch keinen Weg, der eine Startdatei schreibt). Die Zusage hängt darum am Schreibschutz der Startdatei: Nur ein Administrator (unter Windows auch `SYSTEM`, unter Linux root) darf sie schreiben, und der Installer trägt `lauf.programm` fest auf den installierten Starter ein. Wer die Startdatei schreiben kann, könnte auch den Starter ersetzen; eine Prüfung „nur der Starter des Pakets“ im Dienst brächte darum keinen Schutz und entfällt (Projektentscheid 30.11.2026). Heute prüft der Dienst weder unter Linux noch unter Windows, wer die Startdatei schreiben kann (`startdatei::lesen` liest sie nur); das ist ein offener Punkt des Wegs unter Windows. alt: „Eine Sitzung aus `Starten` läuft ohne Einschluss (Punkt (a)). Eine Startdatei darf `lauf` und `kind.einschluss` zugleich tragen. „Die Startdatei verlangt einen Einschluss“ heißt darum nicht, dass jede Sitzung dieser Startdatei einen hat: Zugesichert ist er nur für die Sitzung aus `kind`, und im Datenmodell ist der Unterschied nicht sichtbar.“
    - (k) **`lauf_zustand` gleich nach dem Ende des Agenten.** Der Starter fragt `lauf_zustand`, sobald der Griff des Agenten signalisiert ist. In der Attrappe zählte der Sicherheits-Job dann noch einen aktiven Prozess (`ActiveProcesses` von `JobObjectBasicAccountingInformation`): Ein Agent, der selbst mit 0 oder 3 geendet hatte, ergab in 3 von etwa 85 Läufen `offen` und damit 125. Die Attrappe fragt darum bis zu 1 s erneut. Der echte Plattformdienst muss „leer“ ebenso nach dem Ende des letzten Prozesses feststellen und nicht nach einem einzelnen Blick auf den Zähler; sonst endet ein gewöhnlicher Lauf gelegentlich mit 125 (fail closed, aber falsch gemeldet). **Nachtrag 17.12.2026 (Entscheid des Orchestrators, 17.12.2026):** Die Wartezeit von 1 s des Plattformdienstes läuft nach der Uhr ab dem Beginn der Frage, unter Windows wie unter Unix, nicht nach der Zahl der Schritte; die Frage endet nach höchstens 1 s Wartezeit, auch wenn einzelne Schritte länger dauern als vorgesehen, und antwortet mit dem Zustand, den der Lauf dann hat.
14. **Mutanten und gewöhnliches Konto (Nachtrag 29.11.2026).**
    - **Weg.** In der VM ist keine Rust-Werkzeugkette. Jeder Mutant entsteht darum unter Linux als Querbau `x86_64-pc-windows-gnu` (Profil `dev`, Prüfbau, das Testprogramm der lib und `wb-dienst.exe`); die VM fährt nur die Testprogramme, je Mutant die Filter `sys::windows` und `startdatei::` mit einer Frist von 240 s, zwei Mutanten zugleich. Mutanten von Code, der Prozesse beendet oder Jobs schließt, laufen nur dort. Die Liste kommt aus `cargo mutants --list` und ist auf die neuen und geänderten Zeilen des Starters begrenzt: die Funktionen in `src/sys/windows.rs` ohne Testcode und ohne Code nur des Prüfbaus, dazu die kurzen Formen in `dienst.rs`, `sitzung.rs` und `startdatei.rs`.
    - **Erster Lauf:** 190 Mutanten (169 in `src/sys/windows.rs`, 19 in `startdatei.rs`, 3 in `dienst.rs`), 9 nicht übersetzbar. Von den ersten 95: 70 gefangen, 19 überlebt, 2 im Zeitlimit. Die Überlebenden, die Mutanten 96 bis 190 und die von `konto_sid` liefen danach auf einem Stand mit neuen Fällen: 114 Mutanten, 74 gefangen, 35 überlebt, 5 ohne Ergebnis (2 im Zeitlimit; einer hängt, `breit` gibt einen leeren Vektor und der Starter wartet ohne Programm; 2 liefen nach einem Abbruch des Blocks nicht).
    - **Neue Fälle gegen Überlebende:** `ein_starter_ohne_aufraeum_job_endet_mit_124` (die Frist von Punkt 2), `ein_job_ohne_kill_on_job_close_ist_kein_aufraeum_job` (ein eigener Job ohne `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, der den Starter hält und nicht den Dienst, endet ebenso mit 124), `die_steuer_pipe_wartet_auf_eine_freie_instanz` (eine belegte Instanz der Pipe), `eine_zeile_der_steuer_pipe` (die Grenze von 4096 Byte und das Ende am LF), `die_gegenseite_der_meldung_ist_das_kind_oder_im_job`, `die_sid_eines_kontos` (eine SID über 64 Zeichen), `nach_dem_ende_des_starters_endet_der_aufraeum_job`, `der_job_beendet_seine_prozesse_und_kennt_sie` und der Fall `Eingabe`. Ein Überlebender in `konsole_als_standard` zeigte, dass das Setzen der Standardgriffe nichts bewirkt; die Funktion ist entfernt (Punkt 3).
    - **Fehler aus der Nachmessung:** Der Fall `eine_zeile_der_steuer_pipe` zeigte, dass `zeile_lesen` eine Zeile von 4097 Byte annahm, wenn ihr LF im selben Lesestück kam wie ihre letzten Byte. Die Grenze von Punkt 8 gilt jetzt auch dort (`i > STEUER_ZEILE_MAX`). Der Schritt „Pipe fehlt“ in `die_steuer_pipe_wartet_auf_eine_freie_instanz` fragt einen Namen ab, den es nie gab: Der Name der beendeten Attrappe war noch kurz belegt, und der Starter wartete dann bis zu seiner Frist.
    - **Nachmessung:** 16 Überlebende und Mutanten ohne Ergebnis auf dem Stand mit den neuen Fällen: 7 gefangen, 2 überlebt (unten), 7 nicht entscheidbar, weil der Fehler oben ihre Fälle schon ohne Mutanten rot machte. Danach alle 28 Mutanten von `steuer` und `zeile_lesen` auf dem berichtigten Stand: 1 nicht übersetzbar, 25 gefangen, 2 im Zeitlimit (der Wächter `true` wartet ewig auf eine fehlende Pipe; `n != 0` liest ewig), 1 überlebt (unten). Die Basis war in beiden Konten grün.
    - **Gleichwertig (hergeleitet):** `||` zu `&&` in der Prüfung „Fehler oder Nullzeiger“ von `sid_text`, `ContainerSid::von` und `Beschreibung::von` (tragend ist die Vorbelegung: Der Ausgabezeiger steht vor dem Aufruf auf null und bleibt es, wenn der Aufruf scheitert; dann fängt „Fehler und Nullzeiger“ den Misserfolg ebenso, und bei Erfolg ist der Zeiger nie null); ein leerer `Drop` von `ContainerSid`, `Beschreibung` und `Angehalten` (nur ein Speicher- oder Griffleck im kurzlebigen Starter); ein leeres `Angehalten::beenden` (der angehaltene Agent lief nie und endet mit dem Aufräum-Job; tragend ist zusätzlich, dass niemand sonst ihn fortsetzen kann: Den Griff seines Fadens hält nur der Starter, der keine Griffe vererbt); die Mutanten in `im_aufraeum_job`, deren Ergebnis nur davon abhängt, dass die eigene pid in der Liste steht und die des Dienstes nicht (tragend sind zusätzlich zwei Stellen außerhalb: Die eigene pid ist nie 0, und `aufruf_lesen` lehnt einen Dienst mit pid 0 schon beim Einlesen ab; die Plätze jenseits der echten pids sind Nullen; seit der Auflage zu Punkt 2 liest `pids_der_liste` die Liste, und dessen Mutanten fängt `eine_verkuerzte_prozessliste_gilt_nie_als_ganze`); `>=` statt `>` an der Grenze dort. Ebenso `<=` statt `<` an den Fristen von `im_aufraeum_job_warten` und `steuer`: Beide unterscheiden sich nur im Augenblick, in dem die Uhr genau auf der Frist steht, und dann um einen Versuch.
    - **Nach dem Sicherheits-Review (Nachtrag 29.11.2026):** Mutanten der geänderten Zeilen von `im_aufraeum_job`, `pids_der_liste`, `prozessliste`, `Angehalten::fortsetzen`, `Angehalten::beenden`, `starten_im_job` und `einschluss_lauf` in zwei Läufen: 28 und 15 Mutanten. Gefangen 34, Zeitlimit 1 (`prozessliste` teilt den Puffer statt ihn zu vergrößern), überlebt 8. Überlebt im ersten Lauf: die fünf Mutanten des Vergrößerns in `im_aufraeum_job`; dafür steht das Vergrößern jetzt in `prozessliste` mit dem Fall `die_prozessliste_waechst_bis_sie_ganz_ist`, dessen Mutanten im zweiten Lauf alle gefangen sind. Gleichwertig bleiben: ein leeres `Angehalten::beenden` (Begründung oben), `!=` statt `==` an der Prüfung von `TerminateProcess` in `Angehalten::beenden` (sie wählt nur, ob der Prüfbau eine Zeile `beenden` schreibt; der ausgelieferte Bau schreibt keine), und `+` statt `*` in der Größe des Puffers, auf einer Zeile, die seither `size_of_val` nimmt und keinen Operator mehr hat. Drei Fassungen ohne die Auflagen sind rot: ohne den Vergleich der Zähler `eine_verkuerzte_prozessliste_gilt_nie_als_ganze`, mit unbegrenztem Warten der Fall `BeendenScheitert` („the session ends“), und `ResumeThread` ohne Prüfung seines Ergebnisses der Fall `FortsetzenScheitert`.
    - **Unter Linux geprüft:** `!=` statt `==` in `Dienst::runde` (`dienst.rs`) steht in Code, den der Starter nur verschoben hat; ihn fängt das Tor `mutants` unter Linux, nicht ein Fall unter Windows.
    - **Nicht erreichbar:** Der Pfad von `im_aufraeum_job`, der die Liste für mehr als 63 Prozesse vergrößert, kommt in keinem Fall vor: Die Fälle starten höchstens vier Kinder zugleich. Die Erkennung einer verkürzten Liste (Punkt 2) und das Vergrößern prüfen darum Einheitstests an Attrappen: der Liste (`eine_verkuerzte_prozessliste_gilt_nie_als_ganze`) und der Abfrage (`die_prozessliste_waechst_bis_sie_ganz_ist`: `ERROR_MORE_DATA` und eine verkürzte Liste vergrößern den Puffer, bis 262144 Einträge, darüber und bei jedem anderen Fehler gibt es keine Liste).
    - **Gewöhnliches Konto.** Ein lokales Wegwerfkonto nur in `BUILTIN\Users` (mittlere Integritätsstufe, nur `SeChangeNotifyPrivilege`, dazu das Anmelderecht als Stapelauftrag, ohne das eine geplante Aufgabe unter ihm nie startet) fuhr die Tests des Moduls (mit den 14 Fällen aus Punkt 11) und die 50 Läufe mit Zeugen über eine geplante Aufgabe: alle Tests grün (246 s), 50 von 50 Läufen grün (127 s). Im erhöhten Konto: alle Tests grün (26 s), 50 von 50 Läufen allein (90 s) und unter Last (82 s). Auf dem berichtigten Stand: im gewöhnlichen Konto 18 von 18 Tests grün (218 s) und 50 von 50 Läufen (178 s); im erhöhten Konto 18 von 18 (50 s), 50 von 50 allein (58 s) und unter Last (89 s).

#### 21a Punkt 5, Nachtrag 30.11.2026: Der Starter im Aufruf durch „Lauf starten“ (Form `geerbt`)

Stand: **Projektentscheid, 30.11.2026. Nur Vertrag, nicht gebaut.** Bis zum Bau nimmt der Starter nur die Form aus Punkt 1 des Nachtrags „Starter gebaut“ an; die Form unten endet heute mit 64 und `wb-dienst: Starter: Aufruf`. Unter Linux und macOS ändert sich nichts. Die Punkte 1 bis 14 des Nachtrags „Starter gebaut“ gelten für die Form mit pid unverändert.

1. **Anlass.** Unter Windows kennt „Lauf starten“ (Vertrag 1, Vertrag `windows-einschluss`) kein exec. Die Schritte 8a bis 8c dort (Agent angehalten erzeugen, `lauf_start`, Fortsetzen, Warten, `lauf_zustand`, `lauf_ende`) führt es nicht selbst aus: Nach Schritt 7b startet es den Starter dieses Abschnitts. So gibt es den geprüften Code dieser Schritte nur einmal, in `src/sys/windows.rs`. Die Kette einer Sitzung aus `Starten` ist damit: Dienst, Starter in der Form mit pid ohne `--einschluss` (Punkt (j) oben), „Lauf starten“, Starter in der Form `geerbt`, Agent.
2. **Form.** `<wb-dienst> --starter geerbt --einschluss <appcontainer> <ordner> <sitzung> <ports> -- <programm> <argumente…>`. Das Wort `geerbt` steht an der Stelle der pid des Dienstes. `--einschluss` ist Pflicht. Die Felder prüft der Starter in dieser Form selbst, denn sie kommen von „Lauf starten“ und nicht aus der vom Dienst geprüften Startdatei: `appcontainer` ist `wb.` und 32 kleine Hexzeichen, `ordner` 64 kleine Hexzeichen, `sitzung` eine Kennung der Form `^[a-z0-9][a-z0-9._-]{0,63}$`, `ports` 1 bis 4 verschiedene Ganzzahlen von 1 bis 65535, durch `,` getrennt, ohne führende Null. Danach folgen `--` und mindestens ein Wort. Jede andere Form endet mit Exit 64 und der Zeile `wb-dienst: Starter: Aufruf`, auch `geerbt` ohne `--einschluss`.
3. **Keine pid.** Die pid des Dienstes dient in Punkt 2 nur dazu, den Aufräum-Job von einem Job zu unterscheiden, den der Starter vom Dienst geerbt hat. „Lauf starten“ kennt diese pid nicht: Es bekommt genau vier argv-Einträge (Abschnitt 18 Punkt 2) und genau `kind.env` (Punkt 3 des Nachtrags „Starter gebaut“). Ein neuer Weg für die pid änderte beides und schützte nichts, denn „Lauf starten“ könnte jede pid nennen.
4. **Einmal prüfen statt warten.** In der Form `geerbt` wartet der Starter nicht. Er prüft genau einmal, vor jedem anderen Schritt: `IsProcessInJob` ist wahr, sein innerster Job hat `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, und die ganze Prozessliste dieses Jobs nennt den Starter (die Liste zählt nur ganz, wie in Punkt 2 des Nachtrags „Starter gebaut“). Scheitert die Prüfung, endet er sofort mit **124** und der Zeile `wb-dienst: Starter: kein Job`; der Agent entsteht nie (fail closed).
   - **Warum Warten hier nichts bringt (hergeleitet aus der Beschreibung von Jobs unter Windows, für diese Kette nicht gemessen).** Die Lücke aus Punkt 5 entsteht nur, weil `portable-pty` das Kind nicht angehalten und ohne Job startet und der Dienst es erst danach aufnimmt. Der Aufrufer der Form `geerbt` ist „Lauf starten“ und liegt schon im Aufräum-Job der Sitzung: Es ist das Programm des äußeren Starters, und das erbt den Aufräum-Job vom ersten Augenblick an (Punkt 3 des Nachtrags „Starter gebaut“, gemessen mit Enkeln aus den ersten Millisekunden). Ein Prozess, den ein Prozess in einem Job erzeugt, liegt vom Erzeugen an in denselben Jobs. Verlassen kann er sie nur mit `CREATE_BREAKAWAY_FROM_JOB`, und das verlangt `JOB_OBJECT_LIMIT_BREAKAWAY_OK`. Der Aufräum-Job setzt nur `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` (`Job::neu` in `src/sys/windows.rs`). Der Starter in der Form `geerbt` und jeder Prozess nach ihm liegen darum vom ersten Befehl an im Aufräum-Job.
   - **Was die Prüfung fängt und was nicht.** Sie fängt einen Aufruf ohne Job mit `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, etwa „Lauf starten“ von Hand außerhalb des Dienstes gestartet. Sie fängt keinen fremden Job mit dieser Grenze, der den Aufrufer hält. Die Form `geerbt` sagt darum nur zu, dass der Agent im Job seines Aufrufers liegt, nicht dass dieser Job der Aufräum-Job eines Dienstes ist. Das genügt: Der Aufräum-Job ist keine Sicherheitsgrenze (Nachtrag zu Punkt 4, dort Punkt 2). Die Grenze des Laufs ist der Sicherheits-Job des Plattformdienstes, und den verlangt `lauf_start` in dieser Form unverändert.
   - **Nachtrag 13.12.2026: der Job von „Lauf starten“ (Entscheid des Orchestrators, 13.12.2026).** Gemessen in der Windows-VM am 13.12.2026: Ein Testskript startete „Lauf starten“ von Hand in einem eigenen Job mit `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`; nach dem harten Ende von „Lauf starten“ lebten der Starter dieser Form und der Agent nach 1 s und nach 5 s noch, weil nur der Job des Skripts sie hielt. Seither startet „Lauf starten“ den Starter angehalten in einem eigenen leeren Job mit `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` ohne Weg hinaus, verschachtelt in den geerbten Job, und hält dessen Griff allein (Vertrag `start`, Abschnitt „Räumen“, Nachtrag 13.12.2026). Die Prüfung dieses Punktes findet diesen Job als innersten Job: Er hat die Grenze, und seine Prozessliste nennt den Starter. Endet „Lauf starten“, auch hart, enden Starter und Agent mit dem Griff, ob der Dienst den Aufräum-Job schließt oder nicht; in einer Sitzung des Dienstes bleibt der Aufräum-Job darüber, und `jobs_nach_starterende` wirkt wie bisher. Folge: „Lauf starten“ von Hand ohne Job des Aufrufers läuft jetzt und endet nicht mehr mit 124, denn der Job von „Lauf starten“ besteht die Prüfung immer; der Agent endet mit „Lauf starten“. Die Prüfung selbst bleibt unverändert und wird nicht gelockert: Sie verlangt weiter einen innersten Job mit `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, dessen Liste den Starter nennt, und der Job von „Lauf starten“ hat genau diese Grenze, ohne `BREAKAWAY_OK` und ohne `SILENT_BREAKAWAY_OK` (`winsys::im_job_starten` liest die Grenzen zurück und lehnt jede andere ab). Die Grenze des Laufs bleibt der Sicherheits-Job des Plattformdienstes: Ohne genau `{"ok":true}` auf `lauf_start` endet der Agent, bevor er lief, auch auf diesem Weg (Punkt 5, Tabelle in Punkt 6, Exit 69). alt: „Sie fängt einen Aufruf ohne Job mit `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, etwa „Lauf starten“ von Hand außerhalb des Dienstes gestartet.“ Seither läuft „Lauf starten“ von Hand ohne Job des Aufrufers, und der Agent endet mit „Lauf starten“; der alte Satz gilt nur noch für einen Aufrufer, der den Starter nicht selbst in einen solchen Job legt. Am Code des Dienstes ändert sich nichts.
5. **Ablauf.** Nach der Prüfung gilt Punkt 8 des Nachtrags „Starter gebaut“ unverändert: SID aus dem Namen, Agent angehalten mit `SECURITY_CAPABILITIES` und der Sicherheitsbeschreibung, `lauf_start`, Fortsetzen nur nach genau `{"ok":true}`, Warten, `lauf_zustand`, `lauf_ende`. Der Agent bekommt die Umgebung und den Arbeitsordner des Starters, also die, mit denen „Lauf starten“ den Starter startet. Die Schalter des Prüfbaus aus Punkt 10 gelten gleich; `ohne_jobwarten` lässt die Prüfung aus Punkt 4 aus.
6. **Codes und Zeilen in der Form `geerbt`.** Die Zeile schreibt der Starter auf seinen stderr, also in die Pseudokonsole, die er von „Lauf starten“ erbt.

   | Exit | Zeile | Wann |
   |---|---|---|
   | 64 | `wb-dienst: Starter: Aufruf` | Form nach Punkt 2 verletzt |
   | 124 | `wb-dienst: Starter: kein Job` | die Prüfung aus Punkt 4 scheitert; sofort, ohne Frist |
   | 69 | `lauf.einschluss_fehlt: Einschluss nicht verfuegbar` | Konto des Plattformdienstes nicht auflösbar, Agent nicht erzeugbar, `lauf_start` nicht genau `{"ok":true}`, die Pipe fehlt, gehört nicht dem Plattformdienst oder antwortet nicht in ihrer Frist |
   | 127 | `wb-dienst: Starter: Programm nicht startbar` | das Fortsetzen scheitert; der Agent lief nie, vorher geht `lauf_ende` |
   | 125 | keine | `lauf_zustand` ist nicht genau `{"ok":true,"zustand":"leer"}` (Punkt 9) |
   | der Code des Agenten | keine | sonst, alle 32 Bit |

   Punkt (h) gilt hier ebenso: Endet der Agent selbst mit einem dieser festen Codes, ist er davon nicht zu unterscheiden.
7. **Was der Starter in dieser Form nicht tut.** Er wartet nicht und kennt keine pid des Dienstes. Er startet nie ein Programm ohne Einschluss. Er liest weder Startdatei noch Einschlussdatei. Er bildet keinen Ordner-Schlüssel, legt kein AppContainer-Profil an, setzt keine Freigaben und schickt kein `projekt_neu` (Schritte 6a bis 6d von „Lauf starten“). Er startet weder Such-Prozess, Modellweg, Ausgang noch Weiterleiter (Schritte 7a und 7b). Er setzt die Umgebung des Agenten nicht nach der Liste des Vertrags `windows-einschluss`; das tut „Lauf starten“ beim Start des Starters. Er prüft nicht, wer auf den Ports hört; das prüft der Plattformdienst mit `lauf_start`. Er schreibt keine Meldung nach Abschnitt 18; den Meldekanal hat „Lauf starten“.
8. **Abstimmung mit anderen Verträgen (offen, nicht Inhalt dieses Vertrags).**
   - (a) **Regel 4 des Vertrags `windows-einschluss` (Abschnitt „Weiterleiter und Sitzungsports“).** Dort müssen die Hörer jedes Ports einem Prozess gehören, dessen Elternprozess der Aufrufer von `lauf_start` ist und der nach dem Aufrufer gestartet ist. In der Form `geerbt` ist der Aufrufer der Starter. Die Hörer sind aber Kinder von „Lauf starten“ und entstehen vor dem Starter (Schritt 7b). Wörtlich gelesen lehnte der Plattformdienst darum jeden solchen Lauf mit `dienst.port_fremd` ab (hergeleitet). Bevor diese Form trägt, muss Regel 4 den Elternprozess des Aufrufers zum Bezug nehmen: Die Hörer gehören einem Kind des Elternprozesses des Aufrufers, sind nach diesem gestartet, gehören der Nutzer-SID des Aufrufers und liegen in keinem Job eines Laufs. Die Prüfung des Agenten durch `lauf_start` („sein Elternprozess ist der Aufrufer“) bleibt erfüllt, denn der Agent ist das Kind des Starters.
   - (b) **`beendet_einschluss` für die Sitzung aus `Starten`.** Diese Sitzung trägt keinen `kind.einschluss` (Punkt (j)). Endet ihr Kind mit 125, meldet der Dienst nach Punkt 9 den Code 125 ohne `grund`. Die Zusage „nie als normales Ende mit 0“ hält auch so, denn 125 ist nicht 0. Damit der `grund` erscheint, meldet „Lauf starten“ nach dem Ende des Starters mit 125 die Zeile `125 beendet_einschluss` über seinen Meldekanal (Abschnitt 18) und endet selbst mit 125. Das ist ein Nachtrag zu Vertrag 1 mit dem Bau von „Lauf starten“ unter Windows.
   - (c) **Eine Zeile je Ende.** Zu den Codes 64, 69, 124 und 127 hat der Starter seine Zeile schon geschrieben. „Lauf starten“ schreibt dazu keine zweite Zeile in die Pseudokonsole und endet mit dem Code des Starters (Vertrag 1: eine Zeile auf stderr).
   - (d) **Umgebung des Agenten.** `CreateProcessW` mit AppContainer scheitert ohne `USERPROFILE`, `LOCALAPPDATA` und verwandte Variablen mit Fehler 203 (Punkt 12). Die Liste des Vertrags `windows-einschluss` („Umgebung des Agenten“) nennt sie nicht. Welche Variablen „Lauf starten“ zusätzlich setzt, legt die Vorprobe der Harnesses im AppContainer fest.
9. **Fälle des Baus** (Windows, Prüfbau, Attrappe des Plattformdienstes aus Punkt 11; sie entstehen mit dem Bau). Ein Zwischenprogramm, das im Aufräum-Job läuft wie „Lauf starten“, startet den Starter in der Form `geerbt`. Erwartet: die Fälle im Einschluss aus Punkt 11 gelten gleich (Exit des Starters 0, 3, 125, 69 und 127; `Beenden` 129); außerhalb jedes Jobs → 124 binnen 1 s, und der Agent entsteht nie; in einem Job ohne `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` → 124; `geerbt` ohne `--einschluss` und je ein Feld außerhalb seiner Form → 64; ein Enkel des Agenten aus den ersten Millisekunden endet mit dem Aufräum-Job. Gegenprobe: Mit `ohne_jobwarten` läuft der Agent im Fall „außerhalb jedes Jobs“, und der Fall wird rot. Nach jedem Lauf lebt kein Prozess mit der Marke des Laufs.
10. **Unberührt.** Keine Erwartungsdatei unter `erwartet/` ändert sich, kein Fall und kein Test des Crates. Der Dienst baut weiter nur die Form mit pid (`kind_argv`); die Form `geerbt` baut allein „Lauf starten“.

#### 21a Punkte 5 und 8, Nachtrag 30.11.2026: Rechte des Plattformdienstes, Form `geerbt` gebaut

Stand: **Entscheid des Orchestrators, 30.11.2026; gebaut.** Dieser Nachtrag ersetzt im Nachtrag „Starter im Aufruf durch „Lauf
starten“ (Form `geerbt`)“ den Satz „Nur Vertrag, nicht gebaut. Bis zum Bau nimmt der Starter nur die Form aus Punkt 1 des Nachtrags
„Starter gebaut“ an; die Form unten endet heute mit 64 und `wb-dienst: Starter: Aufruf`.“ Unter Linux und macOS ändert sich nichts.

1. **Rechte auf den Agenten (Punkt 8, erster Spiegelstrich).** Die Sicherheitsbeschreibung des angehaltenen Agenten erlaubt dem
   Plattformdienst `0x1101`: `PROCESS_SET_QUOTA` und `PROCESS_TERMINATE` für die Zuweisung zum Sicherheits-Job und
   `PROCESS_QUERY_LIMITED_INFORMATION` für die Prüfung von `lauf_start` (Token mit Nutzer-SID und AppContainer-SID, Startzeit, Job).
   alt: „und dem Plattformdienst (`NT SERVICE\wb-plattform`) nur `0x101`“. Grund: Mit `0x101` öffnet der Plattformdienst den Token
   des Agenten nicht; die AppContainer-SID bliebe ungeprüft.
2. **Rechte auf den Starter.** Im Einschluss trägt der Starter vor dem Erzeugen des Agenten in die Zugriffsliste seines eigenen
   Prozesses einen Eintrag für den Plattformdienst mit `0x101000` ein (`SYNCHRONIZE`, `PROCESS_QUERY_LIMITED_INFORMATION`); jeder
   andere Eintrag bleibt. Scheitert das, endet er mit 69 und `lauf.einschluss_fehlt: Einschluss nicht verfuegbar`, und der Agent
   entsteht nie. Mit `SYNCHRONIZE` sieht der Plattformdienst das Ende des Aufrufers von `lauf_start` selbst und beendet dann den
   Lauf (Vertrag `windows-einschluss`, Nachtrag zu Schritt 8a). Der Entscheid nennt den Starter der Form `geerbt`; der Starter
   setzt den Eintrag in beiden Formen, denn der Weg im Einschluss ist in beiden derselbe Code (`einschluss_lauf`).
3. **Nie mehr.** Weder auf den Agenten noch auf den Starter bekommt der Plattformdienst `PROCESS_QUERY_INFORMATION`,
   `PROCESS_VM_READ` oder `PROCESS_DUP_HANDLE`. Braucht eine Prüfung mehr, ist das ein neuer Entscheid mit Messung.
4. **Token des Agenten.** Ob der Plattformdienst mit `PROCESS_QUERY_LIMITED_INFORMATION` den Token des Agenten mit `TOKEN_QUERY`
   öffnet, ist nicht gemessen. Lässt die Standard-DACL des Tokens das nicht zu, setzt der Starter genau einen Eintrag
   `TOKEN_QUERY` (`0x8`) für die Dienst-SID auf den primären Token des angehaltenen Agenten, vor `lauf_start`, kein weiteres Recht.
   Der Eintrag ist gebaut (`token_freigeben`); der Prüfbau-Schalter `ohne_token_ace` lässt ihn aus (Gegenprobe: ohne ihn
   lehnt der Plattformdienst ab). Ob er nötig ist, misst die VM; ist er es nicht, fällt er wieder weg. Den Token des Aufrufers liest
   der Plattformdienst nicht: dessen Nutzer-SID kennt er aus der Impersonation an der Pipe.
5. **Form `geerbt` gebaut.** Der Starter nimmt die Form aus Punkt 2 des Nachtrags „Form `geerbt`“ an und prüft ihre Felder selbst
   (`geerbt_lesen`); `ports` ohne führende Null und ohne Vorzeichen. Er prüft den Job genau einmal und ohne pid des Dienstes
   (`im_aufraeum_job` ohne pid: die eigene pid in der ganzen Liste genügt). Danach folgt `einschluss_lauf` wie in der Form mit pid.
6. **Geänderte Erwartung eines Falls des Baus.** Im Test `die_faelle_des_starters_im_einschluss_und_ohne` prüft der Schritt 8a die
   Zugriffsliste des Agenten auf `0x1101`. alt: `0x101`. Grund: Punkt 1. Keine Erwartungsdatei unter `erwartet/` ändert sich.
8. **Eine Capability (Entscheid des Orchestrators, 30.11.2026, nach der Vorprobe V1).** In Punkt 8 des Nachtrags „Starter gebaut“
   erzeugt der Starter den Agenten nicht mehr „mit `SECURITY_CAPABILITIES` ohne Fähigkeiten“, sondern mit genau einer
   Capability: `werkbankEinschluss`, deren SID `DeriveCapabilitySidsFromName` bildet (`SE_GROUP_ENABLED`). alt: „Er erzeugt den
   Agenten angehalten mit `SECURITY_CAPABILITIES` ohne Fähigkeiten.“ Das gilt in beiden Formen des Starters. Lässt sich die SID
   nicht bilden, endet der Starter mit 69 wie bei jedem anderen Fehler des Erzeugens. Der Plattformdienst prüft mit `lauf_start`,
   dass der Agent genau diese Capability trägt und keine andere. Den Text zu Schritt 8a des Vertrags `windows-einschluss` und die
   Rechte der Capability auf Ordnern regelt ein eigener Nachtrag dort.
9. **Fälle.** `die_form_geerbt` (Einheitstest, Windows): die gültige Form, je ein Feld außerhalb seiner Form, `geerbt` ohne
   `--einschluss` → 64. Die Fälle aus Punkt 9 des Nachtrags „Form `geerbt`“ und die 14 Fälle aus Punkt 11 gegen den echten
   Plattformdienst laufen in der Windows-VM.
10. **Kanal der Marke (Nachtrag zu Vertrag 1, nicht gebaut).** Trägt die Umgebung des Starters `WB_GATE_KANAL`, erbt der Agent
    genau diesen Griff über `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`; sonst bleibt Punkt 3 des Nachtrags „Starter gebaut“ („ohne
    vererbte Griffe“). Soll, Prüfung und Fälle: `rust/spec/start/marke-kanal.md`, Abschnitte 5 und 7. Bis zum Bau gilt der
    heutige Text.

### 21b. Nachtrag 25.11.2026: Ordner ohne Rechte unter Windows (DI12 Punkte 13 und 15)

Stand: abgenommen 25.11.2026 (Projektentscheid, 25.11.2026). Dieser Nachtrag ersetzt Punkt 12 (a). Gemessen in der Windows-VM mit zwei Konten, einem erhöhten Administrator (über ssh, `SeBackupPrivilege` und `SeRestorePrivilege` aktiv) und einem gewöhnlichen Benutzer ohne Administratorrechte. Der Ordner hat die Liste der Prüfclients für Modus 0000 (geschützt, nur `SYSTEM`, Besitzer der eigene Benutzer).
- Gewöhnlicher Benutzer: `symlink_metadata` eines bestehenden Eintrags scheitert mit `PermissionDenied` (Fehler 5). Für einen fehlenden Namen meldet Windows aber `NotFound` (Fehler 2), weil jeder Benutzer die Prüfung des Durchgangs überspringen darf (`SeChangeNotifyPrivilege`). Das Öffnen des Ordners selbst scheitert mit `PermissionDenied`.
- Erhöhter Administrator: Jedes Öffnen mit `FILE_FLAG_BACKUP_SEMANTICS` gelingt, auch das des Ordners; ein bestehender Eintrag gibt `Ok`, ein fehlender `NotFound`.
- Folge: `lstat` allein zeigt unter Windows nicht, ob eine Nummer frei ist. Die Regel von DI12 Punkt 13 bleibt für Unix richtig; unter Windows lag es nicht nur am Konto der VM.
- Regel (fail-closed): Unter Windows prüft der Dienst vor dem `lstat` jedes Eintrags den Ordner, in dem er liegt (`kennung_belegt`, `ordner_durchsuchbar` in `src/sys/windows.rs`). Er öffnet den Ordner, liest dessen Beschreibung am Griff und prüft mit `AccessCheck` für das Token des Prozesses die Rechte `FILE_TRAVERSE` und `FILE_LIST_DIRECTORY`, die Entsprechung des Suchbits. Gruppen, verbietende Einträge und die Rechte des Besitzers zählen mit, Sicherungsrechte nicht. Fehlt der Ordner, bleibt der Eintrag frei wie unter Unix. Ist er kein Ordner, gewährt seine Liste die Rechte nicht oder scheitert die Prüfung, lehnt der Dienst den Start mit `start_ordner` ab.
- `unsafe`: sieben neue Blöcke in `src/sys/windows.rs` (`GetSecurityInfo`, `LocalFree`, `OpenProcessToken`, `DuplicateToken`, `CloseHandle` zweimal, `AccessCheck`), je mit SAFETY-Kommentar; außerhalb dieser Datei kein `unsafe`.
- Ergebnis der vier Fälle `di12_kennung_ohne_rechte`, `di12_nummer_laufzeit_ohne_rechte`, `di12_nummer_zaehl_ohne_rechte`, `di12_zielliste_ohne_rechte` als erhöhter Administrator: vorher 0 von 4 grün, nachher 4 von 4. Die Fälle unter `erwartet/` sind unverändert. Der Unit-Test `ein_ordner_ohne_eintrag_des_eigenen_nutzers_ist_nicht_durchsuchbar` ist in beiden Konten grün.
- Als gewöhnlicher Benutzer: vorher 0 von 4 grün (die Sitzung startet unter der nächsten Kennung), nachher 4 von 4; zwei Kontrollfälle (`di12_kennung_belegt_datei`, `di1_start_argv_leer`) vorher und nachher grün. Dafür brauchte die Windows-Kopie des Prüfclients eine Umgehung: Jeder Ordner aus `tempfile.mkdtemp` bekommt zusätzlich einen erbenden Vollzugriff des eigenen Benutzers; ohne sie scheiterte der Prüfclient als gewöhnlicher Benutzer beim Schreiben von `start.json` in seinen eigenen Ordner (Ursache nicht getrennt).
- Prüfmittel: Die Fälle laufen unter Windows in beiden Konten. Erst der gewöhnliche Benutzer zeigt, dass kein Sicherungsrecht die Ablehnung verdeckt; das erhöhte Konto zeigt, dass `AccessCheck` ein aktives Sicherungsrecht nicht durchlässt.
- **Offen 1 (Projektentscheid, 25.11.2026):** Ein Elternordner ohne Rechte des eigenen Benutzers meldet unter Windows hergeleitet (aus der Tabelle der Messung, nicht gemessen) ebenfalls `NotFound` beim Öffnen und gilt damit als fehlend; der Eintrag bleibt frei wie unter Unix.
- **Offen 2 (Projektentscheid, 25.11.2026):** Die Windows-Kopie des Prüfclients braucht als gewöhnlicher Benutzer die Umgehung aus dem Punkt „Als gewöhnlicher Benutzer“ (ein erbender Eintrag in den Ordnern aus `tempfile.mkdtemp`). Die Ursache ist nicht getrennt.

### 21c. Nachtrag 25.11.2026: Eigenheiten von ConPTY und Konsolen unter Windows, gemessen

Stand: Zweig, nicht abgenommen. Gemessen am 25.11.2026 in derselben VM (Windows 11 26H2, Prüfbau), allein und unter Last (drei Läufer gleichzeitig), mit einer Messprobe, die das Kind über `portable-pty` 0.9.0 wie der Träger startet und die Bytes der Pseudokonsole roh aufzeichnet. Die Fälle unter `erwartet/` bleiben unverändert.

1. **Scrollen in der letzten Zeile kommt als eigenes Stück.** Reicht ein Bild des Kindes bis in die letzte Zeile, schickt ConPTY den Zeilenvorschub, der scrollt, als eigenes Stück nach dem Bild: erst das Bild bis `ESC[?25h`, dann `\n` allein, ebenso `ENDE\r` und danach `\n` (Fenster 50×8, ein Bild aus vier umbrechenden Zeilen: 3 von 3 Runden). Ohne Scrollen kam jede Antwort des Kindes auf eine Eingabe in einem Stück (Fenster 40×10 und 64×8: 209 von 210). Einmal kam unter Last der Titel, den das Kind vor seinem ersten Bild mit einem eigenen Schreiben schickt, als eigenes Stück. Das Verbergen des Cursors (`ESC[?25l`) kam in keiner der 63 Runden als eigenes Stück. Der Dienst meldet das Scrollen darum als zweite Ausgabe. Im Prüfmodus mit stehender Uhr geht sie erst mit der nächsten Uhr hinaus; ein Fall, der vorher das Abbild prüft, sieht das Bild ohne das Scrollen. So scheitert `di5_stumm_ein_bild`, wenn sein Fenster das Bild bis in die letzte Zeile reichen lässt, unter Windows immer, auch allein. Mit laufender Uhr folgt das Scrollen im nächsten Bild. Dieser Punkt ersetzt die Herleitung in Punkt 12 (b) für diesen Fall.
2. **Vorspann (Punkt 14, W7 des Trägers).** In 63 Runden (33 allein, 30 unter Last) kam der Titel des Vorspanns jedes Mal nach `ESC[6n ESC[?9001h ESC[?1004h ESC[m`, vor jeder Ausgabe des Kindes und genau einmal. Ein Titel gleich dem Programmpfad in einem Fall unter Last ist damit nicht durch die Reihenfolge der Bytes erklärt; die Ursache ist offen. Zweite Messung (25.11.2026, abends): Ändert sich die Größe der Pseudokonsole, bevor ConPTY zum ersten Mal zeichnet, zeichnet ConPTY vor dem Titel neu: `ESC[?25l ESC[m`, dann je Zeile `ESC[K` mit `\r\n` dazwischen, dann `ESC[H`, erst danach der Titel (Größenänderung 0 ms nach dem Start: 16 von 16 Runden, auf dieselbe und auf eine andere Größe; 30 ms nach dem Start: 7 von 16; ohne Größenänderung und 300 ms nach `BEREIT`: 0 von 32). Der Träger meldete den verborgenen Cursor als `Ausgabe` ohne Zeilen und ließ danach den Titel als Ereignis durch. Seitdem schließt nur ein anderes Ereignis als `Ausgabe` den Vorspann; weder ein Schritt des Cursors allein noch eine Zeile mit Inhalt schließt ihn (Nachtrag 02.12.2026, Vertrag `traeger` TR16 Punkt 2: unter Last kamen die ersten Zeilen des Kindes einmal vor dem Titel; alt: „Seitdem schließt nur eine Zeile mit Inhalt oder ein anderes Ereignis den Vorspann; ein Schritt des Cursors allein schließt ihn nicht“) (`rust/crates/traeger/src/raster.rs`, Fall `das_neuzeichnen_von_conpty_vor_dem_vorspann_laesst_den_titel_verwerfen`). In `di3_ablehnung_nur_sender` und `di12_kennung_luecke` ändert sich die Größe nicht (0 von 18 Mitschriften); beide waren in 18 Läufen grün. Für diese beiden Fälle bleibt die Ursache offen.
3. **Konsolen im nicht interaktiven Desktop.** Ein Prozess, den ein Dienst oder eine ssh-Sitzung (Sitzung 0, `SharedSection=1024,20480,768`) mit einer eigenen Konsole startet, belegt Platz im Desktop-Heap. Ab dem 141. gleichzeitigen Prozess mit eigener Konsole endete jeder sofort mit `0xC0000142` (`STATUS_DLL_INIT_FAILED`), allein und unter Last gleich. 300 gleichzeitige Pseudokonsolen gaben keinen Fehler. Der Dienst startet Kinder nur in Pseudokonsolen; `wb-dienst.exe` importiert kein `user32.dll`. Unter Last lagen höchstens 10 `conhost` gleichzeitig vor. Ein Start des Dienstes, der mit `0xC0000142` endet, ist damit durch diese Last nicht erklärt; er kam in diesen Messungen nicht vor.
4. **Kindende mit `0xC000013A`.** Unter Last endete das Kind eines Falls mit Zeugen in einer eigenen Pseudokonsole (`di12_sende_pid_form`) einmal mit dem Code `0xC000013A` (`STATUS_CONTROL_C_EXIT`, Ende durch ein Konsolenereignis) statt 0, in 47 weiteren Läufen der Fälle `di12_sende_pid_form` und `di12_sende_pid_link` nicht. Welches Ereignis das Kind beendet, ist offen. Gegenprobe (25.11.2026, abends, Prüfbau mit Mitschrift nach Punkt 6): 58 Läufe mit Zeugen in einer verschachtelten Pseudokonsole gegen 58 ohne Zeugen (je 8 allein, je 50 neben drei weiteren Messströmen); jedes Kind endete mit 0, kein Kind meldete `SIGINT` oder `SIGBREAK`. Die volle Last der drei Läufer fehlte in dieser Messung. Der Code ist damit nicht reproduziert.
   **Nachtrag 02.12.2026:** Ursache gefunden, Vertrag `traeger` TR16 Punkt 3 (Nachtrag 02.12.2026): Der Träger schloss die Pseudokonsole, sobald `GetExitCodeProcess` einen Code gab, also auch während `ExitProcess`; das Schließereignis ersetzte den Code durch `0xC000013A`. Gegenprobe in der Windows-VM: 3 von 3 Kinder mit langsamem Ende so beendet. Der Träger schließt seither erst bei signalisiertem Prozessobjekt (mit Frist 1 s ab dem Code); in 440 Läufen 0 Mal `0xC000013A`. Die Frage „Prozessobjekt signalisiert“ beantwortet `winsys::prozess_signalisiert` (`WaitForSingleObject` auf dem Griff des Kindes), nicht ein eigener Aufruf des Trägers; `winsys::prozess_lebt` taugt dafür nicht, weil es `GetExitCodeProcess` fragt und schon während `ExitProcess` „beendet“ sagt.
   alt: „Welches Ereignis das Kind beendet, ist offen.“ (gilt für den Stand vor dem Nachtrag)
5. **Neuzeichnen nach einer Größenänderung.** Nach jeder Größenänderung zeichnet ConPTY neu, auch wenn das Kind nichts schreibt: Der Träger meldet `Ausgabe` mit verborgenem Cursor, `GroessenFolge` und `Ausgabe` mit sichtbarem Cursor. Das kam 1,4 bis 3,2 ms nach der Größenänderung (9 von 9 Läufen von `di5_stumm_nachholen`, allein und neben drei Messströmen). In diesem Fall folgen der Größenänderung des Abos `Stumm` und die Eingabe `g` schneller. Das Neuzeichnen trifft darum den schon stummen Betrachter und steht in seinem Rückstand; der Vergleich meldet `rueckstand.s-alpha: zu viel`. Unter Linux zeichnet das Kind `bilder` nach einer Größenänderung nicht neu. Das ist eine Eigenheit von ConPTY; kein Codefix, die Fälle unter `erwartet/` bleiben unverändert. Hergeleitet: Ein Fall mit einer Größenänderung kurz vor `Stumm` bräuchte unter Windows ein Bereit-Signal nach dem Neuzeichnen.
   **Nachtrag 10.12.2026:** Unter Windows steht nach der Größenänderung des Abos auch für einen nicht stummen Betrachter ein leerer Eintrag `rueckstand.<sitzung>: []` (gemessen am 09.12. und 10.12.2026, Fall `di5_stumm_nachholen`, Betrachter b1 und b2). Hergeleitet, nicht gemessen: Das Neuzeichnen von ConPTY wartet bei stehender Uhr hinter dem Mindestabstand bis zur nächsten Uhr (`zustandskern/src/kern.rs`, `rueckstand`). Der Fall bleibt unter Windows rot.
6. **Mitschrift des Prüfbaus.** Für diese Messungen schreibt der Prüfbau unter Windows zwei Mitschriften, nur wenn neben der Programmdatei (Kind) oder im Arbeitsordner des Dienstes ein Ordner `mitschrift` besteht: das Kind seine Konsolenereignisse (`SIGINT`, `SIGBREAK` über die sichere API von `signal-hook`, danach Ende mit `0xC000013A` wie die Vorgabe), der Dienst je Sitzung Größenänderungen, Eingaben und Ereignisse des Trägers. Ohne den Ordner schreibt keiner etwas. Der ausgelieferte Bau enthält beides nicht.

### 21d. Nachtrag 29.11.2026: Systeme der Fälle

Stand: gebaut 29.11.2026. Dieser Nachtrag ersetzt in Punkt 13 die Sätze zur Windows-Kopie des Prüfclients, soweit sie deren Ablage betreffen. Die Fall- und Erwartungsdateien unter `tests/faelle/` und `tests/erwartet/` bleiben unverändert; sie tragen kein Feld `system`.

1. **Prüfmittel im Repo.** Der Windows-Lauf der Außenfälle entsteht aus `rust/spec/dienst/windows/` (README dort). `paket.py <ziel>` baut ein Paket aus den unveränderten Quellen unter `tests/werkzeug/`, `tests/faelle/` und `tests/erwartet/`: Fälle, Erwartungen, Decoder und Einstellungen Byte für Byte, dazu die Windows-Kopien `pruefclient_win.py` und `test_aussen_win.py` durch feste Ersetzungen. Jede Ersetzung muss genau so oft passen wie angegeben, sonst endet der Bau mit Exit 1. `paket.py --pruefe` prüft dasselbe, ohne zu schreiben. Für die Brücke gilt dasselbe unter `rust/spec/bruecke/windows/` (Vertrag `bruecke`, Abschnitt 17 Punkt 14).
2. **Nicht anwendbar zählt maschinell.** Welche Fälle unter Windows nicht anwendbar sind, steht in `rust/spec/dienst/windows/nicht_anwendbar.json`, je mit Grund und Stelle in diesem Vertrag. Der Windows-Läufer startet einen Fall dieser Liste nicht, schreibt `NA   <fall>: <grund>` und zählt ihn getrennt: `<g> gruen, <r> rot, <n> nicht anwendbar von <alle>`. Ein nicht anwendbarer Fall zählt nie als grün und nie als rot. Nennt die Liste einen Namen, der kein Fall des Satzes ist, oder fehlt ein Grund, endet der Läufer mit Exit 2, ohne einen Fall zu starten.
3. **Die Liste (Stand 29.11.2026).** `di12_beenden` (21a Punkt 6 a), `di8_kindende_signal` (21a Punkt 6 b), `di12_marker_ungueltig_fifo` (Punkt 13) und `di12_sende_fremd_vor_dem_kind` (Punkt 14). Ein Fall, der unter Windows aus einem anderen Grund rot ist, kommt nicht in die Liste; er bleibt rot, bis ein Projektentscheid ihn als nicht anwendbar einträgt.
4. **Anpassungen seit dem 26.11.2026.** Der Windows-Prüfclient setzt für `@bestand`, `@gespraeche` und `@firmenvorgabe` Pfade in der Form der Startdatei. DI-L11: Das eigene Konto ist `DOMAIN\name`, das System `windows`; Windows hat keine uid, ein Fall mit dem Platzhalter `@uid` bleibt unter Windows rot. DI-L5: Der Modus des Bestands ist der der Zugriffsliste. DI-L3: `GespraechAnlegen` nimmt den Modus von `lauf.gespraeche` aus dem Fall. **Projektentscheid, 29.11.2026:** `lauf.bestand` ist unter Windows nicht anwendbar; der Dienst lehnt es mit `wb-dienst: lauf.bestand nur unter Unix` ab (`rust/crates/dienst/src/bestand_datei.rs:24`).
5. **Gegenprobe des Läufers.** `rust/spec/dienst/windows/selbsttest.py` läuft auf jedem System ohne Windows. Er lädt die Windows-Läufer von `dienst` und `bruecke` mit einer Attrappe für den Prüfclient und prüft Zusammenfassung, Exitcode, die Dateien `DI_ROT` und `DI_NA` und dass ein Fall der Liste nie startet. Fünf Mutanten des Läufers müssen je eine Prüfung rot machen. Gemessen am 29.11.2026: alle fünf rot, für beide Läufer; der Mutant, der nicht anwendbar als grün zählt, gibt `2 gruen, 1 rot, 1 nicht anwendbar von 3` statt `1 gruen, 1 rot, 1 nicht anwendbar von 3`.
6. **Ergebnis unter Windows (gemessen am 29.11.2026).** Sichtbarer Satz, Prüfbau mit dem Nachtrag 21e, Windows 11 Build 26300 in einer VM, drei Läufer gleichzeitig: 307 grün, 21 rot, 4 nicht anwendbar von 332 (587 s). Die 21 roten Fälle einzeln wiederholt, mit einem Läufer und den Anpassungen aus Punkt 4: `di12_gespraech_belegt` grün, 20 weiter rot. Davon (a) der lokale Weg DI-L11 unter Windows, 7 Fälle (`dil11_feld_verboten`, `dil11_lokal_belegt`, `dil11_lokal_starten`, `dil11_lokal_verbinden`, `die5_liste_einzel`, `die5_liste_lokal_ohne_stelle`, `die5_liste_lokal_stelle`): Der Prüfclient erreicht den lokalen Kanal nicht (`WSAECONNREFUSED`) oder der Dienst endet anders. (b) DI-L5, 3 Fälle (`dil5_bestand_schreiben`, `dil5_bestand_neustart`, `dil5_bestand_modus_offen`): Der Dienst lehnt `lauf.bestand` unter Windows ab (`wb-dienst: lauf.bestand nur unter Unix`, gemessen); der Modus `0644` hat keine Entsprechung in den Zugriffslisten. (c) DI-L3, 4 Fälle (`dil3_fortsetzen`, `dil3_fortsetzen_ohne_kind`, `dil3_wiederbeleben`, `die4_loeschen_gespraech_fortgesetzt`): Zeitlimit oder ein zusätzlicher Fehler. (d) DI-E4, 2 Fälle (`die4_loeschen_gespraech`, `die4_loeschen_gespraeche_unsicher`): abweichendes Protokoll des Löschens. (e) DI-E2, 2 Fälle (`die2_vorgabe_start`, `die2_vorgabe_start_ladefehler`): ein Eintrag zu viel im Protokoll der Firmenvorgabe, und `firmenvorgabe.datei_unsicher` statt `firmenvorgabe.ladefehler`. (f) `aufsicht_letzter_start` (Feld `grund` fehlt) und `di5_stumm_nachholen` (Abschnitt 21c Punkt 5). Keiner dieser Fälle steht in der Liste nach Punkt 3; ob einer unter Windows nicht anwendbar ist, entscheidet das Projekt. Brücke: 58 grün, 4 rot von 62 (Abschnitt 17 Punkt 14 des Vertrags `bruecke`).

   **Ergänzung (Projektentscheid, 29.11.2026):** Die drei DI-L5-Fälle aus (b) sind unter Windows nicht anwendbar. Die Liste hat nun 7 Fälle; aus der Messung oben folgt die Einteilung 307 grün, 18 rot und 7 nicht anwendbar von 332 (hergeleitet, kein erneuter Windows-Lauf).

### 21e. Nachtrag 29.11.2026: DLL-Suche

Stand: gebaut 29.11.2026. Unter Linux und macOS ändert sich nichts.

1. **Regel.** Der erste Schritt von `wb-dienst` unter Windows ist `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`, vor dem Kindprogramm `--kind`, vor `laufkind.exe` und vor dem ersten Aufruf von ConPTY (`dll_suche_haerten` in `src/sys/windows.rs`, aufgerufen am Anfang von `programm` in `lib.rs`). Danach lädt der Prozess eine Bibliothek, die er nur mit ihrem Namen nennt, allein aus `System32`, nicht aus dem Programmordner, dem Arbeitsordner oder einem Ordner von `PATH`. Das betrifft auch `conpty.dll`, das `portable-pty` 0.9.0 mit seinem Namen lädt, bevor es auf `kernel32.dll` zurückfällt.
2. **Fail closed.** Scheitert der Aufruf, endet das Programm sofort mit Exitcode 5 (wie die Abschirmung in Abschnitt 16) und genau der Zeile `wb-dienst: DLL-Suche: nicht auf System32 beschraenkbar` auf stderr; es entsteht kein Socket und kein Kind. Fall des Baus (Windows): `die_dll_suche_endet_fail_closed_und_gelingt_hier` in `src/sys/windows.rs`.
3. **Prüfung in der Windows-VM (29.11.2026, Windows 11 Build 26300, Prüfbau, Fall `di8_eingabe_bytes`).** Eine Wegwerf-Bibliothek `conpty.dll` ohne Exporte schreibt beim Laden eine Markerdatei. Mit der Regel erschien kein Marker, mit der Datei im Arbeitsordner des Dienstes (0 von 3) und in einem Ordner seines `PATH` (0 von 3); der Fall war in 6 von 6 Läufen grün, die Sitzung lief mit der Pseudokonsole aus `kernel32.dll`. `System32` enthält in diesem Build kein `conpty.dll`.
4. **Importe.** Die Importe der Programmdatei löst der Lader vor `main` auf; die Regel betrifft sie nicht. `wb-dienst.exe` (Ziel `x86_64-pc-windows-gnu`) importiert `kernel32.dll`, `ntdll.dll`, `advapi32.dll`, `ws2_32.dll`, `bcryptprimitives.dll` und API-Sets `api-ms-win-*` (gemessen mit `objdump -p`), also nur Bibliotheken des Systems.
5. **Prüfung im Quelltext.** Der Test `ausgelieferte_programme_haerten_die_dll_suche_zuerst` in `rust/crates/dllsuche/tests/dll_suche_schutz.rs` liest `paket/ubuntu-26.04-x64/lieferumfang.txt`. Für jedes Programm `bin:<crate>:<programm>` verlangt er, dass die erste Anweisung der unter Windows aktiven `main` `#[cfg(windows)]` und danach `if let Some(code) = dllsuche::haerten("<programm>") {` ist. Für `wb-dienst` (`programm` in `dienst/src/lib.rs`) und `wb-bruecke` (`lauf` in `bruecke/src/programm.rs`) gilt die feste Form ihrer eigenen Funktion. Die Gegenproben `gegenprobe_neues_programm_ohne_schutz_ist_rot`, `gegenprobe_aufruf_nicht_zuerst_ist_rot` und `gegenprobe_falscher_name_ist_rot` prüfen, dass der Test jeden dieser Fehler meldet. Stand 29.11.2026: rot für `werkbank-gateway` (Crate `lauf`, `main` in `src/bin/gateway.rs` beginnt mit `#[cfg(not(unix))]` und hat keinen Aufruf von `dllsuche::haerten`).

### 21f. Nachtrag 01.12.2026: Funde der Prüfrunde unter Windows

Anlass: eine Sicherheitsprüfung der Verträge und des Baus unter Windows. Unter Linux und macOS ändert sich nichts. Die Gegenstücke stehen im Vertrag `windows-einschluss`, Abschnitt „Nachtrag 01.12.2026: Funde der Prüfrunde (dienst, bruecke)“.

1. **Keine Rechte des AppContainers auf den Agenten.** Die Sicherheitsbeschreibung des angehaltenen Agenten (21a, Schritt 8a) ist `D:P(A;;GA;;;<Person>)(A;;GA;;;SY)(A;;0x1101;;;<Plattformdienst>)` (`agent_sddl` in `src/sys/windows.rs`). alt: „erlaubt der Person, `SYSTEM` und dem AppContainer alles“. Grund: Zwei Läufe desselben Projekts teilen die AppContainer-SID; mit `GA` für sie öffnete der Agent des zweiten Laufs den Agenten des ersten mit allen Rechten. Die Person behält `GA`: Sie besitzt das Objekt, `READ_CONTROL` und `WRITE_DAC` hat sie als Besitzerin ohnehin, und ein Prozess der Person außerhalb des Containers steht auf ihrer Stufe (Entscheid des Orchestrators, 30.11.2026, Bedrohungsmodell). Fälle des Baus (Windows): `die_beschreibung_des_agenten_gibt_dem_container_nichts` und im Fall der Starter-Läufe gegen die Attrappe genau drei erlaubende Einträge auf dem Agenten.
   - **Grenze (Fund F1 des Reviews, 01.12.2026, gemessen ist die Liste, hergeleitet die Folge).** Die Beschreibung gilt nur für das Prozessobjekt des Agenten. Fäden des Agenten sowie seine Kinder und Enkel tragen aus der Vorgabe-Zugriffsliste des Tokens `GA` für die AppContainer-SID (gemessen: `(0;1fffff;<AppContainer-SID>)` auf Prozess und Faden, `(0;f01ff;<AppContainer-SID>)` auf dem Token von Kind und Enkel). Zwei Läufe desselben Projekts sind dort also nicht getrennt: Hergeleitet öffnet der Agent von Lauf 2 Fäden des Agenten von Lauf 1 mit `THREAD_ALL_ACCESS` und dessen Kinder mit `PROCESS_ALL_ACCESS`. W10 (Vertrag `windows-einschluss`) gilt bis zum Bau der Capability je Lauf (Nachtrag dort, Entscheid des Orchestrators, 01.12.2026) als offen. VM-Test `vm_f1_lauf2_oeffnet_faden_und_kind_von_lauf1`: vor dem Bau erwartet „gelingt“, nach dem Bau Fehler 5.
2. **Gegenseite der Meldung nur als lebender Prozess des Jobs mit seiner Startzeit (21a Punkt 5).** Kommt die Nachricht `JOB_OBJECT_MSG_NEW_PROCESS` für eine pid, öffnet der Dienst den Prozess mit `SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION`, prüft mit `IsProcessInJob`, dass er im Aufräum-Job der Sitzung liegt, und hält den Griff mit der Startzeit (`GetProcessTimes`). Der Dienst hält den Griff seit dem Lesen der Ankunftsnachricht: Er liest die Nachrichten des Abschlussports erst bei der nächsten Prüfung einer Verbindung (Fund F8 des Reviews, 01.12.2026). Endet ein Prozess zwischen Ankunft und Lesen und bekommt ein fremder Prozess die pid, lehnt `IsProcessInJob` ab; eine verlorene Ankunft lehnt ab (Grenze (c)). Die Nachrichten `JOB_OBJECT_MSG_EXIT_PROCESS` und `JOB_OBJECT_MSG_ABNORMAL_EXIT_PROCESS` entfernen die pid und schließen den Griff. Eine Gegenseite gilt nur, wenn ihre pid gehalten ist, der gehaltene Prozess noch läuft und der Prozess mit dieser pid dieselbe Startzeit hat. alt (Punkt 13 (f)): „Eine pid aus `JOB_OBJECT_MSG_NEW_PROCESS` bleibt nach dem Ende ihres Prozesses gute Gegenseite von `Meldung`, und der Dienst hält keinen Griff auf diese Prozesse.“ Grund: Solange der Griff offen ist, vergibt Windows die pid nicht neu (Hinweis der Seite `JOBOBJECT_ASSOCIATE_COMPLETION_PORT`). Fälle des Baus (Windows): `eine_gegenseite_des_jobs_ist_an_lauf_und_startzeit_gebunden` und `ein_beendeter_prozess_des_jobs_ist_keine_gegenseite`; Gegenproben `pid_nach_ende_angenommen` und `pid_wiederverwendet_angenommen`.
   - **Grenzen (hergeleitet, nicht gemessen).** (a) Eine Zeile, die ein Prozess des Jobs schreibt und vor der Annahme seiner Verbindung endet, geht verloren; die Sitzung endet dann mit dem Code ihres Kindes und ohne `grund` (fail closed; Abschnitt 18 Punkt 5 gilt unter Windows nur für eine Verbindung, die der Dienst annimmt, solange ihr Prozess läuft). (b) Eine Verbindung, deren Prozess endete, bevor ein Prozess des Jobs dieselbe pid bekam, kann der Dienst nicht erkennen; dafür braucht der Verbinder das Konto der Person (die Zugriffsliste des Sockets). (c) Die Zustellung der Nachrichten ist nach der Seite nicht zugesagt; eine verlorene Ankunft lehnt ab, ein verlorenes Ende lässt den Griff bis zum Ende der Sitzung offen, und die Prüfung „läuft noch“ lehnt den beendeten Prozess trotzdem ab.
   - **Verbot.** Die Zugriffsliste des Sitzungsordners und von `meldung.sock` bekommt keinen Eintrag für die AppContainer-SID, solange der Meldeweg die Gegenseite nur über pid, Job und Zugriffsliste prüft. Mit einem solchen Eintrag erreichte der Agent den Meldeweg, denn er liegt im Job der Sitzung.

3. **Token des Agenten (Befund H2), gemessen 01.12.2026.** Der Agent im Container öffnet sein eigenes Token mit `WRITE_DAC` und `WRITE_OWNER` und kann die Zugriffsliste des Tokens und seine Vorgabe-Zugriffsliste ändern; die AppContainer-SID hat dort alle Token-Rechte. Entfernt er den Eintrag `TOKEN_QUERY` des Plattformdienstes oder den Eintrag der Vorgabe (21a Punkt 8), antwortet `peer` mit `dienst.peer_unbekannt` (fail closed). alt: „Eine engere Liste des Tokens ist im Vertrag `windows-einschluss` (Nachtrag 01.12.2026, Punkt 2a) als Vorschlag ohne Messung genannt.“ Seit dem Entscheid in Punkt 4 ist die Liste verengt.
4. **Verengter Eintrag des AppContainers im Token (Befund H2, Entscheid des Orchestrators, 01.12.2026).** Vor `lauf_start`, nach dem Eintrag `TOKEN_QUERY` des Plattformdienstes und der Vorgabe-Zugriffsliste (21a Punkt 8), setzt der Starter den Eintrag der AppContainer-SID in der Zugriffsliste des Agenten-Tokens auf genau `TOKEN_QUERY | TOKEN_QUERY_SOURCE | READ_CONTROL` (`0x20018`, `SET_ACCESS`, `token_verengen` in `src/sys/windows.rs`); jeder andere Eintrag bleibt. Der Starter liest die Liste zurück; sie muss genau einen erlaubenden Eintrag für die AppContainer-SID mit genau dieser Maske tragen (`token_eng_gut`). Scheitert ein Aufruf oder stimmt die Liste nicht, beendet der Starter den Agenten und endet mit 69 und `lauf.einschluss_fehlt: Einschluss nicht verfuegbar` (fail closed). Pflicht im ausgelieferten Bau; alt: nur der Prüfbau-Schalter `token_eng`. Prüfbau-Schalter `ohne_token_eng` (Gegenprobe: die Liste bleibt, wie Windows sie setzt). Fall des Baus (Windows): `der_token_des_agenten_gibt_dem_container_nur_lesen` mit der Gegenprobe „alle Token-Rechte `0xf01ff` für den AppContainer“ (gemessene Liste ohne Verengung). Messung (Windows-VM, 01.12.2026, VM-Test `vm_h2_token_des_agenten` mit der Verengung im Test): Mit der Verengung öffnet der Agent sein Token weder mit `WRITE_DAC` noch mit `WRITE_OWNER` noch mit `TOKEN_ADJUST_DEFAULT` (je Fehler 5) und entfernt den Eintrag der Vorgabe nicht; ohne sie gelingt beides. pi 1.7.0 und opencode 2.3.2 starten im Einschluss mit der Verengung (`--version`, Code 0, gemessen). Nicht gemessen: copilot mit der Verengung; der nächste VM-Block, in dem copilot läuft, startet ihn mit ihr. Der Weg des ausgelieferten Starters mit der Pflicht ist in der VM nicht gemessen.

5. **Capability je Lauf (Fund F1 (c), Entscheid des Orchestrators, 01.12.2026).** Der Starter gibt dem Agenten neben `werkbankEinschluss` die Capability seines Laufs `werkbankLauf.<Nutzer-SID>.<sitzung>` (`lauf_name`, `lauf_teile` in `src/sys/windows.rs`). In der Vorgabe-Zugriffsliste des Agenten-Tokens (21a Punkt 8) ersetzt ein Eintrag `GENERIC_ALL` für diese Capability den Eintrag der AppContainer-SID; der Eintrag `0x1000` für den Plattformdienst bleibt (`vorgabe_setzen`, Rücklesen in `vorgabe_gut`). Die Rückleseprüfung des Tokens (Punkt 4, Fund F3) lehnt jeden Eintrag für `S-1-15-2-1`, `S-1-15-2-2`, `werkbankEinschluss` und die Lauf-Capability ab. Scheitert ein Schritt, endet der Starter mit 69 (fail closed). Prüfbau-Schalter `ohne_lauf_faehigkeit` (Gegenprobe: das Token trägt die Lauf-Capability nicht). Fall des Baus: `die_vorgabe_des_agenten_traegt_den_dienst`; VM-Test `vm_f1_lauf2_oeffnet_faden_und_kind_von_lauf1`. Gegenstück: Vertrag `windows-einschluss`, Nachtrag „Capability je Lauf“. Gemessen 01.12.2026 (Windows-VM, Standardkonto): Lauf 2 öffnet Faden und Kind von Lauf 1 mit keiner von sieben Masken (je Fehler 5); Lauf 1 verwaltet sein Kind; das Kind öffnet die Pipe seines Elternprozesses unter `LOCAL\`; ohne die Lauf-Capability im Token ist das Kind nicht verwaltbar; mit der alten Vorgabe öffnet Lauf 2 beide. Die Grenze aus Punkt 1 gilt damit nicht mehr für Fäden und Kinder.

### 21g. Nachtrag 12.12.2026: `SystemRoot` in `lauf.env` und `kind.env` (Entscheid des Orchestrators, 12.12.2026)

Stand: Entscheid des Orchestrators, 12.12.2026; gebaut, in der Windows-VM noch nicht gemessen. Unter Linux und macOS ändert sich nichts.

1. **Regel.** Unter Windows müssen `lauf.env` und `kind.env` den Namen `SystemRoot` enthalten. Sein Wert ist der Windows-Ordner des Systems (`GetSystemWindowsDirectoryW`). Verglichen wird ohne Groß/Klein und ohne einen `\` oder `/` am Ende. Der Name zählt ohne Groß/Klein; zwei Namen, die sich nur darin unterscheiden, sind ungültig, denn das System nähme einen davon. Ein leerer Wert, ein anderer Ordner oder derselbe Name auf einem anderen Laufwerk sind ungültig. Lässt sich der Ordner des Systems nicht lesen, ist jeder Wert ungültig (fail closed).
2. **Die Umgebung bleibt genau `kind.env` und `lauf.env`.** Der Dienst setzt nichts ein und ergänzt nichts (Abschnitt 21 Punkt 6 und Abschnitt 18 Punkt 2 gelten unverändert). Er prüft nur und weist ab.
3. **`lauf.env`.** Ist der Wert ungültig, lehnt der Dienst jedes `Starten` ab, vor dem Kind, vor Nummer und Ordner der Sitzung: `grund` und `code` `dienst.systemroot`, `text` „SystemRoot fehlt oder weicht ab“ (ein fester Grund des Dienstes nach DI12 Punkt 3). Die Prüfung folgt auf die Prüfung der Start-Struktur (`start_pruefung`) und steht vor `zu_viele_sitzungen`. Sie gilt für jeden Weg zum Kind eines Laufs: Betrachter, Worker, Fortsetzen und Wiederbeleben. Die Start-Kennung behält die Ablehnung wie jede andere.
4. **`kind.env`.** Ist der Wert ungültig, startet der Dienst nicht: Exitcode **4** (das Kind lässt sich nicht starten, Abschnitt 2) mit der einen Zeile `wb-dienst: dienst.systemroot: SystemRoot fehlt oder weicht ab`. Es entsteht kein Kind und kein Socket.
5. **Grund.** Winsock lädt die DLLs seiner Anbieter über `SystemRoot`. Ohne den Namen scheitert jeder Socket des Kindes; gemessen im VM-Block S3 am 12.12.2026: Der Verbindungsaufbau von `laufkind` zu `meldung.sock` scheiterte mit `WSAEPROVIDERFAILEDINIT` (10106), und das Kind endete mit Code 66 ohne Meldung. Das Crate `lauf` gibt seinen Helfern aus demselben Grund `SystemRoot` aus dem System (`lauf/src/sys/windows.rs:467-468`).
6. **Code.** Die Prüfung steht in `src/sys/windows.rs` (`systemroot_gut`, `systemroot_urteil`, `system_windows_ordner`). Unter Unix ist `systemroot_gut` immer wahr (`src/sys/mod.rs`). `dienst.rs` ruft sie an den beiden Stellen ohne eigene Windows-Logik (Abschnitt 21 Punkt 17).
7. **Fälle des Baus** (Windows, Prüfbau): Gegen einen festen Ordner sind rot: fehlt, leer, anderer Ordner, derselbe Name auf anderem Laufwerk, ein längerer Name, zwei Trennzeichen am Ende, zwei Namen nur in Groß/Klein verschieden. Grün sind: Groß/Klein abweichend (Wert und Name), `\` oder `/` am Ende, der Normalfall. Gegen den Ordner des Systems gilt dasselbe. Dazu kommen zwei Fälle des Dienstes: `Starten` ohne gültiges `SystemRoot` in `lauf.env` wird zweimal mit `dienst.systemroot` abgelehnt, ohne Sitzung, Nummer und Ordner. `kind.env` ohne `SystemRoot` oder mit `C:\Temp` endet mit Exitcode 4 ohne Kind, mit `SystemRoot` startet derselbe Dienst. Die roten Fälle stehen nur in den Rust-Tests, nicht im Prüfclient.
8. **Prüfclient.** Die Windows-Kopie des Prüfclients setzt `SystemRoot` in `lauf.env` und `kind.env` jeder Startdatei aus der eigenen Umgebung (Abschnitt 6). Ein Wert im Fall wird überschrieben. `start_roh` bleibt roh.
9. **Mutanten.** Die Mutanten der Prüfung laufen in einem eigenen Satz in der Windows-VM (Abschnitt 21 Punkt 16). `rust/mutants/dienst.liste` ändert sich nicht.

## Nachtrag 26.11.2026: Ordner lesen und durchsuchen (L9)

Grundlage: Vertrag `seite`, `rust/spec/seite/OBERFLAECHE.md` Fassung 2, Abschnitt 4, Lücke L9 mit den Bedienwegen B52 (Ordner-Blatt) und B53 (Inhaltssuche). Die Ansicht liest den Arbeitsordner einer Sitzung und durchsucht seinen Inhalt. **Sicherheitsstelle, das Projekt liest sie selbst.** Gründe in Abschnitt 8 Punkt 21.

1. **Ereignisse.** Zwei neue Arten der Ansicht, in beiden Betriebsarten (mit `kind` und mit `lauf`): `{"art": "OrdnerLesen", "sitzung": <Kennung>, "pfad": <Text>}` und `{"art": "InhaltSuchen", "sitzung": <Kennung>, "muster": <Text>}`. Die Liste der erlaubten Arten aus Abschnitt 5 (DI3) wächst um diese zwei (`ERLAUBT` in `rust/crates/dienst/src/dienst.rs`); die Prüffolge von DI3 bis `feld_verboten` gilt unverändert. Beide Ereignisse gehören dem Dienst: Der Kern sieht sie nie, und sie ändern keinen Zustand.
2. **Antworten.** Nur an den Sender, als Rahmen `Nachricht` (0x06), gebaut über `json_rahmen` (DI3, Grenze `RAHMEN_MAX`):
   - `{"art": "Ordnerinhalt", "sitzung", "pfad", "eintraege": [{"name", "art": "datei" | "ordner" | "anderes", "groesse"}…], "abgeschnitten": bool, "t"}`. `pfad` ist der gesendete Text. `groesse` ist die Größe einer regulären Datei in Byte, bei jeder anderen Art `null`. `anderes` ist alles außer regulärer Datei und Ordner: ein symbolischer Link (auch auf einen Ordner), eine FIFO, ein Socket, ein Gerät. Die Einträge stehen in Bytefolge der Namen, ohne `.` und `..`.
   - `{"art": "Suchtreffer", "sitzung", "muster", "treffer": [{"pfad", "zeile", "auszug"}…], "abgeschnitten": bool, "t"}`. `pfad` ist relativ zum Arbeitsordner, Glieder mit `/` getrennt; `zeile` zählt ab 1; `auszug` ist die Zeile als UTF-8 (eine ungültige Folge wird U+FFFD), ohne `\r` am Ende, auf höchstens 200 Byte am Ende eines Zeichens gekürzt.
   - `t` ist die Uhr des Dienstes (DI7).
3. **Ablehnung.** Rahmen `Ablehnung` (0x07) nur an den Sender, die Verbindung bleibt. Die Prüfungen laufen in dieser Reihenfolge, die erste zutreffende bestimmt den Grund:
   1. `form_ungueltig`: Das Ereignis hat nicht genau die drei Schlüssel `art`, `sitzung` und `pfad` (bzw. `muster`), oder ein Wert ist kein Text.
   2. `sitzung_unbekannt`: Keine Sitzung hat diese Kennung (der Raumkern hat keine).
   3. `fremder_kundenraum`: Der Raum des Betrachters ist nicht der Kundenraum der Sitzung, so wie der Kern der Sitzung beide kennt (dieselbe Prüfung wie beim `Abo`). Kennt der Kern den Betrachter oder die Sitzung nicht, oder hat die Sitzung keinen Kundenraum, gilt das als fremd.
   4. `grenze`: `pfad` länger als 4096 Byte oder mit mehr als 64 Gliedern; `muster` länger als 256 Byte.
   5. `pfad_ungueltig`: `pfad` beginnt mit `/` (absolut), enthält NUL oder `\`, hat ein leeres Glied (auch `a//b` und `/` am Ende), ein Glied `.` oder `..` oder ein Glied, das mit einem Buchstaben und `:` beginnt (Laufwerk unter Windows). Der leere Text ist der Arbeitsordner selbst. `muster_ungueltig`: `muster` ist leer oder enthält NUL, `\n` oder `\r` (die Suche geht zeilenweise).
   6. `klasse_gesperrt`: Der Betrachter darf die Datenklasse der Sitzung nicht lesen, oder es ist nicht belegt, dass er sie lesen darf (Punkt 6).
   7. `nicht_lesbar`: Die Sitzung hat keinen Arbeitsordner, oder der Ordner (die Wurzel oder ein Glied) fehlt, ist kein Ordner oder lässt sich nicht öffnen oder auflisten. Die Wurzel selbst als symbolischer Link ist `nicht_lesbar`.
   8. `pfad_ausserhalb`: Ein Glied von `pfad` ist ein symbolischer Link, gleich wohin er zeigt (unter Windows: ein Reparse-Punkt).
   9. `plattform_gesperrt`: Das System hat keinen sicheren Weg nach Punkt 5 (Windows, Punkt 8).
4. **Arbeitsordner.** Für die Sitzung von `kind` ist es `kind.cwd` der Startdatei, für eine Sitzung von `Starten` das Feld `arbeitsordner` der Start-Struktur (Crate `start`, absolut und normalisiert). Im Bau steht er an einer Stelle: `Sitzung::arbeitsordner` (`rust/crates/dienst/src/sitzung.rs`), gesetzt beim Anlegen der Sitzung in `dienst.rs`.
5. **Sicherheitszusagen (fail closed).**
   1. Nur Pfade unterhalb des Arbeitsordners. Der Pfadtext wird vor jedem Zugriff geprüft (Punkt 3.5), und der Dateiteil prüft jedes Glied noch einmal als einfachen Namen (`loeschen::name_gut`). Der Text ist nicht das einzige Schloss.
   2. Öffnen nur über Deskriptoren: die Wurzel einmal mit `openat(AT_FDCWD, …, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC)`, jedes Glied relativ zum vorher geöffneten Ordner mit denselben Schaltern. Kein Glied ist je ein Link. Wird ein schon geöffneter Ordner gegen einen Link getauscht, bleibt der Weg im geöffneten Ordner (kein Rennen zwischen Prüfung und Öffnen). Es gibt keine Prüfung per Pfadtext gefolgt von einem `open` über den Pfad.
   3. Die Suche öffnet eine Datei relativ zu ihrem Ordner mit `O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC` (eine FIFO blockiert das Öffnen nicht) und liest sie nur, wenn `fstat` eine reguläre Datei mit genau einem Link nennt und Gerät und Inode gleich dem `statat` davor sind. Eine Datei mit zwei oder mehr Links wird nicht gelesen (ein harter Link auf eine Datei außerhalb hat dieselbe Inode). Einen Ordner betritt sie nur, wenn `fstat` des geöffneten Ordners Gerät und Inode des `statat` nennt. Links, FIFOs, Sockets und Geräte öffnet die Suche nie und folgt ihnen nie; sie sind kein Inhalt des Ordners und werden ohne Merkmal übergangen.
   4. Kein Fehler wird zu einer leeren Liste ohne Merkmal: Lässt sich die Wurzel oder der genannte Ordner nicht öffnen oder auflisten, ist das eine Ablehnung. Ein Eintrag, dessen `statat` scheitert, dessen Name kein UTF-8 ist (er ließe sich in keinem `pfad` nennen) oder der eine Grenze überschreitet, setzt `abgeschnitten` auf `true`. In der Suche gilt dasselbe für einen Ordner oder eine Datei, die sich nicht öffnen oder lesen lässt, eine Datei mit mehr als einem Link und eine Datei, deren Gerät oder Inode nach dem Öffnen abweicht.
   5. Der Dienst schreibt keinen Pfad, keinen Namen, kein Muster und keinen Treffer ins Protokoll (stderr).
6. **Datenklasse.** Eine Suche oder ein Lesen über eine Datenklasse, die der Betrachter nicht lesen darf, gibt es nicht. Der Dienst kennt heute keinen Weg zu beidem: Die Start-Struktur nennt Route und Kunden, aber nicht die Klasse des Inhalts im Arbeitsordner, und die Leseklasse einer Person (Teilvertrag `datentor person`) baut kein Crate, die Einstellungen tragen keine Leseklassen. **Darum lehnt der Dienst jedes Lesen und jede Suche mit `klasse_gesperrt` ab** (`arbeitsordner::klasse_lesbar`, fest `false`), nach den Prüfungen von Form, Sitzung, Raum und Text und vor jedem Zugriff auf das Dateisystem. Eine Quelle kommt mit einem Projektentscheid und einem Fall, der dann lesbare und gesperrte Sitzungen zeigt.
7. **Grenzen** (an einer Stelle im Bau: `GRENZEN` in `rust/crates/dienst/src/arbeitsordner.rs`):

   | Grenze | Wert | erreicht |
   |---|---|---|
   | Einträge je Ordner (Lesen und Suche) | 1000 | `abgeschnitten` |
   | Treffer je Suche | 200 | `abgeschnitten`, die Suche endet |
   | Tiefe der Suche (der Arbeitsordner ist 0) | 16 | tiefere Ordner bleiben, `abgeschnitten` |
   | Dateien je Suche | 5000 | `abgeschnitten`, die Suche endet |
   | Byte je Datei | 1 048 576 | der Anfang wird durchsucht, `abgeschnitten` |
   | Byte je Suche | 33 554 432 | die letzte Datei nur zum Teil, `abgeschnitten`, die Suche endet |
   | Laufzeit der Suche | 500 ms der Uhr des Dienstes | `abgeschnitten`, die Suche endet |
   | Länge des Auszugs | 200 Byte | gekürzt, kein Merkmal |
   | Platz der Treffer in der Antwort | 8 388 608 Byte (gezählt wie unten) | `abgeschnitten`, die Suche endet |
   | Länge von `muster` | 256 Byte | `grenze` |
   | Länge von `pfad` | 4096 Byte | `grenze` |
   | Glieder von `pfad` | 64 | `grenze` |

   Die Laufzeit misst der Dienst vor jeder Datei mit seiner Uhr (DI7). Im Prüfmodus steht die Uhr während eines Schritts still, darum greift die Laufzeit dort nie; ein Einheitstest prüft sie mit einer Uhr, die je Blick um feste Millisekunden weitergeht (`grenze_der_laufzeit_mit_der_uhr_des_dienstes`), ohne Zeitannahme. Die Antwort bleibt unter `RAHMEN_MAX`: Die Treffer einer Suche dürfen in der Antwort höchstens 8 388 608 Byte belegen, gezählt im schlimmsten Fall (jedes Byte von `pfad` und `auszug` als Escape mit sechs Byte, dazu 64 Byte je Treffer; `treffer_bytes`); ein Treffer, der darüber führt, beendet die Suche mit `abgeschnitten`. Ein `Ordnerinhalt` bleibt ohne eigene Zählung darunter (hergeleitet: 1000 Einträge mit Namen bis 1020 Byte, jedes Byte als Escape, sind weniger als 6,2 MB). Wäre eine Antwort trotzdem länger, macht `json_rahmen` daraus den `Hinweis` `nachricht_zu_gross` (DI3); ein Rahmen über `RAHMEN_MAX` geht nie hinaus.
8. **Windows.** (Ersetzt durch den Nachtrag 29.11.2026 „L9 unter Windows“ am Ende dieses Abschnitts.) `std` öffnet unter Windows eine Datei nur über ihren ganzen Pfad. Der Weg Glied für Glied relativ zu einem gehaltenen Griff (mit `FILE_FLAG_OPEN_REPARSE_POINT` und der Prüfung auf einen Reparse-Punkt je Glied) ist nicht gebaut. **Darum lehnt der Dienst unter Windows jedes Lesen und jede Suche ab** (`plattform_gesperrt`, `rust/crates/dienst/src/sys/windows.rs`); es gibt keinen Rückfall über den Pfad. Heute greift unter Windows wie überall vorher `klasse_gesperrt` (Punkt 6). Offen: der Weg über Griffe unter Windows, mit eigenem Nachtrag und Fällen.
9. **Fälle.** Außenfälle in `rust/crates/dienst/tests/faelle/` mit den Erwartungen in `tests/erwartet/`: `l9_klasse_gesperrt` (Lesen und Suche einer bekannten Sitzung im eigenen Raum, auch mit gutem `pfad`), `l9_pfad_und_muster` (die Gründe aus Punkt 3.4 und 3.5), `l9_form_und_sitzung` (`form_ungueltig`, `sitzung_unbekannt`), `l9_fremde_sitzung` (`fremder_kundenraum`) und `l9_lauf` (mit `lauf`: der Raumkern hat keine Kennung, eine gestartete Sitzung ist `klasse_gesperrt`). Einheitstests des Dateiteils in `rust/crates/dienst/src/arbeitsordner_fs.rs` (gutes Lesen, gute Suche, Link auf Datei und Ordner außerhalb, Link als Glied in der Mitte, Wurzel als Link, Rennen mit einem getauschten Ordner, harter Link, FIFO, Grenzen, unlesbare Einträge, Namen ohne UTF-8) und der Text- und Klassenprüfung in `arbeitsordner.rs`. Gutes Lesen und gute Suche gibt es nur als Einheitstest, weil Punkt 6 sie über den Socket sperrt.
10. **Geänderte Erwartungen.** Keine: Bisher waren `OrdnerLesen` und `InhaltSuchen` `art_nicht_erlaubt`; kein bestehender Fall nennt sie (hergeleitet: `grep` über `tests/faelle`).

### Nachtrag 29.11.2026: L9 unter Windows

Stand: gebaut 29.11.2026. Dieser Nachtrag ersetzt Punkt 8. Er gilt nur für Windows; unter Linux und macOS ändert sich nichts. Der Code steht ganz in `rust/crates/dienst/src/sys/windows.rs` (Modul `l9`, Abschnitt 21 Punkt 17). **Sicherheitsstelle, das Projekt liest sie selbst.**

1. **Kein `plattform_gesperrt` mehr unter Windows.** Lesen und Suche gehen unter Windows denselben Weg wie unter Unix, mit denselben Antworten, Gründen und Grenzen (Punkte 2, 3 und 7). Die Prüffolge von Punkt 3 bleibt. `klasse_gesperrt` (Punkt 6) bleibt vor jedem Zugriff auf das Dateisystem. Über den Socket ändert sich darum heute nichts, kein Fall und keine Erwartung ändert sich. Das Wort `plattform_gesperrt` bleibt in Abschnitt 8 Punkt 21; heute nennt es kein System.
2. **Wurzel.** Der Dienst öffnet den Arbeitsordner einmal über seinen Pfad, nur mit dem Recht, die Attribute zu lesen, und mit `FILE_FLAG_OPEN_REPARSE_POINT`. Ist der Griff ein Reparse-Punkt oder kein Ordner, ist die Antwort `nicht_lesbar` (wie die Wurzel als Link unter Unix). Danach öffnet er den Ordner relativ zu diesem Griff noch einmal (`NtCreateFile` mit `RootDirectory` und leerem Namen), jetzt mit den Rechten zum Auflisten und Durchqueren und ohne Sicherungsabsicht. So entscheidet die Zugriffsliste des Ordners, nie ein Sicherungsrecht wie `SeBackupPrivilege`.
3. **Glieder.** Jedes Glied öffnet der Dienst mit `NtCreateFile` relativ zum Griff des Ordners davor (`RootDirectory`), mit `FILE_OPEN_REPARSE_POINT` und `FILE_DIRECTORY_FILE`, ohne Sicherungsabsicht. Ist der geöffnete Griff ein Reparse-Punkt, ist die Antwort `pfad_ausserhalb`. Ein Reparse-Punkt ist ein symbolischer Link auf eine Datei oder einen Ordner, eine Junction, ein Einhängepunkt, ein `AF_UNIX`-Eintrag und jede andere Art mit einem Reparse-Tag. Öffnet das Glied nicht als Ordner, liest der Dienst nur seine Attribute nach, wieder ohne ihm zu folgen: ein Reparse-Punkt ist `pfad_ausserhalb`, alles andere `nicht_lesbar`. Wird ein schon geöffneter Ordner gegen eine Junction getauscht, bleibt der Weg im geöffneten Ordner. Es gibt kein Öffnen über einen zusammengesetzten Pfadtext.
4. **Glied als einfacher Name (fail closed).** Der Dateiteil prüft jedes Glied noch einmal (Punkt 5.1). Unter Windows lehnt er zusätzlich mit `pfad_ungueltig` ab: `\` (der Name wären mehrere Schritte, und nur dem letzten würde nicht gefolgt), `:` (ein Datenstrom, etwa `name:strom` oder `ordner:$I30:$INDEX_ALLOCATION`), einen Punkt oder ein Leerzeichen am Ende und die Gerätenamen von Win32 (`CON`, `PRN`, `AUX`, `NUL`, `CONIN$`, `CONOUT$`, `COM0` bis `COM9`, `LPT0` bis `LPT9`, auch mit hochgestellter Ziffer und mit Endung wie `nul.txt`). Grund: `NtCreateFile` normalisiert keinen Namen, `a.` ist dort nicht `a` und `CON` kein Gerät. Die Ablehnung macht die Antwort unabhängig davon, wie eine Schicht von Win32 den Namen liest. Diese Prüfung liegt im Dateiteil, also nach `klasse_gesperrt`; über den Socket greift heute vorher Punkt 6.
5. **Kurznamen.** Ein Kurzname (8.3, etwa `LANGER~1`) ist kein Grund für eine Ablehnung. Er nennt denselben Eintrag desselben Ordners, und die Prüfung auf einen Reparse-Punkt gilt dem geöffneten Griff, nicht dem Namen. Ein Kurzname eines Ordners liest also diesen Ordner, ein Kurzname einer Junction ist `pfad_ausserhalb`. Eine Ablehnung bräuchte je Glied eine Abfrage des langen Namens und brächte keinen Schutz dazu.
6. **Auflisten.** Die Einträge kommen aus `GetFileInformationByHandleEx` mit `FileIdBothDirectoryInfo` am Griff des Ordners, in Stücken von 64 KiB. Die Art folgt den Attributen des Eintrags: ein Reparse-Punkt oder ein Gerät ist `anderes`, ein Ordner `ordner`, alles andere `datei` mit `EndOfFile` als `groesse`. Ein Name, der kein gültiges UTF-16 ist (etwa ein einzelnes Surrogat), fehlt und setzt `abgeschnitten`, wie ein Name ohne UTF-8 unter Unix. Die Reihenfolge ist die Bytefolge der Namen in UTF-8. Kurznamen und Datenströme stehen nie in der Liste.
7. **Suche.** Die Suche öffnet jeden Eintrag relativ zum Griff seines Ordners mit dem Namen aus der Liste. Eine Datei liest sie nur, wenn ihr Griff kein Reparse-Punkt und kein Ordner ist, genau einen Link hat (`NumberOfLinks`, ein harter Link auf eine Datei außerhalb ist dieselbe Datei) und Volume und Datei-Kennung gleich denen aus der Liste ihres Ordners sind. Einen Ordner betritt sie nur unter derselben Prüfung von Volume und Kennung. Sie liest nur den unbenannten Datenstrom einer Datei. Reparse-Punkte öffnet sie nie. Jede Abweichung setzt `abgeschnitten`, wie unter Unix (Punkt 5.4). FIFOs gibt es im Dateisystem von Windows nicht.
8. **Rechte.** Unterhalb des ersten Öffnens der Wurzel öffnet der Dienst nichts mit Sicherungsabsicht. Ein erhöhter Administrator mit aktivem `SeBackupPrivilege` liest darum einen Ordner oder eine Datei ohne Eintrag für sich nicht; die Antwort ist `nicht_lesbar` oder `abgeschnitten` wie für einen gewöhnlichen Benutzer. Das ist strenger als `root` unter Unix und als der Socket in Abschnitt 21 Punkt 4 (a).
9. **`unsafe`.** Vier neue Blöcke im Bau (`NtCreateFile`, die Übernahme seines Griffs, `GetFileInformationByHandle`, `GetFileInformationByHandleEx` beim Auflisten) und zwei in den Fällen (`GetShortPathNameW`, `DeviceIoControl`), je mit SAFETY-Kommentar, alle in `src/sys/windows.rs`. Ob der Status von `NtCreateFile` einen Griff gab, entscheidet die sichere Funktion `ist_griff`; erst danach übernimmt der Block den Griff. Es kommt kein Paket hinzu; `ntdll.dll` lud die Programmdatei schon (Abschnitt 21e Punkt 4).
10. **Fälle.** Unit-Tests im Modul `l9` von `src/sys/windows.rs` (Abschnitt 21 Punkt 17): dieselben Fälle wie in `arbeitsordner_fs.rs` unter Unix (gutes Lesen, gute Suche, Link auf Datei und Ordner außerhalb, Wurzel als Link, fehlend und Datei, einfache Glieder, Rennen mit einem getauschten Ordner und mit einem getauschten Eintrag, harter Link, alle Grenzen, unlesbare Einträge, Namen ohne gültiges UTF-16) und dazu für Windows: Junction als Glied, in der Mitte, als Wurzel und in der Suche; Einhängepunkt; Kurzname eines Ordners und einer Junction; Punkt und Leerzeichen am Ende; Gerätenamen als Glied und eine Datei mit dem Namen `CON`; Datenstrom einer Datei und eines Ordners samt `$I30`; ein Ordner und eine Datei, die zwischen Liste und Öffnen an Ort und Stelle zum Reparse-Punkt werden (dieselbe Datei-Kennung, `FSCTL_SET_REPARSE_POINT`); ein offener Ordner, den andere weiter auflisten und verschieben können; eine Datei, die sich nicht auflisten lässt; mehr Einträge als ein Puffer hält; ein kaputter Puffer; der Status von `NtCreateFile` (`nur_ein_erfolg_mit_griff_ist_ein_griff`: ein Fehler oder eine Warnung ist nie ein Griff, auch wenn die Variable einen hält; ein Erfolg, auch ein informativer Status wie `STATUS_OPLOCK_BREAK_IN_PROGRESS`, mit Griff ist dieser Griff; ein Erfolg ohne Griff ist keiner). Den Einhängepunkt setzt der Fall mit `FSCTL_SET_REPARSE_POINT` (Tag `IO_REPARSE_TAG_MOUNT_POINT`, Ziel `\??\Volume{…}\`), dem Reparse-Punkt, den `mountvol` schreibt, und prüft vorher, dass er zum Volume führt. Die Fälle brauchen NTFS, ein Konto, das symbolische Links anlegen darf (`SeCreateSymbolicLinkPrivilege` oder der Entwicklermodus), und für den Einhängepunkt ein Konto mit Adminrechten (Punkt 13). Außenfälle kommen nicht hinzu, weil Punkt 6 jedes Lesen über den Socket sperrt.
11. **Gegenproben** (je eine Fassung von `src/sys/windows.rs` mit einer gezielten Lücke, als Testprogramm in der Windows-VM, nur die Fälle von `l9`). Jede macht mindestens einen Fall rot: Ohne `FILE_OPEN_REPARSE_POINT` folgt der Gang einer Junction (`eine_junction_ist_ausserhalb_auch_in_der_mitte_und_in_der_suche`, die Junction `j` listet den Ordner außerhalb). Eine Sperre über den langen Namen in der Liste statt über den Griff lässt einen Kurznamen der Junction durch (`ein_kurzname_bleibt_im_ordner`). Ohne die Prüfung von `NumberOfLinks` liest die Suche einen harten Link auf eine Datei außerhalb (`die_suche_oeffnet_keinen_harten_link_auf_eine_datei_draussen`). Ohne den Vergleich von Volume und Datei-Kennung liest die Suche einen getauschten Eintrag (`rennen_ein_eintrag_wird_zwischen_liste_und_oeffnen_getauscht`). Ein Öffnen über den ganzen Pfadtext macht 11 Fälle rot. Ein Glied mit `:` ist doppelt gesperrt: in `glied_gut` und in `name_gut` von `loeschen_windows.rs`. Öffnet die Gegenprobe nur das erste Schloss, bleibt jeder Fall grün; öffnet sie beide, listet `dd:$I30:$INDEX_ALLOCATION` den Ordner `dd` (`kein_alternativer_datenstrom`).
12. **Messung (29.11.2026, Windows 11 Build 26300 in einer VM, NTFS mit Kurznamen, erhöhtes Konto mit aktivem `SeBackupPrivilege`, `SeRestorePrivilege` und `SeCreateSymbolicLinkPrivilege`).** Die 30 Fälle von `l9` sind grün, ebenso alle 146 Unit-Tests des Crates (die Prüfungen der Quellen und der Fälle von `regelebenen` sind beim Übersetzen eingebettet und brauchen keinen Quellordner). Mutanten der neuen Funktionen (cargo-mutants listet sie, jeder Mutant ist ein eigener Kreuzbau, Lauf in der VM mit Frist 120 s): 160 Mutanten, 8 nicht übersetzbar, 138 gefangen, 1 über die Frist (`pos *= weiter`, eine Schleife ohne Ende), 13 überlebt, alle gleichwertig. Zwölf machen `|` zu `^` auf Konstanten mit getrennten Bits, das gibt denselben Wert. Einer setzt beim ersten Öffnen der Wurzel kein Recht (`FILE_READ_ATTRIBUTES & SYNCHRONIZE` ergibt 0): Ein Griff ohne Recht erlaubt nach der Dokumentation von `CreateFileW` das Abfragen der Attribute, und als `RootDirectory` braucht er kein Recht; verweigert die Zugriffsliste das Lesen der Attribute, scheitert das zweite Öffnen, das dieses Recht verlangt, und die Antwort bleibt `nicht_lesbar`. Er überlebt im erhöhten und im gewöhnlichen Konto (Punkt 13). Die Entscheidung, ob ein Status von `NtCreateFile` einen Griff gab, steht in `ist_griff`; ihre fünf Mutanten sind gefangen. Außenfälle unter Windows (Prüfbau, drei Läufer, drei Läufe bei wechselnder Last des Wirts): 309, 307 und 306 grün von 332, je 4 nicht anwendbar. Außer den Fällen aus Abschnitt 21d Punkt 6 war in zwei Läufen je ein anderes Paar rot (`di12_ende_aufraeumen` mit `di3_ablehnung_nur_sender`, `di12_sende_pid_link` mit `di1_start_groesse_1000`). Gegenmessung allein, mit einem Läufer, abwechselnd mit einem Prüfbau von `development` ohne diesen Nachtrag und mit diesem Bau: je Paar drei Läufe je Bau, alle vier Fälle in 12 von 12 Ergebnissen je Bau grün. Hergeleitet: Die Fälle erreichen L9 nicht, denn über den Socket greift vorher Punkt 6.
13. **Konto ohne Adminrechte (gemessen am 29.11.2026, dieselbe VM, lokales Konto nur in der Gruppe Benutzer, Integritätsstufe mittel, ohne `SeBackupPrivilege`, `SeRestorePrivilege` und `SeCreateSymbolicLinkPrivilege`, angemeldet über ssh mit Schlüssel).** Ohne Entwicklermodus sind 25 der 30 Fälle von `l9` grün. Rot sind nur Fälle, deren Aufbau ein Recht braucht, das das Konto nicht hat: vier legen einen symbolischen Link an (Fehler 1314, `gutes_lesen`, `ein_link_auf_einen_ordner_draussen_ist_ausserhalb`, `ein_link_auf_eine_datei_draussen_wird_nie_gelesen`, `die_wurzel_als_link_oder_junction_wird_nicht_geoeffnet`), einer den Einhängepunkt. Mit Entwicklermodus sind 29 von 30 grün. Der Einhängepunkt bleibt rot: Das Konto setzt den Reparse-Punkt, aber das System folgt ihm nicht zum Volume; `mountvol` braucht Adminrechte. Ein Konto ohne Adminrechte kann also keinen Einhängepunkt anlegen, über den es aus dem Arbeitsordner hinaus käme. Offen ist der Fall mit einem Einhängepunkt, den ein Administrator in den Arbeitsordner eines gewöhnlichen Kontos legt. Die Fälle mit Zugriffslisten (`unlesbare_eintraege_markieren_die_antwort`) und alle übrigen geben dieselben Antworten wie im erhöhten Konto. Die 13 überlebenden Mutanten und die fünf von `ist_griff` geben unter diesem Konto dieselben Ergebnisse wie im erhöhten.
14. **Grenzen (Projektentscheid 29.11.2026).** (a) **Ungemessen:** ein Einhängepunkt, den ein Administrator in den Arbeitsordner eines Kontos ohne Adminrechte legt. Hergeleitet antwortet der Dienst dort wie im erhöhten Konto mit `pfad_ausserhalb`, weil die Prüfung dem Reparse-Attribut des geöffneten Griffs gilt und nicht dem Konto. Die nächste Messrunde unter Windows (Testrechner oder VM) misst diesen Fall mit: Aufbau als Administrator, Prüfung als gewöhnliches Konto. (b) **ReFS (hergeleitet, nicht gemessen):** Punkt 7 vergleicht Volume und die 64 Bit der Datei-Kennung (`BY_HANDLE_FILE_INFORMATION`, `FileId` aus `FileIdBothDirectoryInfo`). ReFS vergibt 128 Bit lange Kennungen; dort können zwei Einträge in den unteren 64 Bit theoretisch zusammenfallen, und der Vergleich hielte einen getauschten Eintrag dann für denselben. Für NTFS, das Dateisystem des Pilots, gilt das nicht. Unter ReFS ist L9 darum nicht zugesagt.

## Nachtrag 26.11.2026: Oberfläche L1, L2, L3, L5, L6, L11

Grundlage: Vertrag `seite`, `rust/spec/seite/OBERFLAECHE.md` Fassung 2, Abschnitt 4 (Lücken L1 bis L11), und der Nachtrag gleichen Namens im
Vertrag `zustandskern` (R-L1, R-L2, R-L6). Die neuen Regeln heißen DI-L1, DI-L2, DI-L3, DI-L5, DI-L6 und DI-L11. Wo dieser Abschnitt nichts
sagt, gelten DI1 bis DI12 und die Abschnitte 15 bis 21c unverändert. L4 und L10 legen die Verträge `regelebenen`, `einstellungen` und `start` fest;
der Dienst reicht ihre Nachrichten nur durch. L9 steht in einem eigenen Nachtrag.

**Ablage der Fälle.** Fälle, für die der Code noch fehlt, liegen in `rust/crates/dienst/tests/faelle-ausstehend/` mit den Erwartungen in
`rust/crates/dienst/tests/erwartet-ausstehend/`. Der Läufer `faelle.rs` liest sie nicht. Der Bau einer Regel verschiebt ihre Fälle nach `faelle/`
und `erwartet/`; ein Fall mit demselben Namen ersetzt dann den alten. Fälle, die der heutige Code besteht, liegen gleich in `faelle/`.

**Ereignisse des Dienstes.** `Umbenennen`, `Loeschen`, `Fortsetzen` und `Wiederbeleben` sind wie `Starten` und `Beenden` Ereignisse des Dienstes
(DI12 Punkt 3): Der Kern sieht sie nie, sie gibt es nur mit `lauf`. Ohne `lauf` ist jedes von ihnen der Fehler `art_nicht_erlaubt` (DI3), die
Verbindung endet. Im Lauf ist auch `Freigabe` ein Ereignis des Dienstes (DI-L6). Die Liste `ERLAUBT` (DI3) bleibt die Liste der Ereignisse, die zum
Kern gehen.

### DI-L1 Worker (L1)

1. **Was ein Worker ist.** Ein Worker ist eine Sitzung von `Starten`, die einen Orchestrator nennt. Das Ereignis `Starten` erlaubt dazu zwei
   Schlüssel neben `start`: `orchestrator` (die Kennung einer Sitzung dieses Dienstes) und `rolle` (eine Kennung, Vorgabe `worker`; nur zusammen mit
   `orchestrator`). Die Start-Struktur ändert sich dadurch nicht. Jeder andere Schlüssel bleibt `start_form`.
2. **Prüfung** direkt nach Punkt 3.1 von DI12 (Form der Start-Struktur) und vor Punkt 3.2, in dieser Reihenfolge, jede Ablehnung mit `grund`, `code`
   und `text` wie bei `Starten`:
   - `orchestrator` ist kein Text in Kennungsform, oder `rolle` steht ohne `orchestrator` oder ist keine Kennung: `start_form`.
   - Die Kennung steht nicht in der `Sitzungsliste`: `orchestrator_unbekannt` („Orchestrator unbekannt“).
   - Die Sitzung ist beendet: `orchestrator_beendet` („Orchestrator ist beendet“).
   - Die Sitzung ist selbst ein Worker: `orchestrator_ist_worker` („Orchestrator ist selbst ein Worker“). Es gibt nur eine Ebene.
   - Der `kunde` der Start-Struktur ist ein anderer als der des Orchestrators (auch `null` gegen einen Kunden): `orchestrator_fremder_kunde`
     („Kunde weicht vom Orchestrator ab“). Grund: kein Übertrag zwischen Kundenräumen (A53).
   - Die Start-Struktur trägt kein Modell (nur `copilot` darf es weglassen, dann wählt die CLI): `worker_ohne_modell` („Worker braucht ein
     Modell“), vor dem Laden der Einstellungen (Nachtrag 28.11.2026; Vertrag 1, Abschnitt „Modell oder Effort beim Worker nicht wählbar“).
     Grund: Ein Worker braucht immer ein Modell; ohne `orchestrator` bleibt der Weg ohne Modell offen.
3. **Nachricht `Agenten` im Lauf.** Der Raumkern hat keine Worker. Der Dienst schickt darum seine eigene Nachricht an der Stelle der des Raumkerns,
   wie bei der `Sitzungsliste` (DI12 Punkt 2):
   `{"art": "Agenten", "agenten": [{"worker", "sitzung", "rolle", "modell", "zustand", "nr", ("code")} …]}` in der Reihenfolge des Starts.
   `worker` ist die Kennung der Sitzung des Workers, `sitzung` die des Orchestrators, `modell` der Text der Start-Struktur, `zustand` `laeuft`
   oder `beendet` (mit `code` wie in der `Sitzungsliste`), `nr` die Rasternummer wie in der `Sitzungsliste`.
4. **Wann.** Beim Verbinden an der Stelle der Nachricht des Raumkerns (nach `Anfragen`, vor `Startwahl`). Danach nur, wenn sich die Liste der Worker
   geändert hat: Start oder Ende eines Workers, Löschen, Fortsetzen, neue Rasternummer. Sie kommt dann direkt nach der `Sitzungsliste` derselben
   Änderung. Ohne Worker ändert sich nichts: Die Liste bleibt `[]` wie die des Raumkerns, kein bestehender Fall ändert sich durch diesen Punkt.
5. `Agentenzustand` gibt es im Lauf nicht. Der Dienst schickt immer die ganze Liste.
6. Ein Worker zählt zu den 8 laufenden Sitzungen (DI12 Punkt 3.3). Das Ende des Orchestrators beendet keinen Worker.
7. **Wie ein Worker entsteht** (Nachtrag 27.11.2026, DI-E3): Im Pilot startet ein Mensch einen Worker im Fenster „Sitzungen“ mit Bezug auf
   einen Orchestrator, also mit `Starten` samt `orchestrator` und `rolle`. Fordert später ein Agent im Einschluss einen Worker über den Meldeweg
   von `lauf` an, ist das nur eine Anfrage an die Stelle; erst nach „frei“ startet der Dienst den Worker auf diesem Weg, und der Agent erreicht
   den Dienst nie direkt (Nachtrag „Kanal zur Stelle (L6, Nr. 98)“).

### DI-L2 Mehrere Abos je Betrachter (L2)

1. Ein `Abo` gilt je `sitzung`, nicht je Rasternummer. Grund: Die Rasternummer wird nach P25 neu vergeben, die Kennung nie. Die Rasterrahmen tragen
   die Nummer; welche Sitzung sie meint, sagt das Feld `nr` der letzten `Sitzungsliste` (Abschnitt 19 Punkt 8).
2. Ein Betrachter hält mehrere Abos zugleich, je sichtbarem Pane eines, jedes mit seiner Größe aus `Abo` und `Groesse`. So war es schon (DI12 Punkt 2
   und 7); dieser Punkt schreibt es fest. Es gelten `zustandskern` R-L2 Punkte 1 bis 6 je Kern der Sitzung.
3. **Die PTY einer Sitzung folgt nur dem Betrachter mit der letzten Eingabe in dieser Sitzung** (Vertrag `seite` SE2 Punkt 7). Eine Eingabe in einem
   Pane setzt die PTY dieses Panes auf die Größe, die der Betrachter für dieses Pane gemeldet hat. Die anderen Panes behalten ihre Größe.
4. **Je Raster:** Abzug, Folge der Stände, Bündelung, Rückstand, Dialog, Zwischenablage und Cursor, im Kern der Sitzung. **Je Betrachter
   gemeinsam:** die eine Verbindung mit einem Deflate-Kontext (`RA`), die eine Warteschlange und ihre Obergrenze (DI5) und `ausstehend`.
5. Eine eigene Obergrenze der Abos gibt es nicht. Sie ist durch die Rasternummern begrenzt: Ein `Abo` an auf eine Sitzung ohne Nummer ergibt
   `sitzung_ohne_nummer` (Abschnitt 19 Punkt 6), also höchstens 256 Abos je Betrachter.
6. `Loeschen` einer Sitzung beendet jedes Abo auf sie (DI-L3 Punkt 5).

### DI-L3 Umbenennen, Fortsetzen, Wiederbeleben, Löschen (L3)

Gemeinsam: Das Ereignis hat genau die genannten Schlüssel, `sitzung` ist Text. Sonst `Ablehnung <name>_form` (`umbenennen_form`, `loeschen_form`,
`fortsetzen_form`, `wiederbeleben_form`). Eine unbekannte Sitzung ergibt `sitzung_unbekannt`. Die Antwort ist die neue `Sitzungsliste` an alle,
dahinter `Agenten`, wenn sich die Liste der Worker geändert hat (DI-L1 Punkt 4). Eine Ablehnung geht nur an den Sender. `Umbenennen` und
`Loeschen` tragen in der Ablehnung nur `grund` (wie `Beenden`), `Fortsetzen` und `Wiederbeleben` `grund`, `code` und `text` (wie `Starten`).

1. **`Umbenennen`** `{"art": "Umbenennen", "sitzung": "<id>", "name": "<name>"}`. `name` ist ein Text mit 1 bis 64 Zeichen (Unicode-Skalarwerte),
   ohne Zeichen unter 0x20 und von 0x7f bis 0x9f, ohne Leerraum am Anfang und am Ende. Sonst, auch bei einem `name`, der kein Text ist,
   `name_ungueltig`. Erlaubt für laufende und beendete Sitzungen, auch für die Sitzung aus `kind`. Wirkung: `name` in der Liste und im Bestand
   (DI-L5). Ein Name muss nicht eindeutig sein.
2. **`Fortsetzen`** `{"art": "Fortsetzen", "sitzung": "<id>"}`. Prüffolge: Form; unbekannt: `sitzung_unbekannt`; die Sitzung läuft:
   `sitzung_laeuft`; sie ist schon fortgesetzt (`fortgesetzt_als` steht): `schon_fortgesetzt`; der Dienst hat keine Start-Struktur für sie (die
   Sitzung aus `kind`): `nicht_fortsetzbar`. **Nachtrag 27.11.2026:** Ebenso `nicht_fortsetzbar` ist eine Sitzung, deren gespeicherte
   Start-Struktur die Fassung 1 hat. Eine Sitzung der Fassung 1 hat kein Gespräch, das sich fortsetzen ließe (Vertrag `start`, Abschnitt „Fortsetzen in
   „Lauf starten““, Absatz „Vorgänger der Fassung 1“, Entscheid des Orchestrators vom 27.11.2026). Die Antwort kommt nach den Prüfungen davor und vor
   jedem Ordner, ohne Startdatei und ohne Nummer; Fall `dil3_fortsetzen_fassung1`, Mutant `fortsetzen_fassung1_ok`. Sonst gilt der Weg von `Starten` ab Punkt 3.1 mit der gespeicherten Start-Struktur und mit dem Orchestrator und der Rolle der
   alten Sitzung: dieselben Prüfungen mit den Einstellungen von jetzt, dieselbe Zahl, eine neue Kennung `s-<n>`, ein neuer Ordner, ein neues Kind.
   In `start.json` stehen dazu `sitzung` (die neue Kennung) und **`fortsetzung_von`** (die alte Kennung). Den Harness auf das alte Gespräch zu
   setzen, ist Sache von „Lauf starten“ (Vertrag `start`). Die alte Sitzung bekommt `fortgesetzt_als`, die neue `fortsetzung_von` und den Namen der
   alten. Antwort wie bei `Starten`: die Liste an alle, dann `Gestartet` an den Sender.
   **Nachtrag 27.11.2026 (Projektentscheid, 27.11.2026):** Endet die neue Sitzung mit einem Grund von `lauf` vor jedem Kind, nimmt der Dienst
   `fortgesetzt_als` von der alten Sitzung in Liste und Bestand wieder weg. Ein Grund von `lauf` ist eine gültige Zeile auf `meldung.sock`
   (Abschnitt 18 Punkt 5), etwa 66 `lauf.fortsetzung_fehlt`, 65 `lauf.fortsetzung_kaputt`, 65 `lauf.fortsetzung_fremd`,
   69 `lauf.fortsetzung_unmoeglich`, 73 `lauf.sitzung_belegt` oder der vorübergehende Grund 69 `lauf.modellweg_nicht_bereit`. `lauf` schreibt eine
   solche Zeile nur vor dem Trampolin; nach dem Start des Harness endet die Verbindung ohne Daten. Grund: Nach Vertrag `start` (Schritte 5d und 8)
   liegt das Gespräch dann noch unter der alten Kennung, denn jeder Fehler vor dem Umbenennen endet davor, und nach dem Umbenennen benennt `lauf` vor
   dem `exec` bestmöglich zurück. `fortsetzung_von` der neuen Sitzung bleibt. Die alte Sitzung lässt sich danach erneut fortsetzen. Eine ungültige
   Zeile (`lauf.meldung_ungueltig`) und ein Ende ohne Zeile zählen nicht, denn dann ist offen, ob ein Kind lief: `fortgesetzt_als` bleibt (fail
   closed). Endet die neue Sitzung, nachdem ihr Kind lief, bleibt alles wie zuvor. Für `Wiederbeleben` gilt dasselbe. Fall
   `dil3_fortsetzen_ohne_kind` (sichtbar `Fortsetzen` mit 66, verdeckt `Wiederbeleben` mit 65), Mutant `fortgesetzt_bleibt_ohne_kind`. Prüfmittel:
   der Plan `melden` des festen Kindes `lauf` (`code`, `grund`) schreibt die Zeile `<code> <grund>` auf `meldung.sock` und endet mit `code`. Die
   Referenz hat keinen Meldekanal (Abschnitt 18 Punkt 7); sie nimmt den Grund aus demselben Plan, wenn der Code des Endes der Code des Plans ist.
3. **`Wiederbeleben`** `{"art": "Wiederbeleben", "sitzung": "<id>"}`. Wie `Fortsetzen`, aber nur für eine abgestürzte Sitzung (`abgestuerzt` true,
   DI-L5 Punkt 2), sonst `nicht_abgestuerzt`. Prüffolge: Form, unbekannt, läuft (`sitzung_laeuft`), nicht abgestürzt, dann wie `Fortsetzen`.
4. **`Loeschen`** `{"art": "Loeschen", "sitzung": "<id>", "bestaetigung": "<id>"}`. Prüffolge: Form (Schlüssel nur `art`, `sitzung` und
   `bestaetigung`, `sitzung` ein Text); unbekannt: `sitzung_unbekannt`; die Sitzung aus `kind`: `nicht_loeschbar`; die Sitzung läuft:
   `sitzung_laeuft`; `bestaetigung` fehlt oder ist nicht genau die Kennung: `bestaetigung_fehlt`; die Sitzung ist Orchestrator eines laufenden
   Workers: `worker_laeuft`.
   Seit dem 16.12.2026 darf zusätzlich der Schlüssel `verlust` (ein Text) stehen: die zweite, eigene Bestätigung eines Verlusts nach Punkt 9 des
   Nachtrags „Eigener Ordner des Agenten“ (Entscheid des Orchestrators, 15.12.2026); ein anderer Typ ist `loeschen_form`. alt: „Schlüssel nur `art`,
   `sitzung` und `bestaetigung`“ ohne diese Ausnahme.
5. **Was `Loeschen` entfernt:** den Eintrag in der Liste und im Bestand mit Name, Ordner, Projekt, Code und gespeicherter Start-Struktur; den Kern und
   den Träger der Sitzung; jedes Abo auf sie (die Betrachter bekommen keinen Rahmen dieser Nummer mehr, die Nummer ist frei); die Einträge der beendeten
   Worker dieses Orchestrators; das Gespräch des Harness unter `lauf.gespraeche` für jeden dieser Einträge (Nachtrag 27.11.2026, DI-E4).
   **Was `Loeschen` nie entfernt:** den Arbeitsordner und alles darin; die Ordner und Dateien von „Lauf starten“ (`lauf.sitzungen`, `lauf.ziellisten`,
   `lauf.laufzeit`, Marker); die Protokollkette; den Zustand der Stelle und des Halters; Dateien außerhalb des Ordners des Dienstes, außer dem Gespräch
   nach DI-E4. Den Ordner der Sitzung im Ordner des Dienstes gibt es dann schon nicht mehr (DI12 Punkt 12). Die Kennung wird nie wieder vergeben.
   **Nachtrag 27.11.2026:** Löscht `Loeschen` eine Folgesitzung, bleibt `fortgesetzt_als` an ihrer alten Sitzung stehen, auch mit der gelöschten
   Kennung. Ein `Fortsetzen` der alten Sitzung ergibt weiter `schon_fortgesetzt`, denn ihr Gespräch ist mit der Folgesitzung entfernt (DI-E4).
   **Löschen ist endgültig:** Danach ergeben `Fortsetzen`, `Wiederbeleben`, `Umbenennen` und `Abo` `sitzung_unbekannt`.
   **Schutz gegen ein Versehen:** nur für beendete Sitzungen; die Bestätigung muss die Kennung wiederholen, die Ansicht schickt sie erst nach ihrer
   Rückfrage (Vertrag `seite`, B16); ein Ereignis löscht genau eine Sitzung, es gibt kein Sammellöschen.

### DI-L5 Sitzungsliste und Bestand (L5)

1. **Neue Felder** jedes Eintrags der `Sitzungsliste` im Lauf (DI12 Punkt 5):
   - `name`: der Name aus `Umbenennen`, sonst der Name aus der Start-Struktur, sobald der Vertrag `start` ihn führt (L10), sonst `""`.
   - `ordner`: `arbeitsordner` der Start-Struktur; `""` für die Sitzung aus `kind`.
   - `projekt`: der Anzeigename, der letzte Bestandteil von `ordner` (`/home/a/kunde-x` ergibt `kunde-x`); `""`, wenn `ordner` leer oder `/` ist.
     **Nachtrag 30.11.2026 (Projektentscheid, 30.11.2026), Windows:** Unter Windows trennen `\` und `/` die Bestandteile; ein Trenner am Ende zählt nicht (`C:\home\a\kunde-x\` ergibt `kunde-x`, `C:\a/b` ergibt `b`, `D:\p` ergibt `p`). Ein Ordner nur aus Laufwerk und Trenner (`C:\`) ergibt `""` wie `/`. Unter Linux und macOS trennt nur `/`; `\` bleibt ein Zeichen des Namens (`/home/a\b` ergibt `a\b`). Der Code für Windows steht in `src/sys/windows.rs` (Abschnitt 21 Punkt 17).
   - `abgestuerzt` (Wahrheitswert): nur bei `beendet`, Regel in Punkt 2.
   - `fortsetzung_von` und `fortgesetzt_als` (Kennungen): nur, wenn sie bestehen (DI-L3).
   Die Reihenfolge der Einträge bleibt die des Starts; Einträge aus dem Bestand stehen vorn in ihrer gespeicherten Reihenfolge.
2. **`abgestuerzt`** ist wahr, wenn die Sitzung von selbst endete (nicht durch `Beenden`, nicht durch das Dienstende) und ihr Code nicht 0 ist, oder
   wenn sie beim Ende des vorigen Laufs des Dienstes noch lief (Punkt 4). Sonst ist es falsch. **Beim Dienstende** (SIGTERM, SIGINT) setzt der Dienst
   jede laufende Sitzung im Bestand auf `beendet` mit `grund` `dienst.ende` und `abgestuerzt` false und schreibt den Bestand, bevor er die Kinder
   beendet. Nur ein Dienst, der ohne geordnetes Ende stirbt, hinterlässt Einträge mit `laeuft`.
3. **Bestand.** Neuer optionaler Schlüssel `lauf.bestand` der Startdatei: ein absoluter Pfad, geprüft wie `lauf.einstellungen`. Der Elternordner muss
   beim Start nach DI2 Punkte 1 bis 3 geprüft sein (Ordner, kein Link, Besitzer der effektive Benutzer, Modus genau 0700), sonst Exitcode 3. Nach jeder
   Änderung der Liste (Start, Ende, `Umbenennen`, `Fortsetzen`, `Wiederbeleben`, `Loeschen`, Wegfall nach P26) schreibt der Dienst die Datei neu:
   eine neue Datei `<bestand>.neu.<pid>` exklusiv mit Modus 0600, ohne einem Link zu folgen, `fsync`, Umbenennen auf `<bestand>`, `fsync` des
   Ordners. Ein Rest `<bestand>.neu.<pid>` eines abgestürzten Laufs stört nicht; der Dienst löscht ihn nicht.
   Gelingt das nicht, bleibt die alte Datei, und der Dienst schreibt eine Zeile `wb-dienst: bestand nicht geschrieben: <code>` nach stderr, ohne
   Inhalt. Inhalt: `{"fassung": 1, "gestartet": <Zahl der vergebenen Kennungen>, "sitzungen": [{"id", "harness", "modell", "route", "kunde",
   "name", "ordner", "projekt", "zustand", ("code"), ("grund"), ("abgestuerzt"), ("orchestrator"), ("rolle"), ("fortsetzung_von"),
   ("fortgesetzt_als"), "start"} …]}` mit `start` als Start-Struktur der Anfrage. Nie darin: Zeilen, Titel, Eingaben, Zwischenablage, Pfade der
   Startdatei. Höchstens 256 beendete Einträge wie in der Liste (P26) und höchstens 4 194 304 Byte.
4. **Nach einem Neustart** liest der Dienst den Bestand einmal beim Start. Er muss eine reguläre Datei sein, kein Link, mit Besitzer der effektive
   Benutzer und Modus 0600, mit höchstens 4 194 304 Byte und gültiger Form; sonst Exitcode 2 mit einer Zeile (fail closed: der Dienst ersetzt nie eine
   Datei, die er nicht lesen kann). Fehlt die Datei, ist die Liste leer. Jeder Eintrag kommt als `beendet` in die Liste, mit `nr` `null` (das Bild ist
   weg; ein `Abo` ergibt `sitzung_ohne_nummer`). Ein Eintrag, der `laeuft` war, wird `beendet` mit `abgestuerzt` true, ohne `code`, mit `grund`
   `dienst.neustart`. `dienst.gestartet` ist danach das Größere aus `gestartet` und der höchsten Nummer der Kennungen; DI12 Punkte 13 und 15 gelten
   weiter. Eine Start-Struktur aus dem Bestand durchläuft bei `Fortsetzen` alle Prüfungen von `Starten`; der Bestand gibt keinem Inhalt mehr Recht als
   eine neue Anfrage. Der Kern einer Sitzung aus dem Bestand gilt als beendet: Er lehnt Eingaben mit `sitzung_beendet` ab.
   Reihenfolge der Exitcodes: Der Dienst liest den Bestand nach der Prüfung der Rechte (DI2). Ein ungültiger Bestand in einem Ordner mit falschen
   Rechten ergibt also 3, nicht 2.

### DI-L6 Freigabe im Lauf (L6)

1. **Stand vor diesem Nachtrag (Fall `dil6_heute` in `faelle/`):** Im Lauf geht `Freigabe` an den Kern der genannten Sitzung (DI12 Punkt 7). Ohne `sitzung` antwortet
   der Dienst `sitzung_unbekannt`. Der Kern einer Sitzung bekommt nie ein Ereignis `Anfrage`, denn der Dienst hat keine Verbindung zur Stelle, und er
   gibt `an_stelle` nicht weiter (Abschnitt 5, letzter Punkt). Eine Freigabe erreicht also weder die Stelle noch den Hub noch den Halter.
2. **Neuer Schlüssel `lauf.stelle`** der Startdatei: `{"kanal": "<Kanalname>", "ordner": "/abs/pfad"}` (`ordner` nur unter Unix). Der Dienst spricht
   die Stelle als Client von `peerkanal` mit der erwarteten Kennung des eigenen Benutzers an und ist für sie der Aufrufer `mensch` (Vertrag `stelle`,
   Abschnitt 3).
3. **Anfragen holen.** Solange ein Betrachter verbunden ist, fragt der Dienst je Sekunde `mcp.offene`. Jede offene Anfrage, deren `sitzung` eine Sitzung
   dieses Dienstes ist und die der Kern noch nicht kennt, gibt er dem Kern dieser Sitzung als Ereignis `Anfrage` mit `id`, `sitzung`, `werkzeug`,
   `vorschau` und `frist` (die Frist in der Uhr des Dienstes: jetzt plus der Rest bis `frist_bis_ms`).
   Ein Eintrag mit `sitzung` `null` (eine Anfrage ohne Sitzung, Vertrag `stelle` 4.3) gehört keinem Kern dieses Dienstes: Der Dienst liest ihn in voller Form, lässt ihn
   aber einzeln aus; die übrigen Einträge bleiben, und eine Freigabe für ihn ergibt `anfrage_unbekannt`. Jede andere Form von `sitzung` (keine Kennung, kein Text,
   fehlendes Feld) macht die ganze Antwort weiter ungültig.
4. **`Freigabe`** `{"art": "Freigabe", "anfragen": [<id>], ("entscheidung"), ("begruendung")}`, ohne `sitzung` und ohne `nachweis`; jeder andere
   Schlüssel, auch `sitzung`, und eine Liste `anfragen`, die nicht nur Texte trägt, ergeben `ereignis_ungueltig`. Den Nachweis bildet der Dienst,
   nie die Ansicht (Nachtrag „Kanal zur Stelle (L6, Nr. 98)“, Punkt 17; geändert am 27.11.2026). Prüffolge, in beiden Betriebsarten: zuerst DI3
   (Art erlaubt, `t`, `betrachter`, und `feld_verboten` auch für `nachweis`, `wer`, `konto`, `person`, `uid` und `sid`, auf beiden Wegen,
   siehe Nachtrag „Kanal zur Stelle (L6, Nr. 98)“, Punkt 18); dann die Weiche: über
   `dienst.sock` `freigabe_nur_lokal`, auf dem lokalen Weg ohne `lauf.stelle` (auch ohne Lauf) `stelle_nicht_erreichbar`; dann die Form nach
   `zustandskern` R-L6 Punkt 2 (dieselben Gründe); Anzahl (`sammelfreigabe`); die Anfrage kennt kein Kern dieses Dienstes (`anfrage_unbekannt`);
   anderer Kundenraum (`fremder_kundenraum`); nicht offen (`abgelaufen`, `nicht_offen`); dann das Konto ohne Pseudonym (`konto_ohne_person`) und
   der Schlüssel (`schluessel_fehlt`). Direkt danach bildet der Dienst den Nachweis und sendet `mcp.entscheiden` mit `anfrage`, `entscheidung` und
   `nachweis`. Ohne Lauf erreicht `Freigabe` den Kern über die Ansicht nie mehr. Die Begründung geht nicht an die Stelle; ihre Eingabe ist
   geschlossen (Vertrag `stelle`, Abschnitt 4).
5. **Antwort der Stelle.** `erteilt` oder `abgelehnt`: Der Dienst gibt dem Kern der Sitzung `AnfrageStand` mit diesem Zustand und der Begründung des
   Ereignisses (`zustandskern` R-L6 Punkt 6); der Raum bekommt die Nachricht `Anfrage`, das ist die Zeile im Guard-Verlauf. Eine Ablehnung der Stelle
   geht als `Ablehnung {"grund": "stelle_abgelehnt", "code": "<code der Stelle>"}` nur an den Sender; der Kern bleibt unverändert. Ist `lauf.stelle`
   nicht gesetzt oder die Stelle nicht erreichbar, ist die Antwort `stelle_nicht_erreichbar` (fail closed: nichts ändert sich).
6. **Ende zu Ende** (Fall `dil6_ende_zu_ende`, ausstehend): Anfrage der Stelle, `Anfragen` an den Betrachter, `Freigabe` mit `erteilen`,
   `mcp.entscheiden` an einer Attrappe der Stelle im Prüfclient, Nachricht `Anfrage` mit `erteilt`; eine zweite Anfrage mit `ablehnen` und
   Begründung, Nachricht `Anfrage` mit `abgelehnt` und Begründung. Der Fall braucht die Form der Zeilen auf dem Kanal der Stelle. Die legt die
   Transportschicht der Stelle fest (Vertrag `stelle`, Abschnitt 1, „Transportschicht“), und sie ist noch nicht geschrieben. Bis dahin prüft der
   Fall `dil6_freigabe_lauf` die Prüffolge bis `anfrage_unbekannt` (seit dem 27.11.2026 über `dienst.sock` bis `freigabe_nur_lokal`, Punkt 4). Der Weg danach (Hub löst ein, Halter führt aus) gehört den Verträgen `stelle`
   und `halter`.

### DI-L11 Lokaler Weg für Betrachter ohne Brücke (L11)

Sicherheitsstelle: das Projekt liest sie selbst.

1. **Schlüssel `lokal`** der Startdatei, optional, in beiden Betriebsarten: `{"kanal": "<Kanalname>"}`, Kanalname nach `peerkanal`
   (`^[a-z0-9][a-z0-9._-]{0,63}$`). Unter Linux und macOS ist der Weg der Unix-Socket `<socket.ordner>/<kanal>.sock` (höchstens 100 Byte wie DI1,
   nicht gleich `socket.name`), unter Windows die Named Pipe `\\.\pipe\<kanal>`. Ohne `lokal` gibt es keinen lokalen Weg; alles bleibt wie bisher.
   **Abweichung nur für Windows (Entscheid der the maintainers als Inhaberin von `dienst`, 16.12.2026).** Unter Windows prüft der Dienst nicht
   die Länge von `<socket.ordner>/<kanal>.sock`, denn der lokale Weg ist dort die Pipe und kein Pfad im Ordner. Er prüft stattdessen, dass
   der Name `\\.\pipe\<kanal>` höchstens 256 Zeichen hat (`PIPE_NAME_MAX` in `startdatei.rs`, die Grenze von `lpName` bei
   `CreateNamedPipeW`); mit einem Kanal von höchstens 64 Zeichen ist das immer erfüllt. Die Regel „`<kanal>.sock` ist nicht gleich
   `socket.name`“ gilt weiter auf jedem System. Unter Linux und macOS bleibt die Grenze von 100 Byte. Der Socket des Dienstes
   (`socket.ordner`/`socket.name`, DI1) und der Meldeweg bleiben unter Windows unverändert. Gebaut in `lokal_lesen_fuer`, Tests
   `startdatei::tests::lokal` und `startdatei::tests::lokal_unter_windows_ohne_pfadgrenze`. Fall: Ein Profilname mit 40 Zeichen
   (`socket.ordner` = `/Users/<40>/AppData/Local/agent-workbench/dienst`, 84 Byte) bekommt unter Windows den lokalen Weg
   (`ein_profilname_mit_40_zeichen_bekommt_unter_windows_den_lokalen_weg`). Gegenfall, Stand heute und hier nicht geändert: Mit diesem
   Ordner hat `<ordner>/s-<n>/meldung.sock` schon ab `s-1` 101 Byte (bei `s-255` 103). Der Meldesocket bleibt auch unter Windows ein
   `AF_UNIX`-Socket mit der Grenze von 100 Byte; der Dienst lehnt jeden Start mit dem Code `meldung_kanal` ab („Meldekanal der Sitzung
   nicht anlegbar“), nicht mit `start_ordner` (`mit_diesem_ordner_ist_der_meldesocket_zu_lang`). Ob sich diese Grenze ändert, entscheidet
   der Orchestrator. alt: „Die Regel gilt auf jedem System, damit
   eine Startdatei überall dasselbe bedeutet.“ (Doku von `lokal_lesen`)
2. **Bau auf `peerkanal` Fassung 1** (`rust/spec/peerkanal/README.md`), als Server mit genau einer Erlaubnis: unter Unix `{"uid": <effektive uid des
   Dienstes>}` ohne `gid`, unter Windows `{"sid": <eigene SID>, "appcontainer_sid": null}`. Dazu `instanzen` 8, `hallo_frist` 2 s, `prozess_pflicht`
   true, unter Unix Modus 0600. Nach dem Hallo spricht die Verbindung das Protokoll dieses Vertrags (DI3 bis DI12); jede Verbindung ist ein Betrachter
   `b<n>` mit demselben Zähler wie `dienst.sock`, `ansicht` ist `fenster`.
   Die Frist hält auch unter Signalen (Nachtrag 29.11.2026): Die Pumpe einer Verbindung liest den Client mit ihrem Takt je Lesen über
   `frist::Strom`; ein `EINTR` beendet die Verbindung nie. Test (Linux): `ein_signal_beendet_die_pumpe_nicht` in `rust/crates/dienst/tests/frist.rs` (Prüfbau).
3. **Rechte.** Unix: der Ordner wie DI2 Punkte 1 bis 3 (0700, Besitzer der effektive Benutzer, kein Link); der Socket mit Modus genau 0600 und dem
   Besitzer des Dienstes; besteht der Pfad schon, endet der Start mit Exitcode 3 (`pk.name_belegt`). Windows: Besitzer der Pipe ist die eigene SID,
   die DACL ist geschützt und hat genau einen Eintrag `(A;;0x12019F;;;<eigene SID>)`; kein Eintrag für `Everyone`, `Authenticated Users`, `Users`,
   `Administrators`, `INTERACTIVE`, `NETWORK`, `ANONYMOUS` oder einen AppContainer; kein Label; `PIPE_REJECT_REMOTE_CLIENTS` und
   `FILE_FLAG_FIRST_PIPE_INSTANCE`. Ist der Name belegt, endet der Start mit Exitcode 3: Ein Prozess, der den Namen vorher anlegt, bekommt nie eine
   Verbindung des Dienstes, und die Ansicht prüft den Server mit der erwarteten Kennung des eigenen Benutzers (peerkanal, Client).
   Test (Windows, `sys::windows::lokal_tests`): Der Test legt den Server des lokalen Wegs mit `Lokal::anlegen` an, öffnet die Pipe mit
   `READ_CONTROL` und liest die Liste am Griff mit `GetSecurityInfo` (`DACL_SECURITY_INFORMATION`) zurück: geschützt, Besitzer die eigene SID,
   genau ein Eintrag `ACCESS_ALLOWED` mit der eigenen SID und der Maske `0x12019F`. Dazu `lokal_konto` mit der eigenen SID (Name gleich
   `LookupAccountSidW`), mit einem fremden System und mit einer unbekannten SID (kein Konto) und `lokal_erlaubnis` gleich der eigenen SID.
4. **Das Konto kommt allein aus dem Verbindungspartner.** Unix: die uid aus `SO_PEERCRED` (Linux) oder `LOCAL_PEERCRED`, also `getpeereid` (macOS),
   gemessen vom Kernel beim `connect`. Windows: `TokenUser` des Tokens des Clients über `ImpersonateNamedPipeClient` und `OpenThreadToken`.
   Der Dienst bildet daraus einmal je Verbindung, vor dem ersten Rahmen, den Wert **`wer`**: `{"system": "linux"|"macos"|"windows", "uid": <Zahl>
   oder null, "sid": "<SID>" oder null, "name": "<Konto>"}`. `name` ist unter Unix `pw_name` aus `getpwuid_r(uid)`, unter Windows `DOMÄNE\name` aus
   `LookupAccountSidW`. `wer` ändert sich während der Verbindung nie.
   **Vom Konto zum Pseudonym (L4).** Die Prüfung auf Admin und `sicht` (Vertrag `regelebenen`, Abschnitt 15.2) bekommen nie das Konto, sondern dessen
   Pseudonym. Der Dienst bildet aus `wer` die Kennung der Person: unter Unix `uid-<uid>` (Dezimalzahl), unter Windows `sid-<SID in Kleinbuchstaben>`;
   beide haben die Form einer Kennung nach Vertrag 2. Mit dieser Kennung fragt er die Stelle nach dem Pseudonym (`person(kennung, …)`, Vertrag
   `personenbezug` Abschnitt 4) und gibt `setzen` und `sicht` dieses Pseudonym als `wer`. Die Kontenliste der Admins aus der Firmenvorgabe löst er
   beim Laden ebenso auf: Name zu uid oder SID über das System, dann Kennung, dann Pseudonym; die Menge ist `stand.admins`. Ein Name, den das System
   nicht kennt, ergibt kein Pseudonym und keinen Admin (fail closed). Grund für uid und SID statt des Namens: Ein Name lässt sich umbenennen oder
   doppelt vergeben, die Kennung des Systems nicht. `wer` steht in keiner Nachricht an die Ansicht, in keiner Datei der Ebenen und in keiner
   Protokollzeile; nur die Antwort auf `Zustand` im Prüfmodus nennt `wer` (DI9). Konten, die ein Admin eingibt, stehen nur in der Firmenvorgabe und
   in `Einstellungen` an einen Admin (`regelebenen` 15.12 und 15.13; Abschnitt „L4 und L10 im Dienst“ Punkt 6 und 7).
   **Admin hängt allein am Verbindungspartner.** Ob ein Betrachter Admin ist, entscheidet der Dienst nur mit dem Pseudonym aus `wer` des lokalen Wegs.
   Kein Feld eines Ereignisses, keine Startdatei und keine Angabe der Ansicht macht einen Betrachter zum Admin. Ein Betrachter über `dienst.sock`
   hat keinen gemessenen Partner (DI2 Punkt 8, Punkt 7 unten); er ist nie Admin, auch wenn das eigene Konto des Dienstes in der Kontenliste steht.
   **Kennung der Person unter Windows (Entscheid des Orchestrators, 16.12.2026).** Die Kennung ist `sid-` und die ganze SID in Kleinbuchstaben,
   so wie die Stelle sie annimmt (Vertrag 2: nur `a-z0-9._-`). Prüfwert: `S-1-5-21-1-2-3-1001` ergibt `sid-s-1-5-21-1-2-3-1001`. Dieselbe Form
   gilt für die Kennung eines Admins der Firmenvorgabe und für die Schlüssel in `lauf.stelle.nachweis.konten`; dort ist die große Form `sid-S-…`
   ungültig (`lauf_stelle_ungueltig`). Gebaut in `stelle::sid_kennung`, `stelle::konto_aus` und `stelle::konto_form`. alt: Bis 16.12.2026 bildete
   der Code `sid-<SID>` mit dem großen `S` von `ConvertSidToStringSidW`; die Stelle wies diese Kennung zurück, und unter Windows entstand nie ein
   Pseudonym.
   **Admins unter Windows (Entscheid des Orchestrators, 16.12.2026).** `firmenvorgabe::kennung_von` gibt jeden Namen der Kontenliste an
   `LookupAccountNameW` auf diesem Rechner (`sys::konto_kennung` in `src/sys/windows.rs`). Nur ein Konto der Art `SidTypeUser` zählt; seine SID
   muss die Form von `peerkanal::Sid::neu` haben; dann folgt die Kennung wie oben. Ein Konto von Entra ID (`S-1-12-1-…`) ist ein solches Konto
   und wird als Admin aufgelöst. Ein unbekannter Name, eine Gruppe, ein Alias, eine bekannte SID und ein Dienstkonto geben keine Kennung, also
   keinen Admin (fail closed). Das System erreichen nur Namen der Form der Firmenvorgabe und der Name des eigenen Kontos. Das eigene Konto
   ist `DOMÄNE\name` der SID aus `peerkanal::eigene_sid` über `LookupAccountSidW` (`sys::eigenes_konto`). Fälle (Windows, VM):
   `sys::windows::konto_tests`. alt: „`kennung_von` gibt unter Windows immer `None` (kein Nachschlagen eines Namens, fail closed).“
   **Getrennt davon der Kanal des lokalen Wegs.** Der Kanalname des lokalen Wegs unter Windows hasht den unveränderten Text von
   `ConvertSidToStringSidW` mit großem `S`, nicht die Kennung oben. Prüfwert: `S-1-5-21-1-2-3-1001` ergibt `werkbank-fenster-c169ebe52e9c0ba4`.
   Diesen Namen bildet `peerkanal::kanal`, nicht der Dienst.
5. **Verwerfen eines fremden Nutzers.** Das System lässt ihn gar nicht verbinden (Ordner 0700, DACL); dann gibt es kein Ereignis. Erreicht er den
   Server doch (etwa als root, mit `SeBackupPrivilege` oder durch eine spätere Zugriffsliste), verwirft `peerkanal` ihn mit `pk.kennung_nicht_erlaubt`
   und dem Grund `pk.uid_nicht_erlaubt` (Unix) oder `pk.sid_nicht_erlaubt` (Windows); ein Prozess in einem AppContainer mit `pk.appcontainer_falsch`,
   ein Token mit Restricting SIDs mit `pk.eingeschraenkt`. Im Haken des Aufrufers (peerkanal Stufe 7) verwirft der Dienst außerdem mit
   `aufrufer:konto-unbekannt` (kein Name zur uid oder SID), unter Linux mit `aufrufer:einschluss` (der Partner liegt in der Einheit eines
   Laufs, siehe unten) und unter macOS mit `aufrufer:sandbox` (Seatbelt). Je Verwerfen schreibt der Dienst eine Zeile
   `wb-dienst: lokal abgewiesen: <grund>` nach stderr, ohne Namen, uid oder SID.
   **Einheit eines Laufs unter Linux** (Nachtrag 27.11.2026): Der Partner liegt in der Einheit eines Laufs, wenn eines davon gilt:
   - Er ist ein Nachfahre des Dienstes. Die Kette folgt Feld 4 von `/proc/<pid>/stat` bis zum Elternwert 0. Weil der Dienst Subreaper ist
     (Abschnitt 17), bleibt auch ein verwaister Helfer eines Laufs sein Nachfahre.
   - Er lebt nicht im PID-Namensraum des Dienstes: Die Zeile `NSpid:` in `/proc/<pid>/status` hat nicht genau so viele Einträge wie die des
     Dienstes. Jeder Einschluss startet mit eigenem PID-Namensraum (`--unshare-pid`, Vertrag `einschluss`) und hat einen Eintrag mehr.
   - Seine Startzeit (Feld 22 von `/proc/<pid>/stat`) ist nach diesen Lesungen nicht mehr die, die `peerkanal` beim Verbinden gemessen hat.
   Jeder unlesbare Wert, eine fehlende oder leere Zeile `NSpid:` und eine fehlende Startzeit zählen als „in der Einheit eines Laufs“ (fail closed).
   Die Prüfung über die Cgroup (peerkanal Fassung 2) gilt erst, wenn jeder Lauf eine eigene Cgroup hat; das ist Schritt II. Heute gibt es keine
   Cgroup je Lauf, und `/proc/<pid>/ns/cgroup` ist ohne das Recht zum Tracen nicht lesbar (gemessen unter `unshare -Ur`: `Permission denied`).
   **Grenze unter Linux** (Projektentscheid, 27.11.2026): Ein Prozess desselben Kontos außerhalb jedes Einschlusses gilt als lokal; darum laufen Agenten der Werkbank nur im Einschluss.
6. **Fail closed.** Lässt sich der Partner nicht bestimmen (`pk.peer_unmessbar`, `pk.prozess_gewechselt`, ein ungültiges Hallo), gibt es keine
   Verbindung, kein `Verbinden` an den Kern und keine Nachricht. Ohne `wer` erreicht keine Verbindung des lokalen Wegs den Kern.
7. **Wege, auf denen eine Angabe der Ansicht doch zum Konto würde, und ihr Schluss:**
   - Ein Feld im Ereignis: Nennt ein Ereignis `konto`, `wer`, `person`, `uid` oder `sid`, ist das der Fehler `feld_verboten` (DI3, wie `t` und
     `betrachter`), auf beiden Wegen. `bereich` in `EinstellungSetzen` ist ein Wunsch, kein Recht; ob er gilt, entscheidet `regelebenen` mit `wer`.
   - Die Startdatei: `betrachter.person` ist die Person des Kerns, nie das Konto. `wer` kommt nie aus der Startdatei, nie aus der Umgebung (`USER`,
     `LOGNAME`, `USERNAME`) des Dienstes oder der Ansicht, nie aus dem Namen von Socket oder Pipe und nie aus dem Hallo.
   - Eine Verbindung ohne echtes Token: Öffnet ein Client die Pipe mit `SECURITY_ANONYMOUS` oder `SECURITY_IDENTIFICATION` ohne Benutzer, scheitert
     `OpenThreadToken` oder liefert keinen `TokenUser`; das ist `pk.peer_unmessbar`, keine Verbindung.
   - Ein Name statt einer Kennung: Das Pseudonym entsteht aus uid oder SID, nie aus dem Namen; die Kontenliste der Admins wird beim Laden zu uid
     oder SID aufgelöst (Punkt 4). So gibt ein zweiter Eintrag mit demselben Namen kein Recht.
   - Ein Agent mit derselben uid (Linux unter `bwrap`): Der Ordner des Dienstes wird nie in einen Einschluss gebunden (Vertrag `einschluss`), und der
     Haken verwirft einen Partner in der Einheit eines Laufs (Punkt 5). Unter macOS verwirft der Haken einen Partner unter Seatbelt, unter Windows
     verwirft `peerkanal` einen AppContainer.
   - Eine weitergereichte Verbindung: Die Kennung ist die des Prozesses, der `connect` aufrief. Reicht ein Prozess des Kontos seine Verbindung an einen
     anderen Prozess weiter, handelt dieser als das Konto. Das kann nur das Konto selbst; der Dienst kann es nicht verhindern.
   - Die Brücke: `dienst.sock` hat keine Peer-Prüfung (DI2 Punkt 8). Für Betrachter über `dienst.sock` ist `wer` das eigene Konto des Dienstes
     (`geteuid` oder das eigene Token), denn nur dieses Konto erreicht den Socket. Wer über die Brücke kommt, handelt also als dieses Konto; die
     Anmeldung an der Brücke ist dort die Grenze (Vertrag `bruecke`).
8. **Starten über den lokalen Weg** (das Gegenstück zu `POST /starten` der Brücke, Vertrag `bruecke`): Das App-Fenster schickt auf seiner
   Verbindung das Ereignis `Starten` von DI12 Punkt 3 mit der Start-Struktur in der Fassung, die das Crate `start` liest (Fassung 2 mit `effort`
   und `name`, sobald der Vertrag `start` sie führt; Abschnitt „L4 und L10 im Dienst“). Die Antwort geht nur an den Sender:
   - angenommen: erst die neue `Sitzungsliste` an alle, dann `Gestartet {"sitzung": "<id>"}` (Rahmen `Nachricht`); das entspricht 200
     `{"sitzung": "<id>"}` der Brücke;
   - abgelehnt: `Ablehnung {"grund", "code", "text"}` (Rahmen `Ablehnung`, DI12 Punkt 3); das entspricht 422 der Brücke mit denselben Werten.
   Zuordnung ohne neues Feld: Der Dienst verarbeitet die Ereignisse einer Verbindung der Reihe nach, und jedes `Starten` bekommt genau eine Antwort.
   Die Ansicht hält je Verbindung höchstens ein `Starten` offen; die nächste `Gestartet` oder die nächste `Ablehnung` mit `code` ist dann seine
   Antwort. Andere Ablehnungen tragen kein `code` (DI12 Punkt 3). Fall: `dil11_lokal_starten`; Mutant `lokal_ohne_starten`.
9. **`Abo` bekommt kein Feld `nr`** (DI-L2 Punkt 1). Das Fenster abonniert je `sitzung` und ordnet die Rasterrahmen über `nr` der letzten
   `Sitzungsliste` zu. Ein `Abo` mit `nr` ist wie jedes `Abo` zu behandeln: Das Feld bleibt ohne Wirkung, wie jeder unbekannte Schlüssel eines
   Ereignisses der Ansicht, den der Kern nicht liest (hergeleitet aus `VT` Abschnitt 4; kein Fall).
10. Unter Windows steht der Code des Dienstes für den lokalen Weg in `src/sys/windows.rs` (Abschnitt 21 Punkt 17); `peerkanal` kapselt die Aufrufe von
   Win32 selbst. Abschnitt 21 Punkt 2 (`dienst.sock` als `AF_UNIX`) gilt weiter. Grund für die Named Pipe beim lokalen Weg: Nur sie gibt das Token des
   Clients; `SIO_AF_UNIX_GETPEERPID` nennt nur eine pid, und eine pid lässt sich neu vergeben.

#### DI-L11 Nachtrag 16.12.2026: Kanalname und Startdatei aus dem Paket (Entscheid des Orchestrators, 16.12.2026)

1. **Linux und macOS.** Das Paket schreibt `lokal` als `{"kanal": "fenster"}`. Unter Linux steht der Schlüssel in
   `/etc/werkbank/kern.json` (`postinst`, Block `dienst.json`, Funktion `dk_kern_text`); der Weg ist `<run>/werkbank/fenster.sock` mit
   höchstens 42 Byte. Er ist kein Admin-Feld.
2. **Windows: Kanalname.** Das Paket schreibt `lokal` als `{"kanal": "werkbank-fenster-<h>"}`. `<h>` sind die ersten 16 Hexziffern
   (klein) von SHA-256 über den Text der SID der Person, genau so, wie `ConvertSidToStringSidW` ihn liefert (ASCII, großes `S`, ohne
   Zeilenende), ohne Umformung. Prüfwert: `S-1-5-21-1-2-3-1001` ergibt `werkbank-fenster-c169ebe52e9c0ba4`, `S-1-5-21-1-2-3-1002` ergibt
   `werkbank-fenster-bf923dcfaa98b42d`. Die eine Quelle der Regel ist `peerkanal::kanal::fenster` (unter Linux und macOS `fenster`) und
   `fenster_windows` (`rust/crates/peerkanal/src/kanal.rs`); Paket und Fenster rufen sie.
3. **Windows: Kennung der Person.** `betrachter.person` und der Schlüssel in `anfang.personen` sind `sid-` und die ganze SID in
   Kleinbuchstaben. Prüfwert: `S-1-5-21-1-2-3-1001` ergibt `sid-s-1-5-21-1-2-3-1001`. Die längste SID einer Person (`S-1-5-21` und vier
   Zahlen mit zehn Ziffern) ergibt 56 Zeichen, unter den 64 einer Kennung nach Vertrag 2. Die Kleinschreibung gilt nur hier; der Kanal
   (Punkt 2) hasht den Text unverändert.
4. **Windows: Startdatei.** `wb laufordner anlegen` schreibt je Person `<ProgramData>\agent-workbench\lauf\<SID>\kern.json` (Besitzer
   die Administratoren, die Person liest nur; Paketvertrag, „Laufordner einer Person“, Schritt 6g). Die SID kommt immer aus dem System,
   nie aus dem Text eines Arguments. `<ProgramData>` kommt auf allen Seiten (Paket, Dienst, Fenster) nur aus `winsys::programmdaten()`
   (`rust/crates/winsys/src/lib.rs:224-230`), nie aus der Umgebung. Die MSI startet den Dienst bei der Anmeldung über
   `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run` mit `wb-dienst.exe --startdatei-der-person`; der Dienst bildet den Pfad selbst
   und legt seinen Socket-Ordner selbst an (Teil der Dienstseite).
5. **Vorbelegter Name.** Die SID ist öffentlich. Ein fremdes Konto kann den Namen deshalb vorher belegen. Dann endet der Start des
   Dienstes mit Exitcode 3 (`pk.name_belegt`), und die Ansicht meldet den Ausfall mit Code. Das ist ein Ausfall, kein Durchgriff: Die
   Sicherheit kommt allein aus der Prüfung der Serverkennung durch den Client (Punkt 3 von DI-L11).
6. **Grenze der Länge (Entscheid des Orchestrators, 16.12.2026).** Unter Windows gilt die Grenze von 100 Byte für
   `<socket.ordner>/<kanal>.sock` (DI-L11 Punkt 1) nicht; der Dienst prüft dort nur die Länge des Pipe-Namens (`CreateNamedPipeW`, 256
   Zeichen). Linux und macOS bleiben bei 100 Byte. `dienst.sock` bleibt unter Windows ein `AF_UNIX`-Pfad mit höchstens 100 Byte (DI1); mit
   dem Profil `C:\Users\<name>` hätte der längste Name darum 44 Byte (UTF-8). Enger sind die Sockets jeder Sitzung
   (`<socket.ordner>/s-<n>/meldung.sock`, `gate.sock`): Länge von `socket.ordner` + 1 + (2 + d) + 1 + 12 höchstens 100 Byte, `d` die
   Ziffern von `lauf.nummer_max` oder von 255. Der Profilname hat also höchstens 40 − d Byte, ohne `nummer_max` 37. `wb` lehnt längere mit
   `wb.profil_lang` (69) ab (`laufdateien::sitzung_socket_laenge`); der Dienst pinnt dieselben Werte (d = 1, 3, 9). alt: „hat der
   längste Name darum 44 Byte (UTF-8), und `wb` lehnt längere mit `wb.ort_fremd` ab.“ alt: „DI-L11
   Punkt 1 prüft `<socket.ordner>/<kanal>.sock` mit höchstens 100 Byte auf jedem System, auch unter Windows, wo der Weg eine Named Pipe
   ist. Mit `socket.ordner` `/Users/<name>/AppData/Local/agent-workbench/dienst` passt ein Profilname bis 17 Zeichen; `wb` lehnt längere
   mit `wb.ort_fremd` ab, damit der Dienst nie eine Startdatei bekommt, die er ablehnt. Ob der Dienst unter Windows stattdessen die Länge
   des Pipe-Namens prüft, entscheidet die Dienstseite.“
7. **Fälle für die Windows-VM (Soll):**
   - `kern.json` aus `wb laufordner anlegen` wird vom Dienst angenommen (`lokal`, `lauf.protokoll`, `SystemRoot`). Gegenprobe: Ohne
     `lauf.protokoll` gilt eine eingetragene Firmenvorgabe nicht (`firmenvorgabe.protokoll`).
   - Falscher Name: Ein Client mit einem anderen Kanal findet keine Pipe. Das Ergebnis ist ein Fehler mit Code, keine Verbindung.
   - Fehlende Datei: Ohne `kern.json` startet kein Dienst, also gibt es keinen lokalen Weg. Das Fenster meldet das mit Code und weicht nie
     auf einen anderen Namen aus.
   - Name durch ein anderes Konto vorbelegt: Der Dienst endet mit Exitcode 3 (`pk.name_belegt`), und der Client verbindet sich nicht;
     auch dann nicht, wenn der fremde Server antwortet, weil die Serverkennung falsch ist.
   - Fremder Besitzer des Socket-Ordners: Der Dienst endet mit Exitcode 3 (DI2 unter Windows, Abschnitt 21 Punkt 3).
   - Der Wert unter `Run` besteht nach der Installation unter `HKLM`, zeigt auf `bin\wb-dienst.exe` im Produktordner und startet bei der
     Anmeldung genau einen Dienst der Person. Gegenprobe: ohne den Wert kein Dienst nach der Anmeldung.

### L4 und L10 im Dienst (Verweis)

Die Felder legen `rust/spec/regelebenen/README.md` Abschnitt 15 und `rust/spec/start/README.md` „Fassung 2: `effort` und `name`“ fest (Stand vom
26.11.2026, bis zu ihrem Merge der Zweig der beiden Verträge). Der Dienst reicht sie unverändert durch; hier steht nur, wo er sie berührt.
1. **`EinstellungSetzen` im Lauf** fällt aus `nicht_im_lauf` heraus (DI12 Punkt 7, Punkt 11 (4)) und bleibt in `ERLAUBT` (DI3). Es geht nicht an
   einen Kern: Der Dienst prüft die Form nach `regelebenen` 15.9 und ruft `setzen` mit dem Pseudonym als `wer` (DI-L11 Punkt 4). Eine Ablehnung ist
   `{"grund": <Code aus setzen>}`, unverändert; eine eigene Ablehnung je Ebene gibt es nicht. Ein Feld `konto`, `wer`, `person`, `uid` oder `sid`
   ist vorher schon `feld_verboten` (DI-L11 Punkt 7). `RaumWechsel` bleibt im Lauf `nicht_im_lauf`.
2. **`Einstellungen` im Lauf** ist Fassung 2 nach `regelebenen` 15.10 und kommt vom Dienst, nicht vom Raumkern (DI12 Punkt 2): beim Verbinden je
   Betrachter an der Stelle der Nachricht des Raumkerns, nach einer angenommenen Änderung an jeden Betrachter, dessen `sicht` sich ändert.
3. **`Startwahl`** ist Fassung 2 nach `start` „Nachricht `Startwahl` mit Efforts“ und kommt **je Betrachter**, weil `vorgabe` vom Betrachter
   abhängt. DI12 Punkt 10 gilt so: Jeder Betrachter bekommt beim Verbinden seine `Startwahl` und danach eine neue, sobald sich sein eigener Inhalt
   ändert, nicht mehr eine gemeinsame für alle.
4. **Start-Struktur Fassung 2:** Der Dienst prüft weiter mit dem Crate `start`, dazu Stufe 18 (`start.effort_grenze`). `name` der Start-Struktur ist
   die Vorgabe von `name` in der Liste (DI-L5 Punkt 1).
5. Bestehende Fälle, die das ändert: `di12_lauf_ereignisse` (dort ist `EinstellungSetzen` im Lauf heute `nicht_im_lauf`) und die Fälle mit
   `Einstellungen` oder `Startwahl` im Lauf. Ihre neuen Erwartungen entstehen mit dem Bau von L4 und L10, nicht in diesem Nachtrag.
6. **Schreibweg der Firmenvorgabe** nach `regelebenen` 15.12: ein `EinstellungSetzen` mit `ebene` `firma` und `schluessel` `leseklassen`. Der
   Dienst schreibt die Datei nie selbst; er reicht die Änderung an den Schreibhelfer weiter (Nachtrag 27.11.2026, DI-E1). Die Ansicht schreibt sie
   nie. Stufe 0 nimmt das Konto aus `wer` des lokalen Wegs (DI-L11 Punkt 4),
   Stufe 1 prüft das Pseudonym gegen `stand.admins` vor jedem Zugriff auf die Datei. Ein Betrachter über `dienst.sock` scheitert an Stufe 1 mit
   `ebenen.nicht_befugt` (DI-L11 Punkt 4). Die Ablehnung ist `{"grund": <Code>}` mit genau einem Code der ersten verletzten Stufe, unverändert.
   Zu den Ablehnungsgründen von DI12 Punkt 3 kommen damit die festen Codes `firmenvorgabe.*` aus `regelebenen` 15.12; welcher Code wo entsteht,
   steht in DI-E1 Punkt 6 (Nachtrag 27.11.2026).
   Nach `firmenvorgabe.zustand_unklar` sperrt der Dienst bis zum Neuladen der Firmenvorgabe: Jedes weitere `EinstellungSetzen` bekommt
   `{"grund": "firmenvorgabe.zustand_unklar"}`, und es entsteht kein Tor. Andere Ereignisse bleiben unberührt. Die Sperre bleibt so, und Neuladen
   heißt im Pilot Neustart des Dienstes (Nachtrag 27.11.2026, DI-E2). Die Fälle des Schreibwegs führt der Vertrag `regelebenen` (Abschnitt 15.12,
   Ordner `faelle-schreiben`); der Bau des Dienstes übernimmt sie als Außentest.
7. **Konto in `Einstellungen`** nach `regelebenen` 15.13: Der Dienst baut die Nachricht aus `sicht(stand, wer)`. Nur für einen Admin nach Punkt 6
   setzt er in `werte` das Konto aus der Zuordnung an die Stelle des Pseudonyms; für einen Nichtadmin ersetzt er nie etwas. Die Liste der Admins
   steht in keiner Nachricht. Eine Protokollzeile nennt nie ein Konto, nur Pseudonyme.
8. **Bau des Tors:** Der Dienst übergibt `leseklassen` nach der Zuordnung Konto zu Pseudonym an `Personen::neu` (Vertrag `datentor`). Ein Konto
   erreicht das Tor nie. Scheitert `Personen::neu`, entsteht kein Tor.

9. **Nachtrag 27.11.2026: Bau von L4, DI-E1 und DI-E2.** Die Sätze gelten für den Bau im Crate `dienst` (`src/ebenen.rs`,
   `src/einstellen.rs`, `src/firmenvorgabe.rs`). Wo sie über die Punkte oben hinausgehen, steht der Grund dabei.
   - **Weiche.** `EinstellungSetzen` ist im Lauf angenommen, auf beiden Wegen; `RaumWechsel` bleibt im Lauf `nicht_im_lauf`. Damit ändert
     sich die Zeile `RaumWechsel`, `EinstellungSetzen` der Tabelle in DI-E5 Punkt 4 für `EinstellungSetzen`, und die `Ereignisliste` im Lauf
     trägt `EinstellungSetzen`. Grund: Punkt 1.
   - **Form.** Genau `art` und die vier Felder von `regelebenen` 15.9. Jede andere Form ist `Ablehnung {"grund": "ereignis_ungueltig"}`
     nur an den Sender, vor `setzen`. Grund: 15.9 verlangt den eigenen Code des Dienstes für eine falsche Form.
   - **Betrachter ohne Pseudonym.** Ein Betrachter über `dienst.sock` hat nie ein Pseudonym, ein Betrachter des lokalen Wegs erst nach der
     Antwort der Stelle (Nachtrag „Kanal zur Stelle“ Punkt 9) und nie nach einem Ausfall. Ohne Pseudonym endet jedes `EinstellungSetzen`
     mit `ebenen.nicht_befugt`, auf dem Schreibweg nach einer Sperre mit `firmenvorgabe.zustand_unklar`; `setzen` läuft nicht, und es gibt
     keine Zeile. Grund: `setzen` braucht ein Pseudonym als `wer`; ohne es entstünde ein Platz der Nutzerebene ohne Person (fail closed).
   - **Pseudonym je Betrachter.** Der Dienst fragt `person.pseudonym` im Faden der Stelle, nie in der Schleife. Ändert die Antwort die
     Sicht, bekommt der Betrachter eine neue Nachricht `Einstellungen`.
   - **Stand.** `klassen` liest der Dienst beim Start aus `lauf.einstellungen` (Crate `einstellungen`), sonst die leere Liste. `gruppen`
     ist leer, denn der Dienst hat keine Quelle für die Firmendatei von `regelebenen` 3.1. Ein Eintrag einer Gruppe in `leseklassen` der
     Firmenvorgabe ist darum ein Ladefehler. `werte` lebt nur im Prozess (`regelebenen` OPEN 1).
   - **Zuordnung beim Laden.** Konto zu uid über `getpwnam_r`, dann `uid-<uid>`, dann `person.pseudonym` der Stelle. Ohne `lauf.stelle`
     fragt der Dienst nicht: Niemand ist Admin, `leseklassen` bleibt die Vorgabe `[]`, und `code` ist der der Prüfung der Datei. Mit
     `lauf.stelle` ist ein Konto in `leseklassen` ohne Pseudonym `firmenvorgabe.ladefehler` (DI-E2 Punkt 1). Grund: Der Fall
     `die2_vorgabe_start` erwartet ohne Stelle `code` `null`; DI-E2 Punkt 6 nennt die Zuordnung erst mit dem Kanal zur Stelle.
   - **Prüfmodus.** Mit `pruefmodus` müssen Ordner und Datei der Firmenvorgabe dem effektiven Benutzer des Dienstes gehören, und die Eltern
     zählen nicht. Ohne `pruefmodus` gilt H3 ganz, mit dem Helfernutzer `werkbank-vorgabe` aus `getpwnam_r`; fehlt er, ist jede Datei
     `firmenvorgabe.datei_unsicher`. Grund: DI-E2 Punkt 6, ein Fall kann keine Datei eines anderen Kontos anlegen.
   - **Stufe 0.** Konten im Wert ordnet der Dienst nur für einen Admin eines ungesperrten Dienstes zu, im Faden des Schreibwegs. Für jeden
     anderen wird jedes Konto zu `null`, ohne Frage an die Stelle; `neu` der Zeile ist dann die Prüfsumme über diesen Wert.
   - **Faden.** Stufe 0 sowie Stufen 3 und 4 laufen in einem eigenen Faden. Änderungen des Schreibwegs warten in der Reihenfolge des
     Eingangs; die nächste beginnt erst nach dem Ausgang der vorigen. Die Antwort des Helfers ist genau ein JSON-Objekt mit einem
     Zeilenende; ohne Zeilenende ist sie `firmenvorgabe.zustand_unklar`.
   - **Zeile.** Der Dienst hat keinen Schreiber nach Vertrag 5. Er schreibt die Zeile von 15.6 darum als `wb-dienst: regel <JSON>` nach
     stderr, nur mit Pseudonymen und Prüfsummen. Für das Laden der Firmenvorgabe schreibt er seit dem Nachtrag 04.12.2026 die Zeilen von
     Vertrag 5, Abschnitt 6.10, in die Kette (DI-P3); für 15.6 gilt der Satz davor weiter.
   - **Tor.** Der Dienst kennt das Crate `datentor` nicht und baut kein Tor (Punkt 8 ist nicht gebaut). Nichts im Dienst braucht heute das
     Tor.
   - **Startwahl.** Punkt 3 ist nicht gebaut: `Startwahl` bleibt Fassung 1 und gemeinsam für alle.
   - **Geänderte Erwartungen.** 125 sichtbare und die verdeckten Zwillinge. In allen tritt die Nachricht `Einstellungen` des Dienstes
     (Fassung 2, `admin` `false`, die Sicht ohne Pseudonym) an die Stelle der Nachricht des Raumkerns (`werte` mit `vorgabe`). Dazu
     `di12_lauf_ereignisse` und `die5_liste_lauf`: ein `EinstellungSetzen` ohne die vier Felder ergibt `ereignis_ungueltig` statt
     `nicht_im_lauf`; in `die5_*` mit Lauf trägt die `Ereignisliste` `EinstellungSetzen`. Gemessen mit der Referenz: Ohne die Nachricht
     `Einstellungen` und die `Ereignisliste` sind alte und neue Erwartung bis auf diese zwei Gründe gleich.
   - **Admin ohne Fall.** Ein Fall kann einem Betrachter kein Pseudonym geben, darum hat kein Fall einen Admin. Den Weg eines Admins prüft
     der Test `tests/aufsicht.rs` in beiden Builds: Ein Platzhalter der Stelle gibt dem eigenen Konto ein Pseudonym, die Firmenvorgabe nennt
     dieses Konto als Admin, und ein Platzhalter des Helfers antwortet. Geprüft sind eine Frist der Firmenebene (ohne Helfer, neue
     `Einstellungen` und `Fristen` an jeden Betrachter), `leseklassen` über den Helfer, die Sperre nach einer Antwort anderer Form,
     `ebenen.nicht_befugt` für einen Betrachter ohne Pseudonym und `ereignis_ungueltig` für ein Feld mehr.
   - **Gegenproben.** Abschnitt „Gegenproben des Nachtrags 27.11.2026: Einstellungen im Lauf“.

### Gegenproben des Nachtrags 27.11.2026: Einstellungen im Lauf

| Mutant | Regel | Änderung |
|---|---|---|
| `einstellungen_vom_raumkern` | L4 | im Lauf geht die Nachricht `Einstellungen` des Raumkerns hinaus statt der Fassung 2 des Dienstes |
| `einstellung_form_offen` | L4 | ein `EinstellungSetzen` mit anderen Feldern als den vier von 15.9 erreicht `setzen` |

### Gegenproben des Nachtrags

| Mutant | Regel | Änderung |
|---|---|---|
| `worker_orchestrator_ungeprueft` | DI-L1 | ein unbekannter Orchestrator wird angenommen |
| `worker_fremder_kunde` | DI-L1 | ein Worker mit anderem Kunden als sein Orchestrator wird angenommen |
| `worker_ohne_modell_ungeprueft` | DI-L1 | ein Worker ohne Modell wird angenommen (Nachtrag 28.11.2026) |
| `agenten_vom_raumkern` | DI-L1 | im Lauf geht die leere Liste des Raumkerns hinaus statt der Liste der Worker |
| `umbenennen_ohne_pruefung` | DI-L3 | ein Name mit Steuerzeichen oder mehr als 64 Zeichen wird angenommen |
| `loeschen_laufend` | DI-L3 | eine laufende Sitzung lässt sich löschen |
| `loeschen_ohne_bestaetigung` | DI-L3 | `Loeschen` ohne passende Bestätigung löscht |
| `loeschen_kennung_wieder` | DI-L3 | nach dem Löschen bekommt der nächste Start die gelöschte Kennung |
| `fortsetzen_laufend` | DI-L3 | eine laufende Sitzung lässt sich fortsetzen |
| `fortsetzen_ohne_verweis` | DI-L3 | `start.json` trägt kein `fortsetzung_von` |
| `wiederbeleben_ohne_absturz` | DI-L3 | eine Sitzung mit Code 0 lässt sich wiederbeleben |
| `fortsetzen_fassung1_ok` | DI-L3 | eine Sitzung der Fassung 1 lässt sich fortsetzen (Nachtrag 27.11.2026) |
| `fortgesetzt_bleibt_ohne_kind` | DI-L3 | endet eine Fortsetzung mit einem Grund von `lauf` vor jedem Kind, behält die alte Sitzung `fortgesetzt_als` (Nachtrag 27.11.2026) |
| `liste_ohne_ordner` | DI-L5 | die Liste trägt `ordner` und `projekt` nicht |
| `projekt_ganzer_pfad` | DI-L5 | `projekt` ist der ganze Pfad statt seines letzten Bestandteils |
| `bestand_vergessen` | DI-L5 | der Dienst schreibt den Bestand nicht |
| `bestand_laeuft_bleibt` | DI-L5 | ein laufender Eintrag des Bestands bleibt nach dem Neustart `laeuft` |
| `konto_aus_ereignis` | DI-L11 | ein Feld `konto` im Ereignis wird angenommen statt `feld_verboten` |
| `lokal_ohne_peerpruefung` | DI-L11 | der lokale Weg nimmt eine Verbindung an, deren Partner nicht gemessen ist |
| `lokal_ohne_starten` | DI-L11 | `Starten` über den lokalen Weg ist der Fehler `art_nicht_erlaubt` |

DI-L2 hat hier keinen Mutanten: Die Größe je Sitzung entscheidet der Kern, die Gegenproben dazu stehen im Vertrag `zustandskern` (R-L2).
DI-L6 bekommt seinen Mutanten mit dem Fall `dil6_ende_zu_ende`.

### Prüfmittel des Nachtrags

Der Prüfclient kennt drei neue Angaben (Nachtrag 26.11.2026):
- Fall-Feld `bestand` `{"vorher": <JSON>, "modus": "0600", "ordner_modus": "0700"}`: Ordner und Datei von `lauf.bestand` im Wegwerf-Ordner, Platzhalter
  `@bestand`. `ende.bestand` ist die Datei nach dem Ende (Pfade des Wegwerf-Ordners als `@ordner`), dazu `bestand_modus` und `bestand_rest` (andere
  Einträge im Ordner).
- Schritt `Verbinden` mit `weg: "lokal"` und optional `hallo` (Hex, Vorgabe das Hallo von `peerkanal`): verbindet über den lokalen Weg; ohne Antwort
  des Dienstes ist das Ergebnis `{"ok": false, "fehler": "abgewiesen"}`. `ende.lokal_entfernt` und `ende.lokal_protokoll` (die Gründe der Zeilen
  `wb-dienst: lokal abgewiesen: <grund>`).
- In der Antwort auf `Zustand` trägt ein Betrachter des lokalen Wegs `dienst.betrachter.<n>.wer`. Der Prüfclient setzt dort für das Konto des
  Laufs `@uid`, `@konto` und `@system` ein, so dass die Erwartung auf jedem Rechner gilt. Unter Linux läuft der Dienst im Prüfclient in einem
  Nutzer-Namensraum (Abschnitt 16 Punkt 6); dort ist das eigene Konto uid 0 mit dem Namen `root`, und der Prüfclient vergleicht damit (gemessen am
  27.11.2026 auf dem Linux-Baurechner). Betrachter über `dienst.sock` haben kein `wer` im Zustand.

Ein fremder Nutzer am lokalen Weg ist im Fall nicht herstellbar (er bräuchte ein zweites Konto). Diese Ablehnung prüft der Bau mit einem Einheitstest
von `peerkanal` (`pk.uid_nicht_erlaubt`, `pk.sid_nicht_erlaubt`) und einem Test des Dienstes, der den Haken mit einem fremden Wert ruft.

**Geänderte Erwartungen.** 59 sichtbare und 59 verdeckte Fälle bekommen eine neue Erwartung. 58 je Satz unterscheiden sich nur in den neuen
Feldern der `Sitzungsliste` (DI-L5 Punkt 1); `di12_lauf_ereignisse` bekommt für die `Freigabe` mit dem fremden Schlüssel `wahl` jetzt
`ereignis_ungueltig` statt `sitzung_unbekannt` (DI-L6 Punkt 4). Gemessen mit der Referenz: Ohne diese Felder sind alte und neue Erwartung gleich.
Die neuen Erwartungen liegen in `erwartet-ausstehend/`; `faelle/` und `erwartet/` bleiben, bis der Bau sie ersetzt.

## Nachtrag 27.11.2026: Entscheide zu Firmenvorgabe, Sperre, Worker-Anforderung und Löschen

Grundlage: Entscheid des Betreibers, 27.11.2026, Grundsatz der Worker-Anforderung („nein worker werden vom orchestrator gestartet nicht vom menschen“); Firmenvorgabe, Sperre, Löschen und die Ausgestaltung der Anforderung sind Entscheide des Orchestrators, 27.11.2026; zu vier offenen Fragen des Nachtrags „Oberfläche L1, L2, L3, L5, L6, L11“. Die neuen Regeln
heißen DI-E1 bis DI-E4. Wo dieser Abschnitt nichts sagt, gilt jener Nachtrag unverändert. Stellen dort, die ein Entscheid ersetzt, tragen den
Hinweis „(Nachtrag 27.11.2026)“; die Liste steht am Ende dieses Abschnitts. Die Fälle liegen wie dort in `faelle-ausstehend/` und
`erwartet-ausstehend/`.

### DI-E1 Schreibweg der Firmenvorgabe über den Schreibhelfer (Entscheid 1)

1. **Wer schreibt.** Der Dienst bleibt unter dem Konto des Nutzers (DI2) und schreibt die Firmenvorgabe nie, auch nicht mit einem anderen
   Werkzeug. Er reicht die Änderung eines Admins nur an den Schreibhelfer weiter. Der Helfer ist ein eigener kleiner Prozess mit eigenem
   Systemnutzer, nicht root, und wird über einen systemd-Socket gestartet. Er kann genau eine Sache: die Firmenvorgabe atomar ganz ersetzen,
   nachdem er über `SO_PEERCRED` geprüft hat, dass der Partner Admin der gerade gültigen Datei ist. Die Datei gehört dem Helfernutzer, hat
   Modus 0644 und liegt in einem Ordner, dessen Eltern root gehören; die IT pflegt sie weiter mit `sudo`. Helfer, Datei, Rechte und Codes des
   Helfers legen `regelebenen` Abschnitt 15.12 und der Vertrag `paket` fest. Dieser Abschnitt nennt nur den Weg des Dienstes zum Helfer.
2. **Startdatei.** Zwei neue optionale Schlüssel in `lauf`, in beiden Betriebsarten, je ein absoluter Pfad, geprüft wie `lauf.bestand`
   (Text von 1 bis 4096 Byte, ohne NUL; sonst Exitcode 2 mit der Zeile `lauf.<schlüssel> muss ein absoluter Pfad sein`):
   - `firmenvorgabe`: die Datei der Firmenvorgabe (das Paket schreibt unter Linux `/etc/werkbank/vorgabe/firmenvorgabe.json`);
   - `vorgabe_helfer`: der Socket des Helfers (das Paket schreibt unter Linux `/run/werkbank-vorgabe/vorgabe.sock`).
   Der Dienst liest beide nur aus seiner Startdatei. Ohne `firmenvorgabe` gibt es keine Firmenvorgabe und keinen Admin. Ohne `vorgabe_helfer`
   endet jede Änderung mit `firmenvorgabe.helfer_nicht_erreichbar`; das gilt auch unter macOS und Windows, solange es dort keinen Helfer gibt.
3. **Ablauf im Dienst** für ein `EinstellungSetzen` mit `ebene` `firma` und `schluessel` `leseklassen` oder einem Schlüssel des Felds
   `werte` der Firmenvorgabe („L4 und L10 im Dienst“ Punkt 6, `regelebenen` 15.12.3 und 15.12.6; Nachtrag 16.12.2026). alt: „mit `ebene`
   `firma` und `schluessel` `leseklassen`“. Ein Schlüssel von `werte` ist jeder Schlüssel des Katalogs mit Bereich `admin`, der auf der
   Ebene `firma` stehen darf, außer `leseklassen` (`vorgabe::ist_firmenwert`). Jeder andere Schlüssel der Ebene `firma` bleibt beim Dienst
   wie bisher. Die erste verletzte Stufe gibt genau einen Code:
   - Stufe 0: Konto aus `wer` des lokalen Wegs (DI-L11 Punkt 4), Pseudonym über die Stelle, Zuordnung jedes Kontos im Wert.
   - Stufe 0a: Der Dienst ist gesperrt (DI-E2 Punkt 4): `firmenvorgabe.zustand_unklar`. Er spricht den Helfer nicht an.
   - Stufe 1: Das Pseudonym steht nicht in `stand.admins`: `ebenen.nicht_befugt`. Er spricht den Helfer nicht an. Ein Betrachter über
     `dienst.sock` endet immer hier (DI-L11 Punkt 4), ebenso jeder Betrachter, wenn die Firmenvorgabe beim Start nicht geladen ist (DI-E2).
   - Stufe 2: `setzen` auf einer Kopie des Stands lehnt ab: dessen Code, etwa `ebenen.wert_ungueltig`.
   - Stufe 2a (`leseklassen` oder ein Schlüssel von `werte`, Nachtrag 16.12.2026): Die Änderung lockert die Ebene `firma` (`regelebenen`
     15.12.7, `katalog::lockert_firma`; für `leseklassen` mit Pseudonymen auf beiden Seiten). Nennt der Stand weniger als zwei Admins:
     `ebenen.lockerung_ein_admin`, sonst `ebenen.lockerung_ohne_bestaetigung`. Er spricht den Helfer nicht an. Die Lockerung bleibt der
     IT mit Systemrechten. alt: „(nur ein Schlüssel von `werte`, Nachtrag 16.12.2026)“; `leseklassen` seit dem zweiten Teil des
     Nachtrags (Entscheid des Orchestrators, 16.12.2026, `regelebenen` OPEN 35 b).
   - Grenze beim Helfer (Entscheid des Orchestrators, 16.12.2026): Der Helfer nimmt eine Lockerung nur vom Dienst oder von root an und
     erkennt beide am Partner des Sockets (`regelebenen` 15.12.3, Stufe H10a, und 15.12.7). Jeder andere Admin verschärft über den Socket
     nur; eine Lockerung von ihm lehnt der Helfer mit `firmenvorgabe.lockerung_nicht_befugt` ab. Grund: Sonst lockert ein einzelner Admin
     ohne Root am Dienst vorbei, und G4 wäre wirkungslos. Unter Linux ist root der Weg der IT nach G4. Weil der Dienst unter dem Konto der
     Person läuft (DI2) und kein eigenes Konto hat, gilt heute kein Partner als Dienst (fail closed; `regelebenen` OPEN 35 g). Das ändert
     nichts am Weg des Dienstes: Stufe 2a lehnt jede Lockerung ab, bevor er den Helfer anspricht.
   - Stufe 3: `connect` an `lauf.vorgabe_helfer` scheitert: `firmenvorgabe.helfer_nicht_erreichbar`. Der Dienst hat nichts gesendet.
   - Stufe 4: Anfrage und Antwort nach Punkt 4 und 5.
4. **Was der Dienst an den Helfer gibt.** Eine Verbindung, ein JSON-Objekt, dann `shutdown(SHUT_WR)`:
   `{"art": "Ersetzen", "fassung": 1, "basis": "<sha256 hex klein der zuletzt geladenen Bytes>", "inhalt": <die ganze neue Firmenvorgabe>}`.
   `inhalt` ist der zuletzt geladene Inhalt, in dem nur `leseklassen` den neuen Wert in der Kontoform trägt, in der der Admin ihn eingegeben hat.
   Für einen Schlüssel von `werte` trägt nur `werte` den neuen Wert unter diesem Schlüssel, und `inhalt` hat dann immer ein Feld `werte`;
   ein Wert `null` nimmt den Schlüssel heraus (Nachtrag 16.12.2026). `admins` ist immer der zuletzt geladene Wert.
   Der Dienst sendet nie ein Pseudonym, nie `wer` und nie das Konto des Partners: Der Helfer misst seinen Partner selbst und vertraut dem Dienst
   nicht. Partner des Helfers ist der Prozess des Dienstes, also das Konto des Nutzers, das in der Kontenliste der gültigen Datei stehen muss.
5. **Wie der Dienst die Antwort weiterreicht.** Er wartet höchstens 10 s ab dem Verbinden auf genau ein JSON-Objekt mit genau `code` und
   `sha256`.
   - `{"code": null, "sha256": "<64 Zeichen hex klein>"}`: Der Dienst übernimmt den gesendeten Inhalt als neuen Stand und `sha256` als neue
     Basis. Er schreibt die Zeile `regel.geaendert` aus `setzen` und schickt jedem Betrachter, dessen `sicht` sich ändert, eine neue Nachricht
     `Einstellungen` („L4 und L10 im Dienst“ Punkt 2). Erst dann wirkt die Änderung, auch im Tor.
     **Nachtrag 16.12.2026:** Danach liest der Dienst die Datei neu (DI-E2 Punkt 3). Der neue Stand und die neue Basis sind die der neu
     gelesenen Datei, nicht der gesendete Inhalt. Die neuen Sichten gehen an jeden Betrachter, dessen `sicht` sich gegenüber dem Stand vor
     der Änderung ändert. Scheitert das Neuladen, gilt DI-E2 Punkt 3 b. alt: „Der Dienst übernimmt den gesendeten Inhalt als neuen Stand
     und `sha256` als neue Basis.“
   - `{"code": "<Code>", "sha256": null}` mit einem Code der Form `firmenvorgabe.<name>` (`name` aus `[a-z_]`): `Ablehnung {"grund": <Code>}`
     nur an den Sender, der Code unverändert. Der Stand bleibt; die Zeile heißt `regel.abgelehnt`. Bei `firmenvorgabe.zustand_unklar` sperrt der
     Dienst zusätzlich (DI-E2 Punkt 4).
   - Keine Antwort in der Frist, eine abgebrochene Verbindung nach dem Senden oder eine Antwort in anderer Form: Der Dienst kennt den Ausgang
     nicht. Er antwortet `{"grund": "firmenvorgabe.zustand_unklar"}` und sperrt (DI-E2 Punkt 4).
     Die Frist hält auch unter Signalen (Nachtrag 29.11.2026): Jedes Lesen der Antwort geht über `frist::Strom` bis zum Ende der Frist; ein
     `EINTR` beendet es nicht und ist kein unklarer Ausgang. Test (Linux): `ein_signal_beim_warten_auf_den_helfer_endet_die_frist_nicht` in
     `rust/crates/dienst/tests/frist.rs` (Prüfbau).
6. **Wo die Codes entstehen.**

   | Ort | Codes |
   |---|---|
   | Dienst, bei der Änderung | `firmenvorgabe.zustand_unklar` (Stufe 0a, Stufe 4 ohne gültige Antwort), `ebenen.nicht_befugt` (Stufe 1), Codes von `setzen` (Stufe 2), `ebenen.lockerung_ein_admin` und `ebenen.lockerung_ohne_bestaetigung` (Stufe 2a), `firmenvorgabe.helfer_nicht_erreichbar` (Stufe 3) |
   | Dienst, beim Start (DI-E2), nur Zeile und Zustand, keine Ablehnung | `firmenvorgabe.datei_unsicher`, `firmenvorgabe.ladefehler` |
   | Dienst, beim Neuladen nach dem Schreiben (DI-E2 Punkt 3 b), Ablehnung an den Sender | `firmenvorgabe.datei_unsicher`, `firmenvorgabe.ladefehler` |
   | Helfer, vom Dienst unverändert durchgereicht | `firmenvorgabe.partner_unbekannt`, `firmenvorgabe.partner_eingeschlossen`, `firmenvorgabe.datei_unsicher`, `firmenvorgabe.ladefehler`, `firmenvorgabe.partner_nicht_admin`, `firmenvorgabe.anfrage_zu_gross`, `firmenvorgabe.anfrage_frist`, `firmenvorgabe.anfrage_ungueltig`, `firmenvorgabe.veraltet`, `firmenvorgabe.admins_geaendert`, `firmenvorgabe.ausser_leseklassen`, `firmenvorgabe.wert_ungueltig`, `firmenvorgabe.lockerung_nicht_befugt` (H10a; über den Dienst nicht erreichbar, weil Stufe 2a vorher ablehnt), `firmenvorgabe.temp_fehlgeschlagen`, `firmenvorgabe.fsync_fehlgeschlagen`, `firmenvorgabe.rename_fehlgeschlagen`, `firmenvorgabe.ordner_fsync_fehlgeschlagen`, `firmenvorgabe.zustand_unklar` |

   Nach `firmenvorgabe.veraltet` hat die IT die Datei geändert. Der Dienst lädt sie im Pilot nicht neu (DI-E2 Punkt 3): Jede weitere Änderung
   endet mit demselben Code, bis der Dienst neu gestartet ist. Nachtrag 16.12.2026: Das gilt weiter; neu geladen wird nur nach einer eigenen
   Antwort ohne Code (DI-E2 Punkt 3). Ein Neuladen auch nach `veraltet` ist offen (`regelebenen` OPEN 35).
7. **Protokoll.** Jede Stufe, auch eine Ablehnung, ergibt genau eine Zeile nach `regelebenen` 15.6 mit dem Pseudonym des Partners. Keine Zeile
   und keine Nachricht an die Ansicht nennt ein Konto, einen Pfad oder den Inhalt der Datei.
8. **Fälle.** Den Weg prüfen die Fälle `faelle-schreiben/` des Vertrags `regelebenen` (15.12.5); der Bau des Dienstes übernimmt sie als
   Außentest. Eigene Fälle des Dienstes zu DI-E1 gibt es nicht, weil die Referenz des Dienstes `EinstellungSetzen` im Lauf nicht ausführt.
   Nachtrag 16.12.2026: Neu sind `schreiben-werte-erfolgreich`, `schreiben-werte-ungueltig`, `schreiben-lockerung-ein-admin` und
   `schreiben-lockerung-ohne-bestaetigung`. Das Neuladen, den Ladefehler beim Neuladen und die Lockerung prüfen Einheitstests in
   `rust/crates/dienst/src/ebenen/tests.rs`, den Weg im Lauf `rust/crates/dienst/tests/aufsicht.rs`.
   Nachtrag 16.12.2026, zweiter Teil: Neu sind `schreiben-lockerung-leseklassen` und `schreiben-lockerung-leseklassen-ein-admin`
   und der Einheitstest `eine_lockerung_von_leseklassen_ohne_zweiten_admin_ist_abgelehnt`. Die Schritte, die `leseklassen` schreiben,
   verschärfen jetzt, mit demselben Code und Ausgang je Schritt (`regelebenen` 15.12.5). In `aufsicht.rs` trägt die Datei den Eintrag des
   Admins vom Start an; die erste Änderung schreibt dieselbe Liste, die zweite die leere. alt: Die Datei begann mit `[]`, und die erste
   Änderung nahm den Eintrag auf, seit Stufe 2a für `leseklassen` eine Lockerung.

### DI-E2 Firmenvorgabe beim Start, Sperre und Neuladen (Entscheid 2)

1. **Prüfung beim Start.** Einmal beim Start, nach dem Lesen des Bestands (DI-L5 Punkt 4) und vor dem ersten Betrachter, prüft der Dienst die
   Datei `lauf.firmenvorgabe` ganz. Ordner und Datei öffnet er nur über Deskriptoren: den Ordner mit `O_RDONLY | O_DIRECTORY | O_NOFOLLOW |
   O_CLOEXEC`, die Datei relativ dazu mit `O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC`, dann `fstat` an beiden Griffen. Er prüft:
   - Datei, Ordner und Eltern wie der Leser in `regelebenen` 15.12.3 Stufe H3 (`vorgabe::h3_leser`): reguläre Datei, kein Verweis, Modus
     ohne `& 022`; die Datei gehört root oder dem Helfernutzer `werkbank-vorgabe`, der Ordner dem Helfernutzer, die Eltern bis `/` root.
     Jeder andere Eigentümer der Datei ist unsicher. Eine fehlende Datei ist keine reguläre Datei. Code `firmenvorgabe.datei_unsicher`.
     Herkunft: Entscheid des Orchestrators, 04.12.2026 (`regelebenen` OPEN 27); der Schreibhelfer nimmt weiter nur eine Datei des
     Helfernutzers an. alt: „Datei, Ordner und Eltern wie der Helfer in `regelebenen` 15.12.3 Stufe H3 (reguläre Datei, kein Verweis,
     Eigentümer, Modus ohne `& 022`, Eltern bis `/` root-eigen ohne `& 022`).“
   - Größe höchstens 1 048 576 Byte, Form wie Stufe H4 und die Zuordnung jedes Kontos zu einem Pseudonym (`regelebenen` 15.12.3, Ladefehler).
     Code `firmenvorgabe.ladefehler`.
2. **Ungültig heißt: kein Tor.** Scheitert eine Prüfung, startet der Dienst trotzdem, aber ohne Tor: kein `Personen::neu` („L4 und L10 im
   Dienst“ Punkt 8), niemand ist Admin, jede Änderung der Firmenvorgabe endet an Stufe 1 (DI-E1 Punkt 3), und jede Prüfung, die das Tor braucht,
   lehnt ab (fail closed). Er schreibt eine Zeile `wb-dienst: firmenvorgabe nicht geladen: <code>` nach stderr, ohne Pfad und Inhalt. Sitzungen,
   Liste und Ansicht laufen weiter. Der Exitcode ändert sich nicht.
   **Hinweis bei geladener Datei** (`regelebenen` OPEN 11, Entscheid des Orchestrators, 04.12.2026). Besteht die Datei alle Prüfungen,
   schreibt der Dienst je Hinweis des Ladens eine Zeile `wb-dienst: firmenvorgabe hinweis: <code>` nach stderr, ohne Konto, Pfad und
   Inhalt. Heute gibt es nur `firmenvorgabe.konto_unterstrich`: ein Konto mit `_` am Anfang in `admins`, das kein Admin ist; je solchem
   Konto eine Zeile. Das Tor entsteht, und Start und Exitcode ändern sich nicht. Neu, ohne alte Fassung.
3. **Neuladen nach dem eigenen Schreiben (Nachtrag 16.12.2026).**
   a. Nach einer Antwort des Helfers ohne Code (DI-E1 Punkt 5) liest der Dienst die Datei `lauf.firmenvorgabe` neu, mit derselben Prüfung
      wie beim Start (Punkt 1, `firmenvorgabe::pruefen` mit demselben Eigentümer) und derselben Zuordnung der Konten. Das Lesen und das
      Warten auf die Stelle laufen im Faden des Schreibwegs, nie in der Schleife; das Ergebnis kommt mit der Antwort über den Weckweg zurück.
      Ein Konto, das der Dienst schon zugeordnet hat, behält sein Pseudonym; nur ein neues Konto geht an die Stelle. Was die Datei nicht
      trägt, bleibt: die Ebenen der Gruppen und der Personen, Werte der Ebene `firma`, die die alte Datei nicht trug, und die
      Einstellungsdatei.
   b. **Ladefehler beim Neuladen.** Scheitert die Prüfung (`firmenvorgabe.datei_unsicher`, `firmenvorgabe.ladefehler`), bleibt der Stand vor
      der Änderung stehen: Stand, Basis und Zuordnung wie vorher, fail closed für die Änderung, nicht für den Dienst. Das Tor bleibt, und
      die Sperre entsteht nicht. Der Sender bekommt `Ablehnung {"grund": <Code>}`, die Zeile heißt `regel.abgelehnt` mit diesem Code, und
      der Dienst schreibt eine Zeile `wb-dienst: firmenvorgabe nicht neu geladen: <code>` nach stderr, ohne Pfad und Inhalt. Weil der Helfer
      die Datei ersetzt hat, ist die alte Basis veraltet: Jede weitere Änderung bekommt `firmenvorgabe.veraltet`, bis ein Laden gelingt.
   c. Sonst liest der Dienst die Datei in einem Lauf nur beim Start. Eine Änderung von Hand mit `sudo` oder über einen anderen Weg zum Helfer
      wirkt erst nach einem Neustart des Dienstes oder nach dem nächsten eigenen Schreiben. Es gibt kein Signal, kein Ereignis und kein
      Beobachten der Datei.
   alt: „**Neuladen heißt Neustart.** Der Dienst liest die Datei in einem Lauf genau einmal, beim Start. Eine Änderung von Hand mit `sudo`
   oder über einen anderen Weg zum Helfer wirkt erst nach einem Neustart des Dienstes. Einen eigenen Weg zum Neuladen gibt es im Pilot nicht:
   kein Signal, kein Ereignis, kein Beobachten der Datei. Übernimmt der Dienst nach DI-E1 Punkt 5 eine eigene Änderung, ist das kein
   Neuladen: Er kennt den Inhalt, den er gesendet hat, und die Prüfsumme aus der Antwort.“
4. **Die Sperre bleibt.** Nach `firmenvorgabe.zustand_unklar` sperrt der Dienst bis zu seinem Ende. Jedes weitere `EinstellungSetzen` mit
   `ebene` `firma` bekommt `{"grund": "firmenvorgabe.zustand_unklar"}`, ohne den Helfer anzusprechen (Stufe 0a). Der Dienst übernimmt keinen
   neuen Stand und baut kein neues Tor; es gilt der Stand vor der gescheiterten Änderung. Andere Ereignisse bleiben unberührt. Die Sperre lebt nur
   im Prozess. Nach dem Neustart prüft der Dienst die Datei nach Punkt 1 neu, ihr Inhalt ist die neue Basis, und die Sperre ist aufgehoben.
5. **Zustand im Prüfmodus.** Mit `lauf.firmenvorgabe` trägt die Antwort auf `Zustand` `dienst.firmenvorgabe {"sha256", "code", "gesperrt"}`:
   die Prüfsumme der geladenen Bytes oder `null`, der Code der Prüfung oder `null`, und ob der Dienst gesperrt ist. Ohne den Schlüssel fehlt das
   Feld; kein bestehender Fall ändert sich.
6. **Fälle.** `die2_vorgabe_start`: Eine gültige Datei ist geladen; nach einer Änderung der Datei im Lauf, einem `Starten` und einem zweiten
   Betrachter nennt der Zustand weiter die Prüfsumme des Starts. `die2_vorgabe_start_unsicher` (Datei für Gruppe oder andere schreibbar),
   `die2_vorgabe_start_verweis`, `die2_vorgabe_start_ordner_offen` und `die2_vorgabe_start_ladefehler`: die Zeile mit dem Code, `code` im Zustand,
   `Starten` geht weiter. Die Referenz prüft Dateiart, Modus von Datei und Ordner, Größe und Form. Eigentümer und Eltern prüft der Bau mit einem
   Einheitstest, denn ein Fall kann keine Datei eines anderen Kontos anlegen; die Zuordnung der Konten kommt mit dem Kanal zur Stelle. Die Sperre
   prüft der Fall `schreiben-sperre-bis-neuladen` in `regelebenen` 15.12.5; dort heißt `neuladen` für den Dienst: Neustart.
7. **Wirkung des Neuladens auf laufende Sitzungen (Nachtrag 16.12.2026; `regelebenen` OPEN 35, G5).** Die Trennung:
   - **Ab dem nächsten Zugriff:** Was der Dienst bei jedem Zugriff aus seinem Stand liest. Das sind die Nachricht `Einstellungen` an jeden
     Betrachter, `Schutzstand` und `Fristen`, die Prüfung eines neuen `Starten` (Stufe 16a, `modellklassen`) und die Admins der nächsten
     Änderung. Klassen und Freigaben, die Datentor oder Stelle bei jedem Zugriff prüfen, wirken ab ihrem nächsten Zugriff, aber nur ohne
     Umbau des Laufs.
   - **Erst beim nächsten Start:** Ein laufender Agent behält die Werte seines Starts: Einschluss, Netz und Modell. Das Modell einer
     laufenden Sitzung bleibt bis zu ihrem Ende; die Ansicht zeigt dazu einen Hinweis. Nach einer Lockerung gilt sie erst für die nächste
     Sitzung.
   - **Erst beim nächsten Start des Dienstes:** Die Arbeitskopie der Einstellungsdatei (Nachtrag „Arbeitskopie nach E4“) schreibt der Dienst
     beim Start. Werte, die nur über sie wirken, etwa die Optionen und die Grenzen des Effort, ändern sich mit dem Neuladen nicht.
   - Ist unklar, zu welcher Seite ein Wert gehört, gilt: erst beim nächsten Start (`regelebenen` OPEN 35).

### DI-E3 Worker anfordern (Entscheid 3)

Wie ein Worker im Pilot entsteht, steht in DI-L1 Punkt 7. Der Kanal, über den ein Agent einen Worker anfordert, und der Vorgang
`worker.anfordern` stehen im Nachtrag „Kanal zur Stelle (L6, Nr. 98)“. Dieser Abschnitt legt keinen eigenen Kanal fest.

### DI-E4 Löschen mit dem Gespräch (Entscheid 4)

1. **Regel.** „Endgültig löschen“ in der Ansicht (Vertrag `seite`, B16), im Dienst das Ereignis `Loeschen` (DI-L3 Punkt 4), entfernt das Gespräch
   der gelöschten Sitzung mit. Grund: Der Nutzer erwartet von „endgültig“, dass die Unterhaltung weg ist; sonst bliebe sie ohne Ende liegen.
   Arbeitsordner, Protokollkette, Stelle und Halter entfernt `Loeschen` weiter nie.
2. **Ort.** Nach dem Vertrag `start`, Fassung 2, Abschnitt „Fortsetzen in „Lauf starten““, Absatz „Ablage des Gesprächs“, liegt das Gespräch in
   `<zustandsordner>/gespraeche/<sitzung>/` im Zustandsordner der Installation, mit `gespraech.json` und dem Zustandsordner des Harness. Neuer
   optionaler Schlüssel **`lauf.gespraeche`** der Startdatei, in beiden Betriebsarten: der Ordner `gespraeche` dieses Zustandsordners, ein
   absoluter Pfad, geprüft wie `lauf.bestand`. Das Paket schreibt ihn. Ohne den Schlüssel entfernt `Loeschen` kein Gespräch, wie vor diesem
   Nachtrag. Der Dienst baut den Pfad nur aus `lauf.gespraeche` und der Kennung; er liest dafür keine Datei.
3. **Welche Gespräche.** Für die Sitzung und für jeden beendeten Worker, dessen Eintrag mit ihr geht (DI-L3 Punkt 5), den Eintrag
   `<lauf.gespraeche>/<kennung>` mit allem darin. Ausnahme: Eine Sitzung mit `fortgesetzt_als` hat kein eigenes Gespräch mehr. Es gehört der
   Sitzung, die es fortsetzt, und „Lauf starten“ benennt es beim Start dieser Sitzung um; der Dienst entfernt für sie nichts. Sonst verlöre ein
   Start, der noch umbenennt, sein Gespräch. Fehlt `lauf.gespraeche` oder der Eintrag, entfernt der Dienst nichts, und das ist kein Fehler
   (eine Sitzung der Fassung 1, ein Start, der vor dem exec scheiterte, die alte Kennung nach dem Fortsetzen).
4. **Nur über Deskriptoren.** Bei jedem `Loeschen` öffnet der Dienst `lauf.gespraeche` einmal mit `openat(AT_FDCWD, …, O_RDONLY | O_DIRECTORY |
   O_NOFOLLOW | O_CLOEXEC)` und hält den Griff bis zum Ende des Ereignisses. `fstat` muss den effektiven Benutzer als Eigentümer und den Modus
   genau 0700 zeigen; sonst entfernt er nichts. Darunter entfernt er jeden Eintrag wie den Ordner einer Sitzung (DI12 Punkt 12) mit
   `loeschen::sitzung_entfernen` relativ zu diesem Griff: Name nur in der Form `s-<Ziffern>`, `statat` mit `AT_SYMLINK_NOFOLLOW`, ein Ordner nur
   über `openat` mit `O_DIRECTORY | O_NOFOLLOW` und gleichem Gerät und Inode wie bei `statat`, `unlinkat` relativ zum offenen Ordner, ein Verweis
   oder eine Datei als sie selbst und nie ihr Ziel, Tiefe höchstens `TIEFE_MAX`. Danach prüft er mit `statat` und `AT_SYMLINK_NOFOLLOW`, dass der
   Eintrag fehlt. Kein Pfadtext erreicht einen Aufruf außer `lauf.gespraeche` selbst.
5. **Reihenfolge und Fehler.** Der Dienst prüft zuerst DI-L3 Punkt 4 ganz. Dann entfernt er die Gespräche, erst danach Eintrag, Kern, Träger und
   Abos. Scheitert das Öffnen oder die Prüfung von `lauf.gespraeche` oder liegt der Eintrag danach noch da, ist die Antwort
   `Ablehnung {"grund": "gespraech_nicht_geloescht"}` nur an den Sender. Liste, Bestand, Kern und Abos bleiben dann unverändert; ein neues
   `Loeschen` versucht es wieder. Ein Teil des Gesprächs kann dann schon fehlen. Ein `Fortsetzen` endet in „Lauf starten“ dann fail closed oder
   im Harness, nie mit einem stillen Neustart (Vertrag `start`). Der Dienst schreibt eine Zeile `wb-dienst: gespraech nicht geloescht: <grund>`
   nach stderr, ohne Pfad und Kennung, mit `grund` aus `gespraeche_unsicher` (kein Ordner, ein Verweis, fremder Eigentümer, Modus nicht 0700),
   `oeffnen` (ein anderer Fehler beim Öffnen) und `rest` (der Eintrag liegt noch da). `gespraech_nicht_geloescht` ist ein neuer fester Grund von
   DI-L3; `Loeschen` trägt in der Ablehnung weiter nur `grund`.
6. **Was weiter nie entfernt wird:** der Arbeitsordner, die Protokollkette, der Zustand der Stelle und des Halters, die Ordner und Dateien von
   „Lauf starten“ (`lauf.sitzungen`, `lauf.ziellisten`, `lauf.laufzeit`, Marker), die Gespräche anderer Sitzungen und jede Datei außerhalb des
   Ordners des Dienstes außer `<lauf.gespraeche>/<kennung>` nach Punkt 3.
7. **Grenze (hergeleitet).** Eine laufende Sitzung lässt sich nicht löschen (`sitzung_laeuft`); ihr Harness schreibt dann nicht mehr in das
   Gespräch. Zwischen der Prüfung und dem Entfernen kann nur ein Prozess desselben Kontos außerhalb eines Einschlusses den Baum ändern; einen
   Verweis, den er dabei setzt, entfernt der Dienst als Verweis. Der Zustandsordner liegt außerhalb jedes Einschlusses (Vertrag `start`).
8. **Fälle.** `die4_loeschen_gespraech`: Das Gespräch eines Orchestrators und seines beendeten Workers ist danach weg, das einer laufenden
   Sitzung und ein fremder Eintrag bleiben; in jedem Gespräch liegt ein Verweis auf einen Ordner und einer auf eine Datei außerhalb, beide Ziele
   bleiben. `die4_loeschen_gespraech_fortgesetzt`: Löschen einer fortgesetzten Sitzung lässt ihr Gespräch liegen; eine Sitzung ohne Gespräch
   löscht ohne Fehler. `die4_loeschen_gespraeche_unsicher`: `lauf.gespraeche` mit Modus 0755 ergibt `gespraech_nicht_geloescht`, die Zeile
   `gespraeche_unsicher`, und die Sitzung bleibt. Ein Fehler mitten im Entfernen (`rest`) ist im Fall nicht herstellbar, weil der Prüfclient unter
   Linux als root eines Nutzer-Namensraums läuft; ihn prüft der Bau mit einem Einheitstest neben denen von `loeschen.rs`.

### Gegenproben des Nachtrags 27.11.2026

| Mutant | Regel | Änderung |
|---|---|---|
| `loeschen_gespraech_bleibt` | DI-E4 | `Loeschen` entfernt kein Gespräch |
| `loeschen_folgt_verweis` | DI-E4 | das Entfernen folgt einem Verweis im Gespräch und löscht sein Ziel außerhalb |
| `loeschen_gespraeche_ganz` | DI-E4 | `Loeschen` entfernt jeden Eintrag unter `lauf.gespraeche`, auch die Gespräche anderer Sitzungen |
| `loeschen_fortgesetzt_gespraech` | DI-E4 | `Loeschen` einer fortgesetzten Sitzung entfernt das Gespräch unter ihrer Kennung |
| `vorgabe_start_ungeprueft` | DI-E2 | der Dienst nimmt beim Start jede lesbare Datei als Firmenvorgabe an |
| `vorgabe_neu_geladen` | DI-E2 | der Dienst liest die Firmenvorgabe im Lauf neu |

Mutanten des Löschcodes laufen nur in einem Einschluss auf dem Linux-Baurechner.

### Prüfmittel des Nachtrags 27.11.2026

Der Prüfclient kennt drei neue Angaben:
- Fall-Feld `gespraeche` `{"vorher": [<Kennung>…], "modus": "0700"}`: Ordner `<base>/gespraeche` (Platzhalter `@gespraeche`) mit je einem Gespräch
  (`gespraech.json` mit 0600, ein Zustandsordner des Harness mit Unterordnern, ein Verweis auf den Ordner `<base>/aussen` und einer auf eine Datei
  darin). `ende.gespraeche_inhalt` nennt die Einträge danach, `ende.aussen_inhalt` alles unter `<base>/aussen`, `ende.gespraech_protokoll` die
  Gründe der Zeilen `wb-dienst: gespraech nicht geloescht: <grund>`.
- Fall-Feld `firmenvorgabe` `{"inhalt": <JSON>` oder `"text": <Text>, "modus": "0644", "ordner_modus": "0755", "art": "datei" | "verweis"}`:
  `<base>/vorgabe/firmenvorgabe.json` (Platzhalter `@firmenvorgabe`); `verweis` macht den Namen zu einem Verweis auf eine gültige Datei.
  `ende.vorgabe_protokoll` nennt die Codes der Zeilen `wb-dienst: firmenvorgabe nicht geladen: <code>`.
- Schritt `VorgabeAendern {"inhalt": <JSON>}`: ersetzt die Datei im Lauf (neue Datei daneben, Umbenennen).

### Ersetzte Stellen

- DI-L1 Punkt 7: Wie ein Worker im Pilot entsteht (Entscheid 3).
- DI-L3 Punkt 5: `Loeschen` entfernt das Gespräch mit; „das Gespräch des Harness“ fällt aus der Liste dessen, was es nie entfernt (Entscheid 4).
- „L4 und L10 im Dienst“ Punkt 6: Der Dienst schreibt die Datei nicht selbst, sondern über den Helfer (Entscheid 1); die Sperre ist nicht mehr
  vorläufig, und Neuladen heißt Neustart (Entscheid 2).

## Nachtrag 27.11.2026: Ereignisse des Dienstes beim Verbinden

Grundlage: Projektentscheid, 27.11.2026: Der Dienst nennt beim Verbinden in einer Nachricht die Ereignisse, die er trägt. Die Ansicht zeigt einen
Bedienweg nur, wenn sein Ereignis darin steht (Vertrag `seite`, `rust/spec/VERTRAEGE.md` OF8). Dazu Projektentscheide vom 27.11.2026: Die Liste gilt je
Verbindung, nicht je Dienst. `Freigabe` steht nur in der Liste des lokalen Wegs, und nur mit dem Kanal zur Stelle. Über `dienst.sock` lehnt der
Dienst jede Freigabe mit `freigabe_nur_lokal` ab; im Browser sind Anträge nur zu lesen, und eine Bindung des Menschen an die Brücke gibt es nicht.
Die neue Regel heißt DI-E5. Wo dieser Abschnitt nichts sagt, gelten DI1 bis DI12 und die Nachträge davor unverändert. Die Fälle liegen in
`faelle-ausstehend/` und `erwartet-ausstehend/`.

### DI-E5 Ereignisliste je Verbindung

1. **Nachricht.** `{"art": "Ereignisliste", "fassung": 1, "ereignisse": ["<Art>", …]}` im Rahmen `Nachricht` (0x06), gebaut über `json_rahmen`
   (DI3). Sie hat genau diese drei Schlüssel und kein `t`. Sie kommt vom Dienst, nie von einem Kern.
2. **Wann.** Genau einmal je Verbindung, als erster Rahmen des Dienstes an diesen Betrachter. Auf `dienst.sock` folgt sie direkt auf das
   Annehmen, auf dem lokalen Weg direkt auf das Hallo (DI-L11 Punkt 2). In beiden Fällen schickt der Dienst sie, bevor er den Kernen `Verbinden`
   gibt. Danach folgen die Nachrichten des Verbindens unverändert (DI4; im Lauf DI12 Punkt 10: `Einstellungen`, `Routen`, `Sitzungsliste`,
   `Anfragen`, `Agenten`, `Startwahl`). Später kommt sie nie wieder, auch nicht nach einem Neubau des Kerns (DI6), nach `Starten` oder nach einer
   neuen `Sitzungsliste`. Grund für die erste Stelle: Die Ansicht kennt die Liste, bevor sie etwas zeigt, und zeigt nie kurz einen Bedienweg, den
   die Verbindung nicht trägt. Die Liste ändert sich während einer Verbindung nie, denn sie hängt nur von Betriebsart, Weg und Startdatei ab.
   Für die Liste gibt der Dienst dem Kern keine Meldung `Socket` (DI5), denn kein Kern kennt den Betrachter zu dieser Zeit.
3. **Inhalt und Grenzen.** `ereignisse` nennt genau die Arten des Rahmens `Ereignis` (0x01), die die Weiche dieser Verbindung annimmt (Punkt 4):
   nie eine Art mehr und nie eine weniger. Die Einträge stehen in Bytefolge, jeder genau einmal. Es sind höchstens 64 Einträge, jeder ein Text der
   Form `^[A-Z][A-Za-z]{0,31}$`. Nie in der Liste stehen die Rahmen des Prüfmodus (`Uhr`, `Stumm`, `Zustand`, `Kernfehler`), denn sie sind keine
   Ereignisse (DI9), und nie die Arten anderer Absender (`Verbinden`, `Trennen`, Träger, Kern, Stelle, Gateway, Uhr; DI3).
4. **Weiche.** Für jedes Ereignis gilt diese Prüffolge:
   1. DI3 bis `feld_verboten`, unverändert, mit den Feldern von DI-L11 Punkt 7. Die Art-Prüfung von DI3 ist die erste Stufe der Weiche: Eine Art
      außerhalb des Katalogs der Verbindung (Tabelle) ist der Fehler `art_nicht_erlaubt`, und die Verbindung endet.
   2. Direkt nach `feld_verboten` die festen Ablehnungen der Weiche: Sie folgen allein aus Art, Betriebsart, Weg und Startdatei, ohne Blick auf
      die übrigen Felder des Ereignisses und auf den Zustand. Es sind `nicht_im_lauf`, `freigabe_nur_lokal` und `stelle_nicht_erreichbar` nach der
      Tabelle. Der Rahmen `Ablehnung` geht nur an den Sender, die Verbindung bleibt, kein Kern sieht das Ereignis.
   3. Sonst ist das Ereignis **angenommen**: Es geht an seinen Empfänger (den Kern seiner Sitzung, den Raumkern oder einen Weg des Dienstes) und
      durchläuft dort dessen Prüffolge.

   | Art | ohne `lauf`, `dienst.sock` | ohne `lauf`, lokal | mit `lauf`, `dienst.sock` | mit `lauf`, lokal ohne `lauf.stelle` | mit `lauf`, lokal mit `lauf.stelle` |
   |---|---|---|---|---|---|
   | `Abo`, `Groesse`, `Text`, `Taste`, `Einfuegen`, `Antwort`, `RouteWaehlen`, `OrdnerLesen`, `InhaltSuchen` | angenommen | angenommen | angenommen | angenommen | angenommen |
   | `RaumWechsel` | angenommen | angenommen | `nicht_im_lauf` | `nicht_im_lauf` | `nicht_im_lauf` |
   | `EinstellungSetzen` | angenommen | angenommen | `nicht_im_lauf`, nach dem Bau von L4 und L10 angenommen | wie links | wie links |
   | `Freigabe` | `freigabe_nur_lokal` | `stelle_nicht_erreichbar` | `freigabe_nur_lokal` | `stelle_nicht_erreichbar` | angenommen |
   | `Starten`, `Beenden`, `Umbenennen`, `Loeschen`, `Fortsetzen`, `Wiederbeleben`, (08.12.) `Pausieren`, `Abschalten`, `Wecken` (DI-R8 Punkt 4) | `art_nicht_erlaubt` | `art_nicht_erlaubt` | angenommen | angenommen | angenommen |
   | jede andere Art | `art_nicht_erlaubt` | `art_nicht_erlaubt` | `art_nicht_erlaubt` | `art_nicht_erlaubt` | `art_nicht_erlaubt` |

   Der Katalog einer Verbindung sind die Arten, die dort nicht `art_nicht_erlaubt` ergeben. `ERLAUBT` (DI3) bleibt die Liste der Arten, die zu
   einem Kern oder zum Weg L9 gehen; die Ereignisse des Dienstes im Lauf kommen dazu (Nachtrag „Oberfläche L1, L2, L3, L5, L6, L11“).
   `EinstellungSetzen` im Lauf fällt nach „L4 und L10 im Dienst“ Punkt 1 aus `nicht_im_lauf` heraus. Bis zu diesem Bau lehnt die Weiche es ab, und
   die Liste nennt es nicht; die Liste folgt immer der Weiche des Baus, nie einem geplanten Stand.
5. **Freigabe.** Über `dienst.sock` ergibt jede `Freigabe` in beiden Betriebsarten `freigabe_nur_lokal`, gleich was sie sonst trägt. Die Nachrichten
   `Anfragen` und `Anfrage` gehen weiter an jeden Betrachter, auch über die Brücke: Der Browser liest Anträge, entscheidet sie aber nie. Auf dem
   lokalen Weg ohne `lauf.stelle`, also auch ohne `lauf`, ergibt jede `Freigabe` an der Weiche `stelle_nicht_erreichbar`. Das ist derselbe Grund wie
   in DI-L6 Punkt 5 für „`lauf.stelle` nicht gesetzt“; er steht jetzt vor der Prüffolge von DI-L6 Punkt 4. Nur auf dem lokalen Weg mit `lauf.stelle`
   ist `Freigabe` angenommen. Dann gilt DI-L6 Punkt 4 mit dem Nachtrag „Kanal zur Stelle (L6, Nr. 98)“; ist die Stelle in diesem Augenblick nicht
   erreichbar, bleibt die Antwort `stelle_nicht_erreichbar` nach DI-L6 Punkt 5. Ohne `lauf` erreicht eine `Freigabe` nie einen Kern.
6. **Prüfmodus und Betrieb.** Die Liste hängt nicht von `pruefmodus` ab: Mit und ohne Prüfmodus ist sie für dieselbe Verbindung gleich, und sie
   kommt in beiden. Ob die Rahmen des Prüfmodus gelten, sagt allein `pruefmodus` (DI9). Mit `lauf` gilt die Tabelle in den Spalten „mit `lauf`“.
7. **Eine Stelle im Bau.** Die Liste entsteht aus derselben Funktion, die die Weiche für jedes Ereignis fragt: Die Liste ist die Menge der Arten
   des Katalogs aller Betriebsarten, für die diese Funktion auf dieser Verbindung „angenommen“ sagt. Der Dienst führt keine zweite Liste. Eine neue
   Art des Dienstes steht damit von selbst in der Liste, sobald die Weiche sie annimmt.
8. **Was die Liste nicht zusagt.** Sie sagt, dass die Weiche eine Art annimmt, nicht, dass ein Ereignis gelingt. `OrdnerLesen` steht in der Liste
   und ergibt heute `klasse_gesperrt` (Nachtrag L9 Punkt 6). `Loeschen` steht im Lauf in der Liste und lehnt eine laufende Sitzung ab.
9. **Ansicht.** Die Ansicht liest die Nachricht an einer Stelle (Vertrag `seite`). Unbekannte Namen übergeht sie. Ohne die Nachricht oder bei
   falscher Form (andere `fassung`, `ereignisse` keine Liste von Texten) gilt für sie keine Art als getragen, deren Bedienweg eine Lücke von
   `rust/spec/VERTRAEGE.md` Abschnitt 4 schließt.
10. **Geänderte Erwartungen.** Drei bestehende Fälle schicken eine `Freigabe` über `dienst.sock`. Ihre neuen Erwartungen liegen in
    `erwartet-ausstehend/`, gemessen mit der Referenz:
    - `di12_lauf_ereignisse`: Die `Freigabe` mit dem fremden Schlüssel `wahl` ergibt `freigabe_nur_lokal` statt `sitzung_unbekannt`.
    - `dil6_heute`: Alle drei `Freigabe` ergeben `freigabe_nur_lokal` statt `sitzung_unbekannt`, `nachweis_ungueltig` und `nachweis_fehlt`.
    Nachtrag 27.11.2026: Die alten Gründe dieser zwei Sätze sind die Erwartungen in `erwartet/` vor DI-E5. Die früher hier genannten Gründe
    (`ereignis_ungueltig` bei `di12_lauf_ereignisse`; `anfrage_unbekannt`, `ereignis_ungueltig` und `ereignis_ungueltig` bei `dil6_heute`) standen nur
    in den ausstehenden Erwartungen des Nachtrags „Oberfläche L1, L2, L3, L5, L6, L11“ in `erwartet-ausstehend/`, nie in `erwartet/`.
    - `dil6_freigabe_lauf`: Alle neun `Freigabe` ergeben `freigabe_nur_lokal` statt der Gründe der Prüffolge von DI-L6 Punkt 4
      (`ereignis_ungueltig`, `begruendung_nur_bei_ablehnen`, `begruendung_ungueltig`, `sammelfreigabe`, `nachweis_fehlt`, `nachweis_ungueltig`,
      `anfrage_unbekannt`, `ereignis_ungueltig`, `anfrage_unbekannt`).
    Sonst ändert sich in diesen drei Fällen nichts, im sichtbaren wie im verdeckten Satz.
    Grund: Projektentscheid, 27.11.2026 (Punkt 5). Die Prüffolge von DI-L6 Punkt 4 ist damit über `dienst.sock` nicht mehr erreichbar; ihre Fälle
    gehören auf den lokalen Weg mit `lauf.stelle` (Nachtrag „Kanal zur Stelle (L6, Nr. 98)“). Kein anderer Fall ändert sich: Der Prüfclient legt
    `Ereignisliste` nur in Fällen mit dem Feld `ereignisliste` ab (Prüfmittel unten).
11. **Fälle.** `die5_liste_einzel` (ohne `lauf`, beide Wege, mit und ohne Prüfmodus gleich), `die5_liste_lauf` (mit `lauf` über `dienst.sock`:
    jede Art des Katalogs aller Betriebsarten einmal, die Antworten belegen die Tabelle), `die5_liste_lokal_stelle` (mit `lauf.stelle`: lokal mit
    `Freigabe`, über `dienst.sock` ohne), `die5_liste_lokal_ohne_stelle` (lokal ohne `lauf.stelle`: `stelle_nicht_erreichbar`),
    `die5_liste_einmal` (die Liste kommt als erster Rahmen und nach `Starten`, `Beenden` und einer neuen Verbindung nicht noch einmal) und
    `die5_liste_betrieb` (ohne Prüfmodus dieselbe Liste wie mit). Jeder Fall hat einen verdeckten Zwilling mit anderen Namen und Werten.

### Gegenproben des Nachtrags 27.11.2026: Ereignisliste

| Mutant | Regel | Änderung |
|---|---|---|
| `ereignisliste_fehlt` | DI-E5 | der Dienst schickt keine `Ereignisliste` |
| `ereignisliste_nicht_zuerst` | DI-E5 | die `Ereignisliste` kommt nach den Nachrichten des Verbindens statt davor |
| `ereignisliste_wiederholt` | DI-E5 | die `Ereignisliste` kommt nach jeder neuen `Sitzungsliste` noch einmal |
| `ereignisliste_mit_abgelehnter` | DI-E5 | die Liste über `dienst.sock` nennt `Freigabe`, die die Weiche dort ablehnt |
| `ereignisliste_ohne_angenommene` | DI-E5 | die Liste nennt `OrdnerLesen` nicht, das die Weiche annimmt |
| `ereignisliste_ohne_lauf_arten` | DI-E5 | die Liste nennt im Lauf nur `ERLAUBT`, ohne die Ereignisse des Dienstes |
| `ereignisliste_je_dienst` | DI-E5 | die Liste hängt nicht vom Weg ab: der lokale Weg bekommt die Liste von `dienst.sock` |
| `ereignisliste_unsortiert` | DI-E5 | die Einträge stehen in der Reihenfolge des Katalogs statt in Bytefolge |
| `freigabe_ueber_bruecke` | DI-E5 | über `dienst.sock` geht eine `Freigabe` in die Prüffolge von DI-L6 statt `freigabe_nur_lokal` |
| `freigabe_grund_falsch` | DI-E5 | über `dienst.sock` lautet die Ablehnung einer `Freigabe` `stelle_nicht_erreichbar` statt `freigabe_nur_lokal` |
| `freigabe_lokal_ohne_stelle` | DI-E5 | auf dem lokalen Weg ohne `lauf.stelle` geht eine `Freigabe` in die Prüffolge von DI-L6 |

### Prüfmittel des Nachtrags 27.11.2026: Ereignisliste

Der Prüfclient kennt ein neues Fall-Feld `ereignisliste` (Wahrheitswert, Vorgabe false). Ohne das Feld legt er eine Nachricht `Ereignisliste` nicht
unter `nachrichten` ab; er zählt sie wie jeden Rahmen für das Warten im Schritt `Verbinden`. So bleibt jede bestehende Erwartung gleich, und kein
bestehender Fall prüft weniger als vorher. Mit dem Feld steht die Nachricht an ihrer Stelle in `nachrichten`. Die Fälle `die5_*` tragen das Feld.

## Nachtrag 27.11.2026: Kanal zur Stelle (L6, Nr. 98)

Grundlage: DI-L6 und DI-L11 des Nachtrags „Oberfläche L1, L2, L3, L5, L6, L11“, Vertrag `stelle` Abschnitt 14 (Transport) und Vertrag `peerkanal` Fassung 1. Dieser Nachtrag legt fest, wie der Dienst die Stelle erreicht. Was DI-L6 und DI-L11 über Ereignisse, Gründe und Nachrichten an Kern und Ansicht sagen, gilt unverändert; wo dieser Nachtrag nichts sagt, gelten DI1 bis DI12 und die Abschnitte 15 bis 21c.

1. **Ort.** Der Kanal sitzt in einem eigenen Modul des Dienstes (`src/stelle.rs`). An die Schleife ist er an genau zwei Stellen angebunden: an die Wirkung `an_stelle` des Kerns (Abschnitt 5, letzter Punkt; bisher nicht weitergegeben) und an das Ereignis `Freigabe` im Lauf (DI-L6 Punkt 4).
2. **Schlüssel `lauf.stelle`. Dieser Punkt ersetzt DI-L6 Punkt 2** (Nachtrag „Oberfläche L1, L2, L3, L5, L6, L11“); es gibt nur diese eine Form. Er trägt die erwartete Kennung der Stelle: `{"ordner": "/abs/pfad", "erwartet": {"uid": <Zahl>}}` unter Unix, `{"erwartet": {"sid": "<SID>"}}` unter Windows. Die Kanalnamen sind fest: `stelle-mensch` für `mcp.offene` und `mcp.entscheiden`, `stelle-kern` für `person.pseudonym` und `worker.anfordern` (Vertrag `stelle` Abschnitt 14.1). `erwartet` ist Pflicht. Dazu kommt wahlweise `nachweis` (Punkt 17): `{"schluessel": "/abs/pfad", "konten": {"uid-<uid>": "ps_<32 Hex>", …}}`, unter Windows mit `sid-<SID in Kleinbuchstaben>` (DI-L11 Punkt 4; Entscheid des Orchestrators, 16.12.2026; alt: „unter Windows mit `sid-<SID>`“), höchstens 256 Konten. Fehlt der Schlüssel oder hat `lauf.stelle` eine andere Form, ist die Startdatei ungültig (Exitcode 2, Grund `lauf_stelle_ungueltig`), und es gibt keinen Kanal. Es gibt keinen Rückfall auf „wer auch immer am Socket sitzt“. Ohne `lauf.stelle` gibt es keinen Kanal; eine Freigabe des lokalen Wegs ist dann `stelle_nicht_erreichbar` (DI-L6 Punkt 5), eine über `dienst.sock` immer `freigabe_nur_lokal`.
3. **Prüfung der Gegenseite.** Der Dienst verbindet als Client von `peerkanal` (`verbinden` mit `erwartet` aus Punkt 2, Frist 2 s). `peerkanal` misst die Kennung des Servers am verbundenen Socket oder an der Pipe, bevor ein Nutzbyte geht. Passt sie nicht, gibt es keine Verbindung. Ein Pfad, ein Kanalname oder ein Text der Gegenseite zählen nie als Beleg.
4. **Eine Verbindung je Anfrage.** Je Vorgang öffnet der Dienst eine neue Verbindung, schreibt genau eine Zeile nach Vertrag `stelle` Abschnitt 13.3, liest genau eine Antwortzeile (höchstens 2 097 152 Byte mit dem LF, wie der Rahmen; Frist 5 s) und schließt. Der Kanal läuft in einem eigenen Faden; die Schleife blockiert nie an der Stelle. Die Antwort kommt über den Wecksocket in die Schleife und wird dort in der Reihenfolge des Eingangs verarbeitet. Es gibt einen Wecksocket für alle Fäden des Dienstes. Jede Nachricht trägt ihre Art als Aufzählung mit einem Wert je Quelle (lokaler Weg, Stelle); die Schleife verteilt nach der Art und liest keine Daten, deren Art sie nicht geprüft hat. Gebaut ist in dieser Stufe: Der Faden legt jede Antwort in eine eigene Warteschlange, und die Schleife holt sie in jeder Runde ab (`stelle::Faden::abholen`). Eine Runde der Schleife wartet ohnehin höchstens ihren Takt von 2 ms; einen eigenen Deckel für den Kanal braucht sie darum nicht. Den gemeinsamen Wecksocket mit der Art je Quelle legt an, wer den lokalen Weg baut (DI-L11); dann ergänzt der Kanal seinen Wert. Die Frist hält auch unter Signalen (Nachtrag 29.11.2026): Jedes Lesen der Antwort geht über `frist::Strom` mit 5 s je Lesen; ein `EINTR` ist kein Fehler und nie `stelle_nicht_erreichbar`. Test (Linux): `ein_signal_beim_warten_auf_die_antwort_endet_die_frist_nicht` in `rust/crates/dienst/tests/frist.rs` (Prüfbau).
5. **Ausfall ist nie eine Freigabe (fail closed).** Scheitert die Verbindung, die Prüfung der Gegenseite, das Schreiben, das Lesen oder eine Frist, oder ist die Antwort nicht von der Form unten, gilt für `Freigabe` der Grund `stelle_nicht_erreichbar` bzw. `stelle_antwort_ungueltig`. Beide gehen wie die übrigen Ablehnungen von DI-L6 nur an den Sender, als `Ablehnung {"grund", "code", "text"}`: `{"grund": "stelle_nicht_erreichbar", "code": "stelle_nicht_erreichbar", "text": "Stelle nicht erreichbar"}` bzw. `{"grund": "stelle_antwort_ungueltig", "code": "stelle_antwort_ungueltig", "text": "Antwort der Stelle ungueltig"}`. Der Kern bleibt unverändert, die Anfrage bleibt offen. Es gibt keinen zweiten Versuch über einen anderen Weg und keinen Weg ohne Prüfung, auch nicht im Prüfmodus.
6. **Form der Antworten.** Der Dienst nimmt von `mcp.entscheiden` nur `{"ok": true, "ergebnis": "erteilt", "anfrage": <gesendete Kennung>, "einloesen_bis_ms": <Ganzzahl>}` oder `{"ok": true, "ergebnis": "abgelehnt", "anfrage": <gesendete Kennung>}` an, genau diese Schlüssel. `{"ok": false, "code": <Code der Form stelle.*>, "grund": <Text>}` ist eine Ablehnung der Stelle (DI-L6 Punkt 5, `stelle_abgelehnt` mit `code`). Alles andere ist `stelle_antwort_ungueltig`. Erst eine angenommene Antwort `erteilt` oder `abgelehnt` gibt dem Kern `AnfrageStand`.
7. **Was an die Stelle geht.** Die Eingabe von `mcp.entscheiden` baut der Dienst aus genau drei Werten: `anfrage` und `entscheidung` des Ereignisses und dem `nachweis`, den er selbst bildet (Punkt 17). Die `begruendung` bleibt beim Dienst (DI-L6 Punkt 4) und geht in `AnfrageStand` an den Kern, nie an die Stelle.
8. **Anfragen holen** (DI-L6 Punkt 3). `mcp.offene` je Sekunde, solange ein Betrachter verbunden ist. Scheitert der Abruf, entstehen keine neuen Ereignisse `Anfrage`; bekannte Anfragen bleiben, wie der Kern sie kennt. Der Dienst gibt eine offene Anfrage nur dem Kern der Sitzung, deren Kennung in `sitzung` der Antwort steht (Vertrag `stelle` 14.3).
9. **Konto zu Pseudonym** (DI-L11 Punkt 4). Je Verbindung des lokalen Wegs fragt der Dienst einmal `person.pseudonym` mit der Kennung `uid-<uid>` oder `sid-<SID in Kleinbuchstaben>` aus `wer` (Entscheid des Orchestrators, 16.12.2026: `S-1-5-21-1-2-3-1001` ergibt `sid-s-1-5-21-1-2-3-1001`; alt: „`sid-<SID klein>`“). Der Name des Kontos geht nie an die Stelle. Gibt die Stelle kein Pseudonym (Ausfall, Ablehnung, falsche Form `^ps_[0-9a-f]{32}$`), hat der Betrachter kein Pseudonym: Er ist nie Admin, und `setzen` bekommt `wer: null` (fail closed). Die Admins (`stand.admins`) bildet der Dienst beim Laden ebenso; ein Konto ohne Pseudonym ist kein Admin.
10. **Worker anfordern** (Projektentscheid, 27.11.2026). Der Agent im Einschluss erreicht den Dienst nie direkt; er fordert über den Meldeweg von `lauf` (Abschnitt 18) an. Die Seite von `lauf` baut dessen Eigentümer. Die Zeile kommt aus dem Einschluss und ist darum eine fremde Eingabe:
    - **Grammatik:** genau `anfordern <rolle> <harness> <modell> <effort>` mit LF, die vier Felder durch genau ein Leerzeichen getrennt, jedes in der Form einer Kennung (`^[a-z0-9][a-z0-9._-]{0,63}$`), die ganze Zeile höchstens 256 Byte. Alles andere verwirft der Dienst. Er zählt verworfene Zeilen und schreibt nur die Zahl ins Betriebsprotokoll, nie den Inhalt.
    - **Orchestrator:** `sitzung` von `worker.anfordern` ist die Sitzung des Laufs, über dessen Meldeweg die Zeile kam, nie ein Wert der Zeile.
    - **Eine offene Anforderung je Lauf.** Eine zweite Zeile vor der Antwort auf die erste ergibt `abgelehnt anfordern_offen`, ohne Frage an die Stelle.
    - **Antwort** nur an diesen Lauf, als Zeile `frei <sitzung>` oder `abgelehnt <code>` mit LF. `<code>` ist der Code der Stelle oder ein Grund des Dienstes (`anfordern_offen`, `stelle_nicht_erreichbar`, `stelle_antwort_ungueltig`, oder ein Grund aus der Prüfreihe von `Starten`). Ein Ausfall der Stelle ist `abgelehnt stelle_nicht_erreichbar`, nie `frei`.
    - **Ablauf:** Der Dienst gibt `worker.anfordern` mit `sitzung`, `rolle`, `harness`, `modell`, `effort` und `laufend` (die Zahl seiner laufenden Worker dieses Orchestrators) an die Stelle. Nach `frei` startet er den Worker mit einem gewöhnlichen `Starten` mit `orchestrator` und `rolle` (DI-L1). Es durchläuft die ganze Prüfreihe von `Starten` (DI12 Punkt 3); `frei` überspringt keine Prüfung. Scheitert der Start, ist die Antwort `abgelehnt <Grund des Starts>`. Jede andere Antwort der Stelle und jeder Ausfall startet nichts.
11. **Neue Gründe** (Abschnitt 8 Punkt 22): `stelle_antwort_ungueltig` (die Stelle antwortete, aber nicht in der Form von Punkt 6), `lauf_stelle_ungueltig` (Startdatei) und `anfordern_offen` (Meldeweg, Punkt 10). `stelle_nicht_erreichbar` und `stelle_abgelehnt` stehen in DI-L6.
12. **Windows.** `peerkanal` bietet den Client an der Named Pipe mit Prüfung der SID des Servers. Der Dienst nutzt dieselbe Schnittstelle; Win32-Aufrufe stehen nur in `peerkanal`. Abschnitt 21 Punkt 17 gilt.
13. **Fälle.** `dil6_ende_zu_ende` kommt aus `faelle-ausstehend/` nach `faelle/`, mit einer Attrappe der Stelle im Prüfclient (Server nach `peerkanal` mit Hallo, eine Zeile je Verbindung). Dazu `dil6_stelle_faellt_aus` (die Attrappe schließt ohne Antwort, antwortet zu spät oder in falscher Form: keine Änderung, `stelle_nicht_erreichbar` bzw. `stelle_antwort_ungueltig`) und `dil6_falsche_stelle` (der Server hat nicht die erwartete Kennung: keine Verbindung). Die Peer-Prüfung mit fremder Kennung prüft ein Einheitstest, denn der Prüfclient hat nur ein Konto.
14. **Gegenproben.** `stelle_ohne_peerpruefung` (Verbinden ohne `erwartet`), `stelle_rueckfall_erteilt` (ein Ausfall gilt als `erteilt`), `stelle_begruendung_mit` (die Begründung geht an die Stelle), `worker_ohne_frei` (Start ohne `frei`), `frei_ohne_pruefreihe` (nach `frei` startet der Dienst ohne die Prüfreihe von `Starten`), `orchestrator_aus_zeile`, `zweite_anforderung` und `zeile_ohne_grenze`. Jede muss einen roten Fall ergeben.
15. **Stand des Baus (27.11.2026).**
    - Gebaut: `rust/crates/dienst/src/stelle.rs` (Ort, Anfrage, Antwortformen, Faden, Meldezeile, Antwortzeile an den Lauf, Form und Lage der Freigabe, Nachweis des Dienstes, Quelle des Kontos), `lauf.stelle` in `startdatei.rs`, die Weiche für `Freigabe` und die Runde des Kanals in `dienst.rs` (`freigabe_ereignis`, `freigabe_pruefen`, `freigabe_lokal`, `stelle_entschieden`, `stelle_runde`). Seit dem Merge mit DI-E5 gilt Punkt 18: Die Weiche steht in `weiche.rs`, `freigabe_pruefen` gibt es nicht mehr.
    - Prüffolge von `Freigabe`, wie gebaut, in dieser Reihenfolge: (1) DI3: Art erlaubt, `t`, `betrachter`, `feld_verboten` auch für `nachweis`, `wer`, `konto`, `person`, `uid` und `sid` (ein Fehler, die Verbindung endet); (2) die Weiche vor jeder Prüfung von DI-L6 Punkt 4: über `dienst.sock` in beiden Betriebsarten `freigabe_nur_lokal`, auf dem lokalen Weg ohne `lauf.stelle` (auch ohne Lauf) `stelle_nicht_erreichbar`; (3) DI-L6 Punkt 4: Form nach R-L6 (`ereignis_ungueltig`, `begruendung_nur_bei_ablehnen`, `begruendung_ungueltig`), `sammelfreigabe`, `anfrage_unbekannt`, `fremder_kundenraum`, `abgelaufen`, `nicht_offen` (auch, solange dieselbe Anfrage auf eine Antwort der Stelle wartet); (4) `konto_ohne_person` und `schluessel_fehlt`, direkt danach der Nachweis und `mcp.entscheiden`.
    - Geprüft im Programm: `rust/crates/dienst/tests/stelle.rs` startet den Dienst mit `lauf.stelle` samt `nachweis` für das eigene Konto und einer Attrappe der Stelle auf `stelle-mensch` mit Prüfung der Gegenseite. Der Test verlangt die offene Anfrage im Kern mit der Restzeit der Stelle, `freigabe_nur_lokal` für jede Freigabe über `dienst.sock` (gute, falsche Form, zwei Anfragen, unbekannte Anfrage), `feld_verboten` für jedes der sechs Felder, `mcp.offene` höchstens einmal je Sekunde und keine einzige Anfrage `mcp.entscheiden`. Ohne Lauf ebenso `freigabe_nur_lokal` und `feld_verboten`. Die Schritte (3) und (4) prüfen Einheitstests in `src/stelle/tests.rs` (`freigabe_form`, `freigabe_lage`, `nachweis_bilden` mit dem Prüfer `PrueferH1` der Stelle für `erteilen` und `ablehnen`).
    - Erledigt mit Punkt 18: Die Schritte nach der Weiche erreicht im Programm der lokale Weg (DI-L11, `lokal.rs`). Die Quelle des Kontos war bis dahin `stelle::OhneMessung` (immer ohne Konto).
    - Offen: Die Prüfung „Person mit `art: mensch`“ (`agent_kennung`) braucht den Kern-Teil von R-L6. Der Zustand des Kerns nennt die Art einer Person heute nicht. Bis dahin halten die Weiche und das gemessene Konto einen Agenten ab: Sein Prozess hat weder den lokalen Weg mit einem Konto aus `nachweis.konten` noch den Schlüssel.
    - Erledigt mit Punkt 18: Der Kern nimmt `AnfrageStand` an (`zustandskern`, `e_anfrage_stand`). Offen bleibt der Fall `dil6_ende_zu_ende`: Er braucht die Attrappe der Stelle im Prüfclient (Punkt 13) und bleibt ausstehend.
    - Offen: Der Meldeweg für `worker.anfordern`. Grammatik, Antwortzeile und Anfrage an die Stelle sind gebaut und geprüft (`meldezeile_lesen`, `worker_anfordern`, `meldeantwort`, `zweite_anforderung`). Das Lesen während des Laufs in `meldung.rs` (Abschnitt 18) und die Seite von `lauf` fehlen.
    - Offen: Die Zuordnung Konto zu Pseudonym am lokalen Weg nach Punkt 9 (Anfrage `person.pseudonym` an die Stelle) ist nicht angebunden; die Anfrage an die Stelle ist gebaut (`stelle::pseudonym`). Für `Freigabe` gilt die feste Liste `lauf.stelle.nachweis.konten` (Punkt 17).
    - Die Wirkung `an_stelle` des Kerns gibt der Dienst nicht weiter. `Freigabe` der Ansicht erreicht den Kern in keiner Betriebsart mehr (DI-L6 Punkt 4), also entsteht `an_stelle` nicht mehr aus der Ansicht.
16. **Geänderte Erwartungen.** `erwartet/dil6_heute.json` ist jetzt die vorbereitete Erwartung aus `erwartet-ausstehend/`. Sie zeigt `anfrage_unbekannt` statt `sitzung_unbekannt` und zweimal `ereignis_ungueltig` statt `nachweis_ungueltig` und `nachweis_fehlt`. Beide Dateien sind aus `*-ausstehend/` entfernt. In `erwartet/di12_lauf_ereignisse.json` ändert sich genau ein Wert: `ereignis_ungueltig` statt `sitzung_unbekannt` für die `Freigabe` mit dem fremden Schlüssel `wahl` (DI-L6 Punkt 4). Die übrigen Unterschiede der ausstehenden Erwartung gehören DI-L5 und bleiben dort.
    Nachtrag 27.11.2026 (Nachweis des Dienstes, Punkt 17): Die `Freigabe` über `dienst.sock` endet vor jeder Prüfung von DI-L6 mit `freigabe_nur_lokal`. Darum ändern sich diese Erwartungen; keine fällt weg:
    - `erwartet/di12_lauf_ereignisse.json` und `erwartet-ausstehend/di12_lauf_ereignisse.json`, die `Freigabe` mit dem fremden Schlüssel `wahl`: alt `ereignis_ungueltig`, neu `freigabe_nur_lokal`.
    - `erwartet/dil6_heute.json`: alt `anfrage_unbekannt`, `ereignis_ungueltig`, `ereignis_ungueltig`; neu dreimal `freigabe_nur_lokal`. Der Fall sendet keinen `nachweis` mehr (er wäre `feld_verboten` und beendete die Verbindung); die Form der Ansicht hat das Feld nicht mehr.
    - `erwartet-ausstehend/dil6_freigabe_lauf.json`: alt `ereignis_ungueltig`, `begruendung_nur_bei_ablehnen`, `begruendung_ungueltig`, `sammelfreigabe`, `nachweis_fehlt`, `nachweis_ungueltig`, `anfrage_unbekannt`, `ereignis_ungueltig`, `anfrage_unbekannt`; neu neunmal `freigabe_nur_lokal`. Auch dieser Fall sendet keinen `nachweis` mehr.
17. **Nachweis des Dienstes (Nachtrag 27.11.2026).** Den Nachweis für `mcp.entscheiden` bildet der Dienst, nie die Ansicht. Fail closed: Ohne Nachweis gibt es keine Entscheidung, auch nicht für `ablehnen`.
    - **Weg.** Über `dienst.sock` (Brücke, Browser) gibt es kein Freigeben: fester Grund `freigabe_nur_lokal`, vor jeder Anfrage an die Stelle. Auf dem lokalen Weg nimmt der Dienst das Konto aus der Verbindung (DI-L11, das von `peerkanal` gemessene Konto des Partners), nie aus dem Ereignis und nie aus der Startdatei.
    - **Konto zu Pseudonym.** `lauf.stelle.nachweis.konten` ordnet dem Konto (`uid-<uid>`, `sid-<SID in Kleinbuchstaben>`; alt: „`sid-<SID>`“) das Pseudonym zu. Fehlt das Konto dort oder fehlt `nachweis`: `konto_ohne_person`.
    - **Schlüssel.** 32 Byte in der Datei `lauf.stelle.nachweis.schluessel`: eine gewöhnliche Datei des eigenen Benutzers mit dem Modus genau 0600, ohne Folgen eines Links geöffnet und am Deskriptor geprüft (`stelle::schluessel_h1`). Fehlt sie, ist sie nicht 0600 oder hat sie nicht genau 32 Byte: `schluessel_fehlt`. Der Dienst liest den Schlüssel erst für diese eine Freigabe, direkt vor `mcp.entscheiden`. Er geht nie an die Ansicht, nie in eine Protokollzeile und nie in ein Log. Unter Windows liest der Dienst keinen Schlüssel; jede Freigabe endet dort mit `schluessel_fehlt`.
    - **Nachweis.** Nach allen Prüfungen von DI-L6 bildet der Dienst `h1:<Pseudonym>:<hex>` nach Vertrag `stelle` Abschnitt 6 über die Herausforderung mit `digest` und `vorschau_sha256` aus `mcp.offene` (je 64 kleine Hexziffern; `vorschau_sha256` auch `null`), nie aus dem Ereignis. Herausforderung und HMAC kommen aus dem Crate `stelle` (`herausforderung`, `nachweis_h1`), derselben Quelle wie der Prüfer `PrueferH1`.
    - **Felder.** `nachweis`, `wer`, `konto`, `person`, `uid` und `sid` in `Freigabe` sind der Fehler `feld_verboten` nach DI3 (DI-L11 Punkt 7), ohne `mcp.entscheiden`.
    - **Neue Gründe** (Abschnitt 8 Punkt 22): `freigabe_nur_lokal`, `konto_ohne_person` und `schluessel_fehlt`. `nachweis_fehlt` und `nachweis_ungueltig` gibt es für `Freigabe` nicht mehr.
    - **Gegenproben.** `nachweis_aus_ansicht` (ein `nachweis` des Ereignisses geht an die Stelle), `konto_rueckfall` (ohne gemessenes Konto nimmt der Dienst das eigene), `person_rueckfall` (ein Konto ohne Eintrag bekommt ein Pseudonym der Liste) und `schluessel_ohne_modus` (eine Schlüsseldatei mit anderem Modus gilt). Jede muss einen roten Fall ergeben.
18. **Merge mit DI-E5 und dem lokalen Weg (Nachtrag 27.11.2026).** Der Nachtrag „Ereignisse des Dienstes beim Verbinden“ (DI-E5) und der lokale Weg (DI-L11, `lokal.rs`) kamen nach diesem Nachtrag in denselben Bau. Wo DI-E5 und dieser Nachtrag verschieden lauten, gilt DI-E5.
    - **Weiche.** Die festen Gründe `freigabe_nur_lokal` und `stelle_nicht_erreichbar` vor DI-L6 Punkt 4 gibt allein `weiche::weiche` (`rust/crates/dienst/src/weiche.rs`), aufgerufen in `ereignis_rahmen` vor `freigabe_ereignis`. Der Quelltest `nur_hier_wird_gewiesen` gilt unverändert: `stelle.rs` nimmt `stelle_nicht_erreichbar` für einen Ausfall der Stelle (Punkt 5) als `weiche::STELLE_NICHT_ERREICHBAR` und nennt `freigabe_nur_lokal` nicht mehr. `freigabe_ereignis` erreicht nur noch eine `Freigabe` des lokalen Wegs mit `lauf.stelle`.
    - **Prüffolge mit DI-E5.** DI-E5 Punkt 4 setzt die festen Ablehnungen direkt nach `feld_verboten` von DI3. Die Felder von DI3 sind seit diesem Punkt `t`, `betrachter`, `nachweis`, `konto`, `wer`, `person`, `uid` und `sid` (`VERBOTEN` in `dienst.rs`, mit dem Eigentümer von DI3 abgestimmt). Eine `Freigabe` mit einem der sechs Felder von Punkt 17 ist darum auf beiden Wegen der Fehler `feld_verboten`, vor der Weiche und vor DI-L6 Punkt 4; die Verbindung endet. Kein Fall unter `faelle/` und `faelle-ausstehend/` sendet `nachweis`; keine Erwartung ändert sich. In `tests/stelle.rs` verlangen die Tests über `dienst.sock` (mit und ohne Lauf) jetzt `feld_verboten` für `nachweis`. alt bis 27.11.2026: Über `dienst.sock` ergab `nachweis` `freigabe_nur_lokal`, weil es nicht unter den Feldern von DI3 stand.
    - **Konto.** Das Konto einer `Freigabe` kommt aus der Messung des lokalen Wegs: `uid-<uid>` oder `sid-<SID in Kleinbuchstaben>` (DI-L11 Punkt 4; Entscheid des Orchestrators, 16.12.2026; alt: „`sid-<SID>`“) aus `lokal::Wer` des Betrachters (`stelle::konto_aus`, `Dienst::konto_von`). Ein Betrachter von `dienst.sock` hat keins. Fehlt die Messung oder hat sie nicht genau eines von `uid` und `sid`, ist das `konto_ohne_person`, wie ein Konto ohne Eintrag in `lauf.stelle.nachweis.konten`. Die Prüfung des Kontos steht nach DI-L6 Punkt 4, direkt vor dem Schlüssel (Punkt 15, Schritt 4). `stelle::OhneMessung` und `Stand::konten` gibt es nicht mehr.
    - **Widerspruch zu DI-L6 Punkt 2.** DI-L6 Punkt 2 nennt die Form `{"kanal": "<Kanalname>", "ordner": "/abs/pfad"}`. Punkt 2 dieses Nachtrags ersetzt sie; es gibt nur seine Form mit `erwartet`. Der Text von DI-L6 Punkt 2 bleibt stehen. Gebaut ist allein die Form von Punkt 2; die Form mit `kanal` ist `lauf_stelle_ungueltig`. Darum trägt der Fall `die5_liste_lokal_stelle` (DI-E5 Punkt 11) jetzt `"stelle": {"ordner": "@ordner", "erwartet": {"uid": 0}}` statt `{"kanal": "stelle"}`. Der Fall verbindet sich nie mit der Stelle; er braucht nur `lauf.stelle` in der Startdatei. Seine Erwartung ändert sich nicht.
    - **Geprüft im Programm.** `rust/crates/dienst/tests/stelle.rs` startet den Dienst zusätzlich mit dem lokalen Weg. Über `fenster.sock` verlangt der Test die `Ereignisliste` mit `Freigabe` und die Gründe `ereignis_ungueltig`, `begruendung_nur_bei_ablehnen`, `sammelfreigabe` und `anfrage_unbekannt` ohne Anfrage an die Stelle. Dann verlangt er genau ein `mcp.entscheiden` mit genau `anfrage`, `entscheidung` und `nachweis`. Der Nachweis besteht `PrueferH1` mit dem Schlüssel der Datei und ergibt das Pseudonym aus `nachweis.konten`. Die Antwort `erteilt` der Attrappe erreicht den Kern. Eine zweite Freigabe derselben Anfrage ergibt `nicht_offen`. `nachweis` ist auf diesem Weg `feld_verboten`, und die Verbindung endet. Eine Ablehnung mit Begründung einer zweiten Anfrage erreicht den Kern als `abgelehnt` mit dieser Begründung; an die Stelle geht sie nicht. Ohne Eintrag des eigenen Kontos in `nachweis.konten` ergibt die Freigabe `konto_ohne_person` ohne Anfrage an die Stelle.
    - **Behobener Fehler.** `stelle_entschieden` gab dem Kern `AnfrageStand` immer mit `"begruendung": null`. Der Kern nimmt `begruendung` nur als Text (R-L6 Punkt 2) und lehnte jedes `erteilt` ohne Begründung mit `ereignis_ungueltig` ab; die Entscheidung der Stelle kam nie im Kern an. Jetzt fehlt der Schlüssel ohne Begründung. Der neue Test war vor der Korrektur rot und ist danach grün.
    - **Mutanten.** Die Ausnahme für `Dienst::freigabe_lokal` und `Dienst::stelle_entschieden` in `rust/.cargo/mutants.toml` ist entfernt; der Test oben erreicht beide.

## Nachtrag 27.11.2026: Seite Aufsicht: Schutzstand und Fristen (Projektentscheid, 27.11.2026)

Grundlage: Projektentscheid vom 27.11.2026 zur Seite „Aufsicht und Meldungen“ und Vertrag `paket` (`rust/spec/paket/README.md`, Absatz
„Schutzstand“ und Tabelle `kern.json`). Die Seite zeigt nur Gemessenes mit Datum. Der Dienst liest dafür nur seine Startdatei und die
beiden Einstellungsdateien; er prüft keinen Socket und liest nichts sonst nach.

1. **Startdatei.** Drei neue optionale Schlüssel in `lauf`, in beiden Betriebsarten. Das Paket schreibt jeden nur, wenn sein eigener Schritt
   ihn gemessen hat; sonst fehlt er.
   - `einschluss_probelauf`: das Datum des grünen Probelaufs des Einschlusses.
   - `halter_eingerichtet`: das Datum, an dem die Installation den Halter eingerichtet hat.
   - `firmendatei`: die Firmendatei nach Vertrag 2 (das Paket schreibt `/etc/werkbank/vorgabe.json`), ein absoluter Pfad, geprüft wie
     `lauf.einstellungen`. Sie ist nicht `lauf.firmenvorgabe` (DI-E1).
   Ein Datum ist ein Text `^[0-9]{4}-[0-9]{2}-[0-9]{2}$`, der ein Tag des Kalenders ist (Jahr 0001 bis 9999, Schaltjahre nach dem
   gregorianischen Kalender). Jede andere Form endet mit Exitcode 2 und der Zeile `lauf.<schlüssel> muss ein Datum sein`; ein falscher Pfad
   mit `lauf.firmendatei muss ein absoluter Pfad sein`.
2. **Nachricht `Schutzstand`**, nur im Lauf, Rahmen `Nachricht`:
   `{"art": "Schutzstand", "einschluss": {"probelauf": <Datum>|null}, "halter": {"eingerichtet": <Datum>|null},
   "letzter_start": {"zeit": <ms>, "ergebnis": <Grund>}|null, "netzziele": [{"herkunft": "firma"|"nutzer", "anzahl": <Zahl>}…]}`.
   - **Zeitpunkt.** Beim Verbinden bekommt der neue Betrachter sie vor `Startwahl`, die die letzte Nachricht des Verbindens bleibt
     (DI12 Punkt 10). Bei jeder Änderung von `letzter_start` bekommt sie jeder Betrachter.
   - `einschluss.probelauf` und `halter.eingerichtet`: die Werte der Startdatei, ohne Schlüssel `null`.
   - **`letzter_start`:** die Sitzung, die `Starten` in diesem Lauf des Dienstes zuletzt gestartet hat. Eine Fortsetzung (`Fortsetzen`,
     `Wiederbeleben`) und eine Sitzung des Bestands zählen nicht. Endet sie mit einer Zeile von `lauf` (Abschnitt 18), ist `ergebnis` deren
     Grund, bei einer ungültigen Zeile `lauf.meldung_ungueltig`, und `zeit` die Uhr des Dienstes in ms beim Kindende (im Prüfmodus die
     eingespeiste Uhr, DI7). Ein Ende ohne Zeile ändert nichts. Vor dem ersten solchen Ende ist der Wert `null`. Den Wert `"gestartet"`
     setzt der Dienst, sobald `lauf` der Sitzung die Zeile `laeuft` schickt (gebaut), mit `zeit` der Uhr des Dienstes beim Empfang, und
     schickt `Schutzstand` an jeden Betrachter. Ein späteres Ende der Sitzung ändert ihn nicht, denn nach `laeuft` gibt es keine Zeile.
   - **`netzziele`:** je Herkunft die Zahl der Netzziele der Cloud-Routen, gelesen mit dem Crate `einstellungen`: `firma` aus
     `lauf.firmendatei`, `nutzer` aus `lauf.einstellungen`, in dieser Reihenfolge. Eine Herkunft `gruppe` gibt es nicht. Fehlt der
     Schlüssel oder ist die Datei unlesbar oder vom Crate abgelehnt, fehlt diese Herkunft in der Liste (fail closed: keine erfundene Zahl).
   - **Zahl statt Ziel.** Die Nachricht nennt nie ein Netzziel, einen Host, eine Adresse, einen Pfad oder einen Schlüssel, nur Zahlen. Das
     ist dieselbe Grenze wie bei `Startwahl` (DI12 Punkt 10: „Kein Ziel, kein Netzziel“). Eine Seite, die Ziele zeigen will, bekommt sie
     nicht über den Dienst.
   - Ohne `lauf` gibt es die Nachricht nicht.
3. **Nachricht `Fristen`** (Ergänzung 28.11.2026, mit `regelebenen::frist::wirksam`, regelebenen 15.1.2), nur im Lauf, Rahmen `Nachricht`:
   `{"art": "Fristen", "fristen": [{"schluessel": <Schlüssel>, "server": <Server>, "wert": <ms>, "herkunft": "firmendatei"|"katalog"}…]}`.
   - **Inhalt.** Je Schlüssel `aufsicht.einloesefrist_ms` und `aufsicht.freigabefrist_ms` und je Server des Blocks `mcp` ein Eintrag mit
     dem wirksamen Wert nach `frist::wirksam`. Sortiert nach `schluessel`, dann `server` (Bytes).
   - **Katalogwert** ist der wirksame Wert des Schlüssels auf der Firmenebene (`sicht`, 15.5). Beide Schlüssel sind `nur_firma`, darum ist
     er in jeder Sicht gleich und die Nachricht für jeden Betrachter dieselbe.
   - **Server.** Mit `lauf.firmendatei` kommen die Server aus deren Block `mcp`, in der Reihenfolge der Datei, mit ihrem eigenen Wert
     (`frist_ms` bzw. `einloesefrist_ms`). Ein fehlendes Feld ist kein eigener Wert; die Vorgabe von Vertrag 2 zählt nicht (15.1.2). Ohne
     `lauf.firmendatei` kommen die Server aus `lauf.einstellungen`, jeder ohne eigenen Wert, also alle mit Herkunft `katalog`
     (hergeleitet: der Auftrag nennt für diesen Fall nur die Herkunft, nicht die Quelle der Server; eine Datei des Nutzers setzt keinen
     Wert der Firma). Gelesen wird mit dem Crate `einstellungen`; die Bytes werden einmal gelesen und erst nach der Prüfung ausgewertet.
   - **Fail closed.** Ist die Datei der Server unlesbar oder vom Crate abgelehnt, sendet der Dienst keine Nachricht `Fristen`, auch keine
     leere Liste. Eine Datei der Fassung 1 oder ohne Block `mcp` ergibt eine leere Liste.
   - **Zeitpunkt.** Beim Verbinden bekommt der neue Betrachter sie nach `Schutzstand` und vor `Startwahl`. Nach einer angenommenen
     Änderung einer Einstellung bekommt sie jeder Betrachter, wenn sich die Liste geändert hat. Eine Änderung der Dateien auf der Platte
     während des Laufs sieht der Dienst erst beim nächsten Verbinden.
   - **Was sie nicht sagt.** Die Nachricht zeigt den Wert der Regel. Den Lader, der diesen Wert für die Stelle in Vertrag 2 schreibt, baut
     dieser Nachtrag nicht. Bis es ihn gibt, kann die Stelle einen anderen Wert anwenden (OPEN).
   - Ohne `lauf` gibt es die Nachricht nicht.
4. **Fälle.** `aufsicht_schutzstand_ohne_schluessel`, `aufsicht_schutzstand_mit_schluessel` (zwei Betrachter),
   `aufsicht_schutzstand_firmendatei_unlesbar`, `aufsicht_letzter_start` (die Zeile von `lauf` an jeden Betrachter, auch an einen später
   verbundenen; ein späterer Start ohne Zeile ändert nichts; die Uhr ist vor dem Startbyte fest gesetzt, damit `zeit` in jedem Lauf gleich
   ist), `aufsicht_datum_falsch_probelauf` und `aufsicht_datum_falsch_halter` (Exitcode 2). Die Zahl größer 0 prüft ein Einheitstest
   (`schutz::tests`), denn die Vorführdatei der Fälle hat keine Netzziele. Für `Fristen`: `aufsicht_fristen_firmendatei` (eigene Werte
   kleiner, gleich und größer als der Katalog und fehlende), `aufsicht_fristen_ohne_firmendatei` (alle `katalog`) und
   `aufsicht_schutzstand_firmendatei_unlesbar` (keine Nachricht `Fristen`). Die Reihenfolge der Datei prüft ein Einheitstest.
5. **Geänderte Erwartungen.** Jeder Fall mit `lauf`, der verbindet, bekommt beim Verbinden `Schutzstand` und `Fristen` vor
   `Startwahl`; die Vorführdatei hat Fassung 1, also ist die Liste dort leer. Dazu trägt jede Nachricht `Einstellungen` (Fassung 2) die
   zwei Schlüssel `aufsicht.einloesefrist_ms` und `aufsicht.freigabefrist_ms`, die der Katalog von `regelebenen` seit dem 27.11.2026 hat.
   Sonst ändert sich keine Erwartung. Nachzug 28.11.2026: Die sechs Fälle `aufsicht_*` mit `Startwahl` (alle außer den zwei Fällen mit
   Exitcode 2) führen dort jetzt den lokalen Harness `opencode`. Alt: ohne `opencode`. Neu: mit `opencode`. Grund: `Startwahl` nennt
   `opencode` seit dem Nachtrag 27.11.2026 in DI12 Punkt 10 (Harness-Tabelle); die Fälle entstanden vorher.

### Gegenproben des Nachtrags 27.11.2026: Schutzstand

| Mutant | Regel | Änderung |
|---|---|---|
| `schutzstand_ohne_lauf` | Aufsicht | `Schutzstand` geht auch ohne `lauf` hinaus |
| `netzziel_als_host` | Aufsicht | ein Eintrag von `netzziele` nennt ein Ziel |
| `letzter_start_ohne_zeile` | Aufsicht | ein Ende ohne Zeile von `lauf` setzt `letzter_start` |
| `fristen_unlesbar_erfunden` | Aufsicht | eine unlesbare Datei der Server ergibt `Fristen` mit leerer Liste statt keiner Nachricht |
| `gestartet_ohne_laeuft` | Aufsicht | `letzter_start` wird schon beim `Gestartet` der Ansicht `gestartet` statt bei der Zeile `laeuft` von `lauf` |

## Nachtrag 28.11.2026: Bereitschaft an systemd (Projektentscheid, 28.11.2026)

Grundlage: Projektentscheid vom 28.11.2026. Die Einheit des Kern-Dienstes ist `Type=notify`. Im Probelauf fragte die Brücke den Kern 46 ms nach dessen Start, bevor `dienst.sock` gebunden war. Der Dienst meldet darum selbst, wann der Socket bereit ist. Die Einheit selbst (`Type=notify`, `NotifyAccess=main`, `TimeoutStartSec`) gehört nicht zu diesem Vertrag.

1. **Zeitpunkt.** Der Dienst sendet `READY=1` direkt nach dem Bind von `dienst.sock` (der Socket hört dann schon, DI2 Punkt 5) und vor dem ersten `accept` der Schleife. Die Stelle im Bau ist `anschliessen` in `rust/crates/dienst/src/dienst.rs`: der letzte Schritt im Erfolgsfall, nach dem Bind, dem Weckpaar und der Menge der Schleife. Scheitert der Start vorher, wird nichts gesendet. Wer verbindet, sobald systemd die Einheit als gestartet meldet, findet den Socket.
2. **Form.** Nur unter Linux und nur, wenn der Aufrufer einen Wert von `NOTIFY_SOCKET` übergibt. Der Wert ist ein absoluter Pfad (erstes Byte `/`) oder ein abstrakter Name mit führendem `@`. Gesendet wird genau ein Datagramm mit den sieben Bytes `READY=1` über `std::os::unix::net::UnixDatagram` (`unbound`, dann `send_to_addr`; abstrakt über `SocketAddrExt::from_abstract_name`). Das Senden blockiert nicht. Kein `unsafe`, keine neue Abhängigkeit. Die Funktion `bereit_melden` in `rust/crates/dienst/src/systemd.rs` bekommt den Wert als `Option<OsString>` und liest die Umgebung nicht; nur der Aufrufer liest `NOTIFY_SOCKET`.
3. **Ohne Wert, andere Systeme.** Fehlt `NOTIFY_SOCKET`, ändert sich nichts: kein Senden, keine Zeile. Unter macOS und Windows ändert sich nichts; das Modul und der Aufruf stehen unter `cfg(target_os = "linux")`.
4. **Scheitern.** Ist die Form ungültig (leer, relativ, anderes Schema), fehlt das Ziel oder scheitert das Senden, startet der Dienst trotzdem. Er schreibt genau eine feste Zeile auf Standardfehler, `wb-dienst: bereitschaft: senden gescheitert`, ohne Pfad und ohne Fehlertext des Systems. Es gibt keine Wiederholung und keinen anderen Exitcode.
5. **Kinder.** Die Umgebung jedes Kindes (Sitzung von `kind`, Sitzungen von `Starten`) ist genau `kind.env` bzw. `lauf.env` (DI8, DI12 Punkt 3.6; `env_clear` im Träger und ein zweites Mal in der Hülle). `NOTIFY_SOCKET` erreicht kein Kind, auch nicht `lauf`.
6. **Prüfmittel.** Einheitstests in `rust/crates/dienst/src/systemd.rs`: Senden an einen gebundenen `UnixDatagram` in einem Testordner kommt als genau `READY=1` an; ein abstrakter Name ebenso; kein Wert sendet nichts; ein unerreichbares Ziel (Pfad ohne Hörer, Datei, abstrakter Name ohne Hörer, zu langer Pfad) und eine ungültige Form ergeben „gescheitert“ ohne Abbruch. `rust/crates/dienst/tests/systemd.rs` (nur Linux): das echte `wb-dienst` mit `NOTIFY_SOCKET` auf einen Testsocket; `READY=1` kommt genau einmal an, und danach gelingt `connect` auf `dienst.sock` sofort (zehn Runden); mit unerreichbarem oder ungültigem Ziel läuft der Dienst, nimmt Verbindungen an und schreibt genau die feste Zeile; ohne Variable schreibt er nichts; ein Kind (`env`) sieht `NOTIFY_SOCKET` nicht.
7. **Gegenproben.** Jede muss mindestens einen Fall aus Punkt 6 rot machen:
   - `bereit_vor_bind`: Der Dienst sendet `READY=1` vor dem Bind des Sockets.
   - `bereit_ohne_notify_socket_bricht_ab`: Der Dienst bricht den Start ab, wenn `NOTIFY_SOCKET` fehlt.
   - `bereit_scheitert_bricht_ab`: Der Dienst bricht den Start ab, wenn das Senden scheitert.
   Die gemessenen Ergebnisse stehen im Ergebnis des Baus, nicht in diesem Vertrag.

## Nachtrag 28.11.2026: Worker-Start durch den Orchestrator (Stufe 2), Projektentscheid, 27.11.2026

Grundlage: Projektentscheid vom 27.11.2026 (Einen Worker startet der Orchestrator, nie ein Mensch; der Agent fordert über den Meldeweg von `lauf` an, der Dienst fragt die Stelle, die Stelle entscheidet allein nach den Regeln der Admins, nach `frei` startet der Dienst den Worker; in diesem Weg gibt es keine menschliche Freigabe), der Nachtrag „Kanal zur Stelle (L6, Nr. 98)“ Punkte 10 und 14, der Nachtrag „`laeuft` und Anforderungen über den Meldeweg (Stufe 1)“ in Abschnitt 18 und Vertrag `stelle` Abschnitt 15. Dieser Nachtrag ersetzt Punkt 4 des Nachtrags zu Abschnitt 18 für jeden Lauf mit `lauf.stelle`. Ohne `lauf.stelle` gilt Stufe 1 unverändert. Der Offen-Punkt „Meldeweg für `worker.anfordern`“ in Punkt 15 des Kanal-Nachtrags ist damit für die Seite des Dienstes gebaut. Die Regeln stehen in `rust/crates/dienst/src/anfordern.rs` und in dessen Anbindung (`meldung.rs`, `stelle.rs`, `dienst.rs`, `starten.rs`).

1. **Anforderung an die Stelle.** Mit `lauf.stelle` geht jede gültige Anforderung nach `laeuft` (Abschnitt 18, Nachtrag Stufe 1, Punkt 2), die nicht nach Punkt 3 dort abgelehnt wird, als `worker.anfordern` über den Kanal `stelle-kern` an die Stelle. Die Anfrage läuft im Faden des Kanals; die Schleife blockiert nie. Die Eingabe ist genau `{"sitzung", "rolle", "harness", "modell", "effort", "laufend", "route", "kunde"}` (Vertrag `stelle` 15.3):
   - `sitzung` ist die Kennung der Sitzung, über deren Meldeweg die Zeile kam, nie ein Wert der Zeile.
   - `rolle`, `harness`, `modell` und `effort` kommen aus der Zeile. `modell` hat die Form von Vertrag 1 (1 bis 128 Zeichen aus `[A-Za-z0-9._:/@+-]`), wie im Nachtrag Stufe 1. Die Form „Kennung“ für `modell` im Kanal-Nachtrag Punkt 10 gilt nicht mehr (Vertrag `stelle` 15.3).
   - `laufend` ist die Zahl der Sitzungen, die diesen Orchestrator nennen und nicht beendet sind, plus die Starts von Workern dieses Orchestrators, die auf die Antwort der Stelle warten (Punkt 3).
   - `route` und `kunde` sind die Werte der Start-Struktur des Orchestrators. Genau diese Werte bekommt der Worker (Punkt 2).
   - Die Anforderung bleibt offen, bis ihre Antwort ganz geschrieben ist. Eine weitere gültige Zeile davor bekommt sofort `abgelehnt anfordern_offen` ohne Frage an die Stelle. Die Antworten kommen in der Reihenfolge, in der sie fertig werden; `anfordern_offen` kann darum vor der Antwort der ersten Anforderung stehen.
   - Die Stelle antwortet mit `{"ok": true, "ergebnis": "frei", "sitzung": <dieselbe Kennung>, "zusage": <Zusage>, "zusage_bis_ms": <Ganzzahl>}`, genau diese Schlüssel; die Zusage hat die Form `^zs-[0-9]{1,15}-[1-9][0-9]{0,9}$`. `{"ok": false, "code": "stelle.*", "grund": <Text>}` ist eine Ablehnung der Stelle: Antwort `abgelehnt <code>`. Jede andere Antwort ist `abgelehnt stelle_antwort_ungueltig`, jeder Ausfall `abgelehnt stelle_nicht_erreichbar` (Kanal-Nachtrag Punkt 5). Keine dieser Antworten startet etwas.
   - Ohne `lauf.stelle` bleibt die Antwort `abgelehnt stelle_nicht_erreichbar` wie in Stufe 1, und kein Start fragt die Stelle.
2. **Start nach `frei`.** Der Dienst baut die Start-Struktur des Workers aus der des Orchestrators: `route`, `kunde` und `arbeitsordner` sind gleich, `harness`, `modell` und `effort` kommen aus der Zeile, `name` ist `null`, die Fassung ist 2. Der Worker erbt `projekt` des Orchestrators (Nachtrag A85, Entscheid des Orchestrators, 09.12.2026): Nennt die Start-Struktur des Orchestrators ein Projekt, trägt die des Workers dasselbe; fehlt es oder ist es `null`, fehlt der Schlüssel beim Worker wie bisher. Ein `projekt` anderen Typs, das die Prüfung des Orchestrator-Starts nie durchlässt, ergibt keinen Start (`start_form`). Nichts sonst geht vom Orchestrator auf den Worker über. alt: „Nichts sonst geht vom Orchestrator auf den Worker über. Ein Feld `projekt` hat die Start-Struktur nicht; das Projekt folgt aus `arbeitsordner` (DI-L5 Punkt 1).“ Dann läuft ein gewöhnliches `Starten` mit `orchestrator` (die Sitzung des Laufs) und `rolle` (aus der Zeile) mit der ganzen Prüfreihe von DI12 Punkt 3 und DI-L1 Punkt 2; `frei` überspringt keine Prüfung. Gelingt der Start, bekommt der Lauf `frei <sitzung>` mit der Kennung des Workers, und die Liste und `Agenten` gehen an alle Betrachter wie nach jedem Start. Scheitert er, bekommt der Lauf `abgelehnt <code>`: den Code der Ablehnung von `Starten`, also den Code der Stufe des Crates `start` (etwa `start.modell_route` für ein Modell, das nicht zur Route passt, oder `start.effort_grenze`), den Grund des Dienstes (etwa `zu_viele_sitzungen`, `orchestrator_ist_worker`) oder den Code der Stelle aus Punkt 3. Ein Code außerhalb der Form der Meldung (`[a-z0-9_.]`, 1 bis 64 Zeichen) wird `stelle_antwort_ungueltig`. Kein Betrachter bekommt für diesen Start ein `Gestartet` oder eine `Ablehnung`.
3. **Zweistufiges `Starten`.** Jeder Start mit `lauf.stelle` hat zwei Schritte, gleich ob ihn ein Betrachter, `Fortsetzen`, `Wiederbeleben` oder Punkt 2 auslöst:
   - Schritt 1: die ganze Prüfreihe von DI12 Punkt 3 bis zum Ordner der Sitzung mit `start.json`. Dann fragt der Dienst `sitzung.starten` über `stelle-kern` mit genau den Bytes der Startdatei, die er geschrieben hat, als `{"start": {"text": <Bytes als UTF-8>}}`. Bei einem Worker nennt die Eingabe dazu `orchestrator`, und nach Punkt 2 auch `zusage`. Ein Worker, den ein Betrachter mit `orchestrator` startet, hat keine Zusage; die Stelle lehnt ihn mit `stelle.zusage_ungueltig` ab (Vertrag `stelle` 15.2).
   - Der wartende Start hat seine Kennung und zählt zu den 8 laufenden Sitzungen (DI12 Punkt 3.3). Er steht nicht in der Liste, und `lauf` läuft noch nicht.
   - Schritt 2 nach der Antwort: Nur `{"ok": true, "ergebnis": "gestartet", "sitzung": <die gesendete Kennung>, "route": <Text>, "route_art": "cloud" | "lokal"}` mit genau diesen Schlüsseln gilt. Dann prüft der Dienst noch einmal, was sich während des Wartens ändern kann: Der Orchestrator eines Workers läuft noch (DI-L1 Punkt 2), die fortgesetzte Sitzung hat noch keinen anderen Nachfolger (`schon_fortgesetzt`), eine Rasternummer ist frei (`nummern_erschoepft`). Danach startet `lauf`, und erst dann kommt `Gestartet` (oder `frei <sitzung>`).
   - Ablehnung, Ausfall und falsche Form: Der Dienst entfernt den Ordner der Sitzung über den bestehenden Löschweg (DI12 Punkt 12, nur über Deskriptoren, `loeschen::sitzung_entfernen`) und lehnt den Start ab. Die Kennung bleibt verbraucht, auch wenn ein früherer wartender Start danach gelingt. Die Gründe: `stelle_abgelehnt` mit dem Code der Stelle als `code` und dem Text „Stelle lehnt ab“, `stelle_nicht_erreichbar` („Stelle nicht erreichbar“), `stelle_antwort_ungueltig` („Antwort der Stelle ungueltig“). Es gibt nie einen Start ohne Antwort der Stelle.
   - Beim Ende des Dienstes entfernt er die Ordner der wartenden Starts.
   - Ohne `lauf.stelle` ändert sich nichts: ein Schritt, keine Frage an die Stelle, kein bestehender Fall ändert sich.
4. **Ende des Orchestrators.** Beim Kindende des Orchestrators verwirft der Dienst ungelesene Anforderungen und die offene (Nachtrag Stufe 1, Punkt 5); der Meldeweg ist danach geschlossen. Kommt `frei` erst danach, startet er keinen Worker: `Starten` lehnt mit `orchestrator_beendet` ab, bevor etwas entsteht, und die Antwort erreicht keinen Lauf. Endet der Orchestrator, während `sitzung.starten` seines Workers wartet, startet die Antwort `gestartet` keinen Worker; der Ordner wird entfernt. Die Stelle hat die Sitzung dann schon als gestartet vermerkt (Vertrag `stelle` Abschnitt 4: kein Sitzungsende).
5. **Grenze.** Lässt ein fehlerhafter Dienst `orchestrator` und `zusage` weg, ist es für die Stelle eine gewöhnliche Sitzung (Vertrag `stelle` 15.2). Die Stelle bindet den Worker nur, wenn der Dienst ihn als Worker nennt. Diese Seite prüfen die Gegenproben `worker_ohne_frei`, `orchestrator_aus_zeile` und `zusage_nicht_gesendet`.
6. **Codes.** Neue Gründe des Dienstes gibt es nicht. Neu an den Lauf weitergegeben werden die Codes der Stelle `stelle.zusage_ungueltig`, `stelle.orchestrator_ist_worker`, `stelle.route_unbekannt`, `stelle.worker_klasse_hoeher`, `stelle.worker_fremder_kunde` und `stelle.zusagen_erschoepft`, dazu die bisherigen `stelle.vorgabe_fehlt`, `stelle.sitzung_unbekannt`, `stelle.harness_nicht_erlaubt`, `stelle.modell_nicht_erlaubt`, `stelle.effort_nicht_erlaubt` und `stelle.worker_hoechstzahl` (Vertrag `stelle` 14.6 und 15.4). Neu als Grund einer Ablehnung von `Starten` sind `stelle_abgelehnt`, `stelle_nicht_erreichbar` und `stelle_antwort_ungueltig` (Punkt 3); sie stehen schon in DI-L6 und im Kanal-Nachtrag Punkt 11.
7. **Windows.** Der Weg ist derselbe. Scheitert unter Windows das Job-Objekt eines Workers aus Punkt 2 (Abschnitt 21a Punkt 4), bekommt der Lauf `abgelehnt programm_nicht_startbar`. Unter Windows ist dieser Weg nicht gemessen; der Bau ist nur unter Linux und macOS geprüft.
8. **Prüfmittel.** `rust/crates/dienst/tests/anfordern.rs`: eine Attrappe der Stelle auf `stelle-kern` (Server nach `peerkanal` mit Prüfung der Gegenseite, eine Zeile je Verbindung) und ein Python-Skript als `lauf`, je Sitzung gesteuert. Fälle: `anforderung_frei_startet_den_worker_und_der_lauf_bekommt_frei_mit_der_sitzung` (alle Felder von `worker.anfordern`, `laufend` 0 und 1, `sitzung.starten` des Orchestrators ohne und des Workers mit `orchestrator` und `zusage`, die Bytes gleich der Startdatei, die Start-Struktur des Workers, `frei s-2`, Liste und `Agenten`), `jede_ablehnung_geht_als_code_an_den_lauf_und_startet_nichts` (elf Codes der Stelle, `stelle.zusage_ungueltig` bei `sitzung.starten`, `start.modell_route`, `start.effort_grenze`), `eine_ablehnung_von_sitzung_starten_entfernt_den_ordner_und_verbraucht_die_kennung`, `ausfall_bei_worker_anfordern_ist_nie_frei` (geschlossen, kein JSON, ohne Zusage, fremde Sitzung, Zusage außer Form, ohne LF), `ausfall_bei_sitzung_starten_startet_nichts`, `eine_zweite_anforderung_vor_der_antwort_ist_offen`, `frei_nach_dem_ende_des_orchestrators_startet_keinen_worker`, `ende_des_orchestrators_waehrend_sitzung_starten_startet_keinen_worker`, `ein_start_wartet_auf_die_stelle_und_zaehlt_zu_den_acht` (acht wartende Starts, der neunte `zu_viele_sitzungen`, kein `Gestartet` und kein `lauf` vor der Antwort; ein Worker eines Betrachters ohne Zusage), `laufend_zaehlt_den_wartenden_start_eines_workers`, `zwei_fortsetzen_waehrend_die_stelle_entscheidet`, `eine_kennung_bleibt_verbraucht_auch_hinter_einem_gelungenen_start` und `ohne_lauf_stelle_bleibt_stufe_1`. Einheitstests: `mit_stelle_wartet_die_anforderung_auf_den_dienst` und `mit_stelle_kommt_die_antwort_des_dienstes_auf_derselben_verbindung` (`meldung.rs`), `die_zusage_und_die_antworten_von_stufe_2_haben_ihre_form` und `sitzung_starten_traegt_die_bytes_der_startdatei_und_beim_worker_orchestrator_und_zusage` (`stelle/tests.rs`), `der_worker_ohne_projekt_erbt_route_kunde_und_ordner` (alt: `der_worker_erbt_nur_route_kunde_und_ordner`), `der_worker_erbt_das_projekt_des_orchestrators` (auch als Fall in `tests/anfordern.rs`), `die_antwortzeile_traegt_den_code_in_der_form_der_meldung` und `eine_ablehnung_der_stelle_traegt_ihren_code` (`anfordern.rs`).
9. **Geänderte Erwartungen.** `rust/crates/dienst/tests/stelle.rs` startet `s-1` mit `lauf.stelle`; seine Attrappe antwortet jetzt zusätzlich auf `stelle-kern` mit `gestartet`. Alt: Der Start brauchte keine Stelle. Neu: ohne diese Antwort wäre er `stelle_nicht_erreichbar` (Punkt 3). Der Einheitstest `die_meldezeile_hat_eine_feste_grammatik` (`stelle/tests.rs`) nimmt `m/1` jetzt als Modell an (Vertrag 1) und prüft stattdessen ein Leerzeichen und `\` im Modell; `offene_pseudonym_und_worker_folgen_ihrer_form` verlangt die Antwort `frei` mit Zusage und die Eingabe mit `route` und `kunde`. Keine Erwartungsdatei unter `tests/erwartet/` und kein Fall unter `tests/faelle/` ändert sich: Der einzige Fall mit `lauf.stelle` (`die5_liste_lokal_stelle`) startet keine Sitzung.
10. **Gegenproben.** Jede muss mindestens einen Fall aus Punkt 8 oder dem Nachtrag Stufe 1 rot machen. Aus dem Kanal-Nachtrag Punkt 14:
    - `worker_ohne_frei`: Der Dienst startet den Worker auch nach einer Ablehnung oder einem Ausfall der Stelle.
    - `frei_ohne_pruefreihe`: Nach `frei` startet der Dienst ohne die Prüfung der Start-Struktur gegen die Einstellungen.
    - `orchestrator_aus_zeile`: `sitzung` von `worker.anfordern` und `orchestrator` des Starts kommen aus der Zeile (`rolle`) statt aus der Sitzung des Laufs.
    - `zweite_anforderung`: Der Dienst prüft nicht, ob eine Anforderung offen ist, und fragt die Stelle auch für die zweite.
    - `zeile_ohne_grenze`: Der Dienst begrenzt eine Zeile nach `laeuft` nicht auf 256 Byte.
    Neu:
    - `start_ohne_sitzung_starten`: Mit `lauf.stelle` startet der Dienst `lauf`, ohne `sitzung.starten` zu fragen.
    - `zusage_nicht_gesendet`: `sitzung.starten` eines Workers trägt `orchestrator`, aber nicht die Zusage.
    - `frei_nach_ende_des_orchestrators`: Der Dienst prüft nach `frei` und nach `gestartet` nicht, ob der Orchestrator noch läuft.
    Die gemessenen Ergebnisse stehen im Ergebnis des Baus, nicht in diesem Vertrag.

## Nachtrag: Modellwahl beim Start (28.11.2026)

Grundlage: Vertrag 1 (`rust/spec/start/README.md`), Abschnitt „Modell oder Effort beim Worker nicht wählbar“ (Option `--worker`, Frist
des Dienstes für einen Worker-Start), und Vertrag `modellwahl` (`rust/spec/modellwahl/README.md`), Abschnitt 5 und die Zeile `dienst`
der Bedarfstabelle. Die Regel ist ein Entscheid des Betreibers vom 28.11.2026 (ein Worker-Start mit nicht wählbarem Modell scheitert mit Fehler an den Orchestrator; startet ein Mensch, läuft die Vorgabe der CLI ohne Effort mit Hinweis); Frist und Bedarfstabelle sind Entscheide des Orchestrators, 28.11.2026. Dieser Nachtrag ändert DI12 Punkt 3, Abschnitt 18 Punkt 2 und Punkt 2 des
Nachtrags „Worker-Start durch den Orchestrator (Stufe 2)“ an den unten genannten Stellen; sonst gilt alles unverändert. Die Regeln stehen in
`rust/crates/dienst/src/sitzung.rs` (`KindStart::von_lauf`), `src/anfordern.rs` (Antwort und Frist), `src/rueckfall.rs` (Rückfall) und
in deren Anbindung (`dienst.rs`, `startdatei.rs`, `verwaltung.rs`). `worker_ohne_modell` (DI-L1 Punkt 2) ist schon gebaut und bleibt
unverändert; dieser Nachtrag baut es nicht noch einmal.

1. **`--worker` im Aufruf.** Ein Start mit `orchestrator` (DI-L1), auch der Start nach `frei` über den Meldeweg, ist ein Worker. Sein Kind
   bekommt `argv = [lauf.programm, "--meldung", <pfad von meldung.sock>, "--worker", <pfad der start.json>]` (genau fünf Einträge).
   Jeder andere Start behält die vier Einträge von Abschnitt 18 Punkt 2. Jeder Start von `lauf` trägt `--meldung` (Abschnitt 18 gilt für
   jede Sitzung aus `Starten`); einen Worker-Start ohne `--meldung` gibt es darum nicht. Das feste Kindprogramm `wb-dienst --kind lauf`
   (Abschnitt 18 Punkt 7) lässt `--worker` direkt nach dem Paar `--meldung <pfad>` ebenfalls weg und liest beide Formen gleich; die
   Fälle und Erwartungen bleiben unverändert.
2. **Antwort an den Orchestrator und Frist.** Dieser Punkt ersetzt im Nachtrag „Worker-Start durch den Orchestrator (Stufe 2)“, Punkt 2,
   den Satz „Gelingt der Start, bekommt der Lauf `frei <sitzung>`“. Nach dem Start des Kindes eines Workers aus dem Meldeweg antwortet der
   Dienst dem Lauf des Orchestrators erst nach dem Ergebnis von „Lauf starten“:
   - `laeuft` als erste Zeile auf der Verbindung des Workers: `frei <sitzung>`, mit der Kennung des Workers. Auch ein `laeuft`, das der
     Dienst erst beim Kindende liest, gibt `frei`.
   - eine Code-Zeile (Abschnitt 18 Punkt 4): `abgelehnt <grund>` mit dem Grund unverändert, etwa `abgelehnt lauf.modell_nicht_waehlbar`.
     Der Dienst wertet die Zeile beim Kindende wie bisher (Abschnitt 18 Punkt 5); eine Zeile außer Form gibt `abgelehnt
     lauf.meldung_ungueltig`.
   - keine der beiden Zeilen binnen **330 s** nach dem Start des Kindes: `abgelehnt start_frist`. Der Dienst beendet dann die Sitzung des
     Workers wie `Beenden` (SIGHUP, bis 1 s, SIGKILL; DI12 Punkt 6, Art des Endes `Beenden`). Die Antwort ist damit gegeben; eine spätere
     Zeile ändert nichts mehr.
   - Endet der Worker vor der Frist ohne `laeuft` und ohne Code-Zeile (etwa `lauf` endet vor dem `connect`), kann keine Zeile mehr kommen:
     Der Dienst antwortet sofort `abgelehnt start_frist` (Festlegung dieses Baus, zu bestätigen; der Orchestrator wartet nicht 330 s
     auf einen beendeten Lauf).
   Die 330 s stehen fest im Code (`START_FRIST`). Nur der Prüfbau (Merkmal `pruefbau`) liest den Schlüssel `lauf.start_frist_ms` der
   Startdatei (ganze Zahl von 1 bis 330000) und setzt damit eine kürzere Frist für die Tests; der ausgelieferte Bau lehnt den Schlüssel
   als unbekannt ab (Startdatei ungültig, Exitcode 2). Die Anforderung bleibt bis zur Antwort offen (Abschnitt 18, Nachtrag Stufe 1,
   Punkt 3): Eine zweite gültige Anforderung davor bekommt `abgelehnt anfordern_offen`. Ein Worker, den ein Betrachter mit
   `orchestrator` startet, hat keinen Meldeweg-Auftraggeber: Für ihn gilt `Gestartet` an den Sender wie bisher, ohne Frist.
3. **Rückfall beim Menschen.** Ein Start ohne Merkmal Worker (ohne `orchestrator`; auch `Fortsetzen` und `Wiederbeleben` einer solchen
   Sitzung) entscheidet der Dienst vor dem Schreiben der Startdatei, nach dem Laden der Einstellungen und vor den Stufen 14 bis 18:
   - Mit `modellwahl::liste_fuer` (bei `copilot` die Datei des Halters unter `lauf.modellwahl.heim` mit der Leser-Regel für die eigene uid,
     bei `pi` und `opencode` auf einer lokalen Route die Messung des Ziels der Route), `modellwahl::lage` (mit dem weitergegebenen Effort,
     `start::effort`) und `modellwahl::entscheiden` (ohne Merkmal Worker, mit dem Modell der Route und der Grenze).
   - In den Lagen 1 bis 4 nimmt er den ersten tragfähigen Weg der Regel „tragfähig“ (Punkt 3a) und schreibt die Startdatei gleich in
     dessen Form. Weg (a): `modell` ist das Modell der Route, sonst das des Starts. Der Effort folgt dem Weg: `ohne_effort` bei `copilot` den Wert `weglassen` (Vertrag 1, „Effort weglassen“: kein
     `--reasoning-effort`), bei `pi` und `opencode` `null`; `neutraler_effort` (ein Eintrag der Grenze passt zu Harness und Klasse der
     Route, gleich welches `modell` er nennt) bei `copilot` `none`, bei `pi` `off`, bei `opencode` `null`. Eine Start-Struktur der
     Fassung 1 hat kein Feld `effort`: Dort ändert sich nur `modell`, und „Lauf starten“ gibt seinen eigenen Effort weiter (`copilot`:
     `none`, die CLI sendet dann kein Feld).
   - Nie der Weg ohne Modell, nie `auto`: Ein Start ohne Modell (Nachtrag zum Start ohne Modell) wird nicht geprüft und bleibt, wie er
     kam; ergäbe der Rückfall `auto`, bleibt der Start ebenso, wie er kam, und die Prüfung von Vertrag 1 entscheidet.
   - Die Start-Struktur in der Form des Rückfalls durchläuft danach die Stufen 1 bis 13 und 14 bis 18 unverändert. Eine Ablehnung dort
     gilt, etwa `start.effort_grenze`, wenn die Grenze `none` nicht erlaubt.
   - In Lage 5 bleibt der Start, wie er kam, ohne Hinweis.
3a. **Regel „tragfähig“** (Nachtrag 2, 29.11.2026; Quelle: Vertrag `modellwahl`, Abschnitt 5, „Regel „tragfähig““, Rückfall beim
   Menschen: Entscheid des Betreibers vom 28.11.2026; Regel „tragfähig“ mit Tabelle und Weg (b): Entscheid des Orchestrators vom 29.11.2026). `modellwahl::entscheiden` liefert beim Menschen in allen vier Lagen einen Rückfall; die Regel
   setzt der Dienst um (`rueckfall.rs`, `a_tragfaehig` und `werkbank_wahl`), nicht der Leser. Reihenfolge:
   1. **Weg (a)** gilt nach der festen Tabelle je Harness: `copilot` nein, `pi` ja, `opencode` ja. Keine Messung beim Start.
   2. **Weg (b), Wahl der Werkbank:** nicht in Lage 1 und nur mit einer gültigen Liste. Der Dienst nimmt den ersten Eintrag in der
      Reihenfolge der Liste, der `verfuegbar` `ja` hat, mit dem Effort des Rückfalls nach Abschnitt 4 von Vertrag `modellwahl` wählbar ist
      (beim Weg `ohne_effort` und `copilot` zählt für `weglassen` der Effort `medium`, sonst der weitergegebene Effort, `start::effort`)
      und mit dem die Start-Struktur die Prüfung von Vertrag 1 besteht (Stufen 14 bis 18, darunter Stufe 18). Trägt die Route ein festes
      Modell, zählt nur der Eintrag dieses Modells. Die Startdatei trägt das Modell des Eintrags und den Effort des Wegs.
   3. **Sonst endet der Start fail closed:** Ablehnung `{"grund": <Hinweis der Lage>, "code": "modellwahl.kein_waehlbares_modell", "text":
      "kein waehlbares Modell"}` an den Sender, etwa mit `grund` gleich `modellwahl.nicht_geprueft`. Der Dienst schreibt keine Startdatei,
      legt keinen Ordner der Sitzung an und verbraucht keine Kennung; die Ablehnung kommt vor Stufe 14 und vor der Suche der Kennung. Der
      Text steht in `text_zu`. Den Hinweis der Lage trägt das Feld `grund`, weil er sagt, ob die Liste fehlt oder kein Modell passt.
   - Folge: `copilot` endet in Lage 1 (keine, eine alte oder eine ungültige Liste) und in Lage 2 immer, in den Lagen 3 und 4, wenn die
     Liste keinen passenden Eintrag hat. `pi` und `opencode` nehmen immer Weg (a).
   - Das Feld `modellwahl` der Liste (Punkt 5) trägt nach Weg (b) zusätzlich `"wahl": "werkbank"`.
   - Der Rückfall läuft nur mit dem Schlüssel `lauf.modellwahl` und nur für einen Harness mit Liste (`copilot`, `pi`, `opencode`;
     `modellwahl::anbieter`). Ohne den Schlüssel bleibt jeder Start, wie er kam (alter Stand); so messen die bestehenden Fälle nichts und
     fragen keinen lokalen Server. Ein Harness ohne Liste (etwa `claude`) bekommt keinen Rückfall und keinen Hinweis (Festlegung dieses
     Baus, zu bestätigen: Nach Vertrag `modellwahl` Abschnitt 4 wäre er immer Lage 1, und jeder seiner Starts verlöre den Effort).
   - Die Messung eines lokalen Servers läuft in der Schleife des Dienstes und hält sie je Start höchstens zweimal 2 s an (Vertrag
     `modellwahl`, Abschnitt 3). Ein Faden dafür ist nicht gebaut.
   - In den Angaben der Sitzung behält der Dienst die Start-Struktur, wie sie kam; so entscheidet `Fortsetzen` oder
     `Wiederbeleben` den Rückfall mit der dann gültigen Liste neu. Die Bytes an `sitzung.starten` (Stufe 2, Punkt 3) sind die der
     geschriebenen Startdatei in der Form des Rückfalls.
4. **Schlüssel `lauf.modellwahl`** der Startdatei des Dienstes: wahlweise, genau `{"heim": <absoluter Pfad>}`, das Heim des Nutzers,
   unter dem der Halter die Liste von `copilot` ablegt. Jede andere Form ist ungültig (Exitcode 2, Grund `lauf.modellwahl`).
5. **Neues Feld der `Sitzungsliste`** (DI12 Punkt 5, DI-L5 Punkt 1): `modellwahl`, nur am Eintrag einer Sitzung, deren Start den Rückfall
   nahm: `{"hinweis": <Hinweis>, "weg": "ohne_effort" | "neutraler_effort"}`. Nach Weg (b) (Punkt 3a) kommt `"wahl":
   "werkbank"` hinzu. `hinweis` ist einer der vier Hinweise von Vertrag `modellwahl`, Abschnitt 5 (`modellwahl.nicht_geprueft`, `modellwahl.keine_waehlbar`, `modellwahl.modell_nicht_waehlbar`,
   `modellwahl.effort_nicht_waehlbar`). Ohne Rückfall fehlt das Feld; jede bestehende Liste bleibt Byte für Byte gleich. Der Bestand
   (DI-L5 Punkt 3) speichert das Feld nicht; eine Sitzung aus dem Bestand hat es nicht. „Zuletzt angefragt“ des Halters zeigt die Liste
   noch nicht (offen).
6. **Bedarf an andere Verträge.**
   - Vertrag `seite`: Die Ansicht zeigt den Hinweis aus dem Feld `modellwahl` an der Sitzung (Form oben). Gebaut ist das nicht.
   - Paket: Die Startdatei des Kern-Dienstes trägt `lauf.modellwahl` mit `heim` gleich dem Heim aus `lauf.json` von „Lauf starten“.
     Ohne den Schlüssel nimmt kein Start des Menschen den Rückfall.
   - Vertrag 1: Die Abschnitte „Modell oder Effort beim Worker nicht wählbar“ und „Frist des Dienstes“ können „nicht gebaut“ für das
     Setzen der Option und die Frist auf „gebaut“ ändern.
   - Vertrag `modellwahl`: die Zeile `dienst` der Bedarfstabelle; die Lesart „nur ein Harness mit Liste“ (Punkt 3) und der Rückfall
     der Fassung 1 sind zu bestätigen.
7. **Gegenproben.** Jede muss mindestens einen der genannten Tests rot machen; die gemessenen Ergebnisse stehen im Ergebnis des Baus.

| Gegenprobe | Punkt | Mutant | Test |
|---|---|---|---|
| `worker_ohne_merkmal` | 1 | ein Worker bekommt `--worker` nicht | `tests/anfordern.rs`, `nur_ein_worker_bekommt_die_option_worker` |
| `merkmal_beim_menschen` | 1 | ein Start ohne `orchestrator` bekommt `--worker` | `tests/anfordern.rs`, `nur_ein_worker_bekommt_die_option_worker` |
| `frei_vor_laeuft` | 2 | `frei` gleich nach dem Start des Kindes, ohne auf `laeuft` zu warten | `tests/anfordern.rs`, `frei_erst_nach_laeuft_und_eine_codezeile_als_ablehnung` |
| `codezeile_verschluckt` | 2 | eine Code-Zeile gibt `abgelehnt start_frist` statt des Grundes | `tests/anfordern.rs`, `frei_erst_nach_laeuft_und_eine_codezeile_als_ablehnung` |
| `frist_ohne_ende` | 2 | nach der Frist bleibt die Sitzung des Workers laufen | `tests/anfordern.rs`, `ohne_zeile_bis_zur_frist_endet_der_worker_und_eine_spaete_zeile_aendert_nichts` (nur Prüfbau) |
| `rueckfall_ohne_modell` | 3 | der Rückfall nimmt den Weg ohne Modell | `tests/modellwahl.rs`, `copilot_endet_ohne_tragfaehigen_rueckfall_und_nimmt_sonst_die_wahl_der_werkbank` |
| `rueckfall_uebergeht_route` | 3 | der Rückfall übergeht das feste Modell der Route | `tests/modellwahl.rs`, `rueckfall_nimmt_das_feste_modell_der_route` |
| `rueckfall_beim_worker` | 3 | ein Worker bekommt den Rückfall statt `--worker` | `tests/modellwahl.rs`, `ein_worker_bekommt_keinen_rueckfall_sondern_worker` |
| `copilot_a_tragfaehig` | 3a | Weg (a) gilt bei `copilot` als tragfähig | `tests/modellwahl.rs`, `copilot_endet_ohne_tragfaehigen_rueckfall_und_nimmt_sonst_die_wahl_der_werkbank` |
| `ende_mit_startdatei` | 3a | beim Ende entsteht doch eine Startdatei (der Start geht, wie er kam) | `tests/modellwahl.rs`, `copilot_endet_ohne_tragfaehigen_rueckfall_und_nimmt_sonst_die_wahl_der_werkbank` |
| `b_uebergeht_route` | 3a | Weg (b) nimmt ein anderes Modell als das feste der Route (die Bedingung des festen Modells verkehrt) | `tests/modellwahl.rs`, `rueckfall_nimmt_das_feste_modell_der_route` |

8. **Prüfmittel.** `rust/crates/dienst/tests/anfordern.rs` (das Skript, das `lauf` spielt, liest die Startdatei jetzt aus dem letzten
   Argument statt aus dem dritten und schreibt seine Argumente nach `argv-<sid>`; neue Arten `code <n> <grund>`, `weg`, `stumm`,
   `spaet <ms>` und `anfordern-rest`): `nur_ein_worker_bekommt_die_option_worker`, `frei_erst_nach_laeuft_und_eine_codezeile_als_ablehnung`,
   `ohne_zeile_bis_zur_frist_endet_der_worker_und_eine_spaete_zeile_aendert_nichts`. `rust/crates/dienst/tests/modellwahl.rs` (ein
   Shell-Skript als Kind, die Liste von `copilot` in einem Heim des Tests, ein lokales Ziel ohne Server): die Tests der Tabelle und
   `mit_grenze_der_neutrale_effort_und_die_pruefung_danach_gilt`. Einheitstests: `kind_von_lauf_hat_vier_argumente_und_wurzel`
   (`sitzung.rs`, jetzt auch die Form mit `--worker`), `die_meldung_vor_der_startdatei_wird_weggelassen` (`kindprogramm.rs`, auch
   `--worker`), `die_frist_ist_fest_330_s` und `die_antwort_am_ende_des_workers` (`anfordern.rs`), `die_frist_des_worker_starts_setzt_nur_der_pruefbau` und
   `modellwahl_ist_wahlweise_genau_ein_absolutes_heim` (`startdatei.rs`), `a_ist_tragfaehig_nach_der_tabelle`,
   `der_effort_des_rueckfalls_je_harness_und_weg` und `das_feld_der_liste` (`rueckfall.rs`), `die_texte_der_neuen_gruende` (`starten.rs`,
   auch `modellwahl.kein_waehlbares_modell`). Kein Fall unter `tests/faelle/` und keine Erwartung unter `tests/erwartet/` ändert sich: Kein
   Fall setzt `lauf.modellwahl`, und das feste Kindprogramm liest beide Formen des Aufrufs.

## Nachtrag: Messung im eigenen Faden (29.11.2026)

Grundlage: Nachtrag „Modellwahl beim Start (28.11.2026)“, Punkt 3, und Vertrag `modellwahl`, Abschnitt 3 (Messung des lokalen Servers,
`modellwahl::lokal::messen`, je Schritt 2 s, zwei Schritte). Dieser Nachtrag ersetzt in Punkt 3a des Nachtrags „Modellwahl beim Start“
den Satz „Die Messung eines lokalen Servers läuft in der Schleife des Dienstes und hält sie je Start höchstens zweimal 2 s an … Ein Faden
dafür ist nicht gebaut.“; sonst gilt alles unverändert. Die Regeln stehen in `rust/crates/dienst/src/messung.rs`, `src/rueckfall.rs`
(`messung_fuer`, `Vorlauf`) und in deren Anbindung (`dienst.rs`: `starten_ab_rueckfall`, die Post `Botschaft::Messung` in `weck.rs`).

1. **Faden.** Braucht der Rückfall eines Starts eine Messung (`pi` oder `opencode` auf einer lokalen Route mit Ziel, mit dem Schlüssel
   `lauf.modellwahl` und ohne Merkmal Worker), misst der Dienst in einem eigenen Faden (`std::thread`). Die Schleife legt den Start
   beiseite und bedient währenddessen jeden anderen Client und jede andere Sitzung. Der Faden gibt das Ergebnis über den Wecksocket an
   die Schleife (`weck.rs`); die Schleife setzt den Start dann fort. Die Liste von `copilot` (eine Datei) liest der Dienst weiter in der
   Schleife. Der Zeitpunkt der Regel ist der Beginn der Messung, wie zuvor.
2. **Reihenfolge.** Die Prüfungen behalten ihre Reihenfolge: DI-L1 Punkt 2 und `worker_ohne_modell` vor der Messung, danach der Rückfall
   und die Regel „tragfähig“, dann die Prüfung von Vertrag 1 (Stufen 14 bis 18), dann Kennung, Ordner und Startdatei. Die Antwort an den
   startenden Client hat dieselbe Form wie zuvor (`Gestartet` oder `Ablehnung`); sie kommt erst nach der Messung.
3. **Zwei Starts zugleich.** Jeder Start misst in seinem eigenen Faden; zwei Messungen laufen gleichzeitig. Höchstens 8 Messungen
   (`SITZUNGEN_MAX`) laufen zugleich; ein weiterer Start, der messen müsste, bekommt sofort `zu_viele_sitzungen` (Festlegung dieses Baus:
   mehr Sitzungen laufen ohnehin nie). Lässt sich kein Faden anlegen, ist die Antwort `programm_nicht_startbar`.
4. **Abbruch.** Endet die Verbindung des startenden Clients während der Messung (oder schließt der Dienst sie nach einem Protokollfehler),
   setzt die Schleife den Start nach der Messung nicht fort: Es entsteht keine Sitzung, kein Ordner und keine Startdatei. Ein wartender
   Start hat noch keine Kennung; `Beenden` kann ihn darum nicht nennen. `Beenden` mit der Kennung, die der Start später bekäme, ist
   `sitzung_unbekannt`, und der Start geht weiter. Ein `Fortsetzen` oder `Wiederbeleben`, dessen alte Sitzung während der Messung von
   einem anderen Start fortgesetzt wurde, bekommt nach der Messung `schon_fortgesetzt` (DI-L3 Punkt 2), wie ein Start, der auf die Antwort der Stelle wartet.
5. **Ende des Dienstes.** SIGTERM oder SIGINT während der Messung beenden den Dienst in seiner bisherigen Frist. Er wartet nicht auf
   einen Faden der Messung; der Faden hält keinen Zustand der Schleife, und sein Ergebnis geht ins Leere. Der wartende Start hinterlässt
   weder Ordner noch Startdatei.
6. **Kennung.** Die Kennung der Sitzung wird erst bei der Startdatei verbraucht, wie zuvor. Ein abgebrochener Start verbraucht keine; der
   nächste Start bekommt sie.
7. **Gegenproben.** Jede macht den genannten Test rot; die gemessenen Ergebnisse stehen im Ergebnis des Baus.

| Gegenprobe | Punkt | Mutant | Test |
|---|---|---|---|
| `messung_in_der_schleife` | 1 | die Messung läuft wieder in der Schleife | `tests/messung.rs`, `die_messung_haelt_die_schleife_nicht_an` |
| `start_nach_abbruch` | 4 | ein während der Messung abgebrochener Start schreibt doch eine Startdatei | `tests/messung.rs`, `abbruch_waehrend_der_messung` |
| `reihenfolge_vertauscht` | 2 | die Prüfung von Vertrag 1 kommt vor dem Rückfall | `tests/modellwahl.rs`, `rueckfall_nimmt_das_feste_modell_der_route` |

8. **Prüfmittel.** `rust/crates/dienst/tests/messung.rs` (ein eigener `TcpListener` auf 127.0.0.1, Port 0, der erst nach 1,5 s antwortet;
   ein Shell-Skript als Kind): `die_messung_haelt_die_schleife_nicht_an` (ein zweiter Client bekommt die Antwort auf `Zustand` während
   der Messung unter 500 ms; vor dem Faden gemessen 1524 ms), `zwei_starts_messen_zugleich`, `abbruch_waehrend_der_messung` (auch
   `Beenden` und die Kennung), `sigterm_waehrend_der_messung` (Ende unter 1 s mit Exitcode 0). Die Tests von `tests/modellwahl.rs` laufen
   für `pi` auf der lokalen Route jetzt über den Faden und bleiben unverändert. Kein Fall unter `tests/faelle/` und keine Erwartung unter
   `tests/erwartet/` ändert sich: Kein Fall setzt `lauf.modellwahl`.

## Nachtrag: Kein Modell mit `auto` als Glied und wählbare Modelle in der `Startwahl` (29.11.2026)

Grundlage: Entscheid des Orchestrators vom 29.11.2026, kein Modellname mit `auto` als eigenem Glied ist je wählbar (Vertrag `modellwahl`,
Abschnitt 4, Nachtrag 2: `modellwahl::fuehrt_auto`; Abschnitt 5 (b): `modellwahl::wahl_der_werkbank`; Vertrag 1, Abschnitte „Modell
`auto`“ und „Sperre `auto`“). Dieser Nachtrag ändert Punkt 3 und Punkt 3a des Nachtrags „Modellwahl beim Start (28.11.2026)“ und DI12
Punkt 10 an den unten genannten Stellen; sonst gilt alles unverändert. Die Regeln stehen in `rust/crates/dienst/src/rueckfall.rs`
(`entscheiden`, `werkbank_wahl`, `modelle_der_route`), `src/starten.rs` (`startwahl_von`) und `src/dienst.rs` (`startwahl_pruefen`).

1. **Start mit `auto`-Glied (Punkt 3, dritter Spiegelstrich; Punkt 3a).** Ein Start ohne Merkmal Worker, dessen Modell `auto` als eigenes
   Glied führt (`modellwahl::fuehrt_auto`, jede Schreibweise), ist ein Start ohne wählbares Modell. Das gilt für jeden Harness, auch für
   einen ohne Liste (etwa `claude`). Er nimmt nie Weg (a) und geht nie unverändert weiter: nur Weg (b), sonst die Ablehnung
   `{"grund": <Hinweis der Lage>, "code": "modellwahl.kein_waehlbares_modell", "text": "kein waehlbares Modell"}` wie in Punkt 3a.3. Dasselbe
   gilt, wenn das Modell des Rückfalls (das feste Modell der Route) ein solches Glied führt; Weg (b) findet dann nie ein Modell, denn er
   zählt nur das feste Modell der Route und ergibt nie einen solchen Namen. Weg (b) prüft jeden Eintrag mit dem Leser
   (`modellwahl::wahl_der_werkbank` mit diesem Eintrag als einzigem, der zählt) und danach mit der Prüfung von Vertrag 1 wie bisher.
   `autopilot` und `gpt-auton` führen kein solches Glied und bleiben wie jedes andere Modell.
   alt (Punkt 3): „Nie der Weg ohne Modell, nie `auto`: Ein Start ohne Modell (Nachtrag zum Start ohne Modell) wird nicht geprüft und bleibt,
   wie er kam; ergäbe der Rückfall `auto`, bleibt der Start ebenso, wie er kam, und die Prüfung von Vertrag 1 entscheidet.“
   alt (Punkt 3a): „Ein Harness ohne Liste (etwa `claude`) bekommt keinen Rückfall und keinen Hinweis“; das gilt jetzt nur für ein Modell
   ohne `auto`-Glied.
2. **Unverändert.** Ein Start ohne Modell (`null`, nur `copilot`) bleibt der Weg ohne Modell von Vertrag 1 und wird nicht geprüft. Ohne den
   Schlüssel `lauf.modellwahl` bleibt jeder Start, wie er kam; dann sperrt „Lauf starten“ ein Modell mit `auto`-Glied mit `lauf.modell_auto`
   (Vertrag 1, Schritt 4). Grund: Der bestehende Fall `di12_starten_stufen_gueltig` startet `copilot` mit `auto` ohne den Schlüssel und
   erwartet eine Sitzung; das Paket setzt den Schlüssel immer, wenn das Heim gültig ist. Ein Worker bekommt keinen Rückfall: Seine
   Startdatei bleibt, wie sie kam, sein Kind bekommt `--worker`, und „Lauf starten“ sperrt ihn mit `lauf.modell_auto`.
3. **Feld `modelle` der `Startwahl` (DI12 Punkt 10).** Mit dem Schlüssel `lauf.modellwahl` trägt jede Route **ohne** Modell zusätzlich
   `"modelle": [{"harness": <name>, "namen": [<modell>…]}…]`: je Harness der Tabelle, dessen Routenart die der Route ist und dessen Liste
   ohne Messung gelesen wird (heute nur `copilot`, die Datei des Halters unter `heim`), die Namen der Liste, die jetzt wählbar sind
   (`modellwahl::lage` gleich Lage 5, ohne Effort), in der Reihenfolge der Liste. Ohne gültige Liste ist `namen` leer. Ein Name mit
   `auto`-Glied steht nie dort. Eine Route mit Modell trägt das Feld nicht, und ohne den Schlüssel trägt es keine Route: Jede `Startwahl`
   von vorher bleibt Byte für Byte gleich, und kein Fall unter `tests/faelle/` ändert sich. Einen lokalen Server fragt die `Startwahl` nie:
   `pi` und `opencode` haben an jeder lokalen Route der Fassung 2 ein festes Modell.
4. **Neu bauen ohne Anlass (DI12 Punkt 10, „Wann sie kommt“).** Mit dem Schlüssel `lauf.modellwahl` und mindestens einem Betrachter baut
   die Schleife die `Startwahl` höchstens alle 2 s neu (`STARTWAHL_TAKT`) und schickt sie allen Betrachtern nur, wenn sich der Inhalt
   geändert hat. So erreicht eine neue Liste des Halters die Seite ohne einen Start und ohne neue Verbindung. Der Neubau liest zwei Dateien,
   die Einstellungsdatei und die Liste von `copilot`; er fragt keinen Server. Gemessen unter Linux im Testbau ohne Optimierung (Test
   `startwahl_mit_heim_und_die_dauer_eines_neubaus`, 100 Neubauten mit einer Liste von 47 Einträgen): Median 0,84 ms, Höchstwert 1,96 ms.
   Ohne den Schlüssel bleibt es bei „beim Verbinden und bei jedem `Starten`“.
5. **Gegenproben.** Jede macht den genannten Test rot; die gemessenen roten Zeilen stehen im Ergebnis des Baus.

| Gegenprobe | Punkt | Mutant | Test |
|---|---|---|---|
| `auto_bleibt` | 1 | ein Start mit `auto` geht unverändert weiter (der Stand vor diesem Nachtrag) | `tests/modellwahl.rs`, `ein_modell_mit_auto_als_glied_nimmt_nur_die_wahl_der_werkbank` |
| `glied_uebersehen` | 1 | nur der genaue Name `auto` zählt; `qwen-auto` geht unverändert weiter | dieselbe |
| `autopilot_gesperrt` | 1 | `autopilot` wird behandelt wie `auto` | dieselbe |
| `startwahl_mit_auto` | 3 | ein Name mit `auto`-Glied steht in `modelle` | `tests/modellwahl.rs`, `die_startwahl_traegt_die_waehlbaren_modelle_einer_route_ohne_modell` |
| `route_mit_modell_bekommt_liste` | 3 | das Feld erscheint an einer Route mit Modell | dieselbe |

6. **Prüfmittel.** `tests/modellwahl.rs`: `ein_modell_mit_auto_als_glied_nimmt_nur_die_wahl_der_werkbank` (zwei lokale Routen ohne Server mit
   `qwen-auto` und `autopilot`; ohne Liste, mit Liste, nur `auto`-Namen, ein Worker) und
   `die_startwahl_traegt_die_waehlbaren_modelle_einer_route_ohne_modell` (das Feld, ohne Änderung über 5 s keine zweite `Startwahl`, eine neue
   Liste ohne Start, ohne `lauf.modellwahl` kein Feld und ohne Start keine neue `Startwahl` nach einer geänderten Einstellungsdatei).
   Einheitstests `startwahl_mit_heim_und_die_dauer_eines_neubaus` (`starten.rs`) und `startwahl_is_built_again_at_most_every_two_seconds`
   (`dienst.rs`, `startwahl_faellig`: das erste Mal und ab genau 2 s nach dem letzten Mal). Die Zahlen der Mutanten
   `--in-diff` gegen `development` stehen im Ergebnis des Baus.

## Nachtrag: Start-Kennung, ein Start kommt nur einmal an (29.11.2026)

Grundlage: Vertrag `bruecke`, Abschnitt 19, und Vertrag `seite`, SE6 Punkt 6. Ein Client, der denselben Start zweimal sendet, bekam zwei Sitzungen
(gemessen am 29.11.2026 an Brücke und Dienst, 5 von 5). Das ändert DI12 Punkt 3 so:

1. **Feld `kennung`.** Das Ereignis `Starten` darf neben `art` und `start` (und `orchestrator`, `rolle`, DI-L1) den Schlüssel `kennung` tragen: ein Text
   aus **genau 32 Kleinbuchstaben-Hex** (128 Bit). Erst prüft der Dienst die Form des Ereignisses wie bisher (ein fremder Schlüssel oder kein `start`:
   `Ablehnung start_form`), dann die Form der Kennung: jede andere Form, auch eine Zahl, ist `Ablehnung start_form`. Diese beiden Ablehnungen merkt er sich nicht.
2. **Gleiche Kennung binnen Frist.** Der Dienst merkt sich jede Kennung **300 s** ab dem ersten `Starten` mit ihr und die Antwort ihres Starts. Ein
   `Starten` mit derselben Kennung in dieser Zeit startet nichts und bekommt **dieselbe Antwort**: `Gestartet` mit derselben `sitzung` (nur `t` ist die
   Zeit der neuen Nachricht) oder dieselbe `Ablehnung` mit `grund`, `code` und `text`. Das gilt für jeden Betrachter, nicht nur für den ersten. Eine
   neue `Sitzungsliste` gibt es dafür nicht. Die Kennung allein entscheidet: eine Wiederholung mit anderer Start-Struktur bekommt die Antwort der ersten.
3. **Start läuft noch.** Kommt dieselbe Kennung, während ihr Start noch läuft (Messung im eigenen Faden, Antwort der Stelle), wartet der Betrachter und
   bekommt die Antwort des ersten Starts, sobald sie da ist. Ist der Betrachter des ersten Starts inzwischen weg, übernimmt der nächste wartende Betrachter
   den Start; ist keiner da, ist die Kennung wieder frei. Eine Kennung, deren Start noch läuft, läuft nicht ab.
4. **Grenze, fail closed.** Der Dienst hält höchstens **256** Kennungen zugleich (`lauf.start_kennungen_max`, 1 bis 256, nur mit `pruefmodus`, sonst
   Exitcode 2). Ist die Liste voll, ist eine **neue** Kennung `Ablehnung starts_voll` mit dem Text „Zu viele Starts in kurzer Zeit“, und nichts startet;
   eine bekannte bekommt weiter ihre Antwort. Neuer fester Grund: `starts_voll`.
5. **Ohne Kennung** bleibt `Starten` wie bisher: jedes Ereignis ist ein eigener Start. Das bleibt so, bis jeder Client (Seite, App-Fenster, Werkzeuge)
   die Kennung sendet; die Pflicht der Kennung ist ein offener Punkt (Abschnitt 10). `Fortsetzen` und `Wiederbeleben` tragen keine Kennung.
6. **Wer prüft.** Die Brücke prüft die Kennung zuerst und hält Wiederholungen vor dem Dienst an; endgültig entscheidet der Dienst, weil nur er
   startet und weil ihn auch Clients ohne Brücke erreichen.
7. **Fälle** (neue Dateien; die bestehenden Fälle und ihre Erwartungen bleiben Byte für Byte gleich):

| Fall | Prüfung |
|---|---|
| `di12_starten_kennung` | dieselbe Kennung von `c1`, dann von `c2`, dann wieder von `c1`: dreimal `Gestartet s-1`, eine Sitzung; eine andere Kennung `s-2`, ohne Kennung `s-3`; die Kennung mit `start` `{}` bekommt `start_pruefung` `start.schluessel_fehlt`, dieselbe Kennung mit guter Struktur dieselbe Ablehnung; Großbuchstaben, eine Zahl und 31 Zeichen sind `start_form` |
| `di12_starten_kennung_voll` | `lauf.start_kennungen_max` 1: die erste Kennung `s-1`, eine zweite `starts_voll`, die erste wieder `s-1`, ohne Kennung `s-2` |

8. **Referenz.** `rust/crates/bruecke/tests/aussen/referenz/dienst_ref.py` hält die Kennung ebenso (`starten_kennung`); sie startet synchron, also trifft
   eine Wiederholung dort nie einen laufenden Start (Punkt 3 prüft der Einheitstest `startkennung::tests`). Beide neuen Fälle geben mit der Referenz und
   mit dem Bau dieselbe Ausgabe.
9. **Gegenproben** (Mutanten der Referenz, je einzeln): `kennung_zweiter_start` (dieselbe Kennung startet zweimal), `kennung_andere_antwort` (die
   Wiederholung bekommt eine andere Antwort). Mutanten des Baus: `zweiter_start`, `andere_antwort`. Rot (gemessen 29.11.2026 unter Linux, je eigener
   Bau): `zweiter_start` macht beide neuen Fälle rot (`di12_starten_kennung: $.ergebnisse[5].fehler: zu viel`,
   `di12_starten_kennung_voll: $.ergebnisse[7].antwort.dienst.gestartet: 3 statt 2`); `andere_antwort` ebenso
   (`di12_starten_kennung_voll: $.ergebnisse[7].nachrichten[10].sitzung: "s-0" statt "s-1"`). Die Einheitstests von `startkennung.rs` prüfen die
   Liste allein und bleiben bei diesen Mutanten grün.

## Nachtrag: Die Start-Kennung ist Pflicht (29.11.2026)

Grundlage: Nachtrag „Start-Kennung“ (oben), Vertrag `bruecke` Abschnitt 20, Vertrag `seite` Nachtrag „Die Start-Kennung ist Pflicht“.
Projektentscheid vom 29.11.2026: Seite, App-Fenster und Läufer senden die Kennung; ohne Kennung lehnt der Dienst ab. Das ändert Punkt 5 des
Nachtrags „Start-Kennung“ und den offenen Punkt in Abschnitt 10 so.
**Inkrafttreten:** Grund, Code, Text und Reihenfolge stehen ab diesem Nachtrag fest. Der Dienst lehnt erst mit dem nächsten Zug ab, der die
Pflicht baut; bis dahin gilt Punkt 5 des Nachtrags „Start-Kennung“ unverändert, und ein `Starten` ohne Kennung ist ein eigener Start.

1. **Ohne Kennung kein Start.** Ein `Starten` ohne den Schlüssel `kennung` ist `Ablehnung kennung_fehlt` mit `code` `kennung_fehlt` und dem
   festen Text „Start ohne Kennung“. Nichts startet, keine Nummer wird verbraucht, der Dienst merkt sich nichts.
   alt (Nachtrag „Start-Kennung“, Punkt 5): „**Ohne Kennung** bleibt `Starten` wie bisher: jedes Ereignis ist ein eigener Start. Das bleibt so, bis
   jeder Client (Seite, App-Fenster, Werkzeuge) die Kennung sendet; die Pflicht der Kennung ist ein offener Punkt (Abschnitt 10).“
   neu: Ohne Kennung lehnt der Dienst mit `kennung_fehlt` ab. `Fortsetzen` und `Wiederbeleben` tragen weiter keine Kennung.
2. **Reihenfolge.** Zuerst die Form des Ereignisses (ein fremder Schlüssel oder kein `start`: `start_form`), dann die Form einer vorhandenen
   Kennung (`start_form`), dann ihr Fehlen (`kennung_fehlt`), dann die Liste der Kennungen (`starts_voll`) und danach die Stufen von DI12 Punkt 3.
   Ein Ereignis ohne `start` und ohne `kennung` bleibt also `start_form`.
3. **Warum ein neuer Grund und nicht `start_form`.** Jeder feste Grund hat genau einen festen Text (`text_zu` in `starten.rs`); `start_form`
   mit einem zweiten Text bräche diese Regel. Ein fehlender Schlüssel ist auch keine falsche Form, sondern ein Client, der die Pflicht nicht
   kennt; der eigene Grund macht ihn in Antwort und Protokoll sichtbar. Neuer fester Grund: `kennung_fehlt`.
4. **Abschnitt 10.** alt: „**Pflicht der Start-Kennung** (Nachtrag „Start-Kennung“, 29.11.2026): Ohne `kennung` bleibt `Starten` ein eigener
   Start je Ereignis. Ob die Kennung Pflicht wird, entscheidet das Projekt, sobald jeder Client sie sendet.“ neu: entschieden, siehe diesen Nachtrag.
5. **Absender.** Die Brücke reicht nur Starts mit Kennung weiter (Vertrag `bruecke` Abschnitt 20). Das App-Fenster sendet `kennung` neben `art`.
   Die Tests der Crates `dienst` und `lauf` senden je Start eine eigene Kennung.
6. **Referenz.** `rust/crates/bruecke/tests/aussen/referenz/dienst_ref.py` lehnt ebenso mit `kennung_fehlt` ab.
7. **Fälle** (mit dem Zug der Pflicht). Neu (eigene Datei): `di12_starten_ohne_kennung`. Ein Start ohne Kennung: `kennung_fehlt`, kein `Gestartet`, keine Sitzung;
   ein Ereignis ohne `start` und ohne Kennung: `start_form`; danach ein Start mit Kennung `s-1` (die Nummer ist unverbraucht). Geändert: die
   bestehenden Fälle mit `Starten` tragen je Start eine eigene Kennung, ihre Erwartungen bleiben gleich; in `di12_starten_kennung` und
   `di12_starten_kennung_voll` wird der Start ohne Kennung von `Gestartet` zu `kennung_fehlt` (Liste im Antrag zur Änderung bestehender Fälle).
8. **Gegenprobe** `ohne_kennung_gestartet`: Der Dienst startet ohne Kennung wie vor diesem Nachtrag. Rot werden müssen der Einheitstest
   der fehlenden Kennung und der Fall `di12_starten_ohne_kennung`.
9. **In Kraft** (Nachtrag 29.11.2026, Zug der Pflicht): Der Dienst lehnt jetzt ab; Punkt 1 gilt. Der Einheitstest heißt
   `ohne_kennung_startet_nichts` (`tests/mehrere.rs`); die Referenz hat den Mutanten `ohne_kennung_gestartet`.
   alt (Inkrafttreten oben): „Der Dienst lehnt erst mit dem nächsten Zug ab, der die Pflicht baut; bis dahin gilt Punkt 5 des Nachtrags
   „Start-Kennung“ unverändert, und ein `Starten` ohne Kennung ist ein eigener Start.“
10. **Prüfschlüssel `lauf.start_kennungen_frist_ms`** (ganze Zahl 1 bis 300 000, **nur mit `pruefmodus`**, sonst Exitcode 2): kürzt die Zeit, die
    der Dienst eine Kennung hält (Vorgabe 300 000 ms, Punkt 2 des Nachtrags „Start-Kennung“). Grund: Mit der Pflicht trägt jeder Start eine Kennung,
    und mehr als 256 Starts binnen 300 s sind `starts_voll` (fail closed). Zwei Tests brauchen mehr als 256 Starts in kurzer Zeit
    (`liste_grenze.rs` `nach_257_beendeten_fehlt_die_aelteste_und_256_bleiben_mit_code`, `mehrere.rs` `mehr_als_255_starts_in_einem_lauf`); sie
    setzen 1 ms. Gemessen ohne den Schlüssel: beide rot mit `starts_voll`. Die Referenz kennt den Schlüssel ebenso.

## Nachtrag 30.11.2026: Eigner der Startdatei (DI1a)

Grundlage: Linux ist Pilotsystem (Entscheid des Betreibers, 26.11.2026). Die Eignerprüfung der Startdatei unter Linux und macOS und die Regel für Elternordner mit Sticky-Bit (Wahl B) sind Entscheide des Orchestrators, 30.11.2026. Bisher
prüfte `startdatei::lesen` Größe, UTF-8, JSON, Tiefe und Schema, aber nicht, wer die Datei schreiben kann; DI2 prüft den Ordner des Sockets und
den Ordner von `lauf.bestand`, nicht die Startdatei. Die Startdatei bestimmt Kind, Programm von `lauf`, Einstellungen und Prüfmodus. Wer sie
schreiben kann, bestimmt, was der Dienst startet. Bisher war „die Startdatei gehört root“ nur eine Zusage des Pakets.

1. **Datei und eigener Ordner, vor dem ersten Byte.** Der Dienst macht den Pfad absolut (ein relativer Pfad hängt am aktuellen Ordner). Ein
   Bestandteil `..` ist unsicher. Er öffnet den Ordner der Datei mit `O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC` und die Datei relativ
   dazu mit `O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC`. Art, Besitzer und Modus kommen aus `fstat` beider Griffe:
   - Der Ordner ist ein Ordner, sein Besitzer ist root oder der effektive Nutzer des Dienstes, und weder Gruppe noch andere dürfen schreiben
     (`st_mode & 022` ist 0).
   - Die Datei ist eine reguläre Datei (kein Verweis, kein Ordner, keine Röhre), ihr Besitzer ist root oder der effektive Nutzer, und
     `st_mode & 022` ist 0.
   - `lstat` des Ordnerpfads nennt dasselbe Gerät und denselben Inode wie `fstat` des Griffs (wie `rechte::ordner_oeffnen`); sonst ist der
     Ordner getauscht.
   Erst danach liest der Dienst die Bytes, und zwar nur aus diesem Griff. Wer die Datei nach der Prüfung am Pfad ersetzt, ändert nicht, was
   der Dienst liest.
2. **Eltern bis `/`.** Jeder weitere Elternordner des Ordners bis `/`, mit `lstat` am wörtlichen Pfad, ist ein Ordner (kein Verweis), sein
   Besitzer ist root oder der effektive Nutzer, und `st_mode & 022` ist 0. **Sticky-Bit:** Ein Elternordner, der root gehört und das Sticky-Bit
   trägt (`/tmp`, `/var/tmp`, 1777), gilt als sicher. In einem solchen Ordner darf nur der Besitzer eines Eintrags, der Besitzer des Ordners oder
   root den Eintrag umbenennen oder entfernen (`unlink(2)`, `rename(2)`, macOS `sticky(7)`). Der Ordner darunter gehört nach dieser Regel root
   oder dem Nutzer, also kann ihn kein anderer tauschen. Ein vorab angelegter fremder Ordner scheitert am Besitzer. Ein Sticky-Ordner, der nicht
   root gehört, ist unsicher. Die Datei und ihr eigener Ordner bekommen die Ausnahme nie.
   **Warum anders als die Firmenvorgabe.** Die Firmenvorgabe (DI-E2 Punkt 1, `regelebenen` H3) verlangt Eltern von root ohne Sticky-Ausnahme,
   denn ihr Ort ist fest (`/etc`) und gehört dem Paket. Die Startdatei legt dagegen jeder Starter ab, auch Tests und Prüfclient unter `/tmp`; die
   Ausnahme ist dort so sicher wie die Regel ohne sie, und der Besitzer darf auch der Nutzer selbst sein, weil der Dienst als dieser Nutzer läuft
   (Abschnitt 4 Punkt 9).
   **Kein Rennen.** Die Eltern prüft der Dienst nach dem Öffnen. Das ist sicher, weil jeder Elternordner nach dieser Regel nur von root oder dem
   Nutzer geändert werden kann, von `/` an abwärts: Ein anderer kann keinen Bestandteil des Weges tauschen, weder vor noch nach der Prüfung.
   **2a. Prüfbau (Naht, nur mit dem Feature `pruefbau`, nie im ausgelieferten Bau).** Der Prüfbau behandelt einen Elternordner des
   Überlaufkontos wie einen von root, mit allen übrigen Bedingungen von Punkt 2 (kein `& 022` außer der Sticky-Regel, kein Verweis). Die
   Überlauf-uid liest er aus `/proc/sys/kernel/overflowuid`, keine feste Zahl; ohne die Datei gibt es keine Ausnahme. Grund: Der Prüfclient
   startet den Dienst unter Linux im eigenen Nutzer-Namensraum (`unshare -Ur`, Abschnitt 16), und dort gehören `/` und jeder Ordner eines
   Kontos außerhalb des Namensraums dieser uid. Die Datei und ihr eigener Ordner bekommen die Ausnahme nie. Im ausgelieferten Bau steht die uid
   für jedes nicht abgebildete Konto und bleibt unsicher (Einheitstest `ueberlauf_ist_im_ausgelieferten_bau_unsicher`, ohne `pruefbau`;
   Gegenprobe `naht_im_ausgelieferten_bau`: die Naht wirkt ohne `pruefbau`).
3. **Die Regel steht an einer Stelle:** `eigner::sicher` in `rust/crates/dienst/src/startdatei/eigner.rs`. Punkt 1 und Punkt 2 rufen nur sie.
4. **Prüfmodus** (wie `firmenvorgabe::Eigner::pruefmodus`, DI-E2): Mit `pruefmodus` true zählen die Eltern nicht; Datei und eigener Ordner
   zählen immer. Der Prüfmodus steht im Inhalt der Datei. Darum gilt diese Reihenfolge: Punkt 1, dann der Inhalt nach Abschnitt 3, dann Punkt 2,
   nur ohne Prüfmodus. Ein Inhalt, den Abschnitt 3 ablehnt, bleibt Exitcode 2, auch ohne Prüfmodus und mit unsicheren Eltern; dann startet nichts.
   Grenze: Wer einen Elternordner schreiben kann, kann im Prüfmodus eine andere Datei des Nutzers oder von root unterschieben. Der Prüfmodus ist
   für Prüfläufe (DI9), und eine solche Datei schreibt nur der Nutzer oder root.
5. **Exitcode 6, fail closed.** Jede Verletzung von Punkt 1 oder 2 endet den Start mit **Exitcode 6** und genau einer Zeile
   `wb-dienst: Startdatei unsicher: <Grund>` auf stderr, ohne Pfad und Inhalt. Feste Gründe: `Verweis`, `Pfad mit ..`, `Ordner ist kein Ordner`,
   `Ordner gehoert nicht root oder dem Dienst oder ist fuer andere schreibbar`, `keine regulaere Datei`,
   `Datei gehoert nicht root oder dem Dienst oder ist fuer andere schreibbar`, `Ordner getauscht`, `ein Elternordner ist nicht sicher`.
   Ein Pfad, der sich nicht öffnen lässt (fehlt, kein Recht, kein Ordner auf dem Weg, `/`), bleibt Exitcode 2 mit „Startdatei nicht lesbar“
   (Abschnitt 3); `O_NOFOLLOW` an einem Verweis (`ELOOP`) ist Exitcode 6. Es entsteht kein Socket und kein Kind.
   Abschnitt 2, alt: „Exitcodes beim Start (Reihenfolge der Prüfung: 2, dann 3, dann Kind, dann Bind)“. Neu: Reihenfolge 6 (Punkt 1), 2,
   6 (Punkt 2), 3, Kind, Bind; **6** heißt: Startdatei unsicher (DI1a).
6. **Windows:** dieselben Punkte mit Zugriffslisten statt Modi, Nachtrag 10.12.2026 „Eigner der Startdatei unter Windows“. alt:
   „unverändert. Die Datei wird wie bisher gelesen; das Gegenstück (DACL der Datei und ihrer Ordner) gehört zum Planpunkt
   „lauf unter Windows“.“
7. **Absender.** Das Paket schreibt `/etc/werkbank/kern.json` mit root:root 0644 in `/etc/werkbank` (root 0755); das erfüllt die Regel.
   Tests, Prüfclient des Dienstes und Prüfclient der Brücke legen die Datei mit 0600 in einen eigenen Ordner mit 0700 und lösen ihre Basis mit
   `realpath` auf, denn am Mac ist `/tmp` ein Verweis auf `/private/tmp`. Bestehende Fälle und ihre Erwartungen bleiben Byte für Byte gleich.
8. **Prüfung.** Ein Fall kann keine Datei eines anderen Kontos anlegen. Darum prüft der Bau die Regel mit Einheitstests
   (`startdatei::eigner::tests`, `startdatei::tests::eltern_zaehlen_nur_ohne_pruefmodus`): fremde Datei, fremder eigener Ordner (auch als
   gespielte andere euid an einer echten Datei), Datei mit 0620, 0602, 0664, 0666, eigener Ordner mit 0770, 0707, 0777, 1777, Elternordner mit
   0777 ohne Sticky, Elternordner der euid mit 0770 oder 0707, Sticky-Ordner der euid, Sticky-Ordner von root (sicher), Verweis als Datei, als
   Ordner und als Elternordner, Tausch der Datei nach der Prüfung, Tausch des Ordners, Prüfmodus ohne und mit unsicheren Eltern.
   **Fälle** (neue Dateien; die bestehenden Fälle und ihre Erwartungen bleiben Byte für Byte gleich): `di1a_start_schreibbar` (Datei 0664) und
   `di1a_start_ordner_offen` (Ordner der Datei 0770), je mit Prüfmodus: Exitcode 6, eine Zeile auf stderr, kein Socket. **Prüfmittel:** Der
   Prüfclient schreibt die Startdatei mit 0600 und kennt die Fall-Felder `start_modus` und `start_ordner_modus` (Oktaltext): Modus der
   Startdatei und ihres Ordners `<base>`. Ob die beiden Fälle unter Windows nicht anwendbar sind (Abschnitt 21d Punkt 3), entscheidet das Projekt.
9. **Gegenproben** (Mutanten des Baus, je einzeln): `fremde_startdatei_gelesen` (der Besitzer der Datei zählt nicht),
   `schreibbar_fuer_andere_gelesen` (`& 022` der Datei zählt nicht), `eltern_nicht_geprueft` (Punkt 2 entfällt), dazu zum Sticky-Bit
   `eltern_gruppe_andere` (ein Elternordner darf für Gruppe und andere schreibbar sein), `ordner_fremd` (der Besitzer des eigenen Ordners zählt
   nicht) und `sticky_jeder_besitzer` (die Ausnahme gilt für jeden Besitzer). Gemessen am 30.11.2026 unter macOS, je eigener Bau, Einheitstests
   von `startdatei`: alle sechs rot. `fremde_startdatei_gelesen`: `fremde_startdatei_und_fremder_ordner_sind_unsicher` und
   `die_regel_an_einer_stelle`. `schreibbar_fuer_andere_gelesen`: `schreibbar_fuer_gruppe_oder_andere_ist_unsicher` („file 620“, 0 statt 6),
   `die_regel_an_einer_stelle`, `eltern_zaehlen_nur_ohne_pruefmodus`. `eltern_nicht_geprueft`: `eltern_zaehlen_nur_ohne_pruefmodus` (Start ohne
   Prüfmodus unter einem Elternordner 0777 angenommen). `eltern_gruppe_andere`: `die_regel_an_einer_stelle` (Elternordner der euid mit 0770),
   `eltern_zaehlen_mit_der_sticky_regel`, `eltern_zaehlen_nur_ohne_pruefmodus`. `ordner_fremd`: `fremde_startdatei_und_fremder_ordner_sind_unsicher`
   („foreign own folder“), `die_regel_an_einer_stelle`. `sticky_jeder_besitzer`: `eltern_zaehlen_mit_der_sticky_regel` („parent 1777“),
   `die_regel_an_einer_stelle`.

## Nachtrag 30.11.2026: Namen der lokalen Messung in der `Startwahl`

Grundlage: Vertrag 2 (`rust/spec/einstellungen/README.md`, Abschnitt „Lokale Route ohne Modell“, Stufe 18) erlaubt in Fassung 2 eine lokale
Route mit `ziel` ohne `modell`; Vertrag 1 (`rust/spec/start/README.md`, Schritt 4a und Abschnitt „Lokale Route ohne Modell“) nimmt dann das
Modell des Starts. Ohne `--worker` prüft „Lauf starten“ dieses Modell nicht gegen die Messung. Die Prüfung im Dienst ist darum die einzige
Stelle; sie ist Pflicht und fail closed. Dieser Nachtrag ändert Punkt 3 des Nachtrags „Kein Modell mit `auto` als Glied und wählbare Modelle
in der `Startwahl` (29.11.2026)“ und Punkt 3a des Nachtrags „Modellwahl beim Start (28.11.2026)“ an den unten genannten Stellen; sonst gilt
alles unverändert. Die Regeln stehen in `rust/crates/dienst/src/namen.rs` (Speicher und Fällige), `src/rueckfall.rs`
(`modelle_der_route`, `entscheiden`, `ohne_messung_gesperrt`) und in deren Anbindung (`dienst.rs`: `startwahl_pruefen`, `namen_da`; die Post
`Botschaft::Namen` in `weck.rs`; `messung.rs`: `messung_da`).

Eine **offene lokale Route** ist eine Route der Art `lokal` mit `ziel` und ohne `modell`. Ein **Paar** ist eine offene lokale Route mit
einem der Harnesses `pi` oder `opencode`.

1. **Quelle.** Für jedes Paar misst der Dienst das Ziel der Route mit `modellwahl::liste_fuer`, dieselbe Messung wie beim Start
   (`GET <ziel>/models`, Namen aus `data[].id`, danach `GET /api/tags` am selben Host und Port, je Schritt 2 s; ohne Schlüssel der Route).
   Er misst in einem eigenen Faden wie im Nachtrag „Messung im eigenen Faden (29.11.2026)“; das Ergebnis kommt als `Botschaft::Namen` über
   den Wecksocket. Er misst nur mit dem Schlüssel `lauf.modellwahl` und nur, solange mindestens ein Betrachter verbunden ist, und zwar beim
   Neubau der `Startwahl` (höchstens alle 2 s, `STARTWAHL_TAKT`). Je Paar läuft höchstens eine Messung zugleich. Eine neue Messung
   eines Paars beginnt frühestens 10 s nach dem Ende seiner letzten (`NAMEN_PAUSE`). Höchstens 8 solcher Messungen laufen zugleich
   (`NAMEN_MESSUNGEN_MAX`); ein Paar darüber wartet auf den nächsten Neubau. Diese Messungen zählen nicht zu den 8 Messungen der Starts.
   Lässt sich kein Faden anlegen, gilt die Messung als beendet, ohne Ergebnis. Der Neubau selbst fragt nie einen Server.
2. **Namen.** Das Feld `modelle` einer offenen lokalen Route trägt je Harness `pi` und `opencode` einen Eintrag
   `{"harness": <name>, "namen": [<modell>…]}`, in der Reihenfolge der Harness-Tabelle (`pi`, dann `opencode`). `namen` sind die Einträge
   der letzten fertigen Messung des Paars, die jetzt wählbar sind (`modellwahl::lage` gleich Lage 5, ohne Effort), in der Reihenfolge von
   `data`. Die Grenzen sind die des Lesers (Vertrag `modellwahl`, Abschnitt 3): höchstens 200 Einträge, je Name 1 bis 128 Bytes aus
   `[A-Za-z0-9._:/@+-]` ohne Token-Präfix, Doppelte verworfen. Ein Name mit `auto` als eigenem Glied (`modellwahl::fuehrt_auto`) steht nie
   dort, und nur Einträge mit `verfuegbar` `ja` zählen.
3. **Fail closed.** `namen` ist leer ohne fertige Messung, bei einem nicht erreichbaren Server, bei 401 oder 403, bei einer ungültigen
   Antwort, bei einer leeren Liste, ohne wählbaren Eintrag und bei einer Messung, die mehr als 24 h zurückliegt (Lage 1). Die Seite zeigt
   dann „kein Modell“ und sendet keinen Start. Nie steht dort `auto`, nie `null`.
4. **Änderung.** Jede fertige Messung ersetzt die Liste ihres Paars ganz, wenn sie nicht früher begann als die gespeicherte. Das gilt auch
   für die Messung eines Starts (Punkt 5). Eine Messung, deren Ziel nicht mehr das Ziel der Route ist, zählt nicht; eine Route, die in den
   Einstellungen fehlt oder ein Modell bekommen hat, verliert ihre Messungen beim nächsten Neubau. Die `Startwahl` geht wie bisher nur bei
   Änderung hinaus; nach einer fertigen Messung baut die Schleife sie sofort neu.
5. **Start.** Ein Start ohne Merkmal Worker von `pi` oder `opencode` auf einer offenen lokalen Route nimmt nur ein Modell, das in der
   Messung dieses Starts wählbar ist (Nachtrag „Messung im eigenen Faden“: der Start misst selbst, er nimmt nicht die Liste der
   `Startwahl`). Die Lagen folgen `modellwahl::lage` mit dem weitergegebenen Effort:
   - Lage 5: Der Start bleibt, wie er kam.
   - Lage 4 (das Modell steht in der Liste, nur der Effort passt nicht): Weg (a), das Modell des Starts ohne Effort.
   - Lagen 1 bis 3: nur Weg (b), die Wahl der Werkbank aus dieser Messung (Punkt 3a.2 des Nachtrags „Modellwahl beim Start“). Ein Name,
     der nicht in der Liste steht, kommt so nie in die Startdatei.
   - Sonst endet der Start mit `{"grund": <Hinweis der Lage>, "code": "modellwahl.kein_waehlbares_modell", "text": "kein waehlbares
     Modell"}`, ohne Startdatei, ohne Ordner und ohne Kennung.
   Die fertige Messung des Starts ersetzt danach die Liste des Paars nach Punkt 4. Die Prüfung liegt im Dienst, nicht nur in der Seite.
   **Hinweis an den Menschen.** Nach Weg (a) oder (b) trägt der Eintrag der Sitzung in der `Sitzungsliste` das Feld `modellwahl` wie beim
   Rückfall von `copilot` (Punkt 5 des Nachtrags „Modellwahl beim Start“), nach Weg (b) mit `"wahl": "werkbank"`, etwa
   `{"hinweis": "modellwahl.modell_nicht_waehlbar", "weg": "ohne_effort", "wahl": "werkbank"}` für einen fremden Namen. Die Seite zeigt
   daraus an der Sitzung „Modell von der Werkbank gewählt“ und auf Anfrage den Grund (Vertrag `seite`, Nachtrag vom 29.11.2026); die
   Zeile der Sitzung nennt das Modell, das läuft. Ein Start mit einem Namen der Liste in Lage 5 hat kein Feld.
   **Worker.** Ein Start mit Merkmal Worker bekommt keinen Rückfall, auch nicht auf einer offenen lokalen Route (Entscheid des Betreibers
   vom 28.11.2026: Der Start eines Workers ohne wählbares Modell scheitert, und sein Orchestrator erhält den Fehler). Seine Startdatei behält den
   Namen, er bekommt kein Feld `modellwahl`, und sein Kind bekommt `--worker`. „Lauf starten“ misst dann in Schritt 4b das Ziel und endet
   bei einem Namen außerhalb der Liste mit Exitcode 69 `lauf.modell_nicht_waehlbar`, vor jeder Marke (Vertrag 1, Schritt 4b).
   alt (Punkt 3a, „Folge“): „`pi` und `opencode` nehmen immer Weg (a).“ Das gilt jetzt nur für eine Route mit Modell.
6. **Ohne `lauf.modellwahl`.** Ohne den Schlüssel gibt es keine Messung und keine Prüfung. Ein Start ohne Merkmal Worker von `pi` oder
   `opencode` auf einer offenen lokalen Route endet darum sofort mit `{"grund": "modellwahl.nicht_geprueft", "code":
   "modellwahl.kein_waehlbares_modell", "text": "kein waehlbares Modell"}`, vor der Prüfung von Vertrag 1, ohne Startdatei
   (`ohne_messung_gesperrt`). Festlegung dieses Baus. Grund: Sonst ließe der Modellweg jedes Modell durch. Ein Worker bleibt, wie er kam;
   „Lauf starten“ prüft ihn in Schritt 4b. Ohne den Schlüssel trägt keine Route das Feld `modelle`.
   alt (Punkt 3a): „Ohne den Schlüssel bleibt jeder Start, wie er kam (alter Stand)“; das gilt jetzt nicht für eine offene lokale Route.
7. **Unverändert.** Eine Route mit Modell bleibt, wie sie ist: kein Feld, keine Messung, Weg (a) wie bisher. Eine offene lokale Route gab es
   vor dem 30.11.2026 nicht (Stufe 18 `einst.ziel_art`); kein bestehender Fall und keine bestehende Erwartung ändert sich. Die Seite
   braucht keine Änderung: `modell_fuellen` liest jeden Harness aus `modelle`.
   alt (Nachtrag 29.11.2026, Punkt 3): „Einen lokalen Server fragt die `Startwahl` nie: `pi` und `opencode` haben an jeder lokalen Route der
   Fassung 2 ein festes Modell.“ Neu: Nur der Faden von Punkt 1 fragt den Server, der Neubau nie.
8. **Gegenproben.** Jede macht den genannten Test rot; die gemessenen roten Zeilen stehen im Ergebnis des Baus.

| Gegenprobe | Punkt | Mutant | Test |
|---|---|---|---|
| `fremdes_modell_angenommen` | 5 | `pi` nimmt auf einer offenen lokalen Route in jeder Lage Weg (a); ein fremder Name startet | `tests/lokale_namen.rs`, `ein_start_nimmt_nur_ein_gemessenes_modell` |
| `ohne_messung_namen` | 1, 3 | der Neubau misst selbst; Namen stehen vor der ersten fertigen Messung in der `Startwahl` | `tests/lokale_namen.rs`, `die_startwahl_traegt_die_gemessenen_namen` |
| `auto_zurueck` | 3 | eine offene lokale Route ohne Liste bekommt `auto` | Fall `di12_startwahl_lokal_ohne_messung`, `tests/lokale_namen.rs`, `die_startwahl_traegt_die_gemessenen_namen` |
| `worker_mit_ersatz` | 5 | ein Worker bekommt den Rückfall; ein fremder Name wird ersetzt | `tests/lokale_namen.rs`, `ein_worker_mit_fremdem_namen_bekommt_keinen_ersatz` |

9. **Prüfmittel.** `rust/crates/dienst/tests/lokale_namen.rs`: ein eigener `TcpListener` auf 127.0.0.1, Port 0, in OpenAI-Form
   (`GET /v1/models` mit `data[].id`, `GET /api/tags` 404), der erst nach 1 s antwortet. `die_startwahl_traegt_die_gemessenen_namen`: die
   erste `Startwahl` mit leeren `namen`, dann die gemessenen Namen ohne `auto`-Glied, dann eine geänderte Liste des Servers ohne Start.
   `ein_start_nimmt_nur_ein_gemessenes_modell`: ein Name der Liste startet, wie er kam; ein fremder Name bekommt die Wahl der Werkbank;
   ohne wählbaren Eintrag endet der Start mit `modellwahl.kein_waehlbares_modell`; dazu das Feld `modellwahl` der `Sitzungsliste` je Fall.
   `ein_worker_mit_fremdem_namen_bekommt_keinen_ersatz`: der Worker von Punkt 5; Schritt 4b selbst prüft
   `crates/lauf/src/ablauf/tests.rs`, `step_4b_checks_the_model_of_the_start_at_a_route_without_a_model`. `ohne_modellwahl_kein_start`: Punkt 6. Einheitstests in
   `namen.rs`. Fälle (neue Dateien): `di12_startwahl_lokal_ohne_messung` (Ziel ohne Server, `namen` leer) und
   `di12_starten_lokal_ohne_messung` (ein Start von `pi` auf dieser Route endet mit `modellwahl.kein_waehlbares_modell`).

## Nachtrag 03.12.2026: Arbeitskopie nach E4 (Entscheide des Orchestrators, 03.12.2026)

Grundlage: Vertrag 2 (`rust/spec/einstellungen/README.md`, Abschnitt „Fassung 2: Block `effort`“, Punkt „Wer den Block schreibt“, und
OPEN 11 und 12), `rust/spec/regelebenen/README.md` Abschnitte 15.12.6 und 15.14 (der Lader, eine reine Funktion) und Entscheid E4. Wo
dieser Nachtrag nichts sagt, gilt der Vertrag unverändert.

1. **Wann.** Genau einmal beim Start des Dienstes, direkt nach dem Laden der Ebenen mit der geprüften Firmenvorgabe. Der Dienst
   schreibt die Datei nicht vor einem `Starten` neu. Grund: Die Werte der Ebene `firma` ändern sich nur mit `sudo` und einem Neustart
   des Dienstes.
2. **Ohne Ziel.** Nennt die Startdatei kein `lauf.einstellungen`, schreibt der Dienst nichts, und es gibt keinen Fehler.
2a. **Fassung 1.** Trägt die Datei die Fassung 1 (der Lader meldet `ebenen.datei_fassung`), schreibt der Dienst nichts, und es gibt
   keinen Fehler; das Feld des Zustands fehlt. Grund: Fassung 1 trägt kein Feld, das der Lader verengt: keinen Block `effort`, kein
   `harness`, keine `netzziele` und damit kein Ziel der Telemetrie. Ohne diese Felder ist nichts wählbar, was die Ebene `firma`
   verengen könnte. Der Leser von Vertrag 2 lehnt eine Datei der Fassung 1 mit einem dieser Felder schon beim Lesen ab (Code
   `einst.schluessel_unbekannt`). Die übrigen Codes des Laders sind Fehler nach Punkt 6 (Punkt 7).
2b. **Ungültige Datei.** Lehnt der Leser von Vertrag 2 die Datei ab (der Lader meldet `ebenen.datei_ungueltig`), schreibt der Dienst
   nichts, und es gibt keinen Fehler des Dienstes; das Feld des Zustands fehlt. Es gilt DI12 unverändert: Jedes `Starten` mit dieser
   Datei endet mit `einst_unlesbar`, und nach einer gültigen Datei läuft der nächste Start. Grund: Eine ungültige Datei startet ohnehin
   nichts. Eine spätere gültige Datei hat der Lader nicht verengt; sie fängt wie jede spätere Änderung der Vergleich vor dem Anwenden,
   sobald er gebaut ist (Punkt 8, Entscheid E5). Das gilt auch für eine Datei der Fassung 1 mit einem Feld der Fassung 2 (Punkt 2a).
2c. **Fehlende Datei.** Fehlt die Datei unter `lauf.einstellungen` oder ein Ordner auf ihrem Weg (`ENOENT`), schreibt der Dienst
   nichts, und es gibt keinen Fehler des Dienstes; das Feld des Zustands fehlt. Es gilt DI12 unverändert: Jedes `Starten` endet mit
   `einst_unlesbar`, und sobald eine gültige Datei da ist, läuft der nächste Start. Grund wie in Punkt 2b: Eine fehlende Datei startet
   nichts, und eine später angelegte Datei ist eine spätere Änderung nach Punkt 8. Jede andere Lage am Pfad sperrt weiter als
   `ebenen.datei_unsicher` (Punkt 4): keine reguläre Datei, ein Verweis und jeder andere Fehler beim Öffnen als `ENOENT`.
   **Nur unter Windows (Entscheid des Orchestrators, 16.12.2026).** Nach einer frischen Installation legt niemand die Datei an, und jeder
   Start endete mit `einst_unlesbar`. Darum gilt unter Windows für eine fehlende Datei:
   - Fehlt die Datei im gehaltenen Ordner (`STATUS_OBJECT_NAME_NOT_FOUND` oder `STATUS_OBJECT_PATH_NOT_FOUND` beim Öffnen relativ zum
     Ordner, Nachtrag 09.12.2026 Punkt 3), legt der Dienst sie beim Start einmal an, als die Person. Fehlt der Ordner selbst, bleibt es
     bei diesem Punkt 2c ohne Anlage.
   - Der Inhalt ist `vorgabe.json` aus dem Laufordner der Person (`<ProgramData>\agent-workbench\lauf\<SID>\vorgabe.json`,
     `<ProgramData>` aus `winsys::programmdaten`, `<SID>` aus `TokenUser` des eigenen Tokens), byte-gleich, höchstens 65 536 Byte.
   - Gelesen wird `vorgabe.json` mit `winsys::verwaltet_oeffnen` (Art Datei, Leser die Person): kein Reparse-Punkt auf dem Weg, Besitzer
     die Administratoren oder `SYSTEM`, die Person liest nur, geprüft am Griff. Scheitert das Lesen, ist die Datei länger oder fehlt
     `vorgabe.json`, legt der Dienst nichts an. Der Code ist dann `ebenen.vorgabe_unlesbar` (Text „Vorgabe der Einstellungen nicht
     lesbar“), und nach Punkt 6 startet nichts.
   - Angelegt wird mit `datei_anlegen_eigen` (`src/sys/windows.rs`): `CREATE_NEW`, ohne einem Reparse-Punkt zu folgen; Besitzer die
     Person; eine geschützte Liste nur mit der Person, ohne `SYSTEM`. Der Dienst überschreibt nie. Grund für die Liste ohne `SYSTEM`: Die
     Prüfung einer Datei (`datei_liste_gut`, Nachtrag 09.12.2026 Punkt 3) lässt nur die eigene SID als erlaubenden Eintrag zu; eine Datei
     mit `SYSTEM` lehnte derselbe Dienst danach mit `ebenen.datei_unsicher` ab (in der VM gemessen). alt: „Die neue Datei gehört der Person
     und hat eine geschützte Liste (Person, SYSTEM).“
   - Jede andere Lage am Pfad bleibt `ebenen.datei_unsicher` wie bisher: ein Reparse-Punkt (auch ein toter Link), ein Ordner, ein
     anderer Fehler. Ein Eintrag, der zwischen Prüfen und Anlegen entsteht, lässt das Anlegen scheitern und ist ebenso
     `ebenen.datei_unsicher`.
   - Danach liest und prüft der Dienst die Datei wie bei jedem Start (Nachtrag 09.12.2026 Punkt 3). Die angelegte Datei gilt als spätere
     Änderung nach Punkt 8 und wird wie jede Datei mit der Ebene `firma` verengt (Punkt 5).
   - Der Dienst schreibt eine Protokollzeile `wb-dienst: einstellungen_angelegt` nach stderr, ohne Pfad und ohne Inhalt. Die Zeile
     schreibt `einstellungen_angelegt_melden` außerhalb des Moduls `arbeitskopie`; dessen Quelltext bleibt ohne Schreiben nach stderr
     (Fall W-T25, Nachtrag 09.12.2026 Punkt 5).
   - Fälle (Windows, VM): `sys::windows::arbeitskopie::einstellungen_tests` mit
     `eine_fehlende_datei_wird_angelegt_und_besteht_die_eigene_pruefung`, `eine_vorhandene_datei_bleibt_byte_gleich`,
     `eine_vorgabe_mit_falschem_besitzer_legt_nichts_an`, `ein_reparse_punkt_am_ziel_legt_nichts_an`,
     `eine_vorgabe_der_administratoren_wird_gelesen` (braucht ein erhöhtes Token für `/setowner`) und
     `die_zeile_nennt_weder_pfad_noch_inhalt`.
   **Route `lokal` nachziehen, nur unter Windows (Entscheid des Orchestrators, 16.12.2026).** Setzt die IT die Route `lokal` in
   `vorgabe.json` neu, trägt die Arbeitskopie noch das alte Ziel, und jeder Start endete mit `lauf.vorgabe_route_abweichend`. Darum gilt
   unter Windows, am selben Ort wie die Anlage und vor jedem Start von `lauf`:
   - Besteht die vorhandene Datei die Prüfung jedes Starts (Besitzer die Person, `datei_liste_gut`, kein Reparse-Punkt; Nachtrag 09.12.2026
     Punkt 3), liest der Dienst `vorgabe.json` wie oben (höchstens 65 536 Byte). Ist sie nicht lesbar, ändert er hier nichts; die Prüfung
     von `lauf` beim Start bleibt wie heute. Scheitert die Prüfung der Datei, schreibt er nichts, und es bleibt bei `ebenen.datei_unsicher`.
   - Weichen `ziel` oder `modell` der Route `lokal` von der Vorgabe ab, ersetzt er nur diese zwei Werte durch die der Vorgabe (`modell`
     nur, wenn die Vorgabe eines festlegt). Die Bytes sind RFC 8785 mit Zeilenvorschub, wie der Lader der Arbeitskopie sie schreibt; eine
     Datei des Laders behält damit jedes andere Byte, jede andere Datei bleibt semantisch gleich.
   - Er schreibt nur, wenn das Ergebnis `einstellungen::lesen` (Vertrag 2) mit derselben Fassung besteht und jede Route danach mit ihrer
     Route der Vorgabe in Art, Klasse, Rang, Ziel und Modell übereinstimmt (der Teil `lauf.vorgabe_route_fremd` und
     `lauf.vorgabe_route_abweichend` der Schnittregel von `lauf`). Eine Abweichung in einer anderen Route zieht er nie nach; dann schreibt
     er nichts, und `lauf` lehnt wie heute mit `lauf.vorgabe_route_abweichend` ab. Fehlt die Route `lokal` in der Vorgabe oder in der
     Datei, ändert er nichts.
   - Er schreibt nie über die Datei hinweg: Daneben entsteht eine neue Datei mit `FILE_CREATE` relativ zum gehaltenen Ordner, Besitzer die
     Person, geschützte Liste nur der Person von der Anlage an; dann ersetzt sie die alte atomar mit `FileRenameInformationEx`
     (POSIX-Semantik, Ersetzen) relativ zum gehaltenen Ordner. Das ist derselbe Weg wie das Schreiben der Arbeitskopie (Nachtrag 09.12.2026
     Punkt 4). Abweichung vom Auftrag, der `datei_anlegen_eigen` und `MoveFileExW` oder `ReplaceFileW` nannte: Beide gehen über Pfade;
     der Weg über den gehaltenen Ordner schließt einen Tausch des Ordners zwischen Prüfen und Ersetzen aus, und die Liste ist dieselbe.
     Scheitert ein Schritt, bleibt die alte Datei, und der Code ist `ebenen.datei_schreiben`.
   - Danach verengt der Lader die Datei wie jede Datei mit der Ebene `firma` (Punkt 5). Eine Protokollzeile
     `wb-dienst: einstellungen_route_nachgezogen` geht nach stderr, ohne Werte und ohne Pfad (geschrieben außerhalb des Moduls
     `arbeitskopie` wie die Zeile oben).
   - Fälle (Windows, VM): `sys::windows::arbeitskopie::einstellungen_tests` mit
     `eine_abweichende_route_lokal_wird_nachgezogen_und_der_rest_bleibt`, `eine_gleiche_route_lokal_laesst_die_datei_unberuehrt`,
     `eine_abweichung_in_einer_anderen_route_schreibt_nichts`, `eine_fremde_liste_der_alten_datei_schreibt_nichts` und
     `ohne_route_lokal_in_der_vorgabe_aendert_sich_nichts`, je mit Gegenprobe.
   **Datenordner der Person, nur unter Windows (Entscheid des Orchestrators, 16.12.2026).** Nach einer frischen Installation fehlen
   die Datenordner, und `werkbank-lauf` endete mit 78 `lauf.ordner_marke_kaputt`. Darum gilt unter Windows, beim Start des Dienstes
   vor der Einstellungsdatei:
   - Der Dienst liest `lauf.json` aus dem Laufordner der Person (`<ProgramData>\agent-workbench\lauf\<SID>\lauf.json`) wie
     `vorgabe.json` (`verwaltet_lesen`, höchstens 65 536 Byte). Ist sie nicht lesbar oder fehlt einer der Schlüssel, legt er nichts an;
     `lauf` lehnt dann wie heute mit 78 ab.
   - Fehlen sie, legt er als die Person an: `vault`, `zustand`, `laufzeit`, `sitzungen`, `gespraeche` und `heim`, vorher ihren
     gemeinsamen Elternordner `<Profil>\AppData\Local\agent-workbench` (`winsys::profilordner`), wenn einer der sechs direkt darunter
     liegt.
   - Er legt nur bei `NotFound` an (ohne einem Verweis zu folgen). Einen vorhandenen Ordner ändert er nie, auch nicht bei anderer Liste;
     dann lehnt sein Leser ab (fail closed). Jede andere Lage am Pfad, etwa ein Reparse-Punkt, eine Datei oder ein Ordner, der sich nicht
     anlegen lässt, ist kein Start: Code `ebenen.datenordner_unsicher`, Text „Datenordner der Person nicht anlegbar“ (Punkt 6, jedes
     `Starten` abgelehnt). Ordner vor diesem bleiben angelegt.
   - Die Liste jedes Ordners ist die, die sein Leser verlangt. Zuordnung (Funktionen statt Zeilen, denn Zeilen wandern):

     | Ordner | Leser | Form | Datei |
     |---|---|---|---|
     | `zustand` | `OrdnerSystem::ablage` mit `winsys::eigen_oeffnen(.., Art::Ordner, true)` | `eigen_anlegen(.., Art::Ordner)` | `lauf/src/sys/windows.rs` |
     | `gespraeche` | `GespraechSystem::gespraech_ordner` mit `winsys::eigen_oeffnen(.., Art::Ordner, true)` (über `gespraech_win::pruefen`, `zurueck`) | `eigen_anlegen(.., Art::Ordner)` | `lauf/src/sys/windows.rs`, `lauf/src/gespraech_win.rs` |
     | `sitzungen` | `SitzungSystem::sitzungsordner_namen` (`eintraege`, `std::fs::read_dir` als die Person, aus `verwaiste_raeumen`); die Sitzungsordner darin legt `harnessordner_anlegen` selbst an | `eigen_anlegen(.., Art::Ordner)` | `lauf/src/sys/windows.rs`, `lauf/src/ablauf_win/sitzung.rs` |
     | `vault` | kein Öffnen in `lauf` unter Windows; der Pfad geht als Text an den Suchprozess (`ablauf_win::hilfe::starten`), der außerhalb des Einschlusses als die Person läuft | `eigen_anlegen(.., Art::Ordner)` | `lauf/src/ablauf_win/hilfe.rs` |
     | `laufzeit` | kein Leser unter Windows gefunden (der lokale Weg ist dort eine Pipe) | `eigen_anlegen(.., Art::Ordner)` | – |
     | `heim` | kein Leser in `ablauf_win` gefunden | `eigen_anlegen(.., Art::Ordner)` | – |
     | Elternordner `agent-workbench` | die Sperre der Datenordner `datenordner::datenordner` (`winsys::global_ordner_oeffnen`, nur der Endpfad) | `eigen_anlegen(.., Art::Ordner)` | `lauf/src/datenordner.rs` |

     `eigen_anlegen` mit `Art::Ordner` schreibt die Person als Besitzer und eine geschützte Liste nur mit der Person, `(OI)(CI)`, die
     einzige Liste, die `winsys::eigen_oeffnen` annimmt. `_mit_leser`, `_mit_unterordnern` und `_mit_schreiber` geben einem
     AppContainer Rechte; kein Datenordner wird von einem AppContainer geöffnet (die Rechte darin setzt `lauf` an den Unterordnern je
     Sitzung). Kommt ein Ordner mit einem anderen Leser hinzu, gehört er in diese Tabelle.
   - Eine Protokollzeile `wb-dienst: datenordner_angelegt` geht nach stderr, wenn mindestens ein Ordner angelegt wurde, ohne Pfade.
   - Den Code 78 von `lauf` für einen fehlenden Ordner ändert dieser Absatz nicht.
   - Fälle (Windows, VM): `sys::windows::datenordner_tests` mit `die_pfade_kommen_aus_den_sechs_schluesseln_von_lauf_json`,
     `jeder_neue_ordner_besteht_die_pruefung_seines_lesers` (je Ordner `winsys::eigen_oeffnen`, Besitzer, ein Eintrag),
     `ein_vorhandener_ordner_mit_fremder_liste_bleibt_unberuehrt`, `ein_reparse_punkt_am_pfad_legt_nichts_an`,
     `eine_datei_am_pfad_legt_nichts_an`, `der_elternordner_nur_wenn_ein_ordner_direkt_darunter_liegt`, `die_zeile_nennt_keine_pfade`.
   Unter Linux legt postinst die Datenordner an; dort bleibt alles gleich.
   Unter Linux und macOS bleibt dieser Punkt 2c unverändert.
3. **Ohne Werte der Firma.** Fehlt `lauf.firmenvorgabe`, oder lädt der Dienst die Firmenvorgabe nicht (etwa wegen falscher Rechte,
   Vertrag 2), ruft der Dienst den Lader mit dem Stand ohne Werte der Ebene `firma`.
   Er verengt also alles: kein Block `effort`, die leere Liste ohne Rückfrage, kein Ziel der Telemetrie. Die Datei wird geschrieben
   (fail closed). Die bestehende Meldung zur Firmenvorgabe bleibt, wie sie ist; die Arbeitskopie verdeckt sie nicht.
3a. **Werte ohne Stelle.** Die Werte im Feld `werte` einer geprüften Firmenvorgabe stehen in `stand.werte.firma`, auch wenn die
   Startdatei kein `lauf.stelle` nennt. Ohne `lauf.stelle` bleiben nur `admins` und `leseklassen` leer, weil sie die Zuordnung zum
   Pseudonym brauchen (`regelebenen` Abschnitt 15.12.6). Ein ungültiger Wert in `werte` ist auch ohne `lauf.stelle`
   `firmenvorgabe.ladefehler`, wie mit Stelle; dann stehen keine Werte der Firma im Stand, und es gilt Punkt 3. Das ist strenger als
   vorher (fail closed). alt: Der Stand blieb ohne `lauf.stelle` leer, auch mit gültiger Firmenvorgabe; ein ungültiger Wert in `werte`
   änderte ohne `lauf.stelle` den Code nicht.
4. **Prüfen vor dem Lesen**, über Deskriptoren:
   - Der Ordner der Datei ist kein Verweis und ist für Gruppe und andere nicht beschreibbar.
   - Die Datei ist eine reguläre Datei, kein Verweis, sie gehört der Kennung des Dienstes und hat genau den Modus 0600.
   - Jede Verletzung ist `ebenen.datei_unsicher`, auch ein Pfad, der auf keine reguläre Datei führt (Ordner, FIFO, Gerät), und jeder
     andere Fehler beim Öffnen als `ENOENT` (etwa `EACCES`). Nur `ENOENT` an der Datei oder einem Ordner des Pfads gilt als fehlend
     (Punkt 2c).
5. **Schreiben.**
   - Der Dienst liest die Bytes und ruft `regelebenen::einstellungsdatei::schreiben(bytes, stand, wer)`; `wer` ist das Pseudonym der
     Person seiner Datei oder `None` (nächster Unterpunkt). alt: „`schreiben(bytes, stand, None)`“. alt: „`schreiben(bytes,
     stand)`“.
   - Fassung 3 (seit dem Bau des Felds `herabstufen`, `regelebenen` 15.14, OPEN 17): Der Lader schreibt in eine Datei der Fassung 3
     immer das Feld `herabstufen`. Eine Datei der Fassung 2 bleibt ohne das Feld und wird nicht gehoben, auch mit einer Person.
     alt: „Der Dienst kennt beim Start kein Pseudonym seiner Person und gibt darum keine Person mit (`None`); das Feld ist dann
     `{"an": false}` (fail closed), auch wenn die Firma Herabstufen einschaltet. Woher der Dienst die Person seiner Datei nimmt, ist
     offen (Entscheid beim Orchestrator).“
   - **Person der Datei (Entscheid des Orchestrators, 04.12.2026 (Option A)).** Der Dienst nimmt das Pseudonym aus seinem eigenen
     Betriebssystemkonto: das Konto des laufenden Prozesses (`arbeitskopie::eigenes_konto`), dann `firmenvorgabe::kennung_von`,
     dann das Pseudonym über die Stelle (`person.pseudonym`, dort `stelle::huelle::personen::pseudonym`). Das ist derselbe Weg wie
     für die Konten der Firmenvorgabe (DI-L11 Punkt 4); eine zweite Zuordnung gibt es nicht. Hat der Start das Konto schon
     zugeordnet (ein Konto der Firmenvorgabe), nimmt der Dienst dieses Pseudonym und fragt die Stelle nicht noch einmal. Grund: Der
     Fall `ein_admin_aendert_eine_frist_und_leseklassen_jeder_betrachter_sieht_es` (`tests/aufsicht.rs`) zählt die Fragen an die
     Stelle; eine zweite Frage für dasselbe Konto änderte diese Zahl ohne neuen Befund. Der Dienst nimmt die Person nie aus
     einer Datei, einem Schlüssel der Startdatei oder einer Umgebungsvariable. Einen Schlüssel `lauf.person` (Option B) gibt es
     nicht: Ein selbst gesetzter Schlüssel könnte eine fremde Person nennen.
     - Ohne geladene Firmenvorgabe (kein Tor: kein `lauf.firmenvorgabe` oder eine Firmenvorgabe mit Code), ohne `lauf.stelle` oder
       ohne Zuordnung für das Konto ist `wer` `None`. Das Feld ist dann `{"an": false}` (fail closed), ohne Fehler und ohne Zeile.
     - Mit Person gilt der Wert der Person nach `aus_strenger` (`regelebenen` 15.14). Konto mit Zuordnung und Firma an: der Wert der
       Person, ohne eigenen Wert also `{"an": true}`. Konto ohne Zuordnung: aus. Firma aus: aus, gleich was die Person will.
     - Das Pseudonym steht nie in stderr, in einer Protokollzeile oder im Zustand. Der Zustand trägt nur den Code eines Fehlers
       (Punkt 6).
     - **Konto je System.** Unter Linux und macOS ist das Konto der Name der effektiven uid des Dienstes (`geteuid`, dann
       `getpwuid_r`). Unter Linux läuft der Dienst als Dienst des Benutzers (`systemd --user`), nie als root (Abschnitt 11,
       Punkt „Benutzerdienst“); das Konto ist also das der Person. Unter macOS startet ihn die Person selbst, ebenso nie als root
       (hergeleitet aus dem Grundsatz am Anfang dieses Vertrags; ein Paket für macOS gibt es nicht).
     - **Windows (Entscheid des Orchestrators, 16.12.2026).** `wb-dienst` läuft unter Windows als die Person (Abschnitt 16 Punkt 10),
       nicht als Systemdienst. Das Konto ist `DOMÄNE\name` der SID aus `TokenUser` des eigenen Tokens (`peerkanal::eigene_sid`, dann
       `LookupAccountSidW`, `sys::eigenes_konto`). `kennung_von` führt genau diesen Namen und jeden Namen der Form der Firmenvorgabe über
       `LookupAccountNameW` zur SID zurück (DI-L11 Punkt 4, Absatz „Admins unter Windows“); andere Texte erreichen das System nie.
       Ob dort eine Firmenvorgabe lädt, regelt `regelebenen` (OPEN 26); ohne geladene Firmenvorgabe bleibt `wer` `None` wie oben.
       alt: „**Windows: `None`.** `wb-dienst` läuft unter Windows als die Person (Abschnitt 16 Punkt 10), nicht als Systemdienst. Trotzdem
       gibt der Dienst dort keine Person mit: `kennung_von` löst unter Windows keinen Namen auf, und jede Firmenvorgabe ist dort
       `firmenvorgabe.datei_unsicher` (`firmenvorgabe.rs`, OPEN 26 von `regelebenen`). `eigenes_konto` ist unter Windows darum
       `None`. Der Dienst rät nie ein Konto aus einer Sitzung. Läuft der Dienst auf einem System nicht als Konto der Person, gilt dort
       ebenso `None`; heute gibt es kein solches System.“
     - Fälle des Baus (`src/arbeitskopie.rs`): `the_own_account_with_a_mapping_and_the_company_on_turns_herabstufen_on`,
       `an_account_of_the_company_file_takes_its_pseudonym_from_the_mapping_of_the_start`,
       `the_person_off_keeps_herabstufen_off`, `an_account_without_a_mapping_keeps_herabstufen_off`,
       `the_company_off_keeps_herabstufen_off_whatever_the_person_wants`,
       `without_a_loaded_company_file_there_is_no_person_and_no_error`,
       `a_file_of_version_2_stays_without_herabstufen_also_with_a_person`, `the_own_account_is_that_of_the_effective_user` und
       `the_working_copy_writes_nothing_to_stderr_or_stdout` (Prüfung der Quelle: kein Schreiben auf stderr oder stdout).
   - Gleiche Bytes: Er schreibt nichts; Inode und Änderungszeit der Datei bleiben gleich.
   - Andere Bytes: Er schreibt atomar im Ordner der Datei. Eine Nebendatei `.<Name der Datei>.neu.<pid>` wird mit
     `O_CREAT|O_EXCL|O_NOFOLLOW` und Modus 0600 angelegt, geschrieben und mit `fsync` gesichert. Dann ersetzt `rename` die alte Datei,
     und der Ordner wird mit `fsync` gesichert.
   - Scheitert ein Schritt, entfernt der Dienst die Nebendatei über den Deskriptor des Ordners. Die alte Datei bleibt unverändert, und
     im Ordner bleibt keine Restdatei.
6. **Fehler.**
   - Der Dienst startet trotzdem. Nur bei einem Fehler trägt der Zustand das Feld `dienst.einstellungsdatei` mit `{"code": "<code>"}`.
     Bei Erfolg, ohne Ziel, bei Fassung 1, bei einer ungültigen und bei einer fehlenden Datei (Punkte 2b und 2c) fehlt das Feld; sein
     Fehlen heißt „kein Fehler beim Schreiben der Arbeitskopie“. Grund: Der Zustand bleibt für jeden Lauf ohne Fehler gleich (Entscheid des Orchestrators,
     03.12.2026).
   - Jedes `Starten` lehnt er bis zum Neustart ab: `Ablehnung` mit `{"grund": "einstellungsdatei", "code": "<code>", "text": "<fester
     Text>"}`. Das folgt der Form von Punkt 3 des Abschnitts zur Startdatei: `grund` ist ein festes Wort, `code` der Code.
   - Ein Fehler geht nie als „keine Einstellungen“ durch.
7. **Codes.** Zwei Codes des Laders reicht der Dienst unverändert weiter. `ebenen.datei_fassung` und `ebenen.datei_ungueltig` sind
   keine Fehler des Dienstes (Punkte 2a und 2b; Grund dort). Zwei Codes kommen für das Schreiben dazu:

   | Code | Wann | fester Text |
   |---|---|---|
   | `ebenen.datei_unsicher` | Verweis, keine reguläre Datei, ein anderer Fehler beim Öffnen als `ENOENT`, fremder Besitzer, Modus nicht 0600, Ordner als Verweis oder für andere beschreibbar | `Einstellungsdatei unsicher` |
   | `ebenen.datei_schreiben` | Anlegen, Schreiben, `fsync`, `rename` oder `fsync` des Ordners scheitert | `Einstellungsdatei nicht schreibbar` |
   | `ebenen.firmenwert_ungueltig`, `ebenen.datei_nicht_tragbar` | wie Abschnitt 15.14 von `regelebenen` | wie dort; fehlt dort ein fester Text, gilt `Einstellungsdatei nicht übernommen` |

8. **Grenze.** Der Lader schreibt nur beim Start des Dienstes. Ändert der Nutzer die Datei danach, oder war sie beim Start ungültig
   (Punkt 2b), verengt sie niemand. Der Vergleich vor dem Anwenden („Lauf starten“, Schritt 4b; Vertrag 2, Punkt „Werte der Admins“,
   Entscheid E5) ist für den Block `effort`, die Optionen des Pilots und `leseklassen` **noch nicht gebaut**; der Code
   `lauf.vorgabe_admin_erweitert` steht nur im Vertrag. Bis E5 gebaut ist, startet eine solche Datei mit jedem Effort und jeder Option,
   die sie selbst erlaubt. Routen und Netzziele vergleicht Schritt 4b schon heute gegen `vorgabe.json`. E5 ist Pflicht vor dem Pilot
   (Entscheid des Orchestrators, 03.12.2026).
9. **Pflichtfälle** (Tests im Modul und Fälle des Dienstes):
   - gleiche Bytes: kein Schreiben, Inode und Änderungszeit gleich;
   - das Ziel ist ein Verweis: `ebenen.datei_unsicher`, das Ziel bleibt unverändert;
   - fremder Besitzer oder Modus 0644: `ebenen.datei_unsicher`;
   - Fehler beim `rename`: die alte Datei bleibt unverändert, keine Restdatei im Ordner;
   - ohne `lauf.einstellungen`: nichts geschrieben, das Feld fehlt im Zustand;
   - Datei der Fassung 1: Bytes und Inode unverändert, das Feld fehlt im Zustand, `Starten` läuft;
   - ungültige Datei beim Start des Dienstes: nichts geschrieben, das Feld fehlt; `Starten` endet mit `einst_unlesbar`; nach einer
     gültigen Datei läuft der nächste Start (Fälle `di12_startwahl_unlesbar`, `di12_starten_stufen_form_vor_einst`, unverändert);
   - fehlende Datei beim Start des Dienstes: nichts geschrieben, das Feld fehlt; `Starten` endet mit `einst_unlesbar`; nach dem Anlegen
     einer gültigen Datei läuft der nächste Start (Fall `di12_starten_einst_unlesbar`, unverändert);
   - ein Ordner statt der Datei: `ebenen.datei_unsicher`, jedes `Starten` gesperrt;
   - Ordner der Datei ohne Leserecht für den Dienst (`EACCES`): `ebenen.datei_unsicher`, jedes `Starten` gesperrt. Läuft der Test als
     root und ist `EACCES` dort nicht herstellbar, deckt ihn ein Modultest mit eingespeistem Fehler;
   - **offen, kommt mit E5:** ungültige Datei beim Start des Dienstes, danach eine gültige Datei mit einem Effort, den die Firma nicht
     erlaubt: Der Vergleich vor dem Anwenden lehnt den Start ab. Dieser Fall ist nicht Teil des Baus der Arbeitskopie (Punkt 8);
   - ohne `lauf.firmenvorgabe`: die Datei wird verengt geschrieben, kein Effort wählbar;
   - gültige Firmenvorgabe ohne `lauf.stelle`: ein Effort ist wählbar (Punkt 3a);
   - ein Fehler: jedes `Starten` wird mit `grund` `einstellungsdatei` abgelehnt;
   - ungültiger Wert in `werte` ohne `lauf.stelle`: `firmenvorgabe.ladefehler`, kein Effort wählbar;
   - im Prüfmodus eine Firmenvorgabe mit falschem Modus oder als Verweis: Sie wird nicht geladen, kein Effort wählbar. Einen fremden
     Eigner stellt ein Test ohne root nicht her; ihn deckt der Einheitstest der Firmenvorgabe (`crates/dienst/src/firmenvorgabe.rs`,
     Prüfung mit fremdem Eigner).
   Mutanten nur im Einschluss.
10. **Prüfgerüst.** Die Fälle des Dienstes schreiben nie eine Datei im Repository. `pruefclient.py` kopiert `@einstellungen` und
    `einstellungen_inhalt` in den Wegwerf-Ordner des Falls, mit Modus 0600. Je ein Fall startet mit und ohne gültige Firmenvorgabe
    (Punkt 9). Die übrigen Fälle bleiben, wie sie sind: Dateien der Fassung 1 schreibt der Dienst nicht (Punkt 2a), und Dateien der
    Fassung 2 ohne `effort`, `harness` und Telemetrieziel bekommen dieselben Inhalte in kanonischen Bytes. Eine Datei der Fassung 3
    bekommt zusätzlich `herabstufen`: `{"an": false}` ohne Person der Datei, also in jedem Fall ohne geladene Firmenvorgabe, ohne
    `lauf.stelle` oder ohne Zuordnung des eigenen Kontos; mit Person den Wert nach Punkt 5 (Fall des Baus
    `a_file_of_version_3_is_written_with_herabstufen_off` und die Fälle der Person in Punkt 5, `src/arbeitskopie.rs`). alt: „Eine
    Datei der Fassung 3 bekommt zusätzlich `herabstufen` mit `{"an": false}` (Punkt 5; Fall des Baus
    `a_file_of_version_3_is_written_with_herabstufen_off` in `src/arbeitskopie.rs`). Neu, ohne alte Fassung.“
    Die Testprogramme, die Efforts prüfen, laufen schon im Prüfmodus (`tests/gemeinsam`, `pruefmodus: true`). Sie legen eine gültige
    Firmenvorgabe in ihren Wegwerf-Ordner; sie gehört der Kennung des Tests (Eignerregel des Prüfmodus, DI9). Ein neues Feld der
    Startdatei gibt es dafür nicht.

## Nachtrag 04.12.2026: Betreiberpflichten im Dienst (A77, A78; `regelebenen` 15.19)

Grundlage: `regelebenen` 15.19.2, „Weg des Hinweises“: Der Dienst gibt die Hinweise von `pflichten::datei` den Admins mit der Nachricht
`Einstellungen` weiter, das Feld legt dieser Vertrag fest. Auftrag: Projektentscheid, 04.12.2026. Name und Form des Felds sind ein
Vorschlag des Baus. Neu, ohne alte Fassung.

### DI-P1 Hinweise der Pflichtendatei in `Einstellungen`

1. **Feld.** Die Nachricht `Einstellungen` (Fassung 2, `regelebenen` 15.10) trägt für einen Admin das optionale Feld `pflichtenhinweise`:
   eine Liste von `{"code": "ebenen.kunde_unbekannt", "index": <i>}`, je Kunde von `optionen.ki_kennzeichnung` ohne Gegenstück in
   `kunden` der Einstellungsdatei, in der Reihenfolge von `pflichten::datei` (`index` aufsteigend). Der Hinweis nennt nie den Namen des
   Kunden (Entscheid P3). Beispiel: `{"art": "Einstellungen", "fassung": 2, "admin": true, "werte": {…}, "pflichtenhinweise":
   [{"code": "ebenen.kunde_unbekannt", "index": 2}]}`.
2. **Wann es fehlt.** Das Feld fehlt für jeden Betrachter, der kein Admin ist (`admin` `false`), wenn es keinen Hinweis gibt, ohne
   lesbare Einstellungsdatei und wenn `pflichten::datei` mit einem Fehler endet. Ein Fehler ist kein Hinweis: Er erscheint nicht im Feld.
   Wer die Pflichtendatei schreibt und den Fehler meldet, folgt mit DI-P2.
3. **Quelle.** Der Dienst baut das Feld bei jeder Nachricht `Einstellungen` aus dem jetzigen Stand und den Bytes von
   `lauf.einstellungen`. Die Bytes liest er beim Start einmal, zusammen mit `klassen` (Nachtrag 27.11.2026, Punkt 9 „Stand“), vor der
   Arbeitskopie. Eine spätere Änderung der Datei wirkt erst nach einem Neustart, wie bei der Firmenvorgabe (DI-E2 Punkt 3).
4. **Fälle.** Ein Fall kann einem Betrachter kein Pseudonym geben, also hat kein Fall einen Admin (Nachtrag 27.11.2026, „Admin ohne
   Fall“). Darum ändert sich keine Erwartung, und die Referenz `dienst_ref.py` bleibt gleich. Den Weg prüft der Test
   `ein_admin_bekommt_die_hinweise_der_pflichtendatei_ohne_namen` in `rust/crates/dienst/src/ebenen/tests.rs`: zwei Hinweise in der
   Reihenfolge der Kunden, kein Name, kein Feld für einen Nichtadmin und ohne Pseudonym, kein Feld ohne Hinweis, ohne Datei und mit einer
   Datei, die Vertrag 2 nicht besteht.

### DI-P2 Pflichtendatei schreiben (OPEN)

Offen (Projektentscheid, 04.12.2026). Der Dienst schreibt die Pflichtendatei noch nicht. Entscheid P1 legt sie neben die Regeldatei des
Gate (`regelebenen` 15.19.2), und deren Ort ist nicht festgelegt: Der Vertrag `gate` nennt nur „als nur lesende Datei der Sitzung, so wie
`models.json`“ und überlässt Ort und Bindung G4 und G7 (`rust/spec/gate/README.md` Abschnitt 5.4, „Wer die Datei schreibt“;
`regelebenen` OPEN 33). Ein Ort, den dieser Vertrag vorab wählt, nähme G4 vorweg. Darum wartet der Bau auf G4. Bis dahin findet der Leser
keine Datei, und die Prüfung gilt, wenn das Gate an ist (fail closed, Entscheid P1).

### DI-P3 Zeilen `vorgabe.geladen` und `vorgabe.abgelehnt` beim Laden der Firmenvorgabe

Grundlage: Vertrag 5, Abschnitt 6.10 (`rust/spec/protokollzeile/README.md`, Nachtrag 04.12.2026). Entscheide 1 bis 3: Projektentscheid,
04.12.2026. Neu, ohne alte Fassung.

1. **Ordner (Entscheid 1).** Neuer optionaler Schlüssel `lauf.protokoll` der Startdatei, in beiden Betriebsarten: ein absoluter Pfad, geprüft
   wie `lauf.bestand` (Text von 1 bis 4096 Byte, ohne NUL; sonst Exitcode 2 mit der Zeile `lauf.protokoll muss ein absoluter Pfad sein`).
   Der Ordner ist der Ordner der Kette nach Vertrag 5, Abschnitt 5. Der Dienst legt ihn nicht an. Der Grund für die Startdatei: Der Dienst
   liest Pfade nur aus ihr (Abschnitt 11).
2. **Quelle (Entscheid 2).** Die Zeilen stehen in der eigenen Quelle `vorgabe` (`vorgabe-<JJJJ-MM>.jsonl`, Anker `vorgabe.anker.jsonl`). Nur
   diese zwei Arten stehen dort. Die letzte Zeile der beiden Arten ist darum die letzte Zeile der Quelle (Vertrag 5, 5.7, leerer Filter).
   Ein Bruch in einer anderen Quelle sperrt das Laden nicht.
3. **Ablauf beim Start.** Nach der Prüfung nach DI-E2 Punkt 1 und dem Aufbau des Stands, vor dem ersten Betrachter und vor der
   Arbeitskopie, nur mit `lauf.firmenvorgabe`:
   - Der Dienst liest mit `letzte_zeile_der_art` die letzte Zeile der Quelle und die letzte Zeile `vorgabe.geladen`, `vorher` 64 Nullen.
   - Er entscheidet nach 6.10, „Wer schreibt wann“: `vorgabe.geladen`, wenn `neu` von `neu` der letzten Zeile `vorgabe.geladen` abweicht;
     `vorgabe.abgelehnt`, wenn die letzte Zeile nicht schon dieselbe Ablehnung mit demselben `code` und demselben `neu` ist. Sonst schreibt
     er nichts; ein unveränderter Neustart schreibt also nichts.
   - Er hängt die Zeile mit `anhaengen_zeile` an, `zeit` aus der Wanduhr, auch im Prüfmodus (DI7 gilt für die Uhr der Sitzungen, nicht
     für die Kette).
   - `code` ist der Startcode der Firmenvorgabe (`firmenvorgabe.datei_unsicher` oder `firmenvorgabe.ladefehler`). `neu` ist sha256 über
     RFC 8785 des ganzen Inhalts, `werte` eingeschlossen. Eine Datei, die H3 ablehnt, liest der Dienst nicht; `neu` ist dann `null`.
4. **Fail closed (Entscheid 3).** Fehlt `lauf.protokoll`, ist der Ordner oder die Kette nicht lesbar, ist die Kette gebrochen (auch
   hinter der letzten Zeile der beiden Arten) oder scheitert das Anhängen, gilt die Firmenvorgabe nicht: Startcode
   `firmenvorgabe.protokoll`, kein Admin, kein Wert der Firma, kein Tor. Es gelten die eingebauten Vorgaben, also auch
   `export_tor.entwurf_sperrt` `true`. Die Zeile `wb-dienst: firmenvorgabe nicht geladen: firmenvorgabe.protokoll` geht nach stderr, wie
   DI-E2 Punkt 2, ohne Pfad und Inhalt. Der Code ersetzt einen Code der Prüfung: Kann der Dienst eine Ablehnung nicht in die Kette
   schreiben, nennt der Zustand `firmenvorgabe.protokoll`. Sitzungen, Liste und Ansicht laufen weiter; der Exitcode ändert sich nicht.
   Grund: Für Kunden ist die Vorgabe sehr sicher, und ohne Firmenvorgabe gelten die eingebauten Vorgaben (Projektentscheid, 04.12.2026).
5. **Was bleibt.** Die Zeilen `wb-dienst: firmenvorgabe nicht geladen: <code>` und `wb-dienst: firmenvorgabe hinweis: <code>` auf stderr
   bleiben (DI-E2 Punkt 2). Sie ersetzen die Zeile der Kette nicht. Übernimmt der Dienst eine eigene Änderung nach DI-E1 Punkt 5, ist das
   kein Laden; dafür gilt 6.6.
6. **Paket.** Damit die Firmenvorgabe im Pilot gilt, trägt das Paket `lauf.protokoll` neben `lauf.firmenvorgabe` ein. Wert: der absolute
   Pfad desselben Ordners, den `lauf.json` als `protokoll` nennt (die Kette von `lauf`, Quelle `gateway`); der Ordner gehört dem Konto
   des Dienstes und hat den Modus 0700. Das Paket baut diese Spur nicht; die Arbeit an Linux und Windows ist getrennt vergeben.
7. **Fälle.** Geändert: die fünf `die2_vorgabe_start*` tragen `lauf.protokoll` und `ende.vorgabe_kette`. Neu:
   - `dip3_ohne_protokoll`: gültige Datei ohne `lauf.protokoll`, Code `firmenvorgabe.protokoll`.
   - `dip3_kette_ordner_fehlt`: der Ordner fehlt, Code `firmenvorgabe.protokoll`.
   - `dip3_kette_gleich`: unveränderter Neustart, keine Zeile.
   - `dip3_kette_geaendert`: andere Datei, eine Zeile `vorgabe.geladen` mit `alt`.
   - `dip3_werte_sperre_aus`: die IT schaltet `export_tor.entwurf_sperrt` in `werte` ab, eine Zeile `vorgabe.geladen`.
   - `dip3_abgelehnt_gleich`: dieselbe Ablehnung noch einmal, keine Zeile.
   - `dip3_kette_bruch`: `vorher` der ersten Zeile falsch, Code `firmenvorgabe.protokoll`, nichts angehängt.
   - `dip3_kette_art_unbekannt`: eine Zeile der Art `vorgabe.unbekannt` steht in der Quelle. Sie ist nicht im Register von Vertrag 5
     (`formate`, `REGISTER_FREMD`; dort stehen `vorgabe.geladen` und `vorgabe.abgelehnt` seit dem 04.12.2026 als „angemeldet, Form noch
     nicht geprüft“). Die Kette gilt als gebrochen, Code `firmenvorgabe.protokoll`, nichts angehängt.
   Einheitstests: `rust/crates/dienst/src/vorgabezeile.rs` (Entscheidung, Prüfsumme, Kette über `formate`) und der Schlüssel in
   `startdatei.rs`. Die Rust-Tests mit Firmenvorgabe (`tests/aufsicht.rs`, `tests/anfordern.rs`, `tests/modellwahl.rs`) legen
   `<wegwerf>/protokoll` mit 0700 an.
8. **Prüfmittel.** Der Prüfclient kennt das Fallfeld `kette` `{"fehlt", "vorher", "bruch"}` (nicht `protokoll`: `"protokoll": true` bleibt das Fallfeld von DI5 für die stderr-Zeilen in `ende.protokoll`, und kein Fall trägt beide Bedeutungen unter einem Namen) und den Platzhalter `@protokoll`
   (`<base>/protokoll`, 0700). `vorher` sind Zeilen ohne `fassung`, `vorher` und `zeit`; der Prüfclient schreibt sie als gültige Kette in
   `vorgabe-2026-11.jsonl`. `bruch` setzt `vorher` der ersten Zeile auf 64 mal `f`. Mit dem Fallfeld steht in `ende` das Feld
   `vorgabe_kette`: die Zeilen der Quelle in der Folge der Kette, je nur `aktionsname`, `alt`, `code` und `neu`; `null` ohne Ordner.
   Die Referenz `dienst_ref.py` schreibt dieselben Zeilen. Sie prüft die Kette über `vorher`, `fassung` und das Register: In der Quelle
   `vorgabe` nimmt sie nur die zwei Arten an, andere eingetragene Arten bildet sie nicht nach. Einen Anker schreibt sie nicht.
9. **Abweichung von 6.10, offen.** Lehnt H4 die Datei ab (Größe, JSON, Form), gibt `vorgabe_leser::pruefen` den Inhalt nicht zurück. `neu`
   ist dann `null`, obwohl die Datei ein lesbares JSON-Objekt sein kann. 6.10 verlangt dort die Prüfsumme. Die Änderung gehört dem Crate
   `vorgabe-leser`. Eine Ablehnung nach H4 (Zuordnung, Wert in `werte`) trägt die Prüfsumme.
10. **Quelle in `formate`.** `formate` nimmt `vorgabe` als sechste Quelle an (`rust/crates/formate/src/kette.rs`, `quelle_ok`, und die
    Liste von `kette pruefe-quelle`; Projektentscheid, 04.12.2026). Der Satz dazu in Vertrag 5, 5.3 und 5.4, folgt beim Eigentümer von
    Vertrag 5. Die Referenz prüft den Namen der Quelle nicht.

### Gegenproben des Nachtrags 04.12.2026

| Mutant | Regel | Änderung |
|---|---|---|
| `vorgabe_ohne_kette` | DI-P3 | der Dienst lädt die Firmenvorgabe ohne Zeile in der Kette und ohne `lauf.protokoll` |

## Nachtrag 08.12.2026: Pausieren, Abschalten, Wecken und Eingang (E10, E11)

Grundlage sind die Entscheide E10 („Pausieren“) und E11 („Abschalten“) des Betreibers vom 06.12.2026 (Vertrag `seite`, `rust/spec/VERTRAEGE.md`,
Nachtrag 08.12.2026) und drei Antworten des Orchestrators vom 08.12.2026 (Projektentscheid, 08.12.2026): Der Dienst führt je Sitzung einen
Eingang (Frage 1, A); Aufwachen ist ein Fortsetzen mit neuer Kennung, und der Dienst faltet den Vorgänger erst nach der Zeile `laeuft` in die
neue Sitzung (Frage 2, A); die Faltung schreibt eine feste Zeile ins Journal des Dienstes (Frage 3, A). Die neuen Regeln heißen DI-R1 bis
DI-R8. Wo dieser Abschnitt nichts sagt, gelten DI1 bis DI12 und die Nachträge davor unverändert. Den Code trägt `src/ruhe.rs`.

### DI-R1 Zustände (E10, E11)

1. Eine Sitzung von `Starten` ist `laeuft`, `pausiert`, `aus` oder `beendet`. `pausiert` (E10) und `aus` (E11) heißen **ruhend**: Ihr Kind ist
   beendet oder endet gerade, das Gespräch bleibt unter ihrer Kennung fortsetzbar. Eine ruhende Sitzung ist nie `beendet`.
2. `pausiert` wacht von selbst auf: mit `Wecken` (DI-R4, der Klick der Ansicht) und mit einer direkten Nachricht in den Eingang (DI-R7).
   `aus` wacht nie von selbst auf, nur mit `Fortsetzen` (DI-R5).
3. Die Sitzung aus `kind` (ohne Start-Struktur) ruht nie.

### DI-R2 `Pausieren` (E10)

`{"art": "Pausieren", "sitzung": "<id>"}`, ein Ereignis des Dienstes im Lauf wie `Beenden`; kein Kern sieht es. Prüffolge, die erste Verletzung
antwortet mit einer `Ablehnung` nur an den Sender, mit nur `grund` (wie `Beenden`):

1. Form: genau die Schlüssel `art` und `sitzung`, `sitzung` ein Text; sonst `pausieren_form`.
2. Unbekannt: `sitzung_unbekannt`.
3. Schon pausiert: `schon_pausiert`; aus: `sitzung_aus`.
4. Beendet: `sitzung_beendet`.
5. Nicht fortsetzbar: keine gespeicherte Start-Struktur (die Sitzung aus `kind`), eine Start-Struktur der Fassung 1 oder der Harness `opencode`:
   `nicht_fortsetzbar`. Grund: Eine Sitzung, deren Gespräch sich nicht fortsetzen lässt, käme aus der Ruhe nicht zurück (DI-L3 Punkt 2,
   Projektentscheid 27.11.2026 zu opencode).
6. Schon 64 ruhende Sitzungen (`RUHEND_MAX`): `zu_viele_ruhend`. Grund: Ruhende Sitzungen fallen nie aus der Liste (DI-R8 Punkt 3), die Grenze
   hält Liste und Bestand endlich.

Wirkung: Die Sitzung ist ab sofort `pausiert`. Der Dienst beendet ihr Kind wie bei `Beenden` (SIGHUP, bis 1 s, SIGKILL; DI12 Punkt 6) und
zählt das Ende als Ende durch den Dienst (`abgestuerzt` nie wahr). Die Liste geht an alle, dahinter `Agenten`, wenn sich die Worker geändert
haben, dann der Bestand. Das Kindende räumt auf wie jedes Ende (DI12 Punkt 12, P26 Teil 1); Eintrag, Kern, letztes Bild und Rasternummer
bleiben.

### DI-R3 `Abschalten` (E11)

`{"art": "Abschalten", "sitzung": "<id>"}`, wie `Pausieren`. Prüffolge: Form (`abschalten_form`); unbekannt (`sitzung_unbekannt`); schon aus
(`schon_aus`); beendet (`sitzung_beendet`); ein Aufwachen der Sitzung wartet oder läuft (DI-R5): `schon_fortgesetzt`; bei einer laufenden
Sitzung dann `nicht_fortsetzbar` und `zu_viele_ruhend` wie in DI-R2. Wirkung: Die Sitzung ist ab sofort `aus`. Eine laufende Sitzung endet
wie in DI-R2; eine pausierte bleibt ohne Kind. Die Liste, `Agenten` und der Bestand gehen wie in DI-R2.

### DI-R4 `Wecken` (E10)

`{"art": "Wecken", "sitzung": "<id>"}`: der Klick der Ansicht auf eine pausierte Sitzung (Vertrag `seite`, Nachtrag 08.12.2026 Punkt 6).
Prüffolge: Form (`wecken_form`); unbekannt (`sitzung_unbekannt`); aus: `sitzung_aus` (E11: kein Aufwachen von selbst); beendet:
`sitzung_beendet`; läuft: `sitzung_laeuft`. Eine Ablehnung trägt `grund`, `code` und `text` wie `Fortsetzen`. Wartet oder läuft schon ein
Aufwachen der Sitzung, ändert `Wecken` nichts und bekommt keine Antwort; Grund: Ein zweiter Klick auf dieselbe Zeile ist kein Fehler. Sonst
weckt der Dienst die Sitzung nach DI-R5. Grund für ein eigenes Ereignis: Der Dienst, nicht die Ansicht, entscheidet, dass `aus` auf einen
Klick nicht aufwacht.

### DI-R5 Aufwachen und Faltung (E10, E11)

1. **Auslöser.** `Wecken` (DI-R4) und eine direkte Nachricht (DI-R7) wecken eine pausierte Sitzung P. `Fortsetzen` (DI-L3 Punkt 2) weckt eine
   pausierte und eine ausgeschaltete P; dabei gilt die Prüffolge von DI-L3 Punkt 2 mit zwei Änderungen: Eine ruhende P gilt nicht als
   laufend, auch wenn ihr Kind noch endet, und `schon_fortgesetzt` heißt: ein Aufwachen wartet oder läuft.
2. **Warten auf das Kindende.** Endet das Kind von P noch, wartet das Aufwachen bis zu seinem Ende und beginnt am Ende der Runde, in der
   `Kindende` kam. Die Antworten gehen an den Betrachter, der es auslöste, wenn er noch verbunden ist.
3. **Start.** Das Aufwachen ist der Weg von `Fortsetzen` ab DI-L3 Punkt 2 mit der gespeicherten Start-Struktur, dem Orchestrator und der Rolle
   von P: alle Prüfungen von `Starten` mit den Einstellungen von jetzt, eine neue Kennung S, ein neuer Ordner, ein neues Kind; `start.json` mit
   `fortsetzung_von` P. Grund für die neue Kennung: `lauf` lehnt einen zweiten Lauf unter derselben Kennung ab (`lauf.sitzung_belegt`, Vertrag
   `start`, Schritte 5d.5 und 5d.6). S bekommt `fortsetzung_von` P und den Namen von P; P bekommt `fortgesetzt_als` S. Der Sender bekommt
   `Gestartet` mit S, eine Ablehnung des Startwegs mit `grund`, `code` und `text`; dann bleibt P unverändert.
4. **Verborgen bis zur Faltung.** Bis zur Faltung (Punkt 5) und nach einem Ende nach Punkt 6 steht S nicht in der `Sitzungsliste` und nicht
   in `Agenten`; P steht dort mit seinem Zustand. `Pausieren`, `Abschalten`, `Wecken` und der Rahmen `Eingang` kennen S bis dahin nicht
   (`sitzung_unbekannt`); jedes andere Ereignis erreicht S wie jede Sitzung (der Sender kennt S aus `Gestartet`). Der Bestand führt beide, damit
   ein Absturz des Dienstes die Verbindung nicht verliert.
5. **Faltung.** Hat S die Zeile `laeuft` gemeldet (Abschnitt 18, Nachtrag 28.11.2026; auch wenn der Dienst sie erst beim Kindende liest),
   faltet der Dienst am Ende der Runde P in S:
   - S steht an der Stelle von P in Liste und Bestand, mit dem Namen von P; `fortsetzung_von` von S nennt weiter P;
   - jeder Worker mit `orchestrator` P bekommt `orchestrator` S, jede Sitzung mit `fortgesetzt_als` P bekommt S;
   - der Eingang von P gilt als übergeben (DI-R7 Punkt 5);
   - P verschwindet wie nach `Loeschen` ohne Gespräch (DI-L3 Punkt 5): Eintrag, Kern, Träger, jedes Abo; die Rasternummer ist frei, die
     Kennung wird nie wieder vergeben; ein Ereignis mit P ergibt danach `sitzung_unbekannt`;
   - stderr bekommt genau eine Zeile `wb-dienst: gefaltet <P> <S>`, nur mit den zwei Kennungen;
   - die Liste geht an alle, dahinter `Agenten`, wenn sich die Worker geändert haben, dann der Bestand.
6. **Gescheitert vor dem Kind.** Endet S vor `laeuft` mit einem Grund von `lauf` (DI-L3 Punkt 2, Nachtrag 27.11.2026), verliert P
   `fortgesetzt_als` wie bisher und bleibt in seinem Zustand. P bekommt `weckfehler` `{"code": <Code von S>, "grund": "<Grund von S>"}`. S
   verschwindet am Ende der Runde aus Dienst und Bestand, ohne je in der Liste gestanden zu haben. P lässt sich erneut wecken.
7. **Fail closed.** Endet S ohne `laeuft` und ohne gültigen Grund von `lauf`, ist offen, ob ein Kind lief. P behält `fortgesetzt_als` und
   bekommt `weckfehler` mit dem Code von S (und `grund`, wenn S einen hat); S steht danach als `beendet` in der Liste. Ein weiteres Aufwachen
   von P ergibt `schon_fortgesetzt` (ein `Wecken` bleibt ohne Antwort), `Abschalten` ebenso; P lässt sich nur noch schließen (DI-R6). Der Code in
   `weckfehler` ist höchstens 255. Punkte 6 und 7 gelten nur für ein Ende von S in diesem Lauf des Dienstes; ein S, das beim Neustart noch lief,
   bekommt kein `weckfehler` (DI-R8 Punkt 2).

### DI-R6 Andere Ereignisse an eine ruhende Sitzung (E10, E11)

1. **`Beenden`** einer ruhenden Sitzung: Sie wird `beendet` (Ende durch `Beenden`, `abgestuerzt` falsch), ein wartendes Aufwachen, der
   Eingang und `weckfehler` verfallen. Läuft ein Aufwachen schon (S wartet auf eine Messung oder die Stelle, oder S ist gestartet und weder
   gefaltet noch ohne `laeuft` beendet): `schon_fortgesetzt`. Endet ihr Kind noch (DI-R2): `sitzung_endet`; Grund: Die Zeile zeigte sonst bis
   zum Kindende wieder „läuft“. Die Ablehnungen tragen nur `grund`. Danach zählt sie zu den beendeten Sitzungen von P26 mit dem Platz ihres
   Kindendes. Grund für `Beenden`: B15 „Sitzung schließen“ wirkt bei jeder Sitzung, die nicht beendet ist (Vertrag `seite`).
2. **`Loeschen`**: Nach `nicht_loeschbar` kommt `sitzung_ruht`. Löschen bleibt beendeten Sitzungen vorbehalten. Ein ruhender Worker hält
   `Loeschen` seines Orchestrators wie ein laufender auf (`worker_laeuft`); Grund: Sein Gespräch lässt sich noch fortsetzen.
3. **`Umbenennen`**, **`Abo`**, **`Groesse`**: unverändert. Eingaben lehnt der Kern einer ruhenden Sitzung nach ihrem Kindende mit
   `sitzung_beendet` ab, wie bei jeder Sitzung ohne Kind.
4. **`Wiederbeleben`** einer ruhenden Sitzung: `nicht_abgestuerzt` mit `grund`, `code` und `text`; eine ruhende Sitzung ist nie abgestürzt.
5. **Worker:** Eine ruhende Sitzung ist kein laufender Orchestrator: Ein `Starten` mit ihr als `orchestrator` ergibt `orchestrator_beendet`.
   Ihre Worker laufen weiter. Ein ruhender Worker zählt bei der Zahl der laufenden Worker seines Orchestrators weiter mit (fail closed: er
   kann jederzeit aufwachen); bei der Grenze von acht laufenden Sitzungen zählt er erst wieder nach dem Aufwachen.

### DI-R7 Eingang (E10, E11)

1. Jede Sitzung von `Starten` hat einen **Eingang**: die Zahl der Nachrichten, die auf sie warten. Der Dienst führt nur die Zahl, nie einen
   Text; kein Byte einer Nachricht geht in die PTY.
2. **Einliefern** geht vorerst nur über den Rahmen `Eingang` (0x14) des Prüfmodus (DI9). Nutzlast: `{"sitzung": "<id>", "art": "direkt"}` oder
   `"info"`, genau diese zwei Schlüssel. Ohne Prüfmodus oder ohne `lauf` ist der Rahmen der Fehler `art_nicht_erlaubt`; eine Nutzlast, die kein
   JSON ist, ergibt den Fehler `json_ungueltig`; eine andere Form den Fehler `eingang_ungueltig`. Wie bei `uhr_ungueltig` endet die Verbindung
   nach jedem dieser Fehler.
3. **Annahme**, sonst eine `Ablehnung` mit nur `grund` an den Sender: unbekannt `sitzung_unbekannt`; beendet `sitzung_beendet`; schon 999
   wartende Nachrichten `eingang_voll`.
   - `laeuft`: angenommen, die Zahl bleibt 0 (die Nachricht ginge sofort an die Sitzung; OPEN Punkt 6).
   - `pausiert` und `direkt`: die Zahl wächst um 1, und die Sitzung wacht auf (DI-R5; die Antworten des Starts gehen an den Sender des
     Rahmens). Wartet oder läuft schon ein Aufwachen, wächst nur die Zahl (E10).
   - `pausiert` und `info`: die Zahl wächst um 1, kein Aufwachen (E10: eine Info-Gruppenmeldung weckt nicht).
   - `aus`: die Zahl wächst um 1, kein Aufwachen, gleich welche Art (E11).
   Nach jeder Änderung der Zahl gehen die Liste an alle und der Bestand.
4. **Liste und Bestand** tragen `eingang` (Zahl 1 bis 999) nur, wenn die Zahl größer als 0 ist.
5. **Was mit der Zahl geschieht:** Mit der Faltung gilt der Eingang als an S übergeben, die Zahl ist 0. Mit `Beenden` verfällt er. Ein
   Neustart des Dienstes behält ihn (Bestand).
6. **OPEN:** Der echte Einlieferweg (Nachrichten zwischen Sitzungen und Gruppenmeldungen) kommt mit dem Nachrichtenweg. Er legt fest, wer
   einliefern darf, wo die Texte warten und wie sie nach dem Aufwachen an die Sitzung gehen. Dieser Nachtrag legt nur die Regel von E10 und
   E11 und die Zahl fest.

### DI-R8 Liste, Bestand und Grenzen (E10, E11)

1. **Eintrag einer ruhenden Sitzung** in `Sitzungsliste` und `Agenten`: `zustand` `pausiert` oder `aus`, ohne `code`, ohne `grund`, ohne
   `abgestuerzt`; `nr` wie bisher (das letzte Bild bleibt abonnierbar); dazu `eingang` (DI-R7 Punkt 4) und `weckfehler` (DI-R5 Punkte 6 und 7)
   nur, wenn sie bestehen. Alle übrigen Felder wie bisher (DI12 Punkt 5, DI-L5).
2. **Bestand.** Dieselben Felder; `zustand` darf `pausiert` und `aus` sein, `eingang` eine ganze Zahl von 1 bis 999, `weckfehler` ein
   Objekt mit `code` (ganze Zahl von 0 bis 255) und optional `grund` (Text). Sonst gilt der Bestand als ungültig (Exitcode 2, DI-L5 Punkt 4).
   Höchstens **328** Einträge (8 laufende, 256 beendete, 64 ruhende); alt: 264. Nach einem Neustart bleibt ein ruhender Eintrag ruhend, ohne
   `abgestuerzt` und ohne `dienst.neustart`, mit `nr` `null`. Ein Eintrag mit `fortgesetzt_als`, dessen Folgesitzung beim Neustart fehlt,
   behält das Feld (fail closed, wie DI-L3 Punkt 5). Beim Dienstende bleibt eine ruhende Sitzung ruhend; nur laufende werden `beendet` mit
   `dienst.ende` (DI-L5 Punkt 2).
3. **P26.** Ruhende Sitzungen zählen nicht zu den beendeten und fallen nie aus der Liste. Höchstens 64 ruhende (`RUHEND_MAX`, DI-R2 Punkt 6).
4. **Ereignisliste (DI-E5).** `Pausieren`, `Abschalten` und `Wecken` gehören zu den Ereignissen des Dienstes im Lauf (Zeile „`Starten`,
   `Beenden`, …“ der Tabelle von DI-E5 Punkt 4): angenommen mit `lauf`, sonst `art_nicht_erlaubt`. Die Liste nennt sie mit `lauf` in Bytefolge.
   Der Rahmen `Eingang` steht als Rahmen des Prüfmodus nie in der Liste (DI-E5 Punkt 3). Geänderte Erwartungen: Die vier Fälle mit einer Liste
   mit `lauf` (`die5_liste_einmal`, `die5_liste_lauf`, `die5_liste_lokal_ohne_stelle`, `die5_liste_lokal_stelle`) bekommen in `ereignisse` die
   drei Namen; die Listen ohne `lauf` und die Fälle `die5_liste_betrieb` und `die5_liste_einzel` ändern sich nicht. Sonst ändert sich kein
   bestehender Fall.

### Gegenproben des Nachtrags 08.12.2026

| Mutant | Regel | Änderung |
|---|---|---|
| `info_weckt` | DI-R7 | eine `info` weckt eine pausierte Sitzung |
| `aus_weckt` | DI-R7, DI-R4 | eine direkte Nachricht oder `Wecken` weckt eine ausgeschaltete Sitzung |
| `ruhend_faellt_heraus` | DI-R8 | P26 nimmt eine ruhende Sitzung aus der Liste |
| `faltung_vor_laeuft` | DI-R5 | der Dienst faltet P schon beim Start von S |
| `faltung_ohne_stelle` | DI-R5 | S steht nach der Faltung am Ende der Liste statt an der Stelle von P |
| `weckfehler_fehlt` | DI-R5 | nach einem Ende von S mit Grund von `lauf` fehlt `weckfehler` an P |
| `pausieren_kind_bleibt` | DI-R2 | `Pausieren` beendet das Kind nicht |
| `ruhend_mit_code` | DI-R8 | der Eintrag einer ruhenden Sitzung trägt `code` |

### Prüfmittel des Nachtrags 08.12.2026

- Integrationstest `rust/crates/dienst/tests/ruhe.rs` (Feature `pruefbau`, das feste Kind `lauf` mit dem Plan `marke` und der neuen Angabe
  `"laeuft": true`, die die Zeile `laeuft` auf `meldung.sock` schreibt): jeder Übergang (läuft → pausiert → läuft mit `Wecken` und mit
  direkter Nachricht; läuft → aus → läuft nur mit `Fortsetzen`; pausiert → aus; ruhend → beendet), jede Ablehnung von DI-R2 bis DI-R7, die
  Faltung mit Stelle, Name, Worker und Journalzeile, `weckfehler`, die Grenze von P26 und der Bestand über einen Neustart.
- Einheitstests in `src/ruhe.rs` und `src/bestand.rs` (Form des Bestands mit den neuen Feldern, Grenze 328).
- Der Prüfclient kennt den Rahmen `Eingang` (`ARTEN` in `pruefclient.py`).
- alt: OPEN: Die Kettenzeile `sitzung.gefaltet` (Vertrag `protokollzeile`, Zeilenart in `formate::kette`, Schlüssel `lauf.kette` der Startdatei,
  Abhängigkeit `formate` im Dienst) kommt mit eigener Spur; bis dahin belegt die Zeile im Journal (DI-R5 Punkt 5) die Verbindung beider
  Kennungen (Projektentscheid, 08.12.2026, Frage 3). Seit dem 21.12.2026 erledigt: siehe den Nachtrag 21.12.2026 unten (Protokollzeile der
  Faltung); der Dienst nimmt den Schlüssel `lauf.protokoll` und eine eigene Quelle `sitzung`.

## Nachtrag 21.12.2026: Protokollzeile der Faltung

Grundlage: Vertrag `protokollzeile` (`rust/spec/protokollzeile/README.md`), Abschnitt 6.19 (Zeile `sitzung.gefaltet`); Nachtrag 08.12.2026,
DI-R5 Punkt 5 und DI-P3. Wo dieser Nachtrag nichts sagt, gilt DI-R5 unverändert.

1. **Die Zeile.** Faltet der Dienst eine ruhende Sitzung P in ihre Nachfolgerin S (DI-R5 Punkt 5), schreibt er genau eine Zeile
   `sitzung.gefaltet` in die Kette: `alt` ist P, `neu` ist S, `grund` ist der Anlass des Weckens (`wecken` für das Ereignis `Wecken`,
   `nachricht` für eine direkte Nachricht, `fortsetzen` für `Fortsetzen`, `unbekannt`, wenn der Dienst ihn nicht mehr kennt), `platz` ist die
   Stelle von S in der `Sitzungsliste` nach der Faltung, von 0 an, und `eingang` die Zahl der Nachrichten, die auf P warteten (DI-R7 Punkt 5).
   Der Dienst merkt sich den Anlass je Sitzung im Speicher, vom Annehmen des Weckens bis zur Faltung. Die Zeile nennt keinen Text, keinen
   Namen und keinen Pfad. Ohne Faltung, auch bei einem Wecken, das scheitert (DI-R5 Punkte 6 und 7), entsteht keine Zeile.
2. **Ort.** Der Schlüssel ist `lauf.protokoll` (DI-P3 Punkt 1), kein neuer Schlüssel `lauf.kette`. Die Quelle ist `sitzung`, Dateien
   `sitzung-<JJJJ-MM>.jsonl` im selben Ordner. Ohne `lauf.protokoll` entsteht keine Zeile in der Kette. Zeit: die Wanduhr (UTC) im Augenblick der
   Faltung.
3. **Zusätzlich zur Journalzeile, nicht statt.** Die Zeile `wb-dienst: gefaltet <P> <S>` auf stderr bleibt, wie DI-R5 Punkt 5 sie festlegt.
   Grund: Ohne `lauf.protokoll` und bei einem Fehler im Ordner der Kette ist sie der einzige Beleg; die Prüfclients und die Zugänge zu stderr
   lesen sie schon.
4. **Scheitert das Schreiben, faltet der Dienst trotzdem.** Die Faltung ändert nur Namen, Plätze und Kennungen und gibt kein Recht; hielte der
   Dienst sie an, bliebe S außerhalb der Liste, und P ließe sich nur noch schließen. Der Dienst schreibt dann auf stderr eine zweite Zeile
   `wb-dienst: sitzung.gefaltet nicht geschrieben: <code>` mit dem festen Code von `formate` (kein Pfad, kein Text). Damit gilt „genau eine Zeile“
   von DI-R5 Punkt 5 für die Zeile der Faltung selbst; die Meldung über den Fehler ist eine weitere Zeile.
5. **Prüfmittel.** Einheitstests in `src/faltungszeile.rs` (Felder, Gründe, Grenzen, Schreiben und Prüfen der Kette über `formate`);
   Integrationstest `rust/crates/dienst/tests/ruhe.rs`, `jede_faltung_schreibt_genau_eine_zeile_in_die_kette` (Feature `pruefbau`): drei Faltungen
   mit je einem Anlass, jede genau eine Zeile mit den Kennungen, dem Platz und der Zahl der Nachrichten, `formate::kette::pruefe_quelle` grün
   über die ganze Kette, eine Zeile `wb-dienst: gefaltet` je Faltung; und `eine_kette_die_nicht_schreibt_haelt_die_faltung_nicht_auf` (Punkt 4).
6. **Nicht in diesem Nachtrag.** Der echte Einlieferweg der Nachrichten (DI-R7 Punkt 6), das Schließen einer ruhenden Sitzung mit Nachfolgerin
   und die Anzeige im Browser: OPEN wie bisher.


## Nachtrag 08.12.2026: Entwurfsmarkierung (A78)

Grundlage: Anforderung A78 (Ergebnisse eines Agenten tragen „Entwurf, KI-unterstützt“, bis ein Mensch sie abnimmt; die Abnahme ist
protokolliert; ein Agent kann nicht abnehmen; Vorgabe aus), Vertrag `export-tor` Abschnitt 10.3, Vertrag `stelle` Abschnitt 17
(Vorgang `entwurf.abnehmen`) und Vertrag `protokollzeile` Abschnitt 6.12 (Zeile `entwurf.abgenommen`). Entscheide des Orchestrators
vom 08.12.2026. Wo dieser Nachtrag nichts sagt, gelten DI1 bis DI12 und die Nachträge davor unverändert.

Ergänzt am 10.12.2026 (Entscheide des Vertragsinhabers nach dem Sicherheitsreview vom 10.12.2026, Befunde H1, M1 bis M3 und N1 bis
N4): Die Markierung am Ende schließt sicher. Was der Dienst nicht markieren kann, lässt den ganzen Arbeitsordner offen, bis ein Mensch
ihn abnimmt (Punkt 1a). Die Punkte 1, 3, 5 und 6 nennen die alte Fassung je als `alt:`.

1. **Schalter.** Der ausgelieferte Bau liest die Pflichtendatei nur am festen Ort `/etc/werkbank/pflichten.json`, im Produktordner
   neben `vorgabe.json`, `lauf.json` und `halter.json`. Nur der Prüfbau (Feature `pruefbau`) nimmt stattdessen den Pfad aus dem
   optionalen Schlüssel `pflichten` im Block `lauf` der Startdatei: ein absoluter Pfad, sonst Exitcode 2 mit
   `lauf.pflichten muss ein absoluter Pfad sein` (DI1). Der ausgelieferte Bau übergeht diesen Schlüssel. Der Dienst liest die Datei bei
   jedem Start einer Sitzung: geöffnet mit `O_NOFOLLOW`, geprüft mit `fstat` am offenen Deskriptor. Sie gilt nur als reguläre Datei,
   deren Besitzer das Konto des Dienstes oder root ist und die für Gruppe und Welt nicht schreibbar ist. Dann liest der Dienst höchstens
   1 048 576 Byte mit `exporttor::pflichten::Pflichten::laden` und nimmt das Feld `entwurfsmarkierung`.
   - Fehlt die Datei am festen Ort, ist die Markierung aus (Vorgabe von A78). Im Prüfbau gilt dasselbe ohne den Schlüssel.
   - Jeder andere Befund schaltet die Markierung an (fail closed), mit der Zeile `wb-dienst: entwurf pflichten ungueltig <grund>`.
     Gründe: `lesen` (im Prüfbau fehlt die genannte Datei; ein Verweis; keine reguläre Datei; nicht lesbar; über der Grenze),
     `besitzer` (weder das Konto des Dienstes noch root), `rechte` (schreibbar für Gruppe oder Welt), `form` (`Pflichten::laden`
     lehnt ab). Eine Zeile in der Kette gibt es dafür noch nicht (OPEN 1).
   - Grund: Eine Datei, die das Konto der Person oder ein Agent schreiben kann, könnte die Markierung sonst für die nächste Sitzung
     abschalten (Befund M3).
   alt: „Die Startdatei kennt im Block `lauf` den optionalen Schlüssel `pflichten` … Ohne den Schlüssel ist die Markierung aus. Nennt
   der Schlüssel eine Datei, die fehlt, zu groß oder ungültig ist, ist die Markierung an (fail closed). Auf stderr steht die Zeile
   `wb-dienst: entwurf pflichten ungueltig`.“
1a. **Zustand des Entwurfs (neu, 10.12.2026; Befunde H1 und M1).** Die Startdatei kennt im Block `lauf` den optionalen Schlüssel
   `entwurf`: ein absoluter Pfad eines Ordners des Dienstes, sonst Exitcode 2 mit `lauf.entwurf muss ein absoluter Pfad sein` (DI1).
   Der Ordner liegt außerhalb jedes Arbeitsordners. Der Dienst öffnet ihn mit `O_NOFOLLOW` und `O_DIRECTORY` und prüft mit `fstat`:
   Besitzer das Konto des Dienstes, Modus genau 0711 (Entscheid des Vertragsinhabers, 10.12.2026: andere Konten dürfen den Ordner
   durchsuchen, aber nicht auflisten). So sieht der Hook des Tors unter dem Konto des Agenten, ob die Datei einer Sitzung vorhanden
   ist, ohne sie zu lesen (Vertrag `export-tor`, Abschnitt 10.3). Bewusste Grenze: Ein fremdes Konto, das die Kennung einer Sitzung
   kennt oder rät (`s-<n>`), erfährt, ob ihr Arbeitsordner offen ist; mehr nicht.
   - Ist die Markierung für eine Sitzung an und fehlt der Schlüssel, ist der Ordner nicht so zu öffnen oder lässt sich die
     Zustandsdatei nicht schreiben, startet die Sitzung nicht. `Starten` endet mit dem Code `entwurf.zustand_fehlt`, vor dem Start des
     Kindes (fail closed). Eine Kennung, die nicht die Form `s-<n>` hat, bekommt keine Datei; auch dann startet die Sitzung nicht.
   - Je Sitzung liegt dort die Datei `<kennung>.json` mit genau `{"fassung": 1, "sitzung": <kennung>, "zustand": "laeuft" | "offen",
     "gruende": [<grund>, …]}`. Der Dienst schreibt sie über eine exklusiv angelegte Seitendatei, `fsync` und `renameat`, mit Modus
     0600. Die Gründe sind die Gründe aus Punkt 3, jeder höchstens einmal, in der Reihenfolge ihres ersten Auftretens.
   - Vor dem Start des Kindes schreibt der Dienst `laeuft` mit leerer Liste. Am Ende des Kindes (Punkt 3) löscht er die Datei, wenn
     jede neue oder geänderte Datei die Marke trägt; sonst schreibt er `offen` mit den Gründen. Scheitert das Löschen oder Schreiben,
     steht auf stderr `wb-dienst: entwurf zustand nicht schreibbar`, und die Sitzung bleibt offen (die Datei sagt dann noch
     `laeuft`, was das Tor ebenso sperrt).
   - Liegt beim Start schon eine Datei derselben Kennung vor (etwa nach einem Neustart ohne Bestand, der die Nummern neu
     vergibt), bleibt sie stehen: Die Sitzung ist von Anfang an offen, ihre Gründe bleiben, eine Datei ohne ihre Form mit dem Grund
     `nicht_lesbar`. Das Ende fügt seine Gründe hinzu und löscht die Datei nie.
   - Beim Start des Dienstes liest er jede Datei des Ordners. Eine Datei mit `laeuft` stammt von einem Dienst, der endete, ohne zu
     markieren (Absturz); der Dienst schreibt sie als `offen` mit dem Grund `dienstende`. Eine Datei, die er nicht lesen kann, gilt als
     `offen`.
   - Solange die Datei einer Sitzung `offen` sagt, trägt der Eintrag der Sitzung in der Liste das Feld `"entwurf": "offen"`; sonst fehlt
     das Feld. Das Export-Tor lehnt dann jeden Push aus dem Arbeitsordner ab (Vertrag `export-tor`, Stufe 17, `et.entwurf_offen`), und
     der Dienst lehnt jede Abnahme einer einzelnen Datei der Sitzung mit `entwurf_offen` ab. Aufheben kann nur ein Mensch mit der
     Abnahme des ganzen Ordners (Punkt 4). Der Bestand trägt das Feld nicht; die Zustandsdatei ist selbst dauerhaft.
2. **Ausgangsstand.** Vor dem Start des Kindes einer Sitzung mit Markierung bildet der Dienst den sha256 jeder Datei des
   Arbeitsordners, die `exporttor::kennzeichnung::ort_von` doku oder quelltext nennt. Die Werte liegen nur im Speicher, nie in einer
   Datei. Der Ordner `.git` wird nicht betreten; der Dienst ruft nie `git` auf, denn dessen Konfiguration gehört dem Agenten. Es gelten
   die Grenzen des Wegs L9 (`arbeitsordner::GRENZEN`: Einträge, Tiefe, Dateien, Bytes je Datei und gesamt). Über einer Grenze hält der
   Dienst keinen Stand: Am Ende gilt jede Datei als neu, und stderr trägt `wb-dienst: entwurf grenze`. Was ein Neustart von diesem Stand
   verliert, deckt die Zustandsdatei (Punkt 1a): Sie steht vor dem Start des Kindes auf `laeuft` (präzisiert am 10.12.2026).
3. **Markieren am Ende des Kindes.** Bei `Kindende`, vor dem Aufräumen der Sitzung, erhält jede neue oder seit dem Start geänderte
   Datei der beiden Arten die Marke als erste Zeile (`exporttor::kennzeichnung::markiere`). Jedes Ende des Kindes führt dorthin: das
   Ende von selbst, `Beenden` und jeder andere Zustand, der den Harness beendet.
   - **Ende des Dienstes (Befund M1).** Endet der Dienst selbst (`aufraeumen`: Abmelden, Update, SIGTERM), markiert er nach dem
     Beenden der Kinder jede Sitzung, deren Kind noch lief, auf demselben Weg, bevor er ihre Ordner aufräumt. Endet der Dienst ohne
     diesen Schritt (Absturz), bleibt die Zustandsdatei auf `laeuft` und wird beim nächsten Start `offen` (Punkt 1a).
   - Lesen und Schreiben nur über Deskriptoren relativ zum zuvor geöffneten Ordner, ohne einem Verweis zu folgen. Eine Datei mit einem
     zweiten harten Link wird wie jede andere über die Seitendatei ersetzt; das löst den Link für diesen Namen, der andere Name behält
     den alten Inhalt. alt: „Eine Datei mit einem zweiten harten Link wird nicht geschrieben.“
   - Eine Datei, die ein Mensch während der laufenden Sitzung abgenommen hat (Punkt 6), bleibt ohne Marke, solange sie genau den
     abgenommenen Inhalt hat; jede spätere Änderung wird wieder markiert (Befund N4).
   - Ersetzen über eine exklusiv angelegte Seitendatei im selben Ordner mit den Rechten der Datei, `fsync` und `renameat`. Der sha256
     wird vor dem Umbenennen gegen den gelesenen Stand und danach gegen den neuen Text geprüft.
   - Jede Datei, die ohne Marke bleibt, ergibt eine Zeile `wb-dienst: entwurf nicht markiert <grund>`, nie mit Pfad oder Inhalt. Gründe:
     `nicht_lesbar`, `kein_text` (nicht UTF-8), `nicht_schreibbar`, `inhalt_geaendert`, `grenze`, `name`, `ordner`, `plattform`.
   - **Kein stiller Sprung (Befund H1 c).** Der Gang am Ende überspringt nichts ohne Grund: Ein Name, der nicht UTF-8 ist, ist `name`
     (für jede Art von Eintrag, weil seine Art von doku oder quelltext nicht feststeht); ein Eintrag, den `statat` nicht liest, und ein
     Unterordner, der sich nicht öffnen lässt (etwa Modus 000), sind `nicht_lesbar`; eine Datei, die sich nicht öffnen lässt, ebenso.
     Jede Grenze von `arbeitsordner::GRENZEN` am Ende (Einträge eines Ordners, Tiefe, Zahl der Dateien, Bytes gesamt, Bytes je Datei)
     ist `grenze`. Was hinter einer Grenze liegt, bleibt ohne Marke; darum gilt der ganze Ordner als offen.
   - **Offen statt still (Befund H1 b).** Bleibt am Ende auch nur ein Grund, schreibt der Dienst die Zustandsdatei der Sitzung als `offen`
     mit allen Gründen (Punkt 1a). Ohne Grund löscht er sie. alt: „Jede Datei, die ohne Marke bleibt, ergibt eine Zeile … nie mit Pfad
     oder Inhalt.“ ohne Folge über die Zeile hinaus.
   - Verweise, FIFOs, Sockets, Geräte und `.git` sind kein Ergebnis und kein Grund; der Dienst öffnet und folgt ihnen nie.
   - Der Dienst schreibt keine Zeile in die Kette (siehe OPEN).
4. **Ereignis `Abnahme`.** `{"art": "Abnahme", "sitzung": <id>, "pfad": <Pfad unter dem Arbeitsordner>, "inhalt": <sha256>}`, genau
   diese Felder. `inhalt` ist der sha256 der Datei, wie der Mensch sie gesehen hat, mit der Marke. Die Ansicht schickt nie einen
   Nachweis; die Felder von DI-L6 Punkt 4, die benennen würden, wer entscheidet, bleiben `feld_verboten`.
   - **Abnahme des ganzen Ordners (neu, 10.12.2026).** `pfad` `"."` nennt den ganzen Arbeitsordner einer Sitzung mit Zustand `offen`
     (Punkt 1a). `inhalt` ist dann der sha256 der Zustandsdatei, wie der Mensch sie mit ihren Gründen gesehen hat. Die Stelle bekommt
     diesen sha256 als `inhalt` und schreibt `entwurf.abgenommen` darüber; der Vorgang ist derselbe.
   - DI-E5 Punkt 4 erhält die Zeile `Abnahme` mit denselben Urteilen wie `Freigabe`:

     | Art | ohne `lauf`, `dienst.sock` | ohne `lauf`, lokal | mit `lauf`, `dienst.sock` | mit `lauf`, lokal ohne `lauf.stelle` | mit `lauf`, lokal mit `lauf.stelle` |
     |---|---|---|---|---|---|
     | `Abnahme` | `freigabe_nur_lokal` | `stelle_nicht_erreichbar` | `freigabe_nur_lokal` | `stelle_nicht_erreichbar` | angenommen |

   - Die Liste des lokalen Wegs mit `lauf.stelle` nennt damit `Abnahme` (Fall `die5_liste_lokal_stelle`, Erwartung mit dem Eintrag
     `Abnahme`). alt: „`Freigabe` steht nur in der Liste des lokalen Wegs, und nur mit dem Kanal zur Stelle.“ Das gilt jetzt für
     `Freigabe` und `Abnahme`.
5. **Prüffolge der Abnahme**, jede Ablehnung nur an den Absender, in dieser Reihenfolge:
   `feld_verboten` (ein Feld von DI-L6 Punkt 4; das prüft die Schleife für jedes Ereignis vor der Weiche, wie bei `Freigabe`),
   `ereignis_ungueltig` (Form), `pfad_ungueltig` (leer, mehr als
   4096 Byte oder 64 Glieder, ein Glied leer, `.` außer als ganzer `pfad`, `..` oder `.git`, keine Datei von doku oder quelltext),
   `sitzung_unbekannt`, `fremder_kundenraum`, dann für eine Datei `entwurf_offen` (der Ordner der Sitzung ist offen, Punkt 1a),
   `nicht_lesbar` (fehlt, Verweis, keine reguläre Datei), `grenze` (die Datei ist größer als 1 048 576 Byte plus die Länge der Marke
   mit ihrem Zeilenende), für den ganzen Ordner `nicht_lesbar` (keine Zustandsdatei oder nicht lesbar) und `entwurf_laeuft` (Zustand
   `laeuft`: das Kind läuft noch); danach für beide `inhalt_geaendert` (anderer sha256), `abnahme_offen` (dieselbe Datei mit demselben
   Inhalt wartet schon), `stelle_nicht_erreichbar`, `konto_ohne_person`, `schluessel_fehlt`.
   alt: „`ereignis_ungueltig` (Form), `pfad_ungueltig` (… `.`, `..` oder `.git` …), `sitzung_unbekannt`, `fremder_kundenraum`,
   `nicht_lesbar` (fehlt, Verweis, keine reguläre Datei, zweiter Link), `inhalt_geaendert` …“. Befund N1 (ein Feld von DI-L6
   Punkt 4 sei `ereignis_ungueltig`) trifft den Bau nicht: Die Prüfung der Schleife (`VERBOTEN` in `dienst.rs`) kommt vorher und
   umfasst diese Felder; der Fall `ein_feld_des_entscheiders_ist_ein_fehler` belegt es. Eine Datei an der Grenze, die erst mit der
   Marke darüber kam, ließ sich nie abnehmen (Befund N2).
   Eine Datei mit zweitem Link lässt sich jetzt abnehmen: Das Entfernen der Marke ersetzt sie über die Seitendatei (Punkt 3).
   Eine Abnahme ist auch möglich, während das Kind noch läuft; sie gilt dann für genau den abgenommenen Inhalt (Punkt 3, Befund N4).
   Danach fragt der Dienst auf `stelle-mensch` den Vorgang `entwurf.abnehmen` mit genau `inhalt` und `nachweis`. Der Nachweis ist
   `h1` des gemessenen Kontos über die Herausforderung von Vertrag `stelle` Abschnitt 17.2, wie bei `mcp.entscheiden` (DI-L6).
6. **Antwort.** Antwortet die Stelle `abgenommen` mit demselben `inhalt`, nimmt der Dienst die Marke aus der Datei, solange sie noch
   diesen sha256 hat (Weg wie Punkt 3). Dann geht die Nachricht
   `{"t": <ms>, "art": "Abgenommen", "sitzung": <id>, "pfad": <Pfad>, "inhalt": <sha256>}` an den Absender.
   - Scheitert das Entfernen, ist die Abnahme trotzdem protokolliert. Der Absender erhält die Ablehnung
     `{"grund": <grund>, "abgenommen": true}`.
   - Steht nach dem Entfernen noch eine Marke in der ersten Zeile, die `exporttor::kennzeichnung::erste_zeile_ist_marke` erkennt (etwa
     nach einem Kommentarzeichen), ist das `{"grund": "marke_bleibt", "abgenommen": true}`, nie `Abgenommen` (Befund N3). Grund: Stufe 17
     des Tors sperrt die Datei dann weiter.
   - Für den ganzen Ordner löscht der Dienst nach `abgenommen` die Zustandsdatei, solange sie noch den sha256 `inhalt` hat, und schickt
     `Abgenommen` mit `pfad` `"."`. Hat sie inzwischen einen anderen Inhalt, bleibt sie, und der Absender erhält
     `{"grund": "inhalt_geaendert", "abgenommen": true}`. Danach fehlt das Feld `entwurf` in der Liste.
   - Eine Ablehnung der Stelle ist `stelle_abgelehnt` mit ihrem `code`, eine Antwort in anderer Form `stelle_antwort_ungueltig`.
7. **Andere Systeme als Unix.** Es gibt noch keine Markierung. Seit dem 10.12.2026 liest der Dienst dort keine Pflichtendatei, weder
   am festen Ort noch im Prüfbau; die Markierung ist aus (Punkt 1). Wäre sie an, startete eine Sitzung nicht, weil der Ordner aus
   Punkt 1a nicht nach Besitzer und Modus geprüft werden kann (`entwurf.zustand_fehlt`). Eine Abnahme endet mit dem Grund
   `plattform`. Kein stiller Erfolg. alt: „Am Ende steht `wb-dienst: entwurf nicht markiert plattform` …“
8. **Prüfmittel.** `rust/crates/dienst/tests/entwurf.rs` (an, aus, Abnahme mit Nachweis, Ablehnungen, Zustand `offen`, Abnahme des
   Ordners, Ende des Dienstes mit laufendem Kind), die Unit-Tests in `rust/crates/dienst/src/dienst/entwurf/tests.rs` (je ein Test für
   jeden Umgehungsweg des Befunds H1: zweiter harter Link, Datei mit Modus 000, Ordner mit Modus 000, Name nicht UTF-8, Inhalt nicht
   UTF-8, Datei über 1 MiB, Grenzen der Einträge, der Tiefe, der Dateien und der Bytes einschließlich eines Füllordners `aaa`; dazu M3,
   N1 bis N4), `weiche.rs` (`tabelle_von_di_e5`, `listen_der_faelle`) und `startdatei.rs` (`lauf_pflichten_optional_und_absolut`,
   `lauf_entwurf_optional_und_absolut`).

### OPEN des Nachtrags 08.12.2026

1. Eine Kettenzeile des Dienstes für „markiert“, für den Zustand `offen` und für die Gründe von `pflichten ungueltig` fehlt; heute
   steht nur die stderr-Zeile (Entscheid des Vertragsinhabers, 10.12.2026). Sie kommt als neue Zeilenart in Vertrag `protokollzeile`.
   Die Abnahme selbst schreibt die Stelle.
2. Geschlossen am 10.12.2026: Der ausgelieferte Bau liest nur `/etc/werkbank/pflichten.json` (Punkt 1). Offen (Inhaber: Paket, Entscheid
   des Vertragsinhabers, 10.12.2026): wer `/etc/werkbank/pflichten.json` mit welchem Besitzer anlegt, wer den Ordner von
   `lauf.entwurf` (Besitzer das Konto des Dienstes, Modus 0711) anlegt und den Schlüssel in die Startdatei schreibt, und wer den
   Pfad der Zustandsdatei je Sitzung als `entwurf` in `hook.json` schreibt (Vertrag `export-tor`, Abschnitt 10.3, OPEN 23 und 35).
   Vorschlag: das Paket wie `vorgabe.json` (Vertrag des Pakets). alt: „Wer `lauf.pflichten` setzt,
   ist offen. Vorschlag: der Starter nach Vertrag `start` mit dem Pfad der Pflichtendatei des Tors.“
3. Unter Windows fehlt die Markierung (Deskriptorweg in `src/sys/windows.rs`: Öffnen relativ zu einem Ordnergriff ohne Verweise,
   `FILE_FLAG_OPEN_REPARSE_POINT`, Umbenennen per Griff).
4. Die nackte erste Zeile von `markiere` bricht den Bau einer Quelltextdatei. Vorschlag: das Kommentarzeichen je Endung davor;
   `erste_zeile_ist_marke` erkennt diese Formen schon.
5. Eine Lücke bleibt, wenn der Agent vor dem Ende seiner Sitzung pusht: Dann trägt der gepushte Stand keine Marke.
6. Das Markieren läuft synchron in der Schleife, begrenzt durch die Grenzen. alt: „Dateinamen, die nicht UTF-8 sind, werden
   übersprungen.“ Seit dem 10.12.2026 sind sie der Grund `name` (Punkt 3).
7. Die Anzeige des Zustands `offen` und die Abnahme des ganzen Ordners in der Ansicht fehlen (Vertrag `seite`). Bis dahin zeigt nur das
   Feld `entwurf` der Liste den Zustand.
8. Der Aufruf des Export-Tors ohne `hook.json` (Betrieb `export`) kennt die Zustandsdatei nicht; dort sperrt nur die Marke je Datei
   (Vertrag `export-tor`, OPEN 35).
9. Unter Windows gibt es weder Markierung noch Zustand (OPEN 3); die Pflichtendatei wird dort nicht gelesen (Punkt 7).
10. Arbeiten Agent und Dienst unter demselben Konto, schützen die Rechte die Zustandsdatei nicht; dann schützt sie nur der Einschluss.
    Der Hook erkennt diesen Fall am Besitzer des Ordners und sperrt (Vertrag `export-tor`, Abschnitt 10.3).
11. Die Kennung `s-<n>` beginnt nach einem Neustart ohne Bestand wieder bei 1. Eine neue Sitzung erbt dann den offenen Zustand einer
    alten gleicher Kennung (Punkt 1a, fail closed); abnehmen lässt er sich nur, solange die Sitzung bekannt ist. Eine offene Datei
    einer Sitzung, die der Dienst nicht mehr kennt, kann nur das Konto des Dienstes entfernen. Vorschlag: die Kennung des Starts
    (`startkennung`) als Dateiname.

## Nachtrag 09.12.2026: Arbeitskopie unter Windows (Entscheide des Inhabers, 09.12.2026)

Grundlage ist der Nachtrag 03.12.2026 „Arbeitskopie nach E4“. Dieser Nachtrag bildet seine Punkte 4 und 5 unter Windows ab. Die Codes,
die Zustände, die Fehlerfolgen (Punkt 6) und die Fälle von Punkt 2 bis 3a bleiben gleich. Der Code steht in `src/sys/windows.rs`
(Modul `arbeitskopie`); die Schritte sind in `src/arbeitskopie.rs` ein Kern über die Naht `Ablage` (`anwenden_kern`), den Unix und Windows
teilen. Unter Windows lehnt der Dienst damit kein `Starten` mehr wegen der Arbeitskopie ab. alt: „Windows: `anwenden` gab immer
`ebenen.datei_schreiben`.“

1. **Pfad.** Der Pfad der Datei hat die Form `/…` (Abschnitt 21 Punkt 10) und enthält nie einen Doppelpunkt. Ein Pfad mit `:` ist
   `ebenen.datei_unsicher`, damit kein Pfad einen Datenstrom öffnet. Ein Pfad, der mit `\` oder mit zwei Trennern (`//`, `/\`) beginnt,
   ist ebenso `ebenen.datei_unsicher` (Nachtrag 10.12.2026): Windows liest ihn als Freigabe (UNC; das System sendete die Anmeldung des
   Kontos an den Server) oder als Gerätepfad (`//?/GLOBALROOT/…`), nie als Pfad auf dem Laufwerk des Arbeitsordners.
   Der Name der Datei muss ein einfaches Glied sein: kein `\`, kein `:`,
   kein `.` oder Leerzeichen am Ende und kein Gerätename (`CON`, `NUL`, `COM1` bis `COM9` und die übrigen, auch mit Endung). Sonst
   `ebenen.datei_unsicher`.
2. **Ordner (Gegenstück zu Punkt 4, erster Strich).** Der Dienst öffnet den Ordner mit seinem Pfad, ohne einem Reparse-Punkt am letzten
   Glied zu folgen, und prüft, dass er ein Ordner und kein Reparse-Punkt ist (Symlink, Junction und Einhängepunkt sind
   `ebenen.datei_unsicher`). Er öffnet ihn danach noch einmal relativ zum ersten Griff, ohne Sicherungsabsicht
   (`FILE_OPEN_FOR_BACKUP_INTENT`), und hält diesen Griff ohne `FILE_SHARE_DELETE`, bis die Arbeitskopie fertig ist: Niemand benennt,
   verschiebt oder löscht den Ordner in dieser Zeit. Ohne Sicherungsabsicht entscheidet die Liste des Ordners, nie ein Sicherungsrecht
   eines erhöhten Kontos. Zwischenglieder des Pfads folgen wie unter Unix (`O_NOFOLLOW` gilt dort nur dem letzten Glied; Entscheid E1).
   Nachtrag 11.12.2026: Das erste Öffnen verlangt kein Recht; sein Griff dient nur der Prüfung (Ordner, kein Reparse-Punkt) und als
   Wurzel. Die Rechte verlangt das zweite Öffnen: `READ_CONTROL`, `FILE_LIST_DIRECTORY`, `FILE_TRAVERSE` und `FILE_READ_ATTRIBUTES`. Ein
   Ordner, dessen Liste der eigenen SID eines davon verweigert, ist `ebenen.datei_unsicher`, auch wenn der verweigernde Eintrag die Regel
   der Liste besteht. Ein Name, den das System beim ersten Öffnen ablehnt (etwa mit `?`), ist `ebenen.datei_unsicher`, nicht „fehlt“.
   - **Besitzer (Entscheid E2).** Der Besitzer des Ordners ist die eigene SID, `SYSTEM` (`S-1-5-18`) oder die Administratoren
     (`S-1-5-32-544`). Unter Unix gibt es keine Prüfung des Besitzers, weil dort der Besitzer den Modus ändert und root alles darf; unter
     Windows darf der Besitzer die Liste immer ändern.
   - **Liste (Gegenstück von „für Gruppe und andere nicht beschreibbar“).** Die Liste ist vorhanden (eine fehlende Liste erlaubt jedem alles
     und ist unsicher). Jeder Eintrag ohne `INHERIT_ONLY_ACE` ist entweder ein verweigernder Eintrag (er nimmt nur weg) oder ein
     erlaubender Eintrag vom Typ 0. Ein erlaubender Eintrag mit einem Recht aus `FILE_ADD_FILE`, `FILE_ADD_SUBDIRECTORY`,
     `FILE_DELETE_CHILD`, `DELETE`, `WRITE_DAC`, `WRITE_OWNER`, `GENERIC_ALL` oder `GENERIC_WRITE` nennt nur die eigene SID, `SYSTEM`
     oder die Administratoren (die Gegenstücke von root). Ein Eintrag eines anderen Typs ist unsicher. Ein Eintrag, der nur für das gilt,
     was unter dem Ordner entsteht, zählt nicht (Entscheid E7): Er gilt nicht für den Ordner, und die Nebendatei entsteht mit einer
     eigenen geschützten Liste (Punkt 4), so dass kein vererbender Eintrag je für sie gilt. alt: „die Nebendatei bekommt eine eigene
     geschützte Liste“; sie bekam die Liste erst nach dem Anlegen, und in der Lücke galten die vererbten Einträge (Gegenlese 10.12.2026).
     Ein Ordner mit `Users (RX)` ist sicher; ein Ordner mit `Users (W)`, `Users (M)` oder `Everyone (F)` ist
     `ebenen.datei_unsicher`.
3. **Datei (Gegenstück zu Punkt 4, zweiter Strich).** Der Dienst öffnet die Datei mit `NtCreateFile` relativ zum gehaltenen Ordner
   (`RootDirectory`), mit `FILE_OPEN` und `FILE_OPEN_REPARSE_POINT`, ohne einem Reparse-Punkt zu folgen, mit der Freigabe `READ`, `WRITE`
   und `DELETE` (Entscheid E6; Parität: ein fremder Leser sperrt den Start nicht). Die Statuswerte `STATUS_OBJECT_NAME_NOT_FOUND` und
   `STATUS_OBJECT_PATH_NOT_FOUND` sind „fehlt“ (Punkt 2c); jeder andere Fehlstatus ist `ebenen.datei_unsicher`, auch ein Ordner, ein
   fehlendes Recht oder eine Freigabeverletzung. Was der Dienst liest, ist der geprüfte Griff:
   - kein Reparse-Punkt (Symlink, Junction, Einhängepunkt, `AF_UNIX`-Eintrag), kein Ordner, kein Gerät;
   - der letzte Name des normalisierten Namens des Griffs ist der gefragte Name, ohne Rücksicht auf Groß- und Kleinschreibung (Entscheid
     E3). So ist ein Kurzname (8.3) `ebenen.datei_unsicher`: Ohne die Prüfung bekäme die neue Datei den Kurznamen als langen Namen;
   - der Besitzer ist die eigene SID (auch die Administratoren als Besitzer sind `ebenen.datei_unsicher`), die Liste ist geschützt, jeder
     erlaubende Eintrag nennt nur die eigene SID, und sie hat mindestens Lesen und Schreiben (die Regel, mit der die Markerdatei den Modus
     0600 abbildet). Eine Liste mit `Users (R)`, eine nicht geschützte Liste und eine Liste mit nur Lesen für die eigene SID sind
     `ebenen.datei_unsicher`;
   - Der Dienst liest höchstens 65 537 Byte (die Grenze von DI12 Punkt 3 und ein Byte mehr); eine größere Datei lehnt der Lader ab (Punkt 2b).
   Die Anzahl der Verknüpfungen prüft der Dienst nicht (Entscheid E4; Parität mit Unix): Geschrieben wird nie durch den Namen, sondern in
   eine neue Datei; ein zweiter Name behält die alten Bytes.
4. **Schreiben (Gegenstück zu Punkt 5).** Die Nebendatei heißt `.<Name der Datei>.neu.<pid>`. Der Dienst legt sie mit `FILE_CREATE` relativ
   zum gehaltenen Ordner an, mit der Freigabe 0 und mit `DELETE`, `WRITE_DAC` und `WRITE_OWNER` (Nachtrag 11.12.2026: dazu nur
   `FILE_GENERIC_WRITE`, das `READ_CONTROL` für das Rücklesen enthält; `FILE_READ_ATTRIBUTES` und ein eigenes `READ_CONTROL` entfallen, kein
   Schritt brauchte sie). Beim Anlegen trägt `NtCreateFile` eine
   Sicherheitsbeschreibung (`ObjectAttributes.SecurityDescriptor`): Besitzer die eigene SID, eine geschützte Liste mit genau einem
   Eintrag, voller Zugriff für die eigene SID. Die Nebendatei hat diese Liste vom ersten Augenblick an, nie die vererbte Liste des
   Ordners (das Gegenstück des Modus 0600 von `openat` mit `O_CREAT`). alt: „mit der Freigabe 0 (niemand öffnet sie, bis ihre Liste
   gesetzt ist)“. Das galt nicht: Die Freigabe 0 sperrt nur Öffnungen mit Datenzugriff, nicht `READ_CONTROL`, `WRITE_DAC`, `WRITE_OWNER`
   oder `FILE_WRITE_ATTRIBUTES`, und ein Griff aus der Lücke bliebe nach dem Setzen der Liste gültig (Gegenlese 10.12.2026, Befund 1).
   Eine bestehende Nebendatei, auch ein toter Link, lässt das Anlegen scheitern (`ebenen.datei_schreiben`) und bleibt unberührt. Danach
   setzt er Besitzer und Liste noch einmal gleich und liest beides zurück (das Gegenstück von `fchmod` mit Rücklesen).
   Er schreibt die Bytes, sichert sie mit
   `FlushFileBuffers` und ersetzt die Datei am Griff der Nebendatei mit `NtSetInformationFile` und `FileRenameInformationEx`
   (`FILE_RENAME_REPLACE_IF_EXISTS` und `FILE_RENAME_POSIX_SEMANTICS`, `RootDirectory` der gehaltene Ordner, der neue Name nur der Name):
   ein Schritt; ein Leser sieht die alte oder die neue Datei. `SetFileInformationByHandle` macht aus dem Namen vor dem Aufruf einen vollen
   Pfad im aktuellen Ordner; mit `RootDirectory` scheitert das Umbenennen dort. Ein Reparse-Punkt unter dem Namen wird selbst ersetzt,
   nie verfolgt. Danach sichert er den Griff der umbenannten Datei (Entscheid E5; `FlushFileBuffers` an einem Ordnergriff gibt es nicht).
   - Scheitert ein Schritt vor dem Umbenennen, markiert der Dienst die Nebendatei an ihrem Griff zum Löschen (`FileDispositionInfo`); sie
     geht, wenn der Griff schließt. Kein Name und kein Pfad entfernt sie. Die alte Datei bleibt unverändert, und im Ordner bleibt im
     Regelfall keine Restdatei. Das Ergebnis ist `ebenen.datei_schreiben`. Scheitert auch der Löschvermerk selbst, bleibt die Nebendatei
     im Ordner; ein späterer Lauf mit derselben pid scheitert dann beim Anlegen (`ebenen.datei_schreiben`, fail closed). Nachtrag
     10.12.2026: `loeschen_vermerken` meldet, ob das System den Vermerk nahm. Der Dienst hat danach keinen sicheren zweiten Weg (ein Löschen
     über den Namen träfe, was ein anderer Prozess unter den Namen gelegt hat), das Ergebnis bleibt `ebenen.datei_schreiben`. Die Restdatei
     ist harmlos: Besitzer und geschützte Liste sind von ihrem Anlegen an nur der eigene Nutzer, kein Leser öffnet den Namen der
     Nebendatei, der Dienst lehnt nach dem Fehler jeden Start bis zu seinem Neustart ab und schreibt die Kopie nicht mehr, und ein Dienst
     mit anderer pid schreibt neben ihr.
   - Scheitert nur die Sicherung nach dem Umbenennen, ist das Ergebnis `ebenen.datei_schreiben` ohne Löschvermerk: Die Datei ist dann schon
     die neue Datei.
   - Ist die Zieldatei in einem anderen Prozess offen, ohne `FILE_SHARE_DELETE` freizugeben, oder trägt sie das Attribut „schreibgeschützt“,
     scheitert das Umbenennen: `ebenen.datei_schreiben`, die alte Datei bleibt, die Nebendatei geht (fail closed). Unter Unix gelänge das
     Umbenennen; das ist eine Abweichung. Auf einem Dateisystem ohne POSIX-Umbenennen (FAT, exFAT) scheitert der Aufruf ebenso. Ein
     Name über 255 Zeichen mit dem Anhang der Nebendatei lässt das Anlegen scheitern: `ebenen.datei_schreiben`, wie `ENAMETOOLONG`.
5. **Nichts auf stderr oder stdout.** Der Windows-Teil schreibt nichts dorthin (Prüfung der Quelle in `src/sys/windows.rs`, Fall W-T25).
6. **`unsafe`.** Drei neue Blöcke im Produktcode von `src/sys/windows.rs`, jeder mit `// SAFETY:`: `NtSetInformationFile` zum
   Umbenennen (in `nt_info_setzen`), `SetFileInformationByHandle` für den Löschvermerk und `GetFileInformationByHandleEx`
   (`FileNormalizedNameInfo`) für den Namen; im Testcode ein weiterer (`GetShortPathNameW` in `kurzname`). Geändert, nicht neu: der Aufruf
   von `NtCreateFile` (jetzt `nt_oeffnen` mit der Freigabe, der Anlage, der Sicherheitsbeschreibung beim Anlegen und dem Status als
   Ergebnis), das Lesen der Einträge einer Liste (liest zusätzlich die Flags eines Eintrags) und der Bau der Liste der eigenen SID (aus
   `liste_eigen_setzen` nach `liste_eigen_bauen` verschoben, damit das Anlegen dieselbe Liste nimmt).
   Keine neue Abhängigkeit und keine neue
   DLL (`ntdll` ist schon gebunden).
   Berichtigt 10.12.2026: `FileNormalizedNameInfo` ist die Klasse 24 von `FILE_INFO_BY_HANDLE_CLASS`, nicht 48; mit 48 lehnte der Aufruf jeden Griff ab, jede Datei galt als unsicher (fail closed), und VM-Belege der Arbeitskopie vor dieser Berichtigung sind neu zu messen.
7. **Fälle des Baus.** Linux (`src/arbeitskopie.rs`, unter jedem System übersetzt): die Kerntests `kern_missing_folder_writes_nothing`,
   `kern_missing_file_writes_nothing`, `kern_same_bytes_call_no_replace`, `kern_version_1_and_invalid_file_call_no_replace`,
   `kern_loader_error_passes_its_code`, `kern_new_bytes_go_with_the_side_name`, `kern_errors_of_the_seam_pass_unchanged`,
   `kern_path_without_parent_or_name_is_unsafe` und `kern_person_reaches_the_loader`; die Unix-Tests bleiben unverändert. Windows
   (`src/sys/windows.rs`, Modul `arbeitskopie`, Tests `w_t1` bis `w_t28` und `w_o1`): die Fälle von Punkt 1 bis 4, die Fälle von
   `regelebenen` 15.14 über die Arbeitskopie und die Messung der Liste eines Ordners, den die Standardbibliothek anlegt. Nach der
   Gegenlese (10.12.2026) dazu: `w_t10` mit dem Besitzer des Ordners (`Users` unsicher, Administratoren sicher), `w_t11` meldet
   `W-T11|nicht_aussagekraeftig`, wenn schon das erste Öffnen des Ordners scheitert, `w_t21` mit Freigabe- und Gerätepfaden, `w_t26`
   (die Nebendatei hat beim Anlegen nur die eigene Liste, auch unter einem vererbenden Eintrag `Users (OI)(CI)(IO)(M)`) und `w_t27` (die
   Regeln der Ordnerliste ohne System: Besitzer, fehlende Liste, verweigernder Eintrag, anderer Typ, Schreibrechte für `SYSTEM` und die
   Administratoren, Eintrag ohne SID, `INHERIT_ONLY_ACE` mit und ohne schreibendes Recht). Nachtrag 10.12.2026: `w_t26` prüft, dass das
   System den Löschvermerk nimmt; `w_t28` (ein Löschvermerk an einem Griff ohne `DELETE` meldet das Scheitern, die Restdatei hat nur die
   eigene Liste, ein Lauf mit derselben pid scheitert ohne sie oder die Datei zu ändern, ein Lauf mit anderer pid schreibt die Datei neben
   ihr). Nachtrag 11.12.2026 (Mutanten des Windows-Teils): `w_t23` mit einem Ordnerpfad über 4 200 Zeichen (der normalisierte Name
   braucht den ganzen Puffer von `name_stimmt`); `w_t29` (das erste Öffnen allein: Datei, Ordnerlink und Junction unsicher, ein Name mit
   `?` unsicher und nicht „fehlt“, ein fehlender Ordner `None`); `w_t30` (ein Ordner, der der eigenen SID `FILE_TRAVERSE` verweigert, ist
   unsicher); `w_t31` (ein Dateilink mit Besitzer und Liste der eigenen SID ist unsicher); `w_t32` (das Ersetzen lehnt einen schlechten
   Namen oder Nebennamen selbst ab und legt nichts an); `flaggen_ohne_gemeinsames_bit` (die Flaggen jedes mit `|` gebauten Worts haben
   kein gemeinsames Bit; dafür stehen die Mutanten „`|` durch `^`“ als gleichwertig in `mutants/dienst.liste`).
8. **Weiter offen.** Fortsetzen und Wiederbeleben (`dienst.rs`), `Loeschen` mit Gespräch (`gespraeche.rs`) und die Startdatei mit DI1a unter
   Windows sind nicht Teil dieses Nachtrags; ebenso `lauf.bestand`, der Helfer der Ebenen, die Firmenvorgabe und die Rückfallliste (Abschnitt 21,
   Nachtrag-Punkte 4 und 6).

## Nachtrag 10.12.2026: Eigner der Startdatei unter Windows (DI1a; Entscheide des Orchestrators, 10.12.2026)

Grundlage ist der Nachtrag 30.11.2026 „Eigner der Startdatei (DI1a)“. Dieser Nachtrag bildet seine Punkte 1 bis 5 unter Windows ab und
ersetzt dort Punkt 6. Bisher las der Dienst unter Windows die Startdatei mit `File::open`, ohne zu prüfen, wer sie schreiben kann. Die
Exitcodes, die Reihenfolge (6 für Punkt 1, dann 2 für den Inhalt, dann 6 für die Eltern, nur ohne Prüfmodus) und die festen Gründe
bleiben gleich. Der Code steht in `src/sys/windows.rs`, Modul `startdatei_eigner`; `startdatei::lesen` ruft ihn unter Windows auf
(Kurzform 3 von `tests/sys_regel.rs`).

1. **Die Regel an einer Stelle** (Gegenstück zu Punkt 3): `startdatei_eigner::sicher` in `src/sys/windows.rs`. Sie prüft Besitzer und
   Zugriffsliste eines Eintrags je nach Stelle (Datei, eigener Ordner, Elternordner):
   - **Besitzer (Gegenstück zu „root oder der effektive Nutzer“).** Die eigene SID, `SYSTEM` (`S-1-5-18`) oder die Administratoren
     (`S-1-5-32-544`). Für einen Elternordner zählt zusätzlich `NT SERVICE\TrustedInstaller`
     (`S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464`) wie `SYSTEM`, für die Datei und ihren eigenen Ordner nicht
     (Entscheid A1). Grund: Unter Windows 10 und 11 gehört die Wurzel `C:\` diesem Konto (hergeleitet; misst W-S1). Ohne die Ausnahme
     wäre jeder Pfad auf dem Systemlaufwerk unsicher. Unter Windows darf der Besitzer die Liste immer ändern; darum zählt der Besitzer
     auch dort, wo Unix nur den Modus prüft.
   - **Liste (Gegenstück zu `st_mode & 022` ist 0).** Die Liste ist vorhanden (eine fehlende Liste erlaubt jedem alles und ist
     unsicher). Jeder Eintrag ohne `INHERIT_ONLY_ACE` ist ein verweigernder Eintrag (er nimmt nur weg) oder ein erlaubender Eintrag vom
     Typ 0; ein Eintrag eines anderen Typs ist unsicher. Ein erlaubender Eintrag mit einem schreibenden Recht nennt nur die eigene SID,
     `SYSTEM`, die Administratoren oder `OWNER RIGHTS` (`S-1-3-4`; seine Rechte hat der Besitzer, und der ist geprüft). Ein Eintrag, der
     nur für das gilt, was darunter entsteht, zählt nicht (wie Entscheid E7 der Arbeitskopie). `TrustedInstaller` zählt nur als
     Besitzer: Ein erlaubender Eintrag für ihn mit einem verbotenen Recht ist auch an einem Elternordner unsicher. Pfade unter
     `C:\Windows` und `C:\Program Files` sind darum nicht möglich (fail closed).
   - **Schreibende Rechte für die Datei und ihren eigenen Ordner:** `FILE_WRITE_DATA`/`FILE_ADD_FILE` (0x2), `FILE_APPEND_DATA`/
     `FILE_ADD_SUBDIRECTORY` (0x4), `FILE_DELETE_CHILD` (0x40), `FILE_WRITE_ATTRIBUTES` (0x100), `DELETE`, `WRITE_DAC`, `WRITE_OWNER`,
     `GENERIC_ALL`, `GENERIC_WRITE`.
   - **Elternordner (Gegenstück der Sticky-Regel).** Andere dürfen anlegen (`FILE_ADD_FILE`, `FILE_ADD_SUBDIRECTORY`, auch
     `GENERIC_WRITE`), aber nicht `FILE_DELETE_CHILD`, `DELETE`, `WRITE_DAC`, `WRITE_OWNER` oder `GENERIC_ALL`. Ohne `DELETE` an einem
     Eintrag und ohne `FILE_DELETE_CHILD` an seinem Elternordner kann kein anderer einen Bestandteil des Weges umbenennen oder entfernen;
     jeder Bestandteil wird so geprüft, die Wurzel des Laufwerks lässt sich nicht umbenennen. So gilt `C:\` mit der Standardliste
     (`Authenticated Users` nur `AD` und vererbend `M`) als sicher, ein Ordner, der darunter angelegt wird und `Ändern` erbt (etwa
     `C:\t`), nicht (hergeleitet; misst W-S1). Anders als unter Unix (ein Sticky-Ordner, der nicht root gehört, ist unsicher) darf ein
     Elternordner, in dem andere anlegen dürfen, auch der Person gehören: Die Person steht dem Dienst gleich.
2. **Datei und eigener Ordner, vor dem ersten Byte** (Gegenstück zu Punkt 1). Der Dienst macht den Pfad absolut; ein Bestandteil `..`
   ist unsicher (`Pfad mit ..`). Ein Pfad, der danach kein Laufwerk mit Wurzel hat (`C:x\start.json`, `C:start.json`: relativ zum
   aktuellen Ordner dieses Laufwerks), ist nicht lesbar (Exit 2); seine wörtlichen Eltern wären nicht seine Eltern. Er öffnet den Ordner mit seinem Pfad, ohne einem Reparse-Punkt am letzten Glied zu folgen, dann noch
   einmal relativ zu diesem Griff ohne Sicherungsabsicht (`FILE_OPEN_FOR_BACKUP_INTENT`), und hält diesen Griff ohne
   `FILE_SHARE_DELETE`, bis die Datei gelesen ist. Die Datei öffnet er mit `NtCreateFile` relativ zum gehaltenen Ordner, mit
   `FILE_OPEN_REPARSE_POINT` und `FILE_NON_DIRECTORY_FILE`, Freigabe Lesen, Schreiben und Löschen. Besitzer und Liste kommen aus den
   Griffen; gelesen wird nur aus dem Griff der Datei. Danach öffnet er den Ordnerpfad noch einmal ohne Folgen und vergleicht
   Volume-Seriennummer und Datei-ID mit dem gehaltenen Griff (Gegenstück zu `lstat` = `fstat`); ungleich ist `Ordner getauscht`.
   Diesen Vergleich prüft nur ein direkter Fall; ein Tausch zwischen dem Öffnen und dem Vergleich lässt sich im Fall nicht bauen
   (wie unter Unix).
   Reihenfolge wie unter Unix: Ordner öffnen, Datei öffnen, dann Ordner, Art der Datei, Datei und Tausch.
3. **Was welcher Code ist** (Gegenstück zu Punkt 5):
   - Exit 2 „Startdatei nicht lesbar“: der Ordner oder die Datei fehlt (`ERROR_FILE_NOT_FOUND`, `ERROR_PATH_NOT_FOUND`,
     `STATUS_OBJECT_NAME_NOT_FOUND`, `STATUS_OBJECT_PATH_NOT_FOUND`), ein Recht fehlt (`STATUS_ACCESS_DENIED`), jeder andere Fehler
     beim Öffnen, eine Datei an der Stelle des Ordners (wie `O_DIRECTORY` unter Unix), ein Pfad ohne Namen (`C:\`) und ein Pfad ohne
     Laufwerk mit Wurzel (Punkt 2).
   - Exit 6 `Verweis`: ein Reparse-Punkt als Ordner (Symlink, Junction, Einhängepunkt) oder als Datei, außer einem `AF_UNIX`-Eintrag;
     auch ein Ordner-Symlink oder eine Junction an der Stelle der Datei (wie `ELOOP` unter Unix).
   - Exit 6 `keine regulaere Datei`: ein Ordner, ein Gerät, ein `AF_UNIX`-Eintrag und ein Name, der kein einfaches Glied ist (ein
     Datenstrom `name:x`, ein Gerätename wie `CON`, ein `.` oder Leerzeichen am Ende).
   - Exit 6 mit den Gründen für Ordner, Datei, Tausch und Eltern wie unter Unix. Eine Liste, die sich nicht lesen lässt, ist unsicher.
     Der Dienst fragt beim Öffnen von Ordner und Datei schon nach `READ_CONTROL`; ein verweigertes Recht endet dort mit Exit 2. Der
     Zweig für eine unlesbare Liste bleibt als fail closed.
4. **Eltern bis zur Wurzel des Laufwerks** (Gegenstück zu Punkt 2; Fassung des Nachtrags „C1 gilt wörtlich“ unten). Jeder weitere
   Elternordner wird wie der Ordner der Arbeitskopie geöffnet (`ordner_erst_oeffnen`): zuerst mit seinem wörtlichen Pfad ohne Folgen und
   ohne Recht, dann relativ zu diesem Griff noch einmal mit `READ_CONTROL` und ohne Sicherungsabsicht. Er ist ein Ordner, kein
   Reparse-Punkt, und Besitzer und Liste aus dem zweiten Griff sind sicher nach Punkt 1. Ein Elternordner, der sich nicht öffnen lässt
   oder dessen Liste die Person nicht lesen darf, ist unsicher (wie ein gescheitertes `lstat`), auch mit eingeschaltetem
   Sicherungsrecht. alt: „Jeder weitere Elternordner wird mit seinem wörtlichen Pfad ohne Folgen geöffnet (`READ_CONTROL`): ein Ordner,
   kein Reparse-Punkt, und sicher nach Punkt 1. Ein Elternordner, der sich nicht öffnen lässt oder dessen Liste die Person nicht lesen
   darf, ist unsicher (wie ein gescheitertes `lstat`). Ist im Token ein Sicherungsrecht eingeschaltet, öffnet
   `FILE_FLAG_BACKUP_SEMANTICS` auch einen Elternordner, dessen Liste die Person nicht lesen darf; dann gilt C1 nicht wörtlich. `std`
   und der Dienst schalten kein solches Recht ein, und ein Dienst als `SYSTEM` vertraut seinen Eltern ohnehin.“ Prüfmodus wie Punkt 4
   des Nachtrags 30.11.2026. Kein Rennen aus demselben Grund wie unter Unix: Jeden Bestandteil können nur die Person, `SYSTEM` und die
   Administratoren umbenennen oder entfernen.
5. **Ort der Startdatei** (Entscheide B1 und C1). Das Windows-Paket schreibt heute keine Startdatei des Dienstes (Vertrag `paket`,
   „Protokoll des Kern-Dienstes unter Windows“, „Wer schreibt die Startdatei“). Schreibt es eine, liegt sie unter
   `%ProgramData%\agent-workbench\` mit dem Besitzer `BUILTIN\Administrators` und einer geschützten Liste; `%ProgramData%` besteht die
   Elternregel (die Nutzer dort nur `WD`, `AD`, `WEA`, `WA`; hergeleitet, misst W-S1). Jeder Elternordner muss der Person das Lesen
   seiner Liste erlauben. Der Prüfclient legt seinen Wegwerf-Ordner unter `C:\t` an. Mit Entscheid B1 setzt `lauf.ps1` dort eine
   geschützte Liste (Administratoren, `SYSTEM`, die Person), damit die Fälle ohne Prüfmodus nicht an den Eltern scheitern. Ohne sie erbt
   `C:\t` von `C:\` das Recht `Ändern` für `Authenticated Users`, und jeder Fall ohne Prüfmodus endet mit Exit 6. Sein Ordner `<base>` aus
   `mkdtemp` trägt `SYSTEM`, Administratoren und `OWNER RIGHTS` und besteht damit die Regel des eigenen Ordners. Das Paket gibt anderen
   kein Leserecht an Startdatei und Ordner: Ein Leser könnte sie mit der Freigabe 0 offen halten; dann scheitert das Öffnen mit
   `STATUS_SHARING_VIOLATION`, und der Start endet mit Exit 2 (unter Unix gibt es diese Sperre nicht). Die geschützte Liste unter
   `%ProgramData%` nennt `Users` nicht.
6. **`unsafe`.** Kein neuer Block im Code des Dienstes. Der Code nutzt `nt_oeffnen`, `info_von`, `attribut_tag`, `sicherheit_lesen`
   und `eigene_sid`. Der Fall `eltern_ohne_sicherungsrecht_nach_c1` hat sechs Blöcke mit `// SAFETY:` (Nachtrag „C1 gilt wörtlich“).
7. **Fälle des Baus** (Windows, `src/sys/windows.rs`, Modul `startdatei_eigner::tests`, Lauf in der VM): `die_regel_an_einer_stelle`
   (Besitzer je Stelle, fehlende Liste, fremder Typ, Lesen, `OWNER RIGHTS`, verweigernd, nur vererbend, jedes schreibende Recht je
   Stelle), `die_sids_der_regel`, `fremde_oder_offene_startdatei_ist_unsicher` (Datei mit `Users (W)`, `Users (M)`, `Everyone (F)`,
   Besitzer Administratoren; Ordner mit `Users (W)`, `(M)`, `Everyone (F)`, `DE`, sicher mit `Users (RX)` und nur vererbend; fremder
   Besitzer und `TrustedInstaller` als Besitzer des eigenen Ordners), `verweis_als_datei_oder_ordner_ist_unsicher` (Symlink als Datei
   und Ordner, Junction, Verweis weiter oben, Ordner-Symlink und Junction an der Stelle der Datei, `AF_UNIX`, Ordner, Datenstrom,
   Gerätename, fehlend, `..`), `nur_ein_pfad_mit_laufwerk_und_wurzel_gilt` (`C:x\start.json`, `C:start.json`),
   `verweigerte_rechte_sind_nicht_lesbar_oder_unsicher` (Datei ohne Leserecht: Exit 2 `permission denied`; Elternordner, den der
   Dienst nicht öffnen kann: unsicher), `eltern_ohne_sicherungsrecht_nach_c1` (derselbe Elternordner mit ausgeschaltetem
   `SeBackupPrivilege`: unsicher),
   `tausch_nach_der_pruefung_liest_die_gepruefte_datei`, `eltern_zaehlen_mit_der_regel_der_eltern` (Anlegen erlaubt, `DC`, `DE`,
   `WDAC`, `the maintainers`, `M`, `Everyone (F)`, `TrustedInstaller` und fremder Besitzer eines Elternordners), `eltern_zaehlen_nur_ohne_pruefmodus`.
   Messfall W-S1 (`w_s1_eltern_des_systems`, mit `--ignored`): Besitzer und Liste von `C:\`, `%ProgramData%`, den Eltern von `TEMP` und
   `C:\t`. Die Außenfälle `di1a_start_schreibbar` und `di1a_start_ordner_offen` sind unter Windows anwendbar; ihr Eintrag in
   `rust/spec/dienst/windows/nicht_anwendbar.json` ist entfernt. `win_anpassung.chmod` gibt einem Modus mit einem Schreibbit für
   Gruppe oder andere (`& 022`) `Users (M)`, sonst wie bisher `Users (RX)`. So ist die Datei mit 0664 und der Ordner mit 0770
   unsicher (Exit 6). Beide Fälle laufen mit Prüfmodus und hängen nicht an den Eltern. alt: „gelten unter Windows damit als anwendbar;
   ihr Eintrag in `rust/spec/dienst/windows/nicht_anwendbar.json` fällt mit dem Prüfmittel.“

## Nachtrag 12.12.2026: C1 gilt wörtlich (Eltern der Startdatei unter Windows; Entscheid des Orchestrators, 12.12.2026)

Grundlage ist Punkt 4 des Nachtrags 10.12.2026 „Eigner der Startdatei unter Windows“. Er ließ eine Ausnahme von C1 zu: Ein Token mit
eingeschaltetem `SeBackupPrivilege` öffnete einen Elternordner mit `FILE_FLAG_BACKUP_SEMANTICS` auch dann, wenn dessen Liste der
Person das Öffnen verweigerte. Gemessen in der Windows-VM am 12.12.2026: Ein erhöhtes Konto über ssh hat dieses Recht eingeschaltet,
und ein Elternordner, der der eigenen SID `SYNCHRONIZE` verweigert, galt dort als sicher. Dieser Nachtrag hebt die Ausnahme auf.

1. **Regel.** Ein Elternordner, dessen Liste der Person das Öffnen oder das Lesen der Liste verweigert, ist unsicher, mit und ohne
   Sicherungsrecht im Token. Exit 6 mit dem Grund `ein Elternordner ist nicht sicher`, nur ohne Prüfmodus.
2. **Öffnen.** `startdatei_eigner::eltern_sicher` öffnet jeden Elternordner wie `arbeitskopie::ordner_erst_oeffnen` den Ordner der
   Arbeitskopie: zuerst über den wörtlichen Pfad mit `FILE_FLAG_BACKUP_SEMANTICS` und `FILE_FLAG_OPEN_REPARSE_POINT`, ohne Recht. Ein
   Griff ohne Recht erlaubt nach der Dokumentation von `CreateFileW` das Abfragen der Attribute; ist er ein Reparse-Punkt oder kein
   Ordner, ist der Elternordner unsicher. Dann öffnet der Dienst ihn relativ zu diesem Griff noch einmal (`NtCreateFile` mit
   `RootDirectory`, leerem Namen und `FILE_DIRECTORY_FILE`), mit `READ_CONTROL` und `SYNCHRONIZE` und ohne
   `FILE_OPEN_FOR_BACKUP_INTENT`. So entscheidet die Liste des Elternordners, nie ein Sicherungsrecht. Besitzer und Liste kommen aus dem
   zweiten Griff.
3. **Fälle** (Windows, Modul `startdatei_eigner::tests`, Lauf in der VM). `verweigerte_rechte_sind_nicht_lesbar_oder_unsicher`
   erwartet für einen Elternordner, der der eigenen SID `SYNCHRONIZE` verweigert, den Grund `ein Elternordner ist nicht sicher`, ohne
   Weiche nach dem Sicherungsrecht. alt: „mit eingeschaltetem `SeBackupPrivilege` (gemessen mit `whoami /priv`) `Ok`, sonst unsicher“.
   `eltern_ohne_sicherungsrecht_nach_c1` prüft dasselbe in einem Faden, der sein Token mit `ImpersonateSelf` übernimmt und darin
   `SeBackupPrivilege` ausschaltet (`AdjustTokenPrivileges`); `RevertToSelf` beendet das auch bei einem Abbruch des Falls. So läuft der
   strenge Weg in jedem Konto, auch im erhöhten.
4. **`unsafe`.** Kein neuer Block im Code des Dienstes. Der Fall `eltern_ohne_sicherungsrecht_nach_c1` hat sechs Blöcke, jeder mit
   `// SAFETY:`: `ImpersonateSelf`, `OpenThreadToken`, `LookupPrivilegeValueW`, `AdjustTokenPrivileges`, `CloseHandle` und
   `RevertToSelf`.
5. **Mutanten.** Die Mutanten von `eltern_sicher` laufen in der Windows-VM. Den früheren Mutanten ohne `SYNCHRONIZE` beim Öffnen eines
   Elternordners gibt es nicht mehr, denn das erste Öffnen fragt kein Recht und das zweite fragt nur `READ_CONTROL`. Gemessen in der
   Windows-VM am 12.12.2026 (erhöhtes Konto über ssh, Frist 120 s; die Basis mit beiden Fällen dieses Nachtrags grün, 50 Fälle): 8 der 9
   Mutanten von `eltern_pruefen` und `eltern_sicher` sind gefangen, auch `&&` durch `||` in der Prüfung „Ordner, kein Reparse-Punkt“
   (der Fall einer Junction weiter oben in `verweis_als_datei_oder_ordner_ist_unsicher`). Einer überlebt und ist gleichwertig: `|`
   durch `^` in `FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT` des ersten Öffnens; die zwei Flaggen haben kein gemeinsames
   Bit, also ergeben beide Operatoren dasselbe Wort.

## 22. Meldekanal des Gate (Nachtrag 10.12.2026; V, gebaut in Block C; alt: „Entwurf zur Durchsicht, nicht gebaut“)

Anlass: Vertrag `gate`, Abschnitte 15.3 und 15.5 (G8b, G8c, G8d). Das Hook-Programm `wb-gate` läuft als Kind des Harness im Einschluss
und meldet mit `--melden <ort>` je Aufruf eine Protokollzeile (Vertrag `gate`, Abschnitt 15.1). Der Dienst nimmt sie an, prüft ihre
Form, zählt sie je Sitzung und vergisst sie. Das ist nur ein Hinweis: Jeder Prozess im Einschluss kann dieselben Zeilen schreiben
(Entscheid E4 des Vertrags `gate`). Grundlage: Entscheid des Orchestrators, 10.12.2026: G8b und G8c jetzt statt nach dem Pilot; der
Kanal ist aus, bis er eingeschaltet wird. Der Abschnitt folgt dem Muster von Abschnitt 18. Die Regeln stehen im Bau im neuen Modul
`rust/crates/dienst/src/gatekanal.rs` und in dessen Anbindung (`sitzung.rs`, `dienst.rs`).

1. **Schalter.** Neuer optionaler Schlüssel `lauf.gate_kanal` der Startdatei (DI12 Punkt 1), ein Wahrheitswert. Fehlt er, gilt `false`.
   Jeder andere Wert ist Exitcode 2 mit der Zeile `lauf.gate_kanal muss true oder false sein`. Der Dienst liest den Schalter nur aus
   seiner Startdatei, nie aus einer Anfrage der Ansicht, nie aus `lauf.json` und nie aus der Einstellungsdatei.
   **Ist er `false` oder fehlt er, gilt dieser Abschnitt nicht:** kein Socket, keine Option für `lauf`, keine Zähler, kein Feld
   `dienst.gate` in `Zustand`, keine Zeile auf stderr. Alles andere in diesem Vertrag bleibt dann Byte für Byte, wie es ohne diesen
   Abschnitt ist. Grund für den Ort: Die Startdatei ist die Datei, mit der die Installation den Dienst einrichtet. Ein Hinweiskanal
   braucht keine Ebene der Firmenvorgabe, und eine Option in `regelebenen` gäbe es nur auf Entscheid des Betreibers (Punkt 14 (c)).
2. **Ort und Form unter Linux und macOS.** Bei `Starten` (DI12 Punkt 3.5), nach `meldung.sock` (Abschnitt 18 Punkt 1) und vor dem
   Start des Kindes, legt der Dienst im Ordner der Sitzung (`<socket.ordner>/<kennung>`, Modus 0700) den Unix-Stream-Socket
   **`gate.sock`** an. Der Name ist fest. Modus **genau 0600**, gesetzt wie bei `meldung.sock`: am Namen selbst, ohne einem Verweis zu
   folgen, danach mit `lstat` geprüft (Abschnitt 18 Punkt 1, Befund N3). Der Socket ist nicht blockierend und hört mit einem Rückstau
   von 16. Sein Pfad ist drei Byte kürzer als der von `meldung.sock` im selben Ordner; die Grenze von 100 Byte gilt gleich.
   - **Ein Scheitern hält den Start nicht auf.** Lässt sich `gate.sock` nicht anlegen oder besteht er die Prüfung nicht, startet die
     Sitzung ohne Kanal. Der Dienst entfernt, was er angelegt hat, nur über Deskriptoren wie in Abschnitt 18 Punkt 1, gibt `lauf` die
     Option nicht und schreibt `wb-dienst: gate-kanal <kennung> nicht angelegt` auf stderr. Grund: Anders als die Meldung von `lauf`
     trägt dieser Kanal nichts, wovon ein Ergebnis abhängt (E4). Ein Hinweis darf keinen Start verhindern.
   - Der Socket verschwindet am Ende der Sitzung mit deren Ordner (DI12 Punkt 12) und beim Dienstende (DI12 Punkt 8), wie
     `meldung.sock`.
   - Die Sitzung aus `kind` hat keinen Kanal.
3. **Aufruf von `lauf`.** Mit Kanal bekommt das Kind
   `argv = [lauf.programm, "--meldung", <pfad von meldung.sock>, "--gate-kanal", <pfad von gate.sock>, <pfad der start.json>]`, genau
   sechs Einträge, alle Pfade absolut. Ein Worker bekommt
   `argv = [lauf.programm, "--meldung", <pfad von meldung.sock>, "--worker", "--gate-kanal", <pfad von gate.sock>, <pfad der start.json>]`,
   genau sieben Einträge. Die Regel von `--worker` bleibt unberührt: Es steht weiter direkt nach dem Pfad der Meldung (Nachtrag
   „Modellwahl“, Punkt 1); `--gate-kanal <pfad>` steht danach, direkt vor der Startdatei. Ohne Kanal bleibt es bei den vier Einträgen
   aus Abschnitt 18 Punkt 2, beim Worker bei fünf. Das feste Kindprogramm lässt `--meldung <pfad>`, `--worker` und
   `--gate-kanal <pfad>` weg. alt: „Mit Kanal bekommt das Kind `argv = [lauf.programm, "--meldung", <pfad von meldung.sock>,
   "--gate-kanal", <pfad von gate.sock>, <pfad der start.json>]`, genau sechs Einträge, alle Pfade absolut. Ohne Kanal bleibt es bei
   den vier Einträgen aus Abschnitt 18 Punkt 2.“ (Entscheid des Orchestrators, 10.12.2026.) Was `lauf` damit tut,
   steht im Vertrag `start`, Abschnitt „Meldekanal des Gate“: Es bindet den Socket im Einschluss nur an den festen Gastpfad
   `/run/brain/gate.sock` und setzt `--melden /run/brain/gate.sock` in die Einrichtung des Gate. Im Einschluss ist `/run` nur lesend
   (`--remount-ro /run`); der Agent kann den Socket dort weder ersetzen noch umbiegen.
4. **Gegenseite.** Jede Verbindung an `gate.sock` gilt als `agent` (Vertrag `stelle`, Abschnitt 3). Sie kommt aus dem Einschluss dieser
   Sitzung oder von einem Prozess derselben uid außerhalb jedes Einschlusses. Der Dienst misst die uid der Gegenseite nach `accept`
   (Linux `SO_PEERCRED`, macOS `LOCAL_PEERCRED`, dieselben Wege wie in Abschnitt 18 Punkt 3). Ist sie nicht die effektive uid des
   Dienstes oder scheitert die Messung, schließt er die Verbindung, ohne zu lesen, und zählt sie unter `verworfen.fremd`.
   - **Die Zähler belegen nichts.** Jeder Prozess der Person, also jeder mit derselben uid, auch außerhalb jedes Einschlusses, kann die
     Zähler jeder Sitzung füllen. Darum belegen die Zähler nichts, auch nicht zwischen Sitzungen (E4). (Durchsicht des Eigentümers,
     10.12.2026; neuer Satz.)
   - **Keine Prüfung der pid.** Grund: Das Gate ist kein Kind des Dienstes, sondern ein Nachfahre des Harness im pid-Namensraum des
     Einschlusses, und es endet gleich nach dem Schreiben. Eine Prüfung über `/proc` fände den Prozess oft nicht mehr. Hergeleitet: Sie
     brächte auch nichts, denn jeder Prozess im Einschluss kann dieselbe Zeile schreiben (E4).
   - **Nie dem Starter gleichgestellt.** Der Kanal ist von `meldung.sock` getrennt, mit eigenem Hörer und eigenem Leser. Eine Zeile an
     `gate.sock` ist nie eine Code-Zeile, nie `laeuft` und nie eine Anforderung (Abschnitt 18 und Nachtrag 28.11.2026). Sie ändert weder
     `code` noch `grund` noch `zustand` der Sitzung, startet und beendet nichts und geht an keinen Kern, an keinen Betrachter und nicht
     zur Stelle. Der Dienst schreibt nie etwas auf diesen Kanal.
5. **Annahme vieler kurzer Verbindungen ohne zu blockieren.** In jeder Runde seiner Schleife nimmt der Dienst je Sitzung Verbindungen
   an, bis `accept` `WouldBlock` meldet, höchstens 16. Je Sitzung sind höchstens 8 angenommene Verbindungen zugleich offen. Eine
   Verbindung über diese Zahl schließt er gleich nach `accept`, ohne zu lesen (`verworfen.flut`). Er liest nie blockierend.
6. **Lesegrenze.** Je Verbindung liest der Dienst höchstens 201 Byte: eine Zeile von höchstens 200 Byte und ihr `\n`. Die Zeile endet
   mit dem ersten `\n`. Nach dem ersten `\n` zählt die Zeile: Der Dienst schließt die Verbindung und wertet den Rest nicht, auch keine
   schon gelesenen Byte nach dem `\n`; diese Byte machen die Zeile nicht ungültig. Ungültig (`verworfen.form`) sind: 201 Byte ohne `\n`,
   das Ende der Verbindung vor dem `\n` (auch ohne jedes Byte) und eine leere Zeile. alt (Durchsicht des Eigentümers, 10.12.2026):
   „Dann schließt er die Verbindung und liest nichts weiter. Ungültig (`verworfen.form`) sind: weitere Byte nach dem `\n` in den schon
   gelesenen Byte, 201 Byte ohne `\n`, das Ende der Verbindung vor dem `\n` (auch ohne jedes Byte) und eine leere Zeile.“ Kommt das `\n` nicht binnen 1000 ms nach `accept`, schließt er die Verbindung (`verworfen.frist`). Die Zeit ist die Uhr des
   Dienstes (DI7); im Prüfmodus bewegt sie nur der Rahmen `Uhr`.
7. **Prüfung der Form.** Gültig ist nur eine Zeile, die Vertrag `gate`, Abschnitt 15.1, genau einhält. Jede Verletzung zählt unter
   `verworfen.form`, und sonst geschieht nichts.
   - Nur ASCII; ein JSON-Objekt mit genau den sieben Schlüsseln `aktionsname`, `ergebnis`, `fassung`, `grund`, `harness`, `werkzeug`
     und `werkzeugklasse`, keiner doppelt, gelesen streng wie die Startdatei.
   - **Kanonisch:** Die Byte vor dem `\n` sind gleich der Ausgabe von `formate::kette::kanonisch` für denselben Wert (Schlüssel sortiert
     wie RFC 8785, kein Leerraum). So gibt es für jeden Inhalt genau eine gültige Schreibung.
   - `fassung` ist genau `1`. `aktionsname` ist `gate.vor`, `gate.start` oder `gate.nach`.
   - Bei `gate.vor`: `ergebnis` `erlaubt` mit `grund` `null`; `abgelehnt` mit einem Code der Art „Ablehnung“ (`gate.werkzeug_unbekannt`,
     `gate.argumente`, `gate.pfad_ausserhalb`, `gate.befehl_gesperrt`, `gate.push_git_config_env`, `gate.push_hookpfad`,
     `gate.push_no_verify`, `gate.push_unklar`, `gate.commit_no_verify`); `fehler` mit einem Code der Art „Fehler“ (`gate.frist`, `gate.eingabe`,
     `gate.eingabe_gross`, `gate.regeln`, `gate.intern`). Die Listen sind die von Vertrag `gate`, Abschnitt 6.2.
   - Bei `gate.start` und `gate.nach`: `ergebnis` `gesehen`, und `grund`, `werkzeug` und `werkzeugklasse` sind `null`.
   - `harness` ist `copilot`, `pi` oder `opencode` und dann gleich dem `harness` der Sitzung aus der Start-Struktur (DI12 Punkt 5).
     `null` ist nur bei `ergebnis` `fehler` gültig.
   - `werkzeugklasse` ist `lesen`, `schreiben`, `shell`, `sonst`, `mcp` oder `null`; `null` genau bei `fehler`, bei
     `gate.werkzeug_unbekannt` und bei `gesehen`.
   - `werkzeug` ist `null` oder ein Text aus `[A-Za-z_]` mit 1 bis 32 Zeichen; `null` genau bei `fehler`, bei `gate.werkzeug_unbekannt`,
     bei `werkzeugklasse` `mcp` und bei `gesehen`. Der Dienst kennt die Werkzeugtabellen des Gate nicht und prüft nur die Form. Grund für
     die Großbuchstaben: Die Werkzeugtabelle des Gate (Vertrag `gate`, Abschnitt 4) hat Namen wie `Write`, `Bash` und `AskUserQuestion`,
     und G-24 erwartet `"werkzeug":"Write"`. Der längste Name der Tabelle ist `str_replace_editor` mit 18 Zeichen. alt (Befund beim Bau,
     10.12.2026): „ein Text aus `[a-z_]` mit 1 bis 32 Zeichen“.
8. **Zuordnung, Zeit und Zähler je Sitzung.** Eine gültige Zeile gehört immer der Sitzung, deren `gate.sock` sie empfangen hat, nie
   einer Sitzung aus einem Feld der Zeile. Der Dienst erhöht den Zähler des Schlüssels
   `<aktionsname> <ergebnis> <grund> <werkzeugklasse>`, mit `-` für `null`, etwa
   `gate.vor abgelehnt gate.pfad_ausserhalb schreiben` oder `gate.nach gesehen - -`. `werkzeug` und `harness` sind kein Teil des
   Schlüssels. Er setzt `zuletzt` auf die Zeit des Empfangs nach seiner Uhr (DI7); die Zeile trägt keine Zeit. Dazu kommen die vier
   Zähler `verworfen.flut`, `verworfen.form`, `verworfen.frist` und `verworfen.fremd`. Jeder Zähler ist eine ganze Zahl ab 0 und bleibt
   bei 2^64 − 1 stehen. Die Zahl der Schlüssel ist durch die geschlossenen Mengen aus Punkt 7 begrenzt.
9. **Begrenzung einer Flut.** Je Sitzung nimmt der Dienst in einem Fenster von 1000 ms seiner Uhr höchstens 100 Verbindungen zum Lesen
   an. Das Fenster beginnt mit der ersten Verbindung nach dem Ende des vorigen. Jede weitere Verbindung im selben Fenster schließt er
   gleich nach `accept`, ohne zu lesen, und zählt sie unter `verworfen.flut`. Mit den Punkten 5 und 6 ist die Arbeit je Sitzung
   begrenzt: höchstens 8 offene Verbindungen mit je 201 Byte Puffer, höchstens 16 Annahmen je Runde, höchstens 100 gelesene Zeilen je
   Sekunde. Grund: Ein Agent kann den Socket in einer Schleife ansprechen. Die anderen Sitzungen, die Betrachter und die Schleife des
   Dienstes dürfen das nicht spüren.
10. **Ort der Zähler** (Vertrag `gate`, OPEN 10 (d)). Nur im Speicher des Dienstes, je Sitzung, bis zum Dienstende; eine beendete Sitzung
    behält ihre Zähler wie ihren Eintrag in der Liste. Keine Datei, keine Zeile in der Kette und keine Nachricht an die Betrachter.
    Sichtbar sind sie an zwei Stellen:
    - in `Zustand` (DI9): `dienst.gate.<kennung>` =
      `{"zaehler": {<schlüssel>: <zahl>, …}, "verworfen": {"flut": n, "form": n, "frist": n, "fremd": n}, "zuletzt": <t oder null>}`,
      nur für Sitzungen mit Kanal. Ohne Kanal in irgendeiner Sitzung fehlt `dienst.gate`, damit bestehende Erwartungen gleich bleiben.
    - am Ende der Sitzung (DI12 Punkt 12) als genau eine Zeile auf stderr:
      `wb-dienst: gate <kennung> angenommen <n> verworfen <m>`, mit `n` der Summe der Zähler aus Punkt 8 ohne `verworfen` und `m` der
      Summe von `verworfen`; nur für Sitzungen mit Kanal. Die Zeile nennt nie einen Schlüssel und nie einen Inhalt.
    Die Anzeige in der Oberfläche ist offen (Punkt 14 (a)).
    - **Größe in `Zustand`** (Durchsicht des Eigentümers, 10.12.2026; neu). Fällt eine Sitzung aus der `Sitzungsliste` (DI12 Punkt 5,
      `BEENDET_MAX`), fallen ihre Zähler mit ihr. Die Obergrenze von `dienst.gate`, ausgerechnet für die kompakte Schreibung:
      - Schlüssel nach Punkt 7 und 8 je Sitzung höchstens 53: `gate.vor erlaubt` mit 5 Klassen, `gate.vor abgelehnt` mit
        `gate.werkzeug_unbekannt` und `-` (1) und den 8 anderen Codes der Ablehnung mit je 5 Klassen (40), `gate.vor fehler` mit 5 Codes,
        `gate.start` und `gate.nach` (je 1). Der längste Schlüssel ist `gate.vor abgelehnt gate.push_git_config_env schreiben` mit
        53 Byte. alt: höchstens 48 mit 7 anderen Codes (35); `gate.commit_no_verify` kam am 14.12.2026 dazu.
      - Eine Sitzung mit allen 53 Schlüsseln, jedem Zähler und `zuletzt` bei 2^64 − 1 (20 Ziffern) und der längsten Kennung `s-999999999`
        (`KENNUNG_MAX`) belegt 3595 Byte samt Kennung (alt: 3243 Byte mit 48 Schlüsseln).
      - Sitzungen mit Zählern gibt es höchstens 519: höchstens `NUMMER_MAX` = 255 mit Rasternummer (laufende und abonnierte beendete)
        und höchstens `BEENDET_MAX` = 256 beendete in der Liste, dazu höchstens `SITZUNGEN_MAX` = 8 laufende (hergeleitet aus DI12
        Punkt 4 und 5; die Summe zählt Sitzungen doppelt und ist darum eine obere Grenze).
      - Damit belegt `{"gate":{…}}` höchstens 1 866 334 Byte, gerechnet mit 519 vollen Sitzungen (alt: 1 683 646 Byte). Das ist rund ein Neuntel (11,1 %) von `RAHMEN_MAX` =
        16 777 216 Byte (Abschnitt 8 Punkt 20, `zustand_zu_gross`). Der Kanal allein bringt `Zustand` also nie an die Grenze. Den
        Rest des Rahmens tragen wie bisher vor allem `traeger_zeilen`.
      - Im Bau prüft ein Test die größte mögliche Ausgabe von `dienst.gate` gegen diese Zahl und gegen `RAHMEN_MAX` (Punkt 13).
11. **Nie in die Kette, keine Entscheidung.** Der Dienst schreibt keine Zeile dieses Kanals und keinen Zähler in die Kette (E4 des
    Vertrags `gate`; Vertrag 5 ändert sich nicht). Keine Entscheidung des Dienstes, der Stelle oder eines Kerns hängt von einer Zeile
    oder einem Zähler ab.
12. **Windows: offen, Empfehlung nach dem Pilot.** Unter Windows legt der Dienst keinen Kanal an, auch nicht mit `lauf.gate_kanal`
    `true`. Er schreibt dann beim Start einmal `wb-dienst: gate-kanal unter Windows nicht gebaut` auf stderr und läuft sonst unverändert.
    Die Zeile kommt nur einmal je Dienststart, nie je Sitzung (Durchsicht des Eigentümers, 10.12.2026; Klarstellung). Ein Fall belegt
    das: Die Entscheidung, ob die Zeile kommt, ist eine Funktion ohne Plattformabfrage, die unter jedem System läuft; ein Test für das
    Windows-Ziel prüft mit zwei Starts von Sitzungen genau eine Zeile (Punkt 13).
    Gründe für den Aufschub:
    - Unter Windows gibt es heute keinen Sender. copilot hat dort keine Einrichtung durch die Werkbank (Vertrag `gate`, E3; A182), und
      die Hülle von pi ruft das Gate ohne `--melden` (Vertrag `gate`, OPEN 14; alt: „OPEN 13“, die Nummer vergab development zuerst). Ein Kanal ohne Sender wäre Code ohne Prüfung.
    - Der Weg braucht eine Messung in der VM. Vorschlag: eine Named Pipe je Sitzung nach dem Muster der Such-Pipe (Vertrag
      `windows-einschluss`): `\\.\pipe\wb-gate-<32 Hex-Zeichen Zufall>`, `FILE_FLAG_FIRST_PIPE_INSTANCE`, geschützte DACL nur für die
      Nutzer-SID der Person und die AppContainer-SID des Laufs. Zwei Läufe desselben Projekts teilen die AppContainer-SID; die Zuordnung
      zur Sitzung kommt darum aus der Pipe je Sitzung, nicht aus der SID. Der Name müsste über die Hook-Argumente in den AppContainer,
      denn einen festen Gastpfad gibt es dort nicht.
    - Der Pilot leidet nicht: Dort bleibt der Schalter aus, und ohne Schalter entsteht nichts.
13. **Prüfmittel. Kein neuer Außenfall** (wie Abschnitt 18 Punkt 8): Der Prüfclient legt keinen Socket in den Ordner einer Sitzung, und
    die Referenz `dienst_ref.py` kennt den Kanal nicht. Die Regeln halten Rust-Tests und Mutanten:
    - Einheitstests in `rust/crates/dienst/src/gatekanal.rs`: jede Regel aus Punkt 7 mit einer gültigen und mindestens einer ungültigen
      Zeile; alle erwarteten stderr-Zeilen von `gate.vor` aus `rust/spec/gate/faelle/g-24.json` bis `g-31.json` und die Zeilen
      `gate.start` und `gate.nach` aus Vertrag `gate`, Abschnitt 15.4, sind gültig, wenn der `harness` der Sitzung passt, und ungültig
      mit einem anderen `harness`; Lesegrenze (200 Byte und `\n` gültig der Form nach, 201 Byte ohne `\n` ungültig, ein Rest nach dem
      `\n` im selben Schreibaufruf gültig, Ende ohne Byte ungültig; alt: „ein Byte nach dem `\n` ungültig“); Frist von 1000 ms über die Uhr des Prüfmodus; Flut (die 101. Verbindung im Fenster
      verworfen, im nächsten Fenster wieder gelesen); höchstens 8 offen; höchstens 16 je Runde; Sättigung bei 2^64 − 1; Schlüssel mit
      `-`; fremde uid über eine eingesetzte Messung (ein zweites Konto gibt es im Test nicht); die größte mögliche Ausgabe von
      `dienst.gate` aus Punkt 10 (519 Sitzungen mit allen 53 Schlüsseln, alle Zahlen bei 2^64 − 1, Kennungen mit neun Ziffern) ist
      höchstens 1 866 334 Byte und unter `RAHMEN_MAX` (alt: 48 Schlüssel, 1 683 646 Byte); die Zeile über Windows aus Punkt 12 kommt bei zwei Sitzungen genau einmal
      (die Entscheidung plattformneutral, der Test auch im Bau für das Windows-Ziel).
    - `rust/crates/dienst/tests/gatekanal.rs` (Linux und macOS, das echte `wb-dienst`, ein Skript spielt `lauf` und schreibt an den Pfad
      aus `--gate-kanal`): mit `lauf.gate_kanal` `true` hat das Kind sechs Argumente (beim Worker sieben, Punkt 3) und `gate.sock` den
      Modus 0600; gültige und
      ungültige Zeilen und eine Flut erscheinen in `Zustand` unter `dienst.gate.<kennung>`; `code`, `grund` und die `Sitzungsliste`
      bleiben wie ohne Zeilen; eine Zeile an `gate.sock` in der Form von `laeuft` oder einer Code-Zeile ändert nichts an der Sitzung;
      die Zeile auf stderr am Ende der Sitzung; mit `false` und ohne den Schlüssel kein `gate.sock`, vier Argumente, kein `dienst.gate`,
      keine Zeile; ein Wert `1` oder `"true"` ist Exitcode 2.
    - `rust/crates/dienst/src/kindprogramm.rs`: Das feste Kindprogramm lässt das Paar `--gate-kanal <pfad>` weg
      (`die_meldung_und_der_gate_kanal_vor_der_startdatei_werden_weggelassen`).
    - `cargo mutants -p dienst --in-diff` im Einschluss: 0 MISSED (`dienst` ist ein Sicherheits-Crate).
    - **Gegenproben-Mutanten** (jeder muss mindestens einen Fall dieses Punktes rot machen): `gate_zeile_als_meldung` (eine Zeile an
      `gate.sock` geht in den Leser von Abschnitt 18), `gate_ohne_lesegrenze`, `gate_ohne_flut`, `gate_harness_ungeprueft`,
      `gate_nicht_kanonisch` (eine Zeile mit Leerraum gilt), `gate_kanal_ohne_schalter` (der Socket entsteht auch bei `false`).
14. **Offen.** Empfänger: Orchestrator; Durchsicht durch den Eigentümer dieses Vertrags.
    - (a) Anzeige der Zähler in der Oberfläche: ein Feld der `Sitzungsliste` nur mit Kanal und höchstens einmal je Sekunde, oder eine
      eigene Nachricht. Empfehlung: eine eigene Nachricht auf Anfrage eines Betrachters. Grund: Die `Sitzungsliste` geht nach jeder
      Änderung an alle Betrachter; ein Zähler darin schickte sie je Werkzeugaufruf neu und änderte die Verträge `bruecke` und der
      Oberfläche.
    - (b) Windows nach Punkt 12.
    - (c) Ort des Schalters. Diese Fassung: die Startdatei. Eine Option in `regelebenen` (etwa `optionen.gate_meldekanal`, Bereich
      admin, Vorgabe `false`) gäbe es nur auf Entscheid des Betreibers, wie beim Schalter des Recall (Vertrag `brain-hooks`, Abschnitt 6).
15. **Bestehende Fälle und Erwartungen** sind Byte für Byte unverändert, solange `lauf.gate_kanal` fehlt oder `false` ist. Keine Datei
    unter `aussentests/` und `verdeckt/` ändert sich (`cmp` aller Dateien, Ergebnis des Baus), und die Tests aus Abschnitt 18 bleiben
    unverändert grün. Geändert sind die Kopfzeile, DI12 Punkt 1 (Schlüssel `gate_kanal`), Punkt 3 Ziffer 6 (sechs Einträge mit Kanal, beim Worker sieben)
    und Punkt 9 (das feste Kindprogramm lässt auch `--gate-kanal <pfad>` weg) sowie Abschnitt 8 Punkt 23.
16. **Verweise.** Vertrag `gate`, Abschnitte 8 und 15.3, verweist auf diesen Abschnitt; der Vertrag `start` beschreibt im Abschnitt
    „Meldekanal des Gate“ die Seite von `lauf` und des Einschlusses.

## Nachtrag 10.12.2026: Fortsetzen und Gespräche unter Windows (DI-L3, DI-E4, OPEN 33 des Vertrags `start`)

Grundlage: Entscheide des Orchestrators vom 10.12.2026 zu OPEN 33 (A1, B1) und die Naht mit „Lauf starten“ unter Windows (Vertrag
`start`, Fortsetzen unter Windows). Unter Unix ändert sich nichts außer dem neuen Prüfschlüssel `lauf.laufkonfig` (Punkt 4).

1. **Fortsetzen und Wiederbeleben (DI-L3 Punkt 2).** Unter Windows schreibt der Dienst `start.json` eines fortgesetzten oder
   wiederbelebten Starts wie unter Unix: Fassung 2, neue `sitzung`, die alte Kennung in `fortsetzung_von`, Byte für Byte der Inhalt von
   `starten::startdatei_inhalt`. Ordner und Datei bekommen weiter die geschützte Liste des eigenen Kontos (Abschnitt 21). Eine Anfrage der
   Fassung 1 mit alter Kennung legt nichts an und endet mit `start_ordner`, wie unter Unix. alt: Unter Windows endete jedes Fortsetzen und
   Wiederbeleben vor dem Anlegen mit `start_ordner` (fail closed). Grenze: Ob der fortgesetzte Lauf startet, entscheidet „Lauf starten“
   unter Windows (Vertrag `start`, Schritt 5d und 8); der Dienst prüft wie bisher DI-L3.
2. **`Loeschen` mit Gespräch (DI-E4 Punkte 4 und 5) unter Windows.** Der Dienst öffnet `lauf.gespraeche` einmal über den Pfad, ohne einem
   Reparse-Punkt am letzten Glied zu folgen und ohne `FILE_SHARE_DELETE`, danach relativ zu diesem Griff noch einmal ohne Sicherungsabsicht
   (die Liste entscheidet, nie ein Recht zur Sicherung), und hält den zweiten Griff bis zum Ende des Ereignisses. Gegenstück von „Eigentümer
   der effektive Benutzer, Modus genau 0700“: Besitzer die eigene SID und eine geschützte Liste, in der jeder erlaubende Eintrag die eigene
   SID oder `SYSTEM` nennt und die eigene SID `FILE_ALL_ACCESS` (0x1F01FF) hält; Vererbungsflags zählen nicht. Diese Regel nimmt genau die
   Form an, die „Lauf starten“ mit `winsys::eigen_anlegen` anlegt (Besitzer eigene SID, geschützt, ein Eintrag 0x1F01FF der eigenen SID,
   beim Ordner `(OI)(CI)`), für den Wurzelordner `gespraeche` wie für `gespraeche\<sitzung>`. Gründe auf stderr wie unter Unix:
   `gespraeche_unsicher` (ein Reparse-Punkt, kein Ordner, ein anderer Besitzer, eine andere Liste), `oeffnen` (ein anderer Fehler beim
   Öffnen oder Prüfen; fehlt der Ordner oder ein Ordner davor, entfernt der Dienst nichts und das ist kein Fehler), `rest`. Jeder Name geht
   durch `loeschen::sitzung_entfernen` (nur `s-<Ziffern>`, ein Verweis oder eine Junction wird selbst entfernt, nie gefolgt). Danach muss
   `symlink_metadata` für jeden Namen „fehlt“ melden; ein Name, der kein einzelner Name ist (etwa `..\x`), ist ohne Nachsehen `rest`.
   Abweichung (wie Abschnitt 21): Unter dem gehaltenen Ordner entfernt der Dienst über den Pfad, nicht über `openat`.
3. **Ort der Gespräche (OPEN 33 des Vertrags `start`) unter Windows.** Trägt die Startdatei `lauf.gespraeche`, liest der Dienst beim Start,
   nach der Marker-Datei und vor Bestand, Kind und Socket, einmal `lauf.json` und verlangt: Der Wert der Startdatei (Form `/…` auf dem
   Laufwerk des Prozesses), der Schlüssel `gespraeche` von `lauf.json` und der Ordner nach F1, `<LocalAppData>\agent-workbench\gespraeche`
   (`winsys::lokale_appdaten`, nie aus der Umgebung), nennen denselben Ordner. Verglichen wird mit `winsys::pfad_gleich_ordinal`. Ohne
   `lauf.gespraeche` liest der Dienst keine Datei, wie vorher. `lauf.json` liest er wie „Lauf starten“ in Schritt 3: die Ebene
   `%ProgramData%\agent-workbench` mit `winsys::eltern_oeffnen`, den Ordner der Person `agent-workbench\lauf\<SID>` und die Datei mit
   `winsys::verwaltet_oeffnen` (Leser die eigene SID), gehalten bis zum Ende des Lesens, höchstens 65 536 Byte. Jede Abweichung endet mit
   Exitcode 2 und genau einer Zeile ohne Pfad, `wb-dienst: lauf.gespraeche: <grund>`, mit `grund` aus `lauf.json fehlt`, `lauf.json nicht
   lesbar oder unsicher`, `lauf.json zu gross`, `lauf.json kein JSON-Objekt`, `lauf.json ohne gespraeche` (fehlt oder kein Text),
   `Ort der Gespraeche nicht bestimmbar` und `Ort der Gespraeche weicht ab`. **Unix:** Die Gleichheit stellt das Paket her und prüft
   sie: `rust/paket/test_bau.py:1448-1462` (`lauf.gespraeche` von `kern.json` ist genau `gespraeche` von `lauf.json`); der Dienst liest
   unter Unix weiter keine Datei (DI-E4 Punkt 2).
4. **`lauf.laufkonfig` (reine Prüfhilfe).** Optionaler Schlüssel der Startdatei, ein absoluter Pfad wie `lauf.bestand`, **nur im
   Prüfmodus**. Außerhalb des Prüfmodus endet der Start mit Exitcode 2 und der Zeile `Startdatei ungueltig: lauf.laufkonfig nur im
   Pruefmodus`, auf jedem System. Im Prüfmodus liest der Dienst unter Windows für Punkt 3 diese Datei statt der des Pakets, ohne Prüfung von
   Besitzer und Liste, mit derselben Grenze; unter Unix bleibt der Schlüssel ohne Wirkung. Das ausgelieferte Paket schreibt ihn nie.
5. **`unsafe`.** Keine neue Zeile. Der Bau nutzt `l9::nt_oeffnen`, `l9::info_von`, `sicherheit_lesen`, `liste_nur_eigen` und `winsys`.
6. **Fälle.** Außenfälle auf jedem System: `die4_laufkonfig_ohne_pruefmodus` (Exitcode 2) und `die4_laufkonfig_im_pruefmodus` (der
   Dienst startet). Windows-Einheitstests in `src/sys/windows.rs`, Modul `gespraeche` (Lauf in der VM): `die_liste_von_eigen_anlegen_wird_angenommen`
   (Naht-Punkt 7: misst Besitzer und Liste eines mit `winsys::eigen_anlegen` angelegten Wurzelordners und löscht ein so angelegtes Gespräch),
   `entfernt_nur_die_genannten_und_folgt_keinem_verweis`, `die_gruende`, `der_weg_des_dienstes`,
   `die_startdatei_eines_fortsetzens_nennt_die_alte_sitzung` (Punkt 1), `der_ort_der_gespraeche_ist_der_von_lauf_json_und_f1` (Punkt 3:
   der Fall der Gleichheit, die drei Lagen „lauf.json fehlt“, „zu groß“ und „ohne `gespraeche`“ und die Gegenfälle mit abweichendem Pfad),
   `der_dienst_startet_nicht_mit_einem_anderen_ort` (Punkt 3 über `Dienst::neu_mit`: Exitcode 2, die feste Zeile, kein Socket) und
   `der_ausgelieferte_weg_von_lauf_json` (Punkt 3 über `%ProgramData%`: Treffer, fremder Besitzer, zu groß, fehlt; nur auf einem
   Wegwerfsystem mit erhöhtem Konto). `die_gruende` gibt dem Link und der Junction die Liste von `eigen_anlegen` und die eigene SID
   als Besitzer: Nur die Prüfung auf einen Reparse-Punkt weist sie ab.
   Auf jedem System, in beiden Bauarten: `gespraeche::pruefhilfe_tests::die_pruefhilfe_gilt_nur_im_pruefmodus` (Punkt 4) und
   `tests/lauf_orte.rs` (die vier Kopien `EBENE`, `PERSONEN`, `DATEI`, `LAUFKONFIG_MAX` gleich den Konstanten von
   `crates/lauf/src/konfig_form.rs`, zur Laufzeit gelesen). Der Selbsttest des Windows-Pakets prüft den Zweig von
   `start_fuer_windows` und die Regel der Marke (Punkt 7).
7. **Außenfälle unter Windows.** Die Außenfälle mit `@gespraeche` (`die4_loeschen_gespraech`, `die4_loeschen_gespraech_fortgesetzt`,
   `die4_loeschen_gespraeche_unsicher`, `di12_gespraech_belegt`) bereiten `<base>/gespraeche` vor. Der Windows-Prüfclient
   (`rust/spec/dienst/windows/win_anpassung.py`, `gespraeche_nach_f1`) verschiebt diesen Ordner vor dem Start nach F1, setzt den Besitzer
   auf das eigene Konto und gibt dem Modus 0700 die geschützte Liste der eigenen SID allein (voll, 0x1F01FF, (OI)(CI)), wie
   `winsys::eigen_anlegen` sie für `lauf` anlegt; ein anderer Modus behält seine Liste. An der alten Stelle bleibt eine Junction auf F1,
   über die der Prüfclient weiter liest und schreibt. Die Startdatei nennt F1 in `lauf.gespraeche` und eine `lauf.json` mit demselben
   Ort in `lauf.laufkonfig` (Punkt 4). F1 gibt es je Konto einmal: Eine Sperrdatei neben F1 trennt parallele Bahnen, bis der Prüfclient
   des Falls endet; einen Rest eines früheren Falls an F1 entfernt der nächste Fall vor dem Verschieben, aber nur mit der Marke
   `gespraeche.wb-pruefclient` neben F1, die der Prüfclient vor dem Verschieben setzt. Ein F1 ohne Marke und jeder andere Eintrag in
   `agent-workbench` beenden den Fall, bevor etwas geändert ist: Das Paket der Fälle läuft nur in einem Konto ohne installiertes Produkt.

## Nachtrag 15.12.2026: Feld `git` der Startdatei einer Sitzung (OPEN 62 des Vertrags `start`; Unix)

Der Dienst ist der einzige Schreiber des Felds `git` in `<kennung>/start.json` (Vertrag `start`, Abschnitte „Feld `git`“ und „Eigener Git-Ordner des
Agenten“, Punkt 2). Die Ansicht kann es nie setzen: Eine Start-Struktur mit dem Schlüssel `git` endet in Stufe 5 mit `start.schluessel_unbekannt`
(Crate `start`, Fall `anfrage-f2-git`). Der Schreiber ist `rust/crates/dienst/src/git_feld.rs`.

1. **Wann.** Der Dienst schreibt das Feld nur, wenn Schritt 6g von „Lauf starten“ für diesen Start läuft, und zwar genau dann, wenn alles gilt:
   - Die Fassung der Start-Struktur ist 2. Fassung 1 hat kein Feld `git`.
   - Die eigene Konfiguration von „Lauf starten“ trägt den Schlüssel `ausfuhrtor` als Objekt. Der Dienst liest dazu `lauf.json` mit den Regeln von „Lauf
     starten“ für die Datei: eine gewöhnliche Datei, die kein anderer Nutzer schreiben darf, Besitzer root oder das eigene Konto, höchstens 65 536 Byte, ein
     JSON-Objekt. Jeder Fehler gilt als „kein Schlüssel“. Das ist sicher: „Lauf starten“ liest die Datei mit der vollen Prüfung noch einmal und beendet einen
     Start in einem Repo ohne das Feld mit 69 `lauf.git_aufbau grund=angaben`. Die Datei steht im Prüfbau (Startdatei des Dienstes mit `pruefmodus`) an dem Ort, den
     `lauf.laufkonfig` nennt, sonst neben dem Programm `lauf.programm`; der ausgelieferte Bau liest `/etc/werkbank/lauf.json`.
   - Im Arbeitsordner der Sitzung oder in einem Ordner darüber liegt ein `.git` (Datei, Ordner oder anderes; ein Ort, den der Dienst nicht ansehen kann, zählt
     als Fund). Sonst fehlt der Schlüssel, und der Start läuft wie bisher.
   In jedem anderen Fall fehlt der Schlüssel `git`, und die Datei ist Byte für Byte die bisherige.
2. **Die drei Angaben.**
   - `repo`: der erste Ordner von `arbeitsordner` aufwärts (der Ordner selbst eingeschlossen), der ein `.git` trägt; ein Pfad, wie ihn das Crate `start` für `arbeitsordner`
     geprüft hat (absolut, normal, ohne `..`).
   - `name`: `a-` und die ersten 32 Hexzeichen von SHA-256 über den Pfad des Arbeitsordners, also 34 Zeichen der Form `[a-z0-9][a-z0-9-]{0,63}`. Derselbe Arbeitsordner ist derselbe
     Agent und hat denselben Namen, auch beim Fortsetzen und nach einem Neustart des Dienstes; ein anderer Arbeitsordner hat einen anderen Namen. Der Name kommt aus keinem
     Text, den die Ansicht frei wählt. Grund: „Lauf starten“ vergleicht den Agenteneintrag, der nach dem Hash des Arbeitsordners benannt ist, mit dem Namen und lehnt einen anderen
     Namen mit 69 `lauf.git_aufbau grund=eintrag` ab. alt (Vorschlag im Auftrag): „fest je Projekt und Sitzung aus Kennungen des Dienstes; neue Sitzung, neuer Name“ (die Kennung `s-<n>`
     zählt nach einem Neustart neu und trüge den Namen eines früheren Agenten).
   - `grundzweig`: der Zweig, auf dem der Arbeitsbaum der Person beim Start steht. Der Dienst liest ihn mit einem Aufruf von git: `/usr/bin/git`, Start in `/`, leere Umgebung außer den
     neun festen Werten von „Lauf starten“ (`PATH`, `LC_ALL`, `GIT_CONFIG_NOSYSTEM`, `GIT_CONFIG_GLOBAL`, `GIT_ALLOW_PROTOCOL`, `GIT_PROXY_COMMAND`, `GIT_TERMINAL_PROMPT`,
     `GIT_OPTIONAL_LOCKS`, `GIT_NO_LAZY_FETCH`), `--no-replace-objects`, die neun festen `-c`-Werte (darunter `credential.helper=` und `core.askPass=`), ein ausdrücklicher
     `--git-dir=` (`<repo>/.git`, bei einem verknüpften Arbeitsbaum der Ordner aus der Datei `.git`, nur die absolute Form) und `symbolic-ref -q HEAD`. Keine geerbte Variable `GIT_*` geht durch.
     Die Werte stehen im Dienst und in „Lauf starten“ je einmal (Programm und Umgebung in `crates/lauf/src/git_sys.rs`, die festen Werte in `crates/lauf/src/git_ordner.rs`; der Dienst hängt nicht von `lauf` ab); gleich halten.
     **Ab dem zweiten Start** (es gibt den Agenteneintrag `<zustand>/agenten/<sha256 des Arbeitsordners>.json` von „Lauf starten“ mit gleichem `agent` und gleichem `name`) ist es der
     `grundzweig` dieses Eintrags, und git wird nicht gerufen. Grund: „Lauf starten“ lehnt einen anderen Zweig als den des Eintrags ab; die Person wechselt ihren Zweig oft.
     Ein Eintrag in anderer Form, eine Verknüpfung statt einer Datei oder ein fehlender Zustandsordner zählt als „kein Eintrag“; „Lauf starten“ urteilt dann selbst.
3. **`HEAD` auf keinem Zweig** (Entscheid des Orchestrators, 15.12.2026, Vorschlag aus dem Auftrag; der Vertragsinhaber bestätigt): Der Dienst schreibt den Schlüssel nicht und lehnt den Start
   mit `Ablehnung git_ohne_zweig` ab (`text` „Repo der Person steht auf keinem Zweig“), bevor ein Ordner angelegt ist. Kann git den Zweig nicht lesen (kein Repo, kein
   `HEAD`, ein Zweigname ohne `refs/heads/`), ist es `git_nicht_lesbar` („Zweig des Repos der Person nicht lesbar“). Beide Gründe tragen `code` gleich `grund` und stehen in der Liste der Gründe von
   Punkt 3 des Abschnitts „Starten“ (DI12).
4. **Die Bytes.** `start::schreiben` hat keine Setzfunktion für `git`; der Dienst setzt das Objekt `{"repo":…,"name":…,"grundzweig":…}` in der Reihenfolge des Schreibers ein (nach `berater`,
   vor `marker`, in Textform wie `start::schreiben`) und liest das Ergebnis mit `start::lesen_datei`. Weicht eine Angabe vom Gelesenen oder `start::schreiben(gelesen)` von den
   eingesetzten Bytes ab, ist die Form falsch (zum Beispiel `grundzweig` `HEAD` oder ein Name mit Großbuchstaben): Es gibt keine Datei, und der Start endet mit `start_ordner`.
   Dieselben Bytes gehen an die Stelle (`sitzung.starten`, Stufe 2) und in die Datei.
5. **Windows.** Unter Windows gibt es Schritt 6g nicht (Vertrag `windows-einschluss`, „Nachtrag 15.12.2026: Eigener Git-Ordner des Agenten“: nichts davon gebaut). Der Dienst schreibt das Feld dort
   nie; `git_feld::feld_bestimmen` gibt unter Windows `None` und liest weder `lauf.json` noch git. Der Rest des Weges (`Wartestart`, `startdatei_inhalt_git`) ist derselbe Code für
   beide Systeme. Baut ein Windows-Schritt 6g, ist der Schreiber dort um die Bestimmung von `repo` und `grundzweig` (Windows-Pfade, `git.exe`) zu erweitern.
6. **Fälle.** Außenfälle (der echte Dienst mit einem Kind aus `/bin/sh`, das seine Startdatei kopiert; Lesen mit `start::lesen_datei`) in `rust/crates/dienst/tests/git_feld.rs`:
   `mit_ausfuhrtor_in_einem_repo_schreibt_der_dienst_das_feld_und_der_leser_nimmt_es_an`, `der_zweig_ist_der_aktuelle_und_ein_abgetrennter_kopf_beendet_den_start`,
   `ohne_ausfuhrtor_ohne_repo_oder_in_fassung_1_fehlt_der_schluessel`, `ohne_git_bleibt_die_datei_byte_fuer_byte_wie_ohne_das_feld`,
   `ab_dem_zweiten_start_gilt_der_zweig_des_eintrags_von_lauf`, `die_ansicht_kann_das_feld_nicht_setzen`. Einheitstests in `src/git_feld.rs`, Modul `tests`: Form und Platz des Felds,
   falsche Formen, Zweig und abgetrennter Kopf, verknüpfter Arbeitsbaum, die Regeln für die Datei von `lauf.json`, Ort der Konfiguration, Name und Eintrag, Wurzel des Repos.
7. **Geschlossen am 15.12.2026 durch den Nachtrag „Eigener Ordner des Agenten“ (unten).** alt: „**Offen (OPEN 62, Rest).** Der Dienst findet `repo` aus dem Arbeitsordner der Start-Struktur. „Lauf starten“ verlangt aber, dass der Arbeitsordner in keinem Arbeitsbaum liegt
   und beim ersten Start leer ist (`git_ordner.rs`, `ort_pruefen`, Grund `ort`). Ein Arbeitsordner unter dem Repo der Person endet darum mit 69 `lauf.git_aufbau grund=ort`, und ein leerer Arbeitsordner
   außerhalb eines Repos läuft ohne Tor. Wer den leeren Ordner `<agent>` anlegt und woher der Dienst dann `repo` nimmt, ist nicht entschieden. Empfehlung: Der Dienst legt für einen Start
   in einem Repo einen eigenen leeren Ordner an, setzt ihn als `arbeitsordner` der Startdatei und schreibt das Repo als `repo`; `name` bleibt der Hash dieses neuen Ordners.“ (Ende alt) Entschieden ist: `name` bleibt der Hash des gewählten Ordners.

## Nachtrag 15.12.2026: Eigener Ordner des Agenten (OPEN 62 des Vertrags `start`, Rest; Unix)

Der Dienst legt für jeden Start in einem Repo der Person einen eigenen leeren Ordner an, den „Lauf starten“ als `<agent>` nimmt (Vertrag `start`, Abschnitt „Eigener Git-Ordner des
Agenten“). Der Schreiber ist `rust/crates/dienst/src/git_feld.rs`. Dieser Nachtrag ersetzt Punkt 7 („Offen“) des Nachtrags „Feld `git` der Startdatei einer Sitzung“; die Punkte 1 bis 6 dort gelten
weiter, mit den Änderungen in Punkt 3. Unter Windows gibt es nichts davon (Schritt 6g ist dort nicht gebaut); `feld_bestimmen`, `agent_entfernen` und `nachholen` tun dort nichts.

1. **Der Ordner.** Für einen Start, für den das Feld `git` gilt (Punkt 1 des Nachtrags „Feld `git`“), legt der Dienst `<lauf.agenten>/<name>` an: Modus 0700, Besitzer das Konto des Dienstes, leer.
   **Der Name** (Entscheid des Inhabers des Startvertrags, 16.12.2026; ersetzt die Regel für `name` in Punkt 2 des Nachtrags „Feld `git`“): `<name>` ist `a-` und die ersten 32 Hexzeichen von SHA-256 über den Pfad
   des **von der Person gewählten** Ordners, ein Nullbyte und 16 Byte aus dem Zufall des Systems (`git_feld::zufall`: unter Unix `/dev/urandom`, unter Windows `ProcessPrng` über `getrandom` 0.3.4, dieselbe Fassung wie in `fenster`, `lauf` und `stelle`; scheitert die Quelle, gibt es keinen Namen und keinen Start; alt: „(`/dev/urandom`)“, das es unter Windows nicht gibt). Form und Länge bleiben (34 Zeichen, `[a-z0-9][a-z0-9-]{0,63}`). Der Dienst bildet ihn neu beim ersten Start
   eines Agenten, also wenn für den gewählten Ordner kein Name gespeichert ist, und speichert ihn vor dem Anlegen des Ordners in `<lauf.agenten>/<sha256 des gewählten Ordners>.name` (genau der Name, 34 Byte,
   Modus 0600; neue Datei `.name.neu` exklusiv, `fsync`, Umbenennen, `fsync` des Ordners). Jeder spätere Start desselben gewählten Ordners, das Fortsetzen, das Nachholen (Punkt 6) und das Lebensende (Punkt 5)
   nehmen den gespeicherten Namen, auch nach einem Neustart des Dienstes; keine Stelle berechnet ihn aus dem Ordner neu. Damit hat ein zweiter Agent für denselben gewählten Ordner nach dem Lebensende
   des ersten einen anderen Namen, und sein Holen nach `refs/agenten/<name>/zweige/*` überschreibt die Zweige des ersten nie. Ein neuer Name übernimmt nie einen Ordner, den es schon
   gibt. Eine Namensdatei, die eine Verknüpfung, keine gewöhnliche Datei des eigenen Kontos oder kein Name der Form ist, beendet den Start mit `git_agentenordner`, `Loeschen` mit `agent_ordner_nicht_entfernt` und das
   Nachholen mit `lauf.git_buendel` (fail closed). Ist der Zufall nicht lesbar, endet der Start mit `git_agentenordner`. Ein Start, der vor dem Ordner endet (etwa an `git_ohne_zweig`), speichert keinen Namen.
   alt: „`<name>` ist der Name des Agenten aus dem Hash des **von der Person gewählten** Ordners (Punkt 2 dort: `a-` und 32 Hexzeichen); derselbe gewählte Ordner ist derselbe Agent, auch beim Fortsetzen und nach
   einem Neustart des Dienstes.“ Ein Ordner, den es schon gibt (der Klon eines früheren Starts), muss ein echter Ordner des eigenen Kontos mit Modus 0700 sein; sonst endet der Start. Der Dienst legt nie etwas
   in einem vorhandenen Ordner an und ändert nie dessen Inhalt. Ein Start, der danach scheitert (zum Beispiel an der Stufe 5), lässt den leeren Ordner liegen.
2. **`lauf.agenten` (neu).** Optionaler Schlüssel von `lauf` in der Startdatei des Dienstes, ein absoluter Pfad wie `lauf.bestand`: der Datenbereich des Dienstes für die Agenten. Das Paket legt ihn an (Besitzer das Konto des
   Dienstes, Modus 0700) und trägt ihn ein; er liegt **außerhalb jedes Repos**, getrennt vom Zustandsordner von „Lauf starten“ (`/var/lib/werkbank/<nutzer>`, im Einschluss geschützt) und von jedem Ort des Dienstes.
   Der Dienst prüft bei jedem Start, dass er ein echter Ordner ist (keine Verknüpfung im Pfad, `canonicalize` ändert ihn nicht), dem eigenen Konto gehört, Modus 0700 hat, in keinem Arbeitsbaum liegt (kein `.git`
   im Ordner oder darüber) und sich mit **keinem** der folgenden Orte überschneidet (einer liegt im anderen oder beide sind gleich): `heim`, `zustand`, `sitzungen`, `gespraeche`, `laufzeit` und jeder Ordner von `programmordner` aus
   `lauf.json`; der Socket-Ordner des Dienstes, `lauf.sitzungen`, `lauf.gespraeche`, `lauf.ziellisten`, `lauf.laufzeit`, `lauf.entwurf`, `lauf.protokoll`, `lauf.marker_ordner`, `lauf.bestand` und `lauf.einstellungen`. Ein Ort, der sich nicht beurteilen
   lässt, gilt als Überschneidung. Fehlt der Schlüssel oder besteht eine Prüfung nicht, endet der Start in einem Repo mit `Ablehnung git_agentenordner` (`text` „Ordner des Agenten nicht anlegbar“,
   `code` gleich `grund`), bevor ein Ordner angelegt ist; ohne Repo oder ohne Tor braucht der Start den Schlüssel nicht. alt (Punkt 7 des Nachtrags „Feld `git`“): „Wer den leeren Ordner `<agent>` anlegt … ist nicht entschieden.“
3. **Die Startdatei.** `arbeitsordner` der Datei `<kennung>/start.json` ist der Ordner des Agenten, `git.repo` das Repo der Person, `git.name` der Name, `git.grundzweig` der Zweig (Punkt 2 dort).
   `start::schreiben` hat keinen Setzer für `arbeitsordner` mit `git`; der Dienst ersetzt den Wert in den Bytes des Schreibers und prüft das Ergebnis wie das Feld: Lesen mit `start::lesen_datei`, gleiche
   Werte, `start::schreiben(gelesen)` gleich den Bytes; sonst gibt es keine Datei und der Start endet mit `start_ordner`. Die Start-Struktur der Ansicht, die Liste, der Bestand, `Fortsetzen` und die Entwurfsmarken behalten den
   **gewählten** Ordner (L9: die Ansicht sieht nie den Ordner des Agenten). Der Eintrag des Agenten von „Lauf starten“ heißt jetzt `<zustand>/agenten/<sha256 des Ordners des Agenten>.json`
   (`agent` ist der Pfad des Ordners des Agenten, `name` der Name aus dem gewählten Ordner); der Dienst liest daraus ab dem zweiten Start den `grundzweig` (Punkt 2 dort). alt: „… `<sha256 des Arbeitsordners>.json` …“.
4. **Ein Agent je gewähltem Ordner (Grenze des Piloten).** Läuft für denselben gewählten Ordner schon eine Sitzung, die nicht beendet ist (eine ruhende zählt mit), oder wartet ein Start dafür auf die Stelle,
   lehnt der Dienst den zweiten Start mit `Ablehnung git_agent_laeuft` ab (`text` „Fuer diesen Ordner laeuft schon ein Agent“), bevor eine Kennung, ein Ordner der Sitzung oder eine Nummer vergeben ist. Grund:
   Der Ordner des Agenten ist der Klon dieses einen Agenten; zwei Läufe darin brächten „Lauf starten“ gegeneinander (Sperre `belegt`). Ein beendeter Agent kann mit demselben Ordner neu starten oder fortgesetzt werden.
   Die Sperre hängt nicht am Namen des Agenten: Ihr Schlüssel ist allein der gewählte Ordner (derselbe, dessen SHA-256 die Namensdatei benennt), wie vor dem 16.12.2026. Seit dem 16.12.2026 stammt der Name nicht mehr nur
   aus dem gewählten Ordner (Punkt 1); die Grenze bleibt trotzdem, bis sie jemand aufhebt (offen). alt: „Aufheben lässt sie sich erst, wenn der Name des Agenten nicht mehr nur aus dem gewählten Ordner stammt (offen).“
5. **Lebensende.** Löscht die Person ein Gespräch (`Loeschen`), und kein anderer Eintrag der Liste hat denselben gewählten Ordner, entfernt der Dienst für jede betroffene Sitzung mit Weg G, in dieser Reihenfolge und nach dem
   Entfernen der Gespräche (DI-E4): (a) holt er nach, was nur im Ordner des Agenten liegt (Punkt 6); (b) entfernt er den Anker `refs/agenten/<name>/basis` im Repo der Person mit denselben festen Aufrufen von git wie Punkt 2
   des Nachtrags „Feld `git`“ (`for-each-ref`, dann `update-ref -d`; das Repo ist der erste Ordner aufwärts vom gewählten Ordner mit `.git`, bei einem verknüpften Arbeitsbaum der gemeinsame Git-Ordner; kein Anker, etwa bei einer
   vollen Kopie, ist kein Fehler); (c) entfernt er `<lauf.agenten>/<name>` über den Deskriptor des Ordners der Agenten ohne Verknüpfungen zu folgen; (d) entfernt er den Eintrag `<hash>.json`, `.neu` und `.sperre` im Zustandsordner;
   (e) entfernt er zuletzt den gespeicherten Namen `<lauf.agenten>/<sha256 des gewählten Ordners>.name` (Punkt 1). `<name>` ist in jedem Schritt der gespeicherte Name. Die Zweige
   `refs/agenten/<name>/zweige/*` bleiben: Sie sind die Arbeit des Agenten und gehören der Person. Scheitert ein Schritt, ändert `Loeschen` nichts an Liste, Bestand, Kernen und Abonnements; es antwortet mit `Ablehnung` und dem
   `grund` `agent_nicht_geholt` (a), `agent_anker_nicht_entfernt` (b: das Repo ist weg, keine Rechte, git scheitert; nichts anderes wurde entfernt) oder `agent_ordner_nicht_entfernt` (c, d) und schreibt eine Zeile ohne Pfad
   auf die Fehlerausgabe (e wie c, d). Ein zweiter Aufruf wiederholt die Schritte, die noch fehlen. Ist kein Name gespeichert, tut der Dienst nichts. Gibt es den Ordner des Agenten nicht, entfallen (b) und (c), (d) und (e) gelten.
   alt: „Gibt es den Ordner des Agenten nicht, tut der Dienst nichts.“ Alle drei Gründe sind feste Gründe von `Loeschen` und tragen nur `grund`. Dazu der Zwischenstand `agent_wird_geholt` (Punkt 6, b), der keinen Fehler meldet.
   Ausnahme seit dem 16.12.2026 (Punkt 9): Steht `Loeschen` mit `agent_nicht_geholt` ohne Bündel oder mit `agent_anker_nicht_entfernt`, weil das Repo weg ist, trägt die Ablehnung zusätzlich das Feld `verlust`; eine zweite, eigene
   Bestätigung nimmt den Verlust an.
6. **Nachholen** (Vertrag `start`, Punkt 12, „Nachholen“; `lauf holen --buendel`). Endet „Lauf starten“ vor dem Holen (Schritt 5) hart, liegt das Bündel in `<zustand>/agenten/<sha256 des Ordners des Agenten>/ausgabe/<name>.bundle`.
   (a) *Nach einem harten Ende.* Endet das Kind einer Sitzung mit Weg G durch ein Signal (`Kindende` mit `code` über 128) und liegt dieses Bündel als gewöhnliche Datei da, ruft der Dienst einmal
   `<lauf.programm> holen --buendel <pfad>` mit der Umgebung von `lauf.env`, Start in `/`, Standardfehlerausgabe auf die des Dienstes, in einem eigenen Faden (Nachtrag 15.12.2026, Auftrag 3: Die Schleife liest und antwortet weiter; Ende des Aufrufs
   als `Botschaft::Holen` über den Weckweg DI-L11). Der Faden wartet höchstens 150 s (mehr als die 120 s je Schritt von „Lauf starten“; danach wird der Aufruf beendet und
   gilt als gescheitert). Läuft für denselben Ordner des Agenten schon ein Aufruf, startet der Dienst keinen zweiten. Das Kind des Aufrufs ist ein eigenes Kind des Dienstes: Die Jagd des Subreapers (Abschnitt 17) läßt seine pid aus, solange der Aufruf läuft, sonst erntet sie das beendete Kind vor dem Faden (`ECHILD`; gemessen als gelegentliches Scheitern des Falls `vor_dem_lebensende_holt_der_dienst_nach_und_scheitert_es_bleibt_alles_stehen`). Das Listenfeld `grund` ändert sich erst, wenn der Aufruf endete (bis dahin steht dort nichts). alt: „… und wartet höchstens 150 s; in dieser
   Zeit liest der Dienst sonst nichts“ (bis 15.12.2026). Jeder Exitcode außer 0 (nach Vertrag `start` 69 mit `lauf.git_buendel`), der Ablauf der Frist und ein Aufruf, der nicht startet, setzen `grund` des Listeneintrags auf `lauf.git_buendel`, wenn dort noch keiner steht; der Dienst macht nicht still
   weiter. Ein gewöhnliches Ende ruft nichts auf. (b) *Vor dem Lebensende* (Punkt 5, Schritt a) holt der Dienst ebenso nach, wenn das Bündel da ist, ebenfalls im eigenen Faden: `Loeschen` antwortet sofort mit `Ablehnung` und dem Zwischenstand `grund` `agent_wird_geholt` (ein Stand, kein Fehler: nichts
   wurde entfernt, die Sitzung steht in der Liste), merkt sich die Anfrage am Aufruf und läuft nach dessen Ende (Exitcode 0) noch einmal von vorn und schließt ab (Gespräche, Anker, Ordner, Eintrag, Liste); jede weitere `Loeschen` derselben Sitzung in dieser Zeit hängt sich an
   denselben Aufruf (ein Aufruf je Ordner, ein Zwischenstand je Anfrage). Scheitert der Aufruf, bleiben Ordner und Anker stehen, und jede wartende `Loeschen` endet mit `agent_nicht_geholt` wie bisher. Ein Betrachter, der inzwischen gegangen ist, bekommt
   keine Antwort; die Löschung läuft trotzdem zu Ende, denn die Bestätigung liegt der Anfrage bei. alt: `Loeschen` blockierte die Schleife bis zum Ende des Aufrufs (höchstens 150 s) und antwortete einmal. Liegt kein Bündel
   da, sagt der Eintrag aber `geholt: false` (das Kind endete hart, während der Harness lief, und es gibt nichts zu holen), endet `Loeschen` ebenfalls mit `agent_nicht_geholt`: Die Arbeit liegt dann nur im Ordner des Agenten, und erst der nächste Start von „Lauf starten“ für denselben Ordner holt sie.
7. **Fälle.** Außenfälle in `rust/crates/dienst/tests/git_feld.rs` (der echte Dienst, echtes git, ein Kind aus `/bin/sh`, das die Startdatei kopiert und den Aufruf `holen --buendel` aufzeichnet): `der_dienst_legt_den_leeren_ordner_des_agenten_an`,
   `ein_zweiter_start_fuer_denselben_ordner_wird_mit_eigenem_code_abgelehnt`, `ohne_den_ordner_der_agenten_endet_der_start_in_einem_repo_mit_eigenem_code`, `am_lebensende_gehen_ordner_eintrag_und_anker_und_die_zweige_bleiben`,
   `ein_anker_der_nicht_weg_geht_ist_ein_eigener_code_und_die_liste_bleibt`, `nach_einem_harten_ende_holt_der_dienst_das_buendel_nach`, `ein_normales_ende_ruft_holen_nicht_auf`,
   `vor_dem_lebensende_holt_der_dienst_nach_und_scheitert_es_bleibt_alles_stehen`, `ein_vermerk_nicht_geholt_ohne_buendel_haelt_das_loeschen_an`, `waehrend_das_nachholen_haengt_beantwortet_der_dienst_andere_anfragen_in_unter_einer_sekunde`
   (der Ersatz von `holen --buendel` wartet 10 s; währenddessen beantwortet der Dienst `Zustand` und den Start einer anderen Sitzung zusammen in unter 1 s, das Bündel liegt noch; Gegenprobe: derselbe Fall mit dem Stand vor dem Faden scheitert, weil die Antwort bis zum
   Ende des Aufrufs wartet), `ein_loeschen_antwortet_sofort_mit_dem_zwischenstand_und_schliesst_nach_dem_holen_ab`. Zum Namen (Punkt 1, 16.12.2026; das Holen ist dort ein echtes `git fetch` mit dem Refspec von „Lauf starten“):
   `zwei_agenten_nacheinander_haben_verschiedene_namen_und_die_zweige_des_ersten_bleiben` (für denselben gewählten Ordner; Gegenprobe: mit der alten Ableitung aus dem Ordner allein scheitert er),
   `waehrend_der_erste_agent_laeuft_lehnt_der_dienst_einen_zweiten_fuer_denselben_ordner_ab` (kein neuer Name, kein neuer Ordner; nach dem Ende derselbe Name),
   `nach_einem_neustart_des_dienstes_findet_das_lebensende_den_gespeicherten_namen` (mit Bestand). Der Vergleich der doppelten Werte (`GIT`, `UMGEBUNG`, `FESTE_WERTE`, `KONFIG_PFAD`,
   die Namen im Zustandsordner) mit den Quellen von `lauf`: `rust/crates/dienst/tests/lauf_git.rs`. Einheitstests in `src/git_feld.rs` (Ordner, Überschneidungen, Anker, verknüpfter Arbeitsbaum, Eintrag, gespeicherter Name
   und seine falschen Formen, neuer Name je Aufruf).
8. **Offen.**
   - Geschlossen am 15.12.2026 (Auftrag 3, Punkt 6): Der Dienst ruft `holen --buendel` in einem eigenen Faden auf (Punkt 6); `Loeschen` antwortet mit `agent_wird_geholt`. alt: „Der Dienst ruft `holen --buendel` in seiner Schleife und wartet bis zu 150 s; in dieser Zeit liest er
     sonst nichts.“
   - Geschlossen am 15.12.2026 (Auftrag 3): Das Paket legt `lauf.agenten` an und trägt es ein: `/var/lib/werkbank-agenten/<nutzer>` (Modus 0700, Besitzer der Nutzer, `/var/lib/werkbank-agenten` 0755 `root:root`; `postinst` Schritt 2, dritter Teil, Code 31;
     `purge` entfernt den Bereich; Vertrag `paket`, Fall `dienstkonfig-agenten-folgt-dem-nutzernamen`). alt: „Das Paket muss `lauf.agenten` anlegen und eintragen; bis dahin lehnt der Dienst jeden Start in einem Repo mit `git_agentenordner` ab.“
   - Der Dienst entfernt den Ordner `<zustand>/agenten/<sha256>/` (Ablage mit `ausgabe`) nicht; er gehört „Lauf starten“. Ein Agent, den der Dienst entfernt hat, hinterlässt dort höchstens einen leeren Ordner.
   - Der Eintrag `<hash>.json` gehört „Lauf starten“; der Dienst löscht ihn am Lebensende, weil der Folgestart desselben gewählten Ordners sonst mit `lauf.git_aufbau grund=eintrag` endet. Besser wäre ein Aufruf von „Lauf starten“ dafür.
   - Der Gesamtlauf mit dem echten `werkbank-lauf` (Schritt 6g, Einschluss, `holen --buendel` mit echtem Bündel) liegt in der Testwelt von `lauf` (`crates/lauf/tests`) und ist hier nicht gebaut; der Dienst prüft Form, Ordner und Aufruf,
     „Lauf starten“ nimmt den Ordner nach den eigenen Regeln (`ort_pruefen`: außerhalb jedes Arbeitsbaums, leer beim ersten Start, nicht in oder um `<git>`) an. Empfehlung: ein Fall in `lauf/tests` mit dem Ordner `<lauf.agenten>/<name>` aus diesem Nachtrag.
   - Die Entwurfsmarken des Dienstes (`entwurf_anfang`) beobachten den gewählten Ordner, nicht den Ordner des Agenten.
   - `Startdatei::mit_git` im Crate `start` (statt Einsetzen in die Bytes) ist nicht gebaut; das Crate `start` war nicht Teil dieses Auftrags.
   - Geschlossen am 16.12.2026 (Punkt 9): Ein hartes Ende während der Harness lief und ein Repo, das dauerhaft weg ist, ließen `Loeschen` für immer stehen. alt: „Entscheidung offen, ob eine zweite
     Löschbestätigung den Verlust in Kauf nehmen darf.“
   - Die Zahl der nicht geholten Commits kennt der Dienst nur als 0 (Eintrag `geholt: true`); sonst nennt er `unbekannt`. Er liest den Klon des Agenten nie auf dem Wirt, denn „Lauf starten“ liest ihn nur in seinem kurzen
     Einschluss. Eine genaue Zahl bräuchte einen Aufruf von „Lauf starten“ dafür (offen).
   - Die Referenz `dienst_ref.py` (Brücke) kennt das Feld `verlust` nicht; kein Fall der Referenz sendet es.
9. **Verlust annehmen** (Entscheid des Orchestrators, 15.12.2026; gebaut am 16.12.2026; Unix). Für zwei Lagen darf die Person den Verlust annehmen: (a) `agent_nicht_geholt` ohne Bündel, der Eintrag von „Lauf starten“
   sagt `geholt: false` (hartes Ende, während der Harness lief; Punkt 6, letzter Satz); (b) `agent_anker_nicht_entfernt`, weil das Repo der Person weg ist: Kein Ordner vom gewählten Ordner aufwärts hat ein `.git` (jeder Blick
   sagt „nicht da“), oder die Datei `.git` eines verknüpften Arbeitsbaums nennt einen gemeinsamen Git-Ordner, den es nicht gibt. Ein Ort, der sich nicht ansehen lässt, gilt nicht als weg (fail closed). Beide Lagen gelten nur,
   wenn der Name gespeichert ist und der Ordner des Agenten da ist. Die Prüfung sieht nur Dateien an und ruft nichts auf (`git_feld::verlust_bestimmen`).
   - **Erste Antwort.** Endet `Loeschen` ohne das Feld in einer dieser Lagen, trägt die `Ablehnung` neben `grund` das Feld
     `verlust`: `{"kennung": "v-<16 hex>", "agenten": [{"grund": "agent_nicht_geholt" | "agent_anker_nicht_entfernt", "ordner": "<lauf.agenten>/<name>", "commits": <Zahl> | "unbekannt"}]}`. `ordner` ist der Ordner unter `lauf.agenten`, der mit allem darin geht.
     `commits` ist die Zahl der Commits des Agenten, die das Repo der Person nicht erreicht haben: 0, wenn der Eintrag `geholt: true` sagt, sonst `unbekannt`. `kennung` ist `v-` und 16 Hexzeichen von SHA-256 über die Kennung der Sitzung
     und je Agent Grund, Ordner und Zahl (`git_feld::verlust_kennung`); derselbe Stand gibt dieselbe Kennung. Die Sitzung merkt sich die Kennung als Angebot, nur im Speicher (nach einem Neustart des Dienstes ist das Angebot weg).
     Sonst bleibt alles wie in Punkt 5: Nichts wurde entfernt.
   - **Zweite, eigene Bestätigung.** `Loeschen` mit dem zusätzlichen Schlüssel `verlust` (ein Text; ein anderer Typ ist `loeschen_form`). Die Regeln von DI-L3 Punkt 4 gelten vorher unverändert (beendet, `bestaetigung` gleich der Kennung). Dann:
     ohne Angebot für diese Sitzung `Ablehnung verlust_ohne_angebot` (das Feld ist nie der erste Schritt); ist `verlust` nicht genau das letzte Angebot, oder gibt der Stand jetzt eine andere Kennung (etwa weil inzwischen ein Bündel liegt
     oder kein Verlust mehr besteht), `Ablehnung verlust_stand_falsch`. In beiden Fällen wird nichts entfernt. Beide Gründe tragen nur `grund`. Gilt die Kennung, holt der Dienst für diese Agenten nichts nach und entfernt
     (Punkt 5, c bis e) den Ordner des Agenten, den Eintrag und den gespeicherten Namen; den Anker `refs/agenten/<name>/basis` entfernt er nur, wenn das Repo noch da ist, und scheitert das, endet es mit `agent_anker_nicht_entfernt`.
     Die Zweige `refs/agenten/<name>/zweige/*`, jeder andere Ref und der Arbeitsbaum der Person bleiben unberührt; die Ablage `<zustand>/agenten/<sha256>/` auch. Andere Agenten derselben `Loeschen` gehen den gewöhnlichen Weg.
   - **Protokoll.** Je angenommenem Verlust schreibt der Dienst nach dem Entfernen genau eine Zeile auf seine Fehlerausgabe: `wb-dienst: agent_verlust_angenommen <sitzung> <grund> commits <Zahl|unbekannt>`, ohne Pfad, ohne Namen, ohne Inhalt.
   - **Nie die Voreinstellung.** Ohne das Feld bleibt jedes `Loeschen` wie vor dem 16.12.2026 stehen. Die Ansicht sendet das Feld heute nicht (`ansicht::ziel::loeschen` kennt nur `sitzung` und `bestaetigung`); sie zeigt die Gründe von `Loeschen` nicht als eigenen Text.
   - **Unter Windows** gibt es keine Lage; das Feld führt dort immer zu `verlust_ohne_angebot` oder zum gewöhnlichen Weg.
   - **Fälle.** Außenfälle in `rust/crates/dienst/tests/git_feld.rs`: `ein_zweites_loeschen_nimmt_den_verlust_der_nicht_geholten_arbeit_an` (Lage a: die erste Anfrage mit dem Feld abgewiesen, das Angebot mit Kennung, Ordner und
     `unbekannt`, dieselbe Kennung bei gleichem Stand, falsche Kennung abgewiesen, ein inzwischen gelegtes Bündel macht das Angebot ungültig, nach jeder Ablehnung bleiben Ordner, alle Refs und Listeneintrag; nach der Bestätigung sind
     Ordner, Namensdatei, Eintrag und Anker weg, jeder andere Ref steht mit seinem Objekt, `holen --buendel` lief nie, genau eine Protokollzeile) und `ein_zweites_loeschen_nimmt_den_verlust_an_wenn_das_repo_weg_ist` (Lage b: Angebot mit
     `commits` 0, falsche Kennung abgewiesen, nach der Bestätigung Ordner, Eintrag und Name weg; das Repo zurück an seinem Ort hat alle Refs wie vorher, auch den Anker; die Protokollzeile). Gegenprobe ohne Bestätigung: die Fälle
     `ein_anker_der_nicht_weg_geht_ist_ein_eigener_code_und_die_liste_bleibt` und `ein_vermerk_nicht_geholt_ohne_buendel_haelt_das_loeschen_an` bleiben unverändert grün. Einheitstests in `src/git_feld.rs`:
     `ein_verlust_gilt_nur_fuer_die_zwei_gruende_und_seine_kennung_folgt_dem_stand`, `mit_angenommenem_verlust_geht_der_anker_eines_vorhandenen_repos_wie_immer`.

## Nachtrag 16.12.2026: Fester Aufruf unter Windows (Zusage an das Paket; Entscheid des Orchestrators, 16.12.2026)

Das Paket startet den Dienst unter Windows mit einem festen Aufruf ohne Pfad. Der Dienst findet die Startdatei der Person selbst.

1. **Aufruf.** `wb-dienst.exe --startdatei-der-person`. Das Argument steht allein. Mit einem weiteren Argument (auch einem Pfad oder
   `--version`) und unter Linux und macOS überhaupt endet das Programm mit Exitcode 2 und genau der Zeile
   `wb-dienst: Aufruf: wb-dienst.exe --startdatei-der-person steht allein und gilt nur unter Windows` auf der Fehlerausgabe. Es liest
   dann keine Startdatei und startet nichts. Ohne das Argument bleibt jeder Aufruf wie bisher (`programm`).
2. **Pfad.** `<ProgramData>\agent-workbench\lauf\<SID>\kern.json`.
   - `<ProgramData>` kommt aus `winsys::programmdaten`, nie aus der Umgebung und nie aus einem Argument.
   - `<SID>` ist die SID aus `TokenUser` des eigenen Tokens (`winsys::eigene_sid`), in der Form von `ConvertSidToStringSidW` mit
     großem `S`.
   - Abweichung vom Wortlaut des Entscheids: Der Entscheid nennt `SHGetKnownFolderPath(FOLDERID_ProgramData)`. `winsys::programmdaten`
     ist der eine Ort dieses Ordners. Es liest `ProgramData` aus `ProfileList`, denn `SHGetKnownFolderPath` folgt `%SystemDrive%` des
     Prozesses (in der VM gemessen am 02.12.2026, Doku von `winsys::programmdaten`). Damit hält der Bau die Regel „nie aus der Umgebung“.
3. **Geprüfte Rechte.** Die Datei wird mit `winsys::verwaltet_oeffnen` (Art Datei, Leser die Person) geöffnet und am Griff geprüft:
   - kein Reparse-Punkt auf dem Weg und am Eintrag, der Pfad nicht umgelenkt, auf dem Datenträger von Windows;
   - Besitzer die Administratoren (`BA`);
   - die geschützte Liste genau `(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<SID>)` in dieser Reihenfolge, ohne Flagge und ohne weiteren Eintrag,
     gelesen am Griff mit `winsys::deskriptor` (`person_liste_genau` in `src/sys/windows.rs`).
   Jede Abweichung endet mit Exitcode 2 und der Zeile `wb-dienst: Startdatei der Person ungueltig: <code>`. `<code>` ist einer von
   `person.sid`, `person.programmdaten`, `person.fehlt`, `person.umgelenkt`, `person.art`, `person.volume`, `person.besitzer`,
   `person.liste`, `person.form` und `person.nicht_lesbar`.
4. **Start.** Danach härtet der Dienst die Suche nach DLLs wie in `programm` und startet `programm` mit genau diesem Pfad. Die Prüfung
   der Startdatei nach DI1a (Nachtrag 10.12.2026) gilt dann unverändert; sie nimmt den Besitzer `BA` an.
5. **Ort im Code.** `aufruf` in `src/lib.rs` (ruft `main`), `person_aufruf` und `startdatei_der_person` in `src/sys/windows.rs`.
   Neues `unsafe`: keines.
6. **Fälle.** Alle Systeme: `tests/startdatei_der_person.rs` (das Argument mit einem Pfad, doppelt und mit `--version`; unter Unix
   allein; ohne das Argument wie bisher). Windows (VM): `sys::windows::person_tests` (der Pfad, die genaue Liste mit elf Abweichungen,
   die Codes, die Startdatei der Person auf dem Rechner).

## Nachtrag 16.12.2026: Kostenwache (DI-K1; Vertrag `kosten-auswertung`, Abschnitt 15)

Der Dienst ist der Ort der Kostenwache aus Abschnitt 15 des Vertrags `kosten-auswertung` (A86). Dort stehen der Kern, die Meldung und ihre Fehler; dieser Nachtrag legt fest,
wie der Dienst sie betreibt. Freigabe: Entscheide des Orchestrators, 16.12.2026 (OPEN 8 und 9 des Vertrags `kosten-auswertung`; Anschluss in Dienst und Ansicht). Der Bau ist
`rust/crates/dienst/src/kostenwache.rs`; der Dienst nimmt das Crate `kosten` als Pfadabhängigkeit.

**DI-K1.**

1. **Start.** Nach dem Laden der Ebenen (DI-E2) bildet der Dienst die Einstellung mit `kosten::anschluss::aus_stand` aus seinem geladenen Stand und baut die Wache über
   `lauf.protokoll` mit dem Fenster aus Vormonat und laufendem Monat nach seiner Uhr in UTC. Hat ihr Kern keine Meldung (Option aus oder kein Budget), gibt es keinen Faden und
   keine Meldung. Ohne `lauf` oder ohne `lauf.protokoll` gibt es ebenfalls keinen Faden. Eine Änderung der vier Schlüssel `kosten.*` wirkt erst nach einem Neustart des Dienstes.
2. **Eigener Faden.** Der Faden `kostenwache` liest und rechnet allein; er ruft sofort einen Takt und danach alle `kosten::betrieb::TAKT_MS` (5000 ms) einen weiteren. Hat sich der
   Inhalt der Meldung ohne `art` und `t` geändert, schickt er ihn als `Botschaft::Kosten` über den Weckweg (DI-L11). Die Schleife liest die Kette nie, schreibt keine Kettenzeile
   und wartet nie auf den Faden. Hängt die Wache (etwa an einem langsamen Datenträger), liest und antwortet die Schleife weiter. Der Faden startet keinen Prozess; die Liste der
   eigenen Kinder (Abschnitt 17) bleibt darum unberührt. Wechselt der Monat nach der Uhr des Dienstes, verschiebt der Faden das Fenster und prüft die Quelle `gateway` ganz.
3. **Nur Admins.** Die Nachricht `Budgetwarnungen` (Rahmen `Nachricht`, Form in Abschnitt 15.5 des Vertrags `kosten-auswertung`, dazu `t` nach DI7) bekommt nur ein Betrachter des lokalen
   Wegs, dessen Pseudonym `Ebenen::ist_admin` als Admin beurteilt. Ein Betrachter der Brücke bekommt sie nie, auch nicht mit dem Pseudonym eines Admins; ein Nichtadmin und ein
   Betrachter ohne Pseudonym bekommen sie nie. Die Nachricht trägt keine Sitzung, keine Route, kein Pseudonym, kein Konto und keinen Pfad. Sie trägt die Liste `budgets` aus Abschnitt 15.5 des
   Vertrags `kosten-auswertung` (Nachtrag 21.12.2026, OPEN 11) unverändert aus dem Kern; der Dienst ergänzt nur `art` und `t`.
4. **Zeitpunkt.** Ein Admin bekommt die letzte Meldung beim Verbinden nach `Fristen` und vor `Startwahl` (DI12 Punkt 10 bleibt: `Startwahl` ist die letzte Nachricht des Satzes)
   und, weil das Pseudonym erst mit der Antwort der Stelle kommt, nach dieser Antwort („Kanal zur Stelle“, Punkt 9). Bei jeder neuen Meldung des Fadens bekommt sie jeder Admin.
5. **Ende des Fadens.** Endet der Faden von selbst (auch durch eine Panik), schickt er `Botschaft::Kosten` ohne Inhalt. Die Schleife schickt dann die letzte Meldung mit der
   Störung `{"code": "ka.wache_beendet"}` an jeden Admin und läuft weiter. Ein Halt durch den Dienst selbst (Ende des Dienstes) meldet nichts.
6. **Kettenzeile (OPEN 9 des Vertrags `kosten-auswertung`).** Für jede Warnung im Fenster, für die die Quelle `kosten` in `lauf.protokoll` noch keine Zeile
   `kosten.budget_ueberschritten` mit demselben `projekt`, `kunde` und `monat` hat, hängt der Faden genau eine Zeile an (Vertrag 5, Abschnitt 6.13; `formate::kette::anhaengen_zeile`).
   Er sucht sie vorher mit `formate::kette::letzte_zeile_der_art`. Scheitert das Suchen oder das Schreiben, bleibt die Zeile fällig und der nächste Takt versucht es wieder. Kein Lauf
   hält an, und die Meldung an die Admins hängt davon nicht ab. Nach einem Neustart findet der Faden die Zeile und schreibt keine zweite.
7. **Fail open.** Kein Fehler der Wache hält einen Start, einen Lauf oder eine Antwort des Dienstes an; jeder ändert nur `stoerung` (Abschnitt 15.7 des Vertrags `kosten-auswertung`).
8. **Fälle.** Kein Außenfall des Dienstes hat einen Admin („Admin ohne Fall“) oder setzt `kosten.*`; darum hat keiner einen Faden, und keine Erwartung unter
   `rust/crates/dienst/tests/erwartet/` ändert sich (hergeleitet). Einheitstests in `src/kostenwache.rs`: `eine_haengende_wache_haelt_die_schleife_nicht` (Punkt 2: die Wache hängt bis zu 10 s;
   der Start des Fadens und fünf Runden des Weckwegs kehren zusammen in unter 1 s zurück; die Meldung kommt, sobald die Wache weiterläuft; ein Halt durch den Dienst meldet nichts),
   `das_ende_des_fadens_kommt_an` (Punkt 5), `nur_admins_des_lokalen_wegs` (Punkt 3), `der_monat_der_uhr` (Punkt 1). In der Ansicht: `tests_budget` in `ansicht/src/ziel.rs` (Form, Beträge)
   und in `ansicht/src/kern.rs` (eine neue Warnung wird einmal angekündigt, die erste Meldung einer Verbindung nie).
   Der Außenfall mit dem echten Dienst steht als Programmtest in `rust/crates/dienst/tests/kostenwache.rs` (kein Fall unter `faelle/`, weil ein Fall einem Betrachter kein Pseudonym geben kann): Der Dienst läuft
   mit dem Ersatz der Stelle (der dem Konto des Tests ein Pseudonym gibt), einer Firmenvorgabe mit diesem Konto als Admin und einem Budget, und im Prüfbau (Merkmal `pruefbau`) mit dem Schalter
   `WB_PRUEF_KOSTENWACHE_HAENGT_MS=10000`. Der Schalter verlängert nur die Wache: Jeder Takt wartet die angegebene Zeit (höchstens 60000 ms), bevor er liest und rechnet, und danach läuft der Takt
   unverändert; er schaltet keine Prüfung ab. Der Code steht hinter `#[cfg(feature = "pruefbau")]`; im ausgelieferten Bau liest der Dienst keine Variable dafür. Erwartung: Solange die Wache hängt, beantwortet der Dienst
   `Zustand` in unter 1 s, und der Admin bekommt `Budgetwarnungen` erst, nachdem das Hängen vorbei ist, frühestens 10 s nach dem Start des Dienstes (die Wache hing also im eigenen Faden, nicht in der Schleife). Im
   ausgelieferten Bau zeigt `ohne_pruefbau_liest_der_dienst_den_schalter_nicht`, dass die Variable ohne Wirkung bleibt (die Meldung kommt ohne Wartezeit). Derselbe Fall prüft, dass jede `Budgetwarnungen` die Liste `budgets` als Liste trägt (Nachtrag 21.12.2026). Gegenprobe: Liefe die Wache im Faden der Schleife,
   hielte sie die Schleife für die ganze Dauer des Hängens; der Einheitstest `eine_wache_im_faden_der_schleife_hielte_die_schleife` (`src/kostenwache.rs`) misst dasselbe Hängen im Faden des Aufrufers und bricht
   die Grenze von 1 s. Von Hand für das ganze Programm: Die Schleife ruft den Takt der Wache selbst auf (ein Aufruf von `Schritt::schritt` der `Echt` in `post_abholen` in `src/dienst.rs` bei jedem Durchlauf) und
   startet keinen Faden; dann steht die Schleife die 10 s des Schalters, und der Programmtest ist rot.
9. **Offen.**
   - alt: Ein Außenfall mit dem echten Dienst, einem Admin, einer Firmenvorgabe mit Budget und einer Wache, die 10 s hängt, während `Zustand` in unter 1 s antwortet (wie der Fall
     `waehrend_das_nachholen_haengt_beantwortet_der_dienst_andere_anfragen_in_unter_einer_sekunde`), ist nicht gebaut: Ein Fall kann einem Betrachter kein Pseudonym geben, und die Wache hat
     keinen Schalter zum Hängen im ausgelieferten Bau. Empfehlung: ein Schalter nur im Prüfbau (`pruefbau`) und ein Pseudonym über den Ersatz der Stelle.
     Der Außenfall ist gebaut (Punkt 8, `tests/kostenwache.rs`), mit genau dieser Empfehlung; er ist geschrieben und gelesen, aber noch nicht gelaufen.
   - alt: Mit dem Crate `kosten` kommt dessen Merkmal `float_roundtrip` von `serde_json` in den Bau des Dienstes. Ob das eine Ausgabe des Dienstes ändert, zeigt erst der Lauf der Fälle.
     Das Merkmal steht jetzt mit einem Satz Begründung in `rust/crates/dienst/Cargo.toml` (wie in `formate`); `formate`, eine Abhängigkeit des Dienstes, schaltet es schon vorher ein, ein neues Paket kommt nicht dazu.
     Ob der Lauf der Fälle eine Abweichung zeigt, steht noch aus.
   - Die Zeilennummern in `rust/mutants/dienst.liste` für `src/dienst.rs` verschieben sich durch die angehängten Stellen.

## Nachtrag 16.12.2026: Der Codec der Rahmen liegt im Crate `rahmen` (Entscheid des Inhabers `dienst`, 16.12.2026)

Der Codec des Rahmens aus Abschnitt 5 liegt in einem eigenen Crate, `rust/crates/rahmen`: die Länge `n` (vier Byte big endian, `n` zählt die Art und die Nutzlast), die Höchstgröße `n = 1 048 576` hinein, das Schreiben eines Rahmens (`rahmen`) und das Lesen aus Bytes (`naechster`, `Eingang`) mit den beiden Fehlern des Kopfes `laenge_ungueltig` (`n` ist 0) und `rahmen_zu_gross` (`n` ist größer als die Höchstgröße; bekannt, sobald die vier Byte des Kopfes da sind). Das Crate hat keine Abhängigkeit außer `std`, kein `unsafe` und kennt weder eine Art noch einen Zustand des Dienstes.

Der Dienst (`rust/crates/dienst/src/rahmen.rs`) und die Brücke (`rust/crates/bruecke/src/dienst.rs`) nehmen den Codec von dort; der Dienst behält in `rahmen.rs` nur die Arten (`A_*`). Der Läufer folgt. Dienst, Brücke und Läufer bilden damit für dieselbe Art und Nutzlast dieselben Byte; die Fälle `bytes_der_leitung` im Crate und im Dienst und `the_frame_bytes_are_the_same_as_those_of_the_service` in der Brücke halten dieselbe Tabelle von Hand geschriebener Byte. Das Verhalten ändert sich nicht: die Höchstgröße, die Fehlerfälle und die Codes sind dieselben wie vorher. Die Angaben „`rahmen.rs`, `code`“ im Abschnitt DI3 (Grenze hinaus, `Ablehnung` und `Fehler`) meinen seitdem `KopfFehler::code` im Crate `rahmen`; alt: sie nannten die Datei `rahmen.rs` des Dienstes.

## Nachtrag 18.12.2026: Sauberes Ende eines Laufs (Linux; Entscheid des Orchestrators, 18.12.2026)

Zusage für die erste lauffähige Version unter Linux: Das normale Ende und der harte Abbruch eines Laufs lassen keinen Prozess und keinen Socket des Laufs zurück. Dieser Abschnitt fasst zusammen, welche Stelle welchen Rest räumt, und nennt die Fälle, die es belegen. Er ändert kein Verhalten; die Regeln selbst stehen in Abschnitt 17 (Subreaper und Waisen), in Abschnitt 18 (Meldung), in DI12 Punkt 12 und 15 (Sitzungsende und Nummern) und im Vertrag `start` („Lebensdauer des Such-Prozesses“, „Elternprozess des Starters“).

1. **Wer räumt was.** Die Linien greifen ineinander; jede reicht für einen Teil der Fälle allein.
   - Der Einschluss (`bwrap --die-with-parent`, eigener PID-Namensraum) beendet den Harness mit allem darin, sobald der Starter endet.
   - Das Trampolin setzt `PR_SET_PDEATHSIG = SIGKILL` für den Starter und `SIGTERM` für Suche und Modellweg. Der Wächter (`werkbank-lauf-kind --wache`) beendet beide Kinder auch dann, wenn das Todessignal wegen des Profils nicht ankommt, und entfernt den Sitzungsordner und den Socket-Ordner des Laufs.
   - Der Dienst ist Subreaper und beendet am Ende einer Sitzung deren Waisen (Abschnitt 17).
   - Der Terminal des Laufs ist die PTY des Dienstes. Endet der Dienst, schließt der Kernel den Master und schickt `SIGHUP` an `werkbank-lauf`, das ihn an den Starter weiterreicht.
   - Beim nächsten Vergeben einer Nummer räumt der Dienst einen verwaisten Socket-Ordner des Laufs (DI12 Punkt 15b).
2. **Gemessen am 18.12.2026** (Linux-Baurechner, echter Dienst als eigener Prozess, echtes `werkbank-lauf`, `bwrap`-Ersatz mit schlafendem Harness; für den Einschluss mit echtem `bwrap` der Fall `g1h`): In vier Enden bleibt nichts zurück. Weder lebt nach höchstens 30 s ein Prozess der Welt oder der Harness, noch liegt ein Eintrag in `lauf.laufzeit` oder `lauf.sitzungen`.
   - Der Harness endet von selbst (normales Ende).
   - `werkbank-lauf` endet durch SIGKILL, der Dienst läuft weiter; mit echtem `bwrap` gilt dasselbe (Fall `g1h`).
   - Der Dienst endet durch SIGKILL, ohne `systemd`.
   - Der Dienst endet durch SIGTERM; er endet mit 0 und sein Ordner ist leer.
3. **Rest nach SIGKILL des Dienstes.** Nach SIGKILL des Dienstes liegen in seinem Ordner `dienst.sock` und `s-<n>` (mit der Startdatei und, auf der Cloud-Route, dem Schlüssel der Wegwerf-CA). Der Dienst räumt sie nicht, denn Abschnitt 4 Punkt 4 und 7 verbieten es ihm: Er ersetzt und löscht nie einen vorhandenen Eintrag, und der nächste Start endet mit 3. Im Paket entsteht der Rest nicht, weil `RuntimeDirectory=werkbank` den Ordner beim Ende der Einheit entfernt und die Einheit mit dem Hauptprozess auch jeden Prozess in ihrer Kontrollgruppe beendet (`KillMode` ist der Vorgabewert). Gemessen am 18.12.2026 mit einer Einheit `systemd --user` derselben Form (`RuntimeDirectory`, kein `Restart`, ein Kind in eigener Sitzung): Nach SIGKILL des Hauptprozesses war das Kind nach 1 s beendet und der Ordner samt Socket entfernt. Wer den Dienst ohne diese Einheit startet, räumt den Ordner selbst.
4. **Nicht gemessen.** Der Weg unter dem AppArmor-Profil `werkbank-einschluss` auf Ubuntu 26.04 ist auf dem Baurechner nicht gemessen (dort gibt es kein AppArmor). Der Wächter ist für genau diesen Weg gebaut (Vertrag `start`, Wächter, Punkt 3). Der Lebenszyklustest auf dem Firmenlaptop belegt ihn.
5. **Fälle.** `rust/crates/lauf/tests/kreuz.rs`: `ende_normal_hinterlaesst_nichts`, `hartes_ende_von_lauf_hinterlaesst_nichts`, `hartes_ende_des_dienstes_hinterlaesst_keinen_prozess`, `ende_des_dienstes_mit_sigterm_hinterlaesst_nichts` und die Kontrolle `kontrolle_die_pruefung_sieht_einen_uebrig_gebliebenen_prozess` (ein liegengebliebener Prozess der Welt wird gefunden). `rust/crates/lauf/tests/einschluss.rs`: `g1h_the_world_ends_when_the_program_is_killed`. Eine Gegenprobe, die einen Fall ohne eine einzelne Linie rot macht, gibt es nicht: Nimmt man dem Trampolin Todessignal, `setsid` und Wächter, endet der Lauf in den Fällen B und C trotzdem sauber, weil Subreaper und PTY die Reste beenden (gemessen am 18.12.2026; die Linien decken einander).

## Nachtrag 18.12.2026: MCP-Hub je Sitzung (DI-H; Vertrag `mcp-hub`, Abschnitte 2 und 9; Linux)

Der Kern-Dienst startet für eine Sitzung den MCP-Hub (Vertrag `mcp-hub`) als Nutzer-Einheit und reicht nur dessen Socket in den Einschluss.
Der Hub läuft außerhalb des Einschlusses unter dem Konto der Person. Vorbild ist die Suche (Vertrag `such-socket`, Abschnitt 4): ein Prozess
je Sitzung draußen, im Einschluss nur ein Socket an einem festen Pfad, die Identität aus dem Start und nie aus einer Anfrage. Der Schreiber ist
`rust/crates/dienst/src/mcp_hub.rs`. Unter macOS und Windows gibt es keinen Hub (Vertrag `mcp-hub`, Abschnitt 9): Der Dienst startet dort nie
einen, und keine Sitzung bekommt einen MCP-Eintrag `werkbank`.

1. **Schlüssel `lauf.mcp_hub` der Startdatei (DI1).** Wahlfrei, genau `{"ordner": <Pfad>, "stand": <Pfad>, "halter": <Pfad>}`, jeder Wert ein
   absoluter Pfad wie bei `lauf.sitzungen`; jede andere Form ist Exit 2 (`lauf`). Ohne den Schlüssel startet der Dienst nie einen Hub, und keine
   Sitzung hat MCP-Werkzeuge (wie bisher).
   - `ordner`: der Ordner der Hub-Ordner, im Paket `/run/user/<uid>/werkbank/hub`. Er muss der Ordner `%t/werkbank/hub` der Einheiten aus
     Vertrag `mcp-hub`, Abschnitt 9 sein; `%t` ist für den Nutzer-Manager `/run/user/<uid>`. `/run/user/<uid>/werkbank` ist das
     `RuntimeDirectory` der Kern-Einheit (0700).
   - `stand`: der Ordner der Pins (Vertrag `mcp-hub`, Abschnitt 4), im Paket `<heim>/.local/state/werkbank/hub-stand`. Er bleibt über die
     Sitzungen hinweg; sonst wäre jede Liste beim nächsten Start wieder `erstmals`. Der Dienst legt ihn an, wenn er fehlt (nur das letzte
     Segment, Modus 0700); ein vorhandener Eintrag muss ein Ordner des eigenen Kontos mit Modus genau 0700 sein, kein Verweis.
   - `halter`: die Konfiguration des Halters, im Paket `/etc/werkbank/halter.json` (`root:root`, 0644; Vertrag `halter`, Abschnitt 2.3).
2. **Wann.** Beim Start einer Sitzung (`Starten`, `Fortsetzen`, `Wiederbeleben`, auch der Start eines Workers), nach dem Ordner der Sitzung und
   vor dem Kind `lauf`, wenn alles gilt: `lauf.mcp_hub` steht in der Startdatei, und mindestens ein Server steht in `mcp` der Einstellungen
   (Vertrag 2) und als Schlüssel in `server` von `halter.json`. Die Server der Sitzung sind diese Schnittmenge in der Reihenfolge von `mcp`.
   Ein Server nur auf einer Seite fehlt ohne Code. Ist die Schnittmenge leer (auch: `mcp` fehlt oder ist leer), startet kein Hub und es gibt
   keinen Code. `halter.json` liest der Dienst nur, wenn `mcp` mindestens einen Server nennt.
3. **Was der Dienst tut, in dieser Reihenfolge.**
   1. `halter.json` lesen: eine gewöhnliche Datei ohne Verweis, höchstens 1 048 576 Byte, ein JSON-Objekt mit dem Objekt `server`. Der Dienst
      nimmt nur die Schlüssel von `server`; er liest keinen anderen Teil und keinen Schlüssel eines Geheimnisses (die Datei hat keine).
   2. Die Server prüfen: jeder eine Kennung `^[a-z0-9][a-z0-9._-]{0,63}$` ohne `__`, höchstens 16 (Vertrag `mcp-hub`, Abschnitt 2).
   3. `person` bestimmen: das Pseudonym des eigenen Kontos über die Stelle (`person.pseudonym` mit `uid-<euid>` auf `stelle-kern`, wie
      DI-L11 Punkt 4). Der Hub läuft unter diesem Konto, also handelt er für diese Person. Ohne `lauf.stelle` gibt es kein Pseudonym.
   4. `stand` sicherstellen (Punkt 1).
   5. Den Ordner `<ordner>/<sitzung>` mit Modus 0700 neu anlegen (`<ordner>` selbst nur das letzte Segment, 0700, wenn er fehlt). Ein
      vorhandener Eintrag `<ordner>/<sitzung>` wird nie übernommen: Er ist ein Fehler, und der Dienst lässt ihn stehen.
   6. `<ordner>/<sitzung>/start.json` schreiben, Modus 0600, exklusiv: RFC 8785 nach Vertrag `mcp-hub`, Abschnitt 2, mit genau
      `fassung` 1, `sitzung` (die Kennung `s-<n>`), `lauf` (dieselbe Kennung), `person`, `server` (Punkt 2), `stand` (Punkt 1) und
      `stelle` (`{"ordner": <lauf.stelle.ordner>, "uid": <erwartete uid aus lauf.stelle.erwartet>}`). Kein `daten_max` (Vorgabe des Hubs).
   7. `systemctl --user start werkbank-mcp-hub@<sitzung>.socket` (Programm `/usr/bin/systemctl`, leere Umgebung außer
      `XDG_RUNTIME_DIR=/run/user/<euid>` und `PATH=/usr/bin:/bin`, Frist 10 s, danach SIGKILL). Exit 0 heißt gestartet. Die Einheit legt
      `<ordner>/<sitzung>/mcp.sock` an; der Hub selbst startet erst mit der ersten Verbindung.
   8. Das Kind `lauf` bekommt das Paar `--mcp-hub <ordner>/<sitzung>/mcp.sock` vor der Startdatei, nach `--gate-kanal`, wenn beide da sind.
      Ohne Hub fehlt das Paar, und der Aufruf ist Byte für Byte der bisherige.
4. **Fehler: fail closed.** Scheitert einer der Schritte 1 bis 7, startet die Sitzung ohne MCP-Werkzeuge: kein Paar `--mcp-hub`, kein Eintrag
   `werkbank` im Harness. Nie greift der Dienst auf einen direkten Server, eine andere Datei oder einen anderen Ordner zurück. Der Dienst
   räumt, was er in diesem Start angelegt hat (Punkt 5), und schreibt eine Zeile in sein Betriebsprotokoll (stderr):
   `wb-dienst: mcp-hub <sitzung> <code>`, ohne Pfad, Server oder Text des Systems. Die Codes:

   | Code | Schritt |
   |---|---|
   | `dienst.hub_halter` | 1: `halter.json` fehlt, ist kein gewöhnlicher Eintrag, zu groß oder außerhalb der Form |
   | `dienst.hub_server` | 2: ein Server außerhalb der Form oder mehr als 16 |
   | `dienst.hub_person` | 3: kein `lauf.stelle`, die Stelle antwortet nicht oder ohne Pseudonym |
   | `dienst.hub_stand` | 4: `stand` fehlt und lässt sich nicht anlegen, oder ist kein eigener Ordner mit 0700 |
   | `dienst.hub_ordner` | 5 und 6: Ordner vorhanden oder nicht anlegbar, Datei nicht schreibbar |
   | `dienst.hub_einheit` | 7: `systemctl` nicht startbar, Exit nicht 0 oder Frist überschritten |

   Die Sitzung selbst startet trotzdem; sie wird nicht abgelehnt. Grund: Die MCP-Werkzeuge sind ein Zusatz, und ohne Hub erreicht der Agent
   kein MCP-Werkzeug (Punkt 7).
5. **Ende.** Endet die Sitzung (Kindende), scheitert ihr Start nach Schritt 7, oder endet der Dienst, ruft der Dienst
   `systemctl --user stop werkbank-mcp-hub@<sitzung>.socket werkbank-mcp-hub@<sitzung>.service` (dieselbe Umgebung und Frist) und entfernt
   danach `<ordner>/<sitzung>` mit `start.json` und `mcp.sock` relativ zum geöffneten Ordner `<ordner>` (`loeschen.rs`, ohne einem Verweis
   zu folgen; nur Einträge der Namen `start.json` und `mcp.sock`, sonst bleibt der Ordner stehen). Der Ordner `stand` bleibt. Ein
   Fehler beim Stoppen ändert nichts am Ende der Sitzung; er steht als `wb-dienst: mcp-hub <sitzung> dienst.hub_stopp` im Protokoll.
6. **Im Einschluss (Vertrag `start`, Crate `einschluss`).** Mit `--mcp-hub <pfad>` bindet der Einschluss nur diesen einen Socket, nur lesend,
   an den festen Pfad `/run/werkbank/mcp.sock` (`einschluss::GAST_MCP_SOCKET`). Kein anderer Pfad des Hub-Ordners kommt hinein, weder
   `start.json` noch `stand` noch `<ordner>`. Der Harness spricht MCP über stdio; im Einschluss verbindet das Programm `werkbank-mcp-shim`
   (Crate `mcp-hub`, zweites Programm) stdin und stdout mit dem Socket, Byte für Byte, ohne eigenes Verständnis von MCP. Die
   Harness-Konfiguration bekommt genau einen zusätzlichen MCP-Eintrag `werkbank` mit dem Programm `werkbank-mcp-shim` ohne Argumente. Ohne
   `--mcp-hub` gibt es weder den Socket noch den Eintrag. Den Teil von `lauf` (Option, Feld der Beschreibung, Eintrag je Harness, der
   Shim neben `programme.such_mcp`) legt der Vertrag `start` fest, Abschnitt „MCP-Hub der Sitzung“. Ob ein Werkzeug von `werkbank`
   laufen darf, entscheidet weiter das Gate.
7. **Gegenproben.**
   - Der Agent erreicht keinen anderen Hub-Socket: Im Einschluss liegt nur `/run/werkbank/mcp.sock`; `/run/user/<uid>` ist dort leer
     (Messung M1 vom 21.11.2026, Vertrag `start`), also auch `<ordner>` und jeder Socket einer anderen Sitzung.
   - Der Agent erreicht keinen MCP-Server direkt: Der Schlüssel liegt beim Halter, das Netz des Einschlusses lässt nur die Ziele des
     Modellwegs zu, und der Harness kennt außer `werkbank` und der Suche keinen Server.
   - Ohne Hub kein MCP-Werkzeug: Ohne `lauf.mcp_hub`, ohne Server in beiden Listen und nach jedem Fehler aus Punkt 4 bekommt `lauf` kein
     Paar `--mcp-hub`; der Fall `ohne_hub_kein_paar_und_kein_ordner` in `src/mcp_hub.rs` prüft das.
   - Ein Hub-Ordner, der schon da ist (auch ein Verweis), wird nie benutzt (`ein_vorhandener_hubordner_wird_nicht_benutzt`).
8. **Steuerung im Test.** `systemctl` steht hinter der Schnittstelle `mcp_hub::Einheit` (`starten`, `stoppen`). Der Dienst nimmt im
   ausgelieferten Bau immer `Systemctl`; die Tests geben eine Attrappe. Der Weg Kern -> Socket -> Shim läuft im Test mit dem echten Programm
   `werkbank-mcp-hub` (Prüfbau) gegen einen Ersatz-Halter: `rust/crates/dienst/tests/mcp_hub_weg.rs`. Die Attrappe der Einheit bindet
   `mcp.sock` wie die Socket-Einheit und startet bei der ersten Verbindung den Hub wie die Service-Einheit (`--start <ordner>/<sitzung>/start.json`).
9. **Offen.**
   - Die Einheiten selbst, das Programm `werkbank-mcp-shim` unter `/usr/lib/werkbank`, die Rollengruppe `wb-hub` und der Schlüssel
     `lauf.mcp_hub` in der Startdatei des Pakets baut der Paketvertrag.
   - Die Regel des Gate für die Werkzeuge von `werkbank` (Vertrag `start`, Abschnitt „MCP-Hub der Sitzung“, Punkt 5).
   - Ein Lauf unter echtem systemd mit echtem Harness ist nicht gemessen; gemessen ist der Weg mit der Attrappe der Einheiten (Punkt 8).

## Nachtrag 18.12.2026: Identitätsdienst im Dienst (Notfall-Liste der Admins, Rolle `freigabe`)

Freigabe des Betreibers, 18.12.2026, auf die Anwenderrückmeldung zu A211. Form und Regeln stehen im Vertrag Regelebenen, Abschnitt 15.23
(Regeln 7 und 8); die Kettenzeile in Vertrag 5, Abschnitt 6.16. Dieser Nachtrag legt fest, was der Dienst tut.

### DI-I1 Datei des Identitätsdienstes im Lauf

Verlangt die geladene Firmenvorgabe die Datei (`identitaet.datei: true`), liest der Dienst sie beim Start und vor jeder Prüfung eines
Rechts erneut, sobald 10 Sekunden seit dem letzten Lesen vergangen sind oder `gueltig_bis` erreicht ist: vor `Einstellungen`,
vor `EinstellungSetzen` und vor einer `Freigabe` (DI-L6). Er liest sie mit derselben Prüfung des Lesers wie die Firmenvorgabe
(`vorgabe_leser::identitaet_lesen`; unter Windows noch nicht, dort gilt `identitaet.fehlt`).

### DI-I2 Kontenliste nur im Notfall

1. Ist die Datei gültig, sind nur die Admins aus ihr Admins. Die Konten der Liste `admins` der Firmenvorgabe sind dann keine Admins.
2. Fehlt die Datei, ist sie abgelaufen oder ungültig, sind die Konten der Liste Admins im Notfall. Bevor der Dienst einem von ihnen ein
   Recht gibt, schreibt er die Zeile `admin.notfall` in die Kette der Quelle `admin` im Ordner `lauf.protokoll` (Vertrag 5,
   Abschnitt 6.16): `wer` ist das Pseudonym, `grund` der Code der Datei. Das Konto steht nie in der Zeile.
3. Stellen: vor der Nachricht `Einstellungen` an diesen Betrachter (die Sicht eines Admins); vor einer Änderung des Schreibwegs
   (Stufe 0); vor einer anderen Änderung nur, wenn sie ohne das Admin-Recht abgelehnt würde. Eine Änderung, die die Person auch ohne
   das Recht machen darf, schreibt keine Zeile.
4. Fail closed: Fehlt `lauf.protokoll`, scheitert das Schreiben oder ist die Kette gebrochen, gilt die Person für diese Anfrage nicht als
   Admin: Sicht ohne `admin`, Änderung mit `ebenen.nicht_befugt` oder dem Code, den `setzen` ohne das Recht gibt.
5. Stellen ohne Anfrage der Person (die Sicht nach der Änderung eines anderen, die Empfänger der Kostenwache, DI-K1) zählen eine
   Person im Notfall nur als Admin, wenn ihre letzte Anfrage die Zeile geschrieben hat.

### DI-I3 Rolle `freigabe`

Mit `identitaet.freigaberolle: true` prüft der Dienst in DI-L6 Punkt 4 nach `konto_ohne_person` und vor dem Nachweis, ob das gemessene
Konto des Betrachters (`uid-<uid>`, `sid-<SID>`) in der gültigen Datei steht, vom System bestätigt ist und die Rolle `freigabe` hat.
Sonst, auch wenn niemand die Rolle hat oder die Datei nicht gültig ist, antwortet er dem Sender
`Ablehnung {"grund": "dienst.freigaberolle_fehlt"}` und sendet nichts an die Stelle. Ein Admin ohne die Rolle wird ebenso abgelehnt.
Ohne die Option gilt DI-L6 unverändert. Die Stelle selbst (`stelle.rs`, Vertrag `stelle`) ändert sich nicht.
Entscheid 18.12.2026 (fail closed): Ist `lauf.firmenvorgabe` gesetzt, die Firmenvorgabe aber nicht ladbar oder ungültig (jeder Startcode,
auch `firmenvorgabe.protokoll` und `identitaet.team_unbekannt`), antwortet der Dienst an derselben Stelle
`Ablehnung {"grund": "dienst.vorgabe_ungueltig"}`, auch ohne die Option. Ohne `lauf.firmenvorgabe` gilt DI-L6 wie bisher.

### Gegenproben des Nachtrags 18.12.2026

`identitaet_notfall_nur_mit_zeile`: ohne Ordner und mit einem Ordner, in den nicht geschrieben werden kann, kein Recht; mit der
Kette steht die Zeile mit Pseudonym und Code und ohne Konto, danach gilt das Recht; mit gültiger Datei gilt die Liste nicht mehr.
`identitaet_freigabe_nur_mit_rolle`: mit Rolle frei, Admin ohne Rolle abgelehnt, ohne Datei abgelehnt, ungültige Firmenvorgabe
abgelehnt, ohne Firmenvorgabe frei, ohne Option frei.
Die Fälle `identitaet-*` im Vertrag Regelebenen (15.23.6) prüfen dieselben Regeln in Bibliothek und Referenz.

## Nachtrag 19.12.2026: `lauf.stelle.nachweis.konten` „eigenes“ (Stelle als Nutzerdienst)

Entscheid des Orchestrators, 19.12.2026 (Vertrag `stelle`, Abschnitt 22): Unter Linux läuft die Stelle als Nutzerdienst der
Person, und sie vergibt das Pseudonym der Person erst beim ersten `person.pseudonym` zufällig. Eine feste Zuordnung in
`lauf.stelle.nachweis.konten` kann das Paket darum nicht schreiben.

1. **Form.** Unter Unix darf `konten` statt des Objekts genau der Text `"eigenes"` sein. Jeder andere Text, jede andere Art und
   `"eigenes"` unter Windows machen `lauf.stelle` ungültig (Exitcode 2, `lauf_stelle_ungueltig`), wie bisher.
2. **Wirkung.** Mit `"eigenes"` hat nur das eigene Konto des Dienstes eine Person: Ist das gemessene Konto einer Freigabe
   (DI-L11 Punkt 17) oder einer Abnahme (`entwurf.abnehmen`) `uid-<eigene uid>`, fragt der Dienst die Stelle mit
   `person.pseudonym` und bildet den Nachweis mit diesem Pseudonym. Jedes andere Konto ist `konto_ohne_person`, ohne Frage an
   die Stelle. Antwortet die Stelle nicht oder ohne Pseudonym, ebenso `konto_ohne_person` (fail closed). Schlüssel, Nachweis und
   alle übrigen Prüfungen bleiben unverändert.
3. **Code.** `stelle::nachweis_fuer` in `rust/crates/dienst/src/stelle.rs`, aufgerufen in `freigabe_lokal` (`dienst.rs`) und in
   der Abnahme (`dienst/entwurf.rs`). Tests: `lauf_stelle_nennt_den_nachweis_streng` (Form) und
   `eigenes_gibt_nur_dem_eigenen_konto_eine_person` (Wirkung, die Stelle wird für ein fremdes Konto nicht gefragt).

## Nachtrag 18.12.2026: Routenlage, `Startwahl` Fassung 3 und Ablehnung eines Laufs (A46, A129)

**Geändert am 22.12.2026** (Nachtrag „Routenlage gehärtet“): Punkt 1 (Form von `route`, `routen` und `projekte`, Route ohne Eintrag) und Punkt 3
(Klasse mit Kunde, Code `projekt_ordner`, Prüfung nach dem Warten). Bei Abweichungen gilt der neuere Nachtrag.

Grundlage: A46 und A129 der Anforderungsliste; Entscheide des Orchestrators vom 17.12.2026: `Startwahl` Fassung 3 statt die Nachricht
`Routen` zu beleben, die `Sitzungsliste` mit dem Feld `zone`, der Dienstteil im Crate `dienst`. Code: `src/routenlage.rs`,
`src/startdatei.rs` (`lauf.routenlage`), `src/dienst.rs` (`routenlage`, `einstellungen_und_routenlage` aus `starten_fuer`, `start_abschliessen`), `src/verwaltung.rs`
(`listenfelder`). Die Ansicht legt der Vertrag `seite` fest (Nachtrag 18.12.2026 „Routen und Zonen“, Lücke L14).

1. **Quelle `lauf.routenlage`.** Ein neuer optionaler Schlüssel der Startdatei, ein absoluter Pfad. Er ist die Übergangsquelle, bis der
   Lader von `regelebenen` (`routen_status` der Firmenvorgabe) und die Modellzonen von Vertrag 2 liefern (Punkt 6). Der Dienst liest die
   Datei bei jeder `Startwahl` und bei jedem `Starten` neu, wie die Einstellungsdatei: eine reguläre Datei von höchstens 65 536 Byte in
   dieser geschlossenen Form (Fassung 1):

   ```json
   {"fassung": 1,
    "routen_status": [{"route": "r2", "status": "gesperrt", "grund": "Vertrag in Prüfung"}],
    "zonen": [{"schluessel": "z4", "name": "Z4", "praefix": "PUBLIC", "klassen": "niedrigste", "regel": "nur öffentliche",
               "routen": ["rp", "r2"]}],
    "projekte": [{"schluessel": "q", "klasse": "kundendaten", "ordner": "/srv/projekte/q"}]}
   ```

   | Feld | Form | Bedeutung |
   |---|---|---|
   | `fassung` | genau `1`, Pflicht | |
   | `routen_status` | Liste, 0 bis 64, fehlt: leer; je Eintrag genau `route` (Text, 1 bis 64 Zeichen), `status` (`frei`, `gesperrt`, `evaluierung`), `grund` (Text, 1 bis 200 Zeichen, ohne Steuerzeichen); `route` ohne Doppel | Teil von `routen_status` aus `regelebenen` Abschnitt 3.1; eine Route ohne Eintrag ist `gesperrt`; alt: `frei` (geändert, siehe Nachtrag 22.12.2026 „Routenlage gehärtet“) |
   | `zonen` | Liste, 0 bis 64, fehlt: leer; je Zone genau `schluessel` (Schlüsselform von Vertrag 3), `name` und `praefix` (Text, 1 bis 32 Zeichen), `klassen` (`alle`, `niedrigste`, `keine`), `regel` (Text, 1 bis 64 Zeichen), `routen` (Liste von Texten, 0 bis 64) | Zone mit Anzeigedaten (A129) und Klassensatz wie `datentor zonen` Abschnitt 3; `regel` ist der Name der Regel für die Meldung, etwa „nur öffentliche“ |
   | `projekte` | Liste, 0 bis 256, fehlt: leer; je Eintrag genau `schluessel` (Schlüsselform) und `klasse` (Text, 1 bis 64 Zeichen); `schluessel` ohne Doppel | die Klasse der Daten eines Projekts (A32) |

   Ungültig ist die Datei außerdem, wenn eine Route in zwei Zonen oder zweimal in einer Zone steht oder ein Schlüssel oder ein Name
   einer Zone doppelt vorkommt. Steht eine Zone in der Datei, ist die Option „Modellzonen“ an: Jede Route braucht dann eine Zone (A127, Vorlage der Firma
   Punkt 5).

2. **`Startwahl` Fassung 3.** Ohne `lauf.routenlage` bleibt jede `Startwahl` Byte für Byte wie vorher (Fassung 1); kein Fall unter
   `tests/faelle/` ändert sich. Mit dem Schlüssel trägt die Nachricht `fassung: 3`, und jede Route mit `schluessel` trägt zusätzlich:

   | Feld | Wert |
   |---|---|
   | `status` | `frei`, `gesperrt` oder `evaluierung` aus `routen_status` |
   | `grund` | `null` für eine wählbare Route; sonst der Grund aus `routen_status` oder, bei einer freien Route, „Route hat keine Zone“ (Option an, Route ohne Zone) oder „Regel: <regel>“ (Zone mit `keine`) |
   | `zone` | `{"name", "praefix"}` der Zone der Route, sonst `null` |
   | `waehlbar` | `true` nur bei `frei` und, mit Zonen, bei einer Zone, die eine Klasse zulässt |

   Fassung 3 baut auf Fassung 1 auf. Name und Effort (Fassung 2, Lücke L10) gehören nicht dazu; trägt der Dienst später beides, bekommt
   die Nachricht eine neue Fassung. Ist die Datei nicht lesbar, trägt jede Route `status` `gesperrt`, `grund` „Routenlage nicht lesbar“,
   `zone` `null` und `waehlbar` `false` (fail closed). Ob die Zone die Klasse einer Sitzung sehen darf, steht nicht in der `Startwahl`:
   Die Klasse hängt am Projekt des Starts und wird beim Start geprüft (Punkt 3).

3. **Prüfung eines Laufs (Stufe R).** Direkt nach dem Lesen der Einstellungsdatei und der `Startwahl` (DI12 Punkt 3.2), vor dem
   Rückfall und seiner Messung, vor den Stufen 14 bis 18, vor Nummer, Ordner und Kind. Sie gilt für `Starten`, `Fortsetzen`,
   `Wiederbeleben` und den Start eines Workers. Die erste Verletzung antwortet mit `Ablehnung` `{"grund", "code", "text"}`; `grund` und
   `code` sind dasselbe Wort. Es entsteht kein Kind, kein Ordner und keine Nummer, also geht nichts an ein Modell.

   | Code | Wann | Text |
   |---|---|---|
   | `routenlage_unlesbar` | `lauf.routenlage` steht in der Startdatei, die Datei ist nicht lesbar oder verletzt die Form | `Routenlage nicht lesbar` |
   | `route_gesperrt` | Die Route hat `status` `gesperrt` oder `evaluierung` (für alle, A46) | `Route <route> ist gesperrt: <grund>` oder `Route <route> ist in Evaluierung: <grund>` |
   | `zone_fehlt` | Option an, die Route steht in keiner Zone | `Route <route> hat keine Zone` |
   | `zone_klasse` | Die Zone der Route darf die Klasse der Sitzung nicht sehen (A129) | `Zone <name> [<praefix>] darf die Klasse <klasse> nicht sehen, Regel: <regel>` |

   Ein `Starten` kommt in der Hülle `{"art": "Starten", "start": {…}, "kennung": …}` (Prüfung `starten_form`; das App-Fenster sendet
   seit dem 21.12.2026 diese Hülle; alt: die Struktur flach neben `art` und `kennung`, die der Dienst mit `start_form` ablehnt). Route, Projekt und Modell liest Stufe R aus `start`; ein Start in der falschen Form erreicht Stufe R nicht.

   Die Klasse der Sitzung ist die Klasse ihres Projekts: `projekt` der Start-Struktur, nachgeschlagen in `projekte`. Ohne Projekt oder
   ohne seinen Eintrag gilt `vorgabestufe` der Einstellungsdatei, die Klasse ungeprüfter Daten (fail closed; Vorlage der Firma:
   „Unmarkiertes Projekt gilt als CUSTOMER“). Die Grenze der Zone ist wie in `datentor zonen` Abschnitt 5: `alle` bis zur höchsten Klasse,
   `niedrigste` nur die erste, `keine` keine. Eine Klasse, die `klassen` der Einstellungsdatei nicht kennt, ist `zone_klasse`.

4. **`Sitzungsliste`.** Ein Eintrag trägt `zone` `{"name", "praefix"}`, wenn die Route beim Start eine Zone hatte; sonst fehlt das Feld.
   Der Dienst liest die Zone am Ende des Starts und hält sie nur im Speicher: Ein Eintrag des Bestands nach einem Neustart hat keine.

5. **Abgrenzung.** Die Regeln Z1 bis Z7 des Tors (Nutzer, Bedingungen `nachrangig`, `freigabe` und `gesperrt`, Ausnahmen zur
   Evaluierung, Regeln je Gruppe und Nutzer) prüft der Dienst nicht; `evaluierung` sperrt hier für alle, auch mit einer Ausnahme. Der
   Dienst ruft `datentor::zonen::darf_zonen` nicht. Grund: Die Laufprüfung des Tors verlangt ein Nutzerpseudonym (Z1), und ein Betrachter
   über `dienst.sock` hat keines; die Prüfung würde jeden Start ablehnen. Die Zone engt nur ein: Stufe 16a des Starts gilt unverändert
   danach.

6. **Fehlende Lieferungen anderer Spuren (OPEN).** (a) Der Lader von `routen_status` im Crate `regelebenen`; heute steht das Feld nur
   im Vertrag. (b) Die Option „Modellzonen“ mit Zonenliste und den Anzeigedaten `name`, `praefix` und `regel` in Vertrag 2
   (`datentor/zonen/VERTRAG.md` Abschnitt 2, OPEN 4). (c) Die Klasse je Projekt (A32). (d) `darf_zonen` in Stufe 16a des Crates `start`.
   Sobald (a) bis (c) liefern, liest der Dienst die Daten dort statt aus `lauf.routenlage`; Form und Codes der Punkte 2 bis 4 bleiben.

7. **Prüfmittel.** Einheitstests in `src/routenlage.rs` (Form, Grenzen der Datei, Felder der Fassung 3, Prüfung je Code) und in
   `src/startdatei.rs` (`routenlage_ist_wahlweise_ein_absoluter_pfad`); Außentests `tests/routenlage.rs`: Lauf über eine gesperrte Route
   (A46), Zone gegen Klasse des Projekts mit den drei Sitzungen von A129, nicht lesbare Datei und Lauf ohne Schlüssel. Jeder abgelehnte
   Lauf hinterlässt keine Startdatei des Kinds.

## Nachtrag 22.12.2026: Routenlage gehärtet (Schlüsselform, Route ohne Eintrag, Kunde, Projekt und Arbeitsordner, Prüfung nach dem Warten)

Grundlage: drei Befunde eines Lese-Reviews und der Entscheid des Orchestrators vom 22.12.2026. Er ändert den Nachtrag vom 18.12.2026
„Routenlage, `Startwahl` Fassung 3 und Ablehnung eines Laufs“; seine Punkte sind unten mit „18.12. Punkt n“ genannt. Code:
`src/routenlage.rs`, `src/dienst.rs` (`lauf_von`, `startwahl_mit_lage`, `routen_fremd_melden`, `routenlage_erneut`), `src/anfordern.rs`
(`noch_startbar_fuer`). Ohne den Schlüssel `lauf.routenlage` ändert sich nichts.

1. **Schlüsselform und Route ohne Eintrag.** `route` in `routen_status` und jede Route in `routen` einer Zone haben die Schlüsselform von
   Vertrag 2 (1 bis 64 Zeichen `a-z`, `0-9`, `.`, `_`, `-`, das erste Zeichen Buchstabe oder Ziffer). Eine andere Form, etwa `R2` oder ein
   Leerzeichen am Ende, macht die Datei ungültig: Jeder Start ist `routenlage_unlesbar`.
   alt: „`route` (Text, 1 bis 64 Zeichen)“ und „`routen` (Liste von Texten, 0 bis 64)“ (18.12. Punkt 1).
   Eine Route ohne Eintrag in `routen_status` ist `gesperrt` mit dem Grund „kein Eintrag in der Routenlage“, in der `Startwahl` (`status`,
   `grund`, `waehlbar` `false`) und beim Start (`route_gesperrt`). Ein Platz in einer Zone ersetzt den Eintrag nicht: Sonst bliebe eine Route offen,
   deren Sperre unter einem anderen gültigen Namen steht. Wer `lauf.routenlage` setzt, nennt jede offene Route mit `frei`.
   alt: „eine Route ohne Eintrag ist `frei`“ (18.12. Punkt 1).
2. **Meldung einer Route, die die Einstellungen nicht kennen.** Nennt die Datei in `routen_status` oder in einer Zone eine Route, die nicht in der
   Einstellungsdatei steht, schreibt der Dienst je Route eine Zeile auf stderr: `wb-dienst: routenlage_route_unbekannt: <route>`. Er prüft das
   bei jeder `Startwahl` und schreibt nur, wenn sich die Liste dieser Routen geändert hat. Die Datei bleibt gültig: Der Eintrag wirkt auf keine Route,
   und die gemeinte Route ist nach Punkt 1 gesperrt. alt: keine Meldung.
3. **Klasse mit Kunde.** Nennt der Start einen `kunde`, rechnet die Zonenprüfung mit der höchsten Klasse der Einstellungsdatei, wie Stufe 16a des
   Vertrags `start`. Ein genanntes Projekt senkt sie nie.
   alt: „Die Klasse der Sitzung ist die Klasse ihres Projekts“, ohne Rücksicht auf `kunde` (18.12. Punkt 3).
4. **Projekt und Arbeitsordner.** Jeder Eintrag in `projekte` hat das Pflichtfeld `ordner`: ein absoluter Pfad (Text, 1 bis 4096 Zeichen, ohne
   Steuerzeichen), kein Pfad doppelt. alt: „je Eintrag genau `schluessel` (Schlüsselform) und `klasse`“ (18.12. Punkt 1). Eine Datei
   mit `projekte` ohne `ordner` ist damit ungültig.
   Steht mindestens ein Projekt in der Datei, misst der Dienst bei jedem Start den Arbeitsordner und die Ordner der Projekte (alle Verweise aufgelöst).
   Das Projekt des Ordners ist das Projekt, dessen Ordner der Arbeitsordner ist oder in dessen Ordner er liegt; bei verschachtelten Projekten
   das innerste. Danach gilt:

   | Genanntes Projekt | Projekt des Ordners | Folge |
   |---|---|---|
   | gleich dem Projekt des Ordners | vorhanden | Klasse dieses Projekts |
   | ein anderer Name | vorhanden | Ablehnung `projekt_ordner` |
   | steht in `projekte` | keines | Ablehnung `projekt_ordner` |
   | steht nicht in `projekte` | keines | `vorgabestufe`, wie bisher |
   | keines | vorhanden | die höhere von `vorgabestufe` und der Klasse des Projekts des Ordners; alt: `vorgabestufe` |
   | keines | keines | `vorgabestufe`, wie bisher |

   Der neue Code steht in der Reihenfolge der Stufe R nach `route_gesperrt` und vor `zone_fehlt`. Er gilt auch ohne Zonen.

   | Code | Wann | Text |
   |---|---|---|
   | `projekt_ordner` | Das genannte Projekt ist nicht das Projekt des Arbeitsordners | `Projekt <projekt> passt nicht zum Arbeitsordner` |
   | `projekt_ordner` | Der Arbeitsordner lässt sich nicht messen, etwa weil er fehlt | `Projekt des Arbeitsordners nicht messbar` |
   | `projekt_ordner` | Zwei Einträge führen über verschiedene Schreibweisen zum selben Ordner | `Arbeitsordner gehört zu mehreren Projekten` |

   Der Text nennt keinen Pfad. Grenze: Der Dienst misst zum Zeitpunkt der Prüfung. Wird ein Verweis danach umgehängt, sieht er das nicht;
   Punkt 5 verkürzt dieses Fenster nur für Starts, die warten.
5. **Prüfung nach dem Warten.** Wartet ein Start auf die Stelle oder auf eine Messung, wiederholt der Dienst danach die ganze Stufe R mit neu gelesener
   Routenlage und neu gelesener Einstellungsdatei. Eine inzwischen gesperrte Route oder eine inzwischen verbotene Zone endet mit demselben Code wie vor
   dem Warten. Ein Ordner der Sitzung wird entfernt; es entsteht kein Kind. Ist die Einstellungsdatei dann nicht lesbar, ist die Antwort
   `einst_unlesbar`. alt: Stufe R lief nur einmal, vor dem Warten (18.12. Punkt 3).
   Grenze: Hat die Stelle `sitzung.starten` schon angenommen, bleibt ihre Zeile stehen, wie bei `schon_fortgesetzt`. Eine laufende Sitzung endet durch
   eine spätere Sperre nicht.
6. **Prüfmittel.** Einheitstests in `src/routenlage.rs`. Außentests in `tests/routenlage.rs` (falsche Form, Route ohne Eintrag, Meldung, Kunde, Projekt
   und Ordner), `tests/messung.rs` (`eine_sperre_waehrend_der_messung_haelt_den_start_auf`) und `tests/anfordern.rs`
   (`eine_sperre_waehrend_der_frage_an_die_stelle_haelt_den_start_auf`).

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `agent-workbench` `brain` `pi` `wb-hub`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
