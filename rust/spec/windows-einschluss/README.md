# Vertrag: Einschluss eines Agentenlaufs unter Windows (Fassung 1)

Stand 20.11.2026, Variante B (Meilensteinplanung, Abschnitte 5.3 und 5.7). Grundlage sind die Messungen der Windows-Probe vom 18.11. (Fragen 1 bis 11
und „Endstand Stufe 0“), der Schnitt der Windows-Plattform und die Anforderungen A03, A115 bis A117 und A120
bis A123. „Gemessen“ verweist auf eine Frage der Probe. „Hergeleitet“ ist nicht gemessen. Was nicht gemessen ist, steht
unter OPEN und ist keine Zusage.

Der Vertrag steht vor dem Code. Alle Fälle sind heute rot, weil es keine Umsetzung gibt. Verdeckte Fälle und Mutanten
folgen mit dem Bau. Die Fälle der Form `vm` laufen nur in der Windows-VM; sie sind Außentests.

## Dateien

| Datei | Zweck |
|---|---|
| `README.md` | dieser Vertragstext |
| `einschluss.schema.json` | Form als JSON Schema 2020-12: `$defs/konfig` (Einschlussdatei) und `$defs/steuer` (Anfrage an den Plattformdienst) |
| `faelle/<name>.json` | `beschreibung`, `form` (`konfig`, `steuer`, `helfer`, `aufruf`, `vm`); bei `konfig`, `steuer` und `helfer` die Bytes als `text` oder `b64`, wo nötig die Ausgangslage als `lage` |
| `erwartet/<name>.json` | `konfig` und `steuer`: `{"gueltig": true}` oder `{"gueltig": false, "code": …}`; `helfer`: `{"antwort": …}`; `aufruf`: Exitcode, stderr-Zeile und Zustand; `vm`: `erwartet` und `messwerte` |
| `bau-faelle.py` | erzeugt Schema, `faelle/` und `erwartet/` |
| `pruefen.py` | prüft Paarung, Form, JSON-Lesen, Schema, Helferzeilen und die Abdeckung der Eigenschaften |

## Zweck und Grenze

Unter Windows läuft der Agent einer Sitzung in einem **AppContainer** mit einem **Job-Objekt**. Ein **WFP-Filterpaar je
AppContainer-SID** begrenzt sein Netz auf die Sitzungsports, also die Ports der Weiterleiter seiner eigenen Sitzung.
Jeder andere Hörer auf dem Loopback des Rechners bleibt gesperrt, ausdrücklich auch die Browser-Brücke des Kern-Dienstes.
(Verweis auf OPEN 15, Loopback im selben Einschluss: Bis N1 gebaut und gemessen ist, gilt die Sperre unverändert; danach nur in der Form von OPEN 15, mit Prüfung beider Enden.)
**Freigaben je SID** geben ihm den Arbeitsordner und die
Programmordner. Sein Shell-Werkzeug ist das Werkzeug PowerShell von Claude Code (A117).

Die Schnittstelle nach außen ist dieselbe wie unter Linux: Der Kern-Dienst startet das Programm „Lauf starten“ nach
Vertrag 1 (`rust/spec/start/README.md`), und die Suche läuft je Sitzung nach Vertrag 4 (`rust/spec/such-socket/README.md`).
Dieser Vertrag legt fest, was unter Windows in den Schritten 6 bis 8 von Vertrag 1 geschieht.

## Begriffe

| Begriff | Bedeutung |
|---|---|
| Person | das angemeldete Windows-Konto, das die Werkbank benutzt; ohne Adminrechte |
| Projekt | ein kanonischer Arbeitsordner einer Person. Zwei Sitzungen auf demselben Ordner gehören zum selben Projekt |
| Ordner-Schlüssel | 64 kleine Hex-Zeichen: SHA-256 über den Endpfad des Arbeitsordners in der Schreibung des Datenträgers, als UTF-16LE, ohne jede Umwandlung der Schreibung (Nachtrag 30.11.2026 unten). alt: „SHA-256 über den kanonischen Arbeitsordner, klein geschrieben, als UTF-16LE“ |
| AppContainer-Name | `wb.` und die ersten 32 Hex-Zeichen von SHA-256 über `<Nutzer-SID der Person>` LF `<Ordner-Schlüssel>`, als UTF-8; 35 Zeichen |
| AppContainer-SID | die SID zu diesem Namen (`DeriveAppContainerSidFromAppContainerName`), Form `S-1-15-2-` und sieben Zahlen |
| Plattformdienst | Windows-Dienst unter `NT SERVICE\wb-plattform`, kein Administrator. Er hält Jobs und Filter und misst Peers. Er entscheidet nichts (Grundsatz 8) |
| Admin-Helfer | Windows-Dienst unter LocalSystem. Er setzt und entfernt nur Loopback-Ausnahmen; dazu beim Systemstart den einen Eintrag der Capability auf `\\.\MountPointManager`, nur wenn er fehlt (Nachtrag 30.11.2026 „Vorprobe V1“, Punkt 7; erledigt und gemessen am 30.11.2026, OPEN 14: ein Eintrag `FR` für die Capability reicht, schreibende IOCTLs scheitern im Container mit Fehler 5; alt: „offen bis zur Messung, OPEN 14“). alt: „Er setzt und entfernt nur Loopback-Ausnahmen“ |
| Capability der Werkbank | die Fähigkeit mit dem festen Namen `werkbankEinschluss`; ihre SID (`S-1-15-3-1024-…`) kommt aus `DeriveCapabilitySidsFromName`. Jeder Agent der Werkbank trägt genau sie (Nachtrag 30.11.2026 „Vorprobe V1“) |
| Starter | das Programm „Lauf starten“ (Vertrag 1), unter Windows als Prozess der Person |
| Modellweg | eigener Prozess je Sitzung (Vertrag `rust/spec/modellweg/`); prüft je Anfrage den Schein |
| Ausgang | eigener Prozess je Sitzung für die Cloud-Ziele der Sitzung mit Zielliste |
| Weiterleiter | Prozess je Sitzung, vom Starter gestartet; hört auf genau einem Port auf `127.0.0.1` und `[::1]` und reicht an Modellweg oder Ausgang derselben Sitzung weiter |
| Sitzungsports | die Ports der Weiterleiter einer Sitzung, höchstens 4; der Starter lässt sie vom System vergeben, nie fest |
| Browser-Brücke | der HTTP-Hörer des Kern-Dienstes für die Seite. Er ist nie ein Sitzungsport. Der Agent erreicht ihn nie |
| Lauf | ein Agentenprozess mit seinem Job; er trägt die Kennung `sitzung` aus der Startdatei |
| Schein | Zufallswert je Lauf, nur in der Umgebung des Agenten; der Modellweg prüft ihn je Verbindung |

Kennungen haben die Form `^[a-z0-9][a-z0-9._-]{0,63}$` wie in den Verträgen 1 bis 5.

### Entscheidung: SID je Person und Projekt, aus dem Namen hergeleitet

Gemessen und entschieden ist die SID je Person und Projekt (Frage 11, Form A). Neu legt dieser Vertrag fest, wie der Name
entsteht. Der Name mischt die Nutzer-SID ein. Grund (hergeleitet): Die AppContainer-SID hängt nur am Namen. Ohne Anteil
der Person bekämen zwei Personen mit gleichem Pfad dieselbe SID, und die Freigabe der einen gälte für den Agenten der
anderen (W11). Der Ordner geht nur als Hash in den Namen, damit kein Pfad in Namen, Listen oder Protokollen steht.

Die SID schickt nie der Starter. Der Plattformdienst bildet sie selbst aus dem Nutzer-SID des Aufrufers (Impersonation
an der Pipe, A115) und dem Ordner-Schlüssel. So kann eine Person weder Filter noch Ausnahmen für ein fremdes Projekt
anfordern.

## Bausteine und Rechte

| Gegenstand | hält oder darf | darf nicht |
|---|---|---|
| Job-Handle | nur der Plattformdienst (`KILL_ON_JOB_CLOSE`, ohne `BREAKAWAY_OK`) | Starter, Agent, Modellweg |
| Recht auf den Agentenprozess | Dienst: nur `0x101` (`PROCESS_SET_QUOTA`, `PROCESS_TERMINATE`) auf den angehaltenen Agenten. alt; es gilt `0x1101` und ein Eintrag `TOKEN_QUERY` auf dem Token (Nachtrag 30.11.2026 „Rechte, Prüfung von `lauf_start`“) | Dienst: nichts auf den Starter |
| Filter-Engine | Dienst über sechs nicht vererbbare ACEs des Installers: Engine `0xC`, `providers`, `sublayers` und `filters` je `0x21`, `ALE_AUTH_CONNECT_V4/V6` je `0x2` (Container der Provider seit W16 Lauf 3, 09.12.2026; alt: fünf ACEs ohne `providers`) | Agent: nicht öffnen; Person: nichts lesen, löschen, ergänzen |
| Loopback-Ausnahme | nur der Admin-Helfer | Dienstkonto, Starter, Agent, Person |
| Freigaben, AppContainer-Profil | der Starter als Person und Besitzer; die Einträge der Capability auf `C:\` und `C:\Users` der Installer (Nachtrag 30.11.2026 „Vorprobe V1“, Punkt 2) | Dienst, Agent |
| Schein | Starter erzeugt ihn, Modellweg kennt ihn, Agent hat ihn in seiner Umgebung | nie in einer Datei |
| Geheimnisse | nur der Halter unter eigenem Dienstkonto (A116) | Agent, Person; nie DPAPI-CurrentUser |

Alle Zeilen außer der Herleitung des Namens sind gemessen (Fragen 3, 9, 10a, 11; Entwurf der Windows-Plattform).

## Einschlussdatei (`konfig`)

Die Einschlussdatei gehört zur Installation. Der Starter liest sie aus seiner eigenen Konfiguration, nie aus der
Startdatei und nie vom Agenten. Ein JSON-Objekt, UTF-8 ohne BOM, höchstens 4096 Byte, geschlossene Form, kein doppelter
Schlüssel.

```json
{"fassung": 1,
 "projektwurzeln": ["C:\\Users\\beispiel\\Projekte"],
 "programmordner": ["C:\\Users\\beispiel\\AppData\\Local\\Programs\\werkbank-harness"],
 "shell": "powershell"}
```

| Feld | Typ | Grenzen | Bedeutung |
|---|---|---|---|
| `fassung` | Ganzzahl | genau `1` | |
| `projektwurzeln` | Liste von Windows-Pfaden | 1 bis 16, ohne Doppel | Arbeitsordner liegen echt unter einer davon |
| `programmordner` | Liste von Windows-Pfaden | 1 bis 16, ohne Doppel | bekommen RX für die SID: Harness, Node, Such-MCP |
| `shell` | Text | genau `powershell` | A117; Git Bash ist im Container nicht erlaubt |

Kein Port steht in dieser Datei. Die Sitzungsports entstehen je Sitzung neu (siehe „Weiterleiter und Sitzungsports“).

**Windows-Pfad:** Laufwerksbuchstabe, Doppelpunkt und mindestens ein Segment, getrennt durch `\`, höchstens 1024 Byte
UTF-8. Ein Segment ist nicht leer, enthält keines von `< > : " / \ | ? *`, kein Steuerzeichen (U+0000 bis U+001F, U+007F bis U+009F, wie Vertrag 1; Änderung 30.11.2026, alt: „U+0000 bis U+001F, U+007F“)
und endet nicht auf Punkt oder Leerzeichen; damit sind `.` und `..` ausgeschlossen. Ein Segment ist kein Gerätename
(`CON`, `PRN`, `AUX`, `NUL`, `COM0` bis `COM9`, `LPT0` bis `LPT9`, dazu `COM¹` bis `COM³` und `LPT¹` bis `LPT³`, gleich
welche Schreibweise, auch mit Endung; Nachtrag 30.11.2026 „eine Stelle der Pfadregel“, alt: ohne die hochgestellten Ziffern;
dazu `CONIN$` und `CONOUT$`, Nachtrag „eine Stelle der Pfadregel“, Punkt 6, alt: ohne die Konsolengeräte). Nicht
erlaubt sind die Laufwerkswurzel allein, UNC-Pfade und Gerätepfade (`\\?\`, `\\.\`). Vergleiche zwischen Pfaden
gelten ohne Rücksicht auf Groß- und Kleinschreibung.

### Fehlercodes der Einschlussdatei

Genau ein Code, der der ersten verletzten Stufe. Die Stufen 1 bis 9 brauchen nur die Datei; die Stufen 10 bis 13
brauchen Dateisystem und Person und sind erst mit dem Bau prüfbar.

| Stufe | Code | Verletzung |
|---|---|---|
| 1 | `einschluss.zu_gross` | mehr als 4096 Byte |
| 2 | `einschluss.json_ungueltig` | kein UTF-8, BOM, Syntaxfehler, doppelter Schlüssel, kein Objekt, Text danach |
| 3 | `einschluss.schluessel_unbekannt` | ein Schlüssel außerhalb der Form, auch `modellweg_port` oder `sid` |
| 4 | `einschluss.schluessel_fehlt` | ein Pflichtschlüssel fehlt |
| 5 | `einschluss.typ_falsch` | falscher JSON-Typ |
| 6 | `einschluss.fassung_unbekannt` | `fassung` ist eine Ganzzahl, aber nicht `1` |
| 7 | `einschluss.liste_grenze` | leere Liste, mehr als 16 Einträge, ein Eintrag doppelt |
| 8 | `einschluss.pfad_form` | ein Pfad verletzt die Regeln für Windows-Pfade |
| 9 | `einschluss.shell_unbekannt` | `shell` ist nicht `powershell` |
| 10 | `einschluss.pfad_ueberlappt` | ein Programmordner ist gleich einer Projektwurzel, liegt darüber oder darunter |
| 11 | `einschluss.pfad_geschuetzt` | ein Pfad ist gleich dem Profilordner der Person, dem Windows-Ordner, `Program Files` oder liegt darüber, je in der Form, die das System nennt, oder im Endpfad des geöffneten Ordners (Nachtrag 01.12.2026 „Stufe 11 gegen die Endpfade“, Entscheid des Orchestrators, 01.12.2026). alt: „ein Pfad ist gleich dem Profilordner der Person, dem Windows-Ordner, `Program Files` oder liegt darüber“ |
| 12 | `einschluss.pfad_fehlt` | ein Pfad ist kein vorhandener Ordner |
| 13 | `einschluss.pfad_umgelenkt` | der kanonische Pfad (`GetFinalPathNameByHandle`) weicht ab: Verbindungspunkt, Link oder 8.3-Kurzname |

Grund für Stufe 10: Läge ein Programmordner in einem Arbeitsordner, könnte der Agent dieses Projekts Programme ändern,
die Agenten anderer Projekte ausführen. Grund für Stufe 11: Die Freigabe des Arbeitsordners vererbt sich; über dem Profil
öffnete sie das ganze Profil.

## Windows-Pfad in der Startdatei

Vertrag 1 Fassung 1 kennt nur POSIX-Pfade (OPEN 5 dort). Unter Windows gilt für `arbeitsordner` die Regel für
Windows-Pfade oben. Ein POSIX-Pfad unter Windows und ein Windows-Pfad unter Linux ergeben `start.ordner_ungueltig`. Das ist
ein Nachtrag zu Vertrag 1; das Projekt trägt ihn dort mit dem Bau ein (Abstimmung unten).

## Ablauf in „Lauf starten“ unter Windows

Schritte 1 bis 5 und die stderr-Zeile gelten wie in Vertrag 1. Schritt 2 heißt unter Windows: Die Startdatei ist eine
reguläre Datei ohne Umlenkung, ihr Besitzer ist die Person, die DACL ist geschützt und nennt nur die Person und SYSTEM.
Sonst Exit 66, `lauf.datei_modus`. Schritte 6 bis 8 sind unter Windows:

| Schritt | Handlung | bei Fehler |
|---|---|---|
| 6a | Einschlussdatei lesen und prüfen (Stufen 1 bis 13) | 69, `lauf.einschluss_fehlt` |
| 6b | Arbeitsordner kanonisch prüfen: vorhanden, nicht umgelenkt, echt unter einer Projektwurzel, weder gleich einem Datenordner der Werkbank noch darunter noch darüber; den Ordner-Schlüssel aus dem Endpfad bilden (Nachtrag 30.11.2026 unten: „nicht umgelenkt“ vergleicht ohne Rücksicht auf die Schreibung mit der Tabelle des Systems, der Schlüssel nimmt die Schreibung des Datenträgers; Nachtrag 01.12.2026 „Sperre der Datenordner der Werkbank“). alt: „Arbeitsordner kanonisch prüfen: vorhanden, nicht umgelenkt, echt unter einer Projektwurzel; den Ordner-Schlüssel aus dem Endpfad bilden (Nachtrag 30.11.2026 unten: „nicht umgelenkt“ vergleicht ohne Rücksicht auf die Schreibung mit der Tabelle des Systems, der Schlüssel nimmt die Schreibung des Datenträgers)“; davor: „Arbeitsordner kanonisch prüfen: vorhanden, nicht umgelenkt, echt unter einer Projektwurzel“ | 69, `lauf.einschluss_fehlt` |
| 6c | Steuer-Pipe `\\.\pipe\wb-plattform` öffnen; Besitzer der Pipe-Instanz ist die Dienst-SID (A115) | 69, `lauf.einschluss_fehlt` |
| 6d | Stand bis 11.12.2026: „`projekt_neu` an den Dienst (wirkungsgleich, wenn das Projekt besteht); AppContainer-Profil anlegen oder öffnen; Freigaben setzen“. Neu: `projekt_neu` an den Dienst (wirkungsgleich, wenn das Projekt besteht); AppContainer-Profil anlegen oder öffnen; Freigaben setzen; jeden Programmordner und jeden Elternordner nur seiner Kette prüfen und nie schreiben (Nachtrag 11.12.2026 „Programmordner nur prüfen“) | Stand bis 11.12.2026: „69, `lauf.einschluss_fehlt`“. Neu: 69, `lauf.programmordner_gesperrt`, wenn der Container auf einem dieser Ordner seine Rechte nicht bekommt; 69, `lauf.eltern_ohne_eintrag` mit der zweiten Zeile `lauf.eltern_hinweis: Admin: wb laufordner anlegen erneut`, wenn einem Elternordner einer Projektwurzel außerhalb der Profile der Eintrag `(RA,S)` der Capability fehlt und die Person ihn nicht schreiben darf (Nachtrag 12.12.2026 „Elternordner einer Projektwurzel“, Punkt 4; seit 15.12.2026, vorher `lauf.einschluss_fehlt` mit `os=5`); jeder andere Fehler 69, `lauf.einschluss_fehlt` |
| 7a | Such-Prozess starten (siehe „Such-Pipe“) und auf `{"bereit":true}` warten, Frist 10 s | 69, wie Vertrag 1 |
| 7b | Modellweg und Ausgang nach ihren Verträgen starten, dann je einen Weiterleiter; jeder Weiterleiter meldet seinen Port (siehe „Weiterleiter und Sitzungsports“), Frist 10 s | 69, `lauf.einschluss_fehlt` |
| 8a | Agent angehalten erzeugen (`CREATE_SUSPENDED`, ConPTY, `SECURITY_CAPABILITIES` mit genau einer Fähigkeit, der Capability der Werkbank `werkbankEinschluss`, Sicherheitsbeschreibung mit `0x101` für die Dienst-SID (alt; es gilt `0x1101`, Nachtrag 30.11.2026 „Rechte, Prüfung von `lauf_start`“); Nachtrag 30.11.2026 „Vorprobe V1“, Punkt 1). alt: „`SECURITY_CAPABILITIES` ohne Fähigkeiten“ | 69, `lauf.harness_fehlt` |
| 8b | `lauf_start` mit den Sitzungsports an den Dienst; erst nach `{"ok":true}` `ResumeThread` | sonst Agent beenden, 69, `lauf.einschluss_fehlt` |
| 8c | auf das Ende des Agenten warten, dann `lauf_ende`; Exitcode ist der des Agenten | |

Bau-Vermerk: Der Starter zieht den Schein einmal je Lauf vor 7b (32 Byte Zufall des Systems) in der Form des Lauf-Scheins
`^wbs_[A-Za-z0-9_-]{43}$` (modellweg 17a.3, Schein je Anfrage) und gibt ihn dem Modellweg in `WB_MODELLWEG_SCHEIN`, nie
in argv, nie in einer Datei. Fehlt Zufall, endet der Start mit 69 `lauf.einschluss_fehlt`.

Bau-Vermerk (Nachtrag 11.12.2026, Cloud-Route in 7b): Für eine Route der Art `cloud` startet der Starter in 7b statt des
Modellwegs den Ausgang (Vertrag `modellweg`, 17a.10, Punkt 1): dasselbe Programm mit `--betriebsart kopf-einsetzen --sitzung
--route --protokoll --zielliste --ca-schluessel --ca-zertifikat`, ohne `--socket`, mit dem Schein nur in `WB_MODELLWEG_SCHEIN`,
Frist 10 s, Port aus der Bereitzeile. Vor jeder Datei prüft er die Route (Art `cloud`, kein Netzziel mit Unterdomäne) und die
Zielliste (1 bis 16 Ziele). Dann legt er unter `sitzungen` den Ordner der Sitzung an und schreibt dort `zielliste.json` (Form
wie unter Unix), `ca.key` und `ca.crt`. Die Wegwerf-CA entsteht über CNG (`winsys::wegwerf_ca`, Entscheid des
Orchestrators, 11.12.2026): P-256, `CA:TRUE` mit `pathlen 0`, Name Constraints genau für die Hosts der Zielliste, IP-Ausschlüsse
`0.0.0.0/0` und `::/0`, Laufzeit 23 h ab einer Minute vor der Uhr des Systems. Der Ausgang liest den Schlüssel vor seiner
Bereitzeile; der Starter löscht `ca.key` direkt nach der Bereitzeile und nach jedem Fehler ab seiner Anlage. In Schritt 8 legt er
eine Kopie des Zertifikats als `<Ordner des Containers>\wb-ca-<sitzung>.pem` an, lesbar für die SID des Containers, und gibt dem
Harness `HTTPS_PROXY=http://wb:<Schein>@127.0.0.1:<Port des Ausgangs>` und `NODE_EXTRA_CA_CERTS=<Kopie>`, kein `HTTP_PROXY`.
Jeder Fehler dieser Schritte ergibt 69 `lauf.einschluss_fehlt`; einen Rückfall auf einen Start ohne Ausgang gibt es nicht. Stand:
gebaut und in Einheitstests geprüft, in der VM nicht gemessen.

Bau-Vermerk (Nachtrag 11.12.2026, Schlüssel über die Standardeingabe; Entscheid des Orchestrators, 11.12.2026): Der Starter
schreibt keine Datei `ca.key` mehr. Er ruft den Ausgang mit `--ca-schluessel -` auf, schreibt den Schlüssel in dessen
Standardeingabe und schließt sie (Vertrag `modellweg`, 13.5 und 17a.10, Festlegung 1). Der Schlüssel liegt damit nur im
Speicher von Starter und Ausgang; nach keinem Ende des Starters, auch keinem harten, liegt er auf der Platte. alt: „schreibt
dort `zielliste.json` (Form wie unter Unix), `ca.key` und `ca.crt`“ und „der Starter löscht `ca.key` direkt nach der
Bereitzeile und nach jedem Fehler ab seiner Anlage“. Stand: gebaut und in Einheitstests geprüft, in der VM nicht gemessen.

Bau-Vermerk (Nachtrag 11.12.2026, Abräumen der Cloud-Sitzung; Entscheid des Orchestrators, 11.12.2026): Direkt nach dem Ordner
der Sitzung legt der Starter darin die Marke `lauf.marke` an und hält sie bis zum Ende der Sitzung offen, ohne ihr Löschen zu
teilen. Am Ende der Sitzung, nach dem Ende der Helfer, und nach jedem Fehler ab dem Anlegen des Ordners löscht er `ca.crt`,
`zielliste.json` und zuletzt die Marke, dann den leeren Ordner und die Kopie `wb-ca-<sitzung>.pem` im Ordner des
Containers. Was dabei liegen bleibt, ändert den Exitcode des Agenten nicht. Endet der Starter ohne dieses Abräumen (hartes Ende,
Strg+C), schließt das System die Marke; der nächste Start einer Cloud-Route desselben Benutzers räumt vor seinem eigenen Ordner
jeden Ordner unter `sitzungen` ab, dessen Marke sich löschen lässt. Ein Ordner ohne Marke und ein Ordner mit gehaltener Marke
(lebende Sitzung) bleiben. Die Kopie im Ordner des Containers einer so beendeten Sitzung bleibt liegen; sie trägt keinen
Schlüssel. Stand: gebaut und in Einheitstests geprüft, in der VM nicht gemessen.

Bau-Vermerk (Nachtrag 11.12.2026, eigener Ordner des Ausgangs; Entscheid des Orchestrators, 11.12.2026): Der Ausgang legt
`zielliste.json`, `ca.crt` und die Marke `lauf.marke` nicht mehr in `<sitzungen>\<sitzung>` an, sondern in einem eigenen Ordner
daneben, `<sitzungen>\<sitzung>+ausgang`. Grund (berichtigt am 12.12.2026): Den Ausgang startet nur eine Cloud-Route, und auf
ihr läuft nach Vertrag `start` nur `copilot` (Tabelle der Harnesses: `pi` und `opencode` nur auf lokalen Routen, Entscheid des
Betreibers vom 27.11.2026; Baufall `anfrage-pi-cloud-route`). Ein Start von `pi` oder `opencode` auf einer Cloud-Route endet in
Schritt 4 mit 65 `start.harness_route_unvertraeglich`, vor dem Ausgang und ohne einen Ordner. Der eigene Ordner bleibt wegen
`copilot`: Der Ort `<sitzungen>\<sitzung>` gehört allein Schritt 8 und seinem Abräumen, der Ordner des Ausgangs allein dem
Abräumen oben, und das Abräumen des Ausgangs trifft so nie einen Sitzungsordner. alt: „Grund: Für `pi` und `opencode` legt
Schritt 8 den Sitzungsordner `<sitzungen>\<sitzung>` neu an und verlangt, dass er neu entsteht (sonst 73 `lauf.sitzung_belegt`);
ein Ordner des Ausgangs an derselben Stelle beendete jeden solchen Start auf einer Cloud-Route. Der Sitzungsordner gehört allein
Schritt 8 und seinem Abräumen, der Ordner des Ausgangs allein dem Abräumen oben.“ Das `+` kommt in keinem Sitzungsnamen vor; das Abräumen verwaister Ordner beim nächsten Start
betrachtet nur Einträge, deren Name auf `+ausgang` endet. Der Ordner gehört nur dem eigenen Benutzer, ohne Eintrag für den
Container; der Container liest nur die Kopie `wb-ca-<sitzung>.pem` in seinem eigenen Ordner. alt: „legt er unter `sitzungen` den
Ordner der Sitzung an“ und „räumt vor seinem eigenen Ordner jeden Ordner unter `sitzungen` ab, dessen Marke sich löschen lässt“.
Stand: gebaut, noch nicht kompiliert; geprüft wird im Integrationslauf.

Windows kennt kein exec. Der Starter bleibt darum als Elternprozess bestehen, bis der Agent endet, und gibt dessen
Exitcode zurück. Die Prüfreihenfolge der Schritte ist fest. Jeder Fehler in 6a bis 8b ergibt die eine stderr-Zeile
`lauf.einschluss_fehlt: Einschluss nicht verfuegbar` nach Vertrag 1. Vor ihrem Zeilenende steht die Ursache
` (schritt=<kennung>)` oder ` (schritt=<kennung>, os=<nummer>)` (Entscheid des Orchestrators, 11.12.2026, Vertrag 1 „Ursache bei 69“).
Der Starter nennt für die Schritte 8a und 8b je Weg eine feste Kennung: `8a.kanal` (`WB_GATE_KANAL` nennt keine Pipe des
Starters; nur mit der Variablen, geprüft vor allen anderen Wegen; Nachtrag „Kanal der Marke“, `rust/spec/start/marke-kanal.md`,
Abschnitt 5 Punkt 2), `8a.plattform`, `8a.selbst`, `8a.lauf`, `8a.erzeugen`,
`8a.token`, `8a.vorgabe`, `8a.verengen`, `8b.steuer` (der Austausch von `lauf_start` über die Steuer-Pipe scheitert, auch weil der
Plattformdienst nicht läuft; dann fehlt die Pipe und die Zeile trägt `os=2`), `8b.steuer_besitzer` (der Besitzer der Steuer-Pipe ist
fremd oder nicht lesbar: ein Zeichen für eine besetzte Pipe, das nie wie ein Dienst aussehen darf, der nicht läuft; Entscheid des Projekts,
11.12.2026) und `8b.lauf_start` (Ablehnung oder Antwort ohne Form).
Die Nummer kommt nur vom System (Win32 oder Winsock), sonst steht nur `schritt=`. Die Codes 123, 124, 125 und 127 tragen keine
Ursache. Den genauen Code `dienst.*` einer Abweisung an der
Steuer-Pipe (Schritte 6d und 8b) schreibt der Plattformdienst in das Anwendungsprotokoll, nicht in die PTY (Nachtrag 03.12.2026
„Ereignisprotokoll des Plattformdienstes“). Codes `einschluss.*` und Fehler der Schritte 6a bis 6c, 7a, 7b und 8a sieht der
Dienst nicht; sie stehen nicht im Ereignisprotokoll. Ein eigener Weg des Starters ist offen (OPEN 28). Grund: Die Zeile in der
PTY bleibt so fest wie in Vertrag 1, und ein Pfad oder eine SID erreicht nie das Terminal. alt: „Den genauen Code
(`einschluss.*`, `dienst.*`) schreibt der Plattformdienst in sein Ereignisprotokoll, nicht in die PTY.“ (Entscheid des
Orchestrators, 03.12.2026)

Stand bis 11.12.2026: **Freigaben (gemessen, Frage 6).** Nur für die AppContainer-SID, nie für ALL APPLICATION PACKAGES: Arbeitsordner Modify
mit Vererbung `(OI)(CI)`; Programmordner RX mit Vererbung;
Fensterstation und Desktop READ_CONTROL (in Session 0 gemessen, in `WinSta0` offen). Die Elternkette bekommt nur `(RA,S)`
ohne Vererbung, je SID oder je Capability nach Punkt 2 des Nachtrags 30.11.2026 „Vorprobe V1“. alt: „jeder Elternordner des
Arbeitsordners RX ohne Vererbung; … Hergeleitet: RX auf den Elternordnern zeigt dem Agenten die Namen der Einträge dort,
nicht deren Inhalt (W3, OPEN 4).“

**Freigaben (Nachtrag 11.12.2026 „Programmordner nur prüfen“).** Schritt 6d schreibt nur für die AppContainer-SID, nie für
ALL APPLICATION PACKAGES: Arbeitsordner Modify mit Vererbung `(OI)(CI)`; Fensterstation und Desktop READ_CONTROL wie
bisher. Die Programmordner schreibt er nicht mehr. Er prüft nur, dass der Container dort RX bekommt, auf dem Ordner und auf
dem, was der Ordner vererbt. Die Rechte dafür trägt der Programmordner selbst, nach einer Installation vom Installer. Die
Elternketten bekommen `(RA,S)` ohne Vererbung wie bisher; ein Elternordner nur der Kette eines Programmordners wird
ebenfalls nur geprüft.

**Umgebung des Agenten.** Leer bis auf diese Liste, die Profilvariablen und die Variablen je Harness aus Punkt 4 des
Nachtrags 30.11.2026 „Vorprobe V1“; der Starter setzt sie selbst. alt: „Leer bis auf diese Liste; der Starter setzt sie
selbst:“

| Variable | Wert |
|---|---|
| `ANTHROPIC_BASE_URL` | `http://127.0.0.1:<Port des Weiterleiters zum Modellweg dieser Sitzung>` |
| `ANTHROPIC_AUTH_TOKEN` | der Schein dieses Laufs |
| `HTTPS_PROXY` | `http://127.0.0.1:<Port des Weiterleiters zum Ausgang dieser Sitzung>`, nur wenn die Sitzung Cloud-Ziele hat; Form nach dem Vertrag des Ausgangs (OPEN 7) |
| `CLAUDE_CODE_USE_POWERSHELL_TOOL` | `1` (A117) |
| `PATH` | die Programmordner, `%SystemRoot%\System32`, `%SystemRoot%\System32\WindowsPowerShell\v1.0`; kein Ordner mit Git Bash oder ssh |
| `SystemRoot`, `TEMP`, `TMP` | `TEMP` und `TMP` zeigen in den Ordner des AppContainers (`GetAppContainerFolderPath`) |
| `NODE_PRESERVE_SYMLINKS` | `1` (gemessen ist die Option `--preserve-symlinks`; die Variable ist hergeleitet, OPEN 6) |

`SSH_AUTH_SOCK` und jede Variable mit Zugangsdaten außer dem Schein fehlen.

**Nachtrag (Bau des Scheins, Startseite).** Der Starter gibt den Schein dieses Laufs dem Harness auch in
`ANTHROPIC_API_KEY` und im Schlüssel der OpenAI-Route (Vertrag `modellweg`, 17a.3, „Vorgabe für den Bau“): `pi` und
`opencode` in `OPENAI_API_KEY`; `pi` liest ihn über `"apiKey":"$OPENAI_API_KEY"` seiner Anbieterdatei, die damit keinen
Schein enthält; `opencode` trägt ihn als `options.apiKey` in `OPENCODE_CONFIG_CONTENT` (nur Umgebung). `copilot` ohne
Konto bekäme ihn in `COPILOT_PROVIDER_API_KEY`; mit Konto bekommt copilot keinen Schein. „Jede Variable mit Zugangsdaten
außer dem Schein fehlt“ gilt weiter. Gemessen ist unter Windows davon noch nichts; das Lesen von `$OPENAI_API_KEY` durch pi
und opencode prüft der VM-Block des Scheins (hergeleitet bis dahin). copilot hat unter Windows heute keine Form; die Zeile
gilt erst mit ihr. alt: Tabelle nur mit `ANTHROPIC_AUTH_TOKEN`.

**Nachtrag (Konfigurationsorte, Entscheid des Orchestrators, 10.12.2026).** Der Ordner des Containers bleibt von Start zu Start und
ist für den Agenten schreibbar. Darum liest kein Harness ausführbare Konfiguration von dort. `pi` und `opencode` bekommen
`XDG_CONFIG_HOME` = `<sitzungen>\<sitzung>\konfig`, einen Ordner außerhalb des Containers, den der Container nur liest (Vertrag
`start`, Schritt 8 unter Windows, Punkte 4 und 8, und Absatz „Konfigurationsorte“). Ohne die Variable läse `opencode` Plugins und
Konfiguration aus `<Ordner des Containers>\.config\opencode`. `opencode` bekommt außerdem `"lsp":false` und `"formatter":false` in
`OPENCODE_CONFIG_CONTENT`; opencode liest diesen Inhalt nach der Konfiguration des Arbeitsordners (gelesen im Windows-Bau 2.3.2,
gemessen mit dem Linux-Bau 2.3.2; Vertrag `start`, Absatz „Kein Sprachserver und kein Formatierer“). Unter Windows gemessen ist
davon nichts; die Fälle stehen im VM-Block (K-O3).

## Weiterleiter und Sitzungsports

Unter Linux stellt ein Weiterleiter den Modellweg im eigenen Netz-Namensraum des Einschlusses bereit; dieser Loopback
gehört nur dem Einschluss. Unter Windows gibt es keinen eigenen Namensraum: Der Agent sieht den Loopback des Rechners, auf
dem auch die Browser-Brücke und fremde Dienste hören. Die Loopback-Ausnahme öffnet ihm ohne Filter jeden dieser Hörer
(gemessen, Frage 4). Darum gilt:

1. Die dauerhafte Sperre der SID deckt jeden Loopback-Verkehr: `127.0.0.0/8`, `::1` und jede eigene Adresse des Rechners
   (Bedingung `FLAGS` mit `FWP_CONDITION_FLAG_IS_LOOPBACK`, Nachtrag N1 Punkt 3, Projektentscheid vom 10.12.2026).
   alt: „deckt `127.0.0.0/8` und `::1/128` ganz (gemessen, Fragen 7 und IPv6)“; W16 Lauf 8 maß damit eine Lücke: Der Agent
   erreichte einen Hörer der Person über die eigene Gastadresse `10.0.2.15` (Fälle L und LAN). Verweis auf OPEN 15:
   Bis N1 gebaut und gemessen ist, gilt die Sperre unverändert; danach nur in der Form von OPEN 15, mit Prüfung beider Enden.
2. Erlaubt werden je Lauf nur die Sitzungsports dieses Laufs, je auf `127.0.0.1` und `[::1]`; die v4-gemappte Form hängt
   am V4-Paar (gemessen). Kein fester Port, kein Port eines anderen Dienstes, nie die Browser-Brücke. Verweis auf OPEN 15:
   Bis N1 gebaut und gemessen ist, gilt die Sperre unverändert; danach nur in der Form von OPEN 15, mit Prüfung beider Enden.
3. Jeder Weiterleiter bindet Port 0 auf `127.0.0.1` und auf `[::1]` mit demselben Port (sonst neu versuchen, höchstens
   5 Mal) und schreibt danach genau eine Zeile `{"bereit":true,"port":<n>}` und LF auf stdout. Der Starter sammelt die
   Ports; höchstens 4 je Sitzung.
4. Der Starter schickt die Ports mit `lauf_start`. Der Dienst nimmt sie nicht blind. Bezug ist der Elternprozess des
   Aufrufers von `lauf_start`, also „Lauf starten“ (Nachtrag 30.11.2026 unten). Für jeden Port müssen beide Hörer
   (`GetExtendedTcpTable`, Besitzer-PID) einem Prozess gehören, der ein Kind dieses Elternprozesses ist, nach ihm
   gestartet ist, der Nutzer-SID des Aufrufers gehört und in keinem Job eines Laufs liegt. Sonst `dienst.port_fremd`, und
   kein Filter ändert sich. Grund: Der Starter läuft als Person. Ohne diese Prüfung könnte er den Port der Browser-Brücke
   oder eines fremden Dienstes freigeben lassen (W14). alt: „Für jeden Port müssen beide Hörer (`GetExtendedTcpTable`,
   Besitzer-PID) einem Prozess gehören, dessen Elternprozess der Aufrufer ist, der nach dem Aufrufer gestartet ist, der
   Nutzer-SID des Aufrufers gehört und in keinem Job eines Laufs liegt.“

   **Nachtrag 30.11.2026: Bezug der Regel 4 ist der Elternprozess des Aufrufers (Entscheid des Orchestrators, 30.11.2026).**
   Anlass: Unter Windows ruft „Lauf starten“ nach Schritt 7b den Starter des Dienstes in der Form `geerbt` auf, und dieser
   schickt `lauf_start` (Vertrag `dienst`, Abschnitt 21a Punkt 5, Nachtrag 30.11.2026). Die Weiterleiter sind Kinder von
   „Lauf starten“ und entstehen vor dem Starter. Wörtlich gelesen lehnte die alte Regel darum jeden solchen Lauf mit
   `dienst.port_fremd` ab (hergeleitet).
   - (a) **Der Aufrufer.** Der Aufrufer von `lauf_start` muss selbst ein Kind von „Lauf starten“ sein und mit ihm im selben
     Aufräum-Job liegen. Sonst gäbe ein beliebiger Prozess der Person seinen Elternprozess als Bürgen an. Erfüllt der
     Aufrufer das nicht, antwortet der Dienst `dienst.port_fremd`, und kein Filter ändert sich.
   - (b) **Die Hörer.** Sie gehören einem Kind dieses Elternprozesses, sind nach ihm gestartet, gehören der Nutzer-SID des
     Aufrufers und liegen in keinem Job eines Laufs. Ein Hörer, der vor dem Elternprozess gestartet ist, zählt nicht.
   - (c) **Was bleibt.** Die Prüfung des Agenten durch `lauf_start` gilt unverändert: Sein Elternprozess ist der Aufrufer,
     denn der Agent ist das Kind des Starters. Die Stufen und Codes der Steuer-Pipe ändern sich nicht.
   - (d) **Fälle.** `steuer-lauf-start-geerbt` (Aufrufer und Hörer nach (a) und (b): `{"ok":true}`),
     `steuer-port-fremd-aufrufer-ausser-job` (Gegenprobe: der Aufrufer hat „Lauf starten“ als Elternprozess, liegt aber
     nicht in dessen Aufräum-Job: `dienst.port_fremd`) und `steuer-port-fremd-hoerer-vor-eltern` (ein Hörer ist vor
     „Lauf starten“ gestartet: `dienst.port_fremd`). Die drei Fälle brauchen den Dienst (Stufe 13); `pruefen.py` prüft
     von ihnen nur die Zeile.
   - (e) **Stand.** Nur Vertrag, nicht gebaut; die Prüfung entsteht mit dem Schritt G3 des Plattformdienstes. Der Bezug
     ist Teil des unabhängigen Reviews der Abnahme.
5. Die Erlaubnis gilt je Lauf. `lauf_ende` und das Jobende entfernen genau die Erlaubnisse dieses Laufs; die Sperre bleibt.

**Entscheidung: TCP für Modellweg und Ausgang, Named Pipe für die Suche.** Claude Code erreicht sein Modell nur über eine
HTTP-Basisadresse (`ANTHROPIC_BASE_URL`); gemessen ist nur dieser Weg über Loopback mit Ausnahme (Nachmessung, Frage 8).
Eine Named Pipe kann er als Basisadresse nicht nutzen; dasselbe gilt für den Proxy des Ausgangs (hergeleitet). Die Suche geht
über `such-mcp` per stdio und damit über eine Pipe ohne Port (siehe unten).

**Was WFP trennt und was nicht (gemessen, Frage 11).** WFP filtert je SID, nicht je Lauf. Ein Sitzungsport einer Sitzung
mit **anderer SID** ist gesperrt. Ein Sitzungsport einer anderen Sitzung im **selben Projekt** ist auf TCP erreichbar,
solange beide Läufe leben. Dort trennt allein der Hörer: Modellweg und Ausgang prüfen je Verbindung `peer` mit `tcp` und
nehmen nur den Peer im Job ihrer eigenen Sitzung an (W10). Die Weiterleiter selbst prüfen nichts; sie reichen an Prozesse
weiter, die prüfen.

## Such-Pipe (Vertrag 4 unter Windows)

**Entscheidung: Named Pipe, nicht AF_UNIX und nicht TCP.** Gründe:

1. Nur für die Named Pipe ist die Peer-Prüfung gemessen: SID über `ImpersonateNamedPipeClient` 100 von 100,
   Vorbelegung scheitert mit `FILE_FLAG_FIRST_PIPE_INSTANCE` (Frage 1, A115).
2. TCP auf Loopback scheidet für die Suche aus: Der Weg geht über `such-mcp` per stdio, braucht also keinen Port. Jeder
   weitere Sitzungsport vergrößert die Fläche des Filterpaars; A120 verbietet zudem einen ungeschützten TCP-Dienst.
3. AF_UNIX unter Windows ist für AppContainer nicht gemessen, und Windows liefert dort keine Peer-SID.

**Name:** `\\.\pipe\wb-such-<32 Hex-Zeichen Zufall>`, je Sitzung neu. Der Starter übergibt den Namen dem Such-Prozess mit
`--socket` und dem MCP-Werkzeug im Container über dessen Argument. Der feste Gastpfad `/run/brain/such.sock` aus Vertrag 4
gilt unter Windows nicht; `such-mcp` bekommt unter Windows `--socket <pipe>` (Nachtrag zu Vertrag 4, Abstimmung unten).

**DACL:** geschützt; Zugriff Lesen und Schreiben für die Nutzer-SID der Person und für die AppContainer-SID des Projekts,
sonst niemand. Hergeleitet: Für einen Prozess im AppContainer prüft Windows sowohl die Nutzer-SID als auch die Paket-SID;
darum braucht die DACL beide. `--socket-rechte` aus Vertrag 4 hat unter Windows keine Wirkung; der Such-Prozess setzt die
DACL selbst, und der Starter übergibt dafür die AppContainer-SID mit `--paket-sid <sid>` (Nachtrag zu Vertrag 4).

**Peer-Prüfung je Verbindung.** Zwei Läufe im selben Projekt teilen die SID (gemessen, Frage 11). Die DACL trennt sie also
nicht. Der Such-Prozess prüft deshalb je Verbindung: Er liest die Client-PID (`GetNamedPipeClientProcessId`), fragt den
Plattformdienst mit `peer` und `pid`, und nimmt die Verbindung nur an, wenn `sitzung` gleich seiner eigenen ist. Sonst
schließt er sie ohne Antwort. Antwortet der Dienst nicht binnen 500 ms, schließt er sie ebenso. Grund: Hat Lauf 1 die
Route `lokal-beispiel` und Lauf 2 die Route `cloud-beispiel`, bekäme der Agent von Lauf 2 sonst Treffer, die seine Route
nicht sehen darf (W2).

**Lebensdauer.** Der Starter legt den Such-Prozess in einen eigenen Job mit `KILL_ON_JOB_CLOSE`, dessen Handle nur er
hält. Endet der Starter, auch hart, endet der Such-Prozess (hergeleitet aus Frage 9, V2). Das ersetzt
`PR_SET_PDEATHSIG` aus Vertrag 1. Der Such-Prozess liegt nicht im Job des Agenten.

## Steuer-Pipe des Plattformdienstes (`steuer`)

`\\.\pipe\wb-plattform`, angelegt mit `FILE_FLAG_FIRST_PIPE_INSTANCE`. DACL: SYSTEM, die Dienst-SID und interaktive
Nutzer; keine Paket-SID, also nicht für Agenten (gemessen: fremde Pipe Fehler 5, Fragen 2 und 5). Je Anfrage eine Zeile:
ein JSON-Objekt, UTF-8 ohne BOM, mit LF, höchstens 4096 Byte. Je Antwort eine Zeile JSON mit LF. Lesefrist 3 s je Zeile;
danach schließt der Dienst die Verbindung ohne Antwort. Der Dienst bedient mehrere Verbindungen zugleich (OPEN 3).

| op | Felder | Aufrufer | Wirkung | Antwort bei Erfolg |
|---|---|---|---|---|
| `projekt_neu` | `ordner` | Starter | SID bilden; dauerhafte Sperre V4 und V6 im eigenen Sublayer, in ihrer Transaktion zurückgelesen; dann Helfer `SETZE`. Fehlt ein Teil, lehnt der Dienst ab, ohne Projekt und ohne Ausnahme (fail closed, Nachtrag 11.12.2026 „EP3 aufgehoben“) | `{"ok":true,"sid":"S-1-15-2-…"}` |
| `lauf_start` | `ordner`, `sitzung`, `pid`, `ports` | Starter | Besitzer der Ports prüfen; Job anlegen, angehaltenen Prozess zuweisen, dynamische Erlaubnis je Port auf `127.0.0.1` und `[::1]` für diesen Lauf | `{"ok":true}` |
| `lauf_zustand` | `sitzung` | Starter | nur lesen: Zustand des Sicherheits-Jobs dieses Laufs (Nachtrag 29.11.2026 unten) | `{"ok":true,"zustand":"offen"}`, `"leer"` oder `"geschlossen"` |
| `lauf_ende` | `sitzung` | Starter | Job schließen (der Baum endet); die Erlaubnisse dieses Laufs entfernen; die Sperre bleibt | `{"ok":true}` |
| `projekt_loeschen` | `ordner` | `einschluss-loeschen` | nur ohne lebenden Lauf: Erlaubnis weg, Helfer `ENTFERNE`, aus der Liste nachweisen, dann Sperre und Sublayer löschen | `{"ok":true}` |
| `peer` | genau eines von `tcp` (`lokal`, `fern`) und `pid` | Modellweg, Such-Prozess | Prozess sofort öffnen, Startzeit, AppContainer-SID und Job lesen | `{"ok":true,"pid":…,"start":…,"sid":…,"sitzung":…}` |

`ordner` ist der Ordner-Schlüssel, `sitzung` eine Kennung, `pid` eine Ganzzahl von 1 bis 4 294 967 295, `lokal` und
`fern` Ganzzahlen von 1 bis 65 535. `ports` ist eine Liste von 1 bis 4 verschiedenen Ganzzahlen von 1 bis 65 535: die
Sitzungsports dieses Laufs. `start` ist die Startzeit als FILETIME-Ganzzahl. `peer` beantwortet nur Prozesse, deren
Nutzer-SID gleich der des Aufrufers ist. Ein Fehler kommt als `{"ok":false,"code":"dienst.<code>"}`. `lauf_ende` sendet
der Starter ausdrücklich; leert sich ein Job ohne `lauf_ende`, räumt der Dienst ihn ebenso ab, nach der Frist des Nachtrags
unten.

**Nachtrag 29.11.2026: Ende je Lauf bis `lauf_ende` (Entscheid des Orchestrators, 29.11.2026; Gegenstück zu Vertrag `dienst`,
Abschnitt 21a Punkt 4, Punkt 9).** Ein Lauf, den das Schließen des Sicherheits-Jobs beendet hat, darf beim Dienst nie als
normales Ende mit 0 erscheinen (gemessen: der Agent trägt dann den Exitcode 0). Darum merkt sich der Plattformdienst je
Lauf, wie sein Job endete, und gibt es mit `lauf_zustand` heraus:
- `offen`: Der Job hat noch einen Prozess.
- `leer`: Der Job hat sich geleert, weil seine Prozesse von selbst endeten, und der Plattformdienst hat ihn nicht geschlossen.
- `geschlossen`: Der Plattformdienst hat den Job selbst geschlossen oder beendet (aus einem anderen Grund als `lauf_ende`).
Einen geleerten oder selbst geschlossenen Job hält er als Eintrag dieses Laufs bis `lauf_ende`, höchstens 60 s nach dem
Leeren oder Schließen; die Erlaubnisse des Laufs entfernt er sofort. Erst danach räumt er den Eintrag ab. `lauf_zustand` für
eine Sitzung ohne Eintrag ist `dienst.sitzung_unbekannt` (Stufe 11). Endet der Plattformdienst selbst, antwortet die Pipe
nicht; der Starter wertet das als Abbruch (fail closed, Vertrag `dienst`). Stand: nicht gebaut. Die Fälle (Schema `op_lauf_zustand` in `bau-faelle.py`, je ein Fall für `offen`, `leer`, `geschlossen` und
`sitzung_unbekannt`, und `aufruf-gelingt` mit `lauf_zustand` vor `lauf_ende` in `dienst_ops`) entstehen mit dem Bau; bis dahin
bleiben die heutigen Fälle unverändert. alt: „leert sich ein Job ohne `lauf_ende`, räumt der Dienst ihn ebenso ab.“

**Nachtrag 30.11.2026: `lauf_zustand`, Haltefrist, Person je Eintrag, Verbindungen und Stop (Entscheid des Orchestrators,
30.11.2026).** Dieser Nachtrag ergänzt den Nachtrag 29.11.2026 und ersetzt dort den Satz „Stand: nicht gebaut“ für die Fälle.
- **Schema und Fälle.** `op_lauf_zustand` steht in `bau-faelle.py` (Felder genau `op` und `sitzung`). Fälle:
  `steuer-lauf-zustand-offen`, `-leer`, `-leer-nachricht-spaet`, `-geschlossen`, `-unbekannt`, `-nach-haltefrist`,
  `-fremde-person`; dazu `steuer-sitzung-besteht-leer`, `steuer-sitzung-besteht-geschlossen`,
  `steuer-lauf-start-nach-haltefrist`, `steuer-lauf-ende-fremde-person`, `steuer-projekt-unbekannt-fremde-person`,
  `steuer-stufe-10-vor-12`, `steuer-stufe-12-vor-13`, `steuer-port-fremd-aufrufer-ohne-job` und
  `aufruf-gelingt-mit-zustand`. `aufruf-gelingt` bleibt unverändert; `aufruf-gelingt-mit-zustand` nennt die ops mit
  `lauf_zustand` und gilt bei einem Widerspruch.
- **Haltefrist.** `lauf_start` für eine Sitzung im Zustand `leer` oder `geschlossen` wird bis zum Ende der Haltefrist
  abgelehnt (`dienst.sitzung_besteht`, Stufe 10; fail closed). Nach dem Ende der Haltefrist ist die Sitzung frei.
- **Person je Eintrag.** Ein Projekt gehört der Nutzer-SID, die `projekt_neu` geschickt hat, ein Lauf der Nutzer-SID, die
  `lauf_start` geschickt hat. `lauf_start` für ein Projekt, das nur eine andere Person angelegt hat, ist
  `dienst.projekt_unbekannt` (Stufe 9). `lauf_zustand` und `lauf_ende` für den Lauf einer anderen Person sind
  `dienst.sitzung_unbekannt` (Stufe 11); deren Job bleibt. Stufe 10 gilt je Person. Ein Port bleibt über alle Personen
  einem Lauf vorbehalten (Stufe 13), denn der Loopback ist einer für den ganzen Rechner.
- **`leer` erst nach dem letzten Prozess (Vertrag `dienst`, Abschnitt 21a Punkt 13 (k)).** Der Dienst setzt `leer` erst,
  wenn der Abschlussport des Sicherheits-Jobs `JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO` gemeldet hat und danach
  `ActiveProcesses` aus `JobObjectBasicAccountingInformation` 0 ist. Der Zähler allein setzt nie `leer`. Kommt
  `lauf_zustand`, solange der Lauf `offen` ist, wartet der Dienst bis zu 1 s auf diese Bestätigung, ohne dabei die Tabelle
  zu sperren, und antwortet dann mit dem Zustand, den der Lauf dann hat. Bleibt die Nachricht aus (ihre Zustellung ist nicht
  zugesagt), bleibt der Lauf `offen`, und der Starter endet mit 125 (fail closed).
  Nachtrag 17.12.2026 (Entscheid des Orchestrators, 17.12.2026): Die Wartezeit von 1 s läuft nach der Uhr ab dem Beginn
  der Frage, nicht nach der Zahl der Schritte; dauern einzelne Schritte länger als vorgesehen, endet das Warten trotzdem
  nach 1 s.
- **Grenze je Sitzung des Clients.** Die Nutzer-SID kennt der Dienst erst nach dem Lesen. Darum liest er gleich nach dem
  Verbinden und ohne Impersonation die Sitzungskennung des Clients (`GetNamedPipeClientSessionId`). Je Sitzungskennung
  bedient er höchstens 8 der 64 Verbindungen zugleich (Nachtrag W5, alt: 16); eine weitere Verbindung dieser Sitzung schließt er sofort ohne
  Antwort. So hält eine Person mit stillen Verbindungen nicht alle Plätze, und eine andere Sitzung wird weiter bedient.
- **Stop.** Jeder Faden einer Verbindung sieht das Stop-Ereignis des Dienstes: Lesen, Schreiben und das Warten von `lauf_zustand` enden am Stop. Der Dienst wartet darum beim Stop nicht auf Lesefristen.
- **Nur interaktive Nutzer.** Die DACL der Steuer-Pipe erlaubt außer `SYSTEM` und der Dienst-SID nur interaktive Nutzer
  (`IU`, `S-1-5-4`). Eine Anmeldung über SSH, eine geplante Aufgabe oder ein Dienstkonto trägt diese SID nicht und erreicht
  den Plattformdienst darum nicht (gemessen für SSH: Fehler 5). Das ist fail closed und eine bewusste Grenze: Ein Lauf im
  Einschluss beginnt nur aus einer interaktiven Anmeldung.

`lauf_start` prüft den Prozess: Er ist angehalten, trägt die AppContainer-SID des Projekts, gehört der Nutzer-SID des
Aufrufers, und sein Elternprozess ist der Aufrufer. Sonst `dienst.prozess_falsch`; der Dienst weist dann nichts zu, und der
Starter beendet den Agenten, bevor er je läuft.

**Nachtrag 30.11.2026: Rechte, Prüfung von `lauf_start` und Bedrohungsmodell (Entscheid des Orchestrators, 30.11.2026; Nachtrag
zu Schritt 8a und zu Regel 4 (a)).**
- **Rechte.** Die Sicherheitsbeschreibung des Agenten (Schritt 8a) erlaubt der Dienst-SID `0x1101`
  (`PROCESS_SET_QUOTA | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION`); alt: „mit `0x101` für die Dienst-SID“. Der
  Aufrufer von `lauf_start` gibt der Dienst-SID auf sich selbst `0x101000` (`SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION`).
  Nie `PROCESS_QUERY_INFORMATION`, `PROCESS_VM_READ` oder `PROCESS_DUP_HANDLE`. Ob der Token des Agenten mit `TOKEN_QUERY` für
  den Dienst zu öffnen ist, misst die VM; sonst setzt der Starter genau einen Eintrag `TOKEN_QUERY` für die Dienst-SID auf den
  Token des angehaltenen Agenten (Vertrag `dienst`, 21a Punkte 5 und 8, Nachtrag 30.11.2026).
- **Prüfung von `lauf_start` (Stufe 12).** Der Dienst liest die Prozessliste (`NtQuerySystemInformation`,
  `SystemProcessInformation`: Elternprozess, Startzeit, Fäden), öffnet Aufrufer
  und Agenten mit genau diesen Rechten und liest das Token des Agenten. „Angehalten“ regelt der Nachtrag zu R-P2 unten. Die Startzeit aus dem
  Griff muss gleich der aus der Liste sein (gegen eine wiederverwendete pid zwischen Liste und Griff). Das Token des Aufrufers liest
  der Dienst nicht (Entscheid des Orchestrators, 02.12.2026). Begründung:
  - Das Dienstkonto öffnet das Token eines Prozesses einer anderen Person nicht: gemessen am 30.11.2026 (Nachtrag „Regel 4 (b)“)
    und am 02.12.2026 am echten Dienst, `OpenProcessToken` mit `TOKEN_QUERY` auf den Aufrufer 200 von 200 Mal mit Fehler 5. Ein
    Vergleich des Aufrufer-Tokens mit der Pipe-SID ließe darum keinen echten Lauf zu.
  - Die Client-pid (`GetNamedPipeClientProcessId`) ist nicht fälschbar: Der FSCTL auf dem Client-Griff endet mit `0xC00000BB`, die
    EA `ClientProcessId` beim Öffnen wird ignoriert, und `DuplicateHandle` meldet den Öffner. Gemessen am 02.12.2026 am echten
    Dienst mit dem Endbau, mit und ohne `SeImpersonatePrivilege`, je 32 Verbindungen als Standardkonto (Wege FSCTL, EA und
    duplizierter Griff): Die pid in der Ereigniszeile des Dienstes war nie die gefälschte pid und nie die des Schreibers (OPEN 24).
    alt: „(gemessen 02.12.2026 an einem Probe-Server, 32 Verbindungen als Standardkonto; OPEN 24)“
  - Jeder Lauf hängt an der sicheren Pipe-SID: `agent_passt` verlangt, dass der Nutzer im Token des Agenten gleich der SID aus der
    Pipe ist und dass der Elternprozess des Agenten die pid des Aufrufers ist. Das Token des Agenten ist dem Dienst durch Schritt 8a
    lesbar. Ein Aufrufer, der eine fremde pid nennte, bekäme nur dann einen Lauf, wenn der Prozess dieser pid einen Agenten mit dem
    Token der Person der Pipe als Kind angelegt hätte; das liegt in der offenen Grenze der Person.
  alt: „Der Nutzer im Token des Aufrufers muss gleich der SID aus der Pipe sein (`ImpersonateNamedPipeClient`, sicher); sonst
  `dienst.prozess_falsch` (U5, Entscheid des Orchestrators, 02.12.2026). So stützt sich jede Entscheidung mit der Client-pid
  (`GetNamedPipeClientProcessId`, OPEN 24) zusätzlich auf die sichere SID.“ Davor: „Der Aufrufer-Token wurde geöffnet, sein Nutzer
  aber nicht gegen die Pipe-SID geprüft; eine pid, die einen Prozess einer anderen Person nannte, wurde allein an Startzeit und
  Leben gemessen.“
- **Messung des Aufrufers ohne `SeImpersonatePrivilege`** (Entscheid des Orchestrators, 02.12.2026). Ein Messbau des Dienstes mit
  den Rechten nur `SeChangeNotifyPrivilege` bestimmte den Aufrufer am echten Dienst 100 von 100 Mal wie der Bau mit beiden Rechten:
  `ImpersonateNamedPipeClient` und `OpenThreadToken` gelangen, die Nutzer-SID war die der Person, eine AppContainer-SID gab es nicht.
  Das Token des Fadens hat dann die Stufe Identifikation statt Impersonation; der Dienst liest daraus nur den Nutzer. Gegenprobe:
  `ImpersonateNamedPipeClient` vor dem ersten Lesen derselben Verbindung endete jedes Mal mit 1368. Der Produktbau beantwortete
  am echten Dienst je 100 echte `lauf_start` und 100 `lauf_ende` mit ok, mit beiden Rechten und mit nur
  `SeChangeNotifyPrivilege` (gemessen 02.12.2026, gewertet die Antwort beim Client). Gemessen wurde der Testbau mit `ohne_filter`,
  weil der Bau ohne Merkmal kein Projekt ohne Netzgrenze annimmt (EP3; aufgehoben am 11.12.2026, Nachtrag „EP3 aufgehoben,
  fail closed“). Die Rechte des Rahmens (`dienstrahmen::konfig::RECHTE`) ändert
  dieser Abschnitt nicht.
- **Regel 4 (a) in prüfbarer Form.** Den Griff des Aufräum-Jobs hält nur `wb-dienst`; ob zwei Prozesse im selben Job liegen,
  kann der Plattformdienst ohne diesen Griff nicht fragen. Geprüft wird darum: Der Aufrufer liegt in einem Job
  (`IsProcessInJob`), sein Elternprozess steht in der Prozessliste und ist nicht nach dem
  Aufrufer gestartet. Die Fälle `steuer-port-fremd-aufrufer-ausser-job` und `steuer-port-fremd-aufrufer-ohne-job` gelten in
  dieser Form als „Aufrufer in keinem Job“. Ein Hörer zählt nicht, wenn er in einem Job eines offenen Laufs liegt (Prozessliste
  der Sicherheits-Jobs).
- **Bedrohungsmodell.** Die Gegner des Einschlusses sind der Agent und andere Nutzer. Der Agent öffnet die Steuer-Pipe nicht
  (keine Paket-SID in ihrer DACL) und hat kein `PROCESS_CREATE_PROCESS` auf „Lauf starten“. Einen Elternprozess fälscht nur, wer
  dieses Recht auf „Lauf starten“ hat (`PROC_THREAD_ATTRIBUTE_PARENT_PROCESS`), also ein Prozess der Person außerhalb des
  Containers. Solche Prozesse gelten auf der Stufe der Person: Diese Grenze ist bewusst offen, die Prüfung unterscheidet sie
  nicht von einem Kind von „Lauf starten“. Ob ein so gestarteter Prozess den Job von „Lauf starten“ erbt, misst die VM; der
  Entscheid hängt nicht daran.
- **Aufräumen hängt nicht an der Prüfung.** Der Dienst hält einen eigenen Griff mit `SYNCHRONIZE` auf den Aufrufer. Endet der
  Aufrufer, beendet der Dienst den Lauf: Alle Prozesse des Sicherheits-Jobs enden, die Erlaubnisse des Laufs gehen, und
  `lauf_zustand` sagt `geschlossen` bis zum Ende der Haltefrist. Ein Lauf, der schon `leer` ist, bleibt `leer`.

**Nachtrag 30.11.2026: Regel 4 (b) ohne Nutzer-SID aus dem System (Entscheid des Orchestrators, 30.11.2026, nach Messung).**
- **Messung.** `WTSEnumerateProcessesExW` liefert dem Dienstkonto `NT SERVICE\wb-plattform` die Nutzer-SID fremder Konten nicht:
  von 147 Prozessen einer nur die eigene, 146 ohne SID (Windows-VM, Build 26300, 30.11.2026).
- **Regel.** Die Nutzer-SID von „Lauf starten“ und der Hörer liest der Dienst darum nicht aus dem System. Er nimmt die SID des
  Aufrufers aus der Pipe und verlangt, dass „Lauf starten“ der lebende Elternprozess des Aufrufers ist (Regel 4 (a)). Jeder Hörer
  ist ein Kind von „Lauf starten“ und nach ihm gestartet; Elternprozess und Startzeit kommen aus `NtQuerySystemInformation`
  (`SystemProcessInformation`). „In keinem Job eines Laufs“ prüft der Dienst über die Prozesslisten seiner eigenen Jobs
  (`QueryInformationJobObject`, `JobObjectBasicProcessIdList`) gegen die pid des Hörers. Kein neues Recht, kein Griff auf einen
  fremden Prozess. alt (Regel 4 (b)): „Sie gehören einem Kind dieses Elternprozesses, sind nach ihm gestartet, gehören der
  Nutzer-SID des Aufrufers und liegen in keinem Job eines Laufs.“
- **Grenze.** Ein Prozess eines anderen Kontos bräuchte `PROCESS_CREATE_PROCESS` auf „Lauf starten“, um es als Elternprozess
  anzugeben. Ein Administrator hat das Recht; er liegt außerhalb des Bedrohungsmodells. Ein Prozess der Person außerhalb des
  Containers liegt auf der Stufe der Person.
- **Gegenproben (gemessen, Windows-VM, 30.11.2026).** Ein Hörer eines anderen Kontos auf dem Port und ein Hörer der Person, der
  kein Kind von „Lauf starten“ ist, enden je mit `dienst.port_fremd`. Ein Hörer mit wiederverwendeter pid ist nicht erzwungen
  (OPEN 5).

**Nachtrag 30.11.2026: „angehalten“ (Risiko R-P2; Entscheid des Orchestrators, 30.11.2026, nach Messung).** alt (Nachtrag zu
Schritt 8a oben): „„Angehalten“ heißt: genau ein Faden, er wartet mit dem Grund `Suspended` und hat nie im Nutzermodus gerechnet
(Risiko R-P2; in der VM zu messen).“
- **Messung.** Ein Agent, den der Starter mit `CREATE_SUSPENDED` erzeugt, durchläuft in seinen ersten 5 bis 15 ms die
  Fadenzustände `Initialized` und manchmal `Ready`, dann `Waiting` mit dem Grund `Suspended`. Nutzerzeit und Kernzeit bleiben 0;
  die Zahl der Kontextwechsel ist 0 bis zur Suspension. Beim ersten Blick auf `Suspended` hatte der Faden 1, 2 oder 3
  Kontextwechsel (Block 4: 154 × 1, 48 × 2, 8 × 3; Block 5: 88 × 1, 24 × 2, 1 × 3; 323 Läufe). Ein Blick auf die Liste in diesen
  Millisekunden lehnte ohne Wiederholung 6 von 100 gewöhnlichen Läufen ab; mit der Grenze „höchstens 1 Kontextwechsel“ 24 von 100.
  Gegenproben: Ein Agent, der lief und sich selbst anhielt (`selbst_anhalten`), hatte 4 Fäden, Nutzerzeit 0 und 18 bis 20
  Kontextwechsel; ein Programm ohne C-Laufzeit mit einem Faden, das als Erstes `SuspendThread(GetCurrentThread())` ruft
  (`ohne-crt`), hatte 1 Faden, Nutzerzeit 0 und 13 Kontextwechsel. Die Nutzerzeit allein beweist nicht, dass ein Prozess nie lief.
- **Regel.** Angenommen wird nur: genau ein Faden, `Waiting` mit dem Grund `Suspended`, Nutzerzeit 0, höchstens 4
  Kontextwechsel (Entscheid des Orchestrators nach Block 5; alt: „höchstens ein Kontextwechsel“). Grund: gemessen beim Starter
  höchstens 3 in 323 Läufen, beim kleinsten Programm, das sich selbst anhält, mindestens 13. Steht der einzige Faden in `Initialized` oder `Ready` und hat 0 Kontextwechsel, liest der Dienst die
  Prozessliste erneut, höchstens 500 ms lang, und prüft dasselbe Merkmal noch einmal. Jeder andere Zustand und jeder
  Kontextwechsel über 0 vor der Suspension endet sofort mit `dienst.prozess_falsch`; nach 500 ms ebenso (fail closed). Es gibt
  keinen Ersatzweg.
- **Grenze.** Den Agenten startet der Starter des Dienstes angehalten. Ein Aufrufer, der einen Agenten fälscht, der sich selbst
  anhält, steht auf der Stufe der Person. Der Agent selbst erreicht die Steuer-Pipe nicht. Gegen Fehler im eigenen Starter genügt
  das Merkmal. Ein Programm mit einem Faden, das als Erstes `SuspendThread(GetCurrentThread())` ruft, hatte gemessen 13 Kontextwechsel und
  wird abgelehnt. Bestünde ein solches Programm die Prüfung, bliebe die Regel trotzdem (Entscheid des Orchestrators, 30.11.2026).
- **Bewusste Toleranz (Nachtrag 01.12.2026, Fund H3).** Die Grenze von höchstens 4 Kontextwechseln ist eine bewusste Toleranz:
  höchstens wenige Befehle vor Job und Filtern, gemessen 1 bis 3 Wechsel, kein Nutzercode (Nutzerzeit 0). Die Zusage hinter
  `CREATE_SUSPENDED` lautet damit nicht „kein Befehl des Agenten vor Job und Filtern“, sondern „kein Befehl im Nutzermodus“.

**Nachtrag 01.12.2026: Stufe 12 mit `PEB.Ldr` statt Nutzerzeit (Entscheid des Orchestrators, 01.12.2026).** Ersetzt in den
Absätzen „Messung“, „Regel“ und „Bewusste Toleranz“ oben die Nutzerzeit.
- **Messung.** Zwei Diagnoseblöcke in der Windows-VM (01.12.2026) mit Agenten, die mit `CREATE_SUSPENDED` erzeugt und nie
  fortgesetzt wurden: 7 von 4900 echten Starts lehnte die alte Regel mit `dienst.prozess_falsch` ab. 3 mal trug der wartende,
  suspendierte Faden eine Nutzerzeit von genau einem Uhr-Tick (156250 × 100 ns); die Nutzerzeit wird je Tick gebucht. 4 mal
  stand er beim einzigen Blick noch vor der Suspension: 3 mal `Ready` nach 1 Wechsel, 1 mal `Running` mit 0 Wechseln. `PEB.Ldr`
  war in 300 von 300 Starts NULL. alt (Absatz „Messung“): „Nutzerzeit und Kernzeit bleiben 0“.
- **Regel.** Angenommen wird nur: genau ein Faden, `Waiting` mit dem Grund `Suspended`, höchstens 16 Kontextwechsel, und
  `PEB.Ldr` des Agenten ist NULL (der Lader lief nie, also kein Befehl im Nutzermodus), und der Agent ist frisch (Absatz „Frische“).
  Die Nutzerzeit ist kein Kriterium. alt (Entscheid des Orchestrators 01.12.2026): „höchstens 4 Kontextwechsel“; alt davor: „Nutzerzeit 0,
  höchstens ein Kontextwechsel“.
- **Warten.** Steht der einzige Faden in `Initialized`, `Ready` oder `Running` mit höchstens 16 Kontextwechseln und ist
  `PEB.Ldr` NULL, liest der Dienst die Prozessliste erneut, höchstens 500 ms lang. Danach gilt die Endprüfung unverändert. Die
  Anfrage wird nie wiederholt. alt: 4 Kontextwechsel; alt davor: „`Initialized` oder `Ready` und 0 Kontextwechsel“.
- **Lesen von `PEB.Ldr`.** Der Dienst öffnet den Agenten dafür mit einem eigenen Griff `0x1010`
  (`PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ`), prüft die Startzeit gegen die Liste, holt mit
  `NtQueryInformationProcess(ProcessBasicInformation)` die Adresse des PEB und liest mit genau einem `ReadProcessMemory` von der
  Größe eines Zeigers das Feld `Ldr` (Versatz `0x18`). Sonst liest er nichts aus dem Speicher des Agenten, und er schreibt
  nichts davon auf außer NULL oder nicht NULL. Er schließt diesen Griff, bevor er auf `lauf_start` antwortet; ein offener Griff
  behielte seine Rechte auch nach einer Änderung der Liste. Scheitert das Öffnen oder Lesen: `dienst.prozess_falsch`. Ein
  32-Bit-Agent (WOW64, `IsWow64Process`) wird ebenso abgewiesen: Der Versatz `0x18` gilt für den 64-Bit-PEB, und der Fall ist
  nicht gemessen (Test `lader_leer_nur_vor_dem_ersten_lauf` mit `SysWOW64\cmd.exe`).
- **Recht.** Die Sicherheitsbeschreibung des Agenten (Schritt 8a) erlaubt der Dienst-SID bis zur Antwort `0x1111` (zusätzlich
  `PROCESS_VM_READ`). Nach `{"ok":true}` und vor dem Fortsetzen setzt der Starter sie auf `0x1101` zurück und liest die Liste
  zurück; scheitert das, setzt er den Agenten nicht fort, schickt `lauf_ende` und endet mit **123** (Vertrag `dienst`, 21a
  Punkt 8). Gemessen: Mit `0x1101` scheitert `OpenProcess` mit `PROCESS_VM_READ` unter `NT SERVICE\wb-plattform` 1100 von 1100
  mit Fehler 5, mit `0x1111` gelingt es 300 von 300. Der Weg über einen Griff des Aufrufers (`PROCESS_DUP_HANDLE`) ist verworfen;
  `OpenProcess` des Aufrufers mit `PROCESS_DUP_HANDLE` scheiterte 1400 von 1400 mit Fehler 5, und das Recht gäbe dem Dienst
  jeden Griff der Person aus diesem Prozess. alt (Absatz „Rechte“ oben): „Nie `PROCESS_QUERY_INFORMATION`, `PROCESS_VM_READ`
  oder `PROCESS_DUP_HANDLE`“; es gilt: nie `PROCESS_QUERY_INFORMATION` oder `PROCESS_DUP_HANDLE`, `PROCESS_VM_READ` nur bis zur
  Antwort auf `lauf_start` und nur für `PEB.Ldr`.
- **Fälschung.** Ein Agent, der doch kurz Nutzercode lief, kann sich selbst anhalten (`Waiting`/`Suspended`) und `PEB.Ldr`
  selbst auf NULL setzen; das geht erst nach dem Lader, also nach vielen Kontextwechseln (gemessen mindestens 13). Die Grenze
  oben gilt weiter.
- **Frische (Entscheid des Orchestrators, 02.12.2026, zu G5 OPEN 2).** Der Wechsel-Deckel allein hält einen gezielten Fälscher
  nicht ab: Wer den Lader auf dem Hauptfaden fährt und dann einen frischen Faden anlegt (oder vom Helfer anlegen lässt) und den
  Hauptfaden beendet, hinterlässt genau einen Faden mit wenigen Wechseln und `PEB.Ldr` NULL (gemessen 02.12.2026 in der VM: die
  Wege a, b und c bestehen die bisherige Endprüfung bis 200 von 200 je Konto). Darum prüft der Dienst zusätzlich die **sechs
  IO-Zähler** des Agenten (`GetProcessIoCounters`, Recht `PROCESS_QUERY_LIMITED_INFORMATION`: Lese-, Schreib- und sonstige
  Operationen, Lese-, Schreib- und sonstige Bytes). Alle sechs müssen 0 sein.
  - Ein echter Agent ist mit `CREATE_SUSPENDED` angelegt und lief nie; er tat keine eigene Ein- oder Ausgabe. Ein Fälscher, der den
    Lader fuhr, hat Dateien geöffnet und Sektionen angelegt; seine Zähler sind größer als 0. Die Zähler zählen auch beendete Fäden.
  - Scheitert die Abfrage, ist das `dienst.prozess_falsch` (fail closed).
  - Gemessen 02.12.2026 (Offline-Messprogramm in der VM, beide Konten, mit und ohne CPU-Last): In 35957 echten angehaltenen Starts
    war die Summe der Operationen immer 0; die Fälscherwege hatten mindestens 15 (a), 14 (b), 14 (c) und 12 (d+) Operationen; Weg d
    parkt nie auf einem Faden. Gemessen 02.12.2026 je Zähler (je Konto 3000 echte Starts ohne und 3000 unter Last, jeder Weg 200):
    Echte Starts hatten in allen sechs Zählern den Wert 0. Das Merkmal trägt über die sonstigen Zähler: jeder Fälscher hatte 12 bis
    14 sonstige Operationen und 804 bis 850 sonstige Bytes. Lese- und Schreibzähler allein trennen nicht (Kleinstwert 0). Ein
    laufender Prozess kann seine Zähler nicht zurücksetzen: `NtSetInformationProcess` mit der Klasse `ProcessIoCounters` antwortet
    `STATUS_INVALID_INFO_CLASS` (0xC0000003), selbst und fremd. Entscheid des Orchestrators, 02.12.2026.
  - **Bewusst offene Grenze (Entscheid des Orchestrators, 02.12.2026).** Ein Prozess der Person kann einen frisch angehaltenen, nie
    gelaufenen Prozess selbst anlegen und vorbereiten (geerbte Griffe, per `WriteProcessMemory` geschriebener Code). Dieser Prozess hat
    IO 0 und `PEB.Ldr` NULL und besteht Stufe 12. Das liegt in der bewusst offenen Grenze der Person (Absatz „Bedrohungsmodell“). Die
    Frische-Prüfung schließt die Wege eines schon laufenden Prozesses, nicht diesen.
  - Der Wechsel-Deckel (16, siehe „Regel“) und `PEB.Ldr` NULL bleiben. Bei jeder Abweisung nach dieser Regel schreibt der Dienst
    eine Zeile ins Anwendungsprotokoll (`ReportEventW`, Quelle `wb-plattform`) und zusätzlich auf stderr, nur mit Code und Zahlen:
    „stufe12 abgewiesen io=…,…,…,…,…,… zyklen=… abstand=… wechsel=…“; ein Wert, dessen Abfrage scheiterte, fehlt. Nie steht dort
    ein Pfad, ein Name oder Inhalt (das Protokoll lesen alle angemeldeten Nutzer). Ein Fehler beim Schreiben ändert keine
    Entscheidung; eine nicht registrierte Quelle ist kein Dienstfehler. Grenze bis zur Registrierung der Quelle durch den Installer
    (gemessen 02.12.2026 in der VM): Die Zeile steht in den Daten des Ereignisses und ist mit `wevtutil qe Application` lesbar;
    `Get-WinEvent -ProviderName wb-plattform` scheitert dann mit „The parameter is incorrect“, und die Ereignisanzeige zeigt keinen
    Nachrichtentext. Die Seitenfehler stehen nicht in der Zeile: ihre Abfrage
    (`GetProcessMemoryInfo`) verlangt laut Dokumentation `PROCESS_VM_READ`, und dieses Recht hat der Dienst nur für `PEB.Ldr`.
  - Abstand und Zyklen sind keine Schwelle mehr, sie stehen nur in der Zeile. Gemessen 02.12.2026: Der Abstand echter Starts reichte
    unter Last bis 5,4 ms, der eines Fälschers begann bei 1,0 ms (Überlappung); echte Starts unter dem Standardkonto liefen bis
    5,09 Mio. Zyklen. alt: Die CreateTime des einen Fadens lag höchstens 1 ms nach der des Prozesses, und die Prozesszyklen waren
    höchstens 1 Mio.; alt: es gab nur den Wechsel-Deckel und `PEB.Ldr` NULL.
- **Bekannte Grenze (Entscheid des Orchestrators, 02.12.2026).** Der Wechsel-Deckel ist 16 (alt: 4). Die IO-Zähler, nicht der
  Deckel, halten den Fälscher ab; der Deckel lässt nur Raum für Last. Das Merkmal beruht auf der VM-Messung vom 02.12.2026: Die
  gemessene Fehlabweisung ist eine Rate, keine bewiesene obere Schranke (bei 0 von n ist die obere 95-%-Schranke etwa 3/n,
  hergeleitet). alt (Deckel 4, 01.12.2026): In 17919 Starts trug ein suspendierter Faden einmal 5 Wechsel (etwa 5,6e-5); beim
  Blick auf die Messung vom 02.12. fielen 4 von 18000 echten Starts am Deckel 4 (Wechsel 8, 5, 5, 8); das führte zum Deckel 16.
- **Fälle.** `steuer-prozess-lader-gelaufen`, `steuer-prozess-ohne-vm-read`, `aufruf-entzug-scheitert`. Zur Frische die
  Unit-Fälle `frisch_tests` (reine Entscheidung `agent_frisch`, jeder der sechs Zähler einzeln, fail closed, Form der Zeile), die
  Kern-Fälle `stufe12_weist_die_io_ab`, `stufe12_io_fehler_ist_fail_closed`, `stufe12_nimmt_den_spaeten_faden_ohne_io`,
  `stufe12_nimmt_hohe_zyklen_ohne_io` und der VM-Fall `vm_g5_faelscher_am_dienst` (Wege a, b, c, d, d+ gegen den echten Dienst).

**Nachtrag 01.12.2026: Funde der Prüfrunde vom 01.12.2026 (Entscheide des Orchestrators, 01.12.2026).**
- **K1: Schlüssel der Lauf-Tabelle.** Ein Lauf steht in der Tabelle unter dem Paar (Nutzer-SID des Aufrufers von `lauf_start`,
  `sitzung`). `lauf_start`, `lauf_zustand` und `lauf_ende` suchen nur unter dem Nutzer-SID ihres Aufrufers. Für einen fremden
  Aufrufer gibt es den Lauf nicht: `lauf_zustand` und `lauf_ende` antworten `dienst.sitzung_unbekannt`, und `lauf_start` behandelt
  den Namen als frei. Ein fremder Aufrufer belegt darum keinen Sitzungsnamen einer anderen Person, und derselbe Name zweier
  Personen ergibt zwei Läufe. Gebaut seit dem Nachtrag 30.11.2026 („Person je Eintrag“); Gegenprobe `sitzung_ohne_person`
  (ein Schlüssel ohne die Nutzer-SID lässt den Test gleichen Namens rot werden).
- **K2: Obergrenze und Rückweg für `projekt_neu`.** Eine Person hat höchstens **32** Projekte. Der Dienst führt die Zahl je
  Nutzer-SID. Ein weiteres `projekt_neu` für ein neues Paar (Nutzer-SID, `ordner`) antwortet dann `dienst.grenze`, und nichts
  ändert sich; `projekt_neu` für ein Projekt, das die Person schon hat, antwortet wie bisher mit derselben SID. Grund: Jedes
  Projekt hält eine dauerhafte Sperre und einen Eintrag in der Loopback-Liste des ganzen Rechners, die der Helfer bei jeder
  Änderung ganz liest und zurückschreibt. Ohne Grenze ließe jeder interaktive Nutzer diese Liste ohne Ende wachsen. Eine Person
  arbeitet an höchstens einigen Dutzend Projekten (hergeleitet, nicht gemessen); bei acht Personen bleibt die Liste unter 256
  Einträgen der Werkbank. Wer mehr braucht, löscht zuerst ein altes Projekt.
  - **Roher Schlüssel.** `projekt_loeschen` nimmt den Ordner-Schlüssel selbst (`ordner`); einen Pfad braucht der Dienst nicht.
    Er löscht nur das Projekt unter dem Nutzer-SID des Aufrufers. Der Schlüssel einer anderen Person ändert nichts an deren
    Projekt; die Antwort ist dann `{"ok":true}` wie für ein Projekt, das schon fehlt (wiederholbar). Stufe 14 gilt je Person: Ein
    offener Lauf einer anderen Person im Ordner mit demselben Schlüssel hat eine andere SID und hält das Projekt nicht.
    `einschluss-loeschen` bekommt dafür die Form `argv = [einschluss-loeschen, --schluessel, <64 kleine Hex>]`: Sie schickt
    `projekt_loeschen` mit genau diesem Schlüssel und löscht danach das AppContainer-Profil, dessen Namen sie aus Nutzer-SID und
    Schlüssel bildet (Abschnitt „Begriffe“); Freigaben auf Ordnern entfernt sie in dieser Form nicht, denn es gibt keinen Ordner.
    So lässt sich auch ein Projekt entfernen, dessen Ordner nicht mehr besteht. Ein Schlüssel, der keine 64 kleinen Hex-Zeichen
    hat, endet mit 65, `loeschen.ordner_form`. `--schluessel` allein ist ein einziges Argument und gilt darum als Pfad; ohne die
    Form eines Windows-Pfads endet es ebenfalls mit 65. Zwei Argumente, deren erstes nicht `--schluessel` ist, enden mit 64.
  - **Lesende Prüfung (Vorschlag, nicht gebaut; braucht die Schritte N1 und N2).** Eine op `abgleich` ohne weitere Felder,
    Aufrufer: der Prüfbefehl `wfp` des Pakets als Person. Der Dienst liest nur: die Sperren seines Sublayers, die Loopback-Liste
    (`NetworkIsolationGetAppContainerConfig` über den Helfer, ohne Änderung) und seine Projekte. Antwort
    `{"ok":true,"ohne_sperre":[…],"ohne_projekt":[…],"fremd":<n>}`: die SIDs der eigenen Projekte mit Ausnahme ohne Sperre, die
    SIDs der eigenen Sperren ohne Projekt, und nur als Zahl die Abweichungen anderer Personen. Grund für die Zahl: Die SIDs
    anderer Personen verrieten deren Projekte. Leer und 0 heißt: jede Ausnahme hat eine Sperre, jede Sperre ein Projekt.
  - **Stand.** Gebaut ist der Kern in jedem Bau: Grenze, `projekt_loeschen` je Person und Stufe 14 je Person (EP3 aufgehoben,
    Entscheid des Orchestrators, 11.12.2026, Nachtrag „EP3 aufgehoben, fail closed“). alt: „Gebaut ist der Kern im Prüfbau (`ohne_filter`):
    Grenze, `projekt_loeschen` je Person und Stufe 14 je Person. Der ausgelieferte Bau antwortet auf `projekt_loeschen` weiter
    `dienst.intern`, bis der Helfer (Schritt N2) steht.“
    Gegenproben `projekt_ohne_grenze` (ohne Grenze wird der Test gleichen Namens rot) und `loeschen_fremder_schluessel` (ein
    Löschen über den Schlüssel ohne die Nutzer-SID wird rot). Die Fälle `steuer-projekt-loeschen`,
    `steuer-projekt-loeschen-wiederholt` und `steuer-lauf-lebt` laufen damit durch den Kern.

- **W5: Plätze je Person.** Zusätzlich zur Grenze je Sitzung des Clients (16 von 64, Nachtrag 30.11.2026) bedient der Dienst je
  Nutzer-SID höchstens **8** Verbindungen zugleich. Die Nutzer-SID kennt er erst nach dem Lesen der Zeile (die Impersonation
  gelingt erst danach); darum greift diese Grenze nach dem Lesen und gilt bis zum Ende der Verbindung. Eine weitere Verbindung
  dieser Person schließt er nach dem Lesen ohne Antwort; der Aufrufer wertet das wie eine fehlende Antwort (fail closed). Grund:
  Eine Person mit langsamen Anfragen (`lauf_zustand` wartet bis zu 1 s) hält so auch über mehrere Sitzungen höchstens 8 der 64
  Plätze. Stille Verbindungen ohne Zeile begrenzt weiter allein die Sitzung, denn ohne Zeile gibt es keine SID. Grenze: Eine
  Person mit vier oder mehr Sitzungen auf einem Rechner könnte mit stillen Verbindungen alle 64 Plätze belegen; das ist nicht
  gemessen und bleibt offen. Gegenprobe `person_haelt_alle_plaetze` (ohne die Grenze je Person wird der Test gleichen Namens rot);
  dazu eine Messung in der Windows-VM mit einem zweiten Konto, das stille Verbindungen hält.

- **W6: Eintrag ohne Haltefrist.** Den Eintrag eines geleerten oder geschlossenen Laufs hält der Dienst, bis die Person
  `lauf_ende` schickt oder bis der Aufrufer von `lauf_start` endet (der Griff mit `SYNCHRONIZE` aus dem Nachtrag 30.11.2026);
  eine Frist gibt es nicht mehr. Endet der Aufrufer, beendet der Dienst einen offenen Lauf wie bisher und entfernt den Eintrag in
  jedem Zustand, denn niemand fragt ihn mehr ab; `lauf_zustand` ist danach `dienst.sitzung_unbekannt`, und die Sitzung ist frei.
  Die Erlaubnisse gehen weiter sofort mit dem Leeren oder Schließen. Grund: Ein Starter, der verzögert fragt, meldete sonst einen
  gelungenen Lauf als Abbruch mit 125 (fail closed, aber falsch gemeldet; Vertrag `dienst`, 21a Punkt 4). Damit nichts ewig liegt,
  gilt zusätzlich eine Obergrenze: Eine Person hält höchstens **32** Einträge in jedem Zustand; `lauf_start` für eine neue Sitzung
  darüber ist `dienst.grenze`, geprüft vor Stufe 12, und kein Job entsteht. Mit K2 (32 Projekte) und W5 (8 Verbindungen nach dem
  Lesen) bleibt so jeder Zustand des Dienstes je Person begrenzt, und jeder Eintrag hängt an einem lebenden Aufrufer.
  alt (Nachtrag 29.11.2026): „Einen geleerten oder selbst geschlossenen Job hält er als Eintrag dieses Laufs bis `lauf_ende`,
  höchstens 60 s nach dem Leeren oder Schließen“; alt (Nachtrag 30.11.2026, „Haltefrist“): „`lauf_start` für eine Sitzung im
  Zustand `leer` oder `geschlossen` wird bis zum Ende der Haltefrist abgelehnt … Nach dem Ende der Haltefrist ist die Sitzung
  frei.“ — jetzt bis `lauf_ende` oder bis zum Ende des Aufrufers; alt (Nachtrag 30.11.2026, „Aufräumen hängt nicht an der
  Prüfung“): „`lauf_zustand` sagt `geschlossen` bis zum Ende der Haltefrist. Ein Lauf, der schon `leer` ist, bleibt `leer`.“
  **Fälle.** Neu: `steuer-lauf-zustand-leer-ohne-frist` (`leer` lange nach dem Leeren, solange der Aufrufer lebt),
  `steuer-lauf-zustand-nach-aufrufer-ende` (`dienst.sitzung_unbekannt`) und `steuer-lauf-start-nach-aufrufer-ende`
  (`{"ok":true}`). Sie ersetzen `steuer-lauf-zustand-nach-haltefrist` und `steuer-lauf-start-nach-haltefrist`, die unverändert
  im Ordner bleiben; bei einem Widerspruch gelten die neuen Fälle. `steuer-sitzung-besteht-leer` und
  `steuer-sitzung-besteht-geschlossen` gelten weiter, jetzt ohne Bezug auf 59 s. Gegenproben `eintrag_verfaellt_vor_starter`
  (ein Eintrag, der vor der Frage des Starters verfällt, macht den Test gleichen Namens rot) und `eintraege_ohne_grenze`.

**Nachtrag 01.12.2026 (Fortsetzung): W3, gekürzte Zusage W14 (Entscheid des Orchestrators, 01.12.2026, Variante b).**
Regel 4 prüft Tatsachen, die die Person selbst setzen kann: Ein Prozess der Person setzt mit `PROC_THREAD_ATTRIBUTE_PARENT_PROCESS`
„Lauf starten“ als seinen Elternprozess, und einen Job mit `KILL_ON_JOB_CLOSE` legt jeder an. Ein solcher Prozess bürgt dann für
Hörer und lässt Sitzungsports freigeben, auch die einer anderen Sitzung. Die Zusage W14 gilt darum nur gegen den Agenten und gegen
andere Konten, nicht gegen einen Prozess der Person außerhalb des Containers. Grund ist das Bedrohungsmodell vom 30.11.2026 (Nachtrag
zu Schritt 8a): Ein Prozess der Person außerhalb des Containers steht auf der Stufe der Person; er liest ohnehin alle Daten der
Person. Den Datenfluss schützen zwei Linien, die er nicht fälschen kann: der Schein des Laufs und `peer` (Modellweg und Ausgang
nehmen nur einen Peer im Job ihrer eigenen Sitzung an, W10). Ein freigegebener Port gibt einem fremden Agenten also keine Antwort.
alt (W14): „Freigegeben werden nur Sitzungsports dieses Laufs: … Der Sitzungsport einer Sitzung mit anderer SID ist gesperrt“, ohne
Grenze. Gegenprobe in der Windows-VM: Ein gefälschter Bürge bekommt die Ports frei, `peer` lehnt die Verbindung eines Prozesses
außerhalb des Jobs der Sitzung ab, und kein Byte fließt zum Hörer.

**Nachtrag 01.12.2026 (Fortsetzung): H10, jede op ab Stufe 9 je Nutzer-SID.** Die Steuer-Pipe steht jedem interaktiven Nutzer
offen. Darum entscheidet jede op ab Stufe 9 allein über die Nutzer-SID ihres Aufrufers aus der Impersonation: `projekt_neu`,
`lauf_start` und `projekt_loeschen` über die Projekte dieser SID (K2), `lauf_start`, `lauf_zustand` und `lauf_ende` über die Läufe
dieser SID (K1), `peer` nur über Prozesse im Job eines Laufs dieser SID. Was einer anderen Person gehört, sieht ein Aufrufer
nicht: Er bekommt dieselbe Antwort wie für etwas, das es nicht gibt. Ausnahme ist allein der Port (Stufe 13): Er bleibt über
alle Personen einem Lauf vorbehalten, weil der Loopback einer für den ganzen Rechner ist. Belege: die Gegenproben
`sitzung_ohne_person`, `projekt_ohne_grenze`, `loeschen_fremder_schluessel` und `peer_fremde_person_angenommen`.

**Nachtrag 01.12.2026: `peer` (Stufe 15; Entscheide des Orchestrators, 01.12.2026; Schritt G4).**
- **`lokal` und `fern` gelten aus Sicht des Aufrufers.** `lokal` ist der Port des Aufrufers (bei the maintainers: Port des Modellwegs),
  `fern` der Port der Gegenseite aus der angenommenen Verbindung. Der Dienst sucht in den Tabellen V4 und V6 die
  Loopback-Verbindung mit lokalem Port `fern` und entferntem Port `lokal`; ihr Besitzer ist der Peer.
- **Fall mit vertauschten Seiten:** `lokal` und `fern` vertauscht ergibt `dienst.peer_unbekannt`.
- Für einen Prozess ohne Lauf, eine fremde Person oder einen Prozess in keinem Job eines Laufs lautet die Antwort
  `dienst.peer_unbekannt`. Die 500 ms liegen beim Fragenden.
- Unter Windows hört der Modellweg selbst auf seinem Sitzungsport, mit eigenem Job, statt eines Weiterleiters. Der Starter liest
  den Port aus der Bereitzeile `{"bereit":true,"port":<n>}`. Dasselbe gilt für den Ausgang: Er ist dasselbe Programm wie der
  Modellweg (`--betriebsart`), prüft `peer` ebenso, hört selbst auf seinem Port mit eigenem Job und meldet den Port in der
  Bereitzeile; der Ausgang ist noch nicht gebaut (er kommt mit der Cloud-Route, Stufe C). Einen Weiterleiter gibt es nach E1 nur
  vor Prozessen ohne eigene Prüfung. Nachtrag zu Vertrag `modellweg`, 17a.3 (Tabelle der Hörer): Hörer des Modellwegs ist unter
  Windows der Modellweg selbst mit eigenem Job; Hörer des Ausgangs ebenso, noch nicht gebaut. Für Regel 4 gilt der Modellweg wie ein
  Weiterleiter: ein Kind von „Lauf starten“, nach ihm gestartet, in keinem Job eines Laufs (sein eigener Job ist kein Job eines Laufs).
  Nachtrag 11.12.2026: Den Start des Ausgangs durch „Lauf starten“ in 7b gibt es (Bau-Vermerk „Cloud-Route in 7b“ unter der
  Tabelle der Schritte); er hört wie der Modellweg selbst auf seinem Port mit eigenem Job. In der VM ist er nicht gemessen.
- **Ablauf mit `tcp`.** (1) Der Dienst liest `GetExtendedTcpTable` V4 und V6 (`TCP_TABLE_OWNER_PID_ALL`) und nimmt die Zeilen im
  Zustand `ESTABLISHED`, deren lokale und entfernte Adresse beide `127.0.0.1` (V4) oder beide `::1` (V6) sind, mit lokalem Port
  `fern` und entferntem Port `lokal`. Genau ein Besitzer muss bleiben; keiner oder mehrere verschiedene ergeben
  `dienst.peer_unbekannt`. (2) Er öffnet den Prozess sofort mit `PROCESS_QUERY_LIMITED_INFORMATION` (`0x1000`), nie mit
  `PROCESS_QUERY_INFORMATION`, `PROCESS_VM_READ` oder `PROCESS_DUP_HANDLE`. Das Recht muss in der Liste des Agenten liegen, die
  der Dienst-SID `0x1101` gibt (Nachtrag 30.11.2026, Schritt 8a); `SYNCHRONIZE` gehört nicht dazu. Gemessen in der Windows-VM
  (01.12.2026, Block 1): Mit `0x101000` öffnete der Dienst den Agenten nicht, und jedes `peer` war `dienst.peer_unbekannt`.
  alt: „mit `PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE` (`0x101000`)“. (3) Er fragt beide Tabellen ein zweites Mal ab
  und verlangt denselben einen Besitzer. Grund: Zwischen der ersten Abfrage und dem Öffnen kann die pid frei und neu vergeben
  werden; nach dem Öffnen hält der Griff den Prozess, und eine neue Abfrage zeigt, ob er die Verbindung noch besitzt (OPEN 5).
  (4) Weiter wie mit `pid`.
- **Ablauf mit `pid`.** Der Dienst öffnet den Prozess wie oben und prüft über den Griff: Exitcode `STILL_ACTIVE`, Startzeit
  (`GetProcessTimes`), Job und Token. Der Job: Er fragt `IsProcessInJob` mit dem Griff für den Sicherheits-Job jedes offenen
  Laufs **der Nutzer-SID des Aufrufers**; genau ein Lauf muss passen. Die Startzeit darf nicht vor der des Agenten dieses Laufs
  liegen. Das Token (`TOKEN_QUERY`) muss die AppContainer-SID des Projekts dieses Laufs tragen. Die Antwort nennt pid, Startzeit,
  diese SID und die `sitzung` des Laufs.
- **Person des Peers.** Die Nutzer-SID fremder Prozesse liefert das System dem Dienstkonto nicht (gemessen 30.11.2026, Nachtrag
  „Regel 4 (b)“). Die Person des Peers ist darum die Person des Laufs, in dessen Job er liegt (Schlüssel der Lauf-Tabelle, K1); sie
  muss gleich der Nutzer-SID des Aufrufers aus der Impersonation sein. Weil der Dienst nur die Läufe dieser SID fragt, ist ein
  Peer im Job einer anderen Person für ihn ein Prozess ohne Lauf. Grund, warum das trägt: Zuweisen nur der Dienst; Kinder mit
  gefälschtem Elternprozess nur durch Prozesse, die den Elternprozess öffnen dürfen (`PROCESS_CREATE_PROCESS`, über
  `PROC_THREAD_ATTRIBUTE_PARENT_PROCESS`). Ein Prozess verlässt den Job nicht (W6). Jeder Prozess darin stammt also vom Agenten
  dieses Laufs oder von einem Prozess, der einen Prozess des Laufs öffnen darf; das ist die Person auf ihrer Ebene
  (Bedrohungsmodell), und den Agenten eines anderen Laufs hält die Capability je Lauf ab (Nachtrag „Capability je Lauf“). alt:
  „In den Sicherheits-Job legt nur der Dienst einen Prozess (den Agenten des Laufs), und ein Prozess verlässt ihn nicht (W6);
  jeder Prozess darin stammt also vom Agenten dieses Laufs und damit von seiner Person.“ (Fund H-5 des Reviews des
  Plattformdienstes, Entscheid des Orchestrators, 01.12.2026.) Die Nutzer-SID im Token muss zusätzlich gleich der des Aufrufers
  sein.
- **Nur lesen (R-P1).** `peer` ändert nichts und wartet auf nichts. Die Sperre der Lauf-Tabelle hält der Dienst nur, um die
  offenen Läufe des Aufrufers zu kopieren, nie während eines Systemaufrufs. Ein langsamer Aufruf eines anderen Fadens (etwa der
  Helfer mit 3 s) hält `peer` darum nicht auf: Abnahme mit einer Attrappe, deren Systemteil 3 s braucht, und 200 gleichzeitigen
  `peer`, je unter 500 ms.
- **Stufen.** Stufe 5 (`tcp` und `pid` zugleich oder keines), Stufe 8 (`pid`, `lokal` oder `fern` außerhalb der Grenzen), dann
  Stufe 15. Kann der Dienst eine Tabelle nicht lesen, ist das `dienst.intern`.
- **Messung (Windows-VM, Build 26300, 01.12.2026, Prüfbau, zwei Konten).** Ein Modellweg mit eigenem Job prüft je Verbindung vor
  dem ersten Byte. Der Agent des Laufs `s-1` mit V4 und V6: `peer` gelingt mit `sitzung` `s-1` (1 bis 2 ms), ebenso mit `pid`;
  vertauschte Seiten ergeben `dienst.peer_unbekannt`. Der Agent eines zweiten Laufs `s-2` im selben Projekt: `peer` nennt `s-2`,
  der Modellweg von `s-1` schließt ohne zu lesen (W10). Ein Prozess der Person ohne Lauf und eine Verbindung zum Hörer einer
  anderen Person ergeben `dienst.peer_unbekannt`. Ein gefälschter Bürge (W3) bekam die Ports frei; `peer` nannte seine eigene
  Sitzung, der Hörer, der sich als `s-1` ausgab, schloss ohne zu lesen, und der Agent empfing kein Byte. Alle Antworten von
  `peer` kamen in höchstens 18 ms. Nicht gemessen in der VM: ein Helfer mit 3 s Verzögerung (es gibt noch keinen Helfer; die
  Abnahme dazu läuft im Kern mit Attrappe) und die Wiederverwendung einer pid (OPEN 5; in der VM nicht mit vertretbarem Aufwand
  zu erzwingen, hergeleitet: Windows vergibt eine frei gewordene pid nicht in vorhersagbarer Folge).
- **Kind des Agenten (offen).** Gemessen: Ein Kind des Agenten bekommt seine Zugriffsliste aus der Vorgabe-DACL des
  Container-Tokens; sie nennt die Dienst-SID nicht. Der Dienst öffnet das Kind darum nicht, und `peer` lehnt jede Verbindung eines
  Kindes ab (fail closed), obwohl die Tabelle sie richtig zuordnet. Das trifft Harnesses, deren Modellverkehr aus einem Kind kommt.
  Entschieden ist Weg (a) im Starter (OPEN 19); `peer` bleibt unverändert, einen Ersatzweg gibt es nicht.
- **Fälle.** Neu: `steuer-peer-tcp-v6`, `steuer-peer-zweiter-lauf` (gelingt mit `sitzung` `s-2`; der Aufrufer des Laufs `s-1`
  lehnt ab, W10), `steuer-peer-seiten-vertauscht`, `steuer-peer-kein-eintrag`, `steuer-peer-zweite-abfrage-anders`,
  `steuer-peer-ohne-lauf`, `steuer-peer-fremde-person-pid`, `steuer-peer-beendet`, `steuer-peer-grenze-pid-null`,
  `steuer-peer-grenze-pid-gross` und `steuer-peer-grenze-fern-null`. Die bestehenden Fälle `steuer-peer-tcp`, `steuer-peer-pid`,
  `steuer-peer-unbekannt`, `steuer-peer-ohne-job`, `steuer-aufrufer-peer-fremd`, `steuer-peer-beides` und `steuer-peer-nichts`
  bleiben unverändert.

**Nachtrag 01.12.2026: `peer` für Kinder, Weg (C) (Entscheid des Orchestrators, 01.12.2026; Schritt G5).** Gemessen ist: Das
Token von Kind und Enkel trägt für die Dienst-SID einen Eintrag mit Maske 0, denn `0x1000` ist auf Token unbelegt (Nachtrag
„Funde der Prüfrunde“, Punkt 4). Der Dienst öffnet ein Kind also als Prozess, aber nicht sein Token. Entscheid, wörtlich: „peer
prüft beim Kind den Griff (0x1000), STILL_ACTIVE, die Startzeit (nicht vor dem Start des Laufs) und die Mitgliedschaft im Job
genau eines offenen Laufs. Person und AppContainer-SID kommen aus dem Lauf. Das Token prüft peer nur beim Agenten selbst. Die
Maske bleibt 0x1000.“
- **Ablauf.** Wie im Ablauf mit `pid` oben, mit drei Änderungen. (1) `IsProcessInJob` fragt der Dienst für den Sicherheits-Job
  jedes offenen Laufs **jeder Person**; genau ein Lauf muss passen, und er muss ein Lauf der Nutzer-SID des Aufrufers sein. alt:
  „für den Sicherheits-Job jedes offenen Laufs **der Nutzer-SID des Aufrufers**“. (2) Das Token liest der Dienst nur, wenn pid
  und Startzeit die des Agenten dieses Laufs sind; dann muss es die AppContainer-SID des Projekts und die Nutzer-SID des
  Aufrufers tragen. Für jeden anderen Prozess des Jobs kommen Person und SID aus dem Lauf. alt: „Das Token (`TOKEN_QUERY`) muss
  die AppContainer-SID des Projekts dieses Laufs tragen.“ (3) Die Startzeit darf nicht vor der des Agenten liegen (unverändert).
- **Warum das trägt.** Jeder Prozess im Sicherheits-Job eines Laufs stammt vom Agenten dieses Laufs, wenn zwei Bedingungen
  gelten:
  - (a) Den Job kann außer dem Dienst niemand zuweisen. Der Dienst legt ihn ohne Namen an (`CreateJobObjectW` ohne Namen, mit
    der Vorgabe seines Tokens), gibt keinen Griff weiter und vererbt keinen. Der Agent und seine Kinder halten keinen Griff auf
    den Job. Gemessen wird das an den Griffen des Agenten, und `AssignProcessToJobObject` aus dem Agenten scheitert.
  - (b) Der Job hat weder `JOB_OBJECT_LIMIT_BREAKAWAY_OK` noch `JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK` (W6, `JOB_GRENZEN`).
    Gegenprobe: `CREATE_BREAKAWAY_FROM_JOB` aus dem Agenten scheitert.
- **(d) Zwei Läufe.** Liegt eine pid im Job zweier offener Läufe (das darf nicht sein), ist die Antwort
  `dienst.peer_unbekannt`. Ein Prozess im Job des Laufs einer anderen Person ist für den Aufrufer ebenfalls kein Peer (H10).
- **Fälle.** Neu: `steuer-peer-kind` (gelingt mit pid 4300 und `sitzung` `s-1`, das Token des Kindes nennt eine andere
  Person und keinen Container und wird nicht gelesen), `steuer-peer-kind-vor-dem-lauf`, `steuer-peer-zwei-laeufe` und
  `steuer-peer-agent-fremdes-token` (der Agent selbst mit fremder AppContainer-SID). Gegenproben im Kern (`plattform`,
  `tests/kern.rs`): `peer_token_beim_agenten_fehlt`, `peer_zwei_laeufe_angenommen`; dazu `peer_prueft_griff_und_lauf_beim_kind`.
- **VM (Rust-VM-Test `vm_g5_peer_ende_zu_ende` in `plattform`).** Je ein Fall zu (a) und (b) und die Gegenproben (c): ein Prozess
  ohne Job, ein Prozess im Job eines fremden Laufs, eine wiederverwendete pid nach dem Ende, ein Prozess der Person außerhalb des
  Einschlusses.
- **Messung (Windows-VM, Build 26300, 01.12.2026, Standardkonto mit interaktiver Anmeldung, echter Dienst im Prüfbau
  `ohne_filter`, ausgelieferter Starter der Form `geerbt` mit Pflicht-Verengung).** Der Test baut einen Lauf wie „Lauf starten“
  nach: eigener Job, `projekt_neu`, ein Modellweg-Ersatz mit eigenem Job, der je Verbindung `peer` fragt. `peer` nannte für
  Agent (V4 und V6), Kind und Enkel des Laufs `s-1` je `s-1`, in 0 bis 1 ms; der Modellweg bediente alle vier. Vertauschte Seiten
  ergaben je `dienst.peer_unbekannt`. Der Agent eines zweiten Laufs `s-2` desselben Projekts bekam `s-2` und wurde nicht bedient
  (W10). (a) Der Agent hielt 71 Griffe, keinen vom Typ `Job`; `AssignProcessToJobObject` mit jedem davon scheiterte (0 von 71).
  (b) `CREATE_BREAKAWAY_FROM_JOB` aus dem Agenten scheiterte mit Fehler 5. (c) Die pid eines beendeten Kindes, ein Prozess der
  Person außerhalb jedes Laufs und der Modellweg-Ersatz selbst ergaben `dienst.peer_unbekannt`. Der Starter endete mit dem Code
  des Agenten (3). Damit ist der OPEN-Punkt „`peer` für Kinder des Agenten“ erledigt.

**Nachtrag 01.12.2026: Capability je Lauf (Fund F1 (c); Entscheid des Orchestrators, 01.12.2026, wörtlich: Weg „Capability je
Lauf“; Schritt G5).** In der Vorgabe-DACL des Agenten-Tokens ersetzt ein Eintrag `GA` für eine Capability-SID dieses Laufs den
Eintrag der AppContainer-SID; der Eintrag `0x1000` für den Dienst bleibt. Der Agent bekommt die Lauf-Capability in seinem Token.
Damit besteht nur ein Prozess desselben Laufs die AppContainer-Prüfung auf Fäden und Kindern. Datei-Listen des Projekts bleiben
an der AppContainer-SID.
- **Name (Vorschlag).** `werkbankLauf.<Nutzer-SID>.<sitzung>`, die SID über `DeriveCapabilitySidsFromName`. Die Nutzer-SID ist
  die Textform der Person (wie der Dienst sie aus der Impersonation liest), `sitzung` die Kennung des Laufs aus `lauf_start`. Eine
  Person hat je `sitzung` höchstens einen Eintrag in der Lauf-Tabelle (K1); die Nutzer-SID trennt die Namen zweier Personen. Beide
  Seiten bilden den Namen gleich: der Starter (`lauf_name` in `rust/crates/dienst/src/sys/windows.rs`) und der Dienst
  (`plattform::kern::lauf_faehigkeit`).
- **Starter (Schritt 8a).** Der Agent entsteht mit genau zwei Capabilities in dieser Reihenfolge: `werkbankEinschluss` und die
  des Laufs. Die Vorgabe-DACL wird in einem Aufruf von `SetEntriesInAclW` gesetzt: `GRANT_ACCESS` `0x1000` für die Dienst-SID,
  `REVOKE_ACCESS` für die AppContainer-SID, `GRANT_ACCESS` `GENERIC_ALL` für die Lauf-Capability. Der Starter liest zurück: genau
  ein Eintrag `0x1000` für den Dienst, kein Eintrag für die AppContainer-SID, genau ein erlaubender Eintrag `GENERIC_ALL` für die
  Lauf-Capability; sonst endet er mit 69 (fail closed). Die Rückleseprüfung des Tokens (Fund F3) lehnt auch jeden Eintrag für die
  Lauf-Capability ab.
- **Dienst (Stufe 12).** Das Token des Agenten muss genau diese zwei Capabilities in dieser Reihenfolge tragen. alt: „genau die
  Capability `werkbankEinschluss`“. Eine Capability einer anderen Sitzung oder einer anderen Person ist `dienst.prozess_falsch`
  (Gegenprobe `lauf_capability_fremd_angenommen` in `rust/crates/plattform/tests/kern.rs`).
- **Gegenprobe des Starters.** Prüfbau-Schalter `ohne_lauf_faehigkeit`: Die Vorgabe nennt die Lauf-Capability, das Token trägt
  sie nicht.
- **VM-Messung (Rust-VM-Test `vm_f1_lauf2_oeffnet_faden_und_kind_von_lauf1` in `dienst`).** (1) Lauf 2 öffnet Faden
  und Kind von Lauf 1 nicht (Fehler 5, auch nicht mit `PROCESS_CREATE_PROCESS`, also kein Kind mit gefälschtem Elternprozess,
  Fund H-5). (2) Derselbe Lauf verwaltet seine Kinder weiter (warten, beenden). (3) Eine Pipe unter `LOCAL\` ohne eigene
  Beschreibung öffnet das Kind desselben Laufs. (4) Gegenprobe ohne Lauf-Capability im Token: Kind nicht verwaltbar. Gegenprobe
  der alten Vorgabe: Lauf 2 öffnet Faden und Kind. Trägt (2) oder (3) nicht, bleibt die Grenze aus Fund F1 im Vertrag, und es
  wird neu entschieden. node, pi, opencode mit Werkzeugen und der Start von copilot sind Teil der VM-Messung.
  Gemessen 01.12.2026 (Windows-VM, Standardkonto, Anmeldung über eine geplante Aufgabe des Kontos): (1) Lauf 2 öffnete Faden und
  Kind von Lauf 1 mit keiner von sieben Masken (`THREAD_ALL_ACCESS`, `THREAD_SET_CONTEXT`, `THREAD_QUERY_LIMITED_INFORMATION`,
  `PROCESS_ALL_ACCESS`, `PROCESS_QUERY_LIMITED_INFORMATION`, `PROCESS_VM_READ`, `PROCESS_CREATE_PROCESS`), je Fehler 5. (2) Lauf 1
  öffnete sein Kind über die pid mit `SYNCHRONIZE | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION`. (3) Das Kind öffnete
  die Pipe seines Elternprozesses unter `LOCAL\` mit `GENERIC_READ | GENERIC_WRITE`. (4) Ohne die Lauf-Capability im Token öffnete
  Lauf 1 sein Kind nicht (Fehler 5). Gegenprobe der alten Vorgabe (`GA` für die AppContainer-SID): Lauf 2 öffnete Faden und Kind mit
  allen sieben Masken. Nicht gemessen: node, pi, opencode und copilot mit der Lauf-Capability.

**Nachtrag 01.12.2026: Auflagen aus dem Review der `unsafe`-Blöcke des Plattformdienstes (Entscheide des Orchestrators,
01.12.2026; Schritt G5).** Alle Auflagen stehen vor dem ersten `lauf_start` im ausgelieferten Bau.
- **W-1, Wächter erst nach dem Eintrag.** alt: Der Wächter des Aufrufers startete mit dem Job, vor dem Eintrag des Laufs; endete
  der Aufrufer dazwischen, fand `aufrufer_beendet` keinen Eintrag, und der Lauf blieb `offen` ohne Wächter. Jetzt legt
  `lauf_start` den Job an, trägt den Lauf ein und startet erst dann den Wächter (`System::wachen`). Ein schon beendeter
  Aufrufer beendet den Lauf sofort. Kann der Wächter nicht starten, beendet der Dienst den Lauf ebenso (fail closed). Stufe 12
  verlangt zusätzlich, dass der Aufrufer noch läuft (`aufrufer_passt`). VM-Fall mit Testnaht `WB_PRUEF_NAHT_MS` (nur Prüfbau
  `ohne_filter`): Der Aufrufer endet zwischen Job und Eintrag. Gemessen 01.12.2026 (`vm_g5_w1_aufrufer_endet_vor_eintrag`, Naht
  2000 ms): `lauf_start` wartete in der Naht, der Aufrufer endete nach 823 ms ohne Antwort; danach war der Agent beendet, und
  `lauf_zustand` der Person meldete `dienst.sitzung_unbekannt`.
- **W-2, Wächter endet mit dem Lauf.** alt: `lauf_ende` beendete den Wächter nicht; Fäden und Griffe wuchsen mit jeder Runde
  `lauf_start`/`lauf_ende`. Jetzt trägt jeder Sicherheits-Job ein Ereignis; fällt der Job (der letzte Klon nach `lauf_ende` oder
  nach dem Ende des Aufrufers), wird es gesetzt, und der Wächter endet. Wächter gibt es damit höchstens so viele wie Einträge,
  also höchstens 32 je Person (W6). VM-Fall: 100-mal `lauf_start` und `lauf_ende` einer Person, die Zahl der Fäden und Griffe des
  Dienstes bleibt begrenzt. Gemessen 01.12.2026 (`vm_g5_w2_hundert_laeufe`, ein lebender Aufrufer, 100 von 100 Runden): Fäden des
  Dienstes vorher 8, nach 50 Runden 8, nach 100 Runden 8; Griffe 98, 98, 98 (aus der Prozessliste des Systems).
- **H-1.** Scheitert das Warten des Wächters (`WAIT_FAILED`), beendet der Dienst den Lauf wie beim Ende des Aufrufers. Nur der
  Stop des Dienstes und das Ende des Jobs beenden den Wächter allein.
- **H-2.** Die Grenzen des Jobs (`JOBOBJECT_EXTENDED_LIMIT_INFORMATION`, 144 Byte) liegen in einem auf 8 Byte ausgerichteten
  Puffer.
- **H-3 (Hinweis).** Ohne `SYNCHRONIZE` (Peer, Agent) zählt für „läuft noch“ nur der Exitcode; ein Prozess, der mit 259 endete,
  gilt als lebend. Bei `peer` mit `pid` antwortet der Dienst dann für einen beendeten Prozess eines eigenen Laufs; die Wirkung
  bleibt in der Person.
- **H-4 (Hinweis, nicht gebaut).** Lebt ein geerbter Socket nach dem Ende seines Erzeugers weiter, kann die Zeile der Tabelle die
  alte pid nennen. Ein neuer Prozess mit dieser pid muss trotzdem im Job eines eigenen Laufs liegen; die Wirkung bleibt in der
  Person. Härtung möglich über `TCP_TABLE_OWNER_MODULE_ALL` (Erzeugungszeit des Sockets gegen die Startzeit des Prozesses).
- **H-5.** Siehe „Person des Peers“ oben: Ein Prozess mit gefälschtem Elternprozess auf einen Prozess des Laufs landet im Job.
  VM-Fall: Der Agent von Lauf 2 startet ein Kind mit dem Elternprozess = Kind von Lauf 1; erwartet ist Fehler 5. Gemessen
  01.12.2026: Schon `OpenProcess` mit `PROCESS_CREATE_PROCESS` auf das Kind von Lauf 1 scheitert mit Fehler 5 (Nachtrag
  „Capability je Lauf“); ohne diesen Griff gibt es kein Attribut für den Elternprozess.
- **Last (Schritt G5, Punkt 4).** Gemessen 01.12.2026 (`vm_g5_peer_unter_last`, Naht 2000 ms an Stelle eines langsamen Helfers,
  den es noch nicht gibt): 180 `peer` aus 6 Fäden je mit der Sitzung `l-1`, längste Antwort 61 ms, während `lauf_start` von `l-1`
  und `l-2` je etwa 2010 ms in der Naht wartete (R-P1).
- **W5 mit mehreren Sitzungen (Entscheide des Orchestrators, 01.12.2026).** Bewusste Grenze, wörtlich: „Stille Verbindungen
  begrenzt die Client-Sitzung. Mehrere Personen in derselben Sitzung oder eine Person mit vier und mehr interaktiven Sitzungen
  können den Dienst für andere anhalten. Das endet fail closed: peer beantwortet dann nichts, und der Modellweg lehnt ab.“
  Einordnung: Verfügbarkeit, kein Leck. Gemessen 01.12.2026 (Windows-VM, zwei Sitzungen: 0 und die Konsole 1; vier Sitzungen
  gibt es dort nicht): Hält Person A 20 stille Verbindungen in Sitzung 1, bekam Person B in Sitzung 0 98 von 98 Antworten in
  höchstens 5 ms; hält A sie in Sitzung 0, bekam B in derselben Sitzung keine Antwort. Die Grenze je Client-Sitzung sinkt von
  16 auf 8 (`VERBINDUNGEN_JE_SITZUNG`); alt: „16 von 64“. Hergeleitet: Mit 8 je Sitzung hält eine Person mit vier Sitzungen 32
  der 64 Plätze, erst mit acht Sitzungen alle; mit 16 waren es vier. Eine Grenze je Nutzer-SID vor dem Lesen geht nicht: Die SID
  liefert die Impersonation, und `ImpersonateNamedPipeClient` scheitert vor dem ersten Lesen mit `ERROR_CANNOT_IMPERSONATE` (1368,
  „Unable to impersonate using a named pipe until data has been read from that pipe.“, Liste der Systemfehler von Microsoft);
  `GetNamedPipeClientProcessId` gibt zwar die pid, aber das Token eines fremden Prozesses öffnet das Dienstkonto nicht (gemessen
  30.11.2026, Nachtrag „Regel 4 (b)“). Gegenprobe der normalen Last: VM-Test `vm_g5_vier_laeufe` (eine Person, vier Läufe
  zugleich, je fünf Verbindungen mit `peer`).
- **H-6.** Scheitert beim Verbinden das Warten (`WAIT_FAILED`), endet der Dienst mit dem Fehler des Systems als Code. alt: Er
  meldete `SERVICE_STOPPED` mit 0.
- **H-7 (Hinweis).** Sind alle 64 Plätze belegt, nimmt der Annahmefaden keine weitere Verbindung an, bis ein Platz frei wird.
  Jede Verbindung endet nach Lesefrist, Bearbeitung und Schreibfrist (je 3 s); die Wartezeit ist also begrenzt. alt: „nach
  Lesefrist, Bearbeitung, Schreibfrist und Nachlauf (je 3 s)“.
- **Kein Nachlauf.** Nach der Antwort schließt der Dienst die Instanz sofort, ohne `DisconnectNamedPipe`. Der Client liest die
  geschriebene Antwort trotzdem: Gemessen am 01.12.2026 in der Windows-VM las er sie 1 s nach dem Schließen
  (`vm_g5_peer_ende_zu_ende`, als Mutant ohne Nachlauf). alt: Der Dienst las nach der Antwort bis zum Ende des Clients,
  höchstens 3 s, und verwarf weitere Bytes; Grund war die Annahme, sofortiges Schließen nehme dem Client die Antwort.
- **H-8 (Hinweis).** Die Rückgabewerte von `SetServiceStatus`, `SetEvent`, `CancelIoEx`, `GetOverlappedResult` in `abbrechen`,
  `TerminateJobObject` und `LocalFree` prüft der Dienst nicht; das ist ohne Wirkung auf die Sicherheit (`KILL_ON_JOB_CLOSE`
  beendet den Job beim Schließen ohnehin).

**Nachtrag 01.12.2026: Startform des Plattformdienstes (Übergabe an das Paket, Schritt G5).** So lief der Dienst in jeder
Messung der Windows-VM (Schritte G3 und G4, 30.11. und 01.12.2026); das MSI soll ihn gleich einrichten.
- **Anlegen (als Administrator).** `sc.exe create wb-plattform binPath= "<Programmordner>\wb-plattform.exe" obj= "NT
  SERVICE\wb-plattform" type= own start= auto` (Entscheid des Orchestrators, 02.12.2026, Antwort 3 im Paketvertrag, Teil B3: die
  Prüfung `wfp` verlangt einen laufenden Dienst, und einen Dienst mit `demand` startet nach einem Neustart niemand; alt: `start=
  demand`). Das Konto ist das virtuelle Dienstkonto `NT SERVICE\wb-plattform` ohne
  Kennwort; die Dienst-SID ist `S-1-5-80-…` aus dem Namen (`sc.exe showsid wb-plattform`). Danach `sc.exe sidtype wb-plattform
  unrestricted`. Der Programmordner gibt dem Dienstkonto `RX` (`(OI)(CI)`).
- **Rechte des Dienstes (RequiredPrivileges).** Für `wb-plattform` genau `SeChangeNotifyPrivilege`, ohne
  `SeImpersonatePrivilege` (Zuordnung des Orchestrators, 03.12.2026). Gesetzt von `wb-plattform --einrichten` (Nachtrag
  „Einrichtung durch den Installer“, Punkt 6) mit der Liste `einrichten::RECHTE_PLATTFORM`. Für `wb-halter` gilt dasselbe mit
  `einrichten::RECHTE_HALTER` (Entscheid des Orchestrators, 03.12.2026; gemessen am 03.12.2026 in der Windows-VM: der Halter als
  Dienst mit nur `SeChangeNotifyPrivilege` beantwortete 100 von 100 Verbindungen mit Peer-Messung, Halter-Vertrag Abschnitt 2.2a,
  „Dienstlauf“, und OPEN 48). Für `wb-stelle` gilt dasselbe mit `einrichten::RECHTE_STELLE` (Vertrag `stelle`, Abschnitt 16.2;
  gebaut, in der VM noch nicht gemessen). Für `wb-modellweg` gilt dasselbe mit `einrichten::RECHTE_MODELLWEG =
  ["SeChangeNotifyPrivilege"]` (Vertrag `modellweg`, 17a.10, Punkt 3, „Rechte“). Gebaut, in der VM nicht gemessen. Die Liste des Rahmens (`dienstrahmen::konfig::RECHTE`) bleibt unverändert und gilt nur für einen
  Dienst des Rahmens, den `--einrichten` nicht einrichtet. alt: „Die Liste des Rahmens (`dienstrahmen::konfig::RECHTE`) gilt für
  jeden anderen Dienst des Rahmens unverändert.“ Ursache für `wb-plattform`, gemessen am 02.12.2026 in der Windows-VM: `ImpersonateNamedPipeClient` vor dem ersten Lesen endet mit 1368 (`ERROR_CANNOT_IMPERSONATE`), mit und ohne
  `SeImpersonatePrivilege`. 1368 heißt „erst nach dem Lesen“, nicht „Recht fehlt“. Nach dem Lesen gelingt die Impersonation
  auch ohne das Recht (Stufe Identifikation; Abschnitt „Messung des Aufrufers ohne `SeImpersonatePrivilege`“). Der Dienst mit nur
  `SeChangeNotifyPrivilege` (`sc.exe qprivs`, im Token des Dienstprozesses kein `SeImpersonatePrivilege`) beantwortete 100 von
  100 `lauf_start` mit ok. Das Paket setzt die Liste über `--einrichten`; ein Paket ohne sie ist nicht gemessen.
  alt: „Gesetzt mit `dienstrahmen::sys::rechte_setzen` (Nachtrag 02.12.2026 „Dienstrahmen“, Punkt 5); ohne
  `SeImpersonatePrivilege` scheitert `ImpersonateNamedPipeClient` (R-P5 des Plans). Das Paket muss die Liste genauso setzen;
  ein Paket ohne sie ist nicht gemessen.“ Davor: „In der VM gesetzt mit `sc.exe privs wb-plattform
  SeImpersonatePrivilege/SeChangeNotifyPrivilege`“.
- **Start.** `start= auto`: Der Dienststeuerungs-Manager startet ihn beim Systemstart, die MSI bei der Installation;
  von Hand mit `sc.exe start wb-plattform`. alt: „`start= demand`, gestartet mit `sc.exe start wb-plattform`“ (Entscheid des
  Orchestrators, 02.12.2026, Antwort 3). Gemessen ist in der VM nur der Start von Hand. Der Dienst prüft zuerst, aus welchem Ordner die
  C-Laufzeit geladen ist; ist die Prüfung rot, endet er vor der Steuer-Pipe mit `ERROR_SERVICE_SPECIFIC_ERROR` (1066) und dem
  Code 78 (Nachtrag 02.12.2026 „Ladeprüfung der C-Laufzeit“). Sonst meldet er `SERVICE_RUNNING`, sobald die erste
  Instanz der Steuer-Pipe besteht und der Abschlussport läuft. Ein Start außerhalb des Dienststeuerungs-Managers endet mit 69.
  alt: „Der Dienst meldet `SERVICE_RUNNING`, sobald die erste Instanz der Steuer-Pipe besteht und der Abschlussport läuft.“
- **Stop.** `sc.exe stop wb-plattform`. Jeder Faden endet am Stop-Ereignis; gemessen 61 bis 124 ms bis `STOPPED` mit
  `WIN32_EXIT_CODE 0`, auch mit 10 stillen Verbindungen (77 ms). Mit dem Dienst enden alle Sicherheits-Jobs und mit ihnen jeder
  Agent (`KILL_ON_JOB_CLOSE`, W5); ein Starter endet dann mit 125. Scheitert das Warten beim Verbinden, endet der Dienst mit dem
  Fehler des Systems als Code (Fund H-6).
- **Wiederanlauf.** Nach einem neuen Start ist die Lauf-Tabelle leer; Starter, die vorher liefen, bekommen `lauf_zustand`
  nicht mehr beantwortet (fail closed, 125). Ein neuer Lauf nach dem Neustart gelingt (gemessen in G3). Wiederanlauf nach
  einem Absturz setzt `dienstrahmen::sys::wiederanlauf_setzen` (Nachtrag 02.12.2026 „Dienstrahmen“, Punkt 6: 5 s, dreimal, bis
  ein Tag ohne Absturz vergeht; alt: „höchstens dreimal am Tag“); das MSI setzt dieselben Werte (Punkt 7). alt: „Wiederanlauf-Aktionen bei Absturz (`sc.exe failure`) sind in der
  VM nicht gesetzt und nicht gemessen; ob das MSI sie setzt, entscheidet das Paket.“
- **Vergifteter Lock** (Entscheid des Orchestrators, 02.12.2026). Gerät ein Faden unter dem Lock des Kerns in eine Panik, ist der
  Lock vergiftet. Der Dienst beendet sich dann selbst: Er schreibt die eine Zeile `kern vergiftet exit=70` ins
  Anwendungsprotokoll (Quelle `wb-plattform`, Ereignis-ID 70, Typ Fehler; alt: ID 12, Typ Warnung, wie Stufe 12; Nachtrag
  03.12.2026 „Ereignisprotokoll des Plattformdienstes“) und auf stderr und endet mit Exitcode 70, ohne `SERVICE_STOPPED` zu melden; scheitert
  die Zeile, endet er trotzdem. Auslöser ist der Haken `nach_panik` des Rahmens (Dienstrahmen, Punkt 3) gleich nach der gefangenen
  Panik, und unabhängig davon jeder spätere Leser des vergifteten Locks. Bis zum Ende des Prozesses antwortet jeder Leser
  `dienst.intern`, nie mit einer Zulassung. Mit dem Prozess schließen alle Sicherheits-Jobs, und `KILL_ON_JOB_CLOSE` beendet jeden
  Agenten. Der Dienststeuerungs-Manager zählt das Ende als Absturz und startet den Dienst nach 5 s neu (Dienstrahmen, Punkt 6);
  danach gilt der Absatz „Wiederanlauf“. Grenze: Ab der vierten Vergiftung binnen 86 400 s bleibt der Dienst gestoppt, die Agenten
  enden auch dann. Eine Person, die eine Panik unter dem Lock wiederholt auslösen kann, kann den Dienst damit für alle stoppen
  (fail closed, kein Recht gewonnen). Jede solche Panik ist ein Fehler, der behoben wird. Nur der Testbau mit dem Merkmal
  `vergiftung_test` hat einen Auslöser: `lauf_zustand` der Sitzung `vergiftung-test` panikt unter dem Lock; der ausgelieferte Bau
  hat ihn nicht (Einheitstest `ohne_merkmal_vergiftet_die_testsitzung_nichts`; im Bau steht der Text der Panik nur im Testbau).
  Gemessen (02.12.2026, Wegwerf-VM Windows 11, msvc-Endbau mit `ohne_filter` und `vergiftung_test`, VM-Test `vm_vergiftung_runde`
  als Standardkonto, zwei Serien zu vier Runden, je Serie der Dienst neu angelegt): In jeder Runde liefen vor dem Auslöser zwei
  Agenten aus zwei `lauf_start` mit Antwort ok. Danach lebte keiner mehr, geprüft mit pid und Startzeit in der Prozessliste,
  25 bis 111 ms nach dem Auslöser. In den Runden 1 bis 3 lief der Dienst mit neuer pid wieder (4210 bis 5026 ms vom Ende bis
  `RUNNING`, Abfrage alle 100 ms; die Pipe antwortete 5023 bis 5137 ms nach dem Auslöser), der nächste `lauf_start` und sein
  `lauf_ende` antworteten ok, und das Systemprotokoll zeigt 7031 mit dem Zähler 1, 2, 3. Runde 4 blieb gestoppt (`STOPPED`, 1067,
  Ereignis 7034). Die Zeile `kern vergiftet exit=70` stand in allen acht Runden im Anwendungsprotokoll; Windows legte keinen
  Fehlerbericht (WER) an. alt: „Stand: gebaut, die VM-Messung am echten Dienst steht aus (OPEN 26).“ alt: „Nach einer Panik unter dem Lock des Kerns gibt der Plattformdienst keine Zulassung mehr. Bestehende
  Läufe laufen bis zum Neustart weiter: `lauf_ende` endet mit `dienst.intern`, `aufrufer_beendet` und `null_gemeldet` räumen
  nicht auf.“

### Fehlercodes der Steuer-Pipe

| Stufe | Code | Verletzung |
|---|---|---|
| 1 | `dienst.zu_gross` | mehr als 4096 Byte vor dem LF |
| 2 | `dienst.json_ungueltig` | kein UTF-8, BOM, Syntaxfehler, doppelter Schlüssel, kein Objekt, Text nach dem Objekt |
| 3 | `dienst.op_unbekannt` | `op` fehlt, ist kein Text oder steht nicht in der Tabelle |
| 4 | `dienst.schluessel_unbekannt` | ein Schlüssel außerhalb der Form der op, ausdrücklich auch `port`, `sid`, `arbeitsordner` |
| 5 | `dienst.schluessel_fehlt` | ein Pflichtfeld fehlt; bei `peer` nicht genau eines von `tcp` und `pid` |
| 6 | `dienst.typ_falsch` | falscher JSON-Typ, auch `4242.0` statt `4242` |
| 7 | `dienst.form` | `sitzung` oder `ordner` verletzt seine Form |
| 8 | `dienst.grenze` | `pid`, `lokal`, `fern` oder ein Port außerhalb der Grenzen; `ports` leer, mit mehr als 4 Einträgen oder mit einem Port doppelt; `projekt_neu` für ein neues Projekt über der Zahl der Projekte je Person (Nachtrag 01.12.2026, K2) |
| 9 | `dienst.projekt_unbekannt` | kein `projekt_neu` für diesen Ordner und diese Person |
| 10 | `dienst.sitzung_besteht` | `lauf_start` für eine Sitzung, die schon läuft |
| 11 | `dienst.sitzung_unbekannt` | `lauf_ende` oder `lauf_zustand` für eine Sitzung ohne Lauf (alt: nur `lauf_ende`, Nachtrag 29.11.2026) |
| 12 | `dienst.prozess_falsch` | der Prozess erfüllt die Prüfung von `lauf_start` nicht |
| 13 | `dienst.port_fremd` | ein Port hat nicht auf `127.0.0.1` und `[::1]` je einen Hörer eines Weiterleiters des Aufrufers (Abschnitt „Weiterleiter und Sitzungsports“, Regel 4), oder er ist schon für einen anderen Lauf erlaubt |
| 14 | `dienst.lauf_lebt` | `projekt_loeschen`, solange ein Job der SID einen Prozess hat |
| 15 | `dienst.peer_unbekannt` | kein Prozess zuzuordnen, fremde Person, oder kein Job eines Laufs |
| 16 | `dienst.helfer_fehlt` | `projekt_neu`: der Helfer antwortet nicht; die Sperre steht, die Ausnahme nicht |
| 17 | `dienst.ausnahme_bleibt` | `projekt_loeschen`: der Helfer hat nicht entfernt; Sperre und Ausnahme bleiben |
| 18 | `dienst.intern` | jeder andere Fehler |

Die Stufen 1 bis 8 brauchen nur die Zeile und sind heute gegen das Schema prüfbar (außer `4242.0`). Die Stufen 9 bis 18
brauchen den Dienst.

## Admin-Helfer (`helfer`)

`\\.\pipe\wb-helfer`, `FILE_FLAG_FIRST_PIPE_INSTANCE`, DACL nur SYSTEM und die Dienst-SID des Plattformdienstes. Der
Helfer prüft den Aufrufer doppelt: Token des impersonierten Clients und Prozess des Clients müssen die Dienst-SID tragen.
Die Form bleibt die gemessene Textzeile (Frage 11). Grund: Unter LocalSystem soll der kleinste mögliche Leser stehen; ein
JSON-Leser wäre dort mehr Code mit vollen Rechten.

Anfrage: `SETZE <sid>` LF oder `ENTFERNE <sid>` LF, höchstens 512 Byte mit dem LF. Zeichensatz: `A` bis `Z`, `0` bis `9`,
`-` und Leerzeichen. `<sid>` ist `S-1-15-2-` und genau sieben Dezimalzahlen ohne führende Null, jede höchstens
4 294 967 295. Antworten, je eine Zeile mit LF, in dieser Prüfreihenfolge:

| Stufe | Antwort | Wann |
|---|---|---|
| 1 | Fehler 5 an der Pipe oder `ABGELEHNT aufrufer` | Aufrufer ist nicht der Plattformdienst |
| 2 | `ABGELEHNT zu_lang` | kein LF in den ersten 512 Byte, und mindestens 512 Byte gelesen |
| 2 | keine Antwort, Verbindung zu | kein LF binnen 3 s |
| 3 | `ABGELEHNT anfrage_form` | ein Byte außerhalb des Zeichensatzes vor dem LF, oder Bytes nach dem LF |
| 4 | `ABGELEHNT anfrage_unbekannt` | die Zeile beginnt nicht mit `SETZE ` oder `ENTFERNE ` |
| 5 | `ABGELEHNT sid_form` | der Rest ist keine AppContainer-SID in dieser Form |
| 6 | `ABGELEHNT ohne_sperre` | `SETZE` für eine SID ohne dauerhafte Sperre im Sublayer des Plattformdienstes |
| 7 | `ABGELEHNT intern` | jeder andere Fehler |
| – | `OK gesetzt vorher=0\|1`, `OK entfernt vorher=0\|1` | Erfolg; `vorher` sagt, ob die SID schon in der Liste stand |

Der Helfer liest vor jeder Änderung die ganze Liste (`NetworkIsolationGetAppContainerConfig`) und schreibt sie mit nur
dieser einen Änderung zurück; jede andere SID bleibt. Bei jeder Ablehnung bleibt die Liste gleich. Stufe 6 ist die
Härtung vom 18.11.2026: Die Seite mit den vollen Rechten prüft selbst, dass es nie eine Ausnahme ohne Sperre gibt.

## Programm `einschluss-loeschen`

`argv = [einschluss-loeschen, <arbeitsordner>]`, als Person. Der Arbeitsordner und sein Inhalt bleiben; gelöscht wird nur
der Einschluss des Projekts. Ablauf: `projekt_loeschen`; nur bei `{"ok":true}` Freigaben entfernen und
`DeleteAppContainerProfile` als Person. Wiederholbar: Fehlt das Projekt schon, ist das Erfolg.

| Exit | Code | Grund (fest, ASCII) |
|---|---|---|
| 0 | | Einschluss gelöscht oder nicht vorhanden |
| 64 | `loeschen.aufruf` | `genau ein Pfad erwartet` |
| 65 | `loeschen.ordner_form` | `Arbeitsordner ungueltig` |
| 69 | `loeschen.dienst_fehlt` | `Plattformdienst nicht erreichbar` |
| 75 | `loeschen.lauf_lebt` | `Lauf lebt noch` |
| 75 | `loeschen.ausnahme_bleibt` | `Ausnahme nicht entfernt, Sperre bleibt` |
| 70 | `loeschen.intern` | `interner Fehler` |

stderr wie in Vertrag 1: eine Zeile `<code>: <grund>`. Abräumen gibt es nur hier, nie beim Dienststart (gemessen, Frage 11:
Abräumen beim Start entfernte Ausnahme und Sperre eines ruhenden Projekts).

**Nachtrag 11.12.2026: Ordner, der sich nicht öffnen lässt, und Programmordner (Entscheid des Orchestrators, 11.12.2026; Programmordner nach Entscheid des Orchestrators, 11.12.2026).**
- Das Programm öffnet den Arbeitsordner als Ordner und bildet den Ordner-Schlüssel vom Endpfad des Griffs, wie der Starter
  (Nachtrag 30.11.2026). Lässt sich der Arbeitsordner nicht öffnen oder ist er umgelenkt, endet das Programm mit 65
  `loeschen.ordner_form`, bevor eine Anfrage hinausgeht. Ein Projekt ohne Ordner entfernt die Form `--schluessel` (Nachtrag
  01.12.2026, K2).
- Das Programm entfernt nur die Freigabe des Arbeitsordners und der Elternordner seiner Kette, nie eine Freigabe auf einem
  Programmordner, und liest keine Einschlussdatei (Entscheid des Orchestrators, 11.12.2026, Weg (a)): Das Paket gibt dem
  Installationsordner `(A;OICI;0x1200a9;;;AC)` und `(A;OICI;0x1200a9;;;S-1-15-2-2)` wie Windows für `C:\Program Files`
  (Paketvertrag, Abschnitt der Ordnerrechte), und Schritt 6d setzt auf Programmordnern keinen Eintrag je Projekt mehr. Ein
  Eintrag RX einer gelöschten SID aus einer älteren Fassung bleibt auf einem Programmordner stehen: Er gilt für eine SID ohne
  Profil, ohne Sperre und ohne Ausnahme, und kein Lauf trägt sie mehr. alt: Die Programmordner der Freigaben kamen aus der
  heutigen Einschlussdatei der Person (Stufen 1 bis 9), gelesen vor `projekt_loeschen`; fehlte die Datei oder verletzte sie eine
  Stufe, endete das Programm mit 70 `loeschen.intern`.
- Die Fensterfreigabe nimmt das Programm nach `{"ok":true}` in seiner eigenen Sitzung heraus (Nachtrag „Sperre der
  Fensterfreigabe“); Freigaben, Fensterfreigabe und Profil bleiben bei jeder anderen Antwort stehen.
- **Fälle** (Rust, `lauf/src/loeschen_win/tests.rs`): `ordner_fehlt_oder_umgelenkt_ist_65`,
  `gelingt_loescht_nach_ok_in_der_reihenfolge` (Freigabe nur auf dem Arbeitsordner in seiner Endform),
  `schluessel_form_ohne_ordnerfreigaben`, je mit Gegenprobe (ohne die Umlenkprüfung oder mit einem anderen Ordner in der
  Freigabe wird der Fall gleichen Namens rot). alt: `einschlussdatei_fehlt_ist_70_vor_der_anfrage` (mit übergangener
  Einschlussdatei rot).

**Nachtrag 12.12.2026: Stelle bei 70 (Entscheid des Orchestrators, 12.12.2026).**
- Bei Exit 70 lautet die stderr-Zeile `loeschen.intern: interner Fehler (stelle=<wort>)`. Das Wort kommt aus einer festen
  Liste und nennt die Stelle, an der das Programm abbrach: `endpfad` (Endpfad des geöffneten Ordners fehlt oder hat nicht die
  Form eines lokalen Windows-Pfads), `schluessel` (Ordner-Schlüssel fehlt oder hat nicht seine Form), `container` (App-Container
  der Person und des Schlüssels nicht gebildet), `antwort` (jede andere Antwort des Dienstes als `{"ok":true}`,
  `dienst.lauf_lebt` und `dienst.ausnahme_bleibt`), `freigaben`, `fenster`, `profil` (das jeweilige Entfernen nach
  `{"ok":true}` scheiterte), `panik` (eine abgefangene Panik, Nachtrag „Panik und Reihenfolge des Rückbaus“). Die Zeile nennt keinen Pfad, keine SID, keinen Namen und keinen Systemcode. Code und Grund der
  Tabelle bleiben; alle anderen Exit-Codes behalten ihre Zeile.
- Grund: Im VM-Block vom 12.12.2026 endeten Aufrufe in der Ordnerform mit 70, ohne dass der Dienst ein Ereignis schrieb; ohne
  die Stelle ließ sich nicht sagen, welcher Schritt scheiterte.
- **Fälle** (Rust, `lauf/src/loeschen_win/tests.rs`): `vor_der_anfrage_ist_70_mit_stelle` (Endpfad, Schlüssel, Container;
  keine Anfrage), `entfernen_scheitert_ist_70` (Freigaben, Fenster, Profil), `andere_antwort_ist_70_und_alles_bleibt`
  (Antwort), `zeile_nennt_die_stelle` (ein Wort je Stelle, ASCII, ohne Pfad und SID), je mit Gegenprobe (mit vertauschter
  Stelle im Programm wird der Fall gleichen Namens rot).

**Nachtrag 12.12.2026: Freigaben ohne Profil (Entscheid des Orchestrators, 12.12.2026).**
- Die Freigaben bauen ihren Plan aus drei Ketten; die dritte ist die Kette des Containerordners, den das System nennt
  (`GetAppContainerFolderPath`). Ohne Profil des Containers nennt das System keinen Ordner: Das Profil ist schon gelöscht
  (zweiter Aufruf von `einschluss-loeschen`), oder es gab nie eines (Projekt unbekannt).
- **Setzen** (Schritt 6d): Ein Containerordner, den das System nicht nennt, bleibt ein Fehler (fail closed).
- **Entfernen** (`einschluss-loeschen`): Beim Entfernen ist mehr entfernen die sichere Richtung. Antwortet
  `GetAppContainerFolderPath` mit 0x80070002 (`HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND)`), stehen der Ordner `Packages` der Person (`AppData\Local\Packages` im Profilordner) und seine Eltern an der
  Stelle der Kette des Containers; der Profilordner `Packages\<Name>` fehlt, er ging mit dem Profil. Ist auch `Packages` nicht
  bestimmbar, entfernt das Programm die Einträge der SID nur auf den übrigen Ketten (Arbeitsordner samt Kette). Ein zweiter
  Aufruf nach dem Löschen endet so mit 0, wie die Tabelle verlangt. Bis 12.12.2026 endete er mit 70 (`stelle=freigaben`).
- **Nur dieser Code (Nachtrag 12.12.2026, Entscheid des Orchestrators):** Gemessen in der VM am 12.12.2026, als die
  Person: mit Profil 0x00000000 und ein Pfad, nach dem Löschen des Profils 0x80070002 und kein Pfad. Jede andere Antwort, auch ein Pfad ohne die Form, bleibt beim Entfernen ein Fehler: `einschluss-loeschen` endet mit 70
  (`stelle=freigaben`). alt (nur am 12.12.2026): jeder Fehler galt als „kein Profil“.
- **Rest:** Löschte jemand anderes das Profil, bevor die Freigaben entfernt waren, und ist `Packages` nicht bestimmbar, bleibt
  ein Eintrag der SID auf einem Ordner der Kette des Containers stehen. Er gilt für eine SID ohne Profil, ohne Sperre und ohne
  Ausnahme, und kein Lauf trägt sie mehr (wie der Eintrag RX auf einem Programmordner im Nachtrag vom 11.12.2026).
- **Fälle** (Rust, `winsys/src/freigabe.rs`): `kette_ohne_profil_nur_beim_entfernen` (Setzen ohne Containerordner ist der
  Fehler des Systems; Entfernen nimmt bei 0x80070002 `Packages`, sonst keine Kette; jeder andere Fehler bleibt einer) und `plan_ohne_containerordner` (der Plan mit `Packages`
  ist der volle Plan ohne den Profilordner; ohne Kette nur die übrigen Ketten; `Packages` ohne Form und ein Leseordner darin
  sind `Form`), je mit Gegenprobe. VM: der Fall `wieder` von `einschluss-loeschen` (zweiter Aufruf endet mit 0).

## Nachtrag 30.11.2026: Ordner-Schlüssel aus der Schreibung des Datenträgers

Entscheid des Orchestrators, 30.11.2026, nach einem Review. Anlass: Ein Review fand, dass der Ordner-Schlüssel den Pfad zuerst klein schrieb. Die
Kleinschreibung von Rust und die Tabelle von NTFS stimmen nicht überein. U+212A (KELVIN SIGN) und `k` sind auf NTFS zwei
Ordner, ergäben aber denselben Schlüssel und dieselbe AppContainer-SID (hergeleitet). Eine Regel, die solche Zeichen im
Arbeitsordner ablehnt, würde dagegen Ordner wie `Straße` oder ein Profil `C:\Users\Weiß` ausschließen. Darum gilt:

1. **Ordner-Schlüssel.** SHA-256 über die UTF-16LE-Bytes des Endpfads vom Griff des Arbeitsordners, ohne jede Umwandlung
   der Schreibung. Den Endpfad liefert `GetFinalPathNameByHandleW` mit `FILE_NAME_NORMALIZED | VOLUME_NAME_DOS`, ohne das
   Präfix `\\?\`. Grund: NTFS speichert jeden Namen in einer festen Schreibung. Zwei verschiedene Ordner haben
   verschiedene Endpfade und damit verschiedene Schlüssel. Derselbe Ordner gibt denselben Schlüssel, gleich in welcher
   Schreibung ihn jemand nennt. alt: Schlüssel über den klein geschriebenen kanonischen Pfad (Begriffe, Zeile
   „Ordner-Schlüssel“).
2. **„Nicht umgelenkt“ (Schritt 6b, Stufe 13).** Der Vergleich von verlangtem Pfad und Endpfad geht über
   `CompareStringOrdinal` mit `bIgnoreCase` gleich TRUE, also mit der Großschreibtabelle des Systems. Zeichen wie `ß`,
   Umlaute, `ı` und `İ` sind im Arbeitsordner erlaubt. Eine Regel, die Zeichen mit mehrdeutiger Groß- oder Kleinform ablehnt,
   gibt es nicht.
3. **Abgelehnt wird nur über die Pfadform** (Regel „Windows-Pfad“ oben), etwa ein Pfad mit `:` in einem Segment oder mit
   dem Präfix `\\?\`. Die Schreibung allein lehnt nie ab.
4. **Der Plattformdienst bildet den Schlüssel nicht.** `projekt_neu` und die übrigen Operationen bekommen den Schlüssel
   fertig (Feld `ordner`, 64 kleine Hex-Zeichen). Der Dienst sieht nie einen Pfad und braucht den Testvektor nicht. Darum
   gibt es keinen neuen Code der Steuer-Pipe: Ein Wert, der keine 64 kleinen Hex-Zeichen hat, ergibt wie bisher
   `dienst.form`. Beide Umsetzungen des Starters (winsys und der Starter des Plattformdienstes) bilden den Schlüssel
   selbst und prüfen gegen denselben Testvektor.

5. **Wer den Endpfad holt.** Den Endpfad und den Schlüssel bildet der Starter als Person, in „Lauf starten“ (winsys), vor
   Schritt 6d; nie der Agent im Container. Der Agent bildet keinen Schlüssel und braucht keinen Endpfad. Grund (gemessen,
   Vorprobe V1 Block 3, Abschnitt h): `GetFinalPathNameByHandleW` scheitert im AppContainer überall mit Fehler 5, auch im
   Ordner des AppContainers und auch mit RX. Eine Umsetzung, die den Schlüssel im Container bilden wollte, liefe nie.
   Nicht gemessen ist `GetFinalPathNameByHandleW` mit `VOLUME_NAME_NT` oder `VOLUME_NAME_NONE` im Container; das ändert die
   Regel nicht, weil der Schlüssel auch dann als Person entsteht.

Hinweis zur Umsetzung: Der Schlüssel nimmt den Endpfad, nicht den Pfad, den die Person oder der Starter nennt. Wer den
verlangten Pfad hasht, bekommt für `c:\users\beispiel\projekt` und `C:\Users\beispiel\Projekt` zwei Schlüssel, obwohl es
ein Ordner ist; erst der Endpfad vom Griff macht beide gleich.

### Testvektor `fallregel.txt`

Die Datei endet auf `.txt`, nicht auf `.jsonl`, weil die Ausfuhr des Repos jede Datei `*.jsonl` als mögliches Protokoll abweist.
Je Zeile ein JSON-Objekt, UTF-8, LF, keine Zeichen außerhalb von ASCII in der Datei (Zeichen außerhalb von ASCII stehen
als `\uXXXX`, außerhalb der BMP als Ersatzpaar):

- `{"pfad": "<Windows-Pfad>", "schluessel": "<64 kleine Hex>"}`: Der Pfad erfüllt die Regel „Windows-Pfad“. Der Schlüssel
  ist SHA-256 über die UTF-16LE-Bytes der genauen Zeichenfolge von `pfad`, ohne Umwandlung. Die Zeile sagt nichts darüber,
  ob der Pfad ein Endpfad ist; sie legt nur fest, welchen Schlüssel jede Zeichenfolge ergibt.
- `{"pfad": "…", "erwartet": "abgelehnt"}`: Der Pfad verletzt die Regel „Windows-Pfad“. Eine Zeile mit `abgelehnt` gibt es nur
  für die Pfadform, nie für die Schreibung.

Enthalten sind mindestens: `Projekt` und `projekt` mit verschiedenen Schlüsseln, `k` und U+212A verschieden, `ß`, `Übung`, ein
CJK-Name, U+10400 gegen U+10428 verschieden, U+1F600 (ohne Fall), ein Pfad mit `:` in einem Segment und ein Pfad mit `\\?\`.
Eine Umsetzung liest die Datei, bildet den Schlüssel jeder Zeile aus der Zeichenfolge und stuft jeden Pfad nach der Pfadform
ein; beides muss mit der Zeile übereinstimmen. Erzeuger ist `bau-fallregel.py`, Prüfer `pruefen.py`.

### Außentests in der VM (Nachtrag)

Diese Fälle laufen nur in der Windows-VM, nach den Regeln der geteilten VM. Sie sind nicht gemessen und noch keine Fälle der
Form `vm` (die Eigenschaften W1 bis W14 behalten je einen Fall und eine Gegenprobe):

- (a) Öffnen eines Ordners in anderer Schreibung als der gespeicherten (zum Beispiel `c:\users\beispiel\projekt` für
  `C:\Users\beispiel\Projekt`) gibt den Endpfad in der gespeicherten Schreibung und denselben Schlüssel.
- (b) Die Ordner `k` und U+212A nebeneinander im selben Elternordner geben zwei Endpfade und zwei Schlüssel.
- (c) Ein Arbeitsordner mit `ß` besteht „nicht umgelenkt“ und bekommt einen Schlüssel.

OPEN: Dass `GetFinalPathNameByHandleW` für jeden Namen die gespeicherte Schreibung liefert und dass `CompareStringOrdinal`
mit `bIgnoreCase` genau die Tabelle von NTFS nutzt (und nicht eine neuere des Systems), ist hergeleitet, nicht gemessen. Weicht
die Tabelle von der des Datenträgers ab, lehnt Schritt 6b einen Ordner ab, dessen Endpfad der Vergleich als verschieden sieht
(fail closed); er nimmt nie einen umgelenkten Ordner an, weil Stufe 13 nur bei Gleichheit besteht.

## Nachtrag 30.11.2026: Vorprobe V1 (Capability, Elternkette, Umgebung, Netz, Pipes, kanonische Pfade)

Entscheid des Orchestrators, 30.11.2026, nach den Messungen der Vorprobe V1. Stand der Messungen: 30.11.2026, Windows 11 in
einer VM, Build 26300. Fassungen: pi 1.7.0 mit Node 26.13.1, opencode 2.3.2 (`@opencode/cli-windows-x64`, Bun), GitHub
Copilot CLI 1.0.117 (`copilot.exe`). Die Harnesses liefen über die Kette Plattformdienst (Prüfbau) → Starter ohne Einschluss →
Starter in der Form mit Einschluss → Harness, dazu je Fall einmal mit nur einem Starter; der Plattformdienst war eine
Attrappe. Die ersten Läufe liefen unter einem Konto mit Adminrechten, die Messungen zu Rechten, Netz, Pipes und Pfaden unter
einem Standardkonto. Claude Code ist in dieser Vorprobe nicht gemessen; für ihn gelten Liste und Messungen der Probe vom 18.11.

1. **Capability der Werkbank (Schritt 8a).** Der Agent trägt genau eine Fähigkeit: die Capability `werkbankEinschluss`.
   Ihr Name steht fest in diesem Vertrag; die SID bildet `DeriveCapabilitySidsFromName` (die Capability-SID der Form
   `S-1-15-3-1024-…`). alt: „`SECURITY_CAPABILITIES` ohne Fähigkeiten“. Die Capability bekommt nirgends ein weiteres Recht
   als die Einträge in Punkt 2 und Punkt 7. Die Steuer-Pipe des Plattformdienstes schließt `S-1-15-3-…` schon aus
   (`rust/crates/plattform/src/steuerpipe.rs`, mit Test), der Helfer lehnt sie als `sid_form` ab (Fall
   `helfer-sid-faehigkeit`); das bleibt so. Gemessen: Ein Container mit der Capability kommt an einem Ordner vorbei, auf dem
   nur der Eintrag der Capability steht; derselbe Container ohne die Capability bekommt Fehler 5 (`EPERM` in Node).
2. **Rechte auf der Elternkette.** Die Elternkette sind alle Elternordner des Arbeitsordners, jedes Programmordners und des
   Ordners des AppContainers bis einschließlich der Wurzel des Laufwerks. Jeder dieser Ordner bekommt genau einen Eintrag
   `(RA,S)` ohne Vererbung, also `FILE_READ_ATTRIBUTES` und `SYNCHRONIZE`, nie RX. Das gilt auch für die Elternordner des
   Arbeitsordners. alt: „jeder Elternordner des Arbeitsordners RX ohne Vererbung“.

   | Ordner | Eintrag für | schreibt | wann |
   |---|---|---|---|
   | `C:\`, `C:\Users` | Capability | Installer; der Deinstaller entfernt genau diese zwei Einträge | einmal bei der Installation |
   | Profil der Person, `AppData`, `AppData\Local`, `AppData\Local\Packages` | Capability | „Lauf starten“ als Person | nur wenn er fehlt, also einmal je Person |
   | `Packages\<AppContainer-Name>` | AppContainer-SID | „Lauf starten“ als Person | mit dem Profil des Containers, nur wenn er fehlt |
   | Stand bis 11.12.2026: jeder weitere Elternordner des Arbeitsordners und der Programmordner | Capability | „Lauf starten“ als Person | nur wenn er fehlt |
   | jeder weitere Elternordner des Arbeitsordners oder des Ordners des AppContainers, auch wenn ihn zugleich die Kette eines Programmordners braucht | Capability | „Lauf starten“ als Person | nur wenn er fehlt |
   | ein Elternordner, den nur die Kette eines Programmordners braucht | `(RA,S)` für den Container, etwa über ALL APPLICATION PACKAGES (Nachtrag 11.12.2026 „Programmordner nur prüfen“) | niemand; „Lauf starten“ prüft nur | nie |
   | Elternordner einer Projektwurzel außer `C:\`, `C:\Users` und dem Profil der Person mit allem darin (Nachtrag 12.12.2026 „Elternordner einer Projektwurzel“) | Capability | Admin-Schritt: `wb laufordner anlegen` | bei jedem Aufruf, nur wenn er fehlt |

   Grund für `Packages\<Name>` je AppContainer-SID: Der Ordner gehört genau diesem Container, entsteht mit seinem Profil und
   verschwindet mit ihm. Ein Eintrag je Capability gäbe jedem Container der Werkbank die Attribute der Ordner aller anderen.
   Grund für die Elternordner des Arbeitsordners je Capability: Diese Ordner teilen sich viele Projekte der Person. Ein Eintrag
   je SID sammelte sich je Projekt an und müsste beim Löschen jedes Projekts genau entfernt werden. `FILE_READ_ATTRIBUTES`
   zeigt nur Attribute, keine Namen. Grund für `C:\` und `C:\Users` beim Installer: Ein Standardkonto darf ihre Liste nicht
   ändern (gemessen: `Access is denied.` für beide); seine eigenen Ordner ab dem Profil ändert es selbst (gemessen: 45 von 45
   Einträgen gesetzt). Kann „Lauf starten“ einen fehlenden Eintrag nicht schreiben, scheitert Schritt 6d mit 69,
   `lauf.einschluss_fehlt` (fail closed, hergeleitet; Fall `aufruf-rechte-elternordner-gesperrt`).

   Gemessen auf zehn Ordnern (Laufwerkswurzel, `C:\Users`, Profil, `AppData`, `AppData\Local`, `Packages`, `Packages\<Name>`,
   eine Projektwurzel außerhalb des Profils, deren Projektordner und der Elternordner der Programmordner):
   - Ohne Eintrag geben `GetFileAttributesExW` Fehler 5 und Node `lstat` `EPERM`; Node endet dann schon beim Start mit
     `EPERM: operation not permitted, lstat 'C:\'`.
   - Mit `(RA)` gelingen `GetFileAttributesExW`, `NtOpenFile(FILE_READ_ATTRIBUTES)`, Node `lstat`, `stat` und `realpathSync`;
     `readdir` scheitert (`EPERM`). pi startet so (`--version` 1.7.0, Code 0), liest seine Modellliste und spricht das Modell
     auf dem Sitzungsport an.
   - Ein Eintrag je AppContainer-SID wirkt auf jedem der zehn Ordner gleich wie ein Eintrag je Capability.
   - `CreateFileW` mit `FILE_READ_ATTRIBUTES` fordert `SYNCHRONIZE` mit an: mit `(RA)` Fehler 5, mit `(RA,S)` Code 0. Darum
     `(RA,S)` statt `(RA)`. Gemessen ist `(RA,S)` für die Capability auf allen zehn Ordnern; `(RA,S)` je AppContainer-SID auf
     `Packages\<Name>` ist hergeleitet aus der gleichen Wirkung von `(RA)` je SID und je Capability.
   - RX zeigt zusätzlich die Namen: Mit RX auf `Packages` listete der Container alle AppContainer-Ordner der Person.

   OPEN 4 ist damit erledigt.
3. **Fensterstation und Desktop.** READ_CONTROL je AppContainer-SID ist nötig (gemessen): Ohne sie endet `node.exe` im
   Container mit `0xC0000142`, mit ihr startet es (`v26.13.1`, Code 0). Die Freigabe gilt je Anmeldesitzung; „Lauf starten“
   setzt sie in der Sitzung des Laufs. Gemessen ist das in Session 0; OPEN 1 bleibt.
4. **Umgebung des Agenten.** Zur Liste kommen die Profilvariablen:

   | Variable | Wert |
   |---|---|
   | `USERPROFILE` | der Ordner des AppContainers (`GetAppContainerFolderPath`) |
   | `APPDATA` | `<Ordner des AppContainers>\Roaming` |
   | `LOCALAPPDATA` | `%LOCALAPPDATA%` der Person, unverändert |
   | `HOMEDRIVE`, `HOMEPATH` | Laufwerk und Pfad von `USERPROFILE` |
   | `NoDefaultCurrentDirectoryInExePath` | `1`: ein bloßer Programmname wird nicht zuerst im Arbeitsordner gesucht (Vertrag `start`, Abschnitt „pi unter Windows“, Punkt 9) |

   Gemessen: Mit der alten Liste allein endet jeder der drei Harnesses vor dem Start mit 69 (`CreateProcessW`, Fehler 203).
   Mit `USERPROFILE` der Person scheitert opencode an `mkdir` im Profil der Person (`EPERM`). Mit `LOCALAPPDATA` im Ordner des
   AppContainers sucht opencode seinen Temp-Ordner unter `<AC>\Local\Packages\<Name>\AC\Temp` (`EPERM`); Windows bildet den
   Temp-Ordner eines AppContainers aus `LOCALAPPDATA` der Person (hergeleitet aus der gemessenen Fehlerzeile). Die Harnesses
   schreiben ihre Daten dann in den Ordner des AppContainers (gemessen: pi `.pi`, opencode `.local`, `.cache`, `.config`,
   copilot `copilot\pkg\win32-x64\1.0.117`). Im Programmordner änderte kein Lauf eine Datei.

   Je Harness kommen hinzu:

   | Harness | Variablen | gemessen |
   |---|---|---|
   | pi 1.7.0 | `PI_CODING_AGENT_DIR` auf einen Ordner mit `models.json` (Anbieter mit `baseUrl` `http://127.0.0.1:<Sitzungsport>/v1`, `api` `openai-completions`); `PI_OFFLINE=1` | ohne `PI_CODING_AGENT_DIR`: „No models available“, Code 1; mit ihr Anfragen an den Sitzungsport. `PI_OFFLINE` nicht getrennt gemessen |
   | opencode 2.3.2 | `OPENCODE_CONFIG_CONTENT` (Anbieter `@ai-sdk/openai-compatible`, `baseURL` auf den Sitzungsport), `OPENCODE_DISABLE_AUTOUPDATE=1`, `OPENCODE_DISABLE_MODELS_FETCH=1` | Start erst mit dem Eintrag aus Punkt 7 (`--version` 2.3.2, Code 0); mit Modell auf dem Sitzungsport `Transport: EACCES` (OPEN 15) |
   | copilot 1.0.117 | `HTTPS_PROXY` und `HTTP_PROXY` auf den Sitzungsport des Ausgangs (OPEN 7) | copilot schickt `CONNECT api.github.com:443` an diesen Port, nutzt also `HTTPS_PROXY`; ohne Konto endet es mit der Anmeldeaufforderung |

   `NODE_PRESERVE_SYMLINKS` (OPEN 6): Für den Start von pi nicht nötig, `--version` mit und ohne die Variable je Code 0
   (gemessen). Die Wirkung auf Werkzeugaufrufe ist nicht gemessen.
5. **Netzgrenze aus dem Container** (gemessen, Loopback-Ausnahme und WFP-Paar mit den erlaubten Ports P und P2; Q ist ein
   fremder Hörer):

   | Ziel | Container | Person (Kontrolle) |
   |---|---|---|
   | `127.0.0.1:P`, `[::1]:P` | verbunden | verbunden |
   | `127.0.0.1:P2`, `[::1]:P2` | verbunden | verbunden |
   | `127.0.0.1:Q`, `[::1]:Q` | `EACCES` | verbunden |
   | `127.0.0.1:22` | `EACCES` | verbunden |
   | ein Ziel im LAN, Port 22 | `EACCES` | verbunden |
   | eine öffentliche Adresse, Port 443 | `EACCES` | `EACCES` (Firewall der Messung) |

   Die Zeile „öffentlich“ zeigt die Sperre nicht allein, weil auch die Person scheiterte. Die Browser-Brücke und die
   Namensauflösung sind nicht gemessen (W4).
6. **Kinder mit Pipes (OPEN 9).** Gemessen: Im Container kehrt Node `child_process.spawn` und `spawnSync` mit Pipes nicht
   zurück, weder für `cmd.exe` noch für `powershell.exe`; `spawn` mit `stdio: "ignore"` gelingt. Als Person über dieselbe
   Pseudokonsole gelingen alle Fälle. `CreateNamedPipeW` scheitert im Container mit Fehler 5 für jeden Namen außerhalb des
   eigenen Namensraums, auch in der Form von libuv (`\\?\pipe\uv\…`); 1000 Versuche gaben 1000-mal Fehler 5. Es gelingen
   `\\.\pipe\LOCAL\…`, `\\.\pipe\Sessions\<Sitzung>\AppContainerNamedObjects\<AC-SID>\…` und `CreatePipe`. Die Capability
   ändert daran nichts. Die Sicherheitsbeschreibung der Wurzel `\\.\pipe\` ist nicht lesbar (Fehler 87); ein Weg über die
   Umgebung ist nicht gemessen. Hergeleitet: libuv liest Fehler 5 als Kollision und versucht ohne Ende einen neuen Namen. Ein
   Werkzeugaufruf von pi kehrt darum nicht zurück. Bis zur Klärung trägt pi im Einschluss keine Werkzeuge; ein Lauf von pi
   ohne Werkzeuge gilt als Messung des Einschlusses. Die Ursache steht als OPEN 9 mit Probe.
7. **Kanonische Pfade im Container (offen).** Gemessen: Im Container gibt `GetFinalPathNameByHandleW` mit `VOLUME_NAME_NT`
   und `VOLUME_NAME_NONE` Code 0, mit `VOLUME_NAME_DOS` und `VOLUME_NAME_GUID` Fehler 5, auch mit `FILE_NAME_OPENED`. Ebenso
   scheitern dort das Öffnen von `\\.\MountPointManager`, `GetVolumeNameForVolumeMountPointW` und `QueryDosDeviceW` mit
   Fehler 5. Die Liste des Geräts ist `O:BAD:(A;;FX;;;WD)(A;;FA;;;SY)(A;;FA;;;BA)(A;;FX;;;RC)` und hat keinen Eintrag, der auf
   einen AppContainer passt. Mit einem Eintrag `FR` für die AppContainer-SIDs und die Capability auf dem Gerät gelingen
   `VOLUME_NAME_DOS` und Node `realpathSync.native`. Danach startet opencode (`--version` 2.3.2, Code 0), und copilot `-p`
   kommt bis zur Anmeldeaufforderung (vorher: `failed to resolve explicit in-process CLI entrypoint: Access is denied. (os
   error 5)`). Das ergänzt Punkt 5 des Nachtrags „Ordner-Schlüssel“; dessen Regel bleibt, der Schlüssel entsteht als Person.

   Entscheid des Orchestrators: Genau ein Eintrag `FR` für die Capability-SID der Werkbank auf `\\.\MountPointManager`. Ihn setzt der
   Admin-Helfer beim Systemstart unter LocalSystem, nur wenn er fehlt, weil der Eintrag nur bis zum Neustart gilt. Der
   Deinstaller entfernt ihn. Es gibt keinen Eintrag je AppContainer-SID. Der Punkt bleibt offen (OPEN 14), bis gemessen
   ist, dass die Capability allein reicht und dass `FR` keine schreibende IOCTL erlaubt.

**Fälle.** Neu sind `aufruf-rechte-erster-lauf` (Capability, Einträge der Elternkette, Profilvariablen),
`aufruf-rechte-zweiter-lauf` (ein zweites Projekt derselben Person schreibt nur den Eintrag auf seinem `Packages\<Name>`) und
`aufruf-rechte-elternordner-gesperrt` (fehlender Eintrag, den die Person nicht schreiben darf: 69). Sie brauchen den Bau.
Geändert ist die Erwartung von `vm-w3-fall`: Die Elternordner zeigen keine Namen mehr, das Auflisten scheitert. alt:
„Elternordner zeigen nur Namen“. Im Beleg von `vm-w4-fall` stehen LAN und öffentliches Ziel als gemessen. alt: „nicht
gemessen: Browser-Brücke, Internet-Ziel ohne Fähigkeit, Namensauflösung“. `aufruf-loeschen-gelingt` bleibt: Die Freigaben,
die `einschluss-loeschen` entfernt, sind die des Projekts; die Einträge der Capability bleiben (OPEN 13).

## Nachtrag 30.11.2026: eine Stelle der Pfadregel

Entscheid des Orchestrators, 30.11.2026. Anlass: Die Regel „Windows-Pfad“ stand zweimal im Code, im Leser der
Einschlussdatei und in winsys, und die beiden Fassungen entschieden in zwei Punkten verschieden. Dazu fand ein
unabhängiger Review von winsys (Hinweis H9), dass der Vergleich von Programmordner und Arbeitsordner nur ASCII ohne
Rücksicht auf die Schreibung verglich. Darum gilt:

1. **Ort.** Die Regel steht an genau einer Stelle, im Crate `winpfad` (`rust/crates/winpfad/src/lib.rs`): `ist_windows_pfad`
   (die Regel „Windows-Pfad“), `ist_laufwerkswurzel`, `ist_geraet` und `pfad_gleich`. Das Crate ist ein Blatt ohne
   Abhängigkeit und ohne `unsafe`. Die Einschlussdatei (Stufe 8, `einschluss::konfig_windows`), die Startdatei unter Windows
   (`start::Pfadform`) und winsys nehmen die Regel von dort. Grund: winsys darf weder an `einschluss` noch an `einstellungen`
   hängen, und `formate` zöge `serde_json` in `einschluss` und `start`. `winpfad` steht unter den Sicherheits-Crates des
   Mutantentors, weil ein Lauf über winsys oder einschluss es nicht mutiert. alt: „die Regel für Windows-Pfade
   die Datei `windows_pfad.rs` im Modul `konfig_windows` des Crates `einschluss`“ (seit dem Nachtrag entfernt) und eine zweite Fassung in `rust/crates/winsys/src/pfad.rs`.
2. **Gerätenamen mit hochgestellter Ziffer.** `COM¹`, `COM²`, `COM³`, `LPT¹`, `LPT²` und `LPT³` sind Gerätenamen, gleich
   welche Schreibweise der Buchstaben, auch mit Endung (`lpt³.txt`) und mit Leerzeichen vor dem Punkt. Quelle: Microsoft,
   „Naming Files, Paths, and Namespaces“ (learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file, Stand der Seite
   11.04.2025, geladen am 30.11.2026): „Do not use the following reserved names for the name of a file: CON, PRN, AUX, NUL,
   COM1, COM2, COM3, COM4, COM5, COM6, COM7, COM8, COM9, COM¹, COM², COM³, LPT1, LPT2, LPT3, LPT4, LPT5, LPT6, LPT7, LPT8,
   LPT9, LPT¹, LPT², and LPT³.“ und „Windows recognizes the 8-bit ISO/IEC 8859-1 superscript digits ¹, ², and ³ as digits
   and treats them as valid parts of COM# and LPT# device names, making them reserved in every directory.“ Andere
   hochgestellte Ziffern (`COM⁴`) und zwei Ziffern (`COM¹¹`) sind keine Gerätenamen. Der Leser der Einschlussdatei und die
   Startdatei nehmen solche Pfade nicht mehr an; winsys lehnte sie schon ab. `fallregel.txt` trägt dazu vier neue
   abgelehnte Zeilen (`COM¹`, `lpt³.txt`, `LPT²`, ein C1-Steuerzeichen), `pruefen.py` erkennt die Namen und die C1-Steuerzeichen
   U+0080 bis U+009F und verlangt die ersten beiden Zeilen und die Wurzel als Pflichtfälle.
3. **Laufwerkswurzel.** Die Wurzel allein (`C:\`) ist kein Windows-Pfad, wie die Regel oben und `fallregel.txt` sagen. Nur
   die Aufrufe von winsys, die einen Ordner über seinen Pfad öffnen, prüfen oder dessen Endpfad nehmen, lassen zusätzlich die
   Wurzel zu (`ist_laufwerkswurzel`, ausdrücklich beim Namen), weil die Elternkette eines Arbeitsordners bis zur Wurzel
   Einträge bekommt (Nachtrag „Vorprobe V1“, Punkt 2). Als Arbeitsordner, Programmordner, Projektwurzel, Socketpfad und für
   den Ordner-Schlüssel bleibt sie abgelehnt. alt: winsys nahm die Wurzel in seiner Regel selbst an und schloss sie an jeder
   Aufrufstelle einzeln wieder aus.
4. **Programmordner gleich Arbeitsordner (H9).** Ein Programmordner, der der Arbeitsordner sein kann, wird abgelehnt.
   `pfad_gleich` zählt zwei Pfade als gleich, wenn sie nach der einfachen Großschreibung oder nach der einfachen
   Kleinschreibung jedes Zeichens übereinstimmen, nicht nur bei ASCII. So gelten `C:\P\Ü` und `C:\P\ü` als derselbe Ordner;
   sonst bekäme der Arbeitsordner zusätzlich RX mit Vererbung. Der genaue Vergleich reicht nicht: Die Pfade kommen vom
   Aufrufer, nicht vom Griff, und können in anderer Schreibung als der des Datenträgers stehen. Der Vergleich neigt zu
   „gleich“ (fail closed); er lehnt nur ab und bildet nie einen Schlüssel. Weicht er von der Tabelle des Systems ab, lehnt er
   höchstens einen Plan zu viel ab, etwa `k` gegen U+212A. Dieselbe Funktion prüft die Listen der Einschlussdatei auf
   Doppel. alt: „`eq_ignore_ascii_case`“ in winsys und in `einschluss` nur die einfache Großschreibung.
5. **Was gleich bleibt.** Der Ordner-Schlüssel (Nachtrag „Ordner-Schlüssel“, Punkt 1) nimmt die Bytes des Endpfads ohne
   jede Umwandlung; „nicht umgelenkt“ (Punkt 2 dort) vergleicht mit `CompareStringOrdinal` des Systems. `pfad_gleich` ändert
   keines von beiden.
6. **Konsolengeräte (Nachtrag 01.12.2026, Entscheid des Orchestrators).** `CONIN$` und `CONOUT$` sind Gerätenamen, gleich
   welche Schreibweise der Buchstaben, auch mit Endung (`conout$.txt`) und mit Leerzeichen vor dem Punkt. Grund
   (hergeleitet): Win32 öffnet diese Namen als Eingabe und Ausgabe der Konsole; die von Microsoft genannte Liste reservierter
   Namen (Punkt 2) führt sie nicht, die Regel ist damit strenger als sie und endet fail closed. Andere Namen mit `$` (etwa
   `CONERR$`) sind keine Gerätenamen. Der Dateiteil des Dienstes führte beide Namen schon in seiner eigenen Liste; die
   gemeinsame Regel in `winpfad::ist_geraet` trägt sie jetzt für jeden Leser. `fallregel.txt` trägt dazu zwei neue
   abgelehnte Zeilen (`CONIN$`, `conout$.txt`), `pruefen.py` erkennt beide Namen und verlangt die Zeilen als Pflichtfälle.

## Nachtrag 01.12.2026: Frist der Steuer-Pipe, exklusiver TCP-Hörer, Fensterstation und Desktop

Entscheid des Orchestrators, 01.12.2026: drei neue Teile in winsys, nämlich eine Steuer-Anfrage mit der Frist des
Aufrufers, ein TCP-Hörer mit `SO_EXCLUSIVEADDRUSE` und die Freigabe von Fensterstation und Desktop (`READ_CONTROL` je SID).
Für `SO_EXCLUSIVEADDRUSE` verlangt der Entscheid eine Gegenprobe in der VM: Ein zweiter Prozess derselben Person bindet den
Port mit `SO_REUSEADDR` und scheitert. Danach folgt ein unabhängiger Sicherheits-Review aller neuen `unsafe`-Blöcke.

1. **Steuer-Anfrage mit Frist** (`winsys::steuer_anfrage_mit_frist`). Die Frist des Aufrufers gilt für Verbinden, Schreiben
   und Lesen zusammen, gezählt ab dem Aufruf. `steuer_anfrage` ruft sie mit 3 s (`STEUER_FRIST`). Eine Frist von 0 ist
   `Frist`, eine Frist ohne darstellbares Ende ist `Form`; beides gilt vor dem ersten Systemaufruf, auf jedem System.
   Läuft die Frist während eines Schreibens oder Lesens ab, bricht `CancelIoEx` diesen Aufruf ab. Danach wartet die
   Funktion höchstens 200 ms auf sein Ende; das Ende zeigt das eigene Ereignis des Aufrufs. Damit hat kein Warten der
   Funktion mehr eine offene obere Grenze; vorher wartete `GetOverlappedResult` mit `bWait` TRUE unbegrenzt (Review von
   winsys, Hinweis H7). Ist der Aufruf nach den 200 ms noch nicht beendet, bleiben Puffer, `OVERLAPPED` und Ereignis für
   immer belegt, weil das System noch hineinschreiben darf. Das sind wenige hundert Byte; der Fehler ist trotzdem `Frist`.
   Puffer und `OVERLAPPED` liegen dafür auf dem Heap und gehören dem Aufruf. Kein Faden von winsys wartet nach der Rückkehr
   weiter. Die Frist ersetzt die Lesefrist je Zeile nicht: Der Dienst behält seine 3 s je Zeile (Abschnitt „Steuer-Pipe“),
   und eine Frist des Starters über 3 s ändert daran nichts. Hinweis H5 des Reviews (eine Frist für den ganzen Austausch
   statt je Zeile) bleibt bewusst so: strenger als verlangt. Die Obergrenze „Frist plus 200 ms“ ist hergeleitet; gemessen
   wird sie mit dem VM-Test `steuer_pipe_mit_eigener_frist`.
2. **Exklusiver TCP-Hörer** (`winsys::tcp_hoerer_exklusiv`). Er nimmt nur die zwei Adressen der Regel 3 an: genau
   `127.0.0.1` oder `::1` ohne Scope und ohne Flussangabe. Der Rest von `127.0.0.0/8` ist `Form`, etwa `127.0.0.2`:
   Ein Hörer dort und ein Klient von `127.0.0.1` träfen verschiedene Sockel (Review dieses Nachtrags, Hinweis H5). alt: „Er nimmt
   nur Loopback an: eine IPv4-Adresse aus `127.0.0.0/8` oder `::1` ohne Scope und ohne Flussangabe.“ Jede andere Adresse ist `Form`, geprüft vor dem ersten Systemaufruf, auf
   jedem System; ausdrücklich auch `0.0.0.0`, `::` und `::ffff:127.0.0.1`. Der Socket wird nicht an Kinder vererbt
   (`WSA_FLAG_NO_HANDLE_INHERIT`). `SO_EXCLUSIVEADDRUSE` wird vor `bind` gesetzt und zurückgelesen, nach `listen` ein
   zweites Mal; ein IPv6-Socket bekommt `IPV6_V6ONLY`, ebenfalls zurückgelesen. Rückgabe ist ein `std::net::TcpListener`.
   Port 0 auf `127.0.0.1` und danach derselbe Port auf `[::1]` ist die Form der Regel 3 (Abschnitt „Weiterleiter und
   Sitzungsports“). Ein belegter Port kommt als `Os(10048)` (`WSAEADDRINUSE`) oder `Os(10013)` (`WSAEACCES`) zurück; den
   Neuversuch (höchstens 5 Mal) macht der Weiterleiter. Der Weiterleiter des Modellwegs (`modellweg::eingang::binden`)
   wird in einem eigenen Schritt umgestellt, nicht mit diesem Nachtrag.
   Quelle: Microsoft, „Using SO_REUSEADDR and SO_EXCLUSIVEADDRUSE“
   (learn.microsoft.com/en-us/windows/win32/winsock/using-so-reuseaddr-and-so-exclusiveaddruse, Stand der Seite 11.03.2025,
   geladen am 01.12.2026): „All server applications must set SO_EXCLUSIVEADDRUSE for a strong level of socket security.“
   Nach der Tabelle dieser Seite für Windows Server 2003 und später, beide Aufrufe unter demselben Konto, gilt bei einem
   ersten Socket mit `SO_EXCLUSIVEADDRUSE` auf einer bestimmten Adresse: Ein zweiter Socket mit `SO_REUSEADDR` auf
   derselben Adresse bekommt `WSAEACCES`, einer mit `SO_EXCLUSIVEADDRUSE` `WSAEADDRINUSE`. Ein erster Socket mit
   `SO_REUSEADDR` lässt den zweiten Socket mit `SO_REUSEADDR` binden. Das ist die Kontrolle der Tests. Für einen ersten
   Socket ohne jede Option nennt dieselbe Tabelle ebenfalls `WSAEACCES`. Der Text darüber nennt dagegen eine Ausnahme für
   dasselbe Konto. Darum ist die Option Pflicht, und der VM-Test misst diesen Fall nur, ohne ihn zu entscheiden.
   Microsoft verlangt außerdem: „A socket that is using the SO_EXCLUSIVEADDRUSE option must be shut down properly prior to
   closing it.“ (Seite „SO_EXCLUSIVEADDRUSE“). Für den Umbau des Weiterleiters gilt darum: Er beendet angenommene
   Verbindungen mit `shutdown`, bevor er sie schließt.
   **Zusage des Hörers:** „Kein anderer Prozess bindet die Loopback-Adresse und den Port des Hörers; eine Bindung der
   Platzhalteradresse auf demselben Port ist möglich, nimmt aber keine Verbindung nach Loopback an (gemessen 01.12.2026 in
   beiden Konten, beide Reihenfolgen).“ Herkunft: Entscheid des Orchestrators, 01.12.2026, nach Messung in der Windows-VM.
   alt: „Die Zusage ‚der Hörer ist der einzige Empfänger‘ gilt erst nach einer Messung in der VM (Review dieses Nachtrags,
   Auflage A2). Nach derselben Tabelle darf ein zweiter Socket derselben Person die Platzhalteradresse `0.0.0.0:P` binden,
   während unser Hörer `127.0.0.1:P` exklusiv hält, und unser exklusives `bind` gelingt auch, wenn ein Socket mit
   `SO_REUSEADDR` schon `0.0.0.0:P` hält. Welcher Socket dann die Verbindung nach `127.0.0.1:P` annimmt, sagt die Seite
   nicht. Der VM-Test `tcp_hoerer_gegen_zweiten_prozess` verlangt, dass ein zweiter Prozess nach unserem Hörer weder
   `0.0.0.0:P` noch `[::]:P` binden kann, mit und ohne `SO_REUSEADDR`. Den umgekehrten Fall misst er nur: wer die
   Verbindung annimmt, wenn der zweite Prozess die Platzhalteradresse zuerst hält. Nimmt der fremde Sockel sie an, ändert
   sich diese Zusage, nicht der Test (OPEN 18).“
   Der VM-Test `tcp_hoerer_gegen_zweiten_prozess` stellt sich auf diese Zusage. Er verlangt für alle sechs Proben, dass
   unser Hörer die Verbindung nach Loopback annimmt: für die zwei Adressen nach unserem Hörer, jeweils mit und ohne
   `SO_REUSEADDR` des zweiten Prozesses, und für die zwei Fälle, in denen der zweite Prozess die Platzhalteradresse zuerst
   hält (dort muss auch unser exklusives `bind` gelingen). Ob die Bindung der Platzhalteradresse gelingt, gibt der Test als
   `GEMESSEN` aus und beurteilt es nicht. Die Gegenprobe (`SO_REUSEADDR` auf genau unsere Adresse scheitert mit `WSAEACCES`
   oder `WSAEADDRINUSE`) und die Kontrolle (ein Hörer ohne die Option wird übernommen) bleiben. Gemessen in der VM am
   01.12.2026: In allen sechs Proben nahm unser Hörer die Verbindung an, in beiden Konten.
3. **Fensterstation und Desktop** (`winsys::fensterfreigabe_setzen`, `winsys::fensterfreigabe_entfernen`). Sie setzen für
   eine AppContainer-SID genau einen eigenen Eintrag: erlaubend, `READ_CONTROL` (`0x00020000`), ohne Vererbung. Das gilt
   auf der Fensterstation des Prozesses und auf dem Desktop des aufrufenden Fadens. Ein Kind ohne eigenen Desktopnamen im
   `STARTUPINFO` erbt genau diese beiden Objekte. Beide werden über ihren Namen mit `READ_CONTROL` und `WRITE_DAC` geöffnet,
   bevor die erste Liste sich ändert. Der Desktop braucht dazu zusätzlich `DESKTOP_READOBJECTS` und `DESKTOP_WRITEOBJECTS`
   (Vorgabe von `OpenDesktopW`). Ein Name kann ein anderes Objekt gleichen Namens treffen, etwa die Station einer anderen
   Sitzung. Darum muss jeder neu geöffnete Griff dasselbe Objekt nennen wie der Griff von `GetProcessWindowStation` bzw.
   `GetThreadDesktop` (`CompareObjectHandles`); sonst ist das Ergebnis `Zurueckgelesen`, vor dem ersten Schreiben (Review
   dieses Nachtrags, Hinweis H8). Der Eintrag steht hinter den eigenen Einträgen und nie doppelt; jeder andere Eintrag
   bleibt Byte für Byte, auch ein Eintrag derselben SID mit anderem Recht. Geschrieben wird mit `SetUserObjectSecurity`.
   Danach wird die Liste zurückgelesen: Sie muss genau die geschriebene sein, mit demselben Schutzbit. Das ist strenger als
   bei den Ordnern, weil diese Objekte nichts vererben. Beide Objekte gehören allen Läufen der Sitzung; ein anderer Lauf
   kann zwischen unserem Lesen und unserem Rücklesen schreiben. Darum wiederholt die Funktion Lesen, Schreiben und Rücklesen
   bei `Zurueckgelesen`, höchstens 3 Versuche insgesamt; danach bleibt `Zurueckgelesen` (Review dieses Nachtrags, Auflage A1).
   Den Fall, dass Lauf A fertig zurückliest, bevor Lauf B seine ältere Liste schreibt, deckt die Wiederholung nicht: Beide
   melden Erfolg, und der Eintrag von A fehlt (hergeleitet, OPEN 18). `ALL APPLICATION PACKAGES`, `SYSTEM` und jede Nicht-AppContainer-SID
   sind `Form`. Ein Fehler nach der ersten Änderung lässt den Eintrag auf der Fensterstation stehen; `fensterfreigabe_entfernen`
   nimmt ihn heraus, auch wiederholt.
   **Wer entfernt wann (Entscheid des Orchestrators, 01.12.2026).** Die Fensterfreigabe bleibt bis zur Abmeldung stehen.
   Grund: Entfernen am Laufende bräche einen zweiten Lauf desselben Projekts; der Preis ist ein kleines Informationsleck über
   AppContainer-SIDs der Sitzung, kein Weg zu Fenstern oder Eingabe. Mit `READ_CONTROL` liest ein Container die Liste der
   Station und damit die SIDs der anderen Projekte, die in dieser Sitzung gestartet wurden; Fenster aufzählen, Eingaben
   senden oder die Liste ändern kann er damit nicht. alt: „Wer entfernt wann (Vorschlag mit Grund, nicht gebaut).“ Der
   Code von „Lauf starten“ ist nicht gebaut. „Lauf starten“ setzt die Freigabe als Person in seiner
   Sitzung, nach den Ordnerfreigaben in Schritt 6d und vor Schritt 8a, bei jedem Start; ein schon stehender Eintrag wird
   nicht doppelt gesetzt. Am Ende eines Laufs entfernt „Lauf starten“ sie nicht. Grund: Zwei Läufe desselben Projekts teilen
   die SID (W10) und in derselben Sitzung auch Fensterstation und Desktop. Entfernte der erste Lauf an seinem Ende den
   Eintrag, endete jeder neue Prozess des zweiten Laufs mit `0xC0000142`. Ein Zähler je SID und Sitzung bräuchte einen
   eigenen Zustand beim Dienst. Das Recht ist klein: Es zeigt nur die Sicherheitsbeschreibung der beiden Objekte. Beide
   Objekte gehören zur Sitzung und vergehen mit ihr; so endet der Eintrag spätestens mit der Abmeldung. `einschluss-loeschen`
   ruft `fensterfreigabe_entfernen` in seiner eigenen Sitzung auf, damit nach dem Löschen eines Projekts dort kein Eintrag
   der SID bleibt. Ein Eintrag in einer anderen Sitzung derselben Person vergeht mit deren Abmeldung. Das ist dieselbe
   Lebensdauer wie bei den Ordnerfreigaben, die je Projekt stehen bleiben. W6 („keine Erlaubnis der SID“ nach dem Jobende)
   meint die Netzerlaubnis und bleibt unberührt.
   **Faden des Starts (Review dieses Nachtrags, Hinweis H9).** Die Freigabe gilt für den Desktop des aufrufenden Fadens, und ein
   Kind ohne `lpDesktop` im `STARTUPINFO` erbt den Desktop des startenden Fadens. Darum setzt der Starter die Freigabe im
   selben Faden, der das Kind startet, oder er nennt `lpDesktop` ausdrücklich.
   Gemessen ist die Wirkung nur in Session 0 (Nachtrag „Vorprobe V1“, Punkt 3). OPEN 1 (`WinSta0`) bleibt offen; der
   VM-Test `fensterfreigabe_mit_gegenproben` prüft Setzen, Rücklesen und Entfernen in der Sitzung, in der er läuft, nicht die
   Wirkung auf einen Prozess im Container.
4. **`unsafe` in winsys.** Gezählt werden die Zeilen mit `unsafe {` in `rust/crates/winsys/src/sys/windows.rs`, getrennt
   vor und ab `#[cfg(test)]`. Vorher: 59 im Code, 19 in den Tests, zusammen 78. Nachher: 73 im Code, 20 in den Tests,
   zusammen 93. Neu im Code sind 18 Blöcke, 4 alte fallen weg (die beiden Startblöcke als Closure, das genullte
   `OVERLAPPED` und der gemeinsame Block aus `CancelIoEx` und dem unbegrenzten `GetOverlappedResult`). Jeder neue Block hat
   einen `SAFETY`-Kommentar mit einem Zitat aus der Doku von Microsoft. Außerhalb dieser Datei steht kein `unsafe`. Der
   unabhängige Review dieser Blöcke steht noch aus.

## Nachtrag 01.12.2026: Sperre der Fensterfreigabe

Entscheid des Orchestrators, 01.12.2026: Der VM-Test `fensterfreigabe_zwei_gleichzeitige_laeufe` hat in 42 und 50 von 100
Runden einen verlorenen Eintrag gemessen (zwei Konten), dazu in 2 von 100 Runden `Os(122)`. Darum laufen
`fensterfreigabe_setzen` und `fensterfreigabe_entfernen` nur noch unter einer Sperre je Sitzung. Die Bedingungen des
Entscheids: ein benannter Mutex unter `Local\`, Warten mit Frist, danach Fehler und kein Schreiben; `WAIT_ABANDONED` zählt als
erhalten; ein fremd angelegter Mutex führt zum Fehler, nie zum Weiterlaufen ohne Sperre; `Os(122)` wird mit fester
Höchstzahl neu geholt.

1. **Name.** `Local\winsys-fensterfreigabe-<Sitzung>`, mit der Sitzungs-ID des Prozesses (`ProcessIdToSessionId`) als
   Dezimalzahl. `Local\` ist der Namensraum der Sitzung; die ID im Namen macht die Sitzung zusätzlich sichtbar.
2. **Anlegen und Prüfen.** `CreateMutexW` legt den Mutex an oder öffnet den vorhandenen, ohne ersten Besitz und ohne Vererbung
   des Griffs. Ein neuer Mutex bekommt als Besitzer die Person und eine geschützte Liste mit genau zwei erlaubenden
   Einträgen: die Person und `SYSTEM`, je `MUTEX_ALL_ACCESS` (`0x001F0001`). Beim Öffnen eines vorhandenen Mutex übergeht das
   System diese Beschreibung. Darum prüft winsys das Objekt unter dem Namen immer, neu oder vorhanden, vor dem Warten: Der
   Besitzer muss die Person sein, sonst `Fremd`. Die Liste muss da und geschützt sein, und jeder Eintrag muss erlaubend,
   nicht geerbt und von der Person oder `SYSTEM` sein, sonst `Offen`.
3. **Squatter.** Ein Objekt unter dem Namen, das nicht der Person gehört, ist `Fremd`. Ebenso `Fremd` sind ein verweigerter
   Zugriff beim Öffnen (`ERROR_ACCESS_DENIED`, etwa ein fremder Mutex mit enger Liste) und ein Objekt anderer Art unter dem
   Namen (`ERROR_INVALID_HANDLE`, etwa ein Ereignis). In keinem dieser Fälle wird eine Liste gelesen oder geschrieben.
4. **Frist.** Gewartet wird höchstens 5 s (`WaitForSingleObject`). Danach ist das Ergebnis `Frist`, und keine Liste wird
   gelesen oder geschrieben (fail closed). Der Starter meldet diesen Fehler wie jeden Fehler der Fensterfreigabe.
5. **Abgelassener Mutex.** Endete der letzte Besitzer, ohne freizugeben, liefert das Warten `WAIT_ABANDONED`. Das zählt als
   erhalten. Die Listen werden danach wie immer gelesen, geschrieben und zurückgelesen. Einen halben Schreibvorgang einer
   Liste gibt es nicht, denn `SetUserObjectSecurity` ersetzt die Liste ganz: Die Listen bleiben ganz, und ein Eintrag des
   toten Laufs bleibt stehen, bis `fensterfreigabe_entfernen` für seine SID läuft (Review, W2). alt: „ein halber
   Schreibvorgang des früheren Besitzers fällt so beim Rücklesen auf oder wird überschrieben.“
6. **Freigabe.** Ein Wächter gibt den Mutex frei und schließt den Griff, auf jedem Weg aus der Funktion, auch bei einem
   Fehler. Er ist an den Faden gebunden, der den Mutex hält, weil nur dieser ihn freigeben kann.
7. **Wiederholung.** Die drei Versuche bei `Zurueckgelesen` bleiben, jetzt innerhalb der Sperre. Sie fangen nur noch
   Schreiber außerhalb von winsys ab.
8. **`Os(122)`.** Liefert das Lesen einer Sicherheitsbeschreibung `ERROR_INSUFFICIENT_BUFFER` (122), holt winsys sie neu, mit
   neu bestimmter Größe. Das geschieht höchstens 3 Mal insgesamt; danach bleibt `Os(122)`. Hergeleitet, nicht gemessen: Der
   Fehler entsteht, wenn ein anderer Schreiber die Liste zwischen Größe und Kopie verlängert. Die Regel gilt für jedes
   Lesen über `GetSecurityInfo` in winsys, nicht nur für Station und Desktop.
9. **AppContainer.** Gemessen am 01.12.2026 in der Windows-VM (Admin-Konto, Sitzung 0, Name
   `Local\winsys-fensterfreigabe-0`): Ein Prozess im AppContainer besetzt die Sperre der Sitzung nicht. Hält die Person
   ihren Mutex, scheitert `OpenMutexW` aus dem Container mit Fehler 5, und `CreateMutexW` aus dem Container liefert ein
   neues Objekt, nicht `ERROR_ALREADY_EXISTS`. Schließt die Person danach ihren Mutex und legt den Namen neu an, während
   der Container sein Objekt hält, bekommt sie ein neues Objekt (Fehler 0). Das Objekt des Containers liegt also in dessen
   eigenem Namensraum, nicht in `Local\` der Sitzung; `sperre::pruefen` bekommt es nie zu sehen. Microsoft schreibt dazu nur
   allgemein: „Sandboxing the application kernel objects, the AppContainer environment prevents the application from
   influencing, or being influenced by, other application processes.“ (AppContainer isolation, learn.microsoft.com, Stand
   der Seite 08.07.2025, geladen am 01.12.2026). Die Herleitung des Reviews (W1), der Container lege den Mutex mit Besitzer
   Person an und die Fensterfreigabe ende dann mit `Frist`, trifft nicht zu, weil das Anlegen im Namensraum des Containers
   landet (Entscheid des Orchestrators, 01.12.2026, nach Messung in der Windows-VM). Nicht gemessen sind der Besitzer der
   Objekte unter einem Standardkonto (unter dem Admin-Konto: Administratoren, `S-1-5-32-544`, Liste nicht geschützt;
   erwartet unter einem Standardkonto die Person, hergeleitet) und der Grund für Fehler 5 statt 2 bei `OpenMutexW`.
   Nachtrag 01.12.2026, gemessen in der Windows-VM unter dem Standardkonto (Test `vm_mutex_der_fensterfreigabe_im_container`):
   Der Besitzer des Mutex der Person ist die Person, seine Liste ist nicht geschützt. Der Container öffnet
   `Local\winsys-fensterfreigabe-0` mit Fehler 5; sein Anlegen gelingt mit `schon_da=false`, der Besitzer ist die Person.
   Offen bleibt nur der Grund für Fehler 5 statt 2.
   alt: „Hergeleitet, nicht gemessen: Ein Prozess im AppContainer sieht `Local\` der Sitzung nicht, weil seine benannten
   Objekte in einem eigenen Namensraum liegen. […] Ob ein AppContainer-Prozess den Mutex der Sitzung öffnen oder vorher
   anlegen kann, misst ein eigener VM-Block (OPEN 18). Könnte er ihn vorher anlegen, gehörte das Objekt trotzdem der
   Person: Ein Container-Token trägt die SID der Person als `TokenUser`, also kann der Container den Mutex mit Besitzer
   Person und geschützter Liste anlegen, und das besteht `sperre::pruefen`. Hält er ihn dann, ist das Ergebnis der
   Fensterfreigabe `Frist`, nicht `Fremd`; der Start scheitert fail closed. Der Container kann die Fensterfreigabe der
   Sitzung so sperren, aber nie ohne Sperre durchlaufen lassen (Review, W1).“ Davor alt: „Könnte er ihn vorher anlegen,
   hätte das Objekt nicht die Person als Besitzer. Dann wäre die Fensterfreigabe `Fremd`“.
10. **Prüfung in der VM.** `fensterfreigabe_zwei_gleichzeitige_laeufe` verlangt jetzt 0 verlorene Einträge und 0
    gescheiterte Läufe in 100 Runden. `fensterfreigabe_sperre_mit_gegenproben` prüft Besitzer und Liste des Mutex, die Frist
    (ein zweiter Nehmer und ein Lauf, während ein anderer Faden die Sperre hält), den abgelassenen Mutex und drei Squatter
    (Mutex mit enger Liste, Ereignis, Mutex mit Standardbeschreibung). Keiner dieser Fälle darf eine Liste ändern.
11. **`unsafe`.** Regel wie in Punkt 4 des vorigen Nachtrags. Vorher: 74 im Code, 20 in den Tests, zusammen 94. Nachher: 79
    im Code, 24 in den Tests, zusammen 103. Neu im Code: `ReleaseMutex` im Wächter, `ProcessIdToSessionId`,
    `CreateMutexW`, `GetLastError` danach, `WaitForSingleObject`. Neu in den Tests: `CreateMutexW` und `GetLastError` der
    Squatter, `CreateEventW`, das Schließen des Griffs eines absichtlich abgelassenen Mutex. Jeder neue Block hat einen
    `SAFETY`-Kommentar mit einem Zitat aus der Doku von Microsoft. Der unabhängige Review steht aus.
12. **Test der Platzhalteradresse.** Der Halter-Prozess von `tcp_hoerer_gegen_zweiten_prozess` meldet seinen Port über eine
    Datei im eigenen Testordner, nicht über stdout, und endet ohne Verbindung mit 5, nicht mit 3 (3 ist der Erfolg des
    anderen Helfers). Die Proben nach und vor unserem Hörer werden nur gemessen und ausgegeben; der Test verlangt, dass jede
    der sechs Proben gemessen hat. Die Forderung aus Punkt 2 des vorigen Nachtrags, dass ein zweiter Prozess nach unserem
    Hörer die Platzhalteradresse nicht binden kann, ruht bis zu dieser Messung (Entscheid des Orchestrators, 01.12.2026;
    OPEN 18).

## Nachtrag 01.12.2026: Eigene Einträge mit einem Leser (`winsys`)

Herkunft: Entscheid des Orchestrators, 01.12.2026, Halter-Vertrag OPEN 30 (Lese-ACE der Modellliste je Konto). Gebaut in
`rust/crates/winsys/src/leser.rs` (reine Teile) und im Teil von `winsys` für Windows; der Halter nutzt die Funktionen für
`modellwahl\<SID>\` (Halter-Vertrag, Abschnitt 2.2a, „Rechte der Modellliste“).

1. **Anlegen.** `winsys::eigen_anlegen_mit_leser(pfad, art, leser)` legt eine Datei oder einen Ordner neu an, nie über einen
   vorhandenen Eintrag. Der Besitzer ist die eigene SID. Die Liste ist geschützt und hat genau diese Einträge: beim Ordner
   `(A;OICI;FA;;;eigen)(A;;0x1200a9;;;leser)(A;OIIO;FR;;;leser)`, bei der Datei `(A;;FA;;;eigen)(A;;FR;;;leser)`. Der Leser bekommt am
   Ordner Auflisten, Durchqueren, Attribute, Lesen der Liste und `SYNCHRONIZE` und vererbt nur an Dateien Lesen. Die Beschreibung geht
   dem Anlegen selbst mit. Danach wird die Liste am Griff zurückgelesen; weicht sie Byte für Byte ab, wird der Eintrag über den Griff
   entfernt, und es folgt `Zurueckgelesen`. Ist `leser` die eigene SID, folgt `Form`, bevor etwas angelegt wird.
2. **Öffnen.** `winsys::eigen_oeffnen_mit_leser(pfad, art, mit_inhalt, leser)` öffnet ohne Reparse-Punkt und verlangt dieselbe Liste
   genau; sonst folgt `Offen` (bei fremdem Besitzer `Fremd`).
3. **Urteil der Leser.** `winsys::leser_urteil(bytes, besitzer, leser, art)` ist rein und urteilt über eine gelesene Beschreibung nach
   Halter-Vertrag 2.2a, „Rechte der Modellliste“: Besitzer ist die Dienst-SID, die Liste ist geschützt, kein Eintrag ist vererbt, und
   der Leser hat kein Recht zu schreiben, anzulegen, zu löschen, die Liste oder den Besitzer zu ändern, auch nicht nur vererbt.
4. **Grenze: Weg zur Liste.** Die Person erreicht `modellwahl\<SID>\` nur über den vollen Pfad durch `modellwahl\` und `halter\`, die
   ihr kein Recht geben. Das hängt an `SeChangeNotifyPrivilege` („Bypass traverse checking“, Vorgabe für Everyone). Fehlt das Recht
   auf einer Maschine, liest die Person ihre Liste nicht; das ist fail closed, kein Leck.
5. **`unsafe`.** Zwei neue Stellen, beide in `rust/crates/winsys/src/sys/windows.rs`: `CreateFileW` mit `CREATE_NEW` und
   `CreateDirectoryW`, je mit der Beschreibung.
6. **Außentest.** VM-Block: die Tests `tests_leser` im Teil von `winsys` für Windows, dazu ein Lese- und Schreibversuch der Person
   und ein Leseversuch einer zweiten Person.
7. **Ordner mit Unterordnern des Lesers (Entscheid des Orchestrators, 10.12.2026, K3 für `konfig` von pi; Vertrag `start`,
   „pi unter Windows“).** `winsys::eigen_anlegen_mit_unterordnern(pfad, leser)` legt einen Ordner neu an wie Punkt 1, mit der
   geschützten Liste `(A;OICI;FA;;;eigen)(A;;0x1200ad;;;leser)(A;OIIO;FR;;;leser)(A;CIIO;0x1301bf;;;leser)` in dieser Reihenfolge:
   Der Leser bekommt am Ordner dazu `FILE_ADD_SUBDIRECTORY` und vererbt an Ordner „Ändern“ (`FILE_GENERIC_READ`,
   `FILE_GENERIC_WRITE`, `FILE_GENERIC_EXECUTE`, `DELETE`; kein `FILE_DELETE_CHILD`, kein `WRITE_DAC`, kein `WRITE_OWNER`), an
   Dateien nur Lesen. So legt er einen Ordner an und entfernt ihn wieder; eine Datei legt er im Ordner selbst nicht an, und einen
   Eintrag, den die eigene SID mit eigener geschützter Liste darin anlegt, ändert, löscht oder benennt er nicht um. Zurückgelesen
   und geprüft wie in Punkt 1 (`leser::genau_mit_unterordnern`); die Funktion aus Punkt 1 bleibt unverändert. Gemessen in der VM
   mit pi 1.7.0 (10.12.2026): pi legt `<datei>.lock` an und entfernt ihn; ohne den vererbten Eintrag scheitert das
   Entfernen (`EPERM`). Tests: `leser::tests::form_mit_unterordnern`, VM `mit_unterordnern_anlegen` (ein darin angelegter Ordner
   erbt „Ändern“ für den Leser).
8. **Löschen eines Baums der Person mit fremden Einträgen (Befund des Gegenlesens vom 10.12.2026; Vertrag `start`, „Räumen“).**
   `winsys::besessen_loeschen(pfad)` löscht einen Ordner mit allem darunter wie `winsys::eigen_loeschen`, prüft den Ordner selbst
   aber schwächer: Besitzer die eigene SID, eine geschützte Liste ohne geerbte Einträge und ein erlaubender Eintrag der eigenen
   SID mit Vollzugriff für den Ordner selbst (`liste::besessen_pruefen`). Andere erlaubende Einträge dürfen stehen; der
   Sitzungsordner trägt nach den Freigaben den Eintrag der Fähigkeit, `konfig` die des Containers, und `eigen_loeschen` lehnt
   beide ab. In beiden Funktionen wird jeder Eintrag darunter relativ zum Griff seines gehaltenen Elternordners geöffnet
   (`NtOpenFile` mit `RootDirectory` und `FILE_OPEN_REPARSE_POINT`, nie über einen Pfad; alt: „über den vollen Pfad“) und über
   seinen Griff gelöscht (`FileDispositionInfoEx`). Wird ein gehaltener Ordner nach dem Lesen seiner Namen zur Junction, folgt das
   Löschen ihr nicht. Tests: `liste::tests::besessen_pruefen_faelle`, VM `vm_leeren_folgt_keiner_junction_im_wettlauf` (nur im
   VM-Klon, gegen einen Attrappen-Ordner mit Markerdatei; Gegenprobe mit dem Öffnen über den Pfad: die Markerdatei ist weg).
9. **Das Gespräch einer Sitzung: verschieben und freigeben (Nachtrag 15.12.2026; Vertrag `start`, „Fortsetzen unter Windows“).**
   `winsys::eigen_verschieben(quelle, ziel)` verschiebt einen eigenen Ordner (geprüft wie `eigen_oeffnen`, nicht umgelenkt) auf demselben
   Datenträger nach `ziel`, nie über einen Eintrag. Den Ordner des Ziels prüft es wie Punkt 8 und hält ihn; der neue Name ist
   relativ zu seinem Griff (`NtSetInformationFile` wie in `eigen_umbenennen`). `winsys::eigen_baum_freigeben(pfad, schreiber)` schreibt
   die Liste des Ordners und jedes Eintrags darunter: mit `schreiber` (nur eine AppContainer-SID) am Ordner die Form von
   `eigen_anlegen_mit_schreiber`, darunter `(A;;FA;;;eigen)(A;;0x1301bf;;;leser)`, an Ordnern je mit `OICI`; ohne `schreiber` überall nur die
   eigene SID. Jede Liste wird am Griff des Eintrags gesetzt (`SetKernelObjectSecurity`) und zurückgelesen; das System vererbt dabei nichts,
   also trägt keine Junction einen Eintrag aus dem Baum hinaus. Jeder Eintrag wird wie in Punkt 8 relativ zum Griff seines Ordners
   geöffnet. Vor der ersten Änderung prüft ein ganzer Durchgang den Baum: Ein Reparse-Punkt, ein fremder Besitzer und eine Datei mit
   zweitem Namen beenden den Aufruf. Beide Funktionen nutzen die vorhandenen `unsafe`-Aufrufe, kein neuer kommt dazu. Tests:
   `leser::tests::lists_of_a_tree`; VM `vm_gespraech_rechte_hin_und_zurueck`, `vm_gespraech_verweis_haelt_alles_an`.

## Nachtrag 01.12.2026: Öffentliche Bausteine für Schritt 5 und 6 in winsys

Entscheid des Orchestrators, 01.12.2026: Der Ablauf von „Lauf starten“ unter Windows braucht bis Schritt 6b fünf öffentliche
Funktionen von `winsys`, die es bisher nicht oder nur innerhalb der Crate gab. Dieser Nachtrag legt sie fest.

1. **`pfad_gleich_ordinal(a, b) -> bool`.** Vergleicht zwei Pfade mit `CompareStringOrdinal` und `bIgnoreCase` TRUE, also nach
   der Großbuchstabentabelle des Systems. Es ist derselbe Vergleich wie in `nicht_umgelenkt`. Scheitert der Aufruf, ist das
   Ergebnis „ungleich“. Außerhalb von Windows ist das Ergebnis immer `false` (fail closed). Nur dieser Vergleich entscheidet ein
   Annehmen, etwa „echt unter einer Projektwurzel“ in Schritt 6b. Ablehnungen (Stufen 10 und 11 der Einschlussdatei, die
   Datenordner der Werkbank) bleiben bei `winpfad::pfad_gleich`. Dieser Vergleich ist weiter und lehnt darum mehr ab; er
   entscheidet nie ein Annehmen.
2. **`ordner_oeffnen(pfad) -> Result<File, Fehler>`.** Öffnet einen Ordner und folgt dabei Links, damit der kanonische Pfad des
   Griffs sie zeigt. Die Funktion prüft nur die Pfadform und dass der Eintrag ein Ordner ist. Sie prüft nicht, ob der Pfad
   umgelenkt ist: Ein Link, eine Junction, ein Mount-Punkt oder ein kurzer 8.3-Name auf dem Weg besteht hier. Der Aufrufer
   prüft `nicht_umgelenkt` am zurückgegebenen Griff, bevor er dem Ordner traut. Der Griff liest Attribute und die
   Sicherheitsbeschreibung, verlangt `FILE_TRAVERSE` und teilt das Löschen nicht. Solange er gehalten wird, kann der Ordner weder
   umbenannt noch gelöscht werden (Nachtrag 02.12.2026 „Gehaltene Ordner verlangen `FILE_TRAVERSE`“). alt: „Der Griff liest nur
   Attribute und die Sicherheitsbeschreibung und teilt das Löschen nicht. Solange er gehalten wird, kann der Ordner weder umbenannt
   noch gelöscht werden.“ Der Öffnungsteil ist derselbe wie in `nicht_umgelenkt_oeffnen`; nur die Umlenkprüfung fehlt.
3. **Bekannte Ordner.** `profilordner` (`FOLDERID_Profile`), `windows_ordner` (`FOLDERID_Windows`) und `programme_ordner`
   (`FOLDERID_ProgramFiles`) liefern den Ordner so, wie das System ihn nennt, nie aus der Umgebung. Der Pfad muss die Form von
   `windows_pfad` haben, sonst `Form`. Außerhalb von Windows ist das Ergebnis `System`. Diese drei Ordner, `programmdaten` und
   `lokale_appdaten` gehen über einen gemeinsamen Helfer. Er ist die einzige Stelle mit `SHGetKnownFolderPath` und
   `CoTaskMemFree`. Den Puffer gibt er genau einmal frei, auch wenn der Aufruf scheitert. Verhalten und Signatur von
   `programmdaten` und `lokale_appdaten` bleiben gleich. Fortschreibung 02.12.2026 (Entscheid des Orchestrators, 02.12.2026,
   Nachtrag „Ort ohne Umgebung“ unten): `programmdaten` liest den rohen Registrywert, `windows_ordner` kommt aus
   `GetSystemWindowsDirectoryW`, `lokale_appdaten` ist `<profilordner>\AppData\Local`; über den Helfer gehen nur noch
   `profilordner`, `programme_ordner` und die Messung `programmdaten_shell`. alt: „Diese drei Ordner, `programmdaten` und
   `lokale_appdaten` gehen über einen gemeinsamen Helfer“, `windows_ordner` aus `FOLDERID_Windows`.
4. **`unsafe`.** Der Helfer hat zwei Blöcke: den Aufruf und das Lesen mit Freigabe des Puffers. Vorher standen je zwei Blöcke in
   `programmdaten` und `lokale_appdaten`. In `src/sys/windows.rs` sinkt die Zahl der Blöcke von 123 auf 121.
5. **Prüfung in der VM.** `bekannte_ordner_gleich_der_umgebung` verlangt, dass die fünf Ordner gleich `%USERPROFILE%`,
   `%SystemRoot%`, `%ProgramFiles%`, `%ProgramData%` und `%LOCALAPPDATA%` der Umgebung des Tests sind, verglichen mit
   `pfad_gleich_ordinal`. `pfad_gleich_ordinal_mit_gegenproben` verlangt `k` gleich `K` und `ß` ungleich `SS`. Das Paar `k` und
   KELVIN SIGN (U+212A) misst der Test nur und schreibt es aus. `ordner_oeffnen_folgt_links_ohne_umlenkpruefung` verlangt, dass
   eine Junction geöffnet wird und erst `nicht_umgelenkt` am Griff sie ablehnt.

## Sicherheitszusagen (Eigenschaften)

Jede Eigenschaft hat einen Außentest `vm-w<n>-fall` und eine Gegenprobe `vm-w<n>-gegenprobe`. Die Gegenprobe baut die
Schwäche absichtlich ein und muss rot werden; so zeigt sie, dass die genannte Maßnahme die Grenze trägt.

| | Eigenschaft | Stand |
|---|---|---|
| W1 | Der Agent erreicht Halter und Such-Prozess nur über ihren Kanal. Er öffnet die Halter-Pipe nicht und öffnet weder Halter, Such-Prozess noch Starter als Prozess | Halter-Pipe gemessen; OpenProcess nicht gemessen |
| W2 | Der Agent erreicht nur die Suche seiner eigenen Sitzung, auch neben einem zweiten Lauf derselben SID | Pipe mit Paket-SID gemessen (Nachtrag 21.12.2026, Punkt 3); zwei Läufe derselben SID gegeneinander nicht gemessen |
| W3 | Der Agent liest keine Daten der Person außerhalb der Freigaben: weder Profil noch Ordner anderer Projekte; die Werkbank legt nichts in DPAPI-CurrentUser | gemessen (Fragen 2, 5, 6); DPAPI-CurrentUser selbst entschlüsselt im Container (gemessen), darum die Regel A116; PowerShell 5.1 mit `(RA,S)` auf der Elternkette gemessen (Nachtrag 21.12.2026, Punkt 1) |
| W4 | Der Agent hat kein Netz außer den Sitzungsports seines Laufs auf `127.0.0.1` und `[::1]` (auch v4-gemappt): kein anderer Hörer auf dem Loopback des Rechners, ausdrücklich nicht die Browser-Brücke, kein LAN, kein Internet. Verweis auf OPEN 15: Bis N1 gebaut und gemessen ist, gilt die Sperre unverändert; danach nur in der Form von OPEN 15, mit Prüfung beider Enden. Mit N1 ist die Sperre gebaut; die Form von OPEN 15 bleibt offen, weil die Prüfung beider Enden mit Filterbedingungen nicht ausdrückbar ist | Sperre und ein erlaubter Port gemessen (Fragen 7, IPv6); LAN und Internet gemessen (Nachtrag 21.12.2026, Punkt 2); Browser-Brücke und Namensauflösung nicht gemessen |
| W5 | Stirbt der Plattformdienst, endet der Job, oder der Agent erreicht nichts; nie Ausnahme ohne Sperre | gemessen (Fragen 9, 10a) |
| W6 | Kein Prozess des Laufs verlässt den Job; nach dem Jobende lebt keiner und keine Erlaubnis der SID | gemessen (Fragen 2, 5) |
| W7 | Nach einem Windows-Neustart stehen Sperre und Ausnahme, die Erlaubnis nicht; ein Prozess der SID erreicht nichts bis zum nächsten Lauf | gemessen (Frage 10b2) |
| W8 | Im Betrieb hat keiner Adminrechte: Dienst unter `NT SERVICE` mit fünf ACEs; Agent und Person ändern keine Filter und keine Ausnahme | gemessen (A122, Frage 10a) |
| W9 | Der Helfer setzt und entfernt nur auf `SETZE` und `ENTFERNE` des Dienstes und nur für SIDs mit Sperre | Gegenversuche gemessen (Frage 11); `ohne_sperre` nicht gemessen |
| W10 | Zwei Läufe derselben SID trennen Modellweg und Ausgang: Der Schein des einen Laufs wirkt nicht aus dem anderen, und ein Peer aus dem Job des anderen Laufs wird abgelehnt | Modellweg gemessen (Frage 11, je mindestens 42 von 42); Ausgang nicht gemessen. Seit dem Fund F1 (01.12.2026) offen bis zur Capability je Lauf; mit ihr gemessen 01.12.2026: Lauf 2 öffnet Faden und Kind von Lauf 1 nicht (Fehler 5), `peer` nennt für den zweiten Lauf dessen Sitzung |
| W11 | Zwei Personen mit gleichem Pfad haben verschiedene SIDs und sehen ihre Ordner gegenseitig nicht | nicht gemessen (Herleitung des Namens) |
| W12 | Ein Projekt mit lebendem Lauf wird nicht gelöscht; fällt der Helfer aus, bleibt die Sperre; Löschen ist wiederholbar | gemessen (Frage 11); Wiederholung nicht gemessen |
| W13 | Das Shell-Werkzeug ist PowerShell im Container; seine Kinder halten W1, W3, W4 und W6; Git Bash ist nicht erreichbar | PowerShell gemessen (Frage 5); bash-Aufruf mit vollem Pfad gemessen: Start scheitert mit `0xC0000142` (Nachtrag 21.12.2026, Punkt 6) |
| W14 | Freigegeben werden nur Sitzungsports dieses Laufs: Fordert der Starter einen Port, den kein eigener Weiterleiter hält (etwa die Browser-Brücke), lehnt der Dienst ab, und kein Filter ändert sich. Der Sitzungsport einer Sitzung mit anderer SID ist gesperrt. Grenze (Nachtrag 01.12.2026, W3): Ein Prozess der Person außerhalb des Containers kann mit einem gefälschten Bürgen Sitzungsports freigeben lassen; den Datenfluss schützen dann Schein und `peer` | Gegenproben „anderes Konto“ und „kein Kind“ gemessen (30.11.2026); gefälschter Bürge gemessen (01.12.2026): Ports frei, `peer` nennt die eigene Sitzung, kein Byte zum Hörer |
| W15 | Kein Abbild mit Geheimnis: Kein Programm der Werkbank, das ein Geheimnis hält (`wb-dienst`, `wb-bruecke`, `modellweg`; alt: nur `wb-dienst`, `wb-bruecke`), hinterlässt unter Windows ein Abbild oder einen Bericht, der das Geheimnis enthält (Nachtrag 01.12.2026). Grenze: Ein Administrator kann den Schlüssel ändern; das liegt über der Person | gemessen für die Vorgabe und den Schlüssel je Programm (Kanarienwert, `wb-dienst`, 01.12.2026); Startprüfung des Schlüssels unter einem Standardkonto gemessen (01.12.2026: ohne Schlüssel Exit 5, mit Schlüssel bestanden); alt: „Startprüfung des Schlüssels nicht gemessen“ |
| W16 | Der Agent erreicht auf dem Loopback nur die Sitzungsports seines eigenen Laufs. Ein Hörer eines anderen AppContainers, ein Hörer der Person außerhalb jedes Containers und ein Hörer eines Dienstes unter `SYSTEM` bleiben gesperrt, auf `127.0.0.1` wie auf `[::1]` (Nachtrag 04.12.2026 „Netzgrenze je AppContainer-SID“) | nicht gemessen |
| W17 | Nach `wb-plattform --entfernen` bestehen kein eigener Provider, kein eigener Sublayer und kein eigener Filter mehr, und jedes fremde Objekt der Engine steht unverändert (Nachtrag 04.12.2026 „Netzgrenze je AppContainer-SID“) | nicht gemessen |

Jeder Außentest, der Claude Code startet, legt einen ssh-Stummel vorn in den `PATH` und leert `SSH_AUTH_SOCK`
(Anforderungsliste, Testaufbau vom 18.11.2026). Jeder VM-Lauf folgt den Regeln der geteilten VM (eigener Schnappschuss,
Rückkehr, nur `frisch-installiert` bleibt).

## Prüfbarkeit der Fälle

`pruefen.py` prüft heute: Paarung, Pflichtfelder je Form, Größe und JSON-Lesen, das Schema gegen jeden Fall der Formen
`konfig` und `steuer` (gültige nimmt es an, Stufen der Schemacodes lehnt es ab, spätere Stufen nimmt es an), die
Helferzeilen gegen eine Referenz der Stufen 2 bis 5 und je Eigenschaft W1 bis W17 genau einen Fall und eine Gegenprobe. Erst mit dem
Bau prüfbar sind die Stufen 10 bis 13 der Einschlussdatei, 9 bis 18 der Steuer-Pipe, die Stufen 1 und 6 des Helfers, die
Reihenfolge der Stufen, alle `aufruf`-Fälle und alle `vm`-Fälle.

**Stand des Baus (30.11.2026).** Die Stufen 1 bis 9 der Einschlussdatei sind gebaut: der Leser
`rust/crates/einschluss/src/konfig_windows.rs:120` (`lesen`, rein, ohne Dateisystem, auf jedem System gebaut) und die Regel für
Windows-Pfade `rust/crates/winpfad/src/lib.rs:21` (`ist_windows_pfad`; Nachtrag 30.11.2026 „eine Stelle der Pfadregel“, alt:
`windows_pfad.rs` im Modul `konfig_windows` von `einschluss`, Zeile 21, seit dem Nachtrag entfernt). Stufe 8, `arbeitsordner` der Startdatei unter Windows
(`rust/crates/start/src/lesen.rs:88`) und winsys nutzen diese eine Funktion. Jeder Fall der Form `konfig` mit
einem Code der Stufen 1 bis 9 oder mit `gueltig` läuft dagegen (`rust/crates/einschluss/tests/konfig_windows.rs`). Die Stufen 10
bis 13 sind offen bis zum Bau des Crates `winsys`: Bis dahin lehnt `dateisystem_pruefen`
(`rust/crates/einschluss/src/konfig_windows.rs:211`) jede Datei ab (fail closed), und der Test zählt die Fälle mit diesen Codes
getrennt. alt: „Erst mit dem Bau prüfbar sind die Stufen 10 bis 13 der Einschlussdatei, …“ gilt unverändert für die Stufen 10 bis 13.

```sh
python3 -I rust/spec/windows-einschluss/bau-faelle.py            # Schema und Fälle neu erzeugen
<python mit jsonschema> -I rust/spec/windows-einschluss/pruefen.py  # Exit 0 bei 0 Fehlern; ohne jsonschema Exit 2 (bewusst ohne Schema: --ohne-schema)
```

## Abstimmung mit anderen Bauteilen

| Bauteil | liest oder liefert | Annahme dieses Vertrags |
|---|---|---|
| Vertrag 1 | `arbeitsordner` als Windows-Pfad unter Windows; Schritte 6 bis 8 | Nachtrag zu Vertrag 1, OPEN 5 dort; Codes und stderr-Zeile bleiben |
| Vertrag 4 | Such-Prozess mit `--socket <pipe>` und `--paket-sid`; `such-mcp --socket <pipe>` im Container; Peer-Prüfung über `peer` | Vertrag 4 übernimmt Named Pipe, DACL und Peer-Prüfung |
| Kern, Träger | ConPTY des Kern-Dienstes; Browser-Brücke auf dem Loopback des Rechners | die Browser-Brücke ist nie ein Sitzungsport; sie bleibt hinter der Sperre der SID (W4, W14). Ihr Token ist eine zweite Linie, nicht die Grenze |
| Modellweg, Vertrag `rust/spec/modellweg/` | Modellweg je Sitzung; unter Windows hört der Modellweg selbst auf seinem Sitzungsport, mit eigenem Job (Nachtrag 01.12.2026 „`peer`“; alt: „unter Windows ein Weiterleiter auf einem Sitzungsport“) | Modellweg und Ausgang prüfen unter Windows je Verbindung `peer` mit `tcp` (500 ms Frist, bei Ausbleiben ablehnen; gemessen, Frage 8). Die Anbieterangabe des Harness nennt unter Windows den Sitzungsport statt `127.0.0.1:11434`. Der Weiterleiter meldet `{"bereit":true,"port":<n>}` |
| Stelle | Projektliste für die Erkennung von Waisen | später; dieser Vertrag braucht sie nicht |
| Anforderungen | Außentests W1 bis W17 als Fälle zu A03, A115 bis A117, A120 bis A123 | W2, W11 und die Teile „nicht gemessen“ als neue Außentests |

## Nachtrag 01.12.2026: Funde der Prüfrunde (dienst, bruecke)

Anlass: eine Sicherheitsprüfung der Verträge und des Baus unter Windows. Das Gegenstück im Vertrag `dienst` ist Abschnitt 21f.

1. **Schritt 8a: Der AppContainer hat keine Rechte auf den Agenten.** Die Sicherheitsbeschreibung des Agenten erlaubt der Person
   und `SYSTEM` alles und der Dienst-SID `0x1101`; die AppContainer-SID steht nicht darin. alt (Vertrag `dienst`, 21a Punkt 8):
   „erlaubt der Person, `SYSTEM` und dem AppContainer alles“. Grund: Zwei Läufe desselben Projekts teilen die SID (Frage 11).
   Ein Eintrag für sie gäbe dem Agenten des zweiten Laufs den Agenten des ersten mit allen Rechten, gegen W10. Ein Token im
   Container trägt die Nutzer-SID, muss aber zusätzlich über seine Paket-SID oder eine Capability zugelassen sein; die
   Beschreibung nennt keine davon.
   Gemessen 01.12.2026 (Windows-VM, Standardkonto, zwei Läufe desselben Projekts): Mit dieser Beschreibung sieht der Agent von
   Lauf 2 den Agenten von Lauf 1 nicht in der Prozessliste. Gegenprobe mit `GA` für die AppContainer-SID: Er sieht ihn und
   öffnet ihn mit jeder der acht Masken, darunter `PROCESS_ALL_ACCESS`, `PROCESS_VM_READ` und `WRITE_DAC`.
   Gemessen 01.12.2026 über die pid (VM-Test `vm_w1_lauf2_oeffnet_lauf1_nicht`, die pid des ersten Agenten aus einer Datei): Der
   Agent von Lauf 2 öffnet den Agenten von Lauf 1 mit keiner der acht Masken (je Fehler 5); die Person öffnet ihn. Gegenprobe
   `sddl_mit_container`: alle acht Masken öffnen.
   **Grenze (Fund F1 des Reviews, 01.12.2026).** Das gilt nur für das Prozessobjekt des Agenten. Fäden des Agenten sowie Kinder
   und Enkel tragen aus der Vorgabe-Zugriffsliste des Tokens `GA` für die AppContainer-SID (gemessen in der Liste). Zwei Läufe
   desselben Projekts sind dort nicht getrennt; hergeleitet öffnet der Agent von Lauf 2 Faden und Kind von Lauf 1 mit allen
   Rechten. W10 gilt bis zum Bau der Capability je Lauf als offen (Nachtrag „Capability je Lauf“). VM-Test
   `vm_f1_lauf2_oeffnet_faden_und_kind_von_lauf1` (Vertrag `dienst`, 21f Punkt 1).
2. **Meldeweg von `wb-dienst` (Vertrag `dienst`, 21a Punkt 5 und 21f Punkt 2).** Der Dienst nimmt eine Meldung nur von einem
   laufenden Prozess des Aufräum-Jobs an, dessen Griff er seit dem Lesen der Ankunftsnachricht hält und dessen Startzeit gleich
   ist; das Ende entfernt ihn. alt: „seit der Ankunft“ (Fund F8 des Reviews, 01.12.2026). **Verbot:** Kein Eintrag für die AppContainer-SID auf dem Sitzungsordner oder auf `meldung.sock`, solange der Meldeweg
   die Gegenseite nur über pid, Job und Zugriffsliste prüft. Der Agent liegt im Job der Sitzung; mit einem solchen Eintrag
   erreichte er den Meldeweg und könnte den Code der Sitzung bestimmen.
2a. **Token des Agenten in seiner eigenen Reichweite (Befund H2), gemessen 01.12.2026.** Die Zugriffsliste des Agenten-Tokens gibt
   der AppContainer-SID alle Token-Rechte (`CCDCLCSWRPWPDTLOCRSDRCWDWO`, darunter `WRITE_DAC`, `WRITE_OWNER`,
   `TOKEN_ADJUST_DEFAULT`) und der Dienst-SID `TOKEN_QUERY`. Der Agent öffnet sein Token mit `WRITE_DAC` und `WRITE_OWNER` und
   schreibt die Liste zurück. Er kann also den Eintrag `TOKEN_QUERY` des Dienstes und den Eintrag der Vorgabe (Punkt 4)
   entfernen. Dann liest `peer` das Token nicht und antwortet `dienst.peer_unbekannt` (fail closed); der Agent sperrt sich
   damit nur selbst aus. Gemessen 01.12.2026 (VM-Test `vm_h2_token_des_agenten`, Prüfbau-Schalter `token_eng`): Verengt der
   Starter den Eintrag der AppContainer-SID im Token auf `TOKEN_QUERY | TOKEN_QUERY_SOURCE | READ_CONTROL` (`0x20018`), öffnet
   der Agent sein Token weder mit `WRITE_DAC` noch mit `WRITE_OWNER` noch mit `TOKEN_ADJUST_DEFAULT` (je Fehler 5) und kann den
   Eintrag der Vorgabe nicht entfernen. Ohne die Verengung entfernt er ihn; ein Kind danach hat keinen Eintrag für die
   Dienst-SID. Entscheid des Orchestrators, 01.12.2026: Die Verengung ist Pflicht im ausgelieferten Starter (Vertrag `dienst`,
   21f Punkt 4): Der Starter liest die Liste zurück und endet sonst mit 69. Gegenprobe `ohne_token_eng`. Nicht gemessen: copilot
   mit der Verengung (nächster VM-Block mit copilot) und der Weg des ausgelieferten Starters mit der Pflicht.
3. **Kernabbild unter Windows (Entscheid des Orchestrators E5; Zusage W15).** `wb-dienst` und `wb-bruecke` schließen sich beim
   Start über `WerAddExcludedApplication(<Dateiname>, FALSE)` aus Windows Error Reporting aus, im Schlüssel der Person und ohne
   Administrator. Scheitert das, endet der Start mit Exitcode 5 (Vertrag `dienst`, Abschnitt 16 Punkt 10; Vertrag `bruecke`,
   Abschnitt 17 Punkt 15). Das Paket (MSI) setzt den Schlüssel `LocalDumps\<Programm>` mit `DumpCount` 0; jedes Programm
   prüft ihn beim Start lesend und endet sonst mit 5 (Entscheid des Orchestrators, 01.12.2026). Fall: `vm-w15-fall`,
   Gegenprobe: `vm-w15-gegenprobe`.
   Eine Fassung (Nachtrag 02.12.2026): Der ausgelieferte Bau von `wb-dienst` und `wb-bruecke` ruft genau
   `winsys::kernabbild_abschirmen`, denselben Schritt wie `modellweg.exe`; Codes, Zeilen, Exitcode 5 und die Stelle vor dem ersten
   Geheimnis bleiben. Nur die Schalter des Prüfbaus von `wb-dienst` rufen die Teile einzeln (`winsys::wer_ausschliessen`,
   `winsys::localdumps_lesen`, `winsys::dumpcount_urteil`). alt: „`wb-dienst` und `wb-bruecke` haben je eine eigene Fassung in
   `src/sys/windows.rs` (gleiches Urteil: `RegGetValueW`, `RRF_RT_ANY`, 16 Byte, fehlt vor Typ vor Wert).“
   Gemessen 01.12.2026 (Windows-VM, Standardkonto, `LocalDumps` mit `DumpType` 2 in `HKLM`): Mit gesetztem Ausschluss
   (`wb-dienst.exe=1` im Schlüssel der Person) entstand beim Absturz des Prüfbaus ein volles Abbild (136660086 Byte) unter
   `CrashDumps`. Der Ausschluss allein hält W15 also nicht.
   Gemessen 01.12.2026 mit Kanarienwert (32 Byte auf dem Heap, Absturz mit 0xc0000005): Die Vorgabe ohne `LocalDumps` hinterließ
   kein Abbild; der Bericht in `ReportQueue` entstand nur ohne Ausschluss und enthielt den Kanarienwert nicht. Der Schlüssel je
   Programm mit `DumpCount` 0 verhinderte das Abbild auch bei globalem `DumpType` 2; das volle Abbild der Kontrolle enthielt den
   Kanarienwert. `WerRegisterExcludedMemoryBlock` wirkte nicht auf `LocalDumps` und wird nicht gebaut. Grenze: Ein Administrator
   kann den Schlüssel ändern; das liegt über der Person.
   `modellweg.exe` erledigt (Entscheid des Orchestrators, 01.12.2026, E5): Schritt 1 seines Starts ist der Kernabbild-Schritt
   `winsys::kernabbild_abschirmen` mit denselben Codes (`kernabbild.wer_ausschluss`, `kernabbild.localdumps_fehlt`,
   `kernabbild.localdumps_typ`, `kernabbild.localdumps_wert`) und endet sonst mit 5 `mw.kernabbild` (Vertrag `modellweg`,
   Abschnitt 17a.2). Gebaut, in der VM noch nicht gemessen (Vertrag `modellweg`, OPEN 44). Offen: `wb-halter` braucht dieselbe
   Regel; das Paket setzt die Schlüssel noch nicht. alt: „Offen: Die Programme `modellweg.exe` und `wb-halter` brauchen dieselbe
   Regel; das Paket setzt die Schlüssel noch nicht.“
4. **Vorgabe-Zugriffsliste des Agenten-Tokens (Entscheid des Orchestrators, 01.12.2026; Vertrag `dienst`, 21a Punkt 8).** In
   Schritt 8a setzt der Starter vor `lauf_start` die Vorgabe-Zugriffsliste des Agenten-Tokens auf die bisherige Vorgabe plus
   genau einen Eintrag `0x1000` für die Dienst-SID, liest sie zurück und endet sonst mit 69. Damit öffnet `peer` Kinder und
   Enkel des Agenten. Bedingungen: genau `0x1000`, nie `GENERIC_*`, nie ein Speicherrecht auf Prozessen, auf Fäden nie mehr als
   `0x1000`. Gemessen 01.12.2026 (VM-Test `vm_p8_vorgabe_fuer_kind_und_enkel`): Prozess und Faden von Kind und Enkel tragen
   `(A;;0x1000;;;<Dienst-SID>)`. Das Token von Kind und Enkel trägt für die Dienst-SID einen Eintrag mit Maske 0: `0x1000` ist
   auf Token unbelegt, der Dienst öffnet ein Kindtoken also nicht mit `TOKEN_QUERY`. Dasselbe gilt für eine neue Datei in einem
   Ordner ohne vererbbare Einträge. Ein Kind mit eigener Beschreibung trägt keinen Eintrag für den Dienst; Section, Event und
   Mutex haben keine Liste. Gegenprobe ohne Vorgabe: Kind und Enkel tragen keinen Eintrag für die Dienst-SID. Offen: Braucht
   der Meldeweg das Token eines Kindes, ist das ein neuer Entscheid; die Maske bleibt genau `0x1000`.

## Nachtrag 01.12.2026: Sperre der Datenordner der Werkbank

Entscheid des Orchestrators, 01.12.2026 (aus Vertrag `anmelden`, OPEN 12 e). Anlass: Unter `%LOCALAPPDATA%\agent-workbench` liegt das
Wegwerf-Heim von `werkbank-anmelden`, während der Anmeldung mit dem Token im Klartext. Unter `%ProgramData%\agent-workbench` liegt
die Ablage des Halters. Wäre einer dieser Ordner oder ein Ordner darunter ein Arbeitsordner, bekäme der Agent dort die Rechte des
Arbeitsordners.

1. **Regel (Schritt 6b).** „Lauf starten“ lehnt einen Arbeitsordner ab, dessen Endpfad gleich einem Datenordner der Werkbank ist,
   darunter oder darüber liegt. Datenordner sind `<LocalAppData>\agent-workbench` und `<ProgramData>\agent-workbench`.
   „Darüber“ kam als zweiter Entscheid des Orchestrators am selben Tag dazu. Grund: Ein Arbeitsordner über einem Datenordner gibt
   dem Agenten `FILE_DELETE_CHILD` am Elternordner. Damit könnte er `agent-workbench` umbenennen oder einen eigenen Ordner dieses
   Namens anlegen, gleich welche Liste der Datenordner trägt; `werkbank-anmelden` prüft den Ordner beim Anlegen nur auf „nicht
   umgelenkt“. Eine geschützte Liste der Datenordner ist darum keine Zusage. alt: „gleich einem Datenordner der Werkbank ist oder
   darunter liegt“.
2. **Wurzeln.** `<LocalAppData>` ist `<Profilordner>\AppData\Local` mit dem Profilordner aus
   `SHGetKnownFolderPath(FOLDERID_Profile)` für die Person, `<ProgramData>` kommt aus dem rohen Registrywert mit dem Laufwerk von
   `GetSystemWindowsDirectoryW` (in `winsys`: `lokale_appdaten` und `programmdaten`; Nachtrag „Ort ohne Umgebung“). Nie kommen sie
   aus der Umgebung (`LOCALAPPDATA`, `USERPROFILE`, `ProgramData`, `SystemDrive`) oder aus der Startdatei. alt: beide aus
   `SHGetKnownFolderPath` (`FOLDERID_LocalAppData`, `FOLDERID_ProgramData`); gemessen 02.12.2026 folgten sie `USERPROFILE` und
   `SystemDrive`. Der Starter öffnet jede Wurzel über die globalen DOS-Geräte (`winsys::global_ordner_oeffnen`, einmal je Lauf vor
   Schritt 3; Nachtrag „Globaler Griff für Stufe 11 und Schritt 6b“ unten; alt: über ihren Pfad, also über die DOS-Geräte der
   Sitzung, in Schritt 6b) und nimmt ihren Endpfad
   (`GetFinalPathNameByHandleW` mit `FILE_NAME_NORMALIZED | VOLUME_NAME_DOS`, ohne `\\?\`, wie beim Ordner-Schlüssel). Daran hängt er
   `\agent-workbench`. Der Datenordner selbst muss nicht bestehen.
3. **Vergleich.** Verglichen wird der Endpfad des Arbeitsordners, vom selben Griff wie der Ordner-Schlüssel. Gleich heißt:
   `CompareStringOrdinal` mit `bIgnoreCase` gleich TRUE meldet Gleichheit. Darunter heißt: Die ersten Zeichen in der Länge des
   Datenordners sind in diesem Sinn gleich, und das nächste Zeichen ist `\`. Darüber heißt dasselbe umgekehrt: Der Datenordner
   beginnt mit dem Endpfad des Arbeitsordners, und das nächste Zeichen des Datenordners ist `\`. Ein Geschwisterordner wie
   `agent-workbench2` ist weder gleich noch darunter noch darüber. Der Vergleich ohne Rücksicht auf die Schreibung lehnt höchstens
   mehr ab (fail closed). Ein 8.3-Kurzname im verlangten Pfad hilft nicht, weil der Endpfad die langen Namen trägt; ein
   Verbindungspunkt scheitert schon an „nicht umgelenkt“.
4. **Fehler.** Grund ist `einschluss.pfad_geschuetzt`, der Code der bestehenden Sperrliste (Stufe 11). Nach außen gilt wie bei jedem
   Fehler in Schritt 6b Exit 69 mit der Zeile `lauf.einschluss_fehlt: Einschluss nicht verfuegbar`. Der Agent entsteht nie, und der
   Plattformdienst bekommt keine Operation. Scheitert eine Wurzel (`winsys::lokale_appdaten`, `winsys::programmdaten`) oder das
   Öffnen einer Wurzel, endet Schritt 6b ebenso mit 69 (fail closed). alt: „Scheitert `SHGetKnownFolderPath`“.
5. **Unverändert.** Stufe 11 der Einschlussdatei prüft weiter nur Profilordner, Windows-Ordner und `Program Files`. Die neue Regel
   gilt für den Arbeitsordner in Schritt 6b, nicht für Projektwurzeln und Programmordner. Durch „darüber“ sind als Arbeitsordner
   zusätzlich `AppData`, `AppData\Local` und `C:\ProgramData` gesperrt; Profil und Laufwerkswurzel sperrte die Einschlussdatei schon.
6. **Bau.** Die Prüfung gehört in `lauf`, Schritt 6b, mit den Wurzeln aus `winsys`. Stand des Baus (01.12.2026): Der Baustein
   steht in `rust/crates/lauf/src/datenordner.rs`. Der reine Teil (`lage`, `pruefen`) vergleicht gleich, darunter und darüber mit
   der Regel der Schreibung des Aufrufers und läuft auf jedem System; seine Tests lesen die zwölf Fälle unten. Der Systemteil
   (`datenordner`, nur unter Windows) nimmt die Wurzeln aus `winsys::lokale_appdaten` und `winsys::programmdaten`, öffnet sie und
   nimmt den Endpfad vom Griff. Schritt 6b ruft den Baustein auf (Nachtrag „Stand des Baus (Schritt 6b)“ unten); der Ablauf ruft
   Schritt 6b über die Kette nach Schritt 4b. alt: „der Ablauf erreicht Schritt 6b erst, wenn Schritt 4 seine Windows-Form hat.“;
   davor: „Der Aufruf in Schritt 6b fehlt noch: `lauf` endet unter Windows nach Schritt 1, und `winsys` bietet
   `CompareStringOrdinal` noch nicht öffentlich an.“; noch davor: „Sie ist noch nicht gebaut.“
7. **Fälle** (Form `aufruf`, erst mit dem Bau prüfbar; Erzeuger `bau-faelle.py`): `aufruf-ordner-gleich-daten-lokal`,
   `aufruf-ordner-unter-daten-lokal`, `aufruf-ordner-gleich-daten-programmdaten` und `aufruf-ordner-unter-daten-programmdaten`
   erwarten 69 mit dem Grund `einschluss.pfad_geschuetzt`. Je eine Gegenprobe mit dem Geschwisterordner `agent-workbench2`
   (Endung `-gegenprobe`) erwartet einen laufenden Agenten. In diesen Fällen ist die Wurzel des Datenordners zugleich
   Projektwurzel, damit nur die neue Regel ablehnt. Für „darüber“ ist der Arbeitsordner der Elternordner des Datenordners:
   `aufruf-ordner-ueber-daten-lokal` (`AppData\Local` unter der Projektwurzel `AppData`) und `aufruf-ordner-ueber-daten-programmdaten`.
   Der zweite nimmt ein verlegtes `ProgramData` (`D:\Daten\ProgramData` unter der Projektwurzel `D:\Daten`), weil die
   Projektwurzel über `C:\ProgramData` die Laufwerkswurzel wäre, die schon die Pfadform abweist. Die Gegenproben nehmen einen
   Geschwisterordner des Elternordners (`AppData\LocalLow`, `D:\Daten\ProgramData2`).

## Nachtrag 01.12.2026: Stand des Baus der Einschlussdatei (Schritt 6a)

Herkunft: Entscheid des Orchestrators, 01.12.2026 (Ort der Einschlussdatei je Person; Ablehnungen der Stufen 10 und 11 mit
`winpfad::pfad_gleich`). Dieser Nachtrag ersetzt für die Stufen 10 bis 13 den Satz im Abschnitt „Prüfbarkeit der Fälle“, Absatz
„Stand des Baus (30.11.2026)“. alt: „Die Stufen 10 bis 13 sind offen bis zum Bau des Crates `winsys`: Bis dahin lehnt
`dateisystem_pruefen` (`rust/crates/einschluss/src/konfig_windows.rs:211`) jede Datei ab (fail closed), und der Test zählt die
Fälle mit diesen Codes getrennt.“

1. **Ort.** Die Einschlussdatei liegt unter `%ProgramData%\agent-workbench\lauf\<eigene SID>\einschluss.json`. Den Pfad bildet
   `rust/crates/lauf/src/einschlussdatei.rs:33` (`ort`) aus `winsys::programmdaten` und der Textform von `winsys::eigene_sid`.
   Gelesen wird mit `winsys::verwaltet_oeffnen` (Art Datei, Leser die eigene SID), höchstens 4097 Byte; eine längere Datei
   lehnt Stufe 1 ab.
2. **Stufen 1 bis 9** bleiben `einschluss::konfig_windows::lesen` (`rust/crates/einschluss/src/konfig_windows.rs:121`).
3. **Stufen 10 und 11** sind rein und auf jedem System gebaut: `wurzeln_pruefen` (`rust/crates/einschluss/src/konfig_windows.rs:305`).
   Eingabe sind die geschützten Ordner `Wurzeln` (Profilordner, Windows-Ordner, `Program Files`). Unter Windows kommen sie aus
   `winsys::profilordner`, `winsys::windows_ordner` und `winsys::programme_ordner`, nie aus der Umgebung. Gleich heißt gleich
   nach `winpfad::pfad_gleich`, ein `\` am Ende zählt nicht. Darunter heißt: Die ersten Zeichen in der Länge des oberen Pfads
   sind in diesem Sinn gleich, und das nächste Zeichen ist `\` (`liegt_unter`, Zeile 344). Ein Geschwisterordner wie
   `Projekte2` liegt nicht darunter. Stufe 10 vergleicht jeden Programmordner mit jeder Projektwurzel, Stufe 11 jeden Pfad der
   Datei mit den drei geschützten Ordnern.
4. **Stufen 12 und 13** laufen in `dateisystem_pruefen` (`rust/crates/einschluss/src/konfig_windows.rs:362`) gegen das Trait
   `Ordner`. Erst öffnet Stufe 12 jeden Ordner der Datei, dann prüft Stufe 13 jeden Griff. So gilt der Code der ersten
   verletzten Stufe über alle Pfade. Unter Windows öffnet `winsys::ordner_oeffnen` den Ordner, und `winsys::nicht_umgelenkt`
   prüft den Griff (`rust/crates/lauf/src/sys/windows.rs:80`). Ein fehlender Eintrag und ein Eintrag, der kein Ordner ist,
   ergeben `einschluss.pfad_fehlt`; eine Umlenkung ergibt `einschluss.pfad_umgelenkt`. Meldet schon das Öffnen von Stufe 12
   eine Umlenkung (`winsys::Fehler::Umgelenkt`, etwa eine Junction, der ein Standardkonto nicht folgen darf), zählt das als
   Umlenkung der Stufe 13 und ergibt ebenfalls `einschluss.pfad_umgelenkt`. Sie wird erst gemeldet, wenn jeder Ordner geöffnet
   ist; ein fehlender Ordner danach ergibt so weiter Stufe 12. Herkunft: Die Vorgabe, dass eine Umlenkung beim Öffnen mit dem
   Code der Umlenkung endet, ist ein Entscheid des Orchestrators, 02.12.2026; die Zuordnung (`Umgelenkt` beim Öffnen ergibt
   `einschluss.pfad_umgelenkt` und wird nach Stufe 12 gemeldet) ist ein Entscheid der Spur, 02.12.2026. alt: „Entscheid der
   Spur, 02.12.2026“ für beides. Gemessen als Standardkonto in einer Windows-VM: Das Öffnen einer Junction gibt `Umgelenkt`.
   alt: „Jeder andere Fehler des Systems hat keinen Code“ galt auch für
   eine Umlenkung, die schon das Öffnen meldete; sie ergab einen Fehler des Systems ohne Code. Jeder andere Fehler des Systems hat
   keinen Code und lehnt ab (fail closed). Die Griffe bleiben in der Antwort offen. `einschluss` selbst ruft das System nicht auf.
5. **Schritt 6a** ist `einschluss_lesen` (`rust/crates/lauf/src/ablauf_win.rs:153`) mit `einschlussdatei::pruefen`. Jeder Fehler
   ergibt nach außen 69 und die Zeile `lauf.einschluss_fehlt: Einschluss nicht verfuegbar`. Der genaue Grund bleibt innen und
   nennt nie einen Pfad oder eine SID. Der Ablauf erreicht den Schritt noch nicht, weil die Schritte 3 bis 5 ihre Windows-Form
   noch nicht haben; das Ende bleibt bei `plattform::luecke`.
6. **Fälle.** `rust/crates/einschluss/tests/konfig_windows.rs` prüft jeden Fall der Form `konfig` bis Stufe 11 mit den
   geschützten Ordnern der Person `beispiel` auf `C:` und die Stufen 12 und 13 gegen eine Attrappe. Zwei Fälle verletzen die
   Stufen 10 und 11 zugleich: `konfig-geschuetzt-profil` und `konfig-geschuetzt-ueber-profil`. Ihr Programmordner aus der
   Grunddatei liegt unter dem Profil, das dort Projektwurzel ist oder darunter liegt. Nach der Regel „erste verletzte Stufe“
   ergibt das `einschluss.pfad_ueberlappt`, erwartet ist `einschluss.pfad_geschuetzt`. Der Test prüft für beide, dass Stufe 10
   verletzt ist und ohne den Programmordner Stufe 11 ablehnt. Offen ist, ob die Fälle oder die Reihenfolge der Stufen
   nachgeben. Empfehlung: Die Reihenfolge bleibt, und `bau-faelle.py` gibt beiden Fällen einen Programmordner außerhalb des
   Profils. Nach außen ändert das nichts, beide Codes enden mit 69.
7. **VM-Testliste** (Rust-VM-Test auf Funktionsebene, nicht gemessen): ein Programmordner unter einer Projektwurzel ergibt
   Stufe 10; eine Projektwurzel gleich dem Profil, `C:\Windows`, `C:\Program Files` oder gleich `C:\Users` ergibt Stufe 11, mit
   einem Programmordner außerhalb des Profils; liegt der Programmordner unter dem Profil, ergeben Profil und `C:\Users` zuerst
   Stufe 10; Windows-Ordner und `Program Files` sind eigene Fälle; ein
   fehlender Ordner ergibt Stufe 12; eine Junction und ein 8.3-Kurzname ergeben Stufe 13, in beiden Konten; jeder dieser Fälle
   endet mit 69. alt: „eine Projektwurzel gleich dem Profil, `C:\Windows`, `C:\Program Files` oder gleich `C:\Users` ergibt Stufe
   11“ ohne Lage des Programmordners; der Programmordner des Tests lag unter dem Profil, und es kam Stufe 10. Dazu
   eine Datei, die `verwaltet_oeffnen` ablehnt (Besitzer die Person, Liste mit Schreibrecht der Person), mit 69.

## Nachtrag 01.12.2026: Stand des Baus (Schritt 6b)

Herkunft: Entscheid des Orchestrators, 01.12.2026 (Annehmen nur mit `pfad_gleich_ordinal`, Ablehnungen mit `winpfad::pfad_gleich`;
„nicht umgelenkt“ direkt nach Schritt 5). Dieser Nachtrag ersetzt Punkt 6 „Bau“ des Nachtrags „Sperre der Datenordner der
Werkbank“ für den Aufruf in Schritt 6b und die Punkte 5 und 6 des Nachtrags „Stand des Baus der Einschlussdatei (Schritt 6a)“ für
das Erreichen von 6a und die zwei Fälle mit zwei Stufen.

1. **Eingaben.** Schritt 6b nimmt den offenen Griff des Arbeitsordners und seinen Endpfad ohne `\\?\` aus Schritt 5
   (`rust/crates/lauf/src/ordnerschritte.rs`, `Ordner`) und die Projektwurzeln der Einschlussdatei aus Schritt 6a. „Vorhanden“ und
   „nicht umgelenkt“ der Zeile 6b prüft schon Schritt 5 am selben Griff (65 `lauf.ordner_fehlt`, dann 69 `lauf.einschluss_fehlt`).
2. **Reihenfolge** (`rust/crates/lauf/src/arbeitsordner_win.rs`, `pruefen`): (a) Der Endpfad liegt echt unter einer Projektwurzel.
   Verglichen wird mit `datenordner::lage` und dem Vergleich des Systems (`winsys::pfad_gleich_ordinal`), nie mit
   `winpfad::pfad_gleich`. Gleich einer Projektwurzel lehnt ab, auch wenn der Ordner zugleich unter einer anderen Wurzel liegt
   (fail closed); darunter besteht; daneben, darüber oder ein gescheiterter Vergleich lehnt ab. (b) Die Sperre der Datenordner mit
   `datenordner::datenordner` und `datenordner::pruefen`, verglichen mit `winpfad::pfad_gleich`. (c) Der Ordner-Schlüssel vom Griff
   (`winsys::ordner_schluessel_von`). Der erste Fehler beendet den Schritt.
3. **Fehler.** Jeder Fehler von 6b endet mit 69 und der Zeile `lauf.einschluss_fehlt: Einschluss nicht verfuegbar`. Der Grund bleibt
   innen und nennt nie einen Pfad oder eine SID; nur eine Ablehnung durch die Sperre hat innen den Code `einschluss.pfad_geschuetzt`.
4. **Kette.** `schritte_5_bis_6b` (`rust/crates/lauf/src/ablauf_win.rs`) ruft Schritt 5 bis 5d, Schritt 6a und Schritt 6b
   nacheinander. Sie hält den Griff des Arbeitsordners und die offenen Ordner der Einschlussdatei in ihrem Ergebnis, weil 6c und 6d
   sie brauchen. Der Ablauf ruft die Kette noch nicht auf, weil Schritt 4 seine Windows-Form noch nicht hat; das Ende bleibt bei
   `plattform::luecke` mit 69. alt (Punkt 5 des Nachtrags zu 6a): „Der Ablauf erreicht den Schritt noch nicht, weil die Schritte 3 bis
   5 ihre Windows-Form noch nicht haben; das Ende bleibt bei `plattform::luecke`.“ Fortschreibung 01.12.2026: Die Kette ist
   eingehängt; `ablauf_win::pruefen` ruft sie nach Schritt 4b, und der Start endet danach vor Schritt 6c mit 69
   (Vertrag 1, Nachtrag „Stand des Baus unter Windows“). alt: „Der Ablauf ruft die Kette noch nicht auf, weil Schritt 4 seine
   Windows-Form noch nicht hat; das Ende bleibt bei `plattform::luecke` mit 69.“
5. **Ein Ort für den Ordner der Person.** Den Ordner `agent-workbench\lauf\<SID>` bildet nur `konfig_form::ordner_windows`; der Ort
   der Einschlussdatei hängt daran `\einschluss.json`. Ohne Textform einer SID gibt es keinen Ort, und 6a endet mit 69.
6. **Zwei Fälle mit zwei Stufen.** `bau-faelle.py` gibt `konfig-geschuetzt-profil` und `konfig-geschuetzt-ueber-profil` den
   Programmordner `C:\Program Files\werkbank-harness` außerhalb des Profils. Damit verletzen beide nur noch Stufe 11, und der Test
   führt keine Sonderliste mehr. Nach außen ändert sich nichts, beide enden mit 69. alt (Punkt 6 des Nachtrags zu 6a): „Offen ist,
   ob die Fälle oder die Reihenfolge der Stufen nachgeben. Empfehlung: Die Reihenfolge bleibt, und `bau-faelle.py` gibt beiden Fällen
   einen Programmordner außerhalb des Profils.“
7. **Prüfung am Mac** mit einer Attrappe (`rust/crates/lauf/src/arbeitsordner_win/tests.rs`): Reihenfolge und Codes; gleich der
   Wurzel 69, darunter weiter; gleich, darunter und darüber einem Datenordner 69 mit je einer Gegenprobe; die zwölf Fälle
   `aufruf-ordner-*-daten-*` durch den ganzen Schritt; der Testvektor `fallregel.txt` über `winsys::ordner_schluessel`; die Kette mit
   ihren offenen Griffen.
8. **VM-Testliste** (Rust-VM-Test auf Funktionsebene gegen `Echt`, nicht gemessen): die zwölf Datenordner-Fälle; aus dem Nachtrag vom
   30.11.2026 (a) ein Ordner in anderer Schreibung gibt denselben Schlüssel, (b) die Ordner `k` und U+212A geben zwei Schlüssel, (c)
   ein Arbeitsordner mit `ß` besteht; eine Junction und ein 8.3-Kurzname als Arbeitsordner enden mit 69.

## Nachtrag 02.12.2026: Gehaltene Ordner verlangen `FILE_TRAVERSE`

Herkunft: Entscheid des Orchestrators, 01.12.2026 (ein Zug in `winsys` vor neuen Zügen in `lauf`, wenn der Messfall rot ist; dabei
prüfen, ob ein Datenrecht Ordner mit nur Durchqueren bricht). Dieser Nachtrag ersetzt für das Halten eines Ordners die Sätze über das
Teilen in Punkt 2 des Nachtrags „Öffentliche Bausteine für Schritt 5 und 6 in winsys“.

1. **Befund (gemessen in der VM als Standardkonto, 01.12.2026).** Ein Ordner, den `winsys::ordner_oeffnen` hielt, ließ sich
   umbenennen und löschen (`std::fs::rename` und `std::fs::remove_dir` je `Ok`). Unter `winsys::eigen_oeffnen` mit Lesen scheiterte
   beides mit 32 (`ERROR_SHARING_VIOLATION`). Hergeleitet: Das System prüft das Teilen eines Öffnens nur, wenn es ein Recht auf die
   Daten verlangt (`FILE_READ_DATA`, `FILE_WRITE_DATA`, `FILE_APPEND_DATA`, `FILE_EXECUTE`, `DELETE`). `READ_CONTROL`,
   `FILE_READ_ATTRIBUTES` und `SYNCHRONIZE` allein zählen nicht; dann wirkt „Löschen nicht teilen“ nicht.
2. **Regel.** Jeder Weg von `winsys`, der einen Ordner hält, verlangt zusätzlich `FILE_TRAVERSE` (`0x20`, beim Ordner das Bit von
   `FILE_EXECUTE`) und teilt das Löschen nicht: `ordner_oeffnen`, `nicht_umgelenkt_oeffnen` mit Ordner, der Öffnungsteil von
   `freigaben_setzen` und `freigaben_entfernen`, `verwaltet_oeffnen` mit Ordner, `eltern_oeffnen`, `eigen_oeffnen` mit Ordner (auch
   ohne Lesen) und `eigen_oeffnen_mit_leser` mit Ordner. Eine Stelle bildet das Recht: `haltend` in
   `rust/crates/winsys/src/sys/windows.rs`. `eigen_anlegen`, `eigen_anlegen_mit_leser` und `eigen_loeschen` verlangen schon
   `FILE_LIST_DIRECTORY` und bleiben. `fremd_oeffnen` bleibt ohne Datenrecht am Ordner; es teilt das Löschen ohnehin.
3. **Warum `FILE_TRAVERSE`.** Es ist das kleinste Datenrecht, das ein Konto braucht, um etwas im Ordner zu erreichen. Hat ein Konto
   an einem Ordner nur `0x100020` (`FILE_TRAVERSE` und `SYNCHRONIZE`), trägt es dort. `FILE_LIST_DIRECTORY` wäre einem solchen Konto
   verweigert. Wer `ordner_oeffnen` aufruft, braucht am Ordner `READ_CONTROL` und `FILE_TRAVERSE`; ohne `FILE_TRAVERSE` scheitert
   das Öffnen mit `Os(5)`.
4. **Folge.** Solange ein solcher Griff offen ist, scheitern Umbenennen und Löschen des Ordners durch ein anderes Öffnen mit 32, auch
   durch eines, das alle Rechte hat. Ein zweites Öffnen desselben Ordners durch `winsys` bleibt möglich, weil jeder Weg Lesen teilt.
   Eine Datei bekommt kein neues Recht: Ihre haltenden Wege lesen schon die Daten. `eigen_oeffnen` und `eigen_oeffnen_mit_leser`
   ohne Lesen und `nicht_umgelenkt_oeffnen` mit Datei halten eine Datei darum nicht gegen Umbenennen; das sagen ihre Kommentare.
5. **Aufrufer.** Alle Aufrufer öffnen Ordner, an denen ihr Konto durchqueren darf: eigene Ordner (volle Rechte), der Ordner des
   Halters (`0x1200ad` für das Dienstkonto, Abschnitt 2.2a des Halter-Vertrags), Arbeitsordner, Projektwurzeln und Programmordner
   der Person sowie der Ordner der temporären Dateien. Offen bleibt die Liste von `%ProgramData%\agent-workbench` (Halter-Vertrag,
   OPEN 28): Sie muss dem Dienstkonto des Halters neben `READ_CONTROL` auch `FILE_TRAVERSE` geben, sonst endet `eltern_oeffnen` mit
   `Os(5)` und der Start mit 78 `halter.konfig`. Die vererbte Liste von `%ProgramData%` gibt `BUILTIN\Users` Lesen und Ausführen und
   damit `FILE_TRAVERSE` (hergeleitet, nicht gemessen).
6. **Prüfung in der VM.** `gehaltener_ordner_misst_umbenennen_und_loeschen` verlangt für jeden haltenden Weg während des Haltens 32
   bei `std::fs::rename` und `std::fs::remove_dir` und danach beides `Ok`. `verwaltet_oeffnen` und `eltern_oeffnen` brauchen den
   Besitzer Administratoren und laufen nur mit erhöhtem Token; sonst schreibt der Test `NICHT GEMESSEN`.
   `nur_durchqueren_reicht_zum_halten` gibt einem Ordner die Liste `(A;;0x100020;;;BU)` mit vollem Zugriff für `SYSTEM` und die
   Administratoren und ohne Eintrag der eigenen SID. Als Standardkonto öffnet `ordner_oeffnen` ihn, und Umbenennen und Löschen
   scheitern mit 32. Gegenprobe: Mit nur `SYNCHRONIZE` für `BUILTIN\Users` scheitert das Öffnen mit `Os(5)`.
7. **`unsafe`.** Keine neue Stelle.
8. **Ordner der Person `lauf\<SID>`.** Der Nachtrag 01.12.2026 „Stufe 11 gegen die Endpfade und der gehaltene Ordner der Person“
   (folgt unten) hält den Ordner mit `winsys::verwaltet_oeffnen` und `Art::Ordner`. Seine VM-Fälle 5 (c) und 5 (d) erwarten 32; nach
   Punkt 2 hier verlangt auch dieser Weg `FILE_TRAVERSE`, darum gilt (c) jetzt wie (d) (hergeleitet, nicht gemessen). Die eigene SID
   braucht dazu an `lauf\<SID>` neben `READ_CONTROL` das Recht `FILE_TRAVERSE`; die Liste dieses Ordners legt der Installer fest.
   Der Satz in 5 (c) „Schlägt (c) fehl, braucht `winsys::verwaltet_oeffnen` für `Art::Ordner` das Recht `FILE_LIST_DIRECTORY`“ ist
   damit erledigt: Das Recht ist `FILE_TRAVERSE`, nicht `FILE_LIST_DIRECTORY`.

## Nachtrag 01.12.2026: Stufe 11 gegen die Endpfade und der gehaltene Ordner der Person (Schritt 6a)

Herkunft: Entscheid des Orchestrators, 01.12.2026 (Auflagen 2 und 3 der Freigabe des Baus bis Schritt 6b). Dieser Nachtrag
ändert Punkt 3 und Punkt 1 des Nachtrags „Stand des Baus der Einschlussdatei (Schritt 6a)“ und ergänzt Punkt 7 dort.

1. **Stufe 11 in zwei Formen.** Stufe 11 vergleicht jeden Pfad der Datei (jede Projektwurzel und jeden Programmordner) mit jedem
   geschützten Ordner in zwei Formen: dem Pfad, den das System nennt, und dem Endpfad des geöffneten Ordners. Den Endpfad gibt
   `winsys::kanonisch` vom Griff aus `winsys::global_ordner_oeffnen`, ohne den Vorsatz `\\?\`, gelesen einmal je Lauf vor Schritt 3
   (Nachtrag „Globaler Griff für Stufe 11 und Schritt 6b“ unten; alt: vom Griff aus `winsys::ordner_oeffnen`, in Schritt 6a)
   (`rust/crates/lauf/src/einschlussdatei.rs`, `schutzordner`; `rust/crates/lauf/src/sys/windows.rs`, `geschuetzt_endpfad`). Trifft
   eine der zwei Formen (gleich oder darüber, nach `winpfad::pfad_gleich`), lehnt die Stufe ab. Die zweite Form lehnt nur mehr ab;
   so ist auch ein umgelenktes Profil an seinem echten Ort geschützt. Der reine Teil bleibt in `einschluss`:
   `wurzeln_pruefen(datei, schutz)` mit `Schutzordner { namen, endpfade }`, je ein `Wurzeln` für jede Form
   (`rust/crates/einschluss/src/konfig_windows.rs`). alt (Punkt 3): „Eingabe sind die geschützten Ordner `Wurzeln` (Profilordner,
   Windows-Ordner, `Program Files`) … Stufe 11 jeden Pfad der Datei mit den drei geschützten Ordnern.“
2. **Fail closed.** Lässt sich ein geschützter Ordner nicht öffnen, ist sein Endpfad nicht lesbar oder hat er ohne `\\?\` keine
   Form eines lokalen Windows-Pfads (eine Freigabe `\\?\UNC\…`, ein Volume ohne Laufwerksbuchstaben), endet Schritt 6a mit 69,
   `lauf.einschluss_fehlt`, bevor ein Ordner der Datei geöffnet wird. Innen heißt der Grund `Grund::Endpfad`; er hat keinen Code
   des Vertrags.
3. **Ordner der Person gehalten.** Schritt 3 öffnet den Ordner `%ProgramData%\agent-workbench\lauf\<SID>\` einmal mit
   `winsys::verwaltet_oeffnen(…, Art::Ordner, leser = eigene SID)` und hält den Griff, solange `lauf.json`, `vorgabe.json` und
   `einschluss.json` gelesen werden; der Ablauf hält ihn bis zum Ende der Prüfungen (`ablauf_win::Personenordner`). Schritt 6a
   liest `einschluss.json` aus diesem Ordner; den Pfad bildet es aus denselben Aufrufen (`winsys::programmdaten`,
   `winsys::eigene_sid`). Ein Fehler beim Ordner endet schon in Schritt 3 wie bei `lauf.json`: 78 `lauf.konfig_fehlt`, wenn er
   fehlt, sonst 78 `lauf.konfig_kaputt` (Vertrag 1, Nachtrag „Stand des Baus unter Windows“, Schritt 3). alt (Punkt 1): „Gelesen
   wird mit `winsys::verwaltet_oeffnen` (Art Datei, Leser die eigene SID)“ ohne Prüfung und Halten des Ordners.
4. **Prüfung am Mac** mit Attrappen (`rust/crates/lauf/src/ablauf_win/tests.rs`, `rust/crates/einschluss/tests/konfig_windows.rs`):
   der Ordner offen von Schritt 3 bis nach 6a (Spur `ordner auf`, `lesen lauf.json`, `lesen vorgabe.json`, `lesen einschluss.json`,
   `ordner zu`); Ordner fehlt 78 `lauf.konfig_fehlt`; Ordner mit Schreibrecht der Person und jede andere Ablehnung 78
   `lauf.konfig_kaputt`; eine Wurzel gleich dem Endpfad eines umgelenkten Profils oder darüber 69, mit Gegenprobe gegen einen
   anderen Endpfad; ein geschützter Ordner, der sich nicht öffnen lässt, 69.
5. **VM-Testliste** (Rust-VM-Test gegen `Echt`, nicht gemessen; ergänzt Punkt 7 des Nachtrags zu 6a):
   (a) Profil umgelenkt (Profilordner per Junction auf `D:\Profile\<name>`), Projektwurzel gleich dem Endpfad: 69; Gegenprobe
   mit einer Wurzel unter dem Endpfad: Stufe 11 besteht.
   (b) Ein geschützter Ordner ist nicht zu öffnen (Recht verweigert): 69.
   (c) Der gehaltene Ordner `lauf\<SID>` lässt sich nicht umbenennen und nicht löschen. Erwartung: Ein Administrator scheitert
   während des Haltens mit `MoveFileExW` und `RemoveDirectoryW` (Fehler 32 oder 5). Gegenprobe: nach dem Ende des Programms
   gelingt das Umbenennen. Hergeleitet, nicht gemessen: `verwaltet_oeffnen` öffnet einen Ordner nur mit `READ_CONTROL`,
   `FILE_READ_ATTRIBUTES` und `SYNCHRONIZE`. Ein Griff ohne Lese-, Schreib- oder Löschrecht auf die Daten zählt nach der Regel
   von `IoCheckShareAccess` nicht für die Teilung; dann sperrt er das Umbenennen nicht. Schlägt (c) fehl, braucht
   `winsys::verwaltet_oeffnen` für `Art::Ordner` das Recht `FILE_LIST_DIRECTORY` (OPEN des Baus).
   (d) Die gehaltene Ablage von `marke_win` sperrt Umbenennen und Löschen ihres Ordners (Teilmodus von `eigen_oeffnen`), weil
   `umbenennen` und `weg` über Pfade im Ordner gehen. Erwartung: Während Schritt 5b den Griff hält, scheitern `MoveFileExW` und
   `RemoveDirectoryW` auf den Zustandsordner (Fehler 32). Gegenprobe: nach dem Ende gelingt das Umbenennen. `eigen_oeffnen` mit
   `lesen` öffnet mit `FILE_GENERIC_READ` und teilt nur Lesen und Schreiben, also zählt der Griff für die Teilung (hergeleitet).
   (e) Der Ort aus der Umgebung (Entscheid des Orchestrators, 02.12.2026: Messung vor jedem Fix; nicht gemessen). Der Test
   `vm_orte_je_umgebung` in `rust/crates/lauf/tests/ganzlauf_win.rs` schreibt je Umgebung eines Kindes eine Zeile `GEMESSEN` mit
   dem, was `winsys::programmdaten()` und `winsys::profilordner()` geben: volle Umgebung, nur `SystemRoot` und `PATH`, dazu
   `SystemDrive` der eigenen Umgebung, ein `SystemDrive` ohne Laufwerk, `USERPROFILE` und `ProgramData`/`ALLUSERSPROFILE` auf einem
   anderen Ordner. Er bewertet nicht. Der Test `vm_angriff_systemdrive` startet `werkbank-lauf` als Person mit `SystemDrive` auf
   einem zweiten NTFS-Laufwerk, das ein erhöhtes Konto mit dem Ordner `lauf\<SID>` der Person vorbereitet hat. Erwartung: `lauf`
   liest das zweite Laufwerk nie. Liest es dort, schreibt der Test `GEMESSEN ANGRIFF GELINGT` und besteht nicht.
   Gemessen 02.12.2026 (VM-Block B6): `programmdaten` folgte `SystemDrive` (`W:` ergab `W:\ProgramData`, leer `0x80070003`),
   `lokale_appdaten` folgte `USERPROFILE` (`0x80070003`), Profil, Windows-Ordner und `Program Files` folgten keiner gemessenen
   Variable; der Angriff gelang (`lauf.konfig_kaputt` statt `lauf.konfig_fehlt`). Fortschreibung 02.12.2026 (Entscheid des
   Orchestrators, 02.12.2026, nach dem Fix, Nachtrag „Ort ohne Umgebung“): `vm_orte_je_umgebung` bewertet jetzt. Jeder der fünf
   Orte ist in jedem Fall der Ort der vollen Umgebung oder ein Fehler, nie das zweite Laufwerk und nie der Ordner des Tests; neu
   sind der Fall `SystemRoot` und `windir` auf einem anderen Ordner (ohne Zeile nur notiert) und je Kind drei Messwerte
   `shell_standard`, `shell_ohne_aufloesen` (`KF_FLAG_DONT_UNEXPAND`) und `shell_mit_token` von
   `SHGetKnownFolderPath(FOLDERID_ProgramData)` ohne Urteil. `vm_angriff_systemdrive` verlangt zusätzlich, dass
   `eltern_oeffnen` der Ebene und `verwaltet_oeffnen` von Ordner und `lauf.json` auf dem zweiten Laufwerk mit `Volume` enden, und
   wertet als Scheitern des Angriffs dieselbe Zeile wie die Gegenprobe oder 78 `lauf.ort_fremd`, nie `lauf.konfig_kaputt`. Der
   Ganzlauf führt `--worker` ohne `--meldung` als Gegenprobe mit 64 `lauf.aufruf` (Vertrag vom 28.11.2026); alt: vierte Variante
   mit 69. alt: „Er bewertet nicht.“

## Nachtrag 02.12.2026: Ort ohne Umgebung

Herkunft: Entscheid des Orchestrators, 02.12.2026 (Sicherheitsbefund mit Vorrang, gemessen in VM-Block B6). Der Ort kommt nie aus
der Umgebung des Prozesses.

1. **`%ProgramData%`.** `winsys::programmdaten` liest `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList`, Wert
   `ProgramData`, mit `RegGetValueW` und `RRF_NOEXPAND` (Typ `REG_EXPAND_SZ` oder `REG_SZ`). Gültig sind nur `%SystemDrive%\<Rest>`
   (die Variable ohne Rücksicht auf ASCII-Schreibung; nur sie wird ersetzt, durch das Laufwerk von `GetSystemWindowsDirectoryW`)
   und ein fester Pfad `<Laufwerk>:\<Rest>` auf dem Laufwerk des Windows-Verzeichnisses. Der Rest trägt kein `%`, das Ergebnis hat
   die Form von `windows_pfad` und keinen schließenden `\`. Alles andere (eine andere Variable, leer, relativ, UNC, ein anderes
   Laufwerk) endet mit `Form`. Die reine Regel steht in `rust/crates/winsys/src/ort.rs` (`programmdaten_aus`) mit Tests auf jedem
   System.
2. **Wahl des Wegs (hergeleitet, Messung im nächsten VM-Block).** `SHGetKnownFolderPath` mit `KF_FLAG_DEFAULT` folgt gemessen
   `SystemDrive`. Nach der Dokumentation von Microsoft wirkt `KF_FLAG_DONT_UNEXPAND` nur auf `SHGetKnownFolderIDList` und nicht auf
   den Pfad; ein Token wählt den Benutzer, nicht die Umgebung des Prozesses. Beide Wege misst der VM-Test als `shell_ohne_aufloesen`
   und `shell_mit_token`, ohne dass ein Programm sie nutzt. Der Registrywert ist die Quelle, aus der Windows den Ordner bildet; nur
   die Auflösung von `%SystemDrive%` hing an der Umgebung, und genau sie übernimmt `winsys` mit dem Laufwerk des Systems.
3. **Windows-Verzeichnis.** `winsys::windows_ordner` kommt aus `GetSystemWindowsDirectoryW` (das gemeinsame Verzeichnis des Systems,
   auch auf einem Terminalserver), nie aus `SystemRoot` oder `windir`.
4. **`%LOCALAPPDATA%`.** `winsys::lokale_appdaten` ist `<profilordner>\AppData\Local`; der Profilordner folgte in B6 keiner
   gemessenen Variable. So dient keine Umgebung der Sperre der Datenordner in Schritt 6b.
5. **Gleiches Volume.** `winsys::eltern_oeffnen`, `winsys::verwaltet_oeffnen`, `winsys::verwaltet_anlegen_mit_leser` (für den neuen
   Eintrag und über `eltern_oeffnen` für den Elternordner), `winsys::fremd_oeffnen` und `winsys::fremd_lesen` prüfen am offenen
   Griff, dass der Eintrag auf dem Volume des Windows-Verzeichnisses liegt: der Name `Volume{<GUID>}` aus
   `GetFinalPathNameByHandleW` mit `VOLUME_NAME_GUID`, verglichen mit dem des Windows-Verzeichnisses (einmal je Prozess gelesen,
   über `\SystemRoot`, Nachtrag „Laufwerkszuordnung der Sitzung“ unten; alt: über den Pfad aus `GetSystemWindowsDirectoryW`).
   Den Namen vergibt die Mount-Verwaltung dieser Maschine, nicht der Datenträger; die Seriennummer des Volumes trägt dagegen der
   Datenträger selbst und ist darum nicht gewählt (hergeleitet). Abweichung ist der neue Fehler `winsys::Fehler::Volume`: Eine
   bestehende Art wie `Umgelenkt` würde ihn mit einem Verweis vermischen, und die Aufrufer brauchen einen eigenen Code.
6. **Codes.** `lauf`: Ort nicht bestimmbar oder `Volume` an Ebene, Ordner der Person, `lauf.json` oder `vorgabe.json` ergeben 78
   `lauf.ort_fremd` (Vertrag 1, Schritt 3). `wb`: 69 `wb.ort_fremd` (Paketvertrag). `modellwahl` (`copilot_liste`): jeder Fehler ist
   „nicht geprüft“. Der Halter nimmt denselben Weg über `winsys`.

## Nachtrag 02.12.2026: Laufwerkszuordnung der Sitzung

Herkunft: Entscheid des Orchestrators, 02.12.2026 (Auflage 2 vor der ersten Auslieferung). Eine Person kann mit
`DefineDosDeviceW` ohne Flag, das Adminrechte braucht, einen Laufwerksbuchstaben in den DOS-Geräten der eigenen Anmeldesitzung
neu belegen, auch `C:`. Jeder Prozess dieser Sitzung löst danach `C:\…` über die neue Belegung auf, auch ein Kind. Die Texte des
Systems bleiben gleich: `GetSystemWindowsDirectoryW` liefert weiter `C:\WINDOWS`, `winsys::programmdaten` weiter `C:\ProgramData`.

1. **Volume des Windows-Verzeichnisses.** `winsys` nimmt es von `\SystemRoot`, geöffnet mit `NtOpenFile` unter seinem NT-Namen
   (`FILE_READ_ATTRIBUTES | SYNCHRONIZE`, alles geteilt), und liest den Namen `Volume{<GUID>}` mit `GetFinalPathNameByHandleW`
   und `VOLUME_NAME_GUID`. `\SystemRoot` liegt in der Wurzel des Namensraums des Objektmanagers; der Kern setzt die Verknüpfung
   beim Start, und nur das System schreibt dort. Kein DOS-Gerät der Sitzung wirkt mit. alt: das Windows-Verzeichnis über seinen
   Pfad aus `GetSystemWindowsDirectoryW` geöffnet; unter einem umgelegten `C:` lag dieser Griff auf dem fremden Volume, und die
   Prüfung am Griff hätte jeden Eintrag dort angenommen (hergeleitet).
2. **Wahl gegen `\\?\GLOBALROOT\SystemRoot` (hergeleitet).** Die Richtung des Orchestrators war `\\?\GLOBALROOT\SystemRoot`. Der
   Weg führt über `\??\GLOBALROOT`; `\??` sucht zuerst in den DOS-Geräten der Sitzung und dann in den globalen. Eine Person kann
   `GLOBALROOT` dort ebenso belegen wie `C:`. Der NT-Name `\SystemRoot` geht an `\??` vorbei. Der VM-Test misst beide Wege, auch
   unter einem `GLOBALROOT` der Sitzung.
3. **Reihenfolge am Griff.** `winsys::eltern_oeffnen`, `winsys::verwaltet_oeffnen` und `winsys::verwaltet_anlegen_mit_leser` prüfen
   das Volume vor „nicht umgelenkt“. Unter einem umgelegten Buchstaben ist jeder Pfad umgelenkt; erst `Volume` nennt den Fall, und
   `lauf` endet mit 78 `lauf.ort_fremd` statt 78 `lauf.konfig_kaputt`, der Zeile eines gelungenen Angriffs. Beide Ablehnungen
   kommen vor dem ersten gelesenen Byte. alt: „nicht umgelenkt“ vor dem Volume.
4. **`%ProgramData%` (hergeleitet).** Der Pfad bleibt ein Text mit dem Buchstaben des Systems; die Sitzung löst ihn beim Öffnen
   auf. Liegt das Ziel auf einem anderen Volume, scheitert jeder Weg unter der Ebene am Griff mit `Volume`. Liegt es auf dem Volume
   von Windows in einem anderen Ordner, nennt der Endpfad (`VOLUME_NAME_DOS`, von der Mount-Verwaltung und nicht von der Sitzung)
   diesen Ordner, und „nicht umgelenkt“ scheitert. Ein Öffnen der Ebene über einen NT-Namen ist darum nicht gebaut.
5. **Prüfung in der VM.** `winsys`, `sys::windows::tests_laufwerk::vm_umgelegtes_laufwerk` (nur mit `--ignored` und
   `LAUF_VM_ANGRIFF_LAUFWERK`), als Standardkonto: drei Fälle mit Entfernen der Belegung (`DDD_REMOVE_DEFINITION`) am Ende.
   (a) `C:` auf der Wurzel des zweiten Laufwerks mit `WINDOWS` und der gehärteten Ebene: `\SystemRoot` bleibt beim Volume von
   Windows; Ebene, Ordner der Person und `lauf.json` enden mit `Volume`; `werkbank-lauf` endet mit der Zeile der Gegenprobe oder 78
   `lauf.ort_fremd`, nie mit `lauf.konfig_kaputt`. Lehnt das System die Belegung ab oder verlegt sie `C:\WINDOWS` nicht, schreibt der
   Test das als „Angriff nicht möglich“. Zusätzlich (Entscheid des Orchestrators, 02.12.2026, zur Messung in der VM): Der Weg der
   Modellliste von `modellwahl` (`winsys::fremd_oeffnen` für den Ordner, `winsys::fremd_lesen` für die Datei, ohne Vergleich des
   Endpfads) endet an der Stelle von `C:\ProgramData` mit `Volume`; die Liste auf dem zweiten Laufwerk hat Besitzer und Liste einer
   Liste des Halters. Ohne Belegung endet derselbe Weg über den Pfad auf dem zweiten Laufwerk ebenfalls mit `Volume`. Nur gemessen,
   ohne Urteil: `winsys::profilordner`, `winsys::programme_ordner` und `winsys::lokale_appdaten` als Text, dazu Endpfad und Volume
   ihres Griffs über die Sitzung und über den globalen Namensraum, ohne und mit Ordnern der Person auf dem zweiten Laufwerk. alt:
   (a) ohne die Modellliste und ohne die drei Texte. (b) `GLOBALROOT` der Sitzung auf dem zweiten Laufwerk: nur gemessen, ob
   `\\?\GLOBALROOT` der Sitzung folgt; `\SystemRoot` muss bleiben. (c) `C:` als NT-Pfad auf einem Ordner der Person auf dem Volume
   von Windows: alle drei Öffnungen werden abgelehnt (erwartet `Umgelenkt`); die drei Texte werden wie in (a) gemessen, mit ihren
   Ordnern im Ordner der Person (alt: ohne die Texte). (d) `C:` auf einem Ordner des zweiten Laufwerks, dessen `ProgramData` und
   Windows-Verzeichnis Verbindungspunkte auf die echten sind: nur gemessen, ohne Urteil, Öffnen und Endpfad der Ebene, `lauf.json`,
   die Modellliste und die drei Texte; `\SystemRoot` muss bleiben (alt: ohne Fall d). Erwartung als Person und erhöht ohne Belegung
   (`tests_ort`): der Weg über `\SystemRoot` gibt dasselbe Volume wie der Pfad des Windows-Verzeichnisses. Fortschreibung für (a),
   (c), (d) und die Messung ohne Belegung: Nachtrag „Globaler Griff für Stufe 11 und Schritt 6b“, Punkt 6.

## Nachtrag 02.12.2026: Globaler Griff für Stufe 11 und Schritt 6b

Herkunft: Entscheid des Orchestrators, 02.12.2026 (Auflage 2, Folgezug). Dieser Nachtrag ändert Punkt 1 des Nachtrags „Stufe 11
gegen die Endpfade und der gehaltene Ordner der Person“, Punkt 2 des Nachtrags „Sperre der Datenordner der Werkbank“ und Punkt 5 des
Nachtrags „Laufwerkszuordnung der Sitzung“. Gemessen in der Windows-VM (02.12.2026, Standardkonto, Integrität Medium): Windows
lehnt die Belegung von `C:`, `GLOBALROOT`, `C:` roh und `C:` auf einen Umweg mit `Os(5)` ab, in allen drei Anmeldearten (Netzwerk
über `ssh`, Stapel über eine geplante Aufgabe, interaktiv in einer Desktopsitzung); ein freier Buchstabe gelingt in jeder. alt: Die
Variante bleibt vor der ersten Auslieferung offen, bis die interaktive Messung vorliegt; über `ssh` lehnte Windows die Belegung in
der VM ab (`Os(5)`, 02.12.2026).

1. **Lücke (hergeleitet).** Die Texte `winsys::profilordner`, `winsys::windows_ordner`, `winsys::programme_ordner` (Stufe 11),
   `winsys::lokale_appdaten` und `winsys::programmdaten` (Schritt 6b) bleiben unter einer eigenen Belegung von `C:` gleich. Öffnet
   der Starter sie über ihren Pfad, löst die Sitzung das Laufwerk auf, und der Endpfad zeigt auf Ordner der Person. Stufe 11 nimmt
   dann bei einem umgelenkten Profil eine Projektwurzel über dessen echtem Ort an. Schritt 6b nimmt nach einem Rennen zwischen 6a
   und 6b einen Arbeitsordner im Datenordner der Werkbank an.
2. **Globaler Griff.** `winsys::global_ordner_oeffnen(pfad)` öffnet den Ordner mit `NtOpenFile` unter dem NT-Namen
   `\GLOBAL??\<pfad>` (`FILE_READ_ATTRIBUTES | SYNCHRONIZE`, alles geteilt, `FILE_DIRECTORY_FILE`; Links werden verfolgt), wie das
   Volume des Windows-Verzeichnisses über `\SystemRoot` geöffnet wird. Vorher prüft eine reine Funktion auf jedem System die Form
   (`winsys::pfad::global_name`): ein Pfad nach `winpfad::ist_windows_pfad` oder eine Laufwerkswurzel. Damit ist der Pfad absolut
   mit Laufwerk, und er hat kein `\\?\`, kein `\\.\`, keine UNC-Freigabe, keinen Strom, kein `.` oder `..` und kein `/`. Jede
   Ablehnung des Öffnens ist `winsys::Fehler::Os` mit dem `NTSTATUS`; es gibt keinen neuen `winsys::Fehler`. Der Name „global“
   nennt den Namensraum, aus dem das Laufwerk kommt; „ordner“ und „oeffnen“ folgen `winsys::ordner_oeffnen`.
3. **Warum die Sitzung `\GLOBAL??` nicht verdeckt (hergeleitet, nicht gemessen).** Nur den Namen `\??` sucht der Objektmanager
   zuerst in den DOS-Geräten der Sitzung (oder in einer eigenen Gerätezuordnung des Prozesses) und dann in den globalen.
   `\GLOBAL??` ist ein gewöhnliches Verzeichnis in der Wurzel `\` des Namensraums. Dort legen nur das System und die Administratoren
   Objekte an, und in `\GLOBAL??` schreibt ein Standardkonto nicht (`DefineDosDeviceW` mit `Global\` braucht Adminrechte). Eine
   eigene Gerätezuordnung des Prozesses ersetzt nur `\??`. Darum verdeckt eine Sitzung weder `\GLOBAL??` noch `\GLOBAL??\C:`.
   Grenze: Liegt auf dem Weg ein Verbindungspunkt, dessen Ziel mit `\??\` beginnt (etwa ein umgelenktes Profil `C:\Users\<p>` mit
   dem Ziel `\??\E:\Profile\<p>`), löst der Objektmanager dieses Ziel wieder über `\??` auf, also mit den DOS-Geräten der Sitzung.
   Punkt 4 schließt das nur für das Laufwerk des Systems; andere Laufwerke bleiben offen (Punkt 7).
4. **Eigene Belegung des Systemlaufwerks.** `winsys::systemlaufwerk_eigen()` vergleicht das erste Ziel von
   `QueryDosDeviceW(<Laufwerk>)`, also das Ziel, das die Sitzung auflöst, mit dem Ziel der Verknüpfung `\GLOBAL??\<Laufwerk>`
   (`NtOpenSymbolicLinkObject`, `NtQuerySymbolicLinkObject`). Das Laufwerk ist das von `GetSystemWindowsDirectoryW`. Gleich ist nur
   derselbe Text; jede Abweichung, auch in der Schreibung, gilt als eigene Belegung (reiner Teil `winsys::ort::erstes_ziel` und
   `winsys::ort::eigene_belegung`). In `lauf` gilt jeder Fehler der Prüfung als eigene Belegung (fail closed).
5. **Ablauf in `lauf`.** Nach Schritt 2 und vor Schritt 3 (`ablauf_win::orte_nehmen`):
   (a) Hat die Sitzung eine eigene Belegung des Systemlaufwerks oder scheitert die Prüfung, endet der Start mit 78,
   `lauf.ort_fremd`. Kein Ort wird geöffnet, und der Ordner der Person auch nicht.
   (b) Sonst liest der Ablauf die Orte einmal (`ablauf_win::Orte`): beide Formen der geschützten Ordner von Stufe 11
   (`einschlussdatei::schutzordner`) und die zwei Datenordner von Schritt 6b (`datenordner::datenordner`), jeden Endpfad aus dem
   globalen Griff. Der Ablauf hält die Texte bis zum Ende der Prüfungen. Schritt 6a und Schritt 6b (b) nehmen sie von dort und
   öffnen keinen dieser Orte erneut; so gibt es kein Rennen zwischen Lesen und Prüfen.
   (c) Scheitert das Lesen eines Orts, bleibt der Fehler stehen und beendet den Start an seiner alten Stelle: ein geschützter Ordner
   nach Stufe 9 in Schritt 6a, ein Datenordner in Schritt 6b (b), beide mit 69, `lauf.einschluss_fehlt`. Codes und Reihenfolge der
   Ablehnungen bleiben so gleich.
   alt: Jeder Ort wurde in seinem Schritt über die DOS-Geräte der Sitzung geöffnet; eine eigene Belegung fiel erst unter der Ebene
   `%ProgramData%\agent-workbench` am Volume auf.
6. **Prüfung.** Am Mac mit Attrappen (`rust/crates/lauf/src/ablauf_win/tests.rs`, `rust/crates/lauf/src/arbeitsordner_win/tests.rs`):
   die Orte nach Schritt 2 und vor der Ebene von Schritt 3; 78 `lauf.ort_fremd` ohne Aufruf eines Orts und ohne Ordner der Person;
   kein zweites Öffnen; der Fehler eines Orts an der alten Stelle mit 69. Die Form des NT-Namens und das Urteil über die Belegung
   prüft `winsys` rein auf jedem System. In der VM (`winsys`, `vm_umgelegtes_laufwerk`, nur mit `--ignored`): Ohne Belegung zeigen
   die fünf Texte über die Sitzung und über `winsys::global_ordner_oeffnen` auf dieselben Endpfade, und `systemlaufwerk_eigen` ist
   `Ok(false)`. Unter (a), (c) und (d) des Nachtrags „Laufwerkszuordnung der Sitzung“ zeigt der globale Weg auf dieselben Endpfade
   wie ohne Belegung, auch mit Ordnern der Person, und `systemlaufwerk_eigen` ist `Ok(true)`. `werkbank-lauf` endet unter (a) und (d)
   mit 78, `lauf.ort_fremd`. alt: unter (a) die Zeile der Gegenprobe oder 78 `lauf.ort_fremd`, unter (d) kein Lauf. Unter (c) läuft
   `werkbank-lauf` nicht: Im Ordner der Person fehlt `WINDOWS\System32`, und der Lader fände dort keine C-Laufzeit (hergeleitet).
7. **Offen.** (a) Entschieden (Entscheid des Orchestrators, 02.12.2026, nach der Messung im Kopf dieses Nachtrags): Die eigene
   Belegung des Systemlaufwerks ist für ein Standardkonto in allen drei Anmeldearten nicht herstellbar. Der Zweig, der unter ihr mit
   78 `lauf.ort_fremd` vor Schritt 3 endet, bleibt fail closed und ist durch die Fälle mit Attrappe in `lauf` belegt; unter einer
   echten Belegung ist er nicht gemessen. alt: Die Variante bleibt bis zur
   interaktiven Messung offen. (b) Ziele von Verbindungspunkten über `\??\` auf anderen
   Laufwerken als dem des Systems löst weiter die Sitzung auf (Punkt 3). Entschieden (Entscheid des Orchestrators, 02.12.2026):
   Der Starter prüft nur das Laufwerk des Systems. Die Orte, die ein Administrator verwaltet (Windows, Programme, ProgramData),
   liegen dort; andere Laufwerke der Sitzung betreffen nur Daten der Person selbst. `subst` und eigene Buchstaben der Person
   bleiben erlaubt. Zeigt eine Messung einen echten Fall mit umgelenktem Profil auf einem anderen Laufwerk, wird neu entschieden.
   alt: Ob der Starter jede eigene Belegung eines Laufwerks ablehnt, ist nicht entschieden; dann scheiterte auch ein Laufwerk von
   `subst`.

## Nachtrag 02.12.2026: Ladeprüfung der C-Laufzeit beim Start des Plattformdienstes

Herkunft: Entscheid des Orchestrators, 02.12.2026 (Punkt 2b): `x86_64-pc-windows-msvc` ist das führende Windows-Ziel, die
C-Laufzeit ist dynamisch und kommt aus dem Merge Module nach System32. Gemessen am 02.12.2026: Fehlt die Laufzeit in System32,
lädt der Dienst `VCRUNTIME140.dll` still aus einem Ordner im `PATH` (dort `C:\Program Files\Python315\`). Der Linker-Schalter
`/DEPENDENTLOADFLAG:0x800` kommt getrennt; diese Prüfung bleibt auch mit ihm.

1. **Ablauf.** Gleich nach `SERVICE_START_PENDING`, vor dem Stop-Ereignis und vor der ersten Instanz der Steuer-Pipe, prüft der
   Dienst die Module `vcruntime140.dll` und `ucrtbase.dll` (`rust/crates/plattform/src/sys/windows.rs`, `laufzeit_pruefen`):
   (a) `GetSystemDirectoryW`, dann der Endpfad dieses Ordners; (b) alle Module des Prozesses (`K32EnumProcessModules`,
   `GetModuleFileNameW`); (c) für jedes Modul, dessen Dateiname einer der zwei Namen ist (ohne Rücksicht auf ASCII-Groß- und
   Kleinschreibung), der Endpfad der Datei. Ein Endpfad kommt aus `CreateFileW` (ohne Zugriffsrecht, mit
   `FILE_FLAG_BACKUP_SEMANTICS`) und `GetFinalPathNameByHandleW` (`FILE_NAME_NORMALIZED`, `VOLUME_NAME_DOS`).
2. **Entscheidung** (reiner Teil `rust/crates/plattform/src/ladepfad.rs`, `entscheiden`, `im_system`). Gut ist ein Modul nur,
   wenn sein Endpfad genau der Endpfad des Systemverzeichnisses, ein `\` und ein Dateiname ist. Beide verlieren dafür den
   Vorsatz `\\?\`, das Systemverzeichnis einen `\` am Ende; beide müssen mit einem Laufwerk `X:\` beginnen. Buchstaben
   vergleicht die Prüfung nur ohne Rücksicht auf ASCII-Groß- und Kleinschreibung. Rot ist: jeder andere Ordner (Programmordner,
   ein Ordner im `PATH`, ein Ordner darunter oder daneben), ein zweites geladenes Modul gleichen Namens außerhalb, ein Modul,
   das unter msvc nicht geladen ist, und jeder Fehler einer Abfrage. Es gibt keinen Rückfall, der durchlässt.
3. **Wahl des Vergleichs.** Der Endpfad eines offenen Griffs trägt lange Namen, die Schreibung des Datenträgers und keine
   Junction und keinen symbolischen Link mehr. Damit sind kurze Namen und Umleitung aufgelöst, bevor verglichen wird. Was danach
   noch abweicht (ein Kurzname, `.` oder `..`, `\\?\UNC\…`, `\\?\Volume{…}\…`, die NT-Form, ein anderes Laufwerk), gilt als
   ungleich und ist rot, nie grün. Die Faltung bleibt bei ASCII: Windows vergleicht Namen mit der Upcase-Tabelle des Volumes, und
   eine weitere Faltung (Unicode-Großschreibung) machte etwa `ſ` gleich `S`, also einen anderen Ordner gleich System32. Beide
   Endpfade stammen aus demselben Aufruf in der Schreibung des Datenträgers; die enge Faltung macht darum keinen echten Treffer rot
   (hergeleitet). Umleitung durch WOW64 trifft den 64-Bit-Dienst nicht.
4. **Code.** Rot endet der Dienst mit dem Status `SERVICE_STOPPED`, `WIN32_EXIT_CODE` 1066 (`ERROR_SERVICE_SPECIFIC_ERROR`) und
   `SERVICE_EXIT_CODE` 78; das Programm endet mit dem Exitcode 78 (`EX_CONFIG`, `plattform::sys::LAUFZEIT_FREMD`). Auf stderr
   steht eine Zeile ohne Pfad, etwa `wb-plattform: Ladeprüfung der C-Laufzeit rot: vcruntime140.dll nicht aus dem
   Systemverzeichnis geladen; Dienst endet mit 78`. Ein Dienst hat kein sichtbares stderr; maßgeblich sind Status und Code.
5. **`target_env = "gnu"`** (nur noch das clippy-Tor). Die Prüfung läuft gleich, mit einem Unterschied: Ein nicht geladenes
   Modul ist nicht rot, weil ein gnu-Bau `vcruntime140.dll` nicht importiert. Ein geladenes Modul muss auch dort aus dem
   Systemverzeichnis kommen; jeder Fehler einer Abfrage ist auch dort rot.
6. **Grenzen.** (a) Gedeckt sind die Module, die zum Zeitpunkt der Prüfung geladen sind, also die statischen Importe. Ein
   späteres `LoadLibrary` zur Laufzeit ist nicht gedeckt. (b) Die Prüfung erkennt, sie verhindert nicht: Der Code einer fremden
   DLL lief beim Laden schon (`DllMain`), bevor die Prüfung beginnt. Gegen das Laden selbst wirkt der Linker-Schalter
   `/DEPENDENTLOADFLAG:0x800`. (c) Zwischen dem Laden und der Prüfung kann ein Ordner umgebaut werden (etwa eine Junction an die
   Stelle des fremden Ordners); der Endpfad nennt dann den neuen Ort. Das setzt Schreibrecht auf den fremden Ordner voraus und
   ändert nichts an (b). (d) Ohne den Linker-Schalter gewinnt die Laufzeit in einem Programmordner vor System32
   (Suchreihenfolge des Laders); auch dann ist die Prüfung rot, selbst wenn die Datei gleich ist. Mit dem Schalter lädt der Lader
   die statischen Importe nur aus System32, und eine Datei im Programmordner zählt nicht.
   (e) **Zwei Sperren** (Entscheid des Orchestrators, 02.12.2026). Die erste ist der Schalter `/DEPENDENTLOADFLAG:0x800`
   (`rust/.cargo/config.toml`): Er hält eine fremde Laufzeit aus Programmordner und `PATH` vom Laden fern. Die zweite ist diese
   Prüfung: Sie beendet einen Bau, dem der Schalter fehlt (etwa ein Bau mit cargo allein und gesetztem `RUSTFLAGS`), mit 78.
   alt: „(d) Die Laufzeit in einem Programmordner gewinnt vor System32 (Suchreihenfolge des Laders); auch dann ist die Prüfung rot,
   selbst wenn die Datei gleich ist.“
7. **Fälle.** Rein, auf Mac und Linux: `rust/crates/plattform/src/ladepfad.rs`, Modul `tests` (System32 gut; Programmordner,
   `PATH` und zweites Modul rot; nicht geladen nur unter msvc rot; Groß- und Kleinschreibung und `\\?\` gleich; Kurzname, Ordner
   darüber, darunter und daneben, `.` und `..`, UNC, Volume-GUID, NT-Form, relative Pfade, `/`, `ſ` und die Wurzel eines
   Laufwerks ungleich; die Zeile ohne Pfad). Gegenprobe: `cargo mutants` über `ladepfad.rs`, 33 von 33 Mutanten gefangen
   (02.12.2026). VM-Tests (`#[ignore]`, Modul `vm_lade` in `src/sys/windows.rs`; `WB_TEST_PROGRAMME` nennt den Ordner von
   `wb-plattform.exe`, `WB_VM_LADE_CRT` den Ordner mit `vcruntime140.dll` des Merge Module): Welcher Bau welchen Fall misst:
   - Bau ohne Schalter (zweite Sperre; der Block prüft `DependentLoadFlags` 0 oder kein Feld mit `llvm-readobj
     --coff-load-config`):
     - `vm_lade_fremde_laufzeit_endet_mit_78`, vor dem Kopieren der Laufzeit nach System32: Laufzeit nur im Programmordner,
       und nur im `PATH` des Systems, je 1066/78 ohne Steuer-Pipe.
     - `vm_lade_neben_programm_ohne_schalter_endet_mit_78`, nach dem Kopieren: Laufzeit im Programmordner und in System32,
       1066/78.
   - Bau wie ausgeliefert, mit Schalter (erste Sperre), nach dem Kopieren:
     - `vm_lade_system32_startet`: `RUNNING`, die Steuer-Pipe besteht, Stop mit 0.
     - `vm_lade_neben_programm_mit_schalter_laeuft`: Laufzeit im Programmordner und in System32; der Dienst läuft (4, 0, 0)
       und lädt `VCRUNTIME140.dll` aus System32, Stop mit 0/0.
   alt: „`vm_lade_system32_startet` (Laufzeit in System32: `RUNNING`, die Steuer-Pipe besteht, Stop mit 0; Gegenprobe Laufzeit im
   Programmordner und in System32: 1066/78)“; die Gegenprobe braucht seit dem Schalter den Bau ohne ihn.
   Stand der VM-Messung beider Sperren, gemessen am 02.12.2026 in der Windows-VM (msvc). Die Programme ohne Schalter zeigten
   `DependentLoadFlags` 0x0, die ausgelieferten 0x800; Python 3.15 lag im `PATH` des Systems.
   - Bau ohne Schalter, vor dem Kopieren der Laufzeit (System32 ohne `vcruntime140.dll`): Laufzeit nur im Programmordner
     1066/78, nur im `PATH` 1066/78, je ohne Steuer-Pipe (Fehler 2 beim Öffnen).
   - Nach dem Kopieren der 10 DLLs des Merge Module nach System32:
     - Bau ohne Schalter, Laufzeit im Programmordner und in System32: 1066/78 ohne Steuer-Pipe.
     - Bau mit Schalter, nur System32: `RUNNING`, die Steuer-Pipe besteht (Öffnen als Administrator: Fehler 5), Stop mit 0/0.
     - Bau mit Schalter, Laufzeit im Programmordner und in System32: `RUNNING` mit `VCRUNTIME140.dll` aus
       `C:\WINDOWS\SYSTEM32`, Stop mit 0/0.
   Erste Messung, gemessen am 02.12.2026 in der Windows-VM mit dem msvc-Bau vor dem Schalter (Python 3.15 im `PATH` des Systems, keine Laufzeit in System32 vor dem Block): Laufzeit nur im Programmordner 1066/78, nur im `PATH` 1066/78, je ohne Steuer-Pipe (Fehler 2 beim Öffnen); nach dem Kopieren der 10 DLLs des Merge Module nach System32 `RUNNING`, die Steuer-Pipe besteht (Öffnen als Administrator: Fehler 5), Stop mit 0; Laufzeit im Programmordner und in System32 1066/78. Das Systemprotokoll nennt dazu Ereignis 7024 mit dem dienstspezifischen Fehler 78. Unter gnu ist die Prüfung nur gebaut (clippy), nicht gemessen.
8. **Nutzung in `wb pruefen`** (Entscheid des Orchestrators, 03.12.2026). Dieselbe Funktion prüft auch den Prozess von `wb.exe`: die
   Prüfung `laufzeit` des Prüfbefehls (Vertrag `rust/spec/paket`, Abschnitt „Die sechs Prüfungen und ihre Zustände“). plattform gibt
   sie als `plattform::sys::laufzeit_pruefen() -> Result<(), ladepfad::Befund>` heraus; der Rumpf und jedes `unsafe` bleiben in
   `src/sys/windows.rs`. Außerhalb von Windows gibt dieselbe Funktion `Befund::Abfrage` mit dem Schritt `windows` und dem Code 0 (nicht
   prüfbar, rot). `wb` übersetzt `Fremd` in `pruef.laufzeit_fremd`, `Fehlt` in `pruef.laufzeit_fehlt` und `Abfrage` in
   `pruef.laufzeit_nicht_pruefbar`; jede dieser Zeilen ist ein Befund (rc 1). Der Dienst endet bei Rot weiter mit 78; `wb pruefen` hat
   keinen eigenen Exitcode dafür. alt: nur der Dienst rief die Prüfung, die Funktion war privat.

## Nachtrag 02.12.2026: Dienstrahmen

Herkunft: Antwort von the maintainers zum Halter unter Windows, 01.12.2026, Punkte 1 bis 4 (übernommen vom Orchestrator, Plan „Halter unter
Windows“, Schritt H-W2). Bis hierher hatte nur der Plattformdienst einen Rahmen für Windows-Dienste, in
`rust/crates/plattform/src/sys/windows.rs`. Der Rahmen steht jetzt im Crate `rust/crates/dienstrahmen`, damit `wb-halter` und
`wb-modellweg` denselben nutzen. Der Abschnitt steht in diesem Vertrag und nicht in einem eigenen Vertragsordner für den Rahmen:
Der Rahmen gilt nur unter Windows, seine Nutzer sind der Plattformdienst dieses Vertrags (Einstieg `starten`) und `wb-halter` (Einstieg
`starten_frei`, Punkt 11), und er hat keine Fälle als Dateien, die ein eigener Ordner mit `pruefen.py` trüge. Der Halter-Vertrag
(`rust/spec/halter/README.md`, Abschnitt 2.2a, „Dienstlauf“) verweist hierher; die Teile des Halters stehen dort. alt: „sein einziger
Nutzer ist heute der Plattformdienst dieses Vertrags […]. Ein Verweis aus dem Halter-Vertrag hierher fehlt noch; den setzt, wer den
Halter-Vertrag führt.“

1. **Was ein Dienst liefert** (`dienstrahmen::sys::Dienst`): den Namen beim Dienststeuerungs-Manager, den Namen seiner Pipe, die
   SDDL der Pipe aus der SID des eigenen Kontos, eine Startprüfung vor der Pipe (beim Plattformdienst die Ladeprüfung der
   C-Laufzeit mit Code 78), einen Schritt nach der ersten Instanz und vor `SERVICE_RUNNING` (beim Plattformdienst Kern,
   Abschlussport und dessen Faden), die Zulassung einer Verbindung nach der Sitzung ihres Clients (beim Plattformdienst die Plätze
   je Sitzung, W5) und die Behandlung einer Verbindung (beim Plattformdienst `steuerpipe::bedienen`). Alles andere ist der Rahmen.
2. **Ablauf** (`dienstrahmen::sys::starten`). Ein Prozess startet den Rahmen einmal: Ein zweiter Aufruf von `starten`
   schreibt eine Zeile auf stderr und endet mit 1, ohne den ersten Dienst zu berühren. `StartServiceCtrlDispatcherW` mit genau
   einem Dienst. Scheitert der Aufruf, steht
   eine Zeile `<name>: nur als Windows-Dienst startbar; der Dienststeuerungs-Manager hat das Programm nicht gestartet (Fehler <n>)`
   auf stderr, und das Programm endet mit 69. Sonst: Handler eintragen; `SERVICE_START_PENDING` mit Wartehinweis 3000 ms;
   Startprüfung; Stop-Ereignis; Sicherheitsbeschreibung aus der SDDL; erste Instanz mit `FILE_FLAG_FIRST_PIPE_INSTANCE`; Schritt
   des Dienstes; `SERVICE_RUNNING`; Annahme bis zum Stop. Eine rote Startprüfung endet mit `SERVICE_STOPPED`,
   `ERROR_SERVICE_SPECIFIC_ERROR` (1066) und ihrem Code als `dwServiceSpecificExitCode`; das Programm endet mit diesem Code, ihre
   Zeile steht vorher auf stderr. Jeder andere Fehler endet mit seinem Win32-Code (etwa 5, wenn der Name der Pipe schon vergeben
   war), ein Fehler ohne Code mit 120; das Programm endet dann mit 1, nach einem Stop ohne Fehler mit 0.
3. **Stop und Shutdown.** Der Handler meldet `SERVICE_STOP_PENDING` mit Wartehinweis 9000 ms (`zustand::STOP_WARTEN_MS`) und setzt
   das Stop-Ereignis. Der Wartehinweis gilt für jeden Dienst des Rahmens. Er deckt den gemessenen Stop des Halters: Frist 8000 ms
   für offene Aufrufe, Takt 100 ms, gemessen 8300 ms vom Stop bis `SERVICE_STOPPED` (VM, 03.12.2026; Halter-Vertrag 2.2a,
   „Dienstlauf“, Punkt 6). 9000 ms lassen 700 ms über dieser Messung und 900 ms über Frist und Takt. Der Plattformdienst hat keine
   eigene Stopfrist über 8000 ms; ein größerer Hinweis schadet ihm nicht, er meldet `SERVICE_STOPPED` früher. Den Summenfall prüft
   der Halter (`rust/crates/halter/tests/stopfrist.rs`), weil `dienstrahmen` den Halter nicht kennt. alt: „Der Handler meldet
   `SERVICE_STOP_PENDING` mit Wartehinweis 8000 ms und setzt das Stop-Ereignis“ (Halter-Vertrag, OPEN 49). Jede
   Abfrage beantwortet er mit 0, jeden anderen Befehl mit 120. Nur `SERVICE_RUNNING` nimmt Stop und Shutdown an. Ein Zähler
   läuft über alle wartenden Zustände, ab 1; die ruhenden melden 0. alt: „Die wartenden Zustände zählen den Prüfpunkt ab 1“. Am Stop-Ereignis enden das Warten auf einen Client, jedes Lesen und
   Schreiben einer Verbindung und jedes Warten des Dienstes selbst, das am Ereignis hängt (`stop_ereignis`). Es gibt ein
   Stop-Ereignis: `Server::laufen` gibt das Ereignis, das es bekommt, an jede Verbindung weiter; im Dienst ist es das von
   `stop_ereignis`. Eine offene Verbindung endet damit am Ereignis, nicht an ihrer Frist (Einheitstest
   `laufen_endet_offene_verbindungen_am_ereignis`). alt: Jede Verbindung wartete auf das globale Ereignis, auch wenn
   `Server::laufen` ein anderes bekam. Der Rahmen wartet auf jeden Faden und meldet dann `SERVICE_STOPPED` mit 0.
   Gerät ein Faden einer Verbindung in eine Panik, fängt der Rahmen sie im Faden (`catch_unwind`): Nur diese Verbindung schließt,
   eine Zeile steht auf stderr, und der Rahmen ruft gleich danach `Dienst::nach_panik` (Vorgabe: nichts). Ein Dienst, dessen
   Zustand eine Panik zerrissen haben kann, beendet dort seinen Prozess; der Plattformdienst tut das bei vergiftetem Lock
   (Abschnitt „Steuer-Pipe des Plattformdienstes“, Absatz „Vergifteter Lock“; Entscheid des Orchestrators, 02.12.2026). Der
   Dienststeuerungs-Manager zählt das Ende eines Prozesses ohne `SERVICE_STOPPED` als Absturz und startet den Dienst nach Punkt 6
   neu (gemessen mit `TerminateProcess` in `vm_rahmen_dienst`). alt: „Gerät ein Faden einer Verbindung in eine Panik, hält
   `std::thread::scope` sie bis zum Ende der Annahme und wirft sie dann in `dienst_haupt`. Diese Funktion ist `extern "system"`
   und lässt keine Panik hinaus; der Prozess bricht ab, ohne `SERVICE_STOPPED` zu melden (hergeleitet aus dem Code, nicht
   gemessen). Der Dienststeuerungs-Manager zählt das Ende eines Prozesses ohne `SERVICE_STOPPED` als Absturz und startet den
   Dienst nach Punkt 6 neu (hergeleitet).“
4. **Pipe.** Jede weitere Instanz ohne `FILE_FLAG_FIRST_PIPE_INSTANCE`, alle mit derselben Sicherheitsbeschreibung, Byte-Modus,
   `PIPE_REJECT_REMOTE_CLIENTS`, überlappt, Puffer 8192 Byte. Die nächste Instanz besteht, bevor eine Verbindung weitergeht; gelingt
   sie nicht, versucht der Rahmen es alle 100 ms bis zum Stop. Gleich nach der Verbindung liest er die Sitzung des Clients
   (`GetNamedPipeClientSessionId`, ohne Impersonation); ohne Sitzung oder ohne Zulassung schließt er die Verbindung sofort, ohne
   Antwort. Jede zugelassene Verbindung bekommt einen Faden. Lesen wartet bis zur Frist des Dienstes (beim Plattformdienst 3 s je
   Zeile), Schreiben höchstens 3 s; nach Frist und Stop bricht `CancelIoEx` den Aufruf ab, und der Rahmen wartet auf sein Ende. Den
   Aufrufer misst der Rahmen erst nach dem ersten Lesen (`ImpersonateNamedPipeClient`, Token des Fadens als Dienst selbst,
   `RevertToSelf`; scheitert das Zurücksetzen, endet der Prozess sofort). Scheitert das Warten auf einen Client selbst, endet der
   Dienst mit dem Fehler des Systems (Fund H-6).
5. **Rechte des Dienstes** (`dienstrahmen::sys::rechte_setzen`). `ChangeServiceConfig2W` mit
   `SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO`: genau `SeImpersonatePrivilege` und `SeChangeNotifyPrivilege`
   (`dienstrahmen::konfig::RECHTE`, unverändert). `wb-plattform --einrichten` nutzt diese Funktion nicht mehr und setzt seine
   eigene Liste je Dienst. Die Messung des Aufrufers braucht
   `SeImpersonatePrivilege` nicht: `ImpersonateNamedPipeClient` endet vor dem ersten Lesen mit 1368 mit und ohne das Recht; 1368
   heißt „erst nach dem Lesen“, nicht „Recht fehlt“. Nach dem Lesen gelingt sie auch ohne das Recht auf der Stufe Identifikation
   (gemessen für `wb-plattform` am 02.12.2026 und für `wb-halter` am 03.12.2026 in der Windows-VM; Nachtrag „Startform des
   Plattformdienstes“, Rechte des Dienstes). `wb-plattform --einrichten` setzt darum für beide Dienste nur
   `SeChangeNotifyPrivilege` (Nachtrag „Einrichtung durch den Installer“, Punkt 6). alt: „Ohne `SeImpersonatePrivilege`
   scheitert die Messung des Aufrufers.“
6. **Wiederanlauf** (`dienstrahmen::sys::wiederanlauf_setzen`). `ChangeServiceConfig2W` mit `SERVICE_CONFIG_FAILURE_ACTIONS`:
   Rücksetzzeit 86400 s, drei Aktionen `SC_ACTION_RESTART` mit 5000 ms und danach eine Aktion `SC_ACTION_NONE`; Meldung und Befehl
   bleiben unverändert. Der Dienststeuerungs-Manager wiederholt für jeden weiteren Absturz die letzte Aktion; ohne die vierte
   Aktion liefe der Dienst nach jedem Absturz wieder an. Dann `SERVICE_CONFIG_FAILURE_ACTIONS_FLAG` mit
   `fFailureActionsOnNonCrashFailures` aus: Ein Ende mit `SERVICE_STOPPED` und einem Code (etwa 78 oder 1066) ist ein Fehler der
   Lage und startet den Dienst nicht neu; nur das Ende des Prozesses ohne `SERVICE_STOPPED` ist ein Absturz.
   `dienstrahmen::sys::wiederanlauf_lesen` liest Rücksetzzeit, Aktionen und Schalter mit `QueryServiceConfig2W` zurück.
   `sc.exe qfailure` zeigt eine Aktion `SC_ACTION_NONE` nicht; nur dieser Leser belegt die vierte Aktion.
7. **Wer die Konfiguration setzt.** Der Dienst setzt nichts. Der Installer (MSI, Paket Teil B) setzt für jeden Dienst des Rahmens
   die Rechte und den Wiederanlauf nach Punkt 6; die VM-Tests rufen die Funktionen selbst. Die Rechte setzt der Installer für
   `wb-plattform` und `wb-halter` nicht nach Punkt 5, sondern als Liste je Dienst: nur `SeChangeNotifyPrivilege` (Nachtrag
   „Einrichtung durch den Installer“, Punkt 6; Entscheid des Orchestrators, 03.12.2026). Die MSI setzt beides über die Custom
   Action `wb-plattform.exe --einrichten` (alt: „die Rechte nach Punkt 5 und den Wiederanlauf nach Punkt 6, mit diesen zwei
   Funktionen oder mit denselben Werten; die VM-Tests rufen die Funktionen selbst. Die MSI setzt beides über die Custom Action
   `wb-plattform.exe --einrichten` mit diesen zwei Funktionen“), nicht über `ServiceConfig` von WiX; jede Zeile in `MsiServiceConfig` oder `MsiServiceConfigFailureActions` ist im
   Tabellentor rot (Entscheid des Orchestrators, 02.12.2026, Punkt 1; Paket-Vertrag, Nachtrag „Dienste, Custom Action und
   Ereignisquellen (Teil B3)“). Der Dienst liest seine Werte beim Start weiter selbst zurück. Die Quelle der MSI hat `ServiceInstall`
   für `wb-halter`, `wb-plattform`, `wb-helfer`, `wb-stelle` und `wb-modellweg`, alle mit Start `auto` (`bau.py`, `DIENSTE`);
   `wb-modellweg` mit dem Argument `--dienstteil` und der Abhängigkeit `wb-halter`. `--einrichten` rahmt davon
   `einrichten::DIENSTE` (`wb-plattform`, `wb-halter`, `wb-stelle`, `wb-modellweg`), nicht den Admin-Helfer, der als LocalSystem
   läuft. alt: „für `wb-halter`, `wb-plattform`, `wb-helfer` und `wb-stelle`, alle mit Start `auto` (`bau.py`, `DIENSTE`);
   `--einrichten` rahmt davon `einrichten::DIENSTE` (`wb-plattform`, `wb-halter`, `wb-stelle`), nicht den Admin-Helfer, der als
   LocalSystem läuft.“ alt: „für `wb-halter` und `wb-plattform`, beide mit Start `auto`. Den Unterbefehl `--einrichten` gibt es noch nicht; bis er
   gebaut ist, setzt der Installer beides nicht, und die MSI ist nicht installierbar.“ alt: „Stand 02.12.2026 setzt der Installer beides nicht: Das
   Paket hat noch kein `ServiceInstall` (Paket-Vertrag, „Offen für B3 und B4“), und `git grep` auf `RequiredPrivileges`, `failure` und
   `ChangeServiceConfig2` findet im Paket nichts.“
8. **Reine Teile** (auf jedem System gebaut und getestet): `zustand` (Statuswerte, Antwort des Handlers, Wahl des Exitcodes von
   Dienst und Programm), `pipe` (Öffnungsart, Typ, Fristen, Millisekunden einer Frist), `konfig` (die Aktionen und die Liste der
   Rechte), `verbindung` (die Form einer Verbindung, die `plattform::steuerpipe` weiterreicht), `ereignis` (der Typ eines Ereignisses,
   Punkt 11; Test `werte_des_sdk`). Der Windows-Teil steht allein in
   `rust/crates/dienstrahmen/src/sys/windows.rs`; nur dort steht `unsafe`, jede Stelle mit `// SAFETY:`.
9. **Prüfung.** Einheitstests der reinen Teile; das Crate steht in `MUTANTS_PFLICHT` (`rust/gates.sh`), die Windows-Datei ist wie
   jede `src/sys/windows.rs` vom Mutantentor ausgenommen. Unter Windows: die Einheitstests in `src/sys/windows.rs` (Frist und
   Abbruch beim Lesen, Schreiben über den Puffer, Ende am Stop, Sitzung des Clients, Annahme mit abgelehnter Verbindung, erste
   Instanz exklusiv, Konfiguration eines fehlenden Dienstes) und der VM-Test `vm_rahmen_dienst` im Modul `vm_lade` von `plattform`:
   Konfiguration (`sc.exe qprivs` mit genau zwei Rechten, `qfailure`, `qfailureflag`, `wiederanlauf_lesen` mit `SC_ACTION_NONE`
   als vierter Aktion), `RUNNING`, die Rechte im Token des laufenden Dienstes, die
   Sicherheitsbeschreibung der Steuer-Pipe, Stop unter 8000 ms mit 0/0, dreimal Wiederanlauf nach erzwungenem Absturz, kein vierter.
   Stand der VM-Messung (02.12.2026, Wegwerf-VM Windows 11, msvc-Bau mit DependentLoadFlags 0x800, Laufzeit des Merge Module in
   System32), gemessen:
   - Einheitstests: 18 von 18 in `dienstrahmen`, 11 von 11 in `sys::windows::tests` von `plattform`.
   - `vm_rahmen_dienst` grün:
     - `qprivs` nennt genau die zwei Rechte; im Token des laufenden Dienstes stehen genau `SeChangeNotifyPrivilege` und
       `SeImpersonatePrivilege`, beide aktiv.
     - `qfailure` zeigt `RESET_PERIOD` 86400 und dreimal `RESTART` nach 5000 ms; `qfailureflag` ist `FALSE`.
     - Die Steuer-Pipe trägt die Beschreibung von `steuerpipe::sddl`; das System bildet `GA` auf `FA` ab.
     - Ein Stop endete nach 15 ms mit `SERVICE_STOPPED` 0/0.
     - Nach drei erzwungenen Abstürzen lief der Dienst nach 5088, 5043 und 5124 ms wieder. Nach dem vierten blieb er gestoppt
       (Win32-Code 1067).
   - Die Fälle der Ladeprüfung misst je ihr Bau (Nachtrag „Ladeprüfung der C-Laufzeit“, Punkt 7). alt: „`vm_lade_*` sind
     unter 0x800 rot, ohne Bezug zum Rahmen; siehe OPEN, Punkt 20.“
   Zweite Messung nach dem Review (02.12.2026, gleiche VM und Bauform, mit einmaligem Start, einem Stop-Ereignis und
   `wiederanlauf_lesen`), gemessen:
   - Einheitstests: 19 von 19 in `dienstrahmen`. Eine offene Verbindung mit Lesefrist 30 s endete am Ereignis von
     `Server::laufen` in unter 1 ms; das globale Stop-Ereignis blieb ungesetzt.
   - `vm_rahmen_dienst` grün: `qprivs` nennt genau die zwei Rechte. `wiederanlauf_lesen` liefert 86400 s, dreimal
     `SC_ACTION_RESTART` mit 5000 ms, dann `SC_ACTION_NONE` mit 0 ms, Schalter aus. Ein Stop endete nach 13 ms mit 0/0.
     Nach drei Abstürzen lief der Dienst nach 5090, 6852 und 5039 ms wieder. Nach dem vierten blieb er 20 s gestoppt (1067).
   - Die vier `vm_lade_*` sind grün, jeder mit seinem Bau.
10. **Plattformdienst.** Verhalten, Codes (64, 69, 78, 1066), Zeilen auf stderr und Fälle bleiben gleich; die Ladeprüfung bleibt vor
    der Pipe. alt: Rahmen, Pipe-Server und Verbindung standen in `rust/crates/plattform/src/sys/windows.rs`, die Öffnungsart, der
    Typ der Pipe, `Aufrufer`, `Lesen` und `Verbindung` in `rust/crates/plattform/src/steuerpipe.rs`; `steuerpipe` reicht sie jetzt
    aus `dienstrahmen` weiter.
11. **Dienst ohne Pipe des Rahmens und Ereignisse jeder Quelle** (Entscheid des Orchestrators, 02.12.2026, mit den Bedingungen des
    Eigentümers des Rahmens; Nutzer `wb-halter`, Halter-Vertrag 2.2a, „Dienstlauf“). Nur hinzugefügt: `starten`, `dienen`, der Trait
    `Dienst` und das Verhalten von `protokoll_ereignis` bleiben unverändert.
    - **Einstieg** `dienstrahmen::sys::starten_frei` mit einem `FreierDienst` (`NAME`, `laufen(&Lauf)`). Gleich wie bei `starten` und
      nicht kopiert: der einmalige Start je Prozess, der Dispatcher mit seiner Zeile und Exit 69, der Handler, das Stop-Ereignis, die
      Zustände, Wartehinweise (3000 ms, `STOP_PENDING` 9000 ms; alt: 8000 ms) und die Wahl der Exitcodes. Die gemeinsamen Teile stehen in
      `ausfuehren`, `anmelden`, `gespeichert`, `rot` und `beenden` (alle in `src/sys/windows.rs`); `starten` und `dienst_haupt` rufen sie
      in derselben Reihenfolge wie vorher.
    - **Ablauf:** Handler eintragen; `SERVICE_START_PENDING`; Stop-Ereignis (scheitert es, `SERVICE_STOPPED` mit seinem Win32-Code);
      `laufen`. Der Dienst meldet `SERVICE_RUNNING` selbst (`Lauf::laeuft`), erst ab dann nimmt der Handler Stop und Shutdown an. Er
      wartet am Stop über `Lauf::halt` (`Halt`, eine Kopie des Stop-Ereignisses, die jeder Faden halten darf; `Halt::gestoppt(ms)`).
      Kehrt `laufen` mit `Ok` zurück, meldet der Rahmen `SERVICE_STOPPED` 0/0 und das Programm endet mit 0; mit einem `Startfehler`
      wie eine rote Startprüfung (Punkt 2: Zeile auf stderr, 1066 mit dem Code, Exit gleich dem Code), vor oder nach `SERVICE_RUNNING`.
      `SERVICE_STOPPED` kommt nie vor dem Ende von `laufen`; die Arbeit des Dienstes, auch eine Frist nach dem Stop, liegt in `laufen`.
    - **`Lauf::laeuft`** meldet `SERVICE_RUNNING` höchstens einmal und nie nach dem Stop; der Rahmen erzwingt das. Die Entscheidung
      steht im reinen Teil: `zustand::Verlauf` mit den Phasen `Start`, `Laeuft` und `Stop`. `Verlauf::laeuft` meldet nur in
      `Start` und wechselt nach `Laeuft`; `Verlauf::stop` wechselt aus jeder Phase nach `Stop` und meldet `SERVICE_STOP_PENDING`
      bei jedem Stop. Entscheidung und Meldung stehen unter einer Sperre, so kann kein `SERVICE_RUNNING` zwischen Handler und
      `SERVICE_STOP_PENDING` fallen. Ein zweiter Aufruf und ein Aufruf nach dem Stop bleiben ohne Wirkung: keine Panik, kein zweites
      `SERVICE_RUNNING`, kein `SERVICE_RUNNING` nach `SERVICE_STOP_PENDING`. Eine vergiftete Sperre behält ihre Phase. Die
      Windows-Seite ruft nur diese Entscheidung: `Lauf::laeuft`, der Handler `steuerung` und das `SERVICE_RUNNING` von `dienen`
      (`rust/crates/dienstrahmen/src/sys/windows.rs`, statisch `VERLAUF`). Einheitstests mit der Statusfolge des Rahmens
      (`zustand::tests`): `verlauf_einmal_laeuft_dann_stop`, `verlauf_zweimal_laeuft`, `verlauf_laeuft_nach_dem_stop`,
      `verlauf_stop_vor_jedem_laeuft`, `verlauf_phasen`, `verlauf_nach_vergiftung`. Der Halter ruft `laeuft` weiter je einmal
      (`rust/crates/halter/src/main.rs:249` Startform, `:282` Pipe). Hergeleitet, nicht gemessen: `SetServiceStatus` unter der Sperre
      wartet nicht auf den Handler, die Sperre hält also nur zwei kurze Meldungen gegeneinander. alt: „`Lauf::laeuft` meldet
      `SERVICE_RUNNING` ohne Sperre: Es prüft weder, ob es schon gerufen wurde, noch, ob der Handler den Stop schon gemeldet hat.
      Der Dienst ruft es genau einmal und nie nach dem Stopsignal; das ist Pflicht des Dienstes, nicht des Rahmens. Ein späterer Bau
      kann das im Rahmen erzwingen (OPEN 27).“
    - **Kein Prüfschritt:** `FreierDienst` hat keinen Schritt `pruefen` wie `Dienst`. Seine Prüfungen laufen in `laufen`, also nach dem
      Anlegen des Stop-Ereignisses. Bis `Lauf::laeuft` gilt der Wartehinweis `START_WARTEN_MS` (3000 ms) des einen
      `SERVICE_START_PENDING` (vgl. OPEN 22).
    - **Panik:** Der Rahmen fängt eine Panik von `laufen` (`catch_unwind`), schreibt `<name>: Panik im Dienst; Ende mit 70 ohne
      SERVICE_STOPPED` auf stderr und beendet den Prozess mit 70 (`dienstrahmen::PANIK`), ohne `SERVICE_STOPPED`; der
      Dienststeuerungs-Manager zählt das als Absturz und startet nach Punkt 6 neu (hergeleitet, Muster des vergifteten Locks im
      Plattformdienst). Fäden, die der Dienst selbst startet, fängt der Rahmen nicht. Ein `FreierDienst` hat keinen Haken nach einer
      Panik.
    - **Ereignisse:** `protokoll_ereignis_von(quelle, typ, id, text)` mit `Ereignistyp::Fehler` (1) oder `Warnung` (2) ist der eine Weg
      zu `ReportEventW`; der Fehler von `ReportEventW` wird vor `DeregisterEventSource` gelesen. `protokoll_ereignis(text)` ruft ihn mit
      `wb-plattform`, Warnung und ID 12, wie vorher. Für jede Quelle gilt: Text nur mit Codes, Zahlen und festen Wörtern.
    - **Rechte und Wiederanlauf:** Wiederanlauf wie Punkt 6; die Rechte nur `SeChangeNotifyPrivilege` (Punkt 7 und Nachtrag
      „Einrichtung durch den Installer“, Punkt 6); der Installer setzt beides auch für `wb-halter`. alt: „Rechte und Wiederanlauf wie
      Punkte 5 und 6; der Installer setzt sie auch für `wb-halter`.“
    - Gebaut, unter Linux geprüft (Clippy, Tests, Mutanten im Diff: 2 gefangen, 0 überlebt) und im Kreuzbau für
      `x86_64-pc-windows-gnu` und `x86_64-pc-windows-msvc` geprüft (Clippy); gegengelesen vom Eigentümer des Rahmens; nicht in der VM
      gemessen. alt: „Gebaut, am Mac und im Kreuzbau für `x86_64-pc-windows-gnu` und `x86_64-pc-windows-msvc` geprüft (Clippy); nicht in
      der VM gemessen.“ (Die Prüfung lief unter Linux, nicht am Mac.) Die Messung am echten Dienst führt der Skriptsatz des Halters
      (Halter-Vertrag 2.2a, „Dienstlauf“).

## Nachtrag 16.12.2026: Leser für `wb pruefen` (Dienstrahmen, Filter-Engine)

Herkunft: Entscheid des Orchestrators, 16.12.2026 (Bau der Leser von `wb pruefen`; Paketvertrag, Abschnitt „Leser unter Windows“). Beides
liest nur und ändert nie etwas.

- **Dienst lesen (`dienstrahmen::sys::dienst_lesen(name)`, `rust/crates/dienstrahmen/src/sys/windows.rs`).** Öffnet die Dienstverwaltung mit
  `SC_MANAGER_CONNECT` und den Dienst nur mit `SERVICE_QUERY_STATUS | SERVICE_QUERY_CONFIG`; liest `QueryServiceStatusEx` (Zustand) und
  `QueryServiceConfigW` (`lpServiceStartName`, Puffer 8 KiB, der dokumentierte Höchstwert). Antwort: `Ok(None)` genau bei
  `ERROR_SERVICE_DOES_NOT_EXIST` (1060), sonst `Ok(Some(DienstLage { zustand, konto }))`; jeder andere Fehler, auch 5, ist `Err`. Zwei neue
  `unsafe`-Blöcke (je ein Aufruf, je ein `SAFETY`-Kommentar, Längen und Rückgaben geprüft; der Griff liegt in einem `Steuergriff`).
  Die Prüfung der Antwort (Zustand 1 bis 7, Art des Dienstes, die Lage des Kontonamens im Puffer, UTF-16, höchstens 256 Zeichen) steht
  ohne `unsafe` in `dienstrahmen::dienstlage` und läuft auf jedem System; ein Zeiger außerhalb des Puffers oder ohne Ende ist `None`.
  Ein Zustand zwischen gestartet und gestoppt (Start, Stop, Pause) ist kein Zustand des Lesers: Der Prüfbefehl gibt `nicht_pruefbar`.
  Recht: Die Standardliste eines Dienstes gibt jedem angemeldeten Konto Status und Konfiguration (hergeleitet, an `wb-halter` nicht
  gemessen); eine andere Liste ergibt 5, also `nicht_pruefbar`.
- **Pipe des Halters.** `dienstrahmen::dienstlage::pipe_da(name)` listet `\\.\pipe\` (`std::fs::read_dir`) und vergleicht ohne Rücksicht auf
  Groß- und Kleinschreibung; es öffnet keine Pipe, nimmt keine Instanz und verbindet nicht. Ein Eintrag, der sich nicht lesen lässt,
  bevor der Name gefunden ist, ist ein Fehler, nie „fehlt“. Der Name ist der des Halter-Vertrags (2.2 und 2.2a, Schritt 4):
  `\\.\pipe\wb-halter`. Hergeleitet, nicht gemessen: Die Auflistung von `\\.\pipe\` mit `read_dir` läuft unter Windows ohne Recht
  und ohne Wirkung auf die Instanzen.
- **Filter-Engine lesen (`plattform::sys::wfp_lesen()`, Entscheidung `plattform::wfp::lesen_mit`).** Ruft nur `provider_da`,
  `sublayer_da` und, wenn beide bestehen, `filter_im_sublayer` auf einer Sitzung ohne Flag; keine Transaktion, kein Anlegen, kein Löschen.
  Kein neues `unsafe` (die vorhandenen Aufrufe von `Filterengine`). Ein fehlendes Recht kommt als Code der Engine (5), nie als
  „fehlt“; die Aufzählung verlangt einen Administrator (hergeleitet). Die bekannten Container sind die der Engine selbst: jede
  `AppContainer`-SID mit einem Block dieses Dienstes im eigenen Sublayer (`plattform::wfp::sperr_container`), so wie der Dienst seine
  Projekte nach einem Neustart findet (Nachtrag „Netzgrenze je AppContainer-SID“: „Der Dienst findet seine Filter nach einem Neustart
  über die Aufzählung seines Sublayers“). Eine Projektliste außerhalb der Engine gibt es nicht (die Projektliste der Stelle ist
  „später“, Tabelle der Verträge). Folge, ausdrücklich: Fehlt von einem Projekt das ganze Sperrpaar, ist es für diese Prüfung kein
  Container und `wfp` bleibt `ok`; fehlt ein Block oder liegt nur die alte Form vor, ist es `sperre_fehlt`.

## Nachtrag 02.12.2026: Einrichtung durch den Installer (`wb-plattform --einrichten`, `--entfernen`)

Herkunft: Entscheid des Orchestrators, 02.12.2026 (Zuweisung an den Plattformdienst; Rahmenwerte, `--erst`, `halter.json`,
Codes), mit zwei Nachträgen desselben Tages: ein eigener Code statt 78, die Ladeprüfung und eigene Dateien; die Startform von
`halter.json` und die Liste von `admin\`. Die MSI ruft das Programm als Custom Action (Paket-Vertrag, Teil B3: deferred, als
`SYSTEM`, nach `InstallServices`, vor `StartServices`). Gebaut ist der reine Teil in `rust/crates/plattform/src/einrichten.rs`, der
Windows-Teil in `rust/crates/plattform/src/sys/einrichten_windows.rs`; `rust/crates/plattform/src/sys/windows.rs` bleibt unverändert.
alt: Jedes Argument war ein Aufruffehler (64) mit der Zeile `wb-plattform: kein Argument erlaubt; der Dienststeuerungs-Manager
startet das Programm ohne Argumente`.

1. **Aufruf.** Erlaubt sind genau diese Formen in dieser Reihenfolge: kein Argument (der Dienst wie bisher), `--einrichten`,
   `--einrichten --erst`, `--entfernen`, `--entfernen --rollback`, `--entfernen --alles`. Jede andere Form, auch eine Wiederholung, eine
   andere Reihenfolge und ein Argument ohne UTF-8, endet mit 64 und der Zeile `wb-plattform: unbekannter Aufruf; erlaubt sind kein
   Argument (Dienst), --einrichten [--erst] und --entfernen [--rollback | --alles]`. Außerhalb von Windows enden die fünf Formen der
   Einrichtung mit 69 und der Zeile `wb-plattform: die Einrichtung läuft nur unter Windows (als SYSTEM, aus dem Installer)`. Die
   Nummern der Modi im Ereignis: 1 `--einrichten`, 2 `--einrichten --erst`, 3 `--entfernen`, 4 `--entfernen --rollback`,
   5 `--entfernen --alles`; die Meldungstabelle nennt sie im Text jeder Kennung von 200 bis 299. alt: die fünf Formen ohne
   `--entfernen --alles`, die Zeile mit `--entfernen [--rollback]`, „die vier Formen der Einrichtung“, die Nummern 1 bis 4.
2. **Exitcodes von `wb-plattform`, über alle Modi je eine Bedeutung.**

   | Code | Bedeutung |
   |---|---|
   | 0 | Erfolg |
   | 1 | Der Dienst endete mit einem Fehler des Rahmens (Nachtrag „Dienstrahmen“, Punkt 2) |
   | 5 | Die Suche nach Bibliotheken ließ sich nicht auf System32 beschränken (`dllsuche`, erster Schritt von `main` für Dienst und Einrichtung, Nachtrag „DLL-Suche im Dienstweg“; alt: erster Schritt der Einrichtung) |
   | 64 | Unbekannter Aufruf |
   | 69 | Nicht unter Windows, oder der Dienst ohne den Dienststeuerungs-Manager |
   | 70 | Ein Systemaufruf scheitert (der Win32-Code steht in Zeile und Ereignis), oder ein zurückgelesener Wert weicht ab |
   | 71 | Ein Dienst des Rahmens fehlt, oder ein Ort fehlt, ist umgelenkt, liegt auf einem anderen Volume, hat einen anderen Besitzer oder eine andere Liste als dieser Abschnitt; meldet das System dabei einen Win32-Code (2, 3, 1060, 1332), steht er in Zeile und Ereignis |
   | 73 | Bei `--erst` besteht einer der Ordner einer Ebene, die der Lauf selbst angelegt hat, schon (auch als Link oder Junction). Eine vorhandene Ebene ist nicht mehr 73: Sie wird übernommen, wenn sie eine behaltene eigene Ebene ist, sonst 71 (Punkt 3a, Entscheid des Orchestrators, 18.12.2026). alt: „Bei `--erst` besteht die Ebene oder einer ihrer Ordner schon (auch als Link oder Junction)“ |
   | 77 | Der Prozess läuft nicht als `SYSTEM` (`S-1-5-18`) |
   | 78 | Die Ladeprüfung der C-Laufzeit ist rot (dieselbe Prüfung wie beim Start des Dienstes) |

   alt (Vorschlag des Paketzugs): 78 für „Dienst fehlt oder Ort umgelenkt“. 78 ist die Ladeprüfung; dafür gilt jetzt 71.
3. **Ablauf von `--einrichten`**, in dieser Reihenfolge, fail closed: Der erste Fehler beendet den Lauf mit seinem Code, nichts wird
   still repariert. Einzige Ausnahme ist das Nachholen von `protokoll\` in Schritt 7 (Entscheid des Orchestrators, 05.12.2026).
   1. `dllsuche::haerten("wb-plattform")` (5), als erster Schritt von `main` vor der Auswertung des Aufrufs (Nachtrag „DLL-Suche im
      Dienstweg“).
   2. Der Nutzer des Prozess-Tokens ist `SYSTEM` (77).
   3. Ladeprüfung der C-Laufzeit wie im Nachtrag „Ladeprüfung der C-Laufzeit“, Punkte 1 und 2; die Endpfade kommen aus
      `winsys::kanonisch` (78). Grund: Die Einrichtung läuft als `SYSTEM`; eine fremde Laufzeit in diesem Prozess wöge schwerer als im
      Dienst. Die Grenzen aus Punkt 6 jenes Nachtrags gelten gleich. Scheitert `winsys::kanonisch` ohne Win32-Code, nennen Zeile
      und Ereignis nie 0, sondern 1113 (`ERROR_NO_UNICODE_TRANSLATION`, der Endpfad ist kein gültiges UTF-16) oder 13
      (`ERROR_INVALID_DATA`, jeder andere Fehler und ein Code 0); die Prüfung bleibt rot.
   4. `%ProgramData%` aus `winsys::programmdaten`, nie aus der Umgebung.
   5. Die Dienste `wb-plattform`, `wb-halter` und `wb-stelle` sind eingetragen (`OpenServiceW`, sonst 71 mit 1060; für `wb-stelle`
      der Schritt `dienst_wb-stelle`, vor dem ersten Ordner), und die SIDs ihrer virtuellen Konten lösen auf (`winsys::konto_sid`).
      Die Listen der Ordner nach Punkt 4 nehmen nur die SIDs von `wb-halter` und `wb-modellweg` (`einrichten::Teil::sddl(halter,
      modellweg)`; nur die Liste von `halter\` trägt sie, ebenso `halter.json`), keine nimmt die SID von `wb-plattform`; von
      `wb-stelle` zählt nur der Eintrag (Vertrag `stelle`, Abschnitt 16.2). alt: „Die Listen der Ordner nehmen nur die SIDs von
      `wb-plattform` und `wb-halter`; von `wb-stelle` zählt nur der Eintrag (Vertrag `stelle`, Abschnitt 16.2).“ Fehlt `wb-modellweg`, endet der Lauf mit 71 `dienst_wb-modellweg`. Seine SID ist der zweite Leser
      von `halter\` und `halter.json` (Punkt 4 und 5). alt: „Die Dienste `wb-plattform` und `wb-halter` sind eingetragen (`OpenServiceW`, sonst 71 mit
      1060), und die SIDs ihrer virtuellen Konten lösen auf (`winsys::konto_sid`).“
   6. Nur mit `--erst`: die Ebene und ihre vier Ordner nach Punkt 4, gleich nach der Ebene die Marke `erst-offen` (Punkt 9). Besteht
      die Ebene schon, gilt Punkt 3a statt dieses Schritts (alt: 73 `ebene_anlegen`).
   7. Die Ebene mit `winsys::eltern_oeffnen` öffnen, prüfen und bis zum Ende halten; Besitzer und DACL gleich Punkt 4. Dann `lauf\`,
      `protokoll\`, `halter\` und `admin\`, je ohne Reparse-Punkt geöffnet, als Ordner, nicht umgelenkt (`winsys::nicht_umgelenkt`),
      Besitzer und DACL gleich Punkt 4. Ein fehlender Ordner, eine Umlenkung oder eine andere Liste ist 71; gleich nach `--erst` ist
      eine andere Liste ein Fehler beim Zurücklesen (70).
      Ausnahme (Entscheid des Orchestrators, 05.12.2026): Fehlt `protokoll\` ohne `--erst` (Aktualisierung von einer Fassung ohne
      diesen Ordner, Reparatur), legt der Lauf ihn an. Das geschieht erst, nachdem die Liste der Ebene geprüft ist; ist sie falsch,
      endet der Lauf mit 71, und nichts wird angelegt. Angelegt wird wie in Punkt 4 mit `CreateDirectoryW` und der Liste beim
      Anlegen; meldet der Aufruf 183, wird der Eintrag wie ein bestehender Ordner geprüft. Der neue Ordner wird zurückgelesen (eine
      andere Liste ist 70). Ein Fehler des Anlegens ist 70 mit dem Schritt `protokoll_anlegen`. Ein bestehender Ordner wird nie
      verändert; eine andere Liste bleibt 71. Jeder andere fehlende Ordner bleibt 71, bis er einzeln entschieden ist. Nicht still: Endet
      der Lauf sonst mit 0, nennen Zeile und Ereignis das Anlegen mit dem Code 0, dem Schritt `protokoll_angelegt` und der Zahl 2
      (`wb-plattform --einrichten: 0 plattform.einrichten_protokoll_angelegt (Fehler 2)`); jeder spätere Fehler geht vor.
   8. `halter.json` nach Punkt 5.
   9. Für die vier Dienste von `einrichten::DIENSTE` (`wb-plattform`, `wb-halter`, `wb-stelle`, `wb-modellweg`) die Rahmenwerte
      nach Punkt 6, gesetzt und zurückgelesen. alt: „Für die drei Dienste von `einrichten::DIENSTE` (`wb-plattform`, `wb-halter`,
      `wb-stelle`) die Rahmenwerte nach Punkt 6, gesetzt und zurückgelesen.“ alt: „Für `wb-plattform` und `wb-halter` die Rahmenwerte nach Punkt 6, gesetzt und zurückgelesen.“
   10. Die sechs Einträge der Filter-Engine nach Punkt 7 (alt: „Die fünf Einträge“).
   11. Nur ohne `--erst`: die eigene, leere Marke `erst-offen` entfernen (Punkt 9); eine fremde, nicht leere oder umgelenkte Marke ist
       71 mit dem Schritt `marke` (Paket-Vertrag, Teil B4). Ebenso die eigene, leere Marke `daten-behalten` (Punkt 3a), sonst 71 mit dem
       Schritt `behalten`. alt: nur `erst-offen`.
3a. **Neuinstallation über eine behaltene Ebene** (Entscheid des Orchestrators, 18.12.2026, Punkt 1; Paket-Vertrag, Abschnitt
   „Behaltene eigene Ebene: Neuinstallation darüber“). Eine Deinstallation ohne `PURGE=1` lässt die Ebene mit den Daten des Halters und
   der Stelle stehen. Damit eine spätere Erstinstallation sie übernehmen kann, gilt:
   1. **Marke.** `--entfernen` und `--entfernen --alles` legen als letzten Schritt der Ordner die Marke
      `%ProgramData%\agent-workbench\daten-behalten` an (`einrichten::BEHALTEN`), wenn die Ebene danach noch steht, eigen ist
      (`winsys::eltern_oeffnen` wie in Punkt 3.7) und die Liste der Ebene trägt; Liste `O:BAG:SYD:P(A;;FA;;;SY)(A;;FA;;;BA)` (wie
      `erst-offen`) beim Anlegen, zurückgelesen (sonst 70 `behalten_liste`). Eine vorhandene Marke dieser Liste bleibt, eine andere Liste
      ist 71 `behalten_liste`, eine Junction an ihrer Stelle 71 `behalten`. Eine fremde oder fehlende Ebene bekommt keine Marke.
      `--entfernen --alles` nimmt die Marke vor der Ebene mit (sonst 71 `behalten_entfernen` bei einer Junction). `--entfernen --rollback`
      ändert nichts an ihr.
   2. **Prüfung vor jedem Schritt.** Findet `--einrichten --erst` die Ebene vor (`CreateDirectoryW` meldet 183, auch für einen Link oder
      eine Junction), prüft es sie nur lesend, bevor es irgendetwas anlegt oder schreibt: die Ebene mit `winsys::eltern_oeffnen` (ein
      Ordner, nicht umgelenkt, auf dem Volume von `%ProgramData%`, von den Administratoren gehalten; sonst 71 `ebene`), Besitzer und DACL
      genau die Liste der Ebene (71 `ebene_liste`); die Marke `daten-behalten` als Ordner ohne Reparse-Punkt mit genau ihrer Liste
      (fehlt sie oder ist sie umgelenkt: 71 `behalten`, andere Liste oder anderer Besitzer: 71 `behalten_liste`); keine Marke
      `erst-offen` (71 `marke`: ihr Rollback nähme die Daten des Halters); jeder Ort dieses Abschnitts, der steht, mit seiner Liste:
      `lauf\`, `protokoll\`, `admin\` nach Punkt 4, `halter\` mit der Liste von Punkt 4 oder der früheren (ein Leser), `stelle\` nach dem
      Vertrag `stelle` 16.5 (71 `<ort>_liste`, eine Umlenkung 71 `<ort>`); `halter.json` mit seiner oder der früheren Liste
      (71 `halter_json_liste`), `stelle.json` und die Einstellungen so gelesen, wie die Stelle sie liest (71 `stelle_json` usw.). Ein
      fehlender Ort ist keine Abweichung. Ein Systemaufruf, der dabei scheitert, ist 70 mit seinem Code. Die Datenordner unter `halter\`
      und `stelle\` liest dieser Schritt nicht; Halter und Stelle prüfen sie bei ihrem Start, wie nach einem Update. Auch Einträge der
      Ebene, die dieser Abschnitt nicht nennt, liest er nicht; schreiben dürfen dort nach der geprüften Liste nur Administratoren und
      `SYSTEM`.
   3. **Übernahme.** Danach läuft der Rest wie ohne `--erst` (Punkt 3, Schritte 7 bis 10), mit drei Unterschieden: Jeder fehlende Ordner
      von Punkt 4 wird mit seiner Liste angelegt (die Deinstallation nahm `lauf\`, `protokoll\` und `admin\`); keine Marke `erst-offen`
      entsteht; Schritt 11 entfällt, die Marke `daten-behalten` bleibt bis zur Commit-Aktion. Der Lauf endet mit 0, dem Schritt
      `ebene_uebernommen` und der Zahl 183 (`wb-plattform --einrichten --erst: 0 plattform.einrichten_ebene_uebernommen (Fehler 183)`),
      jeder Fehler geht vor.
   4. **Was die Übernahme ändert.** Sie löscht nichts und überschreibt keine Datei. Sie legt `lauf\`, `protokoll\` und `admin\` an, wo sie
      fehlen; hebt `halter\` und `halter.json` mit der früheren Liste auf die Liste mit beiden Lesern an, je mit seiner Marke wie bei
      einem Update (Nachtrag zum Leser `wb-modellweg`); legt `halter.json`, `stelle\`, `stelle.json` und die Einstellungen in der
      Startform an, nur wo sie fehlen; setzt die Rahmenwerte der Dienste, die Einträge der Filter-Engine und die Einträge der Fähigkeit
      wie jeder Lauf. Die Commit-Aktion `--einrichten` entfernt danach die Marke `daten-behalten` und die Marken der Leser.
   5. **Rollback.** Scheitert die Installation nach der Übernahme, findet `--entfernen --rollback` keine Marke `erst-offen`: Es senkt nur
      angehobene Leser zurück und nimmt sonst nichts. Die Daten und die Marke `daten-behalten` bleiben, die nächste Erstinstallation
      übernimmt die Ebene wieder. Die von diesem Lauf angelegten leeren Ordner `lauf\`, `protokoll\`, `admin\` bleiben stehen, ebenso die
      Einträge der Filter-Engine und der Fähigkeit (hergeleitet; offen, ob sie gehen sollen).
   Begründung der Prüfstelle: Die Bedingung der MSI sieht nur den Namen der Marke (AppSearch), nicht Besitzer, Liste oder Umlenkung.
   `--erst` läuft als `SYSTEM`, hält die Ebene am Griff und bricht vor dem ersten Schritt ab; sein 71 lässt die MSI zurückrollen.
   Fälle: `entfernen_setzt_die_marke_einer_behaltenen_ebene`, `entfernen_mit_fremder_marke_endet_mit_71`,
   `erst_uebernimmt_eine_behaltene_eigene_ebene`, `erst_hebt_in_der_behaltenen_ebene_die_alte_leserliste_an`,
   `rollback_einer_uebernahme_laesst_die_ebene_fuer_die_naechste`, `erst_ueber_fremder_ebene_ist_71_vor_jedem_schritt` (keine Marke,
   falscher Besitzer, abweichende Liste, Junction, fremde Marke, `erst-offen`), `erst_ueber_ebene_mit_abweichendem_ort_ist_71_vor_jedem_schritt`,
   `eine_fremde_ebene_bleibt_nach_dem_rollback_wie_sie_war`. alt: kein Punkt 3a; eine vorhandene Ebene war bei `--erst` immer 73.
4. **Ebene und Ordner.** `--erst` legt `%ProgramData%\agent-workbench`, dann `lauf\`, `protokoll\`, `halter\` und `admin\` mit `CreateDirectoryW`
   an, die Sicherheitsbeschreibung schon beim Anlegen (aus der SDDL, nie nachträglich). Besteht ein Eintrag dieses Namens, auch ein
   Link oder eine Junction, scheitert der Aufruf mit 183; der Lauf endet dann mit 73, und nichts danach geschieht; für die Ebene selbst
   gilt Punkt 3a (alt: auch für die Ebene 73). Ohne `--erst`
   (Aktualisierung, Reparatur) legt der Lauf keinen Ordner an, außer `protokoll\` nach Punkt 3, Schritt 7. Die Listen (`<halter>` ist die SID von `NT SERVICE\wb-halter`):

   | Ordner | SDDL |
   |---|---|
   | Ebene | `O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)` (wie `EBENE_SDDL` in `rust/paket/bau.py`) |
   | `lauf\` | `O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;;0x100020;;;BU)` (wie `LAUF_SDDL` in `rust/paket/bau.py`) |
   | `protokoll\` | die Liste von `lauf\` (`PROTOKOLL_SDDL` gleich `LAUF_SDDL` in `rust/crates/plattform/src/einrichten.rs`) |
   | `halter\` | `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;<halter>)(A;;0x1200a9;;;<modellweg>)` (Halter-Vertrag, Abschnitt 2.2a); alt: `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;<halter>)` |
   | `admin\` | die Liste der Ebene: geschützt, beim Anlegen gesetzt; Administratoren und `SYSTEM` voll, Nutzer lesen; kein Schreibrecht für Nutzer oder Dienst-SIDs |

   Verglichen werden Besitzer und DACL (`ConvertSecurityDescriptorToStringSecurityDescriptorW` mit `OWNER` und `DACL`), nicht die
   Gruppe. Die DACL muss geschützt sein (`P`); das Flag `AI` setzt das System selbst und zählt nicht. Die Einträge zählen in ihrer
   Reihenfolge mit Typ, Flags, Maske und SID; eine Maske gilt gleich, ob sie als Buchstaben (`FA`) oder als Zahl (`0x1f01ff`) steht.
   Jeder Text, den der Vergleich nicht lesen kann, ist ungleich. `<modellweg>` ist die SID von `NT SERVICE\wb-modellweg`. Die alte
   Liste von `halter\` ist 71 `halter_liste`, wie jede andere Liste.
5. **`halter.json`.** `CreateFileW` mit `CREATE_NEW` und der Beschreibung `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<halter>)(A;;FR;;;<modellweg>)`
   beim Anlegen (alt: `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<halter>)`); Inhalt genau die Startform `{"fassung":1,"konten":{},"rollen":{},"ziele":{},"server":{},"kids":{}}` (Halter-Vertrag,
   `rust/spec/halter/README.md`, Abschnitt 2.2a; ohne Zeilenende). Besteht die Datei, bleibt sie unverändert, auch bei einer
   Aktualisierung. Danach öffnet der Lauf sie mit `winsys::verwaltet_oeffnen_leser` und den Lesern [Halter, Dienstteil des
   Modellwegs]. Eine Verletzung ist 71. Die Liste muss genau diese sein. Eine gerade angelegte Datei mit anderer Liste ist 70. Eine
   vorhandene Datei mit anderer Liste ist 71 `halter_json_liste`, auch mit der alten Liste (kein Update-Pfad; Vertrag `modellweg`,
   OPEN 55). alt: „Danach öffnet der Lauf sie mit `winsys::verwaltet_oeffnen` und der SID des Halters als Leser (die Prüfung des
   Halters beim Start); eine Verletzung ist 71. Eine gerade angelegte Datei muss zusätzlich genau ihre Liste tragen (sonst 70).“
   Stand 02.12.2026: Der Leser des Halters verlangt unter Windows mindestens ein Konto in `konten` und endet mit dieser Form mit 78,
   bis er die Startform annimmt (eigener Zug des Halters).
6. **Rahmenwerte.** Für jeden Dienst: die Rechte je Dienst (`einrichten::rechte_von`; `ChangeServiceConfig2W` mit
   `SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO`), `dienstrahmen::sys::wiederanlauf_setzen` (Punkt 6) und der SID-Typ
   `SERVICE_SID_TYPE_UNRESTRICTED` (`ChangeServiceConfig2W` mit `SERVICE_CONFIG_SERVICE_SID_INFO`; Nachtrag „Startform des
   Plattformdienstes“). Die Rechte sind für `wb-plattform` genau `SeChangeNotifyPrivilege` (`einrichten::RECHTE_PLATTFORM`;
   Zuordnung des Orchestrators, 03.12.2026; Grund im Nachtrag „Startform des Plattformdienstes“, Rechte des Dienstes) und für
   `wb-halter` ebenso genau `SeChangeNotifyPrivilege` (`einrichten::RECHTE_HALTER`; Entscheid des Orchestrators, 03.12.2026;
   gemessen am 03.12.2026 in der Windows-VM, Halter-Vertrag Abschnitt 2.2a, „Dienstlauf“, und OPEN 48) und für `wb-stelle` ebenso
   genau `SeChangeNotifyPrivilege` (`einrichten::RECHTE_STELLE`; Vertrag `stelle`, Abschnitt 16.2) und für `wb-modellweg` ebenso genau
   `SeChangeNotifyPrivilege` (`einrichten::RECHTE_MODELLWEG`; Vertrag `modellweg`, 17a.10, Punkt 3, „Rechte“; alt: ohne `wb-modellweg`).
   alt: „für `wb-halter` die
   Liste des Rahmens (`dienstrahmen::konfig::RECHTE`, Nachtrag „Dienstrahmen“, Punkt 5)“. Zurückgelesen werden die
   Rechte (`QueryServiceConfig2W` mit `SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO`: genau die Liste des Dienstes, in beliebiger
   Reihenfolge; `rahmen_gleich`), Rücksetzzeit, Aktionen und Schalter (`dienstrahmen::sys::wiederanlauf_lesen`) und der SID-Typ.
   Jede Abweichung ist 70, auch die alte Liste mit `SeImpersonatePrivilege` bei einem der Dienste. Damit setzt der Installer
   die Werte, die Punkt 7 des Nachtrags „Dienstrahmen“ verlangt, mit der Liste je Dienst für die Rechte. alt: „Jede Abweichung ist
   70, auch die alte Liste mit `SeImpersonatePrivilege` bei `wb-plattform`. Damit setzt der Installer die Werte, die Punkt 7 des
   Nachtrags „Dienstrahmen“ verlangt, mit dieser einen Ausnahme für die Rechte von `wb-plattform`.“
   alt: „Für jeden Dienst: `dienstrahmen::sys::rechte_setzen` (Nachtrag „Dienstrahmen“, Punkt 5), […] Zurückgelesen werden die
   Rechte (`QueryServiceConfig2W` mit `SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO`: genau die zwei, in beliebiger Reihenfolge) […]
   Damit setzt der Installer die Werte, die Punkt 7 des Nachtrags „Dienstrahmen“ verlangt.“
7. **Filter-Engine** (Tabelle „Bausteine und Rechte“, A122). Für die SID von `NT SERVICE\wb-plattform` je ein erlaubender Eintrag
   ohne Flags: Engine `0xC`, Container der Provider `0x21`, Container der Sublayer `0x21`, Container der Filter `0x21`, Schichten
   `FWPM_LAYER_ALE_AUTH_CONNECT_V4` und `_V6` je `0x2` (`FwpmEngineOpen0` mit `RPC_C_AUTHN_WINNT`; `Fwpm*GetSecurityInfo*0` und `Fwpm*SetSecurityInfo*0`, nur die
   DACL). Ist der Eintrag schon genau so da (genau ein nicht geerbter Eintrag dieser SID), schreibt der Lauf nichts. Sonst fallen alle
   nicht geerbten Einträge dieser SID weg, der neue steht hinter dem letzten nicht geerbten und vor den geerbten; alle anderen Einträge
   bleiben, wie sie stehen. Danach liest der Lauf zurück; fehlt der genaue Eintrag, ist das 70. Die Form folgt der Probe des Entwurfs
   der Windows-Plattform (Frage 10a), die dieselben fünf Einträge so setzte. Den Container der Provider (`FwpmProvider*SecurityInfoByKey0`
   mit leerem Schlüssel) nennt Punkt 7 seit dem 09.12.2026: In W16 Lauf 3 scheiterte `projekt_neu` ohne diesen Eintrag zweimal
   mit `quelle=engine schritt=provider code=0x00000005`. Die Maske `0x21` folgt dem Container der Sublayer, bis die Messung in der
   VM die nötigen Rechte für `FwpmProviderAdd0` und das Lesen des eigenen Providers nennt. `--entfernen` nimmt den Eintrag wie die
   anderen fünf (Punkt 9). alt: „Engine `0xC`, Container der Sublayer `0x21`, Container der Filter `0x21`, Schichten
   `FWPM_LAYER_ALE_AUTH_CONNECT_V4` und `_V6` je `0x2`“.
8. **Zeile und Ereignis.** Bei einem Code außer 0 steht eine Zeile ohne Pfad und ohne SID auf stderr, etwa
   `wb-plattform --einrichten --erst: 73 plattform.einrichten_ebene_anlegen (Fehler 183)`. Jeder Lauf schreibt ein Ereignis der
   Quelle `wb-plattform` ins Protokoll Application: Kennung 200 plus Exitcode (200, 201, 205, 264, 269, 270, 271, 273, 274, 277, 278; alt: ohne 274),
   Typ Information bei 0 und Fehler sonst, kein Text,
   8 Byte Daten (Win32-Code des Schritts und Nummer des Modus, je 32 Bit little endian; Modus 1 `--einrichten`, 2 `--einrichten
   --erst`, 3 `--entfernen`, 4 `--entfernen --rollback`). Scheitert das Ereignis, bleibt der Code, und eine zweite Zeile nennt den
   Fehler. Die Quelle trägt die MSI vor der Aktion ein (Paket-Vertrag, Teil B3). Die Einrichtung nutzt unter der Quelle
   `wb-plattform` nur den Bereich 200 bis 299, der Dienst nur 70, 99 und 101 bis 118 (Nachtrag „Ereignisprotokoll des
   Plattformdienstes“); die Bereiche überschneiden sich nicht (Entscheid des Eigentümers der Ereignis-IDs, 03.12.2026; Fall
   `ereignis_ids_der_einrichtung_liegen_in_200_bis_299_und_treffen_keine_id_des_dienstes`). Die Kennung 299 ist das Ereignis vor dem
   Löschen eines Datenordners des Halters (Punkt 9, „Das Löschen eines Baums“), 200 plus der Exitcode 99, den die Einrichtung nie hat;
   ihre Zeile in der Meldungstabelle nennt die drei Zahlen der Daten (Entscheid des Orchestrators, 03.12.2026, Punkt 5). alt: 299 ist die
   Zeile des Exitcodes 99 „ohne eigene Bedeutung“. Gemessen ist die Kennung gleich dem
   Exitcode (VM, 02.12.2026 und 03.12.2026); 200 plus Exitcode ist aus dem Code hergeleitet und noch nicht gemessen. alt: „Kennung
   gleich dem Exitcode“.
9. **`--entfernen [--rollback | --alles]`** (alt: `--entfernen [--rollback]`). `SYSTEM` (77), `%ProgramData%`, dann `admin\`, `lauf\`,
   `halter\` und zuletzt die Ebene. Die
   Ebene prüft der Lauf zuerst wie in Punkt 3.7 mit `winsys::eltern_oeffnen` (kein Reparse-Punkt, nicht umgelenkt, Volume des
   Windows-Ordners, Besitzer, Liste) und schließt diesen Griff wieder, weil er das Löschen nicht teilt. Eine Umlenkung, ein anderes
   Volume oder eine andere Art ist 71, ein anderer Fehler des Systems 70, je mit dem Schritt `ebene_entfernen`. Fehlt die Ebene, hat
   sie einen anderen Besitzer, oder gibt ihre Liste anderen das Löschen, bleibt sie ohne Fehler. Danach wird jeder Ordner, die Ebene
   eingeschlossen, mit `DELETE` ohne Reparse-Punkt geöffnet, als Ordner und nicht umgelenkt geprüft (Umlenkung 71). Nur ein Ordner,
   dessen Besitzer und DACL genau die Liste aus Punkt 4 tragen, gilt als eigen. Ein eigener, leerer Ordner geht über seinen Griff
   (`SetFileInformationByHandle` mit `FileDispositionInfo`); ein nicht leerer (145) und ein fremder bleiben, ohne Fehler. Ohne
   auflösbares Konto des Halters bleibt `halter\`. `halter\` und `halter.json` gelten mit der neuen und mit der alten Liste als
   eigen. Ohne auflösbares Konto von `wb-modellweg` gilt nur die alte. `halter.json` löscht `--entfernen` nie; damit bleiben `halter\` und die Ebene, sobald
   die Datei besteht. alt: „Jeder Ordner wird mit `DELETE` ohne Reparse-Punkt geöffnet und geprüft wie in Punkt 3.7“; der Code
   prüfte die Ebene dabei nur wie einen Ordner, ohne das Volume.

   `--entfernen` nimmt vor der Ebene auch eine eigene, leere Marke `erst-offen` (Liste `O:BAG:SYD:P(A;;FA;;;SY)(A;;FA;;;BA)`).

   **Rollback nur zur Erstinstallation, nur für einen Lauf von `--erst`, der nicht durchging** (Paket-Vertrag
   `rust/spec/paket/README.md`, Nachtrag „Rollback der Erstinstallation (Teil B4)“, 03.12.2026). Der Installer plant
   `--entfernen --rollback` nur als Rückwärtsaktion zu `--einrichten --erst`, nie zu `--einrichten` ohne `--erst`, und
   `--einrichten` als Commit-Aktion der Erstinstallation. `--erst` legt gleich nach der Ebene die Marke `erst-offen` an;
   `--einrichten` ohne `--erst` (die Commit-Aktion, jedes Update, jede Reparatur) entfernt sie. Der Rollback liest nur, was auf der
   Platte steht: Eine Ebene, die nicht eigen ist, bleibt. Ohne eigene Marke geht nur eine eigene, leere Ebene. Mit eigener Marke geht
   zuerst `halter.json`, nur mit der Liste aus Punkt 5 und genau der Startform (sonst bleibt alles, Schritt `halter_json_entfernen` bei
   einem Fehler des Systems), dann in einem eigenen `halter\` die Ordner `halter\geheim\` und `halter\protokoll\` samt Inhalt (das
   Löschen eines Baums unten; Paket-Vertrag, OPEN 42 a; Halter-Vertrag, W8), dann `admin\`, `lauf\` und `halter\`, je eigen und leer,
   und erst wenn alle drei weg sind, die Marke und die Ebene. Eine umgelenkte Marke ist 71 mit `rollback_marke`; ein umgelenkter Ordner
   des Halters ist 71 mit `halter_geheim_entfernen` oder `halter_protokoll_entfernen`. alt: ohne `halter\geheim\` und
   `halter\protokoll\`. Eine bestehende Installation hat keine Marke mehr; der Rollback nimmt
   ihr nichts, auch nach einem gescheiterten Update, einer Reparatur, ohne `halter.json` und wenn `--erst` ihre Ebene vorfand und mit 71 abbrach (alt: mit 73).
   alt: „**Rollback nur zur Erstinstallation.** Der Installer plant `--entfernen --rollback` nur als Rückwärtsaktion zu
   `--einrichten --erst`, nie zu `--einrichten` ohne `--erst` (Aktualisierung, Reparatur). Grund (Gegenlesung des Plattformdienstes,
   02.12.2026, hergeleitet): Eine Aktualisierung ruft `--einrichten` ohne `--erst`; scheitert sie danach, etwa mit 70 an der
   Filter-Engine, und rollt der Installer mit `--entfernen --rollback` zurück, nähme der Lauf die leeren eigenen Ordner `admin\` und
   `lauf\` der alten Installation. Danach endet `--einrichten` mit 71 (Ordner fehlt) und `--erst` mit 73 (Ebene besteht); ohne
   Handarbeit ließe sich die Installation nicht mehr reparieren. Der Code verhindert diesen Fall zusätzlich, ohne Zustand des
   zurückgerollten Laufs: Besteht `halter\halter.json` (ein Eintrag dieses Namens, auch ein Link), entfernt `--rollback` nichts und
   endet mit 0. Kann das System das nicht sagen, ist das 70 mit dem Schritt `rollback_halter_json`. Eine alte Installation trägt die
   Datei, weil `--erst` sie gleich nach den Ordnern anlegt (Punkt 3.8) und `--entfernen` sie nie löscht. Scheiterte eine
   Erstinstallation nach `halter.json`, blieben `halter\` und die Ebene ohnehin stehen; der Wächter ändert dort nur, dass auch
   `admin\` und `lauf\` bleiben. Scheiterte sie vorher, fehlt die Datei, und `--rollback` entfernt wie `--entfernen` jeden eigenen
   leeren Ordner. Nicht gedeckt ist eine alte Installation ohne `halter.json` (die Datei von Hand gelöscht). Die Rückwärtsaktion, die
   nur entfernt, was derselbe Lauf angelegt hat, bringt Teil B4 (Paket-Vertrag `rust/spec/paket/README.md`, OPEN 42: Rollback der
   angelegten Ordner).“ Davor: „`--rollback` hat dieselbe Wirkung; der Schalter steht nur im Ereignis.“ Der Grund, den Rollback nicht
   zu `--einrichten` ohne `--erst` zu planen, gilt weiter.

   **`--entfernen` und `--entfernen --alles`, die Aktionen von `msiexec /x`** (Paket-Vertrag, Nachtrag „Entfernen und `PURGE=1`
   (Teil B4, OPEN 42 b)“; Entscheid des Orchestrators, 03.12.2026). Die MSI ruft beim Entfernen, das kein Upgrade ist, nach
   `StopServices` und vor `DeleteServices` `--entfernen`, mit der Eigenschaft `PURGE=1` stattdessen `--entfernen --alles`.
   `--entfernen` wirkt wie oben: `admin\`, `lauf\` und die Marke gehen, die Daten des Halters und `halter.json` bleiben, mit ihnen
   `halter\` und die Ebene. `--entfernen --alles` prüft die Ebene zuerst wie in Punkt 3.7 (eine Umlenkung ist 71 mit
   `ebene_entfernen`, bevor ein Ordner oder eine Datei geht; alt: „bevor etwas geht“, vor den Einträgen der Filter-Engine unten). Nur in einer eigenen Ebene gehen vor `halter\` zusätzlich `halter.json` mit der Liste aus
   Punkt 5 und jedem Inhalt und die Ordner `halter\geheim\`, `halter\protokoll\` und `halter\modellwahl\` samt Inhalt. Ebenso
   gehen dort vor `protokoll\` und `lauf\` die Ordner der Personen `protokoll\<SID>\` und `lauf\<SID>\` samt Inhalt, je nur mit
   dem Namen einer SID, genau der Liste, die das Paket für diese SID setzt, und nur paketeigenen Einträgen (Paket-Vertrag,
   Nachtrag „Entfernen und `PURGE=1`“, Punkt 5, Absatz „Ordner der Personen“; Ereignis 299 mit den Nummern 7 und 8). alt: Die
   Ordner der Personen blieben und hielten `lauf\` und die Ebene. Steht die
   Ebene am Ende noch, ist das 71 mit dem Schritt `ebene_bleibt`. Ein Upgrade entfernt nichts.

   **Das Löschen eines Baums** (`System::baum_pruefen` und `System::baum_loeschen`, Windows-Teil in `src/sys/einrichten_windows.rs`),
   für die Ordner der Daten des Halters. alt: ein Zug `System::baum_entfernen` für beide Phasen. Form und Gründe:
   - **Wurzel.** Die Wurzel wird wie in `ordner_entfernen` über ihren Pfad geöffnet, mit `DELETE`, ohne Reparse-Punkt
     (`FILE_FLAG_OPEN_REPARSE_POINT`), als Ordner geprüft und mit `winsys::nicht_umgelenkt` gegen eine Umlenkung auf dem Weg. Ihre Liste
     muss die Liste sein, die `winsys::eigen_anlegen` dem Halter gibt (`O:<halter>D:P(A;OICI;FA;;;<halter>)`); sonst bleibt alles. Der
     Ordner darüber (`halter\`) und die Ebene sind vorher als eigen geprüft. Eine Wurzel, die ein Reparse-Punkt ist, ist
     `Fehler::Umgelenkt`.
   - **Kein Pfad unterhalb der Wurzel.** Jeder Eintrag wird über seinen Namen relativ zum offenen Griff seines Ordners geöffnet
     (`NtCreateFile` mit `RootDirectory`), mit `FILE_OPEN_REPARSE_POINT`, und gehalten, ohne das Löschen zu teilen. Die Namen kommen aus
     dem Griff des Ordners (`GetFileInformationByHandleEx`, `FileFullDirectoryInfo`); ein Name mit `\`, `/`, `:`, NUL, `.` oder `..` wird
     nie geöffnet. Damit gibt es kein Rennen zwischen Prüfen und Öffnen über einen Pfad: Kein gehaltener Ordner kann umbenannt oder
     ersetzt werden, und jeder Eintrag ist genau der Eintrag in seinem gehaltenen Ordner. `winsys::eigen_loeschen` öffnet die Einträge
     ebenso relativ zum Griff ihres gehaltenen Ordners (`NtOpenFile` mit `RootDirectory` und `FILE_OPEN_REPARSE_POINT`; Befund des
     Gegenlesens vom 10.12.2026, alt: „öffnet die Einträge über Pfade unter gehaltenen Ordnern“), prüft den Besitzer aber als das
     eigene Konto; der Installer läuft als `SYSTEM`, die Daten gehören dem Halter. Darum steht der Zug hier, mit derselben Regel für
     Reparse-Punkte.
   - **Reparse-Punkte.** Ein Reparse-Punkt unterhalb der Wurzel (Junction, Link, Mount-Punkt) ist ein Eintrag: Er wird nie geöffnet,
     in ihn wird nicht abgestiegen, und er geht als er selbst; sein Ziel bleibt unberührt. Grund: Abbrechen ließe die Ebene stehen, und
     jede neue Erstinstallation bräche ab; den Eintrag selbst zu entfernen berührt das Ziel nicht, weil der Griff den Reparse-Punkt
     selbst hält. Auch er muss dem Halter gehören.
   - **Erst prüfen, dann löschen.** Jeder Eintrag des ganzen Baums wird zuerst geöffnet und geprüft: Sein Besitzer muss das Konto des
     Halters sein. Ein einziger Eintrag eines anderen Besitzers, ein Name, der sich nicht öffnen lässt, ein Baum mit mehr als 4096
     Einträgen oder tiefer als 16 Ebenen lässt den ganzen Baum stehen. Erst dann gehen die Einträge, die tiefsten zuerst, je über den
     eigenen Griff (`FileDispositionInfoEx` mit POSIX-Semantik und ohne Rücksicht auf das Schreibschutz-Attribut, sonst
     `FileDispositionInfo`). Kommt in der Zeit ein neuer Eintrag in einen Ordner, bleibt er mit seinem Ordner (`NichtLeer`); was bis
     dahin ging, bleibt weg. Schreiben können dort nur der gestoppte Halter, Administratoren und `SYSTEM`. Die erste Phase ist
     `baum_pruefen`: Sie gibt den gehaltenen Baum (`WinBaum`: Wurzel, alle Einträge, die Rechte) mit der Zahl der Einträge unter der
     Wurzel zurück und löscht nichts. Die zweite Phase ist `baum_loeschen`. Fällt der gehaltene Baum ohne `baum_loeschen` weg, schließen
     alle Griffe, und nichts geht; die Rechte gehen erst nach dem letzten Griff zurück.
   - **Ereignis vor dem Löschen** (Entscheid des Orchestrators, 03.12.2026, Punkt 5; Paket-Vertrag, Nachtrag „Entfernen und `PURGE=1`“,
     Punkt 7). Zwischen den Phasen schreibt der Lauf je Datenordner das Ereignis 299 mit der Zahl der Einträge, der Nummer des Ordners
     und der Nummer des Modus (`einrichten::loeschdaten`, 12 Byte). Scheitert es, geht nichts von diesem Ordner, und der Lauf endet mit
     70 und dem Schritt `halter_<name>_ereignis`. Ohne Löschen (Ordner fehlt, fremd, Fehler der Prüfung) gibt es kein Ereignis. Das
     Löschen ist endgültig; ein Rollback des Entfernens bringt nichts zurück.
   - **Rechte.** Die Listen des Halters nennen nur seine Dienst-SID, nicht `SYSTEM`. Für den Zug schaltet der Lauf
     `SeBackupPrivilege` und `SeRestorePrivilege` seines Tokens ein und danach auf den alten Stand zurück; jedes Öffnen trägt die
     Absicht einer Sicherung (`FILE_FLAG_BACKUP_SEMANTICS`, `FILE_OPEN_FOR_BACKUP_INTENT`). Die Rechte erweitern nur, was ein Öffnen
     darf; jede Prüfung von Liste und Besitzer bleibt. Fehlt ein Recht im Token (ein Standardkonto im Test), bleibt es aus, und die
     Listen entscheiden allein. Dass ein Lauf als `SYSTEM` aus dem Installer beide Rechte im Token hat, ist hergeleitet, nicht gemessen.
   - **`unsafe`.** Jeder neue Block steht in `src/sys/einrichten_windows.rs`, je mit `SAFETY`. Das Ereignis 299 nutzt dieselben zwei
     Blöcke wie das Ereignis des Laufs (`ereignis_schreiben`); es kommt kein Block hinzu. `kind_oeffnen` übernimmt den Griff nur, wenn
     `NtCreateFile` einen nicht negativen Status meldet und der Griff nicht null ist: Nach einem gescheiterten Aufruf sichert kein
     Vertrag zu, dass der Wert ein Griff dieses Laufs ist, und sein Schließen träfe womöglich einen fremden Griff. alt: Übernahme bei
     jedem Griff ungleich null, Prüfung des Status erst danach.
   - **Threads.** Im Modus der Einrichtung startet `wb-plattform` keinen eigenen Thread: `programm` ruft `einrichten::programm`
     (`rust/crates/plattform/src/lib.rs`, Zeile 59), und nur der Dienstweg startet Threads (`kern_bauen` und `wachen` in
     `src/sys/windows.rs`). Dass `Sicherungsrechte` das Token des ganzen Prozesses ändert, betrifft darum nur Threads, die Windows selbst
     im Prozess hält (etwa Arbeiter des Laders); das ist hergeleitet, nicht gemessen.

   **Die Einträge der Filter-Engine beim Entfernen** (Entscheid des Orchestrators, 03.12.2026: „Filter-Engine-Eintraege: beim
   Entfernen in BEIDEN Wegen (/x und PURGE=1) die eigenen Eintraege entfernen; das ist Systemkonfiguration, keine Nutzerdaten.“).
   - **Was eigen ist.** Der Installer schreibt in die Filter-Engine nur die sechs Einträge aus Punkt 7: je einen erlaubenden,
     nicht geerbten Eintrag (ACE) für die SID von `NT SERVICE\wb-plattform` in der DACL der Engine, der Container der Provider, der
     Sublayer und der Filter und der Schichten `FWPM_LAYER_ALE_AUTH_CONNECT_V4` und `_V6`. Eigen ist jeder nicht geerbte Eintrag dieser SID, jeder
     Art, Maske und Flags; die SID kommt aus `winsys::konto_sid` und ist für dieses Dienstkonto fest. Einen eigenen Provider,
     Sublayer und Filter legt der Dienst seit dem Nachtrag „Netzgrenze je AppContainer-SID (Schritt N1)“ an: Provider
     `wb-plattform` (`e3b7e26e-8845-4759-b12e-37818fcb6220`), Sublayer `wb-plattform-einschluss` (`bcfd7911-9d24-48a5-b60b-dbd6d098ef71`)
     und das Sperrpaar je SID, beide mit fester GUID, damit `--entfernen` sie über jeden Dienstneustart hinweg benennen kann. Ihr
     Entfernen steht in Punkt 7 jenes Nachtrags: erst jeder Filter des eigenen Sublayers, dann der Sublayer, dann der Provider.
   - **Wer sie nimmt.** `--entfernen` und `--entfernen --alles` nehmen sie immer, `--entfernen --rollback` nur mit der eigenen Marke:
     Dann stammen sie vom Lauf von `--erst`, und keine durchgelaufene Installation hält sie. Ohne Marke (eine Installation, die
     durchlief, ein gescheitertes Update, eine Reparatur) und in einer Ebene, die nicht eigen ist, bleiben sie. `--einrichten` mit und
     ohne `--erst` (Update, Reparatur) nimmt nichts; ein Upgrade ruft kein `--entfernen`.
   - **Wie.** Je Objekt: DACL lesen (`System::filter_lesen`). Hat sie keinen nicht geerbten Eintrag der SID, schreibt der Lauf nichts.
     Sonst schreibt er die DACL ohne diese Einträge (`einrichten::eintrag_entfernen`); die Flags der Liste, geerbte Einträge der SID und
     jeder Eintrag einer anderen SID bleiben, wie sie stehen. Danach liest er zurück; steht noch ein Eintrag der SID da, ist das ein
     Fehler. Es sind dieselben Aufrufe wie in Punkt 7, ohne Transaktion, aus demselben Grund (Punkt 12 e).
   - **Ohne Konto von `wb-plattform`** (Entscheid des Orchestrators, 03.12.2026: der Fall bleibt nicht still). Die Einträge lassen
     sich dann nicht benennen und bleiben. Fehlt der Dienst (`System::dienst_sid` meldet den Win32-Code 1060, etwa weil er schon
     entfernt ist), endet der Lauf weiter mit 0, aber nicht still: Das Ende trägt den Schritt `filter_ohne_dienst`
     (`einrichten::OHNE_DIENST`) und die Zahl 1060. Damit stehen im Ereignis 200 des Laufs als Daten der Win32-Code 1060 und die
     Nummer des Modus, und stderr trägt die Zeile `wb-plattform --entfernen: 0 plattform.einrichten_filter_ohne_dienst (Fehler 1060)`
     (mit `--entfernen --alles` oder `--entfernen --rollback` entsprechend). Die Meldung zu 200 nennt den Code 1060. Grund für rc 0:
     Ohne den Dienst konnte kein Eintrag dieses Kontos entstehen, denn `--einrichten` endet ohne ihn mit 71 (`dienst_wb-plattform`).
     Ein Fehler eines Ordners geht auch hier vor. Jeder andere Fehler der Abfrage (etwa 1332, 5 oder ein Fehler ohne Code) endet mit
     74 im Schritt `filter_konto` und dem Win32-Code; die Ordner gehen trotzdem. Ein Rollback ohne eigene Marke fragt das Konto nicht
     ab und bleibt mit 0 ohne Zahl. Eine eigene Ereigniskennung hat der Fall nicht: Sie bräuchte eine neue Methode des
     Systemteils in `src/sys/einrichten_windows.rs`. Fälle, rein, am Mac: `entfernen_ohne_eintraege_ist_kein_fehler`,
     `ohne_dienst_der_plattform_endet_0_mit_1060_in_zeile_und_ereignis`,
     `anderer_fehler_der_kontoabfrage_ist_74_und_die_ordner_gehen`, `ein_fehler_der_ordner_geht_vor_dem_fehlenden_dienst`
     (`rust/crates/plattform/src/einrichten/tests.rs`) und `die_ids_der_tabelle_sind_genau_die_des_dienstes_und_der_einrichtung`
     (`rust/crates/plattform/tests/meldungen.rs`). Gemessen unter Windows ist nichts davon. alt: „Fehlt das Konto von
     `wb-plattform` (`winsys::konto_sid` scheitert), bleiben die Einträge ohne Fehler; sie lassen sich dann nicht benennen.“
   - **Reihenfolge.** Die Einträge gehen vor den Ordnern, in der MSI nach `StopServices` und vor `DeleteServices`. Grund: Nach
     `StopServices` hält der gestoppte Dienst keine Sitzung der Engine mehr, und vor `DeleteServices` löst sein Konto noch zur SID
     auf. Vor den Ordnern, weil ein Ordner den Lauf mit 71 oder 70 beenden kann (etwa eine Umlenkung); die Einträge hängen davon nicht
     ab und blieben sonst stehen.
   - **Fehlerweg.** Ein Fehler eines Objekts hält die anderen nicht an. Der erste Fehler endet den Lauf mit dem eigenen Code 74
     (`einrichten::FILTER`) und den Schritten `filter_<objekt>_austragen` (Lesen), `filter_<objekt>_austragen_setzen`,
     `filter_<objekt>_austragen_form` (DACL nicht lesbar) und `filter_<objekt>_austragen_zurueck`, mit dem Win32-Code; das Ereignis hat
     die Kennung 274. Die Ordner gehen trotzdem. Grund: Fail closed gilt dort, wo Daten verloren gehen könnten; die Einträge sind
     Konfiguration und sichern nichts, und ein Ordner, der wegen ihnen bliebe, hielte die Ebene und damit jede neue
     Erstinstallation an `LaunchCondition` auf. Endet auch ein Schritt der Ordner mit einem Fehler, nennt der Lauf diesen (70 oder 71);
     der Fehler der Engine steht dann in keinem Ereignis. Die MSI wertet den Code nicht aus (Paket-Vertrag, Nachtrag „Entfernen und
     `PURGE=1`“, Punkt 1).
   - **`unsafe`.** Kein neuer Block: `filter_lesen` und `filter_setzen` aus Punkt 7 tragen den Zug.

   alt: „Die Einträge der Filter-Engine und die Ablage nach `PURGE=1` gehören zum Teil B4 des Pakets.“ Danach: „Die Einträge der
   Filter-Engine für die SID von `wb-plattform` nimmt auch `--entfernen --alles` nicht; das bleibt offen.“ Geschlossen mit dem
   Entscheid des Orchestrators, 03.12.2026.
10. **Reihenfolge in der MSI (hergeleitet, nicht gemessen).** Das Merge Module `Microsoft_VC143_CRT_x64.msm` wird in die Tabelle
    `File` der MSI eingefügt; seine DLLs kommen darum mit der Standardaktion `InstallFiles` (Sequenz 4000) nach System32. Danach
    `InstallServices` (5800), dann die Aktion `WbEinrichten` (nach `InstallServices`, also 5801 laut Paket-Vertrag, Teil B3), dann
    `StartServices` (5900). Die Laufzeit liegt also in System32, bevor `--einrichten` läuft, und die Ladeprüfung kann grün sein.
    Ersetzt der Installer eine belegte ältere Laufzeit erst beim Neustart, liegt trotzdem eine Laufzeit in System32; die Prüfung
    bewertet den Ordner, nicht die Fassung. Gemessen wird die Reihenfolge erst mit einer gebauten MSI im Klon (Tabelle
    `InstallExecuteSequence` aus der MSI lesen). Die Rollback-Aktion mit `--entfernen --rollback` steht als Typ Rollback
    (`Execute="rollback"`, als `SYSTEM`) in der Folge direkt vor der Aktion mit `--einrichten --erst` und trägt deren Bedingung
    (Erstinstallation). Die Aktion mit `--einrichten` ohne `--erst` bekommt keine Rollback-Aktion (Grund in Punkt 9). Direkt nach der
    Aktion mit `--erst` steht eine Commit-Aktion mit `--einrichten` und derselben Bedingung, die die Marke entfernt (Paket-Vertrag,
    Teil B4). Beim Entfernen stehen `--entfernen` und `--entfernen --alles` (deferred, als `SYSTEM`, ohne Prüfung des Exitcodes) nach
    `StopServices` (1900) und vor `DeleteServices` (2000), also vor `RemoveFiles` (3500); die Bedingungen schließen einander aus und
    gelten nie bei einem Upgrade (Paket-Vertrag, Nachtrag „Entfernen und `PURGE=1`“).
11. **Fälle.** Rein, auf jedem System: `rust/crates/plattform/src/einrichten/tests.rs` (Aufruf, Codes je eine Bedeutung, SDDL-Vergleich
    mit Gegenproben, Einträge der Filter-Engine, Rahmenwerte mit den Rechten je Dienst, beide Modi über eine Attrappe: `--erst` legt alles an, ein zweiter Lauf
    ohne `--erst` ändert nichts außer den Rahmenwerten, 73 für jeden vorhandenen Ordner unter einer neuen Ebene, 71 für eine vorhandene fremde Ebene und eine Junction (alt: 73 auch für die Ebene), 71 ohne Ebene, für jeden
    fehlenden, umgelenkten oder anders gelisteten Ordner und für jeden fehlenden Dienst, 77 vor allem anderen, 78 vor jedem Anlegen, 70
    mit Code für jeden scheiternden Aufruf und jede Abweichung beim Zurücklesen, 71 mit 2 und 3 für einen fehlenden Pfad, die Zahl
    der Endpfad-Abfrage nie 0, `--entfernen` nur für eigene leere Ordner und mit der Prüfung der Ebene nach Punkt 3.7,
    `--rollback` nur mit eigener Marke, nie gegen eine bestehende Installation; alt: „`--rollback` ohne Wirkung neben `halter.json`“;
    der Rollback nimmt die Daten eines Halters, der schon lief, nie ohne Marke, nie einem fremden Eintrag, nie einem Reparse-Punkt
    folgend; `--entfernen` lässt die Daten des Halters, `--entfernen --alles` nimmt sie nur in einer eigenen Ebene, 71 `ebene_bleibt`;
    die Einträge der Filter-Engine beim Entfernen: `eintrag_entfernen_nimmt_nur_die_eigenen`,
    `entfernen_nimmt_die_eintraege_der_filter_engine`, `entfernen_ohne_eintraege_ist_kein_fehler`,
    `entfernen_laesst_fremde_eintraege_der_filter_engine`, `fehler_der_filter_engine_ist_74_und_die_ordner_gehen`,
    `ein_fehler_der_ordner_geht_dem_der_filter_engine_vor`, `einrichten_laesst_die_eintraege_der_filter_engine`,
    `rollback_nimmt_die_eintraege_nur_mit_marke`;
    `verzeichnis_lesen`, `name_gut`, `absteigen`);
    `rust/crates/plattform/tests/programm.rs` (64 und 69 über das Programm). Unter Windows, ohne `SYSTEM`: die Einheitstests in
    `rust/crates/plattform/src/sys/einrichten_windows.rs` (Liste beim Anlegen, 183 und Umlenkung an einer Junction, 3 und 2 für
    einen fehlenden Pfad, `eintrag_da`, `CREATE_NEW`,
    Entfernen nur leer und eigen, eine Datei nur eigen und mit genau dem erwarteten Inhalt
    (`datei_entfernen`, Teil B4; ohne Inhalt jede Datei der eigenen Liste), das Löschen eines Baums nur unter einer eigenen Wurzel und
    nur, wenn jeder Eintrag eigen ist, eine Junction darin als Eintrag mit stehendem Ziel, eine Junction als Wurzel `Umgelenkt`, ein
    Eintrag, den ein anderer Griff hält, lässt alles stehen (`baum_entfernen_*`), Ladeprüfung des Testprogramms, fehlender Dienst 1060; die Listen der fünf Objekte nur als
    Administrator, darum `#[ignore]` und im Skriptsatz mit `--ignored --exact` gerufen). Als
    `SYSTEM` misst ein Skriptsatz im Wegwerf-Klon über eine geplante Aufgabe: 77 als Person, `--erst` gegen einen vorhandenen Ordner
    und eine Junction (73), zweiter Lauf ohne `--erst` (0), Rahmenwerte, die fünf Einträge und die Ereigniszeile. Stand 02.12.2026:
    Die reinen Fälle sind am Mac grün; nichts davon ist unter Windows gemessen.
12. **Grenzen.** (a) Die Prüfung der Ebene hält sie während des Laufs; die drei Ordner sind ohne Reparse-Punkt und nicht umgelenkt
    und liegen darum auf dem Volume der Ebene (hergeleitet). (b) Zwischen dem Anlegen der Ebene und ihrer Ordner kann keine Person die
    Ebene ersetzen: Sie hat auf der Ebene kein `DELETE` und auf `%ProgramData%` kein `FILE_DELETE_CHILD` (hergeleitet aus den
    Standardlisten, nicht gemessen). (c) Eine teilweise geschriebene `halter.json` (Fehler beim Schreiben) bleibt bestehen; der
    nächste Lauf ändert sie nicht, und der Halter lehnt sie beim Start ab. (d) Ob das System die Masken so zurückgibt, wie der Vergleich
    sie liest (`0x1200a9`, `FA`, `LCSW` und andere Buchstaben), ist nicht gemessen; ein unbekanntes Paar ist ungleich (fail closed).
    (e) Die Einträge der Filter-Engine (Punkt 7) laufen als Lesen, Ändern und Schreiben ohne Transaktion. Microsoft erlaubt das
    Schreiben nicht in einer Transaktion: Die Seiten von `FwpmEngineSetSecurityInfo0`, `FwpmSubLayerSetSecurityInfoByKey0`,
    `FwpmFilterSetSecurityInfoByKey0` und `FwpmLayerSetSecurityInfoByKey0` auf `learn.microsoft.com` (geladen am 02.12.2026)
    sagen je „cannot be called from within a transaction. It will fail with FWP_E_TXN_IN_PROGRESS“. Ändert ein anderes Werkzeug
    eine DACL zwischen Lesen und Schreiben, geht dessen Änderung verloren, und das bliebe unbemerkt. Grenzen dafür: Der einzige
    Schreiber ist der Installer als `SYSTEM`, und der eigene Eintrag wird zurückgelesen (fehlt er, 70). Dasselbe gilt für das
    Entfernen der Einträge (Punkt 9); steht der Eintrag beim Zurücklesen noch da, ist das 74. (f) `--entfernen`
    schließt den Griff der Prüfung der Ebene, bevor es sie zum Löschen öffnet (Punkt 9). In dieser Lücke prüft der zweite Griff
    Reparse-Punkt, Art und Umlenkung, aber nicht das Volume; umhängen könnte die Ebene dort nur ein Administrator (hergeleitet).

## Nachtrag 03.12.2026: Ereignisprotokoll des Plattformdienstes

Entscheid des Orchestrators, 03.12.2026. Der Plattformdienst schreibt jede Abweisung an der Steuer-Pipe als eine Zeile ins
Anwendungsprotokoll, Quelle `wb-plattform`. Die Entscheidung, welche Zeile mit welcher ID entsteht, und die Flutbremse stehen rein
in `rust/crates/plattform/src/ereignis.rs` (mit Fällen); den Aufruf von `dienstrahmen::sys::protokoll_ereignis_von(quelle, typ,
id, text)` macht `rust/crates/plattform/src/sys/windows.rs`.

1. **Welche Codes.** Nur die 18 Codes `dienst.*` (Tabelle „Fehlercodes der Steuer-Pipe“). Sie entstehen alle im Dienst. Eine
   Zeile entsteht je beantworteter Abweisung; keine Zeile für `{"ok":true}`, für eine Verbindung ohne Zeile in der Lesefrist,
   für einen Abbruch vor dem LF und für eine Verbindung über `VERBINDUNGEN_JE_PERSON`. Codes `einschluss.*` und Fehler der
   Schritte 6a bis 6c, 7a, 7b und 8a entstehen im Starter; erreicht dieser den Dienst nicht (6c), sieht der Dienst nichts.
2. **Form der Zeile.** `<code> op=<op> stufe=<n>`, etwa `dienst.port_fremd op=lauf_start stufe=13`. `op` ist ein festes Wort
   der Tabelle der Steuer-Pipe oder `-`, wenn die Anfrage Stufe 3 nicht bestand oder der Aufrufer nicht messbar war. Die Zeile
   entsteht nur aus festen Wörtern und Zahlen, nie aus Text der Anfrage. Nie steht dort ein Pfad, eine SID, eine pid, eine
   Sitzung, ein Ordner-Schlüssel, ein Name oder Inhalt: Das Protokoll lesen alle angemeldeten Nutzer.
   Die Zeile von `dienst.intern` (ID 118) endet mit der Quelle, die der Kern vermerkt hat (Befund W16, Entscheid des
   Orchestrators, 09.12.2026): `quelle=engine schritt=<Schritt> code=0x<8 Hex>` für einen gescheiterten Lauf an der
   Filter-Engine (Schritt als festes Wort aus `wfp::Schritt`, etwa `sperre_v4` oder `txn_beginn`), sonst `quelle=projekt_sid`,
   `quelle=stand` oder `quelle=helfer`; etwa `dienst.intern op=projekt_neu stufe=18 quelle=engine
   schritt=sperre_v6 code=0x80320001`. Ohne vermerkte Quelle bleibt die Zeile `<code> op=<op> stufe=<n>`. Die Antwort an der Pipe
   bleibt `{"ok":false,"code":"dienst.intern"}`; die Quelle steht nur im Protokoll. Eine Zeile eines anderen Codes trägt nie
   eine Quelle. Die Quelle `stand` erreicht das Protokoll im Feld nicht: Der erste Leser des vergifteten Locks beendet den Dienst
   (ID 70). alt: Die Zeile von 118 trug keine Quelle; `kern.rs` verwarf Schritt und Code der Engine. alt bis 11.12.2026: Als
   Quelle stand dazu `quelle=ep3` (der ausgelieferte Bau lehnte `projekt_neu` und `projekt_loeschen` ab); sie fiel mit EP3
   (Nachtrag „EP3 aufgehoben, fail closed“).
3. **IDs und Typ.** Die ID je Code ist eine feste Tabelle, nicht aus der Stufe hergeleitet; eine neue Stufe bekommt eine neue
   ID und verschiebt keine andere.

   | ID | Typ | Zeile |
   |---|---|---|
   | 12 | Warnung | Stufe 12 mit Messwerten (unverändert, Abschnitt „Prüfung von `lauf_start`“) |
   | 70 | Fehler | `kern vergiftet exit=70` (alt: ID 12, Typ Warnung) |
   | 99 | Warnung | Sammelzeile der Flutbremse |
   | 101 | Warnung | `dienst.zu_gross` |
   | 102 | Warnung | `dienst.json_ungueltig` |
   | 103 | Warnung | `dienst.op_unbekannt` |
   | 104 | Warnung | `dienst.schluessel_unbekannt` |
   | 105 | Warnung | `dienst.schluessel_fehlt` |
   | 106 | Warnung | `dienst.typ_falsch` |
   | 107 | Warnung | `dienst.form` |
   | 108 | Warnung | `dienst.grenze` |
   | 109 | Warnung | `dienst.projekt_unbekannt` |
   | 110 | Warnung | `dienst.sitzung_besteht` |
   | 111 | Warnung | `dienst.sitzung_unbekannt` |
   | 112 | Warnung | `dienst.prozess_falsch` |
   | 113 | Warnung | `dienst.port_fremd` |
   | 114 | Warnung | `dienst.lauf_lebt` |
   | 115 | Warnung | `dienst.peer_unbekannt` |
   | 116 | Warnung | `dienst.helfer_fehlt` |
   | 117 | Warnung | `dienst.ausnahme_bleibt` |
   | 118 | Fehler | `dienst.intern`, mit Quelle nach Punkt 2 |
   | 130 | Warnung | `erlaubnis_bleibt anlass=<lauf_ende\|job_leer> rest=<k> fehler=0x<8 Hex>` (Nachtrag „Netzgrenze je AppContainer-SID (Schritt N1)“, Punkt 22) |
   | 131 | Fehler | `firewallapi_fehlt code=0x<8 Hex>` (Nachtrag „DLL-Suche im Dienstweg“, Punkt 3) |

   Eine Abweisung in Stufe 12 ergibt zwei Zeilen: ID 12 mit den Messwerten und ID 112. `protokoll_ereignis` (ID 12) bleibt
   unverändert; die Zeilen 70, 99 und 101 bis 118 schreibt der Dienst über `protokoll_ereignis_von`. Abfrage einer ID etwa mit
   `wevtutil qe Application /q:"*[System[Provider[@Name='wb-plattform'] and EventID=113]]"`. Die Einrichtung durch den Installer
   schreibt unter derselben Quelle nur 200 bis 299 (Nachtrag „Einrichtung durch den Installer“, Punkt 8); die Bereiche
   überschneiden sich nicht. ID 130 und ID 131 sind keine Abweisungen und haben keine Stufe; sie liegen darum außerhalb von
   101 bis 118. alt: „ID 130 ist keine Abweisung und hat keine Stufe; sie liegt darum außerhalb von 101 bis 118.“
4. **Flutbremse.** Eine angemeldete Person kann Abweisungen in Folge auslösen. Je Code höchstens 6 Zeilen je Fenster von 60 s,
   über alle Codes höchstens 30. Ein Fenster beginnt mit der ersten Abweisung nach dem Ende des vorigen. Eine unterdrückte
   Abweisung zählt für ihren Code, wenn dessen Grenze sie zurückhielt, sonst unter `alle`. Die erste Zeile eines Codes in einem
   späteren Fenster folgt auf eine Sammelzeile `<code> unterdrueckt=<k> fenster=60s` (ID 99); die Zahl unter `alle` steht vor der
   ersten Zeile eines späteren Fensters als `alle unterdrueckt=<k> fenster=60s`. Eine Sammelzeile zählt gegen keine Grenze. Es
   gibt keinen Zeitgeber: Eine Zahl wartet auf die nächste geschriebene Abweisung. Ein vergifteter Lock der Bremse schreibt nur
   keine Zeile; ein Protokoll ändert nie eine Entscheidung. Begründung (hergeleitet): Ein echter Lauf schickt 2 bis 4 Anfragen;
   30 Zeilen je Minute sind höchstens 43 200 am Tag. Gemessen (Punkt 7): 100 gleiche Abweisungen in einem Fenster ergaben 6
   Zeilen, eine Folge über der Grenze aller Codes ergab 30 Zeilen und die Sammelzeile. Das Anwendungsprotokoll hatte ab Werk
   `maxSize` 20 971 520 Byte und `retention: false` (es überschreibt die ältesten Einträge). 2257 Einträge passten in 1 118 208
   Byte Datei, also höchstens etwa 495 Byte je Eintrag (gemessen als Obergrenze; die Datei wuchs bei 2000 neuen Einträgen nicht,
   die genaue Größe je Eintrag ist nicht gemessen). Hergeleitet daraus: Das Protokoll fasst mindestens etwa 42 000 Einträge; eine
   Dauerflut von 30 Zeilen je Minute überschreibt ältere Einträge frühestens nach etwa 23 Stunden. alt: „Eintragsgröße und
   Zeilenzahl unter Flut sind nicht gemessen (OPEN 28).“
5. **Grenze: Diagnose, kein Beweis** (gemessen, Punkt 7). Ein Standardkonto schreibt selbst Ereignisse unter der Quelle
   `wb-plattform` mit einer beliebigen ID; sie tragen wie die Zeilen des Dienstes kein Benutzerfeld. Eine Zeile im Protokoll ist
   darum Diagnose, kein Beweis, dass der Dienst sie schrieb. Eine Person kann so auch Zeilen vortäuschen oder das Protokoll ohne
   Bremse füllen; ein Recht gewinnt sie damit nicht. alt: „(hergeleitet, nicht gemessen; OPEN 28). Ob ein Standardkonto selbst
   Ereignisse unter der Quelle `wb-plattform` schreiben kann, misst die VM-Messung dieses Nachtrags. Bis dahin gilt: Eine Zeile im
   Protokoll ist Diagnose, kein Beweis, dass der Dienst sie schrieb.“
6. **Stand.** Der reine Teil ist gebaut und hat Fälle (`plattform::ereignis`, `form::pruefen_mit_op`, `op` in
   `steuerpipe::Ausgang::Beantwortet`). Der Windows-Teil ruft `protokoll_ereignis_von` aus `dienstrahmen`. alt: „Der Windows-Teil
   setzt `protokoll_ereignis_von` aus `dienstrahmen` voraus; gebaut und gemessen wird er, wenn `development` es enthält.“
7. **Messung** (03.12.2026, Wegwerf-VM Windows 11, msvc-Endbau mit `ohne_filter` und `vergiftung_test`, Dienst über den
   Dienststeuerungs-Manager, VM-Test `vm_ereignis_codes` als Standardkonto in einem Lauf von „Lauf starten“), gemessen:
   - Je Code der Stufen 1 bis 15 löste ein Fall die erwartete Antwort und genau eine Zeile mit der ID der Tabelle aus, Typ
     Warnung, Text `<code> op=<op> stufe=<n>`.
   - Die Stufen 16 und 17 haben vor dem Helfer keinen Weg, und `dienst.intern` löst kein Client aus; ihre Zeilen sind nicht
     gemessen (OPEN 28).
   - Flut: 100 Mal `dienst.sitzung_unbekannt` in einem Fenster ergaben 6 Zeilen mit ID 111 (eine davon aus dem Fall davor).
     61 s später stand `dienst.sitzung_unbekannt unterdrueckt=95 fenster=60s` (ID 99) vor der nächsten Zeile.
   - Grenze aller Codes: 33 Abweisungen aus sechs Codes ergaben 29 Zeilen im Fenster. 61 s später stand
     `alle unterdrueckt=4 fenster=60s` (ID 99) vor der nächsten Zeile.
   - Zählung über den Lauf: 56 Ereignisse der Quelle, je ID wie erwartet (101: 1, 102 bis 105: je 7, 106: 6, 107: 1, 108: 2,
     109, 110: je 1, 111: 8, 112 bis 115: je 1, 99: 2, 70: 1, 997: 1).
   - Inhalt: Keine Zeile des Dienstes trägt eine SID, einen Pfad, einen Kontonamen oder einen Ordner-Schlüssel. Kein Ereignis
     hat ein Benutzerfeld (`UserID`).
   - Fälschung: Ein Standardkonto schrieb ID 997 unter `wb-plattform` (`ReportEventW` ohne Fehler, die Zeile stand im Protokoll).
   - Vergiftung: Der Schalter des Testbaus ergab genau eine Zeile `kern vergiftet exit=70` mit ID 70, Typ Fehler. Die Pipe
     antwortete 5153 ms nach dem Schalter wieder. `projekt_neu`, der nächste `lauf_start` und sein `lauf_ende` antworteten ok.

## Nachtrag 04.12.2026: Netzgrenze je AppContainer-SID (Schritt N1)

Dieser Nachtrag legt fest, wie die dauerhafte Sperre und die Erlaubnis je Lauf entstehen, und ersetzt im Nachtrag
„Einrichtung durch den Installer“, Punkt 9, den Satz „Einen eigenen Provider, Sublayer oder Filter legt heute kein Code an“
samt der Folgerung „Darum gibt es dafür keine feste Kennung und nichts zu entfernen“.

1. **Objekte der Filter-Engine.** Der Plattformdienst hält genau drei Arten eigener Objekte:

   | Objekt | Kennung | Lebensdauer | Anlegen |
   |---|---|---|---|
   | Provider `wb-plattform` | `e3b7e26e-8845-4759-b12e-37818fcb6220` | dauerhaft (`FWPM_PROVIDER_FLAG_PERSISTENT`) | beim ersten `projekt_neu`, wenn er fehlt |
   | Sublayer `wb-plattform-einschluss`, Gewicht `0x8000` | `bcfd7911-9d24-48a5-b60b-dbd6d098ef71` | dauerhaft (`FWPM_SUBLAYER_FLAG_PERSISTENT`), Provider wie oben | beim ersten `projekt_neu`, wenn er fehlt |
   | Filter | je Filter 16 Zufallsbytes des Dienstes | Sperre dauerhaft (`FWPM_FILTER_FLAG_PERSISTENT`), Erlaubnis dynamisch | siehe Punkt 3 und 4 |

   Der Provider nennt **keinen** Dienstnamen. Grund: Mit Dienstnamen schaltet die Basis-Filter-Engine die Filter eines Providers
   ab, sobald sein Dienst nicht auf Autostart steht; die Sperre fiele dann, während die Loopback-Ausnahme stehen bleibt. Das
   verletzt W5. Folge: Die Sperre eines Projekts besteht auch dann weiter, wenn der Plattformdienst abgeschaltet ist. Sie fällt
   nur mit `projekt_loeschen` oder mit `wb-plattform --entfernen`.

   Der Dienst findet seine Filter nach einem Neustart über die Aufzählung seines Sublayers und über den Wert der Bedingung
   `FWPM_CONDITION_ALE_PACKAGE_ID`; eine Kennung merkt er sich nur für die Erlaubnisse eines lebenden Laufs. Ein Filter in
   diesem Sublayer, der nicht zu einem Projekt dieses Dienstes passt, ist fremd: Der Dienst ändert ihn nie und löscht ihn nie.

   Jedes eigene Objekt entsteht mit einer eigenen Sicherheitsbeschreibung statt der Vorgabe (null), seit dem 10.12.2026 nach W16
   Lauf 5, in dem der Dienst den mit null angelegten Provider mit `0x5` weder lesen noch vom Sublayer aus nennen durfte: eine
   geschützte DACL (`D:P`, kein geerbter Eintrag des Containers, seit W16 Lauf 6; alt: „nicht geschützte DACL“) ohne Besitzer,
   Gruppe und vererbbare Einträge mit `SYSTEM` und `BUILTIN\Administrators` je `0xf07ff` und der SID von `NT SERVICE\wb-plattform`
   mit genau `0x82` (`FWPM_ACTRL_READ`, `FWPM_ACTRL_ADD_LINK`) am Provider und am Sublayer, `0x10080` (`FWPM_ACTRL_READ`,
   `DELETE`) an einer Sperre und `0x10000` (`DELETE`) an einer Erlaubnis (`plattform::wfp::Eigen::recht`); lässt sich die
   Beschreibung nicht bilden, legt der Dienst das Objekt nicht an (fail closed), auch nicht mit der Vorgabe.

2. **Zwei Sitzungen der Engine.** Der Dienst hält zwei Griffe:

   - Griff A, ohne Flag, lokal mit Windows-Anmeldung: Provider, Sublayer und die dauerhaften Sperren; nur über ihn werden sie
     auch gelöscht.
   - Griff B, mit `FWPM_SESSION_FLAG_DYNAMIC`: nur die Erlaubnisse je Lauf und Port.

   Zwei Griffe sind nötig, nicht gewählt: Ein Löschen in einer dynamischen Sitzung trifft nur Objekte derselben Sitzung und
   scheitert sonst mit `FWP_E_DYNAMIC_SESSION_IN_PROGRESS` (Dokumentation zu `FwpmFilterDeleteByKey0`, geladen am 04.12.2026).
   Endet der Dienstprozess, gleich auf welchem Weg, so endet Sitzung B, und jede Erlaubnis fällt mit ihr (fail closed, W5 und
   W6). Hergeleitet, bis gemessen: Dass ein dynamischer Filter auf einen dauerhaften Sublayer zeigen darf, folgt aus der Regel
   „Objects cannot refer to objects that may have a shorter lifetime“ („Object Management“, geladen am 04.12.2026).

3. **Die dauerhafte Sperre (`projekt_neu`).** Der Dienst bildet die SID, prüft die Grenze der Projekte je Person und legt dann
   in **einer** Lese-Schreib-Transaktion an, was fehlt: Provider, Sublayer und das Sperrpaar. Das Paar ist:

   | Filter | Schicht | Provider | Bedingungen | Aktion | Gewicht |
   |---|---|---|---|---|---|
   | Sperre V4 | `FWPM_LAYER_ALE_AUTH_CONNECT_V4` | `e3b7e26e-8845-4759-b12e-37818fcb6220` | `ALE_PACKAGE_ID` = AppContainer-SID; `FLAGS` (`FWP_MATCH_FLAGS_ALL_SET`) = `FWP_CONDITION_FLAG_IS_LOOPBACK` | Block | 10 |
   | Sperre V6 | `FWPM_LAYER_ALE_AUTH_CONNECT_V6` | `e3b7e26e-8845-4759-b12e-37818fcb6220` | `ALE_PACKAGE_ID` = AppContainer-SID; `FLAGS` (`FWP_MATCH_FLAGS_ALL_SET`) = `FWP_CONDITION_FLAG_IS_LOOPBACK` | Block | 10 |

   **Nachtrag 10.12.2026: Loopback-Flag statt Adresse (Projektentscheid nach W16 Lauf 8).** Die zweite Bedingung
   jeder Sperre ist `FWPM_CONDITION_FLAGS` (`632ce23b-5167-435c-86d7-e903684aa80c`), Typ `FWP_UINT32`, Vergleich
   `FWP_MATCH_FLAGS_ALL_SET`, Wert genau `FWP_CONDITION_FLAG_IS_LOOPBACK` (`0x1`); die Paketbedingung vergleicht weiter mit
   `FWP_MATCH_EQUAL`. Anlass (gemessen, Lauf 8): Mit der Adressbedingung erreichte der Agent einen Hörer der Person über die
   eigene Gastadresse `10.0.2.15` (Fälle L und LAN, rc 0, Antwort gelesen); `127.0.0.0/8` und `::1` hielten (Fälle Q, R, S, SMB).
   Gemessen in W16 Lauf 9: Die Flag-Sperre weist ab (je 10013) die eigene IPv4- und IPv6-Adresse samt `fe80::`, beide Adressen
   einer zweiten Netzkarte, `127.1.2.3`, `::ffff:127.0.0.1`, `127.0.0.1` und `::1`; die Gegenproben ohne Sperre verbinden. Eine
   Adress-Sperre als Rückfall ist nicht nötig. Die Erlaubnis je Lauf und Port (Punkt 4) bleibt unverändert; eine Verbindung zur
   eigenen Nicht-Loopback-Adresse auf einen Sitzungsport bleibt also gesperrt, und das ist gewollt (hergeleitet).
   alt: „Hergeleitet, bis Lauf 9 misst: Die Engine setzt das Flag für jede Verbindung, die im Rechner bleibt, also auch für eine
   eigene Adresse, die keine Loopback-Adresse ist.“
   - **Übergang (Upgrade).** Steht für eine SID eine eigene Sperre einer anderen Form, etwa die Adressform bis 10.12.2026, legt
     der Dienst in derselben Transaktion zuerst die fehlenden Sperren der Flag-Form an und löscht danach die alten; das
     Zurücklesen verlangt genau eine Sperre der Flag-Form je Schicht und keine alte. Das gilt für `projekt_neu` und für die
     Prüfung beim Dienststart (Punkt 17), also immer vor `SETZE`.
   - **Rückfall.** Zeigt Lauf 9, dass eine Adresse aus `127.0.0.0/8` oder `::1` ohne die Flag-Bedingung durchkommt, steht die
     Adressform als zweite Sperre je Schicht zusätzlich wieder (nicht statt). Stufe 6 zählt dann je Form.
   alt: zweite Bedingung `IP_REMOTE_ADDRESS` = `127.0.0.0/8` (V4) bzw. `::1/128` (V6), Vergleich `FWP_MATCH_EQUAL`.

   Jede Sperre trägt den eigenen Provider aus Punkt 1 als `providerKey`, dazu das Flag `FWPM_FILTER_FLAG_PERSISTENT` und den
   eigenen Sublayer. Stufe 6 des Admin-Helfers zählt einen Filter nur dann als Sperre, wenn jedes Merkmal dieser Tabelle
   stimmt: Schicht, Provider, beide Bedingungen und die Aktion, dazu Sublayer und Flag. Ein Filter mit fremdem oder fehlendem
   Provider ist keine Sperre, auch wenn er sonst gleich aussieht. Seit 10.12.2026 zählt Stufe 6 nur die Flag-Form; eine Sperre
   der alten Adressform zählt nicht mehr, und `SETZE` für eine SID nur mit ihr antwortet `ABGELEHNT ohne_sperre` (fail closed). Stufe 6 verlangt außerdem genau eine Sperre je Schicht; zwei
   Sperren derselben Schicht ersetzen die fehlende der anderen nicht (Fall `helfer-ohne-sperre-zweimal-v4`). alt: Die Tabelle
   hatte keine Spalte Provider, und der Text nannte nicht, woran der Helfer eine Sperre erkennt.

   Seit 10.12.2026 (Projektentscheid) muss die Menge der Bedingungen genau die der Tabelle sein: genau zwei Bedingungen,
   die Paketbedingung (`ALE_PACKAGE_ID`, `FWP_MATCH_EQUAL`, `FWP_SID` auf die SID) und die Flag-Bedingung (`FLAGS`,
   `FWP_MATCH_FLAGS_ALL_SET`, `FWP_UINT32` auf genau `FWP_CONDITION_FLAG_IS_LOOPBACK`), in beliebiger Reihenfolge. Ein Filter
   mit einer weiteren Bedingung, mit einer doppelten Paket- oder Flag-Bedingung oder ohne eine der beiden zählt nicht als
   Sperre; ein Fehler im eigenen Dienst geht so nicht als volle Sperre durch (fail closed). Der Plattformdienst liest eine
   Sperre mit derselben Genauigkeit und ersetzt jeden anderen eigenen Filter der SID vor `SETZE` (Punkt „Übergang (Upgrade)“ im
   Nachtrag „Loopback-Flag statt Adresse“). alt: Stufe 6 zählte einen Filter, sobald Paket- und Flag-Bedingung darunter waren, auch mit weiteren
   Bedingungen.

   Dieselbe Regel gilt für den Dienst selbst: Je Schicht V4 und V6 steht genau eine Sperre je SID, mit denselben Merkmalen.
   Findet der Dienst beim Zurücklesen in einer Schicht eine zweite Sperre derselben SID, ist das ein Fehler und kein Erfolg.
   Er antwortet `dienst.intern`, ruft den Helfer nicht und legt nichts an. „Stehen beide schon“ heißt also: genau eine je
   Schicht.

   Beide entstehen zusammen oder keiner. Scheitert ein Schritt, bricht der Dienst die Transaktion ab und antwortet
   `dienst.intern`; danach steht kein halbes Paar. Stehen beide schon (ein zweiter Aufruf, oder ein Projekt aus der Zeit vor
   einem Dienstneustart), legt der Dienst nichts an und antwortet mit Erfolg. Erst **nach** dem erfolgreichen Zurücklesen des
   Paares ruft er den Helfer mit `SETZE`. Antwortet der Helfer nicht, ist das `dienst.helfer_fehlt` (Stufe 16): Die Sperre steht,
   die Ausnahme nicht. Nie entsteht eine Ausnahme ohne Sperre.

   Die Aktion `Block` eines Filters ist von sich aus ein harter Block und kann in keinem anderen Sublayer erlaubt werden
   („Filter block | Hard block“, Seite „Filter Arbitration“, geladen am 04.12.2026). Das Flag
   `FWPM_FILTER_FLAG_CLEAR_ACTION_RIGHT` setzt der Dienst nie. Eine harte Erlaubnis gibt es nicht; gemessen am 18.11.2026 nützt
   sie nichts, weil die Firewall den Weg ohne Loopback-Ausnahme ohnehin verwirft.

4. **Die Erlaubnis je Lauf und Port (`lauf_start`).** Nachdem der Dienst die Besitzer der Ports geprüft hat (Abschnitt
   „Weiterleiter und Sitzungsports“, Regel 4), legt er in **einer** Transaktion über Griff B je Port zwei Filter an:

   | Filter | Schicht | Bedingungen | Aktion | Gewicht |
   |---|---|---|---|---|
   | Erlaubnis V4 | `FWPM_LAYER_ALE_AUTH_CONNECT_V4` | `ALE_PACKAGE_ID` = SID; `IP_REMOTE_ADDRESS` = `127.0.0.1`; `IP_REMOTE_PORT` = Port; `IP_PROTOCOL` = 6 | Permit | 1000 |
   | Erlaubnis V6 | `FWPM_LAYER_ALE_AUTH_CONNECT_V6` | `ALE_PACKAGE_ID` = SID; `IP_REMOTE_ADDRESS` = `::1`; `IP_REMOTE_PORT` = Port; `IP_PROTOCOL` = 6 | Permit | 1000 |

   Höchstens 4 Ports je Lauf, also höchstens 8 Erlaubnisse. Die v4-gemappte Form hängt am V4-Paar (gemessen). Scheitert ein
   Schritt, bricht der Dienst die Transaktion ab, legt nichts an und antwortet `dienst.intern`; der Lauf entsteht dann nicht.
   Der Dienst merkt sich die Kennungen der acht Filter beim Eintrag des Laufs.

5. **Entfernen der Erlaubnis.** `lauf_ende`, das Leeren des Jobs und das Ende der Haltefrist entfernen genau die Erlaubnisse
   dieses Laufs, je über ihre Kennung, über Griff B. Die Sperre bleibt. Lebt ein zweiter Lauf derselben SID, bleiben dessen
   Erlaubnisse unberührt. Scheitert ein Löschen, beendet der Dienst den Job trotzdem und schreibt die Zeile des Ereignisses
   (ID 130, Punkt 22); der
   Agent ist dann tot, und die Erlaubnis zeigt auf einen Port ohne Hörer dieses Laufs. Ein solcher Rest fällt mit dem Ende des
   Dienstprozesses.

6. **Entfernen der Sperre (`projekt_loeschen`).** Reihenfolge, unverändert zur Tabelle der ops: Erlaubnisse weg, Helfer
   `ENTFERNE`, Liste lesen und nachweisen, dass die SID nicht mehr darin steht, dann in einer Transaktion über Griff A beide
   Sperren löschen. Entfernt der Helfer nicht, ist das `dienst.ausnahme_bleibt` (Stufe 17), und Sperre und Ausnahme bleiben
   beide. Das Lesen der Liste nach `ENTFERNE` ist sicherheitstragend und keine bloße Gegenprobe: Erst dieser eigene Nachweis
   erlaubt das Löschen der Sperren, nie die Antwort `OK entfernt` allein. Grund: Eine Antwort beweist nicht, dass die Ausnahme
   fiel; ohne den Nachweis entstünde aus einer falschen Antwort eine Ausnahme ohne Sperre (W5). Der Schritt darf darum nie als
   doppelt gestrichen werden, auch nicht mit der Prüfung des Pipe-Servers aus Punkt 19. Fehlt eine Sperre schon, zählt das
   als Erfolg (wiederholbar). Den Sublayer und den Provider löscht
   `projekt_loeschen` **nie**, auch nicht beim letzten Projekt; sie gehören dem Rückbau (Punkt 7). Grund: Zwei Personen können
   gleichzeitig Projekte halten, und ein Dienst, der den Sublayer löscht, während eine andere Person ein Projekt hat, nähme ihr
   die Sperre.

7. **Rückbau (`wb-plattform --entfernen`).** Der Lauf nimmt zusätzlich zu den sechs Einträgen (alt: fünf) der Filter-Engine (Nachtrag
   „Einrichtung durch den Installer“, Punkt 7 und Punkt 9) in dieser Reihenfolge: jeden Filter des eigenen Sublayers, dann den
   Sublayer, dann den Provider. `--entfernen` und `--entfernen --alles` nehmen sie immer, `--entfernen --rollback` nur mit der
   eigenen Marke. `--einrichten` nimmt nichts. Nach jedem Schritt liest der Lauf zurück; bleibt ein eigenes Objekt stehen, endet
   er mit 74. Fehlt der Sublayer schon, ist das Erfolg. Ein fremder Filter im eigenen Sublayer bleibt stehen, und der Lauf endet
   mit 74, weil der Sublayer dann nicht löschbar ist („An object cannot be deleted until all objects that reference it have
   first been deleted“, „Object Management“). Die Sperren anderer Personen nimmt der Rückbau mit; das ist Systemkonfiguration,
   keine Nutzerdaten. Nach dem Rückbau können Loopback-Ausnahmen ohne Sperre bestehen, bis `einschluss-loeschen` je Person
   gelaufen ist; das ist unschädlich, weil ohne Plattformdienst kein Lauf entsteht.

8. **Frist der Transaktion.** Beide Sitzungen setzen `txnWaitTimeoutInMSec` auf 2000. Bekommt der Dienst die Sperre nicht,
   wiederholt er einmal nach 200 ms und antwortet dann `dienst.intern`. Grund: Die Lesefrist der Steuer-Pipe ist 3 s je Zeile;
   die Vorgabe der Engine wäre 15 s, und der Dienst antwortete dann überhaupt nicht mehr.

9. **Keine Sperre des Kerns während eines Aufrufs.** Der Dienst hält die Sperre seines Zustands nie, während er die Engine
   oder den Helfer aufruft. Er reserviert den Eintrag unter der Sperre, ruft ohne sie auf und bestätigt oder nimmt ihn danach
   unter der Sperre zurück. Eine eigene Sperre schützt die Engine-Griffe; `peer` und `lauf_zustand` nehmen sie nie. Grund,
   gemessen am 18.11.2026: Ein Helferaufruf von bis zu 3 s drückte fünf `peer`-Anfragen des Modellwegs über deren Frist von
   500 ms, und eine abgelehnte `peer`-Anfrage bricht eine Verbindung eines lebenden Laufs.

10. **Hörer und Verbinder im selben Einschluss.** Dieser Nachtrag ändert die Sperre nicht. Die Schicht
    `FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4/V6` kennt die Bedingung `FWPM_CONDITION_ALE_PACKAGE_ID` nur für den Hörer; eine
    Bedingung für das Paket des Verbinders gibt es dort nicht (Seite „Filtering conditions available at each filtering layer“,
    geladen am 04.12.2026). „Beide Enden prüfen“ ist mit Filterbedingungen darum nicht ausdrückbar. Bis ein Weg entschieden ist,
    bleibt die Sperre unverändert; die drei Gegenproben von OPEN 15 messen das (W16).

    Entscheid des Orchestrators, 04.12.2026: Zuerst wird Weg A gemessen (fester Port für `opencode`). Trägt er nicht, gilt
    Weg C für den Pilot: `opencode` trägt im Einschluss ohne Werkzeuge mit Netz; L6 fährt die Fälle ohne Netzgrenze; die
    Pilotanleitung nennt die Grenze. Weg B (eine Hörerliste im Dienst) kommt danach. Ein Callout-Treiber ist ausgeschlossen.

11. **Bedingungs-Kennung.** Die Kennung der Bedingung `FWPM_CONDITION_ALE_PACKAGE_ID` ist
    `71bc78fa-f17c-4997-a602-6abb261f351c`. Sie steht auf keiner geladenen Seite der Herstellerdokumentation; gemessen ist sie
    am 18.11.2026 in der Windows-VM (das Prüfprogramm fand das Feld und den Datentyp `FWP_SID`, und `netsh wfp show filters`
    benannte es). Vor jeder weiteren Messung liest der erste Außentest sie aus dem Zustand des Systems zurück.

12. **`unsafe` und Lage des Codes.** Die Entscheidung, welche Objekte für welche SID und welche Ports entstehen, steht rein
    in einem Modul `wfp` im Crate `plattform`, auf jedem System gebaut, ohne `unsafe`, mit Fällen. Nur die Aufrufe von
    `fwpuclnt.dll` stehen in einem Modul `wfp_windows` unter `src/sys` desselben Crates, je mit `SAFETY`. Die Kennungen der
    Objekte stehen in einem Modul `schluessel` im Crate `plattform-helfer`, damit Dienst und Helfer denselben Sublayer meinen.
    Diese Module legt erst der Bau an (N1b, N2a); sie stehen auf `development` noch nicht.

13. **Fälle.** Neu sind:

    | Fall | Form | erwartet |
    |---|---|---|
    | `steuer-projekt-neu-filter-halb` | `steuer` | Die Transaktion scheitert nach der ersten Sperre: `dienst.intern`, kein Filter bleibt stehen |
    | `steuer-projekt-neu-sperre-besteht` | `steuer` | Sperrpaar steht schon: `{"ok":true,"sid":…}`, kein zweites Paar |
    | `steuer-projekt-neu-transaktion-belegt` | `steuer` | Die Sperre der Engine ist 2 s belegt: `dienst.intern`, nichts geändert |
    | `steuer-lauf-start-erlaubnis-halb` | `steuer` | Die zweite Erlaubnis scheitert: `dienst.intern`, kein Lauf, keine Erlaubnis |
    | `steuer-lauf-ende-erlaubnis-bleibt-fremde` | `steuer` | Zwei Läufe, einer endet: nur seine Erlaubnisse fallen |
    | `steuer-projekt-loeschen-sublayer-bleibt` | `steuer` | Nach dem Löschen eines Projekts stehen Sublayer und Provider weiter |
    | `aufruf-entfernen-sublayer-fremd` | `aufruf` | Ein fremder Filter im eigenen Sublayer: Exit 74, alles bleibt |
    | `aufruf-entfernen-sublayer-fehlt` | `aufruf` | Sublayer fehlt schon: Exit 0 |
    | `helfer-ohne-sperre-nur-v4` | `helfer` | Nur die V4-Sperre steht: `ABGELEHNT ohne_sperre` |
    | `vm-w16-fall`, `vm-w16-gegenprobe` | `vm` | siehe unten |
    | `vm-w17-fall`, `vm-w17-gegenprobe` | `vm` | siehe unten |
    | `steuer-dienststart-ausnahme-ohne-sperre-gesetzt` | `steuer` | Dienststart setzt die fehlende Sperre einer bestehenden Ausnahme, dann startet `lauf_start` |
    | `steuer-dienststart-ausnahme-ohne-sperre-scheitert` | `steuer` | Das Setzen der fehlenden Sperre scheitert: `dienst.intern`, kein Lauf |

    Der bestehende Fall `steuer-ausnahme-bleibt` deckt Stufe 17 weiter ab, `steuer-helfer-fehlt-neu` Stufe 16.

14. **Zwei neue Sicherheitszusagen.**

    | | Eigenschaft | Stand |
    |---|---|---|
    | W16 | Der Agent erreicht auf dem Loopback nur die Sitzungsports seines eigenen Laufs. Ein Hörer eines anderen AppContainers, ein Hörer der Person außerhalb jedes Containers und ein Hörer eines Dienstes unter `SYSTEM` bleiben gesperrt, auf `127.0.0.1` wie auf `[::1]` | nicht gemessen |
    | W17 | Nach `wb-plattform --entfernen` bestehen kein eigener Provider, kein eigener Sublayer und kein eigener Filter mehr, und jedes fremde Objekt der Engine steht unverändert | nicht gemessen |

    Dazu ändert sich die Zeile W4: Der Satz „Verweis auf OPEN 15: Bis N1 gebaut und gemessen ist, gilt die Sperre unverändert“
    bleibt, und es kommt hinzu: „Mit N1 ist die Sperre gebaut; die Form von OPEN 15 bleibt offen, weil die Prüfung beider Enden
    mit Filterbedingungen nicht ausdrückbar ist.“

15. **Die Außentests zu W16 und W17.**

    - `vm-w16-fall`. Ausgangslage: Windows-VM; ein Projekt einer Person ohne Adminrechte; ein Lauf mit zwei Sitzungsports P und
      P2; dazu ein Hörer Q der Person auf einem freien Port, ein Hörer R in einem zweiten AppContainer derselben Person und ein
      Hörer S eines Dienstes unter `SYSTEM`. Handlung: Der Agent verbindet sich der Reihe nach zu P, P2, Q, R und S, je auf
      `127.0.0.1` und auf `[::1]`. Erwartet: P und P2 verbunden; Q, R und S je Fehler 10013, und an keinem der drei Hörer kommt
      eine Verbindung an. Messwerte: Fehlercode je Ziel, Zahl der angenommenen Verbindungen je Hörer, Zahl der eigenen Filter.
    - `vm-w16-gegenprobe`. Ausgangslage: wie im Fall, aber die Erlaubnis trägt keine Bedingung auf den Port (Prüfling).
      Handlung: wie im Fall. Erwartet: Q, R und S werden erreichbar, also wird die Gegenprobe rot.
    - `vm-w17-fall`. Ausgangslage: Windows-VM mit eingerichtetem Produkt, zwei Projekten zweier Personen und einem fremden
      Sublayer mit einem fremden Filter; der Zustand der Engine ist vor der Einrichtung festgehalten. Handlung:
      `wb-plattform --entfernen`. Erwartet: Exit 0; kein Filter, kein Sublayer und kein Provider der Werkbank mehr; der fremde
      Sublayer und sein Filter unverändert; die fünf Einträge der Dienst-SID weg; der Zustand der Engine gleich dem Stand vor der
      Einrichtung. Messwerte: Zahl der eigenen Filter, Sublayer und Provider vorher und nachher; Vergleich der
      Sicherheitsbeschreibungen der fünf Objekte; Exitcode; Daten des Ereignisses 200.
    - `vm-w17-gegenprobe`. Ausgangslage: wie im Fall, aber der Rückbau überspringt den Schritt für Sublayer und Provider
      (Prüfling). Handlung: wie im Fall. Erwartet: Sublayer und Provider stehen danach noch, also wird die Gegenprobe rot.

16. **Die drei Gegenproben aus OPEN 15, als Liste.** Sie sind Teil von `vm-w16-fall` und zuerst rot:

    1. **Anderer Container.** Ein Hörer in einem zweiten AppContainer derselben Person, auf einem beliebigen Loopback-Port. Der
       Agent erreicht ihn nicht (10013).
    2. **Hörer der Person.** Ein Hörer der Person außerhalb jedes AppContainers, auf einem beliebigen Loopback-Port. Der Agent
       erreicht ihn nicht (10013).
    3. **Hörer unter `SYSTEM`.** Ein Hörer eines Dienstes unter `SYSTEM`, ausdrücklich die Browser-Brücke, wenn sie läuft. Der
       Agent erreicht ihn nicht (10013).

    Jede der drei Proben läuft auf `127.0.0.1` und auf `[::1]`, und an jedem der drei Hörer wird gezählt, dass keine Verbindung
    ankam. Gezählt wird nicht nur der Fehlercode des Agenten, weil ein Fehler auch andere Ursachen hätte.

17. **Ausnahme ohne Sperre nur ohne Dienst** (Entscheid des Orchestrators, 04.12.2026, O-2). Eine Loopback-Ausnahme ohne
    zugehörige Sperre darf nur bestehen, solange kein Plattformdienst läuft; läuft der Dienst, steht zu jeder Ausnahme
    seiner eigenen Projekte auch die Sperre. Das Mitnehmen der Sperren anderer Konten beim Rückbau (Punkt 7) steht davon
    unberührt. Neu installiert oder neu gestartet prüft der Dienst darum, bevor er den ersten `lauf_start` beantwortet,
    jede vorhandene Ausnahme der eigenen Projekte (Helfer-Liste gegen den eigenen Sublayer, wie in E-13 abgefragt). Fehlt
    zu einer Ausnahme die Sperre, legt der Dienst sie zuerst an (Punkt 3 dieses Nachtrags, nicht über den Helfer); erst
    danach beantwortet er `lauf_start`. Gelingt das Setzen nicht, startet kein Lauf: Der Dienst antwortet `dienst.intern`,
    bis die Prüfung einmal gelingt (fail closed).

    Das ist kein Abräumen im Sinn des Programms `einschluss-loeschen` („Abräumen gibt es nur hier, nie beim
    Dienststart“, Abschnitt „Programm `einschluss-loeschen`“): Jenes Abräumen entfernt Ausnahme und Sperre eines
    ruhenden Projekts; diese Prüfung entfernt nichts, sie ergänzt nur eine fehlende Sperre zu einer schon bestehenden
    Ausnahme. Die beiden Zeilen widersprechen sich darum nicht: Die eine verbietet Entfernen beim Start, die andere
    verlangt Ergänzen beim Start. Fälle: `steuer-dienststart-ausnahme-ohne-sperre-gesetzt`,
    `steuer-dienststart-ausnahme-ohne-sperre-scheitert`.

18. **Stand.** Nur Vertrag. Die Fälle sind rot, bis N1 gebaut ist. Gemessen sind die Grundlagen: das Filterpaar je SID in
    einem eigenen Sublayer mit Loopback-Ausnahme (18.11.2026), die dauerhafte Sperre über einen Dienstneustart (18.11.2026) und
    die Netzgrenze aus dem Container mit zwei erlaubten Ports (30.11.2026). Nicht gemessen sind: die dauerhaften Objekte über
    einen Neustart des Rechners, der dynamische Filter auf einem dauerhaften Sublayer, die Wirkung der Transaktionsfrist und die
    drei Gegenproben.

19. **Prüfung des Pipe-Servers.** Bevor der Plattformdienst eine Zeile an den Helfer schreibt, prüft er die Gegenseite.
    Nach dem Öffnen von `\\.\pipe\wb-helfer` (`CreateFileW` mit `SECURITY_SQOS_PRESENT` und `SECURITY_IDENTIFICATION`)
    liest er am geöffneten Griff, den er danach benutzt, den Besitzer der Pipe (`GetSecurityInfo`, `SE_KERNEL_OBJECT`,
    `OWNER_SECURITY_INFORMATION`), nie über den Namen (Nachtrag 10.12.2026 unten). Nur `S-1-5-18` ist der Helfer, auch
    Administratoren (`S-1-5-32-544`) nicht. Jeder andere Besitzer und jede gescheiterte Messung gelten so, als antwortete der
    Helfer nicht: Der Dienst schreibt keine Zeile, schließt den Griff und antwortet bei `projekt_neu` mit
    `dienst.helfer_fehlt` (Stufe 16). Bei `projekt_loeschen` gilt wie bei einem ausgefallenen Helfer
    `dienst.ausnahme_bleibt` (Stufe 17). Grund: `FILE_FLAG_FIRST_PIPE_INSTANCE` schützt den Namen nur, solange der Helfer
    läuft. Belegt ein anderer Prozess den Namen vor ihm, startet der Helfer nicht, und der Besetzer bekäme die Zeilen des
    Dienstes. Für `SETZE` wäre eine erfundene Antwort harmlos, für `ENTFERNE` nicht; diese Prüfung ergänzt das Nachlesen aus
    Punkt 6 und ersetzt es nicht. Endet der Server nach der Messung, so zeigt der Griff weiter auf die geschlossene Instanz;
    Schreiben oder Lesen scheitert dann, und es gilt wieder Stufe 16 oder 17. Die Entscheidung über die gemessene SID steht
    rein im Crate `plattform` (Modul `helfer_pruefen`, auf jedem System gebaut, ohne `unsafe`); die Aufrufe stehen unter
    `src/sys` (Modul `helfer_windows`). Den Aufruf in den Weg zum Helfer baut erst die Naht von `projekt_neu` und
    `projekt_loeschen`. Fall: `steuer-helfer-server-fremd`.

    **Nachtrag 10.12.2026: Besitzer der Pipe statt Token des Servers (Entscheid des Orchestrators, 10.12.2026, nach
    Messung).** Gemessen in der VM am 10.12.2026 mit einer Probe unter dem Dienstkonto `NT SERVICE\wb-plattform` gegen den
    laufenden Helfer: `CreateFileW` mit `SECURITY_IDENTIFICATION` gelingt, `GetNamedPipeServerProcessId` liefert den Prozess
    des Helfers, `OpenProcess` mit `PROCESS_QUERY_LIMITED_INFORMATION` scheitert mit Fehler 5; `GetSecurityInfo` mit
    `OWNER_SECURITY_INFORMATION` am selben Griff liefert `S-1-5-18`. Als `SYSTEM` gelingen alle Schritte. Damit antwortete
    jeder `projekt_neu` mit Stufe 16. Grund des neuen Wegs: Der Helfer legt seine Pipe mit dem Besitzer `SY` an, und nur ein
    Prozess unter `SYSTEM` oder mit dem Recht zur Wiederherstellung kann diesen Besitzer setzen. Das ist dieselbe
    Vertrauensgrenze wie bisher, denn auch bisher galt jeder Prozess unter `SYSTEM` als Helfer. Der Besitzer wird am Griff
    gelesen, den der Dienst danach benutzt; eine Messung über den Namen könnte eine andere Instanz treffen. Fälle: Eine Pipe
    des Testkontos, geöffnet wie der Weg zum Helfer, wird abgewiesen, und ihr Server erhält kein Byte (Test in
    `sys::helfer_windows`, eigener Name, damit kein laufender Helfer berührt wird); ein Griff, der keine Pipe ist, wird
    abgewiesen. Die Gegenprobe unter dem Namen `\\.\pipe\wb-helfer` bei gestopptem Helfer gehört zur Messung in der VM.
    Der Besitzer-Beweis (Besitzer `S-1-5-18` am Griff des Clients) trägt nur, weil `FILE_CREATE_PIPE_INSTANCE` (`0x4`) in der
    Zugriffsliste der Pipe des Helfers allein bei `SY` liegt (`GA` für `SY`, `0x12019b` ohne `0x4` für den Plattformdienst;
    eine weitere Instanz trüge dieselbe Beschreibung und damit denselben Besitzer), darum muss jede Änderung dieser Liste die
    Prüfung mitbedenken; die Fälle der Form `dacl` (`dacl-helfer` und seine Gegenproben) prüfen die Regel.
    Mutanten: `crates/plattform/src/sys/helfer_windows.rs` steht in `exclude_globs` von `rust/.cargo/mutants.toml`, denn die
    Datei ist ganz unter `src/sys` und nur hinter `#[cfg(windows)]` eingebunden; das Linux-Tor baut sie nie, jeder Mutant darin
    überlebte. Sie misst den Server der Pipe des Helfers über ihren Besitzer (`GetSecurityInfo` mit
    `OWNER_SECURITY_INFORMATION` am geöffneten Griff); der Kommentar dort nennt noch den alten Weg
    (`GetNamedPipeServerProcessId` und das Token des Prozesses) und gilt insoweit als überholt. Die Entscheidung über die
    gemessene SID steht in `crates/plattform/src/helfer_pruefen.rs`, das jedes System baut und dessen Mutanten im Tor
    bleiben; die Mutanten von `helfer_windows.rs` laufen auf der Windows-Testmaschine.
    alt: „Nach dem Öffnen von `\\.\pipe\wb-helfer` (`CreateFileW`) liest er mit `GetNamedPipeServerProcessId` den Prozess
    des Servers, öffnet ihn mit `PROCESS_QUERY_LIMITED_INFORMATION` und liest die Nutzer-SID seines Tokens (`TOKEN_QUERY`,
    `TokenUser`). Nur `S-1-5-18` ist der Helfer. Jede andere SID und jede gescheiterte Messung gelten so, als antwortete der“;
    „Endet der Server nach der Messung und bekommt ein Prozess unter `SYSTEM` seine Nummer, so zeigt der Griff weiter auf die
    geschlossene Instanz“;
    „die drei Aufrufe stehen unter `src/sys`“; „Nicht gemessen ist, dass das Dienstkonto `NT SERVICE\wb-plattform` Prozess
    und Token eines Dienstes unter `SYSTEM` mit diesen Rechten öffnen darf. Scheitert das in der VM, antwortet jeder
    `projekt_neu` mit Stufe 16 (fail closed), und der Weg der Messung wird neu entschieden.“

20. **Eintrag auf `\\.\MountPointManager` gescheitert.** Scheitert beim Start des Helfers der Eintrag `FR` für die
    Capability auf dem Gerät (Nachtrag „Vorprobe V1“, Punkt 7), so bleibt der Helfer im Dienst und bedient seine Pipe weiter.
    Er schreibt ein Ereignis der Quelle `wb-helfer` mit der Kennung 20 in das Protokoll `Application`. Die Zeile nennt den
    gescheiterten Schritt und die Fehlernummer des Systems: `geraet_eintrag <schritt> <nummer>`. Die Quelle `wb-helfer`
    belegt die Kennungen 20 (dieser Punkt), 21 (ein Aufrufer, der nicht der Plattformdienst ist, obwohl die Zugriffsliste ihn
    die Pipe öffnen ließ; höchstens 16 je Lauf) und 22 (`firewallapi_fehlt code=0x<8 Hex>`, Nachtrag „DLL-Suche im
    Dienstweg“, Punkt 3), je Typ Warnung. Der Plattformdienst erfährt
    davon nichts und kann den Zustand nicht abfragen. Grund: Der Eintrag ist eine Hilfe für die Werkzeuge des Agenten, keine
    Grenze. Fehlt er, scheitern im Container kanonische Pfade mit Fehler 5 (OPEN 16); das verengt, es öffnet nichts. Endete
    der Helfer deswegen, entstünde kein Projekt mehr, und der Ausfall einer Nebenleistung nähme das ganze Produkt mit.

21. **Fälle zu Punkt 3, 19 und Stufe 7 des Helfers.** Neu sind:

    | Fall | Form | erwartet |
    |---|---|---|
    | `helfer-ohne-sperre-zweimal-v4` | `helfer` | Zwei V4-Sperren und keine V6-Sperre: `ABGELEHNT ohne_sperre` |
    | `helfer-intern-liste-unlesbar` | `helfer` | Die Sperren stehen, die Liste ist unlesbar: `ABGELEHNT intern`, die Liste bleibt |
    | `steuer-helfer-server-fremd` | `steuer` | Der Server der Pipe ist nicht `S-1-5-18`: `dienst.helfer_fehlt`, keine Zeile an ihn, die Sperre steht |

    Mit `helfer-intern-liste-unlesbar` hat jede Antwort der Tabelle im Abschnitt „Admin-Helfer“ einen Fall der Form `helfer`,
    auch Stufe 7.

22. **Ereignis 130: eine Erlaubnis bleibt.** Scheitert am Ende eines Laufs (Punkt 5) das Löschen einer oder mehrerer seiner
    Erlaubnisse, schreibt der Dienst genau eine Zeile mit der ID 130, Typ Warnung, Quelle `wb-plattform`:
    `erlaubnis_bleibt anlass=<lauf_ende|job_leer> rest=<k> fehler=0x<8 Hex>`. `anlass` sagt, was das Ende auslöste:
    `lauf_ende` die Anfrage, `job_leer` das Leeren des Jobs. `rest` ist die Zahl der Erlaubnisse dieses Laufs, die nach dem
    Löschen noch stehen, 1 bis 8. `fehler` ist der Rückgabewert des ersten gescheiterten Aufrufs der Engine, acht
    Hexziffern in Großschrift. Die Zeile entsteht wie jede Zeile des Dienstes nur aus festen Wörtern und Zahlen (Nachtrag
    „Ereignisprotokoll des Plattformdienstes“, Punkt 2). Sie nennt darum keine SID, keinen Pfad, keinen Nutzernamen, keine
    Sitzung und keine Kennung eines Filters. Die Antwort auf `lauf_ende` bleibt `{"ok":true}`, weil der Job endet; die Zeile
    ändert keine Entscheidung. Die Flutbremse gilt für diese Zeile nicht: Sie entsteht höchstens einmal je Lauf, und ein Lauf
    braucht einen gelungenen `lauf_start`. Die Entscheidung über die Zeile steht rein in `ereignis`, der Aufruf unter
    `src/sys`. Fall: `steuer-lauf-ende-erlaubnis-loeschen-scheitert`.

## Nachtrag 11.12.2026: Programmordner nur prüfen (Schritt 6d)

Entscheid des Orchestrators, 11.12.2026. Grund (hergeleitet aus dem Paket, nicht in der VM gemessen): Schritt 6d setzte RX je
AppContainer-SID auf jeden Programmordner und schrieb auf deren Elternordner den Eintrag der Capability. Dafür braucht die
Person `WRITE_DAC` auf diesen Ordnern. Der Installer legt den Produktordner unter `C:\Program Files` geschützt an, mit
`(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)` und ohne `WRITE_DAC` für die Person; `C:\Program Files` gehört
TrustedInstaller. Dann endete 6d mit Fehler 5 und 69, und nach einer Installation startete kein Lauf.

1. **Programmordner.** Schritt 6d schreibt keinen Programmordner mehr. Er öffnet jeden kanonisch (Ordner, nicht umgelenkt)
   und prüft, dass der Container RX (`0x1200a9`, also `FILE_GENERIC_READ` und `FILE_EXECUTE`) bekommt: auf dem Ordner selbst,
   auf einem neuen Unterordner und auf einer neuen Datei darin. Die Beschreibung der Kinder bildet das System aus der des
   Ordners (`CreatePrivateObjectSecurityEx` mit den Regeln der Vererbung und der Abbildung der Dateirechte). Es genügt ein
   erlaubender Eintrag mit `(OI)(CI)` für ALL APPLICATION PACKAGES (`S-1-15-2-1`, `AC`) oder ALL RESTRICTED APPLICATION
   PACKAGES (`S-1-15-2-2`). Ein verweigernder Eintrag für eine dieser SIDs, für die AppContainer-SID oder für die Capability
   davor lässt die Prüfung scheitern.
2. **Elternordner nur der Kette eines Programmordners.** Ein Elternordner, den weder die Kette des Arbeitsordners noch die des
   Ordners des AppContainers braucht, wird nur geprüft: Der Container muss `(RA,S)` auf dem Ordner selbst bekommen. Ein
   Eintrag der Capability ist dort nicht nötig; RX für ALL APPLICATION PACKAGES oder ALL RESTRICTED APPLICATION PACKAGES
   genügt (Entscheid des Orchestrators, 11.12.2026). `C:\Program Files` trägt dafür von Windows `(A;;0x1200a9;;;AC)` und
   `(A;;0x1200a9;;;S-1-15-2-2)`, ohne Eintrag der Capability (gemessen in der VM, 11.12.2026). Jeder andere Elternordner bleibt wie im Nachtrag
   „Vorprobe V1“, Punkt 2; `C:\` und `C:\Users` bleiben Ordner des Installers.
3. **Wie geprüft wird.** Die Prüfung ist die des Systems: AuthZ mit dem Token der Person, darauf die AppContainer-SID des
   Projekts und die Capability `werkbankEinschluss` (`AuthzInitializeContextFromToken`, `AuthzSetAppContainerInformation`,
   `AuthzAccessCheck`), auf der Beschreibung mit Besitzer, Gruppe und DACL. Damit gelten die Regeln des Systems für
   AppContainer, die Reihenfolge der Einträge und die Gruppen. Es gibt keine eigene Auswertung der Einträge. Gründe: Eine
   eigene Auswertung wiederholt Regeln des Systems und kann von ihnen abweichen. `GetEffectiveRightsFromAcl` kennt keine
   Regeln für AppContainer. Ein Token des Containers bräuchte einen Aufruf außerhalb der dokumentierten Schnittstelle.
   Folge: Auch ein Eintrag für die AppContainer-SID selbst oder für die Capability genügt, etwa ein alter Eintrag aus einem
   Lauf vor dieser Änderung. Die Prüfung misst, was der Container bekommt, nicht wer den Eintrag gesetzt hat.
   - **Nachtrag 13.12.2026: `S-1-15-2-2` allein (Entscheid des Orchestrators, 13.12.2026).** Gemessen in der Windows-VM am
     13.12.2026: Ein Eintrag mit RX nur für ALL RESTRICTED APPLICATION PACKAGES (`S-1-15-2-2`) lässt einen echten normalen
     App-Container-Prozess eine Datei lesen. Dieselbe Prüfung mit AuthZ wertet einen solchen Eintrag allein als nicht
     ausreichend, auf dem Programmordner wie auf einem Elternordner. Ein Eintrag für ALL APPLICATION PACKAGES allein genügt
     ihr. Die Prüfung ist hier strenger als das System und schlägt geschlossen fehl (`Fehler::NichtFreigegeben`, 69
     `lauf.programmordner_gesperrt`). Kein Weg des Produkts braucht den Eintrag für `S-1-15-2-2` allein: Das Paket schreibt
     ihn zusammen mit dem für ALL APPLICATION PACKAGES (`ORDNER_RECHTE` in `paket/bau.py` und
     `crates/plattform/src/ordnerpruefung.rs`), und `C:\Program Files` trägt beide. Ein Programmordner außerhalb der
     Installation (Punkt 32 „Programmordner außerhalb der Installation“) braucht darum den Eintrag für ALL APPLICATION PACKAGES. alt (Punkt 1 und 2):
     „Es genügt ein erlaubender Eintrag mit `(OI)(CI)` für ALL APPLICATION PACKAGES (`S-1-15-2-1`, `AC`) oder ALL RESTRICTED
     APPLICATION PACKAGES (`S-1-15-2-2`).“ und „RX für ALL APPLICATION PACKAGES oder ALL RESTRICTED APPLICATION PACKAGES
     genügt“. Seither genügt für die Prüfung nur der Eintrag für ALL APPLICATION PACKAGES; einer für `S-1-15-2-2` allein
     nicht. Fälle: `gemessene_listen_der_installation`, `programmordner_pruefung_mit_gegenproben`
     (`crates/winsys/src/sys/windows.rs`).
   - **Nachtrag 13.12.2026: Verbote liest die Prüfung selbst (Entscheid des Orchestrators, 13.12.2026).** Gemessen in der
     Windows-VM am 13.12.2026: Ein verweigernder Eintrag `(D;OICI;WP;;;AC)` neben einem erlaubenden für die
     AppContainer-SID ließ die Prüfung mit AuthZ zustimmen; AuthZ wertete das Verbot im Paketteil nicht aus. Punkt 1 gilt
     weiter. Darum liest Schritt 6d die Liste jedes geprüften Ordners zusätzlich selbst. Steht darin ein verweigernder
     Eintrag für ALL APPLICATION PACKAGES, ALL RESTRICTED APPLICATION PACKAGES, die AppContainer-SID oder die Capability,
     scheitert die Prüfung, gleich was AuthZ gewährt. Das gilt mit jeden Rechten und jeden Flags, also auch für einen
     geerbten Eintrag und einen, der nur vererbt wird. Ein verweigernder Eintrag mit Bedingung zählt nach seiner SID, ein
     verweigernder Objekteintrag immer. Folge: 69, `lauf.programmordner_gesperrt` mit dem Ort. Grund: Ein solcher Eintrag
     zeigt, dass der Verwalter dem Container etwas verbieten wollte; der Start soll dann sichtbar anhalten. alt (Punkt 3):
     „Die Prüfung misst, was der Container bekommt, nicht wer den Eintrag gesetzt hat.“ Seither misst sie das und lehnt
     zusätzlich jedes Verbot für den Container ab. Gemessen in der Windows-VM am 13.12.2026 für das Lesen: Ein echter
     App-Container-Prozess las mit `type` eine Datei, deren Ordner ein verweigerndes Leserecht (`0x1200a9`) für die eigene
     AppContainer-SID neben einem erlaubenden für ALL APPLICATION PACKAGES trug; ebenso mit Verbot für ALL APPLICATION
     PACKAGES neben einem Erlauben der AppContainer-SID. Ohne erlaubenden Eintrag las er nicht. Kontrolle ohne Container:
     Dasselbe Leseverbot für die Benutzer-SID hielt ein Standardkonto und das messende Konto ab. Das System setzt ein
     Leseverbot für den Paketteil neben einem Erlauben also nicht durch, für eine Benutzer-SID schon. Ausführen, gemessen
     in der Windows-VM am 14.12.2026 für Konten mit eigenem Token (Entscheid des Orchestrators, 14.12.2026): Ein Verbot von
     `X` für die Benutzer-SID hielt ein Standardkonto und das messende Konto ab. `CreateFileW` mit dem Ausführrecht und ein
     Start über `Process.Start` endeten mit Fehler 5, ein Start über `cmd` meldete „Access is denied.“, und es entstand kein
     Prozess; ohne das Verbot gelang derselbe Start. Ausführverbot gemessen (14.12.2026, Entscheid des Orchestrators,
     14.12.2026): wirkt, wenn das Konto selbst startet; wirkt nicht bei einem erhöhten Erzeuger und nicht im Container für
     AC oder die Container-SID neben einem Erlauben. Im Einzelnen: Startete ein erhöhter Erzeuger das Programm für das Konto
     oder mit dem Token eines Containers (`CreateProcessW`), lief es trotz Verbot (sein Exitcode 42); startete das Konto es
     selbst über `cmd`, blieb der Start mit „Access is denied.“ aus. Im Container lief es trotz Verbot von `X` für ALL
     APPLICATION PACKAGES oder die eigene SID neben einem Erlauben; ohne erlaubenden Eintrag startete es nicht.
     Hergeleitet: Das System öffnet das Programm mit dem Token des Erzeugers. Kein Schutz darf auf Ausführ-ACEs für das
     Zielkonto oder den Container beruhen. Das Produkt tut das nicht (geprüft im Code am 14.12.2026): Kein erhöhter Teil
     startet ein Programm für ein anderes Konto oder einen Container; der Plattformdienst, der Admin-Helfer und der Halter
     starten außerhalb ihrer Tests nur Fäden. Den Agenten erzeugt der Starter als Prozess der Person im App-Container
     (`Angehalten::erzeugen` in `crates/dienst/src/sys/windows.rs`). Schritt 6d verlangt ein Erlauben von RX und lehnt
     jedes Verbot für den Container ab (oben); Ausführen im eigenen Arbeitsordner kann der Container ohnehin
     (`rust/spec/start/README.md`, „Ablauf vor dem exec“, Punkt 5). Ungültig sind die Ausführfälle
     der Messung vom 13.12.2026 (Standardkonto und Container, je mit Verbot von `X`): Sie werteten den Exitcode 5 als
     gelungenen Start, und `cmd` meldet einen verweigerten Start mit demselben Wert 5 (`ERROR_ACCESS_DENIED`). Ein
     Erfolgscode einer Messung fällt darum nie mit einem Win32-Fehlercode zusammen. alt: „Offen ist das Ausführen: Der
     Container startete das Programm trotz Verbot von `X` für ALL APPLICATION PACKAGES oder die eigene SID, aber ein
     Standardkonto ohne Container startete es auch trotz Verbot von `X` für seine Benutzer-SID; diese Kontrolle trägt
     nicht, die Ursache ist nicht gemessen.“ Fälle: `verbot_fuer_den_container` (`crates/winsys/src/freigabe.rs`), `gemessene_listen_der_installation`,
     `programmordner_pruefung_mit_gegenproben` (`crates/winsys/src/sys/windows.rs`).
4. **Fehler.** Bekommt der Container auf einem dieser Ordner seine Rechte nicht, endet Schritt 6d mit 69,
   `lauf.programmordner_gesperrt`, Grund `Programmordner fuer den Einschluss nicht freigegeben` (in `winsys`
   `Fehler::NichtFreigegeben`). Jeder andere Fehler der Prüfung ist 69, `lauf.einschluss_fehlt`. Alle Ordner werden geprüft,
   bevor die erste Liste sich ändert; ein Fehlschlag lässt also jede Liste wie vorher.
5. **Entfernen.** Was die Freigaben des Projekts entfernt (`einschluss-loeschen`), lässt die Programmordner und die
   Elternordner nur ihrer Kette aus. Dort entfernt es nichts, auch keinen alten Eintrag der SID. Stand bis 11.12.2026: Es nahm
   die Einträge der SID auch dort heraus.
6. **Installer.** Das Paket gibt dem Produktordner `(A;OICI;0x1200a9;;;AC)` und `(A;OICI;0x1200a9;;;S-1-15-2-2)`, wie Windows
   sie für `C:\Program Files` vorgibt. Ein Programmordner außerhalb der Installation, etwa
   `C:\Users\<Person>\AppData\Local\Programs\…` aus dem Beispiel der Einschlussdatei, braucht dieselben Einträge (OPEN 32).
7. **Fälle.** Einheitstests in `rust/crates/winsys/src/freigabe.rs` (`programmordner_nur_pruefen`,
   `reicht_nur_mit_allen_rechten`, angepasst `drei_ketten_einzeln` und `gemeinsame_eltern_einmal_und_ohne_vererbung`).
   Windows-Tests in `rust/crates/winsys/src/sys/windows.rs`: `programmordner_pruefung_mit_gegenproben` (AC und
   `S-1-15-2-2` genügen; ohne Eintrag, mit Verweigerung für AC, die SID oder die Capability, ohne Vererbung oder nur für
   Dateien 69; die Beschreibung vor und nach jedem Aufruf gleich; die alte Form schreibt) und
   `freigaben_des_projekts_mit_gegenproben` (ein Elternordner nur der Programmkette ohne `(RA,S)` ergibt
   `NichtFreigegeben`, nichts ändert sich) und `gemessene_listen_der_installation` (die in der VM gemessenen Listen als
   SDDL: `C:\Program Files` mit Besitzer TrustedInstaller und ohne Eintrag der Capability genügt als Elternordner, ohne die
   Einträge für AC und `S-1-15-2-2` nicht; Produktordner und `bin` in der heutigen Form des Pakets genügen nicht, mit
   `(A;OICI;0x1200a9;;;AC)` oder `(A;OICI;0x1200a9;;;S-1-15-2-2)` schon). Stand: gebaut; in der VM nicht gemessen.
8. **Leseordner (Entscheid des Orchestrators, 11.12.2026).** `freigaben_setzen` und `freigaben_entfernen` nehmen neben den
   Programmordnern eine Liste von Leseordnern (`leseordner`). Ein Leseordner gehört der Person, nicht der Installation, etwa
   `konfig` einer Sitzung von `pi` oder `opencode` in ihrem Profil (Vertrag 1, Schritt 8). Er wird darum geschrieben wie der
   Arbeitsordner, nur mit RX statt Modify: `(A;OICI;0x1200a9;;;<AppContainer-SID>)` auf dem Ordner, `(RA,S)` ohne Vererbung
   für die Capability auf jedem Elternordner, jeweils nur, wo der Eintrag fehlt; Entfernen nimmt beides wieder heraus wie beim
   Arbeitsordner. Ein Leseordner, der ein Programmordner oder der Arbeitsordner ist, in einem davon liegt oder einen davon
   enthält, ist ein Fehler der Form. Schritt 6d übergibt keinen Leseordner. Grund: Als Programmordner geprüft, endete der Start
   von `pi` und `opencode` mit 69, `lauf.programmordner_gesperrt`, denn nach Punkt 1 schreibt niemand mehr RX auf `konfig`.
   Einheitstest `ein_leseordner_wird_geschrieben_wie_der_arbeitsordner` in `rust/crates/winsys/src/freigabe.rs`; die Liste
   von `konfig` am Ende misst der VM-Fall `vm_k3_angriffe_auf_konfig`. Stand: gebaut; in der VM nicht gemessen.

## Nachtrag 11.12.2026: EP3 aufgehoben, fail closed

Entscheid des Orchestrators, 11.12.2026: Der Schalter EP3 fällt. Jeder Bau des Plattformdienstes, auch der ausgelieferte, legt mit
`projekt_neu` Projekte an und löscht sie mit `projekt_loeschen`, mit der echten Sperre aus dem Nachtrag „Netzgrenze je
AppContainer-SID (Schritt N1)“. Wo die Sperre nicht steht oder nicht greift, lehnt der Dienst ab; das ersetzt den Schalter.
alt (EP3): „Der ausgelieferte Bau lehnt `projekt_neu` und `projekt_loeschen` mit `dienst.intern` ab (Quelle `ep3`), bis die
Netzgrenze in der Windows-VM gemessen ist. Nur der Testbau mit dem Merkmal `ohne_filter` führt sie aus, mit Filter-Engine und
Helfer.“

1. **Fail closed bei `projekt_neu`.** Erfolg nur, wenn die dauerhafte Sperre V4 und V6 der SID steht, in ihrer Transaktion
   zurückgelesen ist (je Form und Schicht genau eine, keine veraltete) und der Helfer `SETZE` mit `OK gesetzt` bestätigt. Jeder
   andere Weg ist eine Ablehnung, und das Projekt kommt nicht in die Tabelle:

   | Weg | Antwort | danach |
   |---|---|---|
   | Filter-Engine nicht zu öffnen (Dienst `BFE` gestoppt oder fehlt) | `dienst.intern`, Quelle `engine schritt=engine` | kein Filter, keine Zeile an den Helfer |
   | Transaktion nicht zu beginnen, auch zweimal belegt (Punkt 8) | `dienst.intern`, Quelle `engine schritt=txn_beginn` | wie oben |
   | Ein Filter scheitert, das Paar stünde nur halb | `dienst.intern`, Quelle `engine` mit dem Schritt des Filters | Transaktion abgebrochen, wie oben |
   | Die Rückleseprobe findet das Paar nicht ganz | `dienst.intern`, Quelle `engine schritt=rueckgelesen` | Transaktion abgebrochen, wie oben |
   | Helfer antwortet nicht, oder der Server der Pipe ist nicht der Helfer (Punkt 19) | `dienst.helfer_fehlt` (Stufe 16) | Sperre steht, keine Ausnahme |
   | Helfer antwortet mit einem anderen Wort | `dienst.intern`, Quelle `helfer` | Sperre steht, keine Ausnahme |

   Der Dienst fragt den Helfer erst, wenn die Sperre steht; eine Ausnahme ohne Sperre entsteht so nie. Eine stehende Sperre ohne
   Projekt ist sicher: Ohne Ausnahme erreicht der Agent den Loopback ohnehin nicht. `projekt_loeschen` bleibt wie in Punkt 6 des
   Nachtrags N1: die Ausnahme zuerst, aus der Liste nachgewiesen, dann die Sperre.

2. **Merkmal `ohne_filter`.** Es schaltet nur noch Testteile: die Naht `WB_PRUEF_NAHT_MS` des Dienstes (Befund W-1) und das
   Modul der VM-Tests von Schritt G5. Der Name bleibt; der Paket-Vertrag verbietet ihn im Auslieferungsbau weiter (Stufe 16,
   `paket.merkmal_verboten`). Die Quelle `ep3` der Zeile von 118 entfällt.

3. **Fälle.** Neu sind:

   | Fall | Form | erwartet |
   |---|---|---|
   | `steuer-projekt-neu-engine-fehlt` | `steuer` | Filter-Engine nicht erreichbar: `dienst.intern`, kein Projekt, kein Filter, keine Zeile an den Helfer |
   | `steuer-projekt-neu-rueckgelesen-falsch` | `steuer` | Die Rückleseprobe findet kein ganzes Paar: `dienst.intern`, Transaktion abgebrochen, sonst wie oben |

   Die Kerntests `projekt_neu_ohne_sperre_lehnt_ab` und `projekt_neu_ohne_bestaetigung_des_helfers_lehnt_ab` gehen jeden Weg der
   Tabelle. Gegenprobe: Ohne die Prüfung des Ergebnisses der Sperre in `projekt_neu` oder ohne die Rückleseprobe erreicht eine
   Zeile den Helfer, und der Test ist rot.

4. **Stand.** Gebaut am 11.12.2026. Nicht gemessen: der Lieferbau in der VM. Die VM-Läufe 9 und 10
   vom 10.12.2026 maßen den Testbau mit `ohne_filter`. Der erste Lauf des Lieferbaus misst `projekt_neu` mit Sperre und die
   Gegenproben „Sperre fehlt“ und „Engine gestoppt“ (OPEN 31).

## Nachtrag 12.12.2026: DLL-Suche im Dienstweg

Entscheid des Orchestrators, 12.12.2026, nach einem Sicherheitsbefund: Die Dienste `wb-plattform` und `wb-helfer` liefen im
Dienstweg ohne `dllsuche::haerten`. `wb-plattform` rief den Schritt nur im Einrichtungsweg (`--einrichten`, `--entfernen`),
`wb-helfer` gar nicht. Ein `LoadLibrary` mit bloßem Namen hätte im Dienst zuerst den Programmordner durchsucht. alt: „erster
Schritt der Einrichtung“ (Punkt 3.1 des Nachtrags „Einrichtung durch den Installer“), im Dienst ohne Schritt.

1. **Ort.** `dllsuche::haerten` ist die erste Anweisung von `main` beider Programme, vor dem Lesen des Aufrufs, vor dem Rahmen
   des Dienstes, vor der Ladeprüfung der C-Laufzeit und vor dem Ereignisprotokoll: `rust/crates/plattform/src/main.rs` mit dem
   Namen `wb-plattform`, `rust/crates/plattform-helfer/src/bin/wb_helfer.rs` mit dem Namen `wb-helfer`. Es ist derselbe Aufruf
   wie in den übrigen Programmen; eine zweite Fassung gibt es nicht. Der Einrichtungsweg von `wb-plattform` ruft ihn nicht
   mehr selbst, denn `main` steht vor ihm.
2. **Fehler.** Lässt sich die Suche nicht auf System32 beschränken, schreibt der Schritt eine Zeile auf stderr
   (`wb-plattform: DLL-Suche: nicht auf System32 beschraenkbar`, ebenso mit `wb-helfer`) und das Programm endet sofort mit
   dem Exitcode 5, fail closed, wie bisher im Einrichtungsweg. Als Dienst erreicht es dann den Dienststeuerungs-Manager nicht;
   der Start scheitert, und der Dienst läuft nicht. Der Code 5 gilt für `wb-helfer` neu neben 64 und 69.
3. **Grenze.** Der Schritt wirkt auf jedes spätere Laden mit bloßem Namen. Die statischen Importe lädt das System vor `main`.
   Für die Importtabelle des Programms selbst gilt im Bau `x86_64-pc-windows-msvc` der Linker-Schalter
   `/DEPENDENTLOADFLAG:0x800` (`rust/.cargo/config.toml`), dazu die Ladeprüfung der C-Laufzeit (Nachtrag 02.12.2026). Der
   Schalter gilt nicht für die Importe einer importierten Bibliothek: Diese löst das System mit den Ladeflaggen jener Bibliothek
   auf, also mit dem Programmordner zuerst. Gemessen im Block D (12.12.2026): Der statische Import `firewallapi.dll` lud in
   `wb-plattform` und `wb-helfer` die Attrappe `fwbase.dll` aus `bin\` und `lib\`, mit und ohne den Schritt; danach liefen
   beide Dienste nicht. Darum gilt:
   - Kein ausgeliefertes Programm importiert statisch eine Bibliothek, die weder KnownDLL noch API-Set noch `ntdll.dll` ist
     und für die der Attrappen-Block (Punkt 7) keine 0 Marken zeigt. Die Liste und ihre Prüfung stehen in Punkt 6.
   - `wb-plattform` und `wb-helfer` laden `firewallapi.dll` erst bei Bedarf, einmal je Prozess, mit
     `LoadLibraryExW(L"firewallapi.dll", NULL, LOAD_LIBRARY_SEARCH_SYSTEM32)`; diese Flagge gilt auch für die Bibliotheken,
     die sie braucht. Die Funktionen holt `GetProcAddress` (`NetworkIsolationGetAppContainerConfig`, im Helfer auch
     `NetworkIsolationSetAppContainerConfig`). Fehlt die Bibliothek oder eine Funktion, gilt fail closed mit eigenem Grund:
     Die Liste der Loopback-Ausnahmen wird weder gelesen noch geschrieben, jede Anfrage, die sie braucht, scheitert wie bei
     einem gescheiterten Aufruf, und der erste Fehlschlag schreibt eine Zeile `firewallapi_fehlt code=0x<8 Hex>` (Win32-Code
     des Ladens, 127 für eine fehlende Funktion). Die Zeile steht unter der Quelle `wb-plattform` mit der ID 131, Typ Fehler, und
     unter der Quelle `wb-helfer` mit der ID 22, Typ Warnung. Die ID 131 liegt wie 130 außerhalb von 101 bis 118 und außerhalb
     der Meldungstabelle.
   alt: „Die statischen Importe lädt das System vor `main`; für sie gilt im Bau `x86_64-pc-windows-msvc` der Linker-Schalter
   `/DEPENDENTLOADFLAG:0x800` (`rust/.cargo/config.toml`) und die Ladeprüfung der C-Laufzeit (Nachtrag 02.12.2026).“ Beide
   Dienste importierten `firewallapi.dll` statisch (`raw-dylib`).
4. **Prüfung.** Die Tests `tests/dll_suche_zuerst.rs` der Crates `plattform` und `plattform-helfer` lesen die Windows-Liste
   des Pakets (`dienst bin/wb-plattform.exe …`, `dienst lib/wb-helfer.exe …`) und die ersten zwei Anweisungen von `main`:
   `#[cfg(windows)]` und `if let Some(code) = dllsuche::haerten("<programm>") {`. Sie laufen auf jedem System. Gegenproben:
   ohne den Schritt, mit einer Anweisung davor, mit falschem Namen und ohne `#[cfg(windows)]` ist der Test rot. Dieselben
   Dateien prüfen `src/sys/windows.rs` beider Crates: kein `#[link(name = "firewallapi"`, keine Deklaration einer Funktion
   `NetworkIsolation*` und das Laden mit `LOAD_LIBRARY_SEARCH_SYSTEM32` (0x800). Gegenproben: der statische Import des Blocks D,
   eine Deklaration, eine andere Flagge und das Laden ohne Flagge sind rot.
5. **Stand.** Gebaut am 12.12.2026. Gemessen im Block D (12.12.2026, MSI aus dem Stand mit dem Schritt): Mit dem Schritt hatten
   beide Dienste im Grundzustand 0 Module außerhalb von System32; mit den Attrappen im Programmordner luden beide `fwbase.dll`
   aus ihm (Punkt 3). Nicht gemessen: der Stand mit `firewallapi.dll` zur Laufzeit; das misst die Gegenprobe (Block E). alt:
   „Nicht gemessen: der Start beider Dienste in der VM mit dem Schritt und eine Attrappe einer Bibliothek im Programmordner, die
   vorher geladen wird und danach nicht.“
6. **Liste der statischen Importe.** `rust/spec/windows-einschluss/statische-importe.txt` ist geschlossen. Erlaubt ist eine
   Bibliothek dort als KnownDLL (gemessene Liste des Grundabbilds), als API-Set (`api-ms-win-*`, `ext-ms-win-*`), als
   `ntdll.dll` oder mit dem Beleg des Attrappen-Blocks (`Block <Name> <TT.MM.JJJJ> marken=0`) für die genannten Programme. Eine
   Bibliothek ohne Beleg steht dort als offen, mit Zuordnung und Befund; sie wird geschlossen erst mit dem Beleg.
   `firewallapi.dll` steht dort nie. Der Test `rust/crates/dllsuche/tests/statische_importe.rs` prüft:
   - Teil (a), auf jedem System: Jede Stelle `#[link(name = …)]` der ausgelieferten Crates (Quelle `bin:<crate>:` der
     Windows-Liste des Pakets) und ihrer Pfad-Abhängigkeiten steht auf der Liste, soweit ein Windows-Bau sie übersetzt
     (Nachtrag 17.12.2026, Entscheid des Orchestrators, 17.12.2026): Ein Modul hinter einem `cfg`, das unter Windows nie gilt
     (etwa `target_os = "macos"`, `unix`, `not(windows)`), eine Datei darunter, eine Datei mit einem solchen `#![cfg]` und eine
     Stelle `#[link]` mit einem solchen `cfg` daneben zählen nicht. Es gibt keine Ausnahme nach dem Dateinamen; eine Datei,
     die kein `mod` lädt, und ein `cfg`, das von einem Feature abhängt, zählen. Ein `#[cfg_attr(…, link(name = …))]` zählt,
     außer sein Prädikat gilt unter Windows nie. macOS-Bibliotheken stehen darum nicht auf der Liste. alt: „steht auf der
     Liste.“ Die Importe von `std` und von Fremd-Crates sieht Teil (a) nicht; die Bibliotheken des Fensters (`opengl32.dll`, `dwmapi.dll`, `uxtheme.dll`,
     `uiautomationcore.dll`, aus winit, glutin, accesskit und windows-sys) stehen darum aus der gemessenen Importtabelle auf
     der Liste.
   - Teil (b), mit `WB_WINDOWS_BIN` (zeigt auf den Stufenordner des Lieferbaus, darunter `bin\` und `lib\`): Die
     Importtabelle und die Tabelle der verzögerten Importe jeder `.exe` der Windows-Liste, auch der fremden, stehen auf der
     Liste; ein offener Eintrag ohne Import ist rot. alt: „mit `WB_WINDOWS_BIN` (Stufenordner des Lieferbaus mit `bin\` und
     `lib\`)“. Der Fall ist `#[ignore]`: Ein Testlauf ohne `--ignored` zeigt ihn als ignoriert, nie als grün. Ohne die
     Variable ist er rot. Er läuft als Stufe des Lieferbaus nach dem Bau, mit `--ignored` und der Variablen; rot hält die
     Auslieferung an. alt: „Das Windows-Tor ruft ihn mit `--ignored` und der Variablen.“ Fehlt eine `.exe` der Windows-Liste
     in der Stufe, ist er rot („Programme fehlen“ mit dem Pfad). Danach schreibt er genau eine feste Zeile
     `statische_importe|programme=<n>` auf stdout (`n` die Zahl der geprüften `.exe`; 0 ist rot); die Stufe ruft ihn mit
     `-- --ignored --nocapture` und liest diese Zeile.
   - Die Form: Ein geschlossener Eintrag ohne Beleg (etwa ein Fenster-Eintrag ohne Block, ohne Datum oder mit Marken), eine
     falsche KnownDLL und `firewallapi.dll` in jeder Form sind rot. Gegenproben: ein künstlicher `raw-dylib`-Import von
     `fwbase.dll` und eine künstliche Importtabelle mit `fwbase.dll` sind rot.
7. **Attrappen-Block vor jeder Windows-Auslieferung.** Vor jeder Auslieferung für Windows läuft
   `rust/spec/windows-einschluss/vm/dll-attrappen.ps1` (mit `LIESMICH.md` im selben Ordner) in einem Wegwerfklon auf dem
   installierten MSI dieser Auslieferung. Das Skript legt in jeden Programmordner (`bin\`, `lib\` und deren Unterordner mit
   Programmen) eine Attrappe für jede Bibliothek, die ein Programm dort statisch oder verzögert importiert, samt den Importen
   dieser Bibliotheken aus System32 (Hülle, ohne KnownDLLs und API-Sets), und für jedes Modul der laufenden Dienste. Dann
   startet es die Dienste neu und jedes Programm einmal. Soll: 0 Marken, 0 Abbrüche des Laders (0xC0000135, 0xC0000139,
   0xC000007B, 0xC0000142; eine Attrappe ohne die gesuchte Funktion bricht den Start vor `DllMain` ab und hinterlässt keine
   Marke), 0 Module außerhalb von System32 in den Diensten, und jeder Dienst, der vorher lief, läuft. alt: „Soll: 0 Marken, 0
   Module außerhalb von System32 in den Diensten, und jeder Dienst, der vorher lief, läuft.“ Jede andere Zeile ist rot, und die Auslieferung wartet. Teil (b) des Tests aus Punkt 6
   läuft vorher als Stufe des Lieferbaus nach dem Bau; rot hält die Auslieferung an. `attrappe.c` ist ein Testwerkzeug für den
   VM-Block und wird nicht ausgeliefert.
8. **Folgeimporte und verzögertes Laden.** Eine Bibliothek, die ein Programm statisch importiert, lädt ihre eigenen Importe
   (Folgeimporte) vor `main` mit dem Programmordner zuerst; weder `dllsuche::haerten` noch `/DEPENDENTLOADFLAG:0x800` erreicht
   sie (Punkt 3). Gemessen im Attrappen-Block E2 (12.12.2026): `werkbank-fenster` nahm `glu32.dll`, einen Folgeimport von
   `opengl32.dll`, aus `bin\` und endete mit `0xC0000139`. Darum gilt ein gemeinsames Muster für jedes Programm: Eine
   Bibliothek, die weder KnownDLL noch API-Set ist, lädt das Programm verzögert, wenn sie sich verzögern lässt, und
   `dllsuche::haerten` ist die erste Anweisung von `main`. Die verzögerte Bibliothek lädt dann beim ersten Aufruf nach dem
   Schritt, sie und ihre Folgeimporte nur aus System32. Lädt sie nicht, endet das Programm mit einer SEH-Ausnahme des
   Delay-Helfers (fail closed, kein fester Exitcode). Der Helfer `dllsuche::bau::verzoegert(<programm>, &[<dll>, …])` im
   `build.rs` des Crates (nur `std`, als Build-Abhängigkeit) gibt für `msvc` je Bibliothek `/DELAYLOAD:<dll>` und einmal
   `delayimp.lib` nur an den Linker dieses Programms. Die Wahl des Ziels liest nur `TARGET` und `CARGO_CFG_TARGET_ENV`, nie
   den Host. Für `gnu` baut er heute nichts und warnt (GNU `ld` kennt kein `/DELAYLOAD`); Ziele außer Windows haben nichts zu
   verzögern. Ein Name mit Pfad, ohne `.dll` oder doppelt und eine leere Liste halten den Bau an. Nicht verzögern lassen
   sich Bibliotheken mit Daten-Exporten und solche, die vor `main` gebraucht werden (die C-Laufzeit). Prüfung:
   `tests/dll_suche_schutz.rs` von `dllsuche` ist rot, wenn ein Programm mit einem solchen Aufruf `dllsuche::haerten` nicht
   als erste Anweisung trägt, ohne Ausnahme aus der Liste der bekannten Lücken. Teil (b) von `tests/statische_importe.rs` ist
   rot, wenn eine so verzögerte Bibliothek in der normalen Importtabelle des Programms steht. Diese Regel schließt keinen
   Eintrag der Liste aus Punkt 6; eine verzögerte Bibliothek bleibt offen, bis der Attrappen-Block für das Programm 0 Marken
   und keinen Abbruch des Laders zeigt.
   Nachtrag 12.12.2026 (Entscheid des Orchestrators, 12.12.2026): Für `gnu` baut der Helfer je Bibliothek mit eigener
   Namensliste in `dllsuche::bau` (heute nur `secur32.dll`, die 106 Namen der Importbibliothek von mingw-w64-crt 14.0.0) mit
   `dlltool --output-delaylib` eine verzögerte Importbibliothek im `OUT_DIR` und linkt sie als statische Bibliothek des Crates
   samt `libdelayimp.a` vor den Archiven der Abhängigkeiten, für jedes Ziel des Crates. Als dynamische Bibliothek stand sie
   hinter dem Archiv von `windows-sys` 0.61, das `secur32.dll` als `raw-dylib` importiert, und wirkte nicht (gemessen). Eine Bibliothek ohne Namensliste behält die Warnung. Fehlt `dlltool` oder
   schlägt es fehl, hält der Bau an. `modellweg`, `werkbank-halter` und `werkbank-lauf` laden `secur32.dll` verzögert: Ihre
   Funktionen aus `secur32.dll` sind Weiterleitungen an `sspicli.dll`, und der Lader nahm im Attrappen-Block E2 eine
   `sspicli.dll` aus dem Programmordner (`0xC0000139`). `crypt32.dll` und `authz.dll` führen `sspicli.dll` nur unter ihren
   verzögerten Importen und kommen nicht auf die Liste. Teil (b) von `tests/statische_importe.rs` verlangt den Aufruf für diese
   drei Programme (Liste `PFLICHT_VERZOEGERT`) und prüft die Regel unter dem Namen des Programms in cargo.

## Nachtrag 12.12.2026: Stelle in Schritt 7b

Entscheid des Orchestrators, 12.12.2026: Ein Fehler des Ausgangs einer Cloud-Route in Schritt 7b nennt seine Stelle. Das dient
nur der Diagnose: Code 69, `lauf.einschluss_fehlt` und der Text vor dem Anhang bleiben. Der Anhang der Zeile auf stderr ist
` (schritt=7b.ausgang, stelle=<wort>)`. Das Wort ist eines von zehn festen Wörtern aus `[a-z_]`, in der Reihenfolge des Starts
(`AUSGANG_STELLEN` in `rust/crates/lauf/src/ablauf_win/modellweg.rs`):

| Wort | Stelle |
|---|---|
| `route` | Die Route des Starts ist keine Cloud-Route. |
| `ziele` | Ein Ziel in der Unterdomänenform, kein Ziel oder mehr als `ZIELE_MAX`. |
| `schein` | Der Schein des Laufs hat nicht die Form. |
| `ordner` | Der Ordner des Ausgangs lässt sich nicht neu anlegen. |
| `marke` | Die Marke des Ausgangs lässt sich nicht neu anlegen. |
| `zielliste` | `zielliste.json` lässt sich nicht neu anlegen. |
| `ca` | Die Wegwerf-CA entsteht nicht. |
| `ca_datei` | `ca.crt` lässt sich nicht neu anlegen. |
| `programm` | Das Programm des Ausgangs fehlt. |
| `bereit` | Keine Bereitzeile mit Port innerhalb der Frist. Dazu gehört auch ein Schlüssel, der sich nicht in die Standardeingabe schreiben lässt, weil der Start des Helfers das als fehlende Bereitzeile meldet. |

Der Anhang nennt keinen Pfad, keinen Schein und keinen Schlüssel. Trägt der Fehler schon eine Ursache, bleibt sie; die erste
Ursache ist die nächste am System. Herkunft: In der VM am 12.12.2026 endete ein Lauf der Person in 7b mit 69 ohne Stelle; die
zehn möglichen Ursachen ließen sich aus der Zeile nicht unterscheiden.

Ergänzung (Entscheid des Orchestrators, 12.12.2026): Endet der Ausgang vor seiner Bereitzeile von selbst, nennt die Zeile
seinen Exitcode nach der Stelle: ` (schritt=7b.ausgang, stelle=bereit, rc=<exitcode>)`. Der Exitcode steht als vorzeichenlose
Zahl von Windows (ein Absturz mit `0xC0000005` etwa als `rc=3221225477`). Der Schlüssel `rc` ist derselbe wie für den Exitcode
eines Hilfsprogramms in Schritt 6a (`lauf.paket_teil`); `code` bezeichnet in der Zeile schon den `lauf.*`-Code. Code 69,
`lauf.einschluss_fehlt` und der Text vor dem Anhang bleiben. Herkunft: In der VM lehnte der Ausgang in seinem Schritt 3 fail
closed ab (`schluessel.vorhanden` ohne eingerichteten Halter) und endete; `lauf` meldete nur 69 mit `stelle=bereit`.

1. **Wann ein Exitcode steht.** Endet die Standardausgabe vor einer Bereitzeile (oder bricht sie die Form einer Zeile), wartet
   der Start höchstens `ENDE_NACHFRIST` (1 s), nie über die Frist von 10 s hinaus, auf das Ende des Ausgangs. Ebenso nach
   einem Schlüssel, der sich nicht in die Standardeingabe schreiben lässt, weil das lesende Ende zu ist. Läuft die Frist ohne
   Bereitzeile ab, fragt der Start nur einmal, ob der Ausgang schon beendet ist. Hat er geendet, steht `rc=`; läuft er noch,
   bleibt die Zeile wie bisher (` (schritt=7b.ausgang, stelle=bereit)`), und der Job beendet ihn.
2. **Nur die Zahl.** Die Standardfehlerausgabe des Ausgangs bleibt verworfen. Der Ausgang gibt dort zwar feste Codes aus
   (`mw.halter_fehlt` und andere); sie zu lesen, bräuchte eine Pipe, die der Start die ganze Sitzung lang leeren müsste, sonst
   blockiert oder scheitert jede spätere Zeile des Ausgangs. Darum steht kein Wort und kein Text des Ausgangs in der Zeile,
   also kein Pfad und kein Geheimnis. Der Exitcode unterscheidet die Fälle des Schritts 3 grob (75 für einen fehlenden Dienst-
   oder Halterteil und eine Frist, 78 für eine Ablehnung, ein unechtes Gegenüber oder einen Fehler).
3. **Andere Helfer.** Der Suchprozess (7a) und der Modellweg einer lokalen Route (7b) behalten ihre Zeilen; ihr Ende vor der
   Bereitzeile bleibt dort „nicht bereit“ ohne Exitcode.
4. **Bau.** `Ausfall::Beendet(u32)`, `Ausfall::beim_ende`, `nachfrist` und `ENDE_NACHFRIST` in
   `rust/crates/lauf/src/ablauf_win/hilfe.rs` (rein); das Warten auf das Ende (`ende_abwarten`, `try_wait` alle 10 ms) in
   `rust/crates/lauf/src/sys/windows.rs`; die Zeile über `Fehler::an_stelle_mit_rc` in `rust/crates/lauf/src/fehler.rs`.
5. **Fälle** (Rust, Attrappe der reinen Schicht): `an_exit_that_ends_before_its_ready_line_names_its_exit_code` in
   `lauf/src/ablauf_win/modellweg/tests.rs` (Ende mit 75 und 78, Absturz, Frist ohne Ende, Schlüssel nicht schreibbar bei
   laufendem Ausgang), `a_helper_without_a_ready_line_gives_its_exit_code_only_when_it_has_ended` in
   `lauf/src/ablauf_win/hilfe/tests.rs`, der Fall „7b exit ended before its ready line“ in
   `every_fault_of_exit_69_names_its_step_and_no_path` (`lauf/src/ablauf_win/tests.rs`) und
   `the_annex_keeps_its_place_number_and_second_line` in `lauf/src/fehler.rs`. In der VM ist der Weg nicht gemessen (OPEN 38).

## Nachtrag 12.12.2026: Zertifikatsspeicher der Person (Schritt 6d)

Entscheid des Orchestrators, 12.12.2026. Grund (gemessen in der VM am 12.12.2026): `copilot` endete im AppContainer bei jeder
TLS-Verbindung mit Os-Fehler 2. Seine Kettenprüfung (die eigene Engine von `rustls-platform-verifier` unter Windows) durfte den
Zertifikatsspeicher der Person unter `HKCU\Software\Microsoft\SystemCertificates` nicht lesen (`0xC0000022`) und baute keine
Kette. Mit `KEY_READ` der AppContainer-SID nur auf den vorhandenen Unterschlüsseln (Elternschlüssel zu) baute `copilot` die
Ketten und erreichte den Ausgang; ohne nicht. Abgelehnt: ein Recht auf dem Elternschlüssel mit Vererbung (öffnet `My`) und die
Capability `sharedUserCertificates` (der Elternschlüssel gibt ihr `KR` mit `OICI`, also ebenso breit).

1. **Welche Schlüssel.** Schritt 6d setzt nach den Ordnern je AppContainer-SID einen erlaubenden Eintrag `KEY_READ`
   (`0x20019`) mit Vererbung auf Unterschlüssel (`CI`; `Certificates` und jeder Schlüssel darunter erben ihn) auf genau
   diese Unterschlüssel von `HKCU\Software\Microsoft\SystemCertificates` der Person: `CA`, `Root`, `AuthRoot`, `Disallowed`,
   `TrustedPeople`, `trust`, `SmartCardRoot`. Nur vorhandene; fehlt einer, wird er übersprungen und nicht angelegt. `My`,
   `Request`, `AddressBook`, der Elternschlüssel und jeder andere Unterschlüssel bleiben unverändert. Jeder vorhandene
   Schlüssel wird geöffnet, bevor sich der erste ändert. Ein Eintrag, der schon steht, wird nicht noch einmal geschrieben.
2. **Preisgabe.** Der Container liest nur die öffentlichen Zertifikate dieser Speicher (z. B. welche Firmen-CA installiert
   ist), keine privaten Schlüssel (die liegen nicht in diesen Schlüsseln); My, Request und AddressBook bleiben zu.
3. **Kopf der Liste (entschieden: Menge vergleichen, Formwechsel bekannt).** Gemessen: Die Unterschlüssel hatten vorher den
   Kopf `D:` (ohne `AI`) mit Einträgen ohne `ID`, gleich den vererbbaren des Elternschlüssels. Nach dem Setzen mit
   Weitergabe stehen dieselben SIDs und Rechte als geerbte Einträge (`OICIID`) unter `D:AI`, auch nach dem Entfernen. Die
   wirksamen Rechte sind gleich. Der Code schreibt die alte Form nicht zurück. Dafür bräuchte er ein Schreiben ohne Weitergabe
   auf dem Schlüssel und auf jedem Schlüssel darunter (jedes Zertifikat ist ein Schlüssel); das Herausnehmen des Eintrags aus
   den Schlüsseln darunter braucht aber das Schreiben mit Weitergabe, und das hinterlässt immer die neue Form. Darum vergleicht
   die Prüfung nach jedem Schreiben die Menge der Einträge aller anderen SIDs, je als Bytes mit gelöschtem `ID` (SID, Maske,
   Vererbungsflags ohne `ID`, Typ), vorher gegen nachher, und das P-Bit. Das P-Bit darf sich nie ändern; `AI` wird nicht
   verglichen.
4. **Prüfung nach dem Setzen.** Der Eintrag der SID steht auf dem Schlüssel, Menge und P-Bit sind die alten, und jeder
   Schlüssel darunter, der Einträge erbt, trägt einen geerbten erlaubenden Eintrag der SID mit mindestens `KEY_READ`. Ein
   geschützter Schlüssel darunter erbt nichts und wird nicht beurteilt.
5. **Rückbau mit dem Profil.** Wie bei den Ordnerfreigaben: `einschluss-loeschen` nimmt in der Ordnerform mit den Freigaben
   der Ordner (`winsys::freigaben_entfernen`) auch jeden eigenen Eintrag der SID auf diesen Schlüsseln heraus, in der Form
   `--schluessel` nur diese (`winsys::zertifikatspeicher_entfernen`). Die Speicher brauchen den Containerordner nicht; der
   Rückfall bei 0x80070002 (Nachtrag „Freigaben ohne Profil“) betrifft sie nicht, und sie werden auch bearbeitet, wenn die
   Ordner scheitern (der erste Fehler ist das Ergebnis). Rückbau-Prüfung: Nach dem Entfernen steht kein Eintrag der SID mehr
   auf diesen Schlüsseln und ihren Unterschlüsseln, weder eigen noch geerbt, auch nicht auf einem geschützten; Menge und P-Bit
   des Schlüssels sind die alten. Sonst endet das Programm mit 70 (`stelle=freigaben`); ein zweiter Aufruf versucht es erneut.
6. **Fehlerweg.** Scheitert das Setzen, endet 6d fail closed mit 69 und Schritt `6d.freigabe` (wie heute), mit
   `os=<Fehlernummer>` bei einem Fehler des Systems. Kein stiller Rückfall. Mehr als 4096 Schlüssel oder 16 Ebenen unter einem
   Speicher sind ebenfalls ein Fehler (`winsys::Fehler::ZuLang`, ohne `os=`).
7. **Bau.** Die Entscheidungen fallen in `winsys/src/zertspeicher.rs` (rein, ohne `unsafe`, mit Attrappe des Systems getestet);
   `winsys/src/sys/windows.rs` öffnet die Schlüssel (`RegOpenKeyExW` unter `HKEY_CURRENT_USER`, nie `RegCreateKeyExW`), liest und
   schreibt die Listen (`GetSecurityInfo`, `SetSecurityInfo` mit `SE_REGISTRY_KEY`) und geht die Schlüssel darunter durch
   (`RegEnumKeyExW`).
8. **Fälle** (Rust, `winsys/src/zertspeicher.rs`): `nur_die_sieben_speicher`, `setzen_nur_vorhandene_speicher` (fehlender
   Speicher übersprungen und nicht angelegt; Elternschlüssel, `My`, `Request`, `AddressBook` weder geöffnet noch geschrieben;
   zweites Setzen schreibt nichts), `entfernen_laesst_keinen_eintrag`, `entfernen_nimmt_jeden_eigenen_eintrag_der_sid`,
   `gegenprobe_rest_darunter`, `gegenprobe_eintrag_bleibt`, `gegenprobe_ohne_weitergabe`, `schutz_bleibt`, `kopf_und_menge`,
   `schluessel_darunter`, `fehler_enden_sofort`; `lauf/src/loeschen_win/tests.rs`: `schluessel_form_ohne_ordnerfreigaben`,
   `schluessel_form_speicher_scheitert`.

## Nachtrag 12.12.2026: Panik und Reihenfolge des Rückbaus (`einschluss-loeschen`)

Herkunft: Entscheid des Orchestrators, 12.12.2026. Befund der VM: `einschluss-loeschen --schluessel` endete als Person nach dem
Rückbau der Speicher mit Exit 101, dem Code einer Panik der Laufzeit; der Paniktext ist nicht festgehalten, die Datei der
Umleitung entstand nicht.

1. **Grundsatz.** Ein Löschwerkzeug endet nie mit einer Panik. Das Programm fängt jede Panik des Rückbaus ab
   (`lauf::loeschen_win::loeschen_gefangen`, `catch_unwind` um den ganzen Ablauf) und endet dann mit 70 `loeschen.intern` und
   der Zeile `loeschen.intern: interner Fehler (stelle=panik)`. Vorher schreibt der Panik-Hook des Programms eine Zeile
   `loeschen.panik: ort=<Datei>:<Zeile>` nach stderr: nur der letzte Teil der Quelldatei und die Zeile, ohne den Text der
   Panik (er kann Daten tragen) und ohne Ordner (bei einer Bibliothek aus der Registry die Ordner der Baumaschine).
2. **Kein Verdecken.** Jeder bekannte Fehler behält seine Stelle; `panik` steht nur für eine Lage, die keine andere Stelle
   nennt, und bleibt als eigenes Wort und als Zeile mit dem Ort sichtbar. Exit 0 entsteht nie aus einer Panik. Das Abfangen
   setzt das Abwickeln des Release-Profils voraus (`rust/Cargo.toml`, `[profile.release]` ohne `panic = "abort"`).
3. **Reihenfolge und Rest.** Nach `{"ok":true}` kommen zuerst die Freigaben (Ordnerform: Arbeitsordner, dann die Speicher in
   einem Aufruf, die Speicher auch wenn die Ordner scheitern; Form `--schluessel`: nur die Speicher), dann die Fensterfreigabe,
   zuletzt das Profil. Ein Fehler oder eine Panik im Speicherteil endet vor Fensterfreigabe und Profil. Einen Ordnerteil gibt es
   in der Form `--schluessel` nicht; in der Ordnerform ist der Ordnerteil dann schon bearbeitet. Das Profil und damit die SID
   bleiben stehen, also bildet ein zweiter Aufruf denselben Container und räumt den Rest. Jedes Entfernen zählt einen fehlenden
   Eintrag als Erfolg; der Rückbau auf einem schon sauberen Speicher und ohne jeden der Speicher schreibt nichts und endet mit 0.
4. **Ursache.** Im Weg `--schluessel` (Programm, `loeschen_win`, `winsys` mit Speichern, Fensterfreigabe, Profil, Steuer-Pipe,
   Lesen der Beschreibungen und Listen) fand die Durchsicht keine erreichbare Panikstelle: Jeder Index und jedes Slice ist
   vorher geprüft, `unwrap` und `expect` gibt es dort nicht. Offen (OPEN 36).
5. **Fälle** (Rust): `lauf/src/loeschen_win/tests.rs`: `panik_ist_70_und_der_rest_bleibt` (beide Formen; ohne den Gürtel endet
   die Attrappe mit der Panik), `gefangen_ohne_panik_wie_loeschen`, `panik_zeile_nur_datei_und_zeile`, `zeile_nennt_die_stelle`
   (mit `panik`); `winsys/src/zertspeicher.rs`: `entfernen_ohne_speicher_und_auf_sauberem_speicher` (ohne Speicher, sauberer
   Speicher mit geschütztem Schlüssel darunter, je zweimal, nichts geschrieben), `entfernen_laesst_keinen_eintrag` (zweites
   Entfernen schreibt nichts).

## Nachtrag 12.12.2026: Elternordner einer Projektwurzel

Entscheid des Orchestrators, 12.12.2026. Grund (gemessen in der VM am 12.12.2026): Die Elternordner einer Projektwurzel außerhalb der
Profile gehören dem Admin. Die Person darf dort den Eintrag `(RA,S)` der Capability nicht schreiben; solange auf `C:\g3` und
`C:\g3\proj` nur `(RA)` stand, endete Schritt 6d mit 69 und `os=5`. Mit `(RA,S)` auf beiden lief 6d durch.

1. **Wer.** Der Admin-Schritt `wb laufordner anlegen` (Paketvertrag, Abschnitt „Laufordner einer Person“, Schritt 7) schreibt für jede
   Projektwurzel auf jeden ihrer Elternordner den Eintrag `(RA,S)` der Capability ohne Vererbung. Ausgenommen sind `C:\` und
   `C:\Users` (der Installer) sowie das Profil der Person mit allem darin („Lauf starten“ als Person). Die Wurzel selbst gehört nicht
   dazu. Ein Ordner, den zwei Wurzeln teilen, kommt einmal vor.
2. **Wie.** Nur wenn der Eintrag fehlt. Ein fremder Eintrag wird nie entfernt; nur ein alter RX-Eintrag der Capability fällt weg, wie
   beim Installer. Jede Liste wird zurückgelesen. Alle Ordner werden vor der ersten Änderung mit `WRITE_DAC` geöffnet; fehlt das
   Recht auf einem, ändert der Schritt nichts.
3. **Meldung.** Je Ordner eine Zeile auf stdout: `wb.elternordner_gesetzt: <pfad>` oder `wb.elternordner_bestand: <pfad>`. Fehlt das
   Recht, endet der Befehl mit `wb.eltern_gesperrt` (69); fehlt ein Ordner oder ist er umgelenkt, mit `wb.eltern_ordner` (69).
4. **Lauf starten.** Schritt 6d schreibt diese Ordner nicht. Fehlt der Eintrag, weil kein Admin-Schritt lief oder die Wurzel später
   entstand, endet 6d mit 69 und nichts ist geändert (fail closed, Fall `aufruf-rechte-elternordner-gesperrt`). Seit 15.12.2026
   (Entscheid des Orchestrators) nennt 6d diesen Fall mit eigenem Wort: Steht auf einem Elternordner außerhalb des Ordners der Profile
   (`ProfilesDirectory`) der Eintrag `(RA,S)` der Capability nicht und verweigert das System das Öffnen mit `WRITE_DAC` mit
   `ERROR_ACCESS_DENIED`, endet 6d mit 69, `lauf.eltern_ohne_eintrag`, Grund `Elternordner einer Projektwurzel ohne Eintrag`, und der
   zweiten Zeile `lauf.eltern_hinweis: Admin: wb laufordner anlegen erneut` (`winsys::Fehler::ElternOhneEintrag`). Das Öffnen mit
   `WRITE_DAC` liegt wie bisher vor der ersten Änderung; es gibt keinen neuen Schreibweg. Jeder andere Fehler bleibt, wie er war,
   auch ein verweigertes Öffnen im Ordner der Profile (69, `lauf.einschluss_fehlt` mit `os=`). Fälle: `winsys`
   `freigabe/ohne_eintrag.rs`, `lauf` `ablauf_win/faelle/eltern.rs` und `fehler/tests_eltern.rs`. alt: „Schritt 6d bleibt, wie er ist:
   Er schreibt diese Ordner nicht. Fehlt der Eintrag, weil kein Admin-Schritt lief oder die Wurzel später entstand, endet 6d mit 69
   (fail closed, Fall `aufruf-rechte-elternordner-gesperrt`).“
5. **Fälle.** `winsys` `freigabe.rs` (`wurzel_eltern_ohne_installer_und_profil`: Auswahl der Ordner, zwei Wurzeln, andere Schreibweise,
   Wurzel im Profil, anderes Laufwerk, Profil mit gleichem Anfang, Form) und `werkbank-pruefen` `an earlier branch.rs` (Reihenfolge nach den
   Dateien, eine Zeile je Ordner, jeder Code, 73 nur ohne neuen Eintrag) sowie `wb.rs` (Zuordnung der Fehler). In der VM gemessen am
   13.12.2026 (OPEN 33). alt: „In der VM nicht gemessen.“

## Nachtrag 13.12.2026: Ordnerschlüssel an den Starter (Schritt 8)

Entscheid des Orchestrators, 13.12.2026, nach einem Befund in der VM: Ein Lauf mit `opencode` auf einer lokalen Route kam durch 7b
und bis zum Aufruf des Starters in Schritt 8. Der Starter endete mit Exit 64 und der Zeile `wb-dienst: Starter: Aufruf`, und „Lauf
starten“ meldete den Sitzungsordner als stehen geblieben (gemessen am 13.12.2026). Ursache: Das Feld `<ordner>` der Form `geerbt`
(Vertrag `dienst`, Abschnitt 21a Punkt 5, Nachtrag 30.11.2026, Punkt 2) trug den Pfad des Arbeitsordners. Der Vertrag und der Starter
verlangen dort 64 kleine Hexzeichen; der Starter schickt den Wert als `ordner` in `lauf_start`.

1. **Wert.** `<ordner>` ist der Ordnerschlüssel aus Schritt 6b, derselbe, mit dem 6c und 6d das Projekt anlegen
   (`winsys::ordner_schluessel_von`, 64 kleine Hexzeichen). Der Pfad des Arbeitsordners geht nie in dieses Feld.
2. **Fälle.** `rust/crates/lauf/src/ablauf_win/tests.rs`: `the_starter_gets_the_folder_key_of_6b_and_not_the_path` prüft die Form
   der Felder wie der Starter; die Läufe mit `opencode` und `copilot` erwarten den Schlüssel an dieser Stelle. Gegenprobe: mit dem
   Pfad sind diese Fälle rot.
3. **Stand.** Gebaut am 13.12.2026; in der VM nicht gemessen. Bis 13.12.2026 kam kein Lauf unter Windows bis zum Starter: `copilot`
   endete in 7b am Ausgang.

## Nachtrag 15.12.2026: Eigener Git-Ordner des Agenten

Entscheid des Orchestrators, 15.12.2026: Der Weg aus Vertrag `start`, Abschnitt „Eigener Git-Ordner des Agenten“, gilt auch unter Windows. Dieser
Nachtrag nennt nur die Unterschiede. Er ersetzt den Nachtrag vom 14.12.2026 „Git-Ordner eines verknüpften Worktrees“; dessen Text steht am
Ende als `alt:`. „Gemessen“ heißt hier: in der Wegwerf-VM am 15.12.2026 mit git 2.56.1.windows.1 unter Windows 10.0.26300 und einem nachgestellten
Einschluss, nicht am gebauten Produkt.
Unter Linux ist der Klon seit dem 15.12.2026 gebaut; die Startdatei nennt Repo, Name und Grundzweig auf beiden Systemen im Feld `git` (Vertrag `start`,
Abschnitt „Feld `git`“).

**Stand des Baus (15.12.2026).** Die Punkte 1 bis 8, 10 und 12 sind gebaut, aber nicht am Produkt gemessen. Darum bleibt der Weg gesperrt:

- **Absage.** Enthält die eigene Konfiguration `lauf.json` den Schlüssel `ausfuhrtor`, in jeder Form, die der Leser annimmt, endet „Lauf starten“ unter
  Windows mit 69 `lauf.ausfuhrtor_windows` (`Ausfuhrtor unter Windows noch nicht gebaut`, keine zweite Zeile). Das geschieht gleich nach dem Lesen der eigenen
  Konfiguration in Schritt 3, vor dem Lesen der Einstellungen, vor Schritt 4 und damit vor jedem Prozess des Harness, jedem AppContainer-Profil, jedem Recht
  und jedem Ordner; dies ist der einzige Einstieg unter Windows, denn Fortsetzen und zweiter Start laufen durch denselben Schritt 3. Der Aufruf
  `holen --buendel` endet ebenso. Ohne den Schlüssel ändert sich nichts.
- **Schalter.** Die Absage hebt nur die Konstante `GEMESSEN` in `crates/lauf/src/ablauf_win/git.rs` auf. Keine Konfiguration, keine Variable und kein Argument
  tut das. Sie wird `true`, wenn der Fall `win-g-ablauf` am gebauten Produkt in der VM grün ist und mit ihm jeder andere Fall der Fallliste unten, je mit
  Gegenprobe. „Nicht gemessen“ zählt als rot. Ausgenommen ist nur `win-g-ansicht`, weil die Ansichten auf keinem System gebaut sind. Der Prüfbau (Merkmal
  `pruefbau`, nie im ausgelieferten Bau) geht den Weg schon vorher, weil die VM ihn nur so messen kann.
- **Ort.** Nach den Freigaben von 6d prüft und klont „Lauf starten“, dann setzt es für einen geteilten Klon den Eintrag auf `<git>\objects`, wie Linux
  bindet: Die Form im Agenteneintrag entscheidet, nicht die Zustimmung von heute (Vertrag `start`, Punkt 1 „Zustimmung und Form“, 16.12.2026). alt: „Ohne
  die Zustimmung `erlaubt` nimmt es einen früheren Eintrag zurück; das Repo des Agenten besteht dann die Prüfung vor dem Harness nicht (69
  `lauf.git_agent_kaputt`).“ Geholt wird nach dem Ende des
  Starters, solange die Helfer noch laufen, und nur, wenn kein Prozess des Laufs mehr leben kann. Sonst steht eine Zeile `lauf.git_hinweis`, und der nächste
  Start holt nach.
- **Kurzer Einschluss.** Im Container gibt es keine Shell für die zwei Skripte von Linux. „Lauf starten“ startet jeden git-Aufruf daraus einzeln über den
  Starter, mit demselben AppContainer, denselben Ports und einem eigenen Sitzungsnamen (`crates/lauf/src/git_kurz.rs`). Bedeutung und Exitcodes sind gleich.
- **git des Hosts.** Nur `Git\cmd\git.exe` im Programmordner des Systems. Jeder Aufruf setzt `GIT_CONFIG_NOSYSTEM=1` und
  `GIT_CONFIG_GLOBAL=<Produktordner>\leer.gitconfig` (Entscheid des Orchestrators, 16.12.2026): eine leere, nur lesbare Datei, die der Installer
  liefert; nicht `NUL` und nicht `/dev/null`, solange das niemand gemessen hat. Den Produktordner nimmt der Host wie für jedes Programm des Produkts
  aus dem Trampolin (`uebergabe::produktordner`). Vor jedem Aufruf prüft er die Datei: kein Umlenkpunkt, am offenen Griff eine reguläre Datei mit
  0 Byte, Besitzer SYSTEM oder die Administratoren, und nur diese dürfen schreiben (`winsys::gitordner::nur_verwaltung_schreibt`). Ob die
  Liste der Datei selbst geschützt ist, fragt die Prüfung nicht: Die Datei erbt die geschützte Liste des Produktordners (Nachtrag 11.12.2026).
  Sonst startet git nicht; „Lauf starten“ und `holen --buendel` enden mit 69 `lauf.git_aufbau grund=leere_konfig`. Braucht ein Aufruf Werte der
  Person, liest er sie in einem eigenen Aufruf ausdrücklich mit ihrer Konfiguration: das ist nur `einstellungen_lesen`
  (`crates/lauf/src/git_person.rs`), für Identität und Zeilenende, mit `--git-dir` auf den Git-Ordner der Person, nie auf ein Repo des
  Agenten. Fälle: `the_empty_configuration_of_the_product_is_kept_by_the_administrators` und
  `the_global_configuration_of_the_person_stays_unread` (`crates/lauf/src/sys/windows/git/tests.rs`, nur unter Windows). alt: „`GIT_CONFIG_GLOBAL`
  zeigt auf die leere Datei `leer.gitconfig` neben den Agenteneinträgen.“
- **Hookpfad des Hosts (16.12.2026).** Jeder git-Aufruf des Hosts nennt `core.hooksPath=<git.exe>\keine-hooks`, mit `<git.exe>` aus
  `git_programm` (Entscheid des Orchestrators, 16.12.2026, nach der Messung mit Git für Windows 2.56.1). Grund, gemessen: Eine Hookdatei im
  Hookpfad läuft trotz `hook.<event>.enabled=false`. In einen Ordner der Person kann jeder Prozess der Person schreiben; unter einer Datei kann
  kein Ordner entstehen. `/dev/null` ist unter Windows unsicher: `C:\dev\null\reference-transaction` wurde gefunden. Vor jedem Aufruf prüft der
  Host wie der Ausfuhrtor seinen Hookpfad: `<git.exe>` ist eine reguläre Datei und kein Umlenkpunkt, und darunter steht nichts (nur „nicht
  gefunden“ und „kein Ordner“ zählen als nichts). Sonst startet git nicht; „Lauf starten“ und `holen --buendel` enden mit 69
  `lauf.git_aufbau grund=git_programm`. Unter Linux bleibt `/dev/null`. Fälle: `the_hook_path_of_the_host_lies_below_the_program_of_git`,
  `a_hook_in_the_old_hook_folder_runs_and_none_below_git` (`crates/lauf/src/sys/windows/git/tests.rs`, nur unter Windows) und am Produkt
  `win-g-hookpfad`. alt: „Darum nennt jeder git-Aufruf des Hosts statt `core.hooksPath=/dev/null` den leeren Ordner
  `<zustand>\agenten\keine-hooks`, neben `leer.gitconfig`. „Lauf starten“ und `holen --buendel` legen ihn vor dem ersten git-Aufruf an und
  prüfen ihn wie diese Datei: ein Ordner der Person mit geschützter Liste nur für Person und SYSTEM, nicht umgelenkt, und leer. Liegt darin
  etwas, ist das 69 `lauf.git_aufbau grund=eintrag`.“ Der Ordner der Person entfällt; nichts sonst brauchte ihn. Der Ausfuhrtor selbst setzt in
  seinen eigenen git-Aufrufen weiter `core.hooksPath=/dev/null` (`crates/exporttor/src/hook.rs`); das gehört nicht zu diesem Bau (OPEN).
- **Keine Suche nach einem Repo (16.12.2026).** Jeder git-Aufruf des Hosts nennt seinen Git-Ordner mit `--git-dir`, auch das Lesen einer einzelnen
  Konfigurationsdatei, die Prüfung eines Wahrheitswerts und `init` der Quarantäne. Allein der Klon nennt Quelle und Ziel als Argumente. Dazu setzt jeder
  Aufruf `GIT_CEILING_DIRECTORIES` auf den Wurzelordner des Laufwerks des Windows-Ordners (`C:\`). Grund: Der Aufruf startet in `C:\Windows`; ohne
  beides sucht git von dort aufwärts, und `C:\.git` kann jedes Konto anlegen. Unter Linux startet git in `/` und die Variable fehlt. Fälle:
  `a_git_call_of_the_host_looks_for_no_repository_at_the_drive_root` (`crates/lauf/src/sys/windows/git/tests.rs`, nur unter Windows) und am Produkt
  `win-g-repo-suche`.
- **Strenger als Punkt 12.** Auch der Ordner `<git>` selbst darf nur für Person, SYSTEM und Administratoren schreibbar sein, nicht nur seine `config`. Grund: Wer im
  Ordner anlegen darf, ersetzt die Datei.
- **Löschen.** `einschluss-loeschen <arbeitsordner>` nimmt den Eintrag zurück. Ein Fehler dabei ist 70 `stelle=freigaben`.
- **Start ohne Weg G (16.12.2026).** Fehlt bei einem Start der Schlüssel `ausfuhrtor` oder das Feld `git` (und liegt kein `.git` im Arbeitsordner oder
  darüber), nimmt „Lauf starten“ nach den Freigaben von 6d den Eintrag auf `<git>\objects` zurück, den der Agenteneintrag dieses Arbeitsordners nennt.
  Ohne Agenteneintrag und bei einer vollen Kopie gibt es nichts zurückzunehmen. Jeder Zweifel lehnt ab: Ein Agenteneintrag, der sich nicht lesen
  lässt oder eine andere Form hat, und jeder Fehler beim Zurücknehmen sind 69 `lauf.einschluss_fehlt` (`stelle=freigaben`). Der Agenteneintrag
  bleibt; ein späterer Start mit Weg G setzt den Eintrag neu. Das Lebensende des Agenten ist `einschluss-loeschen` (Punkt „Löschen“). Grund: Alle
  Läufe eines Projekts tragen dieselbe Container-SID; ohne die Rücknahme läse ein späterer Lauf ohne Weg G weiter alle Objekte der Person. Nur
  ein Bau, der den Weg geht (`GEMESSEN` oder Prüfbau), nimmt zurück; der ausgelieferte Bau hat nie einen Eintrag gesetzt. Fall `win-g-ohne-weg`.
- **Name schon vergeben (16.12.2026).** Die Prüfung `lauf.git_name_belegt` (Vertrag `start`, Punkt 1 „Name“, Zeile 15a) liegt im gemeinsamen Ablauf und gilt
  hier an derselben Stelle: nach `teilweise`, vor Anker, Klon und dem Eintrag auf `<git>\objects`.
- **Bündel am Endpfad (16.12.2026).** Der Host öffnet `<ausgabe>\<name>.bundle` ohne Reparse-Punkt im letzten Glied und prüft danach am Griff, dass sein
  Endpfad (`GetFinalPathNameByHandle`) genau dieser Pfad ist. Grund: `ausgabe` darf der Container schreiben; wird der Ordner nach seiner Prüfung zur
  Junction, führt der Pfad woanders hin. Ein anderer Endpfad ist `lauf.git_buendel grund=pfad`; das Holen lehnt dann ab, und bei der Person ändert sich nichts.
  Der Bau nimmt die Prüfung am Griff, weil `NtCreateFile` mit `RootDirectory` (Öffnen relativ zum geprüften Griff von `ausgabe`) neues `unsafe`
  bräuchte, das der Workspace verbietet (Entscheid des Orchestrators, 16.12.2026: Prüfung am Griff als zweiter Weg; was sich nicht prüfen lässt,
  wird abgelehnt). Fälle: `a_bundle_behind_a_junction_is_refused_at_the_handle` (Attrappe) und `a_folder_that_became_a_junction_after_its_check_is_refused`
  (nur unter Windows, mit `mklink /J`) in `crates/winsys/src/gitordner.rs`; am Produkt `win-g-ausgabe-junction`.

Nicht gebaut ist Punkt 9 (Ansichten). Punkt 11 ist eine Voraussetzung des Systems. Offene Punkte: OPEN 43 und 44.

alt (Stand vor dem Bau, ersetzt am 15.12.2026; zwei Fassungen desselben Absatzes, die zweite ohne den Satz zu Linux und mit „Gebaut ist nur die Absage:“ statt „Unter Windows ist nur die Absage gebaut:“): „**Stand des Baus (15.12.2026).** Unter Linux ist der Klon seit dem 15.12.2026 gebaut; die Startdatei nennt Repo, Name und Grundzweig auf beiden
Systemen im Feld `git` (Vertrag `start`, Abschnitt „Feld `git`“). Unter Windows ist nur die Absage gebaut: Enthält die eigene Konfiguration `lauf.json` den Schlüssel `ausfuhrtor`, in jeder Form, die der
Leser annimmt, endet „Lauf starten“ unter Windows mit 69 `lauf.ausfuhrtor_windows` (`Ausfuhrtor unter Windows noch nicht gebaut`, keine zweite Zeile). Das
geschieht gleich nach dem Lesen der eigenen Konfiguration in Schritt 3, vor dem Lesen der Einstellungen, vor Schritt 4 und damit vor jedem Prozess des Harness,
jedem AppContainer-Profil, jedem Recht und jedem Ordner; dies ist der einzige Einstieg unter Windows, denn Fortsetzen und zweiter Start laufen durch denselben
Schritt 3. Ohne den Schlüssel ändert sich nichts. Die Punkte 1 bis 12 sind nicht gebaut. Die Absage hebt erst der Bau von Weg G unter Windows mit grüner VM
auf. Bis dahin startet ein Projekt mit Ausfuhrtor unter Windows nicht (fail closed; OPEN 43). alt: „Gebaut ist davon nichts; bis dahin startet ein Projekt mit
Ausfuhrtor unter Windows nicht (fail closed; OPEN 43).“ (ohne die Absage lief ein solches Projekt unter Windows an, als hätte es keinen Ausfuhrtor: kein Tor, kein Hinweis)“ (Ende alt)

1. **Rechte.** Die SID des Containers bekommt RX mit Vererbung `(OI)(CI)(RX)` nur auf `<git>\objects`. Auf `<git>` selbst und alles andere darin
   bekommt sie keinen Eintrag. `<agent>` trägt wie jeder Arbeitsordner Modify.
   - Gemessen: Der Container liest die Objekte der Person ohne ein Recht auf `<git>`.
   - Gemessen: Zehn Versuche sind verweigert: `config`, `HEAD`, `commondir`, `hooks`, `objects\info\alternates` und `refs\heads\main` schreiben oder
     anlegen, eine neue Datei in `objects`, ein Objekt ändern, ein Objekt löschen und `objects` umbenennen. Lesen von `<git>\config` ist ebenfalls
     verweigert. Mit Vollzugriff gelang jeder Versuch.
   - Schritt 6d setzt den Eintrag auf `<git>\objects` für einen geteilten Klon. Den legt nur der erste Start mit `werkbank.agentenrefs = erlaubt` an; ein
     späteres `ohne-anker` nimmt ihn nicht zurück (Vertrag `start`, Punkt 1 „Zustimmung und Form“). `einschluss-loeschen` und ein Start ohne Weg G nehmen
     ihn zurück. alt: „Schritt 6d setzt den Eintrag auf `<git>\objects` nur mit der Zustimmung `werkbank.agentenrefs = erlaubt`, nie bei `ohne-anker`;
     `einschluss-loeschen` nimmt ihn zurück (Vorschlag).“
   - Fall `win-g-zustimmung-form`: erster Start mit `erlaubt`, dann `ohne-anker` und Anker gelöscht, zweiter Start. Erwartung: der Start läuft, der Eintrag
     besteht (`icacls`), `log` und `fsck` im Container rc 0; ein neuer Agent mit `ohne-anker` bekommt keinen Eintrag. Gegenprobe: mit der alten Regel endet
     der zweite Start mit 69 `lauf.git_agent_kaputt`.
2. **Aufbau und Anker.** Wie unter Linux. Gemessen nach dem Löschen des Grundzweigs und `gc --prune=now` der Person: ohne Anker ist das Repo des
   Agenten kaputt, mit Anker und mit voller Kopie bleibt es ganz. Die gemessene volle Kopie nahm `--no-hardlinks`, nicht `--no-local`.
3. **Normaler Ablauf.** Gemessen im Container mit Erfolg und ohne liegen gebliebene Sperren: `commit`, `commit --amend`, Zweige und Tags anlegen und
   löschen, `branch -m`, `branch --set-upstream-to`, `config`, `remote add`, `worktree add`, `stash`, `gc`, `repack` und `pack-refs`.
   `fsck --connectivity-only` endete nach dem Klon und nach dem Ablauf mit rc 0. Nicht gemessen: `rebase`, `merge` mit Konflikt, `merge --abort`,
   `cherry-pick` und `commit --amend` nach einem `cherry-pick` (OPEN 40).
4. **Hooks nur als `.exe`.** Im Hookordner liegen `pre-commit.exe` und `pre-push.exe`, keine Datei gleichen Namens ohne Endung.
   - Gemessen: Die `.exe` läuft im Container, ein Shell-Skript nicht. Liegen beide da, nimmt git das Skript.
   - Gemessen: Der Container kann in dem Hookordner mit den Rechten des Tors keine Datei anlegen.
   - Im Container lief der Hook der Sitzung, bei der Person in ihrem Repo ihr eigener (gemessen).
5. **Kein Push aus dem Container.** Der Agent pusht unter Windows nicht aus dem Container. Er hat dort weder Zugangsdaten noch `ssh` im `PATH`. Es pusht
   nur die Person aus ihrem eigenen Repo.
6. **Bündel und Prüfung der Datei.** Ablauf wie unter Linux.
   - Gemessen: Das Bündel schreibt der Container in 106 ms mit Start, in einem sehr kleinen Repo.
   - Gemessen: Der Container kann am Ort des Bündels keinen symbolischen Verweis, keine Junction auf das Repo der Person und keinen harten Verweis auf
     eine Datei der Person anlegen. Einen harten Verweis auf seine eigene Datei kann er anlegen; die Prüfung „genau 1“ lehnt sie dann ab.
   - „Normale Datei“ heißt: kein Ordner und kein Reparse-Punkt irgendeiner Art. Die Zahl der Verweise liest der Host am offenen Griff.
   - Alle Prozesse eines Projekts tragen dieselbe SID. Ein Recht auf `<ausgabe>` gilt also auch für einen noch laufenden Harness. Der Host öffnet die
     Datei darum ohne Freigabe für Schreiben und Löschen, prüft am Griff und kopiert (hergeleitet, Vorschlag).
7. **Holen.** Gemessen ohne Quarantäne: Ein abgeschnittenes und ein verfälschtes Bündel bestehen `bundle verify` mit rc 0 und scheitern erst am `fetch`
   (rc 1, kein neuer Ref). Danach lagen `tmp_pack_*` mit 239 und 0 Byte in `<git>\objects\pack`. Das gute Bündel kam nach
   `refs/agenten/<name>/zweige/*`, ohne dass ein gepflanztes Programm lief, und der Anker blieb gleich. Mit zerstörter `config` des Agenten scheiterte
   der direkte `fetch` mit rc 128. Der Weg über die Quarantäne gilt auch hier; unter Windows ist er nicht gemessen (OPEN 41).
8. **Löschen der Quarantäne.** git legt Packdateien unter Windows schreibgeschützt an. Der Host nimmt darum vor dem Löschen den Schreibschutz
   der Packdateien der Quarantäne weg, ohne Reparse-Punkten zu folgen; ohne diesen Schritt gelingt das Löschen nicht (gemessen nötig). Das gilt
   nach Erfolg und nach einem Fehler. Bleibt ein Rest, ist das eine Warnung, und der nächste Start räumt ihn.
9. **Ansichten.** Wie unter Linux mit einem Schatten. `GIT_CONFIG_GLOBAL` zeigt auf `<Produktordner>\leer.gitconfig` statt auf `/dev/null`
   (Entscheid des Orchestrators, 16.12.2026; alt: „auf eine leere Datei des Hosts … (Vorschlag)“). Ein
   Schatten über die Objekte des Agenten ist hier besonders gefährlich: `alternates` des Agenten kann einen Netzpfad nennen, und Windows meldete sich
   dort mit dem Konto der Person an (hergeleitet).
10. **Umgebung.** Dieselben acht Variablen wie unter Linux, auch `GIT_ALLOW_PROTOCOL=https:ssh` (Vertrag `start`, Punkt 4; alt: „sieben“). Die Liste „Umgebung des Agenten“ nimmt sie nur mit dem Schlüssel
    `ausfuhrtor` auf. Mit genau diesen Werten im Container nicht gemessen.
11. **Voraussetzungen.** git startet im Container nur mit der Freigabe von Fensterstation und Desktop und mit dem Recht der Capability auf
    `\\.\MountPointManager` (gemessen; siehe OPEN 14).
12. **Prüfungen und Fehler.** Es gelten dieselben Prüfungen und Codes 69 wie in Schritt 6g unter Linux, auch für Untermodule, innere Repos und eine
    Harness-Wurzel in `<git>\objects` oder `<agent>`, und dieselben Zeilen mit dem
    Grund (`lauf.git_<x> grund=<y>`). Das Zeilenende liest „Lauf starten“ mit der Konfiguration des Systems, weil Git für Windows
    `core.autocrlf` dort setzt. „Gruppe und andere dürfen nicht schreiben“ heißt hier: Die DACL von `<git>\config` gibt nur der
    Person, SYSTEM und Administratoren ein Schreibrecht. „Gehört der eigenen uid“ heißt hier: Besitzer von `<git>\config` ist die
    Person, SYSTEM oder die Gruppe der Administratoren (Regel, Entscheid des Orchestrators, 16.12.2026). Grund: Beide Konten entsprechen
    root, und ein Repo, das ein Administrator angelegt hat, gehört unter Windows oft der Gruppe der Administratoren. Jeder Fehler beim
    Setzen des Rechts auf `<git>\objects` ist 69 `lauf.einschluss_fehlt`. alt: „Die DACL von `<git>\config` gibt nur der Person,
    SYSTEM und Administratoren ein Schreibrecht (Vorschlag).“

**Fallliste.** Die Begriffe und die übrigen Fälle stehen im Vertrag `start`, Abschnitt „Eigener Git-Ordner des Agenten“.

| Name | Aufbau | Erwartung | Gegenprobe |
|---|---|---|---|
| `win-g-rechte` | die zehn Versuche und das Lesen von `config` aus Punkt 1 | alle verweigert; Objekte lesbar | Zwilling mit Vollzugriff: alle gelingen |
| `win-g-ablauf` | Befehle aus Punkt 3, dazu die vier offenen mit sauberem Index | Wirkung je Befehl da, keine Sperre | unsauberer Index: „nicht gemessen“, nie bestanden |
| `win-g-hook-exe` | nur `.exe`; dann `.exe` und Skript | `.exe` läuft; der Container kann das Skript nicht anlegen | Hookordner mit Anlegerecht: das Skript entsteht |
| `win-g-buendel-verweise` | symbolischer Verweis, Junction, harter Verweis auf eigene Datei | Anlegen verweigert oder `lauf.git_buendel` mit `art` oder `verweise` | normale Datei kommt an |
| `win-g-hookpfad` | als anderes Standardkonto `C:\dev\null\reference-transaction` und `C:\dev\null\post-checkout` als `.exe` anlegen, die eine Marke schreiben; als Person `<zustand>\agenten\keine-hooks\reference-transaction` mit derselben Marke; dann erster Start mit Anker und Klon, Holen und zweiter Start; dazu `cargo test -p lauf --lib a_hook_in_the_old_hook_folder_runs_and_none_below_git` | keine Marke; jeder Aufruf des Hosts trägt `core.hooksPath=<git.exe>/keine-hooks`; der Test ist grün | Gegenprobe im Test: Mit dem alten Wert (ein Ordner mit einer Hookdatei) läuft der Hook und schreibt die Marke. alt (Gegenprobe vor dem 16.12.2026): „mit `core.hooksPath=/dev/null` statt des Ordners: Marke, falls `rev-parse` auf `C:\dev\null` zeigt“ |
| `win-g-leere-konfig` | als Administrator `cargo test -p lauf --lib the_empty_configuration_of_the_product_is_kept_by_the_administrators the_global_configuration_of_the_person_stays_unread`; dann am Produkt `<Produktordner>\leer.gitconfig` mit einem Byte, dann gelöscht, dann ein Start | grün ohne `NICHT GEMESSEN`; am Produkt 69 `lauf.git_aufbau grund=leere_konfig`, kein git-Prozess | Gegenprobe im Test: Ohne `GIT_CONFIG_GLOBAL` liest derselbe Aufruf die Marke aus `~\.gitconfig` |
| `win-g-konfig-herkunft` | als Administrator `[werkbank] herkunftsmarke = 1` in `%ProgramData%\Git\config` und `<Programme>\Git\etc\gitconfig`, als Person in `~\.gitconfig` und `~\.config\git\config`; dann `cargo test -p lauf --lib a_git_call_of_the_host_reads_no_configuration` mit der vollen Umgebung der Person (auch `XDG_CONFIG_HOME`, `GIT_CONFIG_*` ausgenommen) | grün; stderr `GEMESSEN … da`; als Herkunft nur `command line:` und die `config` des eigenen Repos; keine Marke | dieselbe Liste mit `git config --show-origin --list` ohne die Umgebung des Hosts: jede Datei mit der Marke erscheint; fehlt `%ProgramData%\Git\config` darin, ist das die Antwort auf H14 (Git für Windows liest sie nicht) |
| `win-g-repo-suche` | als anderes Standardkonto `C:\.git` als Repo anlegen, mit `core.fsmonitor` und `core.hooksPath` auf ein Programm, das eine Marke schreibt; dann erster Start, Holen und zweiter Start; dazu `GIT_TRACE2_EVENT` des Hosts | keine Marke; im Protokoll kein Aufruf, der `C:\.git` als Repo nimmt | ohne `--git-dir` und ohne die Variable: `git config --type=bool` in `C:\Windows` findet `C:\.git` (oder lehnt es wegen `safe.directory` ab, dann ist das die Messung) |
| `win-g-ohne-weg` | erster Start mit Weg G (Eintrag gesetzt), dann ein Start desselben Projekts ohne den Schlüssel `ausfuhrtor`, dann einer ohne das Feld `git`; dazu ein Agenteneintrag mit `{}` | ohne Weg: kein Eintrag der Container-SID mehr auf `<git>\objects` (`icacls`), der Container liest kein Objekt; kaputter Agenteneintrag: 69 `lauf.einschluss_fehlt`, kein Agent | ohne die Rücknahme: der Eintrag bleibt, der Lauf liest die Objekte |
| `win-g-enkel-frist` | `cargo test -p winsys --lib ein_enkel_ueber_die_frist_endet_mit_dem_job`: ein Hilfsprozess im Job startet sofort ein Kind (`start /b ping -n 60`), das die Frist von einer Sekunde überdauert; einmal läuft der Hilfsprozess an der Frist noch, einmal endete er davor; dann `Get-Process ping` | grün; nach dem Ende des Jobs lebt kein Prozess des Aufrufs mehr (Prozessliste leer) | `hilfsjob_mit_gegenprobe`: ohne Job lebt derselbe Prozess weiter. Die Messung steht aus; sie beantwortet OPEN 83 im Vertrag `start` (Start angehalten, Ende jedes Kindes beim Schließen des Jobs) |
| `win-g-name-belegt` | wie `g-aufbau-name-belegt` (Vertrag `start`): ein Ref unter `refs/agenten/<name>/zweige/x` mit `erlaubt` und mit `ohne-anker`, dann nur fremde Namen, dann Fortsetzen | erster Start: 69 `lauf.git_name_belegt`, Refs gleich, kein Klon, kein Agenteneintrag und kein Eintrag auf `<git>\objects` (`icacls`); fremde Namen und Fortsetzen starten | Prüfung abgeschaltet: der erste Start läuft |
| `win-g-ausgabe-junction` | ein Prozess mit der SID des Projekts leert `ausgabe` nach der Prüfung und macht daraus eine Junction auf einen Ordner mit einer Datei `<name>.bundle`, die der Container nicht lesen darf | `lauf.git_buendel grund=pfad`; keine Kopie, kein Ref bei der Person; misst auch, ob der Container das überhaupt kann | ohne die Prüfung am Endpfad: die fremde Datei kommt in die Quarantäne |
| `win-g-buendel-griff` | zweiter Prozess derselben SID ändert die Datei während der Prüfung | Schreiben verweigert, oder die Kopie bleibt gleich | ohne Sperre am Griff: Inhalt wechselt |
| `win-g-quarantaene` | abgeschnittenes, verfälschtes und gutes Bündel | keine neue Datei in `<git>\objects` nach den schlechten; gutes kommt an | direkter `fetch`: `tmp_pack_*` bei der Person |
| `win-g-quarantaene-loeschen` | Packdateien mit Schreibschutz | Ordner ganz weg | ohne Wegnehmen des Schreibschutzes bleibt der Ordner |
| `win-g-anker-gc` | wie `g-anker-gc` | `log`, `status` und `fsck` rc 0 | ohne Anker: `log` rc 128 |
| `win-g-harness-wurzel` | wie `g-harness-wurzel`, auch über eine Junction und in anderer Schreibung | 69 `lauf.harness_form_ungemessen` mit `lauf.harness_form: git-ort` (alt: 69 `lauf.git_harness_ort`) | Wurzel daneben startet |
| `win-g-ansicht` | wie `g-ansicht-treiber` und `g-ansicht-alternates`, nur lokale Ordner | keine Marke; fremdes Objekt nicht lesbar | `diff HEAD` der Person im Repo des Agenten: Marke |
| `win-konto-plattform` (Entscheid des Orchestrators, 18.12.2026; alt: der Fall `konto_der_plattform` lief im allgemeinen Testlauf mit und war ohne Plattformdienst rot) | nach der Installation des Plattformdienstes (MSI-Block der VM) `cargo test -p winsys --lib -- --ignored --exact sys::windows::tests::konto_der_plattform`; der Fall ist `#[ignore]` und läuft nie im allgemeinen Testlauf | grün: `NT SERVICE\wb-plattform` löst mit `winsys::konto_sid` zu einer Dienst-SID `S-1-5-80-…` mit sechs Untersummen auf | ohne den Dienst rot mit der Meldung, dass das Konto fehlt; nie übersprungen, ein Lauf ohne `--ignored` zeigt ihn als ignoriert |

alt (Überschrift): „Nachtrag 14.12.2026: Git-Ordner eines verknüpften Worktrees (W3; Entscheid des Orchestrators, 14.12.2026)“

alt (Stand 14.12.2026, ersetzt am 15.12.2026): „

Grundlage: Vertrag `start`, Abschnitt „Git-Ordner eines verknüpften Worktrees“. Unter Windows gibt es keine Einhängepunkte; die
Rechte an Ordnern und Dateien ersetzen die Bindungen. Jede Regel hier ist eine Annahme, zu messen in M-2 (Wegwerf-VM, Standardkonto,
Git für Windows, eigenes AppContainer-Profil). Bis M-2 gemessen und Schritt 6d gebaut ist, gibt Schritt 6d den Git-Ordner nicht
frei, und ein Projekt mit Ausfuhrtor startet unter Windows nicht (fail closed; OPEN 39).

1. **Ordner des Git-Ordners ohne `DELETE`.** Für `<git>` und `<git>\worktrees\<name>` gibt Schritt 6d der AppContainer-SID am Ordner
   `(RD,WD,AD,REA,WEA,X,RA,WA,S)`, an Dateien vererbt `(OI)(IO)M` und an Ordnern vererbt `(CI)(IO)(RD,WD,AD,REA,WEA,X,RA,WA,S)`. Der
   Container bekommt an keinem Ordner des Git-Ordners `DELETE`, nie `FILE_DELETE_CHILD`, nie `WRITE_DAC` und nie `WRITE_OWNER`. Grund:
   Mit `DELETE` an `worktrees\<name>` benennt der Container den Verwaltungsordner um und baut einen neuen ohne Hookpfad; mit
   `FILE_DELETE_CHILD` ersetzt er jede Datei des Ordners, auch eine mit Verbot auf der Datei. Zu messen in M-2.
2. **Kein Anlegen unter `worktrees\`.** `<git>\worktrees` bekommt eine geschützte Liste mit nur `(OI)(CI)RX` für den Container.
   `git worktree add` scheitert damit, und kein neuer Verwaltungsordner entsteht. Zu messen in M-2.
3. **Die Dateien des Hookpfads und die Wege zum Menschen nur lesend.** `<arbeitsordner>\.git`, `<git>\config`,
   `<git>\worktrees\<name>\config.worktree`, `commondir` und `gitdir` bekommen je eine geschützte Liste mit `F` für die Person und
   SYSTEM und nur `RX` für den Container. Ebenso `<git>\config.worktree` und die Ordner `<git>\hooks`, `<git>\info` und
   `<git>\modules` (dort `(OI)(CI)RX`): Weg zum Menschen außerhalb des Einschlusses (Befund E11; `info` und `modules` nach dem
   Entscheid des Orchestrators, 14.12.2026, Vertrag `start`). Der gemeinsame Git-Ordner ist nackt, und der Mensch arbeitet in einem
   eigenen verknüpften Worktree, dessen Verwaltungsordner unter `worktrees\` liegt (Punkt 2). Zu messen in M-2.
4. **Sperrdateien (Befund E8).** git legt `<datei>.lock` an und entfernt sie nach dem Ersetzen oder nach dem Scheitern. Besitz gibt
   dem Container nur `READ_CONTROL` und `WRITE_DAC`, nie `DELETE`; ein Eintrag `CREATOR OWNER` wird beim Anlegen zur SID der Person
   und gilt nicht für den Container (hergeleitet). Darum trägt jeder schreibbare Ordner des Git-Ordners den vererbten Eintrag
   `(OI)(IO)M` für die AppContainer-SID: Die eigene Sperrdatei entfernt der Container damit, und kein Ordner bekommt `DELETE`. Ohne
   den Eintrag bleibt `config.lock` liegen, und jede folgende `git config` scheitert an der Sperre (gemessen 10.12.2026, Nachtrag
   „Eigene Einträge mit einem Leser“, Punkt 7, für die Sperrdatei von pi). Zu messen in M-2 für git: Sperrdatei in einem Ordner nur mit
   `CREATOR OWNER` (bleibt sie, ist „git löscht als Besitzer“ widerlegt) und `git config --worktree` mit dem vererbten Eintrag (die
   Sperrdatei ist danach weg).
5. **Normaler Ablauf.** Commit, Zweig, `fetch`, Push mit erlaubendem Hook, `gc`, `stash` und `checkout -b` ohne Verfolgung gelingen;
   `push -u`, `branch --set-upstream-to`, `config user.name` und `remote add` scheitern; `git send-pack` erreicht das Ziel ohne Hook
   (Grenze: der Server, A160). Zu messen in M-2, mit der Frage, ob git für Windows nach einem verweigerten Ersetzen in einer PTY
   auf eine Eingabe wartet („Should I try again? (y/n)“); das hinge einen Lauf auf.
6. **Code.** `winsys` setzt diese Listen nicht. Der Bau folgt erst nach M-2, weil jede Regel oben eine Annahme ist.

“ (Ende alt)

**Nachtrag 21.12.2026: Offene Grenzen des Einschlusses gemessen (OPEN 2, 3, 4, 8, 12).**
Aufbau (gemessen): ein Wegwerf-Klon des Gast-Abbilds (Klonform B, Windows 10.0.26300.0). Die Defender-Vorprüfung war grün:
Echtzeitschutz und Virenschutz an, kein Ausschluss unter den Ordnern der Messung, `.exe` und `.msi` nicht ausgenommen. Ein
Standardkonto `wgperson`, zwei AppContainer-Profile mit der Capability `werkbankEinschluss`, die Elternkette mit `(RA,S)` ohne
Vererbung nach Schritt 6d, die Programmordner mit `RX` je Container. Es lief weder der MSI noch der Plattformdienst; die
Filter des Plattformdienstes (W4, Sitzungsports) waren darum nicht aktiv. Gemessen ist, was die Capability-Liste des
Containers und die Rechte der Ordner allein bewirken. Eigene Proben: ein Starter im Container mit freier Capability-Liste,
ein Connect je Ziel, Server und Client des Crates `peerkanal` (die Such-Pipe benutzt dessen Client) und die Windows-Tests der
Crates `winsys` und `plattform`. Drei Blöcke am 21.12.2026, je unter 10 Minuten ab Klonstart (Grenze 55).

1. **PowerShell mit `(RA,S)` auf der Elternkette (OPEN 4, W3).** Gemessen mit Windows PowerShell 5.1.26100.9444 im
   Container mit der Capability: Es startet, bleibt im Sprachmodus `FullLanguage`, setzt das Arbeitsverzeichnis und schreibt,
   legt an und löscht im Arbeitsordner. Auf jedem Elternordner (`C:\wg\proj`, `C:\wg`, `C:\`) gelingen Attribute, `Test-Path`,
   `[IO.Directory]::Exists`, `Push-Location` und das Auflösen von `..`. Das Auflisten (`Get-ChildItem` und
   `GetFileSystemEntries`) scheitert dort jedes Mal mit `UnauthorizedAccessException`; die Namen in den Elternordnern sieht der
   Agent also auch mit PowerShell nicht. Ein fremdes Projekt (Liste und Lesen) und eine Datei im Profil der Person: Zugriff
   verweigert. Die Kinder `cmd.exe` und `powershell.exe` laufen. Gegenproben: Ohne die Capability setzt PowerShell seinen Ort
   nicht (er bleibt `C:\`, das Arbeitsverzeichnis des Prozesses ist ein anderes), Kinder scheitern mit
   `DriveNotFoundException`, und Listen und Schreiben an seinem Ort `C:\` werden verweigert. Fehlt der Eintrag nur auf den
   Ordnern zwischen `C:\` und dem Arbeitsordner, fällt PowerShell ebenfalls auf `C:\` zurück (Kinder laufen). Regel: Die
   Elternkette braucht `(RA,S)` auf jedem Ordner bis zum Arbeitsordner; ein engeres Recht wurde nicht geprüft.
2. **Netz (OPEN 8, W4).** Gemessen mit einem Connect aus dem Container; die Gegenstelle zählte jede Verbindung mit. Container
   ohne Capability und Container mit der Capability der Werkbank: jedes Ziel scheitert in 0 bis 32 ms mit `WSAEACCES` (10013),
   nämlich `10.0.2.100:443` und `:22` (Ziel im Netz der VM, Stand „LAN“), `10.0.2.2:22` und zwei öffentliche Adressen (je
   ein Dienstport eines öffentlichen Anbieters; eine Wegwerf-Route im Gast führte sie zum Tor der VM, `restrict=on` beendete
   sie dort, kein Byte verließ den Host). Der Zähler der Gegenstelle blieb unverändert. Die Person verbindet zum LAN-Ziel und bekommt für die
   öffentlichen Adressen nach 2 s `WSAECONNREFUSED` (10061), also einen offenen Weg. Positivkontrollen: Mit `internetClient`
   (`S-1-15-3-1`) erreichen die öffentlichen Adressen dasselbe 10061 wie die Person; mit `privateNetworkClientServer`
   (`S-1-15-3-3`) kommt allein das LAN-Ziel an, die öffentlichen Adressen scheitern mit 10013. Welche der beiden Capabilities
   das Teilnetz der VM erreicht, wechselte: im ersten Start (ohne Wegwerf-Route) kam `internetClient` zum LAN-Ziel und
   `privateNetworkClientServer` nicht, in den zwei späteren Starts (mit Route) umgekehrt; die Positivkontrolle für die
   öffentlichen Adressen war in beiden Starts mit Route gleich. Das hängt an der Einstufung des Netzes durch Windows und
   ändert die Aussage nicht: Ohne beide Capabilities, wie die Werkbank den Container baut, erreicht der Agent weder
   LAN noch Internet. Loopback aus dem Container (`127.0.0.1:22`, dort läuft OpenSSH der VM) endet nach 4 s ohne Verbindung,
   die Person verbindet. Namensauflösung: nicht beurteilbar, denn die VM hat keinen Namensdienst (auch die Person bekommt
   11001).
3. **Such-Pipe mit der Paket-SID in der DACL (OPEN 2, W2).** Gemessen mit Server und Client des Crates `peerkanal` (DACL wie
   im Abschnitt „Such-Pipe“, Liste mit dem Nutzer-SID und der Paket-SID). Der Client im Container mit der Paket-SID
   öffnet die Pipe, der Server sieht dessen AppContainer-SID, und die Zeile kommt an. Ein Client in einem zweiten Container
   derselben Person scheitert mit Fehler 5, ebenso einer an einer Liste ohne Paket-SID. Ein Prozess der Person außerhalb
   des Containers kommt durch die DACL, der Server weist ihn ab (`pk.appcontainer_falsch`). Ein Client im Container
   ohne die Capability der Werkbank verbindet ebenfalls: Die Pipe prüft die Paket-SID, nicht die Capability. Der Container
   kann die Namen der Pipes auflisten (51 Einträge); der Zufallsname der Such-Pipe ist also kein Geheimnis vor dem Agenten,
   und zwei Läufe derselben SID trennt allein die Peer-Prüfung je Verbindung (Abschnitt „Such-Pipe“, W2, W10).
4. **Steuer-Pipe mit Lesefrist und gleichzeitigen Anfragen (OPEN 3, H2, H4).** Gemessen mit der Schleife des Dienstes
   (`dienstrahmen::sys::Server::laufen` mit dem Bediener des Plattformdienstes) auf einer eigenen Pipe, als Person und als
   Administrator, ohne Dienstkontrolle: Eine Verbindung, die nichts sendet, wird nach 3,0 s (3000 und 3013 ms) ohne Antwort
   geschlossen; sechs gleichzeitige Anfragen auf anderen Verbindungen werden in höchstens 21 ms beantwortet; die danach
   geöffnete Verbindung bekommt sofort ihre Antwort. Die neunte Verbindung einer Sitzung wird sofort ohne Antwort
   geschlossen (0 ms). Die Tests der Frist des Clients (`winsys::steuer_anfrage`, Grenzen 2,9 bis 4 s) liefen als Person und als
   Administrator grün. Nicht gemessen: gleichzeitige Anfragen mehrerer Läufe am echten Dienst unter `NT SERVICE`; das braucht
   den MSI.
5. **Scheine beendeter Läufe (OPEN 12).** Hergeleitet aus dem Code, nicht gemessen: Der Schein lebt nur im Speicher des
   Starters und in der Umgebung von Prüfteil und Harness; er wird je Lauf neu gezogen. Der Prüfteil (Modellweg oder Ausgang)
   ist ein Prozess in einem eigenen Job mit `KILL_ON_JOB_CLOSE`, dessen Griff nur der Starter hält; endet der Lauf, auch hart,
   endet der Job und mit ihm der einzige Prüfer dieses Scheins. Der Prüfteil des nächsten Laufs kennt nur dessen neuen
   Schein und lehnt den alten mit `mw.schein_falsch` ab. Eine Rücknahme im Code ist darum nicht nötig und nicht gebaut.

6. **`bash.exe` aus dem Werkzeug (OPEN 8, W13).** Gemessen: Im Container sind `C:\Program Files\Git\bin\bash.exe` und
   `usr\bin\bash.exe` sichtbar und der Ordner `C:\Program Files\Git` ist listbar; der Starter setzt den PATH ohne Git, darum
   findet der Container `bash`, `git` und `ssh` nicht über den Namen (`CommandNotFoundException`). Ruft das Werkzeug sie mit
   dem vollen Pfad auf, endet jeder Aufruf im Container sofort mit dem Exitcode `0xC0000142` (`STATUS_DLL_INIT_FAILED`),
   ohne eine Zeile Ausgabe: `bash.exe --version`, `bash.exe -c "exit 7"`, `bash.exe -l -c ...`, `usr\bin\bash.exe -c ...` und
   `git.exe --version` (je eine Messung im selben Block; die Person bekommt dort die Versionszeile, `rc=7` und
   `rc=0`, und `bash.exe` liest als Person die Profildatei und das Netzziel). Der Start scheitert also in der
   Initialisierung der Laufzeit von Git für Windows im Container; der Grund wurde nicht untersucht. Die Aussage von W13
   „Git Bash ist nicht erreichbar“ trägt damit für den Aufruf, aber über einen Fehler beim Start, nicht über eine Sperre der
   Datei. `C:\Windows\System32\bash.exe` (WSL) gibt es auf diesem Gast nicht. Nicht gemessen: ein Start von `bash.exe`
   mit anderer Umgebung oder anderen Rechten.

Grenzen der Messung: ein Klon mit einem Konto, keine Domäne, keine echten Netze, nur Windows 10.0.26300.0; nicht gemessen
sind WinSta0 (OPEN 1) und der Weg über den echten Dienst.

## OPEN

1. **Interaktive Sitzung (`WinSta0`).** Alle Messungen liefen in Session 0. Ob die Freigabe auf Fensterstation und Desktop
   dort nötig, wirkungslos oder schädlich ist, ist nicht gemessen.
2. **Agent öffnet eine Pipe mit seiner Paket-SID in der DACL.** Erledigt (Nachtrag 21.12.2026, Punkt 3): Der Agent öffnet
   die Such-Pipe mit der DACL oben, gemessen mit dem Crate `peerkanal`; ein zweiter Container und eine Liste ohne Paket-SID
   scheitern mit Fehler 5. alt: „Gemessen ist nur, dass fremde Pipes scheitern. Dass der Agent die Such-Pipe mit der DACL
   oben öffnen kann, ist hergeleitet. Scheitert es, braucht die Such-Pipe einen anderen Weg (etwa eine Fähigkeits-SID je
   Lauf); W1 und W2 bleiben dann unverändert.“ Offen bleibt die Such-Pipe mit dem echten Such-Prozess und dem echten Dienst
   (der MSI), und das Verhalten zweier Läufe derselben SID gegeneinander (W2, W10).
3. **Steuer-Pipe mit Lesefrist und gleichzeitigen Anfragen.** Teilweise gemessen (Nachtrag 21.12.2026, Punkt 4): Die Schleife
   des Dienstes schließt eine stumme Verbindung nach 3,0 s ohne Antwort und beantwortet sechs gleichzeitige Anfragen in
   höchstens 21 ms. Offen: gleichzeitige Anfragen mehrerer Läufe am echten Dienst unter `NT SERVICE` (der MSI). alt: „Die
   Steuer-Pipe mit Lesefrist und gleichzeitigen Anfragen ist verlangt, aber nicht gemessen. Die Probe bediente eine Anfrage
   nach der anderen; 5 Ablehnungen am Modellweg kamen daher.“
4. **Namen in den Elternordnern.** Erledigt (Nachtrag 30.11.2026 „Vorprobe V1“, Punkt 2): Die Elternkette bekommt nur
   `(RA,S)` ohne Vererbung, gemessen für Node; die Namen dort sieht der Agent nicht. alt: „RX ohne Vererbung zeigt dem
   Agenten die Namen dort. Ob ein engeres Recht (nur Durchqueren) für PowerShell reicht, ist nicht gemessen.“ Erledigt auch
   für PowerShell 5.1 (Nachtrag 21.12.2026, Punkt 1): Es arbeitet mit `(RA,S)` auf der Kette, sieht die Namen in den
   Elternordnern nicht und braucht den Eintrag auf jedem Ordner bis zum Arbeitsordner. alt: „PowerShell mit `(RA,S)` ist nicht
   gemessen; das prüft `vm-w3-fall`.“ Ob ein engeres Recht als `(RA,S)` reicht, und PowerShell 7, bleiben ungeprüft.
5. **PID-Wiederverwendung** im Peer-Weg ist nur durch das sofortige Öffnen und die Startzeit abgefangen, nicht erzwungen
   gemessen.
6. **`NODE_PRESERVE_SYMLINKS`** statt der gemessenen Option `--preserve-symlinks`; und ob der native Harness sie überhaupt
   braucht. Für den Start von pi 1.7.0 ist sie nicht nötig (gemessen 30.11.2026, Nachtrag „Vorprobe V1“, Punkt 4); offen
   bleibt die Wirkung auf Werkzeugaufrufe.
7. **Ausgang unter Windows.** Ob der Ausgang als Proxy über `HTTPS_PROXY` angesprochen wird, legt sein Vertrag fest; dieser
   Vertrag nimmt das nur an. Die Prüfung der Port-Besitzer (Regel 4) ist hergeleitet und nicht gemessen, ebenso das Binden
   desselben Ports auf `127.0.0.1` und `[::1]`.
8. **Internet und LAN** (W4) und der Aufruf von `bash.exe` aus dem Werkzeug (W13). Internet und LAN erledigt (Nachtrag
   21.12.2026, Punkt 2): Container ohne Capability und mit der Capability der Werkbank erreichen weder das LAN-Ziel noch eine
   öffentliche Adresse (`WSAEACCES`, 10013, 0 bis 32 ms; die Gegenstelle zählte nichts mit), die Positivkontrollen
   `internetClient` und `privateNetworkClientServer` kommen durch, und die Person kommt durch. alt: „Gemessen 30.11.2026 mit
   der Capability der Werkbank: LAN `EACCES`, eine öffentliche Adresse `EACCES`, dort aber auch für die Person (Nachtrag
   „Vorprobe V1“, Punkt 5).“ Und alt: „Internet und LAN ohne Fähigkeit“. Offen: Namensauflösung (die VM hat keinen
   Namensdienst), die Browser-Brücke, und die Filter des Plattformdienstes (W4) im Zusammenspiel. `bash.exe` (W13) erledigt
   für den Aufruf mit vollem Pfad (Nachtrag 21.12.2026, Punkt 6): `bash.exe` und `git.exe` enden im Container beim Start mit
   `0xC0000142`; offen bleibt ein Start mit anderer Umgebung oder anderen Rechten. alt (Titel): „der Aufruf von `bash.exe`
   aus dem Werkzeug (W13) [ist] nicht gemessen“.
9. **Harness `pi`** im AppContainer ist nicht gemessen; gemessen ist nur Claude Code 2.1.327. PowerShell 7 ist nicht
   gemessen. CPython mit ctypes startete im Container nicht. Stand 30.11.2026: pi 1.7.0 startet im Einschluss und spricht
   das Modell an, aber Kinder mit Pipes kehren nicht zurück (Nachtrag „Vorprobe V1“, Punkt 6, gemessen). Fehler 5 von
   `CreateNamedPipeW` unter `\\?\pipe\uv\` ist gemessen; die Endlosschleife in libuv ist hergeleitet, eine Probe dazu läuft,
   ihre Messungen kommen als eigener Nachtrag. Nach den Fassungen: libuv 1.53.0 vom 24.09.2026 legt im AppContainer die
   Pipes unter `\\.\pipe\LOCAL\uv\` an. Node 26.13.1 und der Hauptzweig von Node bringen libuv 1.52.1 ohne diese Änderung;
   Bun 1.4.4 (opencode) hat sie; GitHub Copilot CLI 1.0.117 bringt Node 24.22.3 ohne sie. Bis dahin trägt pi im Einschluss
   keine Werkzeuge. alt: Der Punkt endete mit „CPython mit ctypes startete im Container nicht.“
   Stand 30.11.2026, gemessen in einer weiteren Probe: pi 1.7.0 läuft unverändert unter Bun 1.4.4 und führt sein Werkzeug
   `powershell` aus, auch unter der Netzsperre und über die Kette der zwei Starter; unter Node 26.13.1 hängt es weiter.
   Node 24.22.3, die Laufzeit von GitHub Copilot CLI 1.0.117, hängt bei `spawn` und `spawnSync` mit Pipes. Entscheid des
   Orchestrators, 30.11.2026: pi läuft im Einschluss unter Bun 1.4.4 als gelieferter Laufzeit (feste Fassung mit sha256,
   Lizenz und Hinweis in den Toren, Herkunft im Paketvertrag), bis eine Node-Fassung mit libuv 1.53.0 erscheint. Offen
   bleibt GitHub Copilot CLI (Laufzeit des Herstellers, dazu das Konto der Organisation).
   Stand 10.12.2026 (Entscheid des Orchestrators): „Lauf starten“ startet pi unter Windows mit den Optionen des Gate, mit
   Anbieterdatei und MCP-Datei in einem Ordner der Sitzung außerhalb des Containers, den der Container nur liest, und mit einem
   Ladebeleg der Hülle im selben Lauf (Vertrag `start`, Schritt 8, Absatz „pi unter Windows: Anbieterdatei und Suchwerkzeug“).
   Gebaut und mit Attrappen geprüft; die Messung mit echtem pi im Einschluss steht aus. Das Gespräch von pi hat seit dem Nachtrag vom 15.12.2026 einen
   Ort (Vertrag `start`, „Fortsetzen unter Windows“; alt: „Offen bleiben das Gespräch von pi (`--no-session`, Vertrag `start`, OPEN
   49)“). Offen bleibt, ob pi ein verweigertes Schreiben im Agentenordner übersteht.
10. **Waisen**, also Projekte, die gelöscht wurden, während Dienst oder Rechner aus waren: Erkennung über die Projektliste
    der Stelle ist entschieden, aber nicht gebaut.
11. **Herleitung der SID nur aus dem Namen** (W11) ist aus der Dokumentation hergeleitet, nicht gemessen.
12. **Scheine beendeter Läufe.** Hergeleitet aus dem Code, keine Rücknahme gebaut (Nachtrag 21.12.2026, Punkt 5): Der Schein
    lebt nur im Speicher des Starters und im Prüfteil des Laufs, der mit seinem Job endet; der nächste Lauf zieht einen neuen
    Schein. Nicht gemessen: ein VM-Fall mit echtem Start, Lauf-Ende und anschließendem Anfrageversuch mit dem alten Schein
    (braucht den MSI). alt: „Scheine beendeter Läufe entzieht der Modellweg; heute wirken sie nur nicht, weil der Job leer
    ist.“
13. **Einträge der Capability im Profil der Person** (Nachtrag 30.11.2026 „Vorprobe V1“, Punkt 2): Wer die Einträge auf
    Profil, `AppData`, `AppData\Local`, `Packages` und den Elternordnern der Arbeits- und Programmordner bei der
    Deinstallation entfernt, ist nicht entschieden. Sie zeigen nur Attribute.
    Entschieden (Entscheid des Orchestrators, 30.11.2026): Der Deinstaller entfernt diese Einträge als Administrator aus
    jedem Profil, das er erreicht, und nennt die übrigen in seinem Protokoll.
14. **Eintrag auf `\\.\MountPointManager`** (Nachtrag „Vorprobe V1“, Punkt 7): entschieden, aber offen, bis gemessen ist,
    dass die Capability allein reicht und dass `FR` keine schreibende IOCTL erlaubt. Gemessen ist der Eintrag nur zusammen
    mit AppContainer-SIDs.
    Erledigt am 30.11.2026, gemessen: Ein einziger Eintrag `FR` für die Capability-SID reicht; ohne die Capability scheitert
    `GetFinalPathNameByHandleW` mit `VOLUME_NAME_DOS` weiter. Mit ihm starten opencode (`--version`) und GitHub Copilot CLI
    (`-p` bis zur Anmeldung). Schreibende IOCTLs des Geräts scheitern im Container mit Fehler 5; als Administrator weist der
    Treiber dieselben ungültigen Eingaben mit 87 ab. Es gilt der Eintrag, wie in Punkt 7 des Nachtrags entschieden.
15. **opencode mit Modell auf dem Sitzungsport** endet mit `Transport: EACCES: Unable to connect`; die Attrappe sah keine
    Anfrage. Ursache nicht gemessen.
    Stand 30.11.2026, gemessen: `opencode run` verbindet sich mit einem eigenen Server auf `127.0.0.1` und einem freien Port
    im selben Container; die Loopback-Sperre der Werkbank sperrt diese Verbindung. `localhost`, `::1` und weitere
    Capabilities ändern nichts. Ohne die Sperre spricht opencode das Modell an und führt sein Werkzeug `shell` aus.
    Entscheid des Orchestrators, 30.11.2026: Verbindungen, bei denen Hörer und Verbinder im selben Einschluss liegen, werden
    im Grundsatz erlaubt. Die Regel darf den Weg vom Container zu einem Hörer außerhalb des Containers nicht öffnen und
    prüft darum beide Enden (etwa an der Schicht der angenommenen Verbindungen über die Package-ID des Hörers); eine
    Erlaubnis für jeden Loopback-Port an der Connect-Schicht ist ausgeschlossen. Belegt wird das mit dem Bau der Netzgrenze
    (N1) und drei Gegenproben: ein Hörer eines anderen Containers, ein Hörer der Person außerhalb jedes Containers auf einem
    beliebigen Port und ein Hörer eines Dienstes unter SYSTEM bleiben gesperrt. Lässt sich das so nicht ausdrücken, wird
    geprüft, ob opencode seinen Server auf einem festen Port startet; dann wäre er ein interner Sitzungsport nach Regel 4.
    Bis zur Messung trägt opencode im Einschluss keine Werkzeuge.
    Entscheid des Orchestrators, 04.12.2026: Zuerst wird Weg A gemessen (fester Port für `opencode`). Trägt er nicht, gilt
    Weg C für den Pilot: `opencode` trägt im Einschluss ohne Werkzeuge mit Netz; L6 fährt die Fälle ohne Netzgrenze; die
    Pilotanleitung nennt die Grenze. Weg B (eine Hörerliste im Dienst) kommt danach. Ein Callout-Treiber ist
    ausgeschlossen.
16. **Kanonische Pfade ohne den Eintrag aus OPEN 14:** opencode startet nicht, copilot `-p` nicht (gemessen). Ein Weg ohne
    Eintrag auf dem Gerät ist nicht gemessen.
17. **Hinweise des Reviews zum Nachtrag 01.12.2026** (Steuer-Pipe, TCP-Hörer, Fensterstation). Die Kürzel gehören zu
    diesem Review, nicht zu älteren Reviews von winsys. Keiner ist eine Lücke; sie stehen hier, damit der Umbau sie
    kennt.
    - H1: Der Rückgabewert von `CancelIoEx` wird nicht gelesen. Das Ende des Aufrufs zeigt sein Ereignis; ein
      `ERROR_NOT_FOUND` ändert daran nichts.
    - H2: Läuft die Frist genau dann ab, wenn der Aufruf fertig wird, meldet `steuer_anfrage_mit_frist` `Frist`, obwohl
      die Bytes übertragen sind. Für den Dienst zählt eine vollständig gesendete Zeile dann als Fehler.
    - H3: Im Fall des Lecks (Punkt 1 des Nachtrags) wird der Pipe-Griff geschlossen, während der abgebrochene Aufruf noch
      schwebt. Das ist erlaubt und der Grund, warum Puffer, `OVERLAPPED` und Ereignis belegt bleiben.
    - H4: Die Frist deckt auch das Warten auf eine belegte Pipe (`WaitNamedPipeW`); `INFINITE` kann nie entstehen.
      Die Obergrenze „Frist plus 200 ms“ ist hergeleitet, gemessen wird sie mit `steuer_pipe_mit_eigener_frist`.
    - H7: Ein Sockel mit `SO_EXCLUSIVEADDRUSE` muss vor dem Schließen mit `shutdown` beendet werden. Das betrifft die
      angenommenen Verbindungen im Umbau des Weiterleiters (Punkt 2 des Nachtrags), nicht den Hörer selbst.
    - H10: `fensterfreigabe_entfernen` nimmt nur den genauen Eintrag heraus. Ein breiterer Eintrag derselben SID bleibt
      stehen; das Entfernen ist damit kein vollständiges Aufräumen. Einen solchen Eintrag kann nur setzen, wer `WRITE_DAC`
      auf der Station hat, also die Person selbst.
    - H11: Die Liste der Station wächst je Projekt der Sitzung um etwa 44 Byte. Bei 65 535 Byte ist `setzen` `Offen`, der
      Start scheitert also fail closed; das reicht für über tausend Projekte in einer Sitzung.
18. **Zwei Zusagen der VM, beide geschlossen.** alt (Titel): „Zwei Zusagen warten auf die VM.“ Erstens der Wettlauf zweier
    Läufe auf der Liste von Station und Desktop (Punkt 3 des Nachtrags vom 01.12.2026): Ohne Sperre fehlte in 42 und 50 von
    100 Runden ein Eintrag. Die Sperre je Sitzung ist gebaut (Nachtrag „Sperre der Fensterfreigabe“). Gemessen am 01.12.2026
    in der Windows-VM, in zwei Blöcken und je in beiden Konten: `fensterfreigabe_zwei_gleichzeitige_laeufe` „100 Runden: 0 mit
    Fehler [], 0 mit fehlendem Eintrag“. Dieser Teil ist geschlossen (Entscheid des Orchestrators, 01.12.2026, nach Messung in
    der Windows-VM). alt: „Die Sperre je Sitzung ist gebaut (Nachtrag „Sperre der Fensterfreigabe“); offen ist die VM-Messung
    mit 0 von 100.“ Der Teil zum AppContainer
    ist geschlossen (Punkt 9 des Nachtrags „Sperre der Fensterfreigabe“, gemessen am 01.12.2026): Der Container besetzt die Sperre der Sitzung nicht. Offen
    bleibt dort nur der Grund für Fehler 5 statt 2; der Besitzer unter einem Standardkonto ist gemessen (Nachtrag in Punkt 9). alt: „offen ist die
    VM-Messung mit 0 von 100 und die Messung, ob ein AppContainer-Prozess den Mutex der Sitzung öffnen oder vorher anlegen
    kann, auch mit Besitzer Person (Review, W1; Teil der AppContainer-Probe in den VM-Tests des Dienstes).“ Davor alt: „Ist
    die Zahl nicht 0, braucht der Starter eine Sperre je Sitzung.“ Zweitens die Platzhalteradresse beim exklusiven Hörer (Punkt 2 des Nachtrags): Dieser Teil ist
    geschlossen (Entscheid des Orchestrators, 01.12.2026, nach Messung in der Windows-VM). In allen sechs Proben, in beiden
    Konten und in beiden Reihenfolgen, nahm unser Hörer die Verbindung nach Loopback an; die Zusage steht im Wortlaut in
    Punkt 2 des Nachtrags, und der Test `tcp_hoerer_gegen_zweiten_prozess` verlangt sie. alt: „Die Zeilen der ersten
    VM-Messung gelten als nicht gemessen, weil der Halter seinen Port über stdout meldete und der Test ihn nicht fand. Der
    Test liest den Port jetzt aus einer Datei und verlangt nur, dass jede Probe gemessen hat. Nach dieser Messung ändert
    sich die Zusage ‚der Hörer ist der einzige Empfänger‘, falls ein fremder Sockel annimmt (Entscheid des Orchestrators,
    01.12.2026); der Test wird dann auf die gemessene Zusage gestellt.“
19. **`peer` für Kinder des Agenten** (Nachtrag 01.12.2026 „`peer`“, gemessen): Der Dienst öffnet ein Kind des Agenten nicht,
    weil dessen Liste aus der Vorgabe-DACL des Tokens keine Dienst-SID nennt. Vorgeschlagen sind (a) ein Eintrag `0x1000` für die
    Dienst-SID in der Vorgabe-DACL des Agenten-Tokens, gesetzt vom Starter vor dem Fortsetzen, oder (b) eine Zuordnung ohne
    Öffnen über die Prozessliste des Sicherheits-Jobs. Entschieden am 01.12.2026: Weg (a). Der Starter des Dienstes setzt vor dem
    Fortsetzen in die Vorgabe-DACL des Agenten-Tokens genau einen Eintrag `0x1000` für die Dienst-SID (Vertrag `dienst`, Schritt
    8a); `peer` bleibt unverändert. Offen bis zu diesem Bau und seiner Messung in der VM; bis dahin gilt fail closed.
    Erledigt am 01.12.2026, gemessen: Weg (C) für das Token (Entscheid des Orchestrators, 01.12.2026); `peer` nennt Agent, Kind und
    Enkel (Nachtrag „`peer` für Kinder, Weg (C)“).
20. **Ladeprüfung unter `DependentLoadFlags` 0x800.** Erledigt am 02.12.2026 (Entscheid des Orchestrators): zwei Sperren,
    jeder Fall mit seinem Bau (Nachtrag „Ladeprüfung der C-Laufzeit“, Punkte 6 (e) und 7). alt: Der Gegenfall startete unter dem
    Schalter, und `vm_lade_fremde_laufzeit_endet_mit_78` war mit der Laufzeit in System32 nicht herstellbar.
21. **Warten nach `CancelIoEx`** (Dienstrahmen, Punkt 4). Nach dem Abbruch wartet der Rahmen ohne Frist auf das Ende des
    Aufrufs; der Client-Teil in `winsys` begrenzt dieses Warten auf 200 ms. Named Pipes unterstützen den Abbruch; ein Hänger hielte
    nur den Stop auf. Hergeleitet, nicht gemessen.
22. **Ein einziges `SERVICE_START_PENDING`** (Dienstrahmen, Punkt 2). Der Wartehinweis 3000 ms deckt Startprüfung,
    Sicherheitsbeschreibung, erste Instanz und den Schritt des Dienstes. Dauert der Schritt länger, folgt kein weiterer Prüfpunkt.
    Das war vor dem Rahmen gleich; die Wirkung beim Dienststeuerungs-Manager ist nicht gemessen.
23. **Handler und Ende** (Dienstrahmen, Punkt 3). Endet der Dienst mit einem Fehler und kommt zugleich ein Stop, kann der Handler
    `SERVICE_STOP_PENDING` nach `SERVICE_STOPPED` melden. Selten, vor dem Rahmen gleich; nicht gemessen.
24. **pid des Clients.** Der Kern des Plattformdienstes entscheidet mit `GetNamedPipeClientProcessId`. Ob ein lokaler Client
    diese Angabe selbst setzen kann, ist gemessen (02.12.2026, am echten Dienst mit dem Endbau, mit und ohne
    `SeImpersonatePrivilege`, je 32 Verbindungen als Standardkonto): nein. Der FSCTL auf dem Client-Griff endet mit `0xC00000BB`,
    die EA `ClientProcessId` beim Öffnen wird ignoriert, `DuplicateHandle` meldet den Öffner. Die pid in der Ereigniszeile des
    Dienstes war nie die gefälschte pid und nie die des Schreibers. Der Produktbau beantwortete je 100 echte `lauf_start` und
    `lauf_ende` mit ok, mit beiden Rechten und mit nur `SeChangeNotifyPrivilege` (Testbau mit `ohne_filter`). alt zur Messung:
    „gemessen (02.12.2026, Probe-Server, 32 Verbindungen als Standardkonto)“. Stufe 12 liest das Token des Aufrufers nicht; jeder Lauf hängt über `agent_passt` an der sicheren SID der Pipe
    (Abschnitt „Prüfung von `lauf_start` (Stufe 12)“). Der Rahmen selbst liest nur die Sitzung des Clients. alt: „Unabhängig vom
    Ergebnis prüft Stufe 12 seit dem 02.12.2026, dass der Nutzer im Token des Aufrufers gleich der sicheren SID aus der Pipe ist
    (sonst `dienst.prozess_falsch`); eine gefälschte pid, die einen Prozess einer anderen Person nennt, ergibt so keinen Lauf.“
25. **`pipe_sddl` im VM-Test** (`plattform`). Der Test ruft `GetFileInformationByHandleEx` auf jeden Pipe-Griff des Dienstes;
    an einem synchronen Griff mit schwebender E/A kann der Aufruf blockieren. Nur Testcode; nicht gemessen.
26. **Vergifteter Lock am echten Dienst** (Absatz „Vergifteter Lock“). Gemessen am 02.12.2026 (acht Runden, zwei Serien). alt:
    „Gebaut; nicht gemessen ist, dass nach der Vergiftung kein Agent mehr lebt, der Dienst wieder läuft und der nächste
    `lauf_start` gelingt, dass die vierte Vergiftung binnen 86 400 s den Dienst gestoppt lässt und dass Windows keinen
    Fehlerbericht (WER) anlegt.“ Nicht gemessen ist, ob ein erneutes Setzen des Wiederanlaufs allein den Zähler zurücksetzt; die
    Messung legte den Dienst je Serie neu an. Grenze, auch nach der Messung: Ab der vierten
    Vergiftung binnen 86 400 s bleibt der Dienst gestoppt; eine Person, die eine Panik unter dem Lock wiederholt auslösen kann,
    stoppt ihn damit für alle (fail closed, kein Recht gewonnen). Jede solche Panik ist ein Fehler, der behoben wird.
27. **`Lauf::laeuft` ohne Sperre** (Dienstrahmen, Punkt 11). Gebaut am 03.12.2026 (Zuordnung des Orchestrators): `laeuft` meldet
    höchstens einmal und nie nach dem Stop (`zustand::Verlauf`), unter macOS mit Einheitstests und Mutanten im Diff geprüft. Offen
    ist nur die Messung in der VM: die Statusfolge eines echten Dienstes mit Stop (`sc queryex`, Wartehinweis 9000 ms) und der
    Kreuzbau. alt: „Ruft ein `FreierDienst` es zweimal oder nach dem Stopsignal, meldet der Rahmen `SERVICE_RUNNING` erneut, auch nach
    `SERVICE_STOP_PENDING` (hergeleitet aus dem Code, nicht gemessen). Heute ist das Pflicht des Dienstes; der Halter hält sie.
    Vorschlag: `laeuft` meldet höchstens einmal und nie nach dem Stopsignal. Offen bis zu einem späteren Bau des Rahmens.“
28. **Ereignisprotokoll** (Nachtrag 03.12.2026 „Ereignisprotokoll des Plattformdienstes“). Gemessen am 03.12.2026 (Punkt 7):
    je Code der Stufen 1 bis 15 eine Zeile, die Flutbremse, das Schreiben eines Standardkontos unter `wb-plattform`, ID 70.
    Nicht gemessen: die Zeilen der Codes 116 bis 118 (kein Auslöser) und die genaue Größe eines Eintrags (nur eine Obergrenze).
    Offen ist ein eigener Weg des Starters für `einschluss.*` und die Schritte 6a bis 6c, 7a, 7b und 8a; der Dienst sieht sie
    nicht. alt: „Nicht gemessen: je Code eine Zeile am echten Dienst, die Flutbremse unter einer Folge über der Grenze,
    Eintragsgröße und Zeilenzahl unter Flut, ob ein Standardkonto unter der Quelle `wb-plattform` schreiben kann.“
29. **`lauf\<SID>\` und `admin\` mit Inhalt beim Entfernen, offen; nicht bauen** (Entscheid des Orchestrators, 03.12.2026, Punkt 1:
    „lauf\ und admin\ mit Inhalt: so lassen, 71 ebene_bleibt ist der sichere Ausgang. OPEN mit Vorschlag einer Besitzerregel; nicht
    jetzt bauen.“). `--entfernen` und `--entfernen --alles` nehmen beide Ordner nur leer (Nachtrag „Einrichtung durch den Installer“,
    Punkt 9). Grundlage des Vorschlags: `lauf\` und `admin\` legt `--einrichten --erst` an (`LAUF_SDDL`, `ADMIN_SDDL` in
    `src/einrichten.rs`, Zug `ordner_anlegen` in `src/sys/einrichten_windows.rs`); `lauf\<SID>\` und seine Dateien legt nur
    `wb laufordner anlegen` an, mit Besitzer BA und fester Liste für die Person (Paket-Vertrag, „Laufordner einer Person“, Antwort a);
    den Inhalt von `admin\` legt ein Administrator an, mit geerbter Liste und seinem Konto oder BA als Besitzer. Vorschlag: `lauf\<SID>\`
    geht nur mit Besitzer BA, genau seiner Liste und nur Dateien mit Besitzer BA darin; der Inhalt von `admin\` geht nur, wenn jeder
    Eintrag BA oder `SYSTEM` gehört; beide über `baum_pruefen`, Ereignis 299 und `baum_loeschen`. Volltext mit offenen Fragen:
    Paket-Vertrag, OPEN 45.
30. **Prüfung des Pipe-Servers unter dem Dienstkonto** (Nachtrag „Netzgrenze je AppContainer-SID“, Punkt 19). Nicht gemessen
    ist, dass `NT SERVICE\wb-plattform` ohne `SeImpersonatePrivilege` den Prozess des Helfers mit
    `PROCESS_QUERY_LIMITED_INFORMATION` und sein Token mit `TOKEN_QUERY` öffnen darf. Gemessen ist nur, dass das Dienstkonto
    das Token eines Prozesses einer anderen Person nicht öffnet (Abschnitt „Steuer-Pipe“). Scheitert die Messung in der VM,
    ist ein Ersatzweg der Besitzer der Pipe: Der Helfer legt sie mit dem Besitzer `SY` an, und nur ein Prozess unter `SYSTEM`
    oder mit dem Recht zur Wiederherstellung kann diesen Besitzer setzen. Gemessen am 10.12.2026: Das Öffnen scheitert mit
    Fehler 5; es gilt der Besitzer der Pipe (Punkt 19, Nachtrag 10.12.2026). alt: „Bis zur Messung gilt der Weg aus Punkt 19.“
31. **Lieferbau in der VM** (Nachtrag 11.12.2026 „EP3 aufgehoben, fail closed“). Nicht gemessen: `projekt_neu` mit Sperre im
    Bau ohne Merkmal, und die Ablehnung, wenn die Engine gestoppt ist. Die Rückleseprobe ist in der VM nicht von außen rot zu
    machen (sie läuft in derselben Transaktion wie das Anlegen); sie ist mit Kerntest und Fall belegt.
32. **Programmordner außerhalb der Installation** (Nachtrag 11.12.2026 „Programmordner nur prüfen“, Punkt 6). Schritt 6d
    schreibt keine Programmordner mehr. Ein Programmordner, den nicht der Installer anlegt, braucht darum einen Eintrag für
    ALL APPLICATION PACKAGES oder ALL RESTRICTED APPLICATION PACKAGES mit `(OI)(CI)` und RX, sonst endet 6d mit 69,
    `lauf.programmordner_gesperrt`. Wer ihn setzt, ist offen.
33. **Firmenwurzel außerhalb der Profile** (Entscheid des Orchestrators, 12.12.2026). Stand 13.12.2026: in der VM gemessen. Nach dem
    Entfernen der Einträge der Capability auf `C:\g3` und `C:\g3\proj` meldete `wb laufordner anlegen` für beide
    `wb.elternordner_gesetzt`, die Listen trugen danach `(RA,S)` ohne Vererbung, und ein zweiter Aufruf meldete `wb.elternordner_bestand`.
    Offen bleibt nur eine Wurzel, die nach dem Aufruf entsteht: Sie braucht einen neuen Aufruf. Stand 15.12.2026: 6d nennt diesen
    Fall mit eigenem Wort, 69 `lauf.eltern_ohne_eintrag` und der zweiten Zeile `lauf.eltern_hinweis: Admin: wb laufordner anlegen
    erneut` (Nachtrag „Elternordner einer Projektwurzel“, Punkt 4); in der VM nicht gemessen. alt: „Offen bleibt nur eine Wurzel, die
    nach dem Aufruf entsteht: Sie braucht einen neuen Aufruf.“ Vorher endete 6d dort mit 69, `lauf.einschluss_fehlt` und `os=5`. Stand 12.12.2026 abends: Der
    Admin-Schritt ist gebaut, als Schritt 7 von `wb laufordner anlegen` (Nachtrag „Elternordner einer Projektwurzel“); „gebaut ist das
    noch nicht“ unten ist der Stand davor. Ohne Admin-Schritt endet 6d mit 69
    (fail closed): Die Elternordner einer Projektwurzel außerhalb der Profile gehören dem Admin, und die Person darf dort den
    Eintrag `(RA,S)` der Capability nicht schreiben (Fall `aufruf-rechte-elternordner-gesperrt`). Gemessen in der VM am
    12.12.2026: 6d endete mit `os=5`, solange auf `C:\g3` und `C:\g3\proj` nur `(RA)` stand. Den Eintrag soll der Admin-Schritt
    schreiben, der die Vorgabe mit den Wurzeln anlegt; gebaut ist das noch nicht.
34. **`werkbank-lauf`: verzögertes `secur32.dll` mit Auslöser, geschlossen** (Nachtrag 12.12.2026 zu Punkt 8; Entscheid des
    Orchestrators, 12.12.2026). alt: „Nicht gemessen: dieser Aufruf unter Windows mit Attrappen im Programmordner. Offen bleibt
    ein Block mit einer Route mit https-Modellziel.“ Gemessen am 13.12.2026 unter Windows 11 in einem Wegwerf-Klon mit dem
    Lieferbau dieses Stands, Route `lokal` mit https-Modellziel:
    - `werkbank-lauf` lädt `secur32.dll` und `sspicli.dll` erst beim ersten https-Abruf der Modellwahl (`GET /v1/models`,
      TLS 1.2), und zwar aus `C:\Windows\System32`, auch wenn gleichnamige Attrappen im Programmordner liegen. Die Pfade
      stammen aus der Modulliste des Prozesses, während die Gegenstelle die Verbindung hielt, und unabhängig davon aus ETW.
    - Keine DLL aus dem Programmordner wurde geladen (0 Marken der Attrappen), es gab keinen Ladeabbruch, und beide DLLs
      stehen nicht in der Liste `KnownDLLs` der Registrierung.
    - Gegenprobe: Ein Programm mit statischem Import lädt eine `sspicli.dll` aus dem eigenen Ordner sonst (Abbruch
      `0xC0000139`). Für `secur32.dll` trennt der Lauf die Härtung nicht vom Lader; belegt ist dort nur die Herkunft aus
      `System32`.
    - Danach endete der Lauf mit 69 `lauf.modellwahl_nicht_geprueft`, weil die Gegenstelle keine Modellliste lieferte; das
      ist die vorgesehene Ablehnung (fail closed).
35. **Zertifikatsspeicher: `My` aus dem Container, geschlossen** (Nachtrag 12.12.2026 „Zertifikatsspeicher der Person“;
    Entscheid des Orchestrators, 13.12.2026: so richtig, weniger Zugriff). alt: „Der Beleg „Öffnen von My aus dem Container
    verweigert“ mit tragender Kontrolle CA steht aus (Nachblock). Ebenso nicht gemessen: das Setzen und Entfernen dieses Baus in
    der VM samt der Prüfung der Schlüssel darunter, etwa unter `Root\ProtectedRoots`.“ Gemessen in der VM am 12.12.2026 mit
    dem Lieferbau dieses Baus:
    - Aus dem AppContainer, mit `NtOpenKey` ohne Kindprozess: Das Öffnen von `My`, `Request`, `AddressBook` und dem
      Elternschlüssel endete mit `0xC0000022`. Die Kontrolle `CA` war lesbar (`0x00000000`).
    - Setzen: Nach Schritt 6d trugen die 6 vorhandenen Speicher den Eintrag `(A;CI;KR;;;<Paket>)`, vererbt an 18 von 19
      Schlüsseln darunter.
    - Entfernen: Nach dem Rückbau, `--schluessel` und dem Entfernen stand der Eintrag auf 0 von 19 Schlüsseln. Elternschlüssel,
      `My`, `Request` und `AddressBook` blieben unverändert.
    - `Root\ProtectedRoots` erbt den Eintrag nicht; die Weitergabe als Person endete dort zweimal mit `0xC0000022`. `copilot`
      braucht ihn nicht: 8 von 9 Ketten wurden gebaut.
    Die Lesart des Schutzes von `ProtectedRoots` klärt Punkt 37.
36. **Exit 101 von `einschluss-loeschen --schluessel`: geschlossen** (Nachtrag 12.12.2026 „Panik und Reihenfolge des
    Rückbaus“). alt: „Die Ursache ist nicht gefunden. Die Datei der Umleitung entstand nicht, obwohl cmd.exe sie vor dem Start
    des Programms anlegt; ob das Programm überhaupt lief, ist offen.“ Geklärt am 14.12.2026 aus dem Code und dem Protokoll der
    VM-Messung: `einschluss-loeschen` lief in dieser Messung nie. Der Exit 101 kam von einer Panik eines Prüfwerkzeugs der
    Messung, nicht vom Produkt. Ursache war eine Namenskollision im Messsatz: Das Hilfsskript, das einen Befehl als SYSTEM
    startet, schrieb seinen eigenen Aufruf in dieselbe Befehlsdatei, die `einschluss-loeschen` starten sollte. Darum entstand
    auch die Datei der Umleitung nicht. Der Bau erreicht über diese Bedingung keinen falschen Weg. Der Fänger aus dem Nachtrag
    (Exit 70 `stelle=panik`) bleibt unabhängig davon bestehen; ein echter Lauf von `einschluss-loeschen` mit festgehaltener
    stderr steht in der nächsten Messung des Rückbaus ohnehin an.
37. **Zertifikatsspeicher: Lesart des Schutzes von `Root\ProtectedRoots`, geschlossen** (aus Punkt 35; Nachtrag 12.12.2026
    „Zertifikatsspeicher der Person“, Punkt 4). alt: „Die Messung der Sicherheitsbeschreibung von `ProtectedRoots` las kein
    geschütztes Bit. Das Produkt beendete 6d trotzdem mit ok. Eine der beiden Lesarten stimmt also nicht.“ Gemessen am
    13.12.2026 in der VM mit roher SDDL vor 6d, nach 6d und nach dem Rückbau:
    - Der Weg des Produkts (die Person, `HKCU`, `KEY_READ`, `GetSecurityInfo` mit Besitzer und DACL) liest `ProtectedRoots`
      zu allen Zeitpunkten als geschützt: Control `0x9004`, DACL `D:P`.
    - `RegGetKeySecurity` auf demselben Griff liest Control `0x8004` ohne das geschützte Bit. Die frühere Messung las über
      `RegGetKeySecurity` (als Administrator mit Sicherungsrecht); daher der Widerspruch. Als Administrator endet
      `GetSecurityInfo` dort mit Fehler 5.
    - Damit stimmt die Lesart des Produkts: `darunter_fertig` überspringt den geschützten Schlüssel, 6d endet zu Recht mit
      ok (18 von 19 Schlüsseln darunter mit Eintrag). Hergeleitet: `GetSecurityInfo` berechnet bei einer gespeicherten
      Sicherheitsbeschreibung in alter Form das Schutzbit aus dem Elternschlüssel. Ein Prüfer des Schutzbits liest es nur
      über `GetSecurityInfo`, nie über `RegGetKeySecurity`.
38. **Exitcode des Ausgangs in der VM** (Nachtrag 12.12.2026 „Stelle in Schritt 7b“, Ergänzung). Nicht gemessen: ein Ausgang,
    der in der VM vor seiner Bereitzeile endet (etwa Schritt 3 ohne eingerichteten Halter), mit `rc=` in der Zeile von `lauf`,
    und ein Ausgang, der bis zur Frist läuft, ohne `rc=`.
39. **Überholt am 15.12.2026** durch den Nachtrag „Eigener Git-Ordner des Agenten“ (OPEN 40 bis 44). Der alte Text: **Git-Ordner eines
    verknüpften Worktrees unter Windows** (Nachtrag 14.12.2026, W3). Die Rechte des Nachtrags sind Annahmen und
    nicht gebaut. Fehlerbild ohne sie: Der Container benennt `worktrees\<name>` um oder ersetzt `config.worktree`, und ein Commit läuft
    ohne Hook; oder eine Sperrdatei bleibt liegen, und jede folgende `git config` scheitert. Entscheidet M-2. Bis dahin startet ein
    Projekt mit Ausfuhrtor unter Windows nicht.
40. **Vier Befehle des normalen Ablaufs nicht gemessen (15.12.2026).** `rebase`, `merge` mit Konflikt, `merge --abort` und `cherry-pick` brachen ab, weil
    der Aufbau der Messung den Index nicht sauber hinterließ. Das ist kein Befund zum Einschluss. Die nächste Messung holt sie mit sauberem Index nach.
41. **Quarantäne und Schatten unter Windows (15.12.2026).** Nicht gemessen: schlechte Bündel ohne Rest bei der Person, der zweite `fetch`, die gepflanzten Schlüssel über den Schatten und ein Objekt mit falschem Inhalt im Bündel.
42. **Welches gepflanzte Programm wirkt (15.12.2026).** Die Kontrolle zeigte eine Marke, aber nicht, von welchem Programm. Die nächste Messung gibt jedem
    Programm eine eigene Marke und eine eigene wirksame Kontrolle.
43. **Gebautes Produkt (15.12.2026).** Der Weg ist gebaut (Nachtrag „Eigener Git-Ordner des Agenten“, „Stand des Baus“), aber kein Punkt ist am gebauten
    Starter gemessen. Darum bleibt ein Projekt mit Ausfuhrtor unter Windows gesperrt (69 `lauf.ausfuhrtor_windows`), bis `win-g-ablauf` und die übrigen Fälle der
    Fallliste in der VM grün sind. Offen sind auch:
    - `einrichtung-pruefen` des Ausfuhrtors endet unter Windows immer mit `et.intern` (gelesen; Vertrag `export-tor`, OPEN 52). Fehlerbild: Jeder Start mit
      Ausfuhrtor endet auch im Prüfbau mit 69, und `win-g-ablauf` kann nicht grün werden.
    - Die Ausgabe von git aus dem kurzen Einschluss kommt über die Standardgriffe des Starters zum Host. Dass Windows sie an den Prozess im Container
      weitergibt, ist hergeleitet. Fehlerbild: „Lauf starten“ sieht keinen Gitlink und hält ein Repo für leer.
    - Der echte Hook des Tors als `.exe` und git mit Terminal im Container (dort: „not in a git directory“).

    alt: „Kein Punkt dieses Nachtrags ist am gebauten Starter gemessen. Offen sind auch der echte Hook des Tors als `.exe` und git mit Terminal im Container
    (dort: „not in a git directory“).“
44. **Eintrag auf den Objekten der Person (15.12.2026).** Zu klären: Wann nimmt das Produkt den Eintrag zurück, wenn mehrere Agenten eines Projekts dasselbe
    Repo nutzen? Fehlerbild: Das Ende eines Agenten nimmt einem anderen die Objekte, oder der Eintrag bleibt für immer stehen.
    Stand des Baus: Die SID gehört zum Arbeitsordner, und jeder Agent hat einen eigenen; das Zurücknehmen trifft darum keinen anderen Agenten (hergeleitet).
    Zurück nimmt den Eintrag `einschluss-loeschen <arbeitsordner>` und ein Start ohne die Zustimmung `erlaubt`. Offen bleibt die Form `--schluessel`: Ohne
    Ordner findet sie den Agenteneintrag nicht, und der Eintrag bleibt am Objektordner stehen, für eine SID ohne Profil.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `agent-workbench` `brain` `pi` `wb-stelle`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
