# Vertrag Halter: Schlüssel außerhalb der Sitzung, Windows, Linux und macOS (Fassung 1)

Stand 20.11.2026, Variante B (M3/M4 der Meilensteinplanung); erweitert um Linux
und macOS (Projektentscheid, 20.11.2026). Windows ist das Hauptsystem und hat den vollen Umfang. Die Schnittstelle ist auf
allen drei Systemen gleich; Unterschiede stehen nur in Abschnitt 2.
Grundlage: der Halterentwurf (mit Nachträgen Projektentscheid, 18.11.2026), der Entwurf zur Freigabe von MCP-Servern,
der Probenplan der Windows-Plattform (Frage 1 Named Pipe, Frage 3 Geheimnisort) und die Anforderungen A14, A93, A105, A106,
A115, A116. Vorlage für die Zusagen waren die Halter des alten Stacks (`the previous implementation`, Abschnitte 7 und 11;
`the previous implementation`).

**Nachtrag B05 (23.11.2026, Projektentscheid, 23.11.2026):** Der Token der Copilot CLI liegt ab Schritt I nur
beim Halter (Befund B05, A93). Dafür gilt: eigener Halter-Prozess auch unter Linux (Abschnitt 2.3), neue Art
`anmeldung.*` im Bereich `person` (Abschnitt 4), Feld `abfrage` und engere Körpergrenze in `modell.aufruf`, die neuen Ops
`modell.strom` (WebSocket) und `modell.suche`, Pfadprüfung im Halter, Antwortköpfe nach Sperrliste, `identity` an jedem
Modellziel und Fristen zum Ziel. Den Gegenpart regelt Vertrag 8 (`rust/spec/modellweg/`, Abschnitt 5).
Was sich gegenüber dem Stand vom 22.11. ändert, steht an der Stelle mit „alt → neu“.

**Nachtrag Anmelden und Paket (23.11.2026):** Anmelde- und Paketvertrag tragen die Pfade nach
(`rust/spec/anmelden/README.md`, Nachtrag Halter; `rust/spec/paket/README.md`, Nachtrag Halter). Hier ändern sich der Ort der
Ablage unter Linux (fester Pfad aus `passwd` statt `$XDG_STATE_HOME`), die Regeln für ihre Ebenen, die Form einer Datei der
Ablage, Abschnitt 13 und die OPEN 18 und 21.

**Nachtrag Rolle aus der Gruppe (25.11.2026, Projektentscheid, 25.11.2026):** Unter Linux folgt die Rolle eines Peers aus
seiner effektiven gid (`SO_PEERCRED`), nicht mehr aus `/proc/<pid>/exe`. Das Rollenprogramm der Brücke trägt dafür setgid mit
der Systemgruppe `wb-bruecke`; `halter.json` ordnet jeder Rolle eine Gruppe zu (Abschnitt 2.3a, Schema `$defs/konfig`). Kein Konto
aus `konten` darf Mitglied einer Rollengruppe sein. Anlass (gemessen am Bau, Ergebnis des Halter-Baus vom 25.11.2026): Der Modellweg
setzt `PR_SET_DUMPABLE 0`; danach liest der Halter `/proc/<pid>/exe` nicht, und die Brücke bekam nie ihre Rolle. Es ändern sich
die Abschnitte 2.1, 2.3, die Tabelle am Ende von 2.4, 9, 11 (L3, neu L10), 12, 13 und die OPEN 3, 18 und 21; neu sind Abschnitt 2.3a
und die Fälle der Form `konfig`.

**Nachtrag Socket, vorhanden nach Ziel und Kette (25.11.2026, Entscheide des Vertragsinhabers, 25.11.2026):** Unter Linux liegt
der Socket immer unter `/run/user/<uid>`, nie unter `$XDG_RUNTIME_DIR` (Abschnitt 2.3, Fund F17). `schluessel.vorhanden` nimmt
genau eines von `name` oder `ziel`; nach `ziel` fragt nur die Rolle `bruecke` (Abschnitte 2.1, 4 und 7). `kopf` ist ein Objekt;
der Vertrag nennt das als Zusage (Abschnitt 4). Ein Treffer der Leck-Sperre schreibt die Kettenzeile `halter.leck_gesperrt`
(Abschnitt 9, Fund F4). Abschnitt 13 nennt 31 verbotene Kopfnamen wie Abschnitt 4. Es ändern sich die Abschnitte 2.1, 2.3, 4,
7, 9, 10, 12, 13 und OPEN 2; neu sind neun Fälle zu `schluessel.vorhanden`.

**Nachtrag N1 (25.11.2026, Entscheid der Leitung nach der zweiten Sicherheitsprüfung):** Am Modell-Host stehen nur genaue
Pfade (Abschnitt 4); jeder abgelehnte Pfad schreibt eine Kettenzeile `halter.pfad_verboten` mit Methode und Pfad (Abschnitt 9).
Es ändern sich die Abschnitte 4, 9, 12, 13 und OPEN 2; neu sind vier Fälle.

**Nachtrag Erststart (25.11.2026, Entscheid der Leitung zum ersten echten Start):** Am Modell-Host gelten beim ersten Start nur
`GET /models` und `POST /chat/completions` (Erststart-Profil, `rust/spec/einstellungen/erststart.json`). Für jeden weiteren Pfad
misst der Halter vor der Freigabe die Form der Antwort: Hinter dem Schalter `erststart_antwortform` eines Ziels schreibt er für genau
die genannten Regeln die Feldnamen der JSON-Antwort in eine Journalzeile, Werte nur von zwei Feldern (Nachtrag Werte der Antwortform) (Abschnitt 4, „Antwortform im Erststart“). Es
ändern sich die Abschnitte 2.3a, 4, 8, 9, 12 und 14 (neu OPEN 24 und 25); neu sind sieben Anfragen und sieben Fälle der Form
`konfig`. Kein bestehender Fall und keine Erwartung ändern sich.

**Nachtrag Werte der Antwortform (Projektentscheid, 26.11.2026):** Das Konto bietet ein fest gewähltes Modell
womöglich nicht an, und `auto` bleibt gesperrt (`POST /auto` trägt ein `access_token`). Darum nennt die Zeile der Antwortform
zusätzlich die Werte genau zweier Felder: `data[].id` aus `GET /models` und `error.code` aus einer Fehlerantwort, nur in Wortform
und nie tokenähnlich (Abschnitt 4, „Antwortform im Erststart“, Punkt „Werte“). Es ändern sich die Abschnitte 4 und 8; kein Fall
der Formen `anfrage`, `antwort` und `konfig` ändert sich.

**Nachtrag Effort und Modellliste (Entscheid des Orchestrators, 27.11.2026):** Ein Chat-Aufruf des Erststarts endete mit 400
`invalid_reasoning_effort`, und weder die Anfrage noch die Modellliste zeigten den Grund. Darum nennt die Zeile der Antwortform
zusätzlich den Effort der Anfrage und, bei `GET /models`, je Modell `policy.state`, `capabilities.supports.reasoning_effort` und
`model_picker_enabled`.
Diese Werte werden nie abgeschrieben: Jeder wird auf eine feste Liste abgebildet, jeder andere vorhandene Wert heißt `anderer`
(Abschnitt 4, „Antwortform im Erststart“, Punkt „Effort und Modellliste“). Es ändert sich Abschnitt 4; kein Fall der Formen
`anfrage`, `antwort` und `konfig` ändert sich.

**Nachtrag Modellliste ablegen (Entscheid des Orchestrators, 28.11.2026; Vertrag `modellwahl`, Abschnitt 9):** Der Halter misst
`GET /models` des Ziels von copilot immer, nicht nur hinter dem Schalter `erststart_antwortform`, und legt die Liste des Vertrags
`modellwahl` und „zuletzt angefragt“ als Dateien in `halter/modellwahl/` ab (Abschnitt 4, Punkt „Modellliste ablegen“). Der Satz
„der Halter speichert sie nicht“ entfällt. Es ändern sich die Abschnitte 2.3, 4, 9 und 14; kein Fall der Formen `anfrage`,
`antwort` und `konfig` ändert sich.

**Nachtrag Eigene Abfrage (Entscheid des Orchestrators, 29.11.2026; Vertrag `modellwahl`, Abschnitt 3):** Die erste Messung der Liste
darf nicht an einem Start der CLI hängen. Der Halter fragt darum `GET /models` selbst ab, nach einer Anmeldung und wenn keine
gültige Liste vorliegt, mit einer Begrenzung gegen Schleife und Last (Abschnitt 4, Punkt „Eigene Abfrage“). Der Satz „Der Halter
fragt nie selbst ab“ entfällt. Es ändern sich die Abschnitte 4, 7, 9 und 14 (OPEN 26 (a)); kein Fall der Formen `anfrage`,
`antwort` und `konfig` ändert sich.

**Nachtrag Liste je Ziel (Entscheid des Orchestrators, 29.11.2026; Vertrag `modellwahl`, Abschnitt 1, „Ort“):** Jedes Ziel mit
`anmeldung.copilot` bekommt seine eigene Liste und seine eigene Datei „zuletzt angefragt“, eine Datei je Harness und Ziel
(`copilot-<ziel>.json`, `copilot-<ziel>.zuletzt.json`). Der Halter fragt jedes solche Ziel selbst ab, je Ziel mit eigenem Plan.
Grund: Das Erststart-Profil hat zwei Modell-Hosts mit `anmeldung.copilot` (`api.individual.githubcopilot.com`,
`api.business.githubcopilot.com`); mit einer Datei für beide ersetzte die spätere Messung die frühere, und die eigene Abfrage fragte
gar nicht. Es ändern sich die Abschnitte 4, 7 und 9; kein Fall der Formen `anfrage`, `antwort` und `konfig` ändert sich.

**Nachtrag Halter unter Windows (Entscheide des Orchestrators, 01.12.2026; Plan „Halter unter Windows“, Variante D):** Unter
Windows ist der Dienstteil des Modellwegs `NT SERVICE\wb-modellweg` **Vertreter**: Er nennt in jeder Anfrage das Konto, das er an
seiner eigenen Pipe gemessen hat, und der Halter nimmt nur Konten aus `konten` an (W1). Unter Windows gilt damit der Satz „Eine
Brücke als Vertreter gibt es in Fassung 1 nicht“ nicht mehr (alter Text in Abschnitt 2.1); die Rolle `bruecke` ist dort nicht mehr
auf Geheimnisse im Bereich `maschine` begrenzt. Die Teilung des Modellwegs nach B1 bis B4 (Projektentscheid, 21.11.2026) bleibt; W1
nennt ihre Aufhebung nur als Folge der verworfenen Variante K (OPEN 33). Einen
Lauf-Schein gibt es dafür nicht; die Bindung ist die gemessene SID am Eingang des Dienstteils (W1b, OPEN 17). Die Person übergibt
ihre Anmeldung über die neue Op `anmeldung.uebergeben` (W2). Die Pipe hat 64 Instanzen und eine Grenze von 16 Verbindungen je SID
einer Person (W4). Neu ist Abschnitt 2.2a mit Form und Rechten von `halter.json`, Ablage, Kette, Modellliste, Ereignisprotokoll,
Dienstrahmen, Speicherabbild (W7), Entfernen (W8) und DACL statt DPAPI (W9). Es ändern sich die Abschnitte 2.1, 2.2, 3, 4, 5, 7, 9,
11, 12, 13 und die OPEN 6, 17 und 19; neu sind die Stufen 2a und 15a mit den Codes `halter.zu_viele` und `halter.vertreter`, die
OPEN 27 bis 36, das Schema `$defs/konfig_windows`, das Feld `konto` und die Fälle in `faelle-ausstehend/` (Abschnitt 12). alt: „Gebaut ist
davon nichts; die Fälle liest erst der Bau unter Windows.“ neu: Gebaut ist der Start (Nachtrag Start unter Windows, nächster Absatz).

**Nachtrag Start unter Windows (01.12.2026; Entscheid des Orchestrators, 01.12.2026, zu OPEN 31; Plan „Halter unter Windows“, Schritt
H-W3):** Der Halter baut für Windows und prüft dort die Schritte 0 bis 4 des Starts (Abschnitt 2.2a, „Stand des Baus“). Die 14 Fälle der
Form `konfig` unter Windows (`kw-*`) liegen jetzt in `faelle/` (Abschnitt 12). Abschnitt 2.2 nennt für die Ablage einen Eintrag des
Dienstkontos statt zweier (OPEN 31, geschlossen). Neu sind OPEN 37 bis 40. Server, Rollen aus SIDs, Ereignisprotokoll und Dienstrahmen
sind nicht gebaut.

**Nachtrag Server unter Windows (01.12.2026; Entscheide des Orchestrators, 01.12.2026, zu OPEN 30, 35, 39 und 40; Plan „Halter unter
Windows“, Schritt H-W4):** Nach Schritt 4 läuft unter Windows der Server über die Pipe (OPEN 40 geschlossen). Gebaut sind die Rolle aus der
SID mit `appcontainer_sid` `null`, die Vertreter-Regel (Stufe 15a, Feld `konto`), die Grenze von 16 Verbindungen je SID einer Person
(Stufe 2a), `anmeldung.uebergeben` mit der Kettenzeile `halter.anmeldung_uebergeben`, die Ablage je Konto, die Kettendateien mit eigener
Liste (OPEN 39 geschlossen), die Modellliste je Ziel und Konto und die eigene Abfrage je Konto (OPEN 35 geschlossen; OPEN 30 zum Teil).
Die 19 Fälle aus `faelle-ausstehend/` liegen jetzt in `faelle/` (Abschnitt 12). Ereignisprotokoll und Dienstrahmen sind weiter nicht
gebaut; die Zeilen gehen auf die Fehlerausgabe (OPEN 34), das Haltesignal ist eine Naht ohne Auslöser (OPEN 41). Neu sind OPEN 41 bis 44.
Stand des Baus: Abschnitt 2.2a.

**Nachtrag Gateway-Schlüssel im Halter (Entscheid des Orchestrators, 18.12.2026; Vertrag 8, Abschnitt 5.2 und Teil E):** Der
Schlüssel des OpenAI-kompatiblen Gateways der Firma liegt beim Halter wie die anderen Schlüssel, nicht mehr in einer Datei der
Person. Er ist ein Geheimnis **der Person**, Art `anmeldung.gateway` im Bereich `person`, mit denselben Regeln wie
`anmeldung.copilot`: der Halter setzt ihn nur bei `modell.aufruf` und `modell.strom` der Rolle `bruecke` ein, nur für das Ziel, dessen
`schluessel` ihn nennt, und nur für das Konto des Aufrufers (Stufen 16 und 17). Grund: Die Firma gibt einen persönlichen
Bearer-Zugang je Person aus, keinen Rechner- oder Sammelschlüssel; der Bereich `maschine` (`modell.*`) wäre ein solcher. Das Ziel
des Gateways in `halter.json` ist ein gewöhnliches Ziel: `host` und `port` aus dem `ziel` der lokalen Route, `tls` `true`,
`praefix` der Pfad des `ziel` vor `/v1` (leer, wenn es keinen gibt), `kopf` `authorization`, `vorsatz` `Bearer `, `schluessel`
`anmeldung.gateway`, `pfade` genau `GET /v1/models` und `POST /v1/chat/completions`. Wer `halter.json` schreibt und wie der Wert in
die Ablage kommt, regelt der Paketvertrag (Nachtrag Gateway-Schlüssel) und der Anmelde-Vertrag (`werkbank-anmelden gateway`, Wert
von stdin, nie in argv). Neu sind außerdem:
- **Eigene Abfrage auch für das Gateway** (Abschnitt 4, Punkt „Eigene Abfrage“, Ziele): Ein Ziel mit `anmeldung.gateway` und einer
  Regel, die `GET /v1/models` deckt, fragt der Halter wie ein Ziel von copilot selbst ab, mit derselben Begrenzung, derselben Regel
  „Nach `nicht_berechtigt`“ und demselben Ort; die Liste heißt `pi-<ziel>.json` (Vertrag `modellwahl`, Abschnitt 3) und hat die
  Form einer lokalen Messung (`harness` `pi`, `anbieter` `wb-lokal`, `quelle` `lokal-v1-models`, ohne `efforts`). Grund: „Lauf
  starten“ hat die Rolle `bruecke` nicht (sie kommt aus der Gruppe `wb-bruecke`), und kein Schlüssel soll in `lauf` liegen.
- **Zwei Codes für TLS zum Ziel** (Abschnitt 7, Zeilen 28b und 28c): `halter.ziel_tls_kette`, wenn die Kette zu keiner Wurzel des
  Truststores des Systems führt, und `halter.ziel_tls_name`, wenn das Zertifikat den Host des Ziels nicht nennt. Jeder andere
  Fehler der Verbindung bleibt `halter.ziel_fehler`. Die Prüfung selbst ändert sich nicht: `native-tls` mit den Vorgaben, nie
  abgeschaltet. Die Unterscheidung gilt unter Linux (Text von OpenSSL); unter Windows und macOS bleibt `halter.ziel_fehler`.
alt: Der Schlüssel des Gateways lag als `/var/lib/werkbank/<nutzer>/modellweg.schluessel` bei der Person, und Punkt 16 der OPEN
sah für Betriebsart 1 den Bereich `maschine` (`modell.<ziel>`) vor. Es ändern sich die Abschnitte 4 und 7 und OPEN 16.

Der Vertrag steht vor dem Code. Dieser Stand enthält die sichtbaren Fälle. Verdeckte Fälle und Mutanten folgen mit dem
Bau. Was nur auf einem System prüfbar ist, steht als Außentest in Abschnitt 11: W für die Windows-VM, L für den Linux-Baurechner, M für
den Mac.
„Gemessen“ heißt hier: in einer genannten Messung belegt (Windows-Probe 18.11., Mac 14.11., Tür-Dienst-Lauf 2). Alles
andere ist festgelegt oder hergeleitet.

## Dateien

| Datei | Zweck |
|---|---|
| `README.md` | dieser Vertragstext |
| `halter.schema.json` | Form als JSON Schema 2020-12: `$defs/anfrage`, `$defs/antwort`, `$defs/schein`, `$defs/konfig` (`halter.json` unter Linux, Nachtrag Rolle aus der Gruppe), `$defs/konfig_windows` (`halter.json` unter Windows, Abschnitt 2.2a) |
| `faelle-ausstehend/<name>.json`, `erwartet-ausstehend/<name>.json` | Fälle in derselben Form für Teile, die noch nicht gebaut sind (Nachtrag Halter unter Windows): `anmeldung.uebergeben` und die Vertreter-Regel (alt: auch `halter.json` unter Windows; diese Fälle liegen seit dem Nachtrag Start unter Windows in `faelle/`). `pruefen.py` prüft sie; `rust/crates/halter/tests/faelle.rs` liest nur `faelle/`. Mit dem Bau wandern sie nach `faelle/`. Heute leer: Alle Fälle liegen seit dem Nachtrag Server unter Windows in `faelle/` |
| `faelle/<name>.json` | `beschreibung`, `form` (`anfrage`, `antwort` oder `konfig`), die Zeile als `text` (UTF-8), `b64` (rohe Bytes) oder `erzeugt` (lange Zeile aus Füllbytes); bei `anfrage` die Lage des Halters als `lage`; bei `konfig` der Text von `halter.json` als `text` und die `umgebung` des Starts (`uid`, `group`, `passwd`, Abschnitt 2.3a) |
| `erwartet/<name>.json` | `{"gueltig": true}` oder `{"gueltig": false, "code": "halter.<code>"}`; bei Antworten `antwort.form` für eine Zeile, die der Halter nie senden darf; bei `konfig` nur `halter.konfig` (Start Schritt 2, Exit 78) |
| `bau-faelle.py` | erzeugt `faelle/` und `erwartet/` |
| `pruefen.py` | prüft die Fälle (Abschnitt 12) |
| `werkzeug.py` | strenges JSON-Lesen, RFC 8785, Ed25519 nach RFC 8032 (nur Standardbibliothek) |
| `macos/` | Teil macOS Schritt II (Nachtrag macOS Schritt II, Abschnitt 2.4): eigener Vertragstext, Fälle `macos-*`, `bau-faelle.py` und `pruefen.py`; `tests/faelle.rs` liest den Ordner nicht |

**Kennung** heißt wie in den Verträgen 1 bis 5: Text der Form `^[a-z0-9][a-z0-9._-]{0,63}$`.

## 1. Zweck und Grenze

Der Halter hält Schlüssel und Tokens außerhalb jeder Agentensitzung. Er gibt nie einen Wert heraus. Er führt nur aus:
einen Modellaufruf mit dem Schlüssel des Ziels, einen MCP-Aufruf mit dem Token des Menschen. Ein Agent erreicht ihn nie.

Begriffe:

- **Halter:** der Prozess `wb-halter`. Unter Windows ein Dienst je Maschine unter eigenem Dienstkonto (Projektentscheid
  18.11.2026: ein festes Konto je Maschine; die Trennung der Läufe macht die Prozessgrenze, nicht ein Konto je Lauf).
  Unter Linux und macOS in Fassung 1 ein eigener Prozess der Person außerhalb des Einschlusses (Abschnitt 2), nie ein
  Teil des Modellwegs.
- **Hub:** der MCP-Hub, ein eigener Prozess je Sitzung. Er ist **nicht** Teil des Halters (Festlegung;
  Projektentscheid, 20.11.2026). Er spricht mit dem Halter nur über die Op `mcp.aufruf` und `schluessel.vorhanden`.
- **Brücke:** der Modellweg, der die Anfrage des Agenten mit Lauf-Schein annimmt (A121), sie prüft und mit `modell.aufruf`
  oder, für eine Umstellung auf WebSocket, mit `modell.strom` an den Halter gibt. Den Schlüssel setzt der Halter ein; die
  Brücke kennt ihn nie. Nach einem Lauf ruft sie `modell.suche` (Vertrag 8, Abschnitt 9a).
- **Oberfläche:** das Programm, in dem der Mensch einen Token eingibt, wechselt oder löscht (`schluessel.setzen`,
  `schluessel.loeschen`).
- **Stelle:** die Entscheidungsstelle. Sie stellt den Einmal-Schein aus und den Menschen-Nachweis.
- **Geheimnis:** ein Schlüssel, Token oder Passwort. Es hat einen **Namen** (Abschnitt 4) und einen **Bereich**: `maschine`
  für `modell.*`, `person` für `anmeldung.*`, `mcp.*` und `mail.*`. Ein Geheimnis im Bereich `person` gehört genau einem
  Konto. Über `schluessel.setzen` gesetzt, trägt es das Pseudonym der Person (`ps_<32 hex>`).
- **Anmeldung:** ein Geheimnis `anmeldung.<ziel>`, der Token einer Person für ein Modellziel, etwa der Token der Copilot
  CLI aus dem Gerätefluss (Nachtrag B05). alt: Modellziele hatten nur `modell.*` im Bereich `maschine`. neu: Ein Modellziel
  nennt in `halter.json` entweder ein `modell.*` oder ein `anmeldung.*`. Grund: Der Token gehört einer Person; als
  `maschine` könnte unter Windows jede Person der Maschine mit ihm arbeiten, und `schluessel.setzen` wäre nach Stufe 13 nie
  möglich.
- **Konto:** das gemessene Konto des Aufrufers, unter Windows die SID, unter Linux und macOS die uid.

Nicht in diesem Vertrag: die Ops der Stelle (`mcp.anfrage`, `mcp.freigeben`, `mcp.ausgefuehrt`), die Form des
Menschen-Nachweises, der Weg Agent → Brücke (A121), Einschluss und WFP (A03, A122), die Ansicht der Freigaben (A105 Punkt 6).

## 2. Plattform

Anfragen, Antworten, Codes, Prüfreihenfolge und die Zusagen aus Abschnitt 8 sind auf Windows, Linux und macOS gleich.
Dieser Abschnitt nennt nur, was je System anders ist: Konto, Ablage, Transport, Peer-Messung und Vorbelegung. Windows ist
das Hauptsystem und hat den vollen Umfang.

### 2.1 Gemeinsam

**Kanal aus `peerkanal`.** Endpunkt, Vorbelegungssperre, Peer-Messung und die Prüfung des Halters durch den Client kommen
aus der gemeinsamen Bibliothek `peerkanal` (Vertrag `rust/spec/peerkanal/`; Hinweis
20.11.2026). Der Halter hat keine eigene Pipe- oder Socket-Prüfung. Er übergibt nur Parameter (Kanalname, zugelassene
Konten, Zahl der Instanzen, Rechte) und entscheidet über die Zulassung aus dem Peer-Wert. Die Mechanismen in den Abschnitten
2.2 bis 2.4 sind darum Anforderungen an `peerkanal`, kein Code des Halters. Der Halter liest diese Felder des Peer-Werts
(Feldnamen wie in `rust/spec/peerkanal/README.md`, Abschnitt „Peer“, Stand vom 20.11.2026):

| Feld | Windows | Linux | macOS | wofür im Halter |
|---|---|---|---|---|
| `sid` | Konto (SID aus `TokenUser` des impersonierten Tokens) | `null` | `null` | Konto und Rolle |
| `uid` | `null` | Konto (`SO_PEERCRED`) | Konto (`LOCAL_PEERCRED`) | Konto |
| `gid` | `null` | Rolle: die effektive gid aus `SO_PEERCRED` ist die gid einer Rollengruppe (2.3) | nicht benutzt | Rolle unter Linux |
| `appcontainer_sid` | muss `null` sein | — | — | Agent abweisen |
| `eingeschraenkt` | muss `false` sein (die Bibliothek weist Restricting SIDs schon selbst ab) | — | — | Agent abweisen |
| `programm` | nicht benutzt (für den Halter `null`, siehe 2.2) | Messwert für das Protokoll, keine Rolle | nicht benutzt | nur unter Linux, nur als Messwert |
| `signatur` | — | — | Rolle: `{kennung, team_id, gueltig}` eines Rollenprogramms, `gueltig` `true` | Rolle unter macOS |
| `sandbox` | — | — | muss `false` sein | Agent abweisen |
| `pid`, `startzeit` | nicht benutzt | Lebensprüfung (pidfd) und Protokoll, keine Rolle | nicht benutzt | — |
| `im_job` | nicht benutzt | nicht benutzt | nicht benutzt | — |

alt (Linux): `gid` nicht benutzt; `programm` gab die Rolle („genau ein Rollenprogramm“); `pid` und `startzeit` nicht benutzt. neu: Die
Rolle folgt aus `gid`; `programm` ist nur noch ein Messwert; pid und Startzeit dienen der Lebensprüfung. Grund (Projektentscheid,
25.11.2026): Ein Rollenprogramm mit `PR_SET_DUMPABLE 0` (der Modellweg schirmt sich so ab) zeigt dem Halter kein `programm`; die gid
übersteht das Abschirmen, weil `SO_PEERCRED` sie beim `connect` festhält.

Die Prozessbindung (pidfd, Audit-Token) leistet `peerkanal` selbst; der Halter verlangt sie, liest aber kein Feld dazu. Die
Server-Prüfung im Client liefert `peerkanal` unter Windows am Besitzer der Pipe-Instanz (gleich der SID von
`NT SERVICE\wb-halter`), nicht über `GetNamedPipeServerProcessId` (A115). Das ist in `peerkanal` vom 20.11.2026 so festgelegt;
OPEN 10 ist damit aufgelöst. Fehlt ein Feld, das der Halter für die Rolle braucht, antwortet er `halter.peer`.

**Rolle.** Aus dem Peer-Wert folgt ein **Konto** und eine **Rolle**. Unter Windows folgt die Rolle aus der SID (2.2),
unter Linux aus der effektiven `gid` (2.3; alt: aus `programm`), unter macOS aus `signatur`. Einen Rückfall auf eine andere
Quelle gibt es nicht. Scheitert die Messung oder passt keine Rolle, antwortet der Halter
`halter.peer` und schließt die Verbindung. Die Peer-Messung ist die zweite Sperre; die erste ist für Schreibaufrufe der
Schein und für `setzen` und `loeschen` der Menschen-Nachweis.

| Rolle | erlaubte Ops |
|---|---|
| `hub` | `schluessel.vorhanden`, `mcp.aufruf`, `mcp.liste` (Abschnitt 15.4) |
| `bruecke` | `schluessel.vorhanden`, `modell.aufruf`, `modell.strom`, `strom.teil`, `strom.ende`, `modell.suche`, `git.aufruf` (Nachtrag git-Adapter) |
| `oberflaeche` | `schluessel.vorhanden`, `schluessel.setzen`, `schluessel.loeschen`, `anmeldung.uebergeben` |

alt: `bruecke` durfte `schluessel.vorhanden` und `modell.aufruf`. neu: dazu `modell.strom` mit `strom.teil` und
`strom.ende` sowie `modell.suche` (Nachtrag B05). alt: `oberflaeche` ohne `anmeldung.uebergeben`. neu: dazu die Übergabe einer
Anmeldung (Abschnitt 4; Entscheid des Orchestrators, 01.12.2026, W2).

`schluessel.vorhanden` mit dem Feld `ziel` ist nur der Rolle `bruecke` erlaubt; `hub` und `oberflaeche` fragen weiter mit
`name`. Eine andere Rolle mit `ziel` bekommt `halter.rolle` (Stufe 7, Nachtrag Socket, vorhanden nach Ziel und Kette).

Ein Geheimnis im Bereich `person` trägt das Konto und das Pseudonym der Person, die es gesetzt hat. `mcp.aufruf` sucht es
nach Name und `person` (Stufe 16). Ein Aufrufer erreicht nur Geheimnisse seines eigenen Kontos (Stufe 17). Ausnahme ist ein
**Vertreter**: unter Windows der Hub unter eigener Dienst-SID (2.2), der für die Person seiner Sitzung handelt. Ein
Geheimnis im Bereich `maschine` setzt der Halter nur bei `modell.aufruf` und `modell.strom` ein, und nur für das Ziel, dem
es in `halter.json` zugeordnet ist. Ein Geheimnis `anmeldung.*` setzt er nur dort ein, und nur wenn es dem Konto des
Aufrufers gehört; er sucht es nach Name und Konto, ohne Pseudonym (Stufen 16 und 17).

**Brücke als Vertreter unter Windows (Nachtrag Halter unter Windows; Entscheid des Orchestrators, 01.12.2026, W1, Variante D).**
alt: „Eine Brücke als Vertreter gibt es in Fassung 1 nicht (OPEN 19).“ neu: Unter Windows ist der Dienstteil des Modellwegs
(`NT SERVICE\wb-modellweg`, Rolle `bruecke`, Abschnitt 2.2) Vertreter für Geheimnisse der Art `anmeldung`. Regeln:

1. Der Dienstteil nennt in jeder Anfrage `schluessel.vorhanden`, `modell.aufruf`, `modell.strom` und `modell.suche` das Feld
   `konto`: die SID, die er selbst an seiner Pipe `\\.\pipe\wb-modellweg` aus dem impersonierten Token des Prüfteils gemessen hat
   (`rust/spec/modellweg/README.md`, Abschnitt 17a.3). Nie ein Wert aus einer Angabe des Prüfteils oder des Agenten.
2. Der Halter nimmt `konto` nur an, wenn es als Schlüssel in `konten` von `halter.json` steht (Abschnitt 2.2a). Fehlt `konto` bei
   einem Vertreter oder steht es nicht in `konten`, antwortet er `halter.vertreter` (Stufe 15a).
3. Für den Vertreter gilt `konto` in den Stufen 16 und 17 als Konto des Aufrufers: Ein `anmeldung.*` setzt der Halter nur ein,
   wenn es diesem Konto gehört. `schluessel.vorhanden` antwortet für dieses Konto, nicht mehr immer `false`.
4. `konto` darf nur ein Vertreter der Rolle `bruecke` senden. Jede andere Rolle und eine Brücke, die kein Vertreter ist (Linux und
   macOS in Fassung 1), bekommt für eine Anfrage mit `konto` `halter.rolle` (Stufe 7), wie bei `ziel` in `schluessel.vorhanden`.
5. Ein Geheimnis im Bereich `maschine` (`modell.*`) setzt der Halter für den Vertreter wie bisher ein; `konto` ändert daran nichts,
   muss aber auch dort stehen (Regel 2).
6. Einen Lauf-Schein gibt es dafür nicht (Entscheid des Orchestrators, 01.12.2026, W1b). Die Bindung ist die gemessene SID am Eingang
   des Dienstteils. Der Schein kommt mit Vertrag 7 (OPEN 17).

Grund (W1): Mit der verworfenen Variante K bekäme ein Prozess der Person die Rolle `bruecke`. Dann könnte jeder Prozess der Person
außerhalb des Einschlusses am Halter Modellaufrufe machen, an der Brücke und ihrer Routensperre vorbei; unter Linux verhindert das
setgid `wb-bruecke`. Unter D bleibt die Rolle an einer Dienst-SID, die die Person nicht annehmen kann (Außentest W9 gilt sinngemäß).
Grenze (hergeleitet): Ein fehlerhafter Dienstteil könnte mit dem Token einer anderen Person aus `konten` arbeiten, wie der Hub als
Vertreter (Abschnitt 2.2, „Grenze“). Auf einer Maschine mit einer Person gibt es keine andere Person. Unter Linux und macOS bleibt es
in Fassung 1 beim alten Satz: Dort trägt die Brücke die Kennung der Person, und es gibt keinen Vertreter der Rolle `bruecke`.

**Gleiche Kennung.** Läuft der Halter unter der Kennung der Person (Linux und macOS in Fassung 1), gilt zusätzlich:
Er startet keinen lokalen MCP-Server mit Token in der Umgebung, weil Prozesse derselben Kennung diese Umgebung lesen
(gemessen am Mac 14.11.: `ps eww` zeigt sie bei jedem Prozess, der kein Plattform-Binary ist, auch nach `unsetenv`;
gemessen unter Linux im Tür-Dienst-Lauf 2: `/proc/<pid>/environ` ist für denselben Nutzer lesbar). `halter.json` darf
dort keinen solchen Server führen; sonst endet der Start mit Exit 78. Remote-Server mit Token, den der Halter beim
Aufruf einsetzt, gehen überall. Der Prüfbefehl des Halters nennt den Zustand „Schlüssel für Prozesse der Person außerhalb des Einschlusses erreichbar“ ausdrücklich. Eine Warnmaske gibt es nicht.

**Start und Exitcodes.** Beim Start prüft der Halter in dieser Reihenfolge. Die erste Verletzung beendet ihn. Er schreibt
genau eine Zeile `<code>: <grund>` (ASCII, höchstens 200 Byte) ins Ereignisprotokoll (Windows), ins Journal (Linux) oder
ins Unified Log (macOS), ohne Pfad, Inhalt oder Geheimnis. Ausnahme (Nachtrag 1 zum Entscheid des Orchestrators, 28.11.2026):
Bei `halter.ablage_rechte` hängt unter Linux die Abhilfe `; Abhilfe: chmod g-w <pfade>` mit Pfaden der Ablage-Kette an
(Abschnitt 2.3, Punkt „Abhilfe in der Zeile“). Unter Windows ist der Exitcode der dienstspezifische Exitcode
(`dwServiceSpecificExitCode`), sonst der Exitcode des Prozesses.

| Schritt | Prüfung | Exit, Code, Grund |
|---|---|---|
| 0 | Linux und macOS: Abschirmung gegen ein Kernabbild (`kernabbild::abschirmen`, siehe unten); Windows: `DumpCount` 0 unter `LocalDumps\wb-halter.exe` (Abschnitt 2.2a, „Speicherabbild“) | 5, `halter.kernabbild`, `Kernabbild nicht abschirmbar` |
| 1 | Aufruf ohne Argumente außer dem Dienstnamen | 64, `halter.aufruf`, `falscher Aufruf` |
| 2 | `halter.json` lesbar, gültig, geschlossene Form, auf Linux und macOS ohne lokalen Server mit Token, auf Linux root-eigen und für die Person nicht schreibbar (2.3), auf Linux jede Rollengruppe aufgelöst und ohne Konto aus `konten` (2.3a; Nachtrag Rolle aus der Gruppe); auf Windows mit den Rechten aus 2.2a und jeder Dienstname der Rollen zu einer Dienst-SID aufgelöst (2.2a; Nachtrag Halter unter Windows) | 78, `halter.konfig`, `Konfiguration ungueltig` |
| 3 | Ablage mit den Rechten der Plattform | 78, `halter.ablage_rechte`, `Ablage hat falsche Rechte` |
| 3 (Kette) | Linux und Windows: Ordner der Kette `halter/protokoll` angelegt oder vorhanden, kein Verweis, eigene Kennung, genau 0700 (Windows: Regel aus 2.2a), eine Probedatei anlegbar und löschbar, jede Datei `halter*.jsonl` gewöhnlich, eigen und für den Halter schreibbar (2.3, „Kette“; Entscheid des Orchestrators, 28.11.2026; Windows: Nachtrag Halter unter Windows) | 78, `halter.kette_rechte`, `Kette nicht schreibbar` |
| 4 | Endpunkt exklusiv angelegt (Pipe oder Socket) | 74, `halter.pipe_belegt`, `Endpunkt schon belegt` |
| jeder | unerwarteter Fehler | 70, `halter.intern`, `interner Fehler` |

Erst nach Schritt 4 ist der Halter bereit. Der Startzeitpunkt (`start_ms`) gilt für Abschnitt 6. Unter Linux und macOS
schirmt sich der Halter als Schritt 0, vor Schritt 1 und vor jedem Lesen, über das Crate `rust/crates/kernabbild` ab (Regel
„Kernabbild-Grenze 1/1“, Vertragsbefund B03 vom 21.11.2026): unter Linux `prctl(PR_SET_DUMPABLE, 0)`, auf beiden Systemen
`RLIMIT_CORE` weich 1 und hart 1; ist die geerbte harte Grenze schon 0, entscheidet das Crate nach `core_pattern`. Bricht das Crate
ab, endet der Halter fail closed mit Exit 5 (`halter.kernabbild`); 5 ist unter Linux und macOS sonst nicht belegt. Läuft er nach
einer Entscheidung des Crates mit Hinweis weiter (harte Grenze 0, Dateimuster oder kein Muster), schreibt er dessen Text als eigene
Zeile in dasselbe Protokoll. Unter macOS setzt er zusätzlich `ptrace(PT_DENY_ATTACH)` und läuft mit Hardened Runtime ohne
`get-task-allow`. Unter Windows prüft Schritt 0 die Einstellung gegen Abbilder der Fehlerberichterstattung (Abschnitt 2.2a,
„Speicherabbild“; Entscheid des Orchestrators, 01.12.2026, W7). alt: „Unter Windows gilt Schritt 0 nicht; was dort gegen ein
Speicherabbild gilt, entscheidet der Windows-Plan.“ Bis
22.11.2026 stand hier nur `PR_SET_DUMPABLE` 0 ohne Fehlercode. Einen Halter-Prozess gibt es im Code noch nicht (Stand development
22.11.2026); die Regel gilt für den Bau.

**Prüfung des Halters durch den Client.** Vor der ersten Zeile prüft jeder Client die Gegenseite (Tabelle je Plattform).
Scheitert das, sendet er nichts und meldet `halter.dienst_unecht`.

### 2.2 Windows (voller Umfang, A115, A116)

**Konto und Ablage.**

- Dienstkonto: virtuelles Dienstkonto `NT SERVICE\wb-halter`, ein Dienst je Maschine (Projektentscheid, 18.11.2026). Es
  braucht nur `SeChangeNotifyPrivilege`, nicht `SeImpersonatePrivilege` (Entscheid des Orchestrators, 03.12.2026). Gemessen am
  03.12.2026 in der Windows-VM: Der Dienst mit nur `SeChangeNotifyPrivilege` beantwortete 100 von 100 Verbindungen mit
  Peer-Messung (Abschnitt 2.2a, „Dienstlauf“; OPEN 48). Die Peer-Messung impersoniert erst nach dem ersten Lesen und nur auf der
  Stufe Identifikation; dafür braucht es das Recht nicht. Es hat keine Adminrechte. alt: „Es braucht `SeImpersonatePrivilege`
  (gemessen, Frage 1: ohne dieses Recht scheitert die Peer-Messung).“
- Ablage: `%ProgramData%\agent-workbench\halter\geheim\`, je Geheimnis eine Datei. Besitzer ist die SID des Dienstkontos.
  Die DACL ist geschützt (die Vererbung vom Elternordner ist abgeschaltet) und hat einen nicht vererbten Eintrag: Dienstkonto
  Vollzugriff. Ein nicht vererbter Eintrag für `SYSTEM` ist erlaubt, aber nicht verlangt; jeder andere erlaubende Eintrag ist ein
  Fehler. So legt der Halter Ordner und Dateien mit `winsys::eigen_anlegen` an (ein Eintrag, Ordner mit `(OI)(CI)`), und so prüft
  `winsys::eigen_oeffnen` sie. Eine Datei, die der Installer ablegt, hat als Besitzer die Dienst-SID (Entscheid des Orchestrators,
  01.12.2026, zu OPEN 31) und darf einen Eintrag für `SYSTEM` tragen. alt: „Die DACL hat genau zwei ACEs, beide nicht vererbt:
  Dienstkonto Vollzugriff, `SYSTEM` Vollzugriff. Die Vererbung vom Elternordner ist abgeschaltet.“ Grund (Entscheid des Orchestrators,
  01.12.2026, zu OPEN 31: „eine ACE für den Dienst, SYSTEM nur, wo 2.2 es nennt“; die Wahl zwischen den beiden Wegen traf der Bau): Ein
  Eintrag für `SYSTEM` schützt nichts, denn `SYSTEM` kann mit seinen Rechten (Besitz übernehmen, Sichern) jede Datei ohnehin lesen
  (hergeleitet). Eine zweite Form in `winsys::eigen_anlegen` hätte die Zusage dieser Funktion für jeden anderen Aufrufer geändert
  (Starter, Ordner der Person).
- Kein Geheimnis der Werkbank liegt in DPAPI-CurrentUser der Person (gemessen, Frage 3: jeder Prozess der Person
  entschlüsselt es, auch im AppContainer). Gemessen ist ebenso: Eine Datei mit dieser DACL liest die Person nicht (Fehler 5),
  auch ein Administrator ohne Besitzübernahme nicht (Fehler 5); der Dienst liest sie.
- Konfiguration: `%ProgramData%\agent-workbench\halter\halter.json`, Schreibrecht nur Administratoren, Leserecht Dienstkonto und
  Dienstteil des Modellwegs (alt: Leserecht Dienstkonto).
  Sie nennt Ziele, MCP-Server, Konten der Personen, die Dienstnamen der Rollen und die öffentlichen Schein-Schlüssel der Stelle.
  Sie enthält kein Geheimnis. Form, Rechte und Prüfung beim Start: Abschnitt 2.2a. alt: „Rollenprogramme“ statt Dienstnamen.
- Geheimnisse im Bereich `person` (`anmeldung.*`) liegen in derselben Ablage, je Konto in einem eigenen Ordner (Abschnitt 2.2a).
  Die Person legt sie nur über `anmeldung.uebergeben` hinein (Abschnitt 4; W2); sie liest sie nie zurück.
- Die Geheimnisse im Bereich `maschine` legt der Installer (Administrator) als Datei in die Ablage. Über die Pipe lässt sich
  kein `modell.*` setzen oder löschen (`halter.bereich`). Ein lokaler MCP-Server mit Token läuft als Kind des Halters unter
  dem Dienstkonto; der Token steht nur in der Umgebung dieses Kindes, nie in argv (Entwurf, Abschnitt a; A93).

**Pipe (Parameter und Anforderungen an `peerkanal`).**

- Name `\\.\pipe\wb-halter`, Byte-Modus, `PIPE_REJECT_REMOTE_CLIENTS`, höchstens 64 Instanzen. Eine 65. Verbindung bekommt
  vom System `ERROR_PIPE_BUSY` (231). Dazu gilt eine Grenze von 16 gleichzeitigen Verbindungen je gemessener SID; in sie zählen
  die Verbindungen der Rolle `oberflaeche` und die Verbindungen ohne Rolle derselben SID (etwa ein Prozess der Person mit
  eingeschränktem Token). Alle Verbindungen ohne gemessene SID teilen sich einen gemeinsamen Platz von 16. Die 17. Verbindung
  beantwortet der Halter mit `halter.zu_viele` (Stufe 2a), bevor er die erste Zeile liest, und schließt sie. Der Platz wird frei,
  sobald die Verbindung endet, auf jedem Weg (Ende des Clients, Fehler, Frist der ersten Zeile). Verbindungen der Rollen `hub` und
  `bruecke` haben keine Grenze. Herkunft: Entscheid des Orchestrators, 01.12.2026. Grund: Eine Verbindung ohne Rolle hält bis zur
  Frist der ersten Zeile (10 s, Abschnitt 3) einen Faden; ohne Grenze belegen viele davon alle 64 Fäden, und Hub und Brücke erreichen
  den Halter nicht. alt: „Dazu gilt eine Grenze von 16 gleichzeitigen Verbindungen je SID einer Person (Rolle `oberflaeche`); die 17.
  Verbindung derselben SID beantwortet der Halter mit `halter.zu_viele` (Stufe 2a) und schließt sie. Die Dienst-SIDs von Hub und
  Brücke haben keine eigene Grenze.“ Älter: „höchstens 16 Instanzen. Eine 17. Verbindung bekommt vom System
  `ERROR_PIPE_BUSY` (231).“ Grund (Entscheid des Orchestrators, 01.12.2026, W4): Abschnitt 3 verlangt mindestens 32 Verbindungen
  der Brücke neben Hub und Oberfläche; 64 ist die Obergrenze von `peerkanal` (`rust/crates/peerkanal/src/vorgabe.rs`). Die Grenze je
  SID verhindert, dass eine Person die Pipe für andere füllt.
- Die erste Instanz entsteht mit `FILE_FLAG_FIRST_PIPE_INSTANCE`. Scheitert das, startet der Dienst nicht (Exit 74). Gemessen,
  Frage 1: Ein Vorbeleger lässt den zweiten Server mit Fehler 5 scheitern.
- Sicherheitsbeschreibung jeder Instanz: Besitzer ist die SID des Dienstkontos. DACL: `SYSTEM` und Dienstkonto Vollzugriff;
  je berechtigtes Konto der Personen (aus `halter.json`) Lesen und Schreiben **ohne** `FILE_CREATE_PIPE_INSTANCE`. Keine ACE
  für `Everyone`, `Authenticated Users`, `ALL APPLICATION PACKAGES` oder eine AppContainer-SID. Gemessen, Frage 2: Ein Agent
  im AppContainer öffnet die Halter-Pipe nicht (Fehler 5).
- Client-Prüfung: Besitzer der Pipe-Instanz (`GetSecurityInfo`, `OWNER_SECURITY_INFORMATION`) gleich der SID von
  `NT SERVICE\wb-halter` (sie folgt aus dem Namen: `S-1-5-80-…`). Die Prüfung über `GetNamedPipeServerProcessId` ist
  verworfen (A115: scheitert für die Person mit Fehler 5).

**Peer-Messung (in `peerkanal`).** Die SID kommt aus dem impersonierten Token (gemessen, Frage 1: 100 von 100 richtig).
Einen Bildpfad hat der Halter unter Windows nicht: Als `NT SERVICE\wb-halter` öffnet er den Prozess der Person nicht
(gemessen, win-bfe Teil c, Fehler 5). `programm` und `startzeit` sind für ihn darum `null`.

**Rolle aus der SID (Entscheidung 20.11., peerkanal OPEN 5).** Die Rolle folgt unter Windows allein aus der SID:

| Rolle | Konto des Aufrufers | Bedingung |
|---|---|---|
| `hub` | eigenes virtuelles Dienstkonto `NT SERVICE\wb-hub` (`S-1-5-80-…`) | Der Hub-Dienst startet je Sitzung einen Hub-Prozess unter seinem Konto. Er ist **Vertreter** und nennt in `mcp.aufruf` die Person seiner Sitzung. |
| `bruecke` | Dienst-SID des Dienstteils `NT SERVICE\wb-modellweg` (`rust/spec/modellweg/`, Abschnitt 17a) | Vertreter nach Abschnitt 2.1, „Brücke als Vertreter unter Windows“: `anmeldung.*` nur für das genannte `konto` aus `konten`. alt: „Nur Geheimnisse im Bereich `maschine`; ein `anmeldung.*` erst mit der Vertreter-Regel (OPEN 19).“ |
| `oberflaeche` | SID einer Person aus `halter.json` | `appcontainer_sid` `null`, `eingeschraenkt` `false`. |

Die Erlaubnisliste an `peerkanal` enthält genau diese SIDs, je mit `appcontainer_sid: null`. Ein Agent im AppContainer
derselben Person trägt eine Package-SID und fällt damit schon in `peerkanal` durch (Paarregel).

Gründe:

- Eine Dienst-SID kann ein Prozess der Person nicht annehmen. Ohne Adminrechte startet die Person keinen Prozess unter
  `NT SERVICE\wb-hub` (hergeleitet; Außentest W9 misst es). Die Rolle `hub` ist damit gegen Prozesse der Person getrennt,
  was der Bildpfad nie leistete.
- Variante (b), eine Prozess-DACL für die Halter-SID am Rollenprogramm, ist verworfen. Ein Prozess der Person öffnet jeden
  anderen Prozess derselben Person mit vollen Rechten (Standard-DACL des Nutzers) und kann in das echte Programm Code
  einschleusen. Der Bildpfad bewiese dann nichts gegen Prozesse der Person (hergeleitet).
- Die **Oberfläche** ist ein Prozess der Person. Unter Windows erkennt der Halter sie nur als „Prozess der Person außerhalb
  eines Containers“. Jeder solche Prozess bekommt die Rolle `oberflaeche` und damit nur `schluessel.vorhanden`,
  `schluessel.setzen` und `schluessel.loeschen`. Die Sperre für `setzen` und `loeschen` ist der frische Menschen-Nachweis
  der Stelle (Stufe 27), nicht das Programm. `vorhanden` gibt nur `true` oder `false` für Geheimnisse des eigenen Kontos
  heraus.
- Grenze: Der Hub-Dienst ist Vertreter. Ein fehlerhafter Hub könnte lesende Aufrufe mit dem Token einer anderen Person
  derselben Maschine ausführen. Schreibaufrufe bindet der Schein über den `digest` an die Person, die die Stelle dem Lauf
  zuordnet. Auf einer Maschine mit einer Person (Normalfall des Teams) gibt es keine andere Person.

Was die Windows-VM messen muss: W1 (Rollen aus der SID), W9 (Person kann die Hub-SID nicht annehmen) und W10 (Oberfläche
ohne Nachweis setzt nichts), dazu W11 bis W14 des Nachtrags Halter unter Windows, Abschnitt 11.

### 2.2a Form von `halter.json` und Dienst unter Windows (Nachtrag Halter unter Windows)

Herkunft: Entscheide des Orchestrators, 01.12.2026 (W1, W1b, W2, W4, W5, W7, W8, W9, W10 und die übernommenen Antworten zum
Dienstrahmen), auf Grundlage des Plans „Halter unter Windows“, Variante D. Gegenstück zu Abschnitt 2.3a. Das Schema ist
`$defs/konfig_windows` in `halter.schema.json`. Die Fälle der Form `konfig` mit `umgebung.plattform` `windows` liegen in
`faelle-ausstehend/` (Abschnitt 12). Jeder Verstoß gegen diesen Abschnitt endet den Start in Schritt 2 mit Exit 78 und der Zeile
`halter.konfig: Konfiguration ungueltig`. Gebaut ist der Start (Schritte 0 bis 4, „Stand des Baus“ am Ende dieses Abschnitts; alt:
„Gebaut ist nichts davon“); was nicht „gemessen“ trägt, ist festgelegt oder hergeleitet.

**Ordner und Datei.** Der Ordner ist `%ProgramData%\agent-workbench\halter`, die Datei `halter.json` darin. Beide legt der Installer
an, mit geschützter Liste (D:P) und ohne vererbte Einträge. Sicherheitsbeschreibung (SDDL; `<halter>` ist die SID von
`NT SERVICE\wb-halter`):

| Eintrag | SDDL | Bedeutung |
|---|---|---|
| Ordner `halter` | `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;<halter>)(A;;0x1200a9;;;<modellweg>)` | Administratoren und `SYSTEM` haben Vollzugriff. Das Dienstkonto liest den Ordner, durchquert ihn und legt Unterordner an (`0x1200ad`: `FILE_LIST_DIRECTORY`, `FILE_ADD_SUBDIRECTORY`, `FILE_READ_EA`, `FILE_TRAVERSE`, `FILE_READ_ATTRIBUTES`, `READ_CONTROL`, `SYNCHRONIZE`). Der Dienstteil des Modellwegs liest und durchquert ihn (`0x1200a9`, ohne `FILE_ADD_SUBDIRECTORY`). |
| `halter.json` | `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<halter>)(A;;FR;;;<modellweg>)` | Schreiben nur Administratoren und `SYSTEM`; Lesen das Dienstkonto und der Dienstteil des Modellwegs |

`<modellweg>` ist die SID von `NT SERVICE\wb-modellweg` und wird nach der Regel von `RtlCreateServiceSid` berechnet
(`winsys::dienst_sid`). Der Dienstteil liest `halter.json` nach denselben Regeln (Vertrag `modellweg`, 17a.10, Punkt 3, Schritt 2).
alt: Listen mit dem Halter als einzigem Leser (`O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;<halter>)` und `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<halter>)`). Herkunft: Entscheid des
the maintainers vom 08.12.2026, Option 1, mit Zustimmung von the maintainers.

Beide legt die Custom Action `wb-plattform.exe --einrichten` der MSI an, je mit dieser Beschreibung beim Anlegen, nie nachträglich: den
Ordner bei der Erstinstallation mit `--erst`, die Datei vor dem Start der Dienste, wenn sie fehlt (Entscheid des Orchestrators,
02.12.2026, Punkte 2 und 4; Paketvertrag, Teil B3). Keine Zeile der MSI schreibt unter `%ProgramData%`; das Tabellentor prüft das, die
Beschreibungen selbst prüft der Unterbefehl und Außentest W11. alt: „Das Tor des MSI-Baus prüft, dass die Paketquelle genau diese beiden
Beschreibungen setzt (Antwort zum Dienstrahmen, übernommen im Entscheid des Orchestrators, 01.12.2026; der Paketvertrag trägt das mit dem
Paketschritt nach).“ Die Masken sind hier festgelegt, nicht gemessen (Außentest W11).

**Startkonfiguration (Nachtrag Einrichtung, 02.12.2026).** Herkunft: Entscheid des Orchestrators, 02.12.2026, Punkt 4. Fehlt
`halter.json`, legt `wb-plattform.exe --einrichten` sie vor `StartServices` an: mit `CREATE_NEW` und der Beschreibung der Zeile
`halter.json` oben beim Anlegen. Eine vorhandene Datei bleibt unverändert, auch bei einem Upgrade. Eine vorhandene Installation mit
der alten Liste nimmt der Halter weiter an. `wb-plattform --einrichten` endet damit mit 71 `halter_liste` beziehungsweise
`halter_json_liste`, bis der Update-Pfad gebaut ist (Vertrag `modellweg`, OPEN 55). Der Inhalt ist die kleinste
Konfiguration, die dieser Abschnitt erlaubt und die niemanden bedient, fail closed. Diesen Inhalt legt dieser Vertrag fest, nicht der Code
der Plattformschicht. Der Inhalt ist genau die Startform, Text in UTF-8 ohne BOM:

```json
{"fassung":1,"konten":{},"rollen":{},"ziele":{},"server":{},"kids":{}}
```

**Startform (Entscheid des Orchestrators, 02.12.2026, Weg (a) von OPEN 45, enger gefasst).** Unter Windows ist ein leeres `konten`
genau in der Startform erlaubt: `fassung` 1 und alle fünf Objekte `konten`, `rollen`, `ziele`, `server` und `kids` leer. Jede andere
Datei mit leerem `konten` endet in Schritt 2 mit 78 `halter.konfig`. Die Ablehnung vom 01.12.2026 war Fehlererkennung, keine
Sicherheitseigenschaft. In der Startform besteht der Halter die Schritte 2 und 3 wie mit jeder anderen Datei. Danach legt er keine
Pipe an (Schritt 4 entfällt), bedient niemanden und schreibt bei jedem Start einmal die feste Zeile
`halter.unkonfiguriert: Startkonfiguration, bedient niemanden` (Typ Warnung, Quelle `wb-halter`; Abschnitt „Ereignisprotokoll“). Dann
wartet er bis zum Stop. Vor der Zeile meldet er `SERVICE_RUNNING` (Abschnitt „Dienstrahmen“ unten). `wb pruefen` meldet diesen Zustand als nicht
bereit, rot und nie grün, mit dem Zustand `unkonfiguriert` der Prüfung `halter` und der Zeile `pruef.halter_unkonfiguriert` (Paketvertrag,
Prüfbefehl; gebaut in `werkbank-pruefen`, `Halter::Unkonfiguriert`; einen Leser des Zustands gibt es erst mit dem Dienstrahmen). Die Zeile
`halter.unkonfiguriert` steht auf der Fehlerausgabe und im Ereignisprotokoll (Quelle `wb-halter`, ID 1, Warnung; OPEN 46,
geschlossen). alt: „heute steht sie nur im Protokoll des Halters, der Fehlerausgabe (OPEN 46, vor der Auslieferung)“. Der Übergang: Der Befehl der Administratoren schreibt die echte Datei und startet den
Dienst neu. Er heißt `wb halter einrichten <konto>` (Paketvertrag, Abschnitt „Halter einrichten“; Entscheid des Orchestrators, 15.12.2026),
trägt je Aufruf eine Person ein, prüft die Datei vor dem Schreiben mit `konfig::lesen_als` und startet auch `wb-modellweg` neu, der
`halter.json` ebenfalls nur beim Start liest. Der Halter liest seine Datei nur beim Start. Fälle: `kw-gut-startform` (gültig), `kw-startform-mit-rolle`,
`kw-konten-leer` (die Startform mit einem Ziel), `kw-startform-mit-server`, `kw-startform-mit-kid` und `kw-konten-leer-mit-rest`
(je 78). Gebaut: `konfig::Konfig::ist_startform`, die Regel in `konfig::lesen_als`, `start_windows::weiter` und
`start_windows::startform_halten` (`rust/crates/halter/src/konfig.rs`, `rust/crates/halter/src/start_windows.rs`). Stand des Baus: Im
Dienstrahmen meldet der Halter `SERVICE_RUNNING`, schreibt die Zeile in einem Stück (ein Ereignis) und wartet am Stop-Ereignis des Rahmens
(Takt 100 ms); ein Stop endet mit `SERVICE_STOPPED` 0/0 (Abschnitt „Dienstrahmen“ unten). Gebaut, nicht in der Windows-VM gemessen.
alt: „Den Dienstrahmen hat der Halter noch nicht (OPEN 41). Bis dahin meldet er kein `SERVICE_RUNNING`, die Zeile geht auf die
Fehlerausgabe (OPEN 34), und nichts setzt das Haltesignal; der Halter wartet dann bis zum Ende seines Prozesses. Nicht in der Windows-VM
gemessen.“
alt: „**Dieser Inhalt besteht den Start heute nicht (offen, OPEN 45).** Unter Windows braucht `konten` mindestens einen Eintrag
(Feldtabelle unten). Genau diesen Text weist `konfig::fuer_start_windows` mit `Fehler::Form` ab; das prüft der Test
`konfig::tests::windows_form_gut` (`rust/crates/halter/src/konfig.rs`). Der Fall `kw-konten-leer` mit einem Ziel endet ebenso in
Schritt 2 mit 78 `halter.konfig`. Dazu nimmt `peerkanal` keine Vorgabe ohne Erlaubnis an (Schritt 4, 70 `halter.intern`). Jede Datei,
die der Halter heute annimmt, nennt also ein Konto und bedient es. Mit `Wait="yes"` an `ServiceControl` bräche eine Erstinstallation
mit dem Inhalt oben ab (hergeleitet). Bis zum Entscheid legt dieser Vertrag keinen gültigen Inhalt der Startkonfiguration fest; die
Wege stehen unter OPEN 45. Die MSI ist ohnehin noch nicht installierbar (Paketvertrag, Teil B3).“

**Prüfung beim Start (Schritt 2).** Der Halter öffnet Ordner und Datei ohne Reparse-Punkt und prüft am offenen Griff mit
`winsys::nicht_umgelenkt`, dass kein Link, keine Junction und kein Einhängepunkt auf dem Weg liegt. Dann gilt für Ordner und Datei:
Besitzer ist die Gruppe der Administratoren (`S-1-5-32-544`) oder `SYSTEM`; die Liste ist geschützt und hat keinen vererbten Eintrag;
ein erlaubender Eintrag nennt nur Administratoren, `SYSTEM` oder das eigene Dienstkonto, und das Dienstkonto hat kein Recht zu
schreiben, zu löschen oder die Liste zu ändern. Ein verweigernder Eintrag ist erlaubt, er nimmt nur etwas weg (wie `winsys`). Dazu
muss die Ebene darüber, `%ProgramData%\agent-workbench`, den Administratoren oder `SYSTEM` gehören, und kein anderes Konto darf dort
`DELETE`, `FILE_DELETE_CHILD`, `WRITE_DAC` oder `WRITE_OWNER` haben. Grund (hergeleitet): Eine Person darf unter `%ProgramData%`
Ordner anlegen; legte sie `agent-workbench` vor der Installation selbst an, wäre sie dessen Besitzer und könnte `halter` umbenennen
und ersetzen (OPEN 28). Ebene, Ordner und Datei müssen auf dem Volume des Windows-Verzeichnisses liegen; `winsys` prüft das am offenen
Griff (`winsys::Fehler::Volume`; Entscheid des Orchestrators, 02.12.2026; alt: ohne Prüfung des Volumes). Jede Verletzung ist Exit 78
`halter.konfig`. Die Datei hat höchstens 1048576 Byte und wird streng gelesen wie
in 2.3a (UTF-8 ohne BOM, kein doppelter Schlüssel, kein Rest nach dem Wert, nicht kanonisch nötig).

**Felder** (`$defs/konfig_windows`):

| Feld | Typ | Grenzen |
|---|---|---|
| `fassung` | Ganzzahl | genau `1` |
| `konten` | Objekt | Schlüssel: SID einer Person, `^S-1-5-21-[0-9]{1,10}-[0-9]{1,10}-[0-9]{1,10}-[0-9]{1,10}$` (lokales Konto oder Domäne) oder `^S-1-12-1-[0-9]{1,10}-[0-9]{1,10}-[0-9]{1,10}-[0-9]{1,10}$` (Konto aus Entra ID), keine Teilzahl mit führender Null außer `0`, keine Teilzahl über 4294967295; mindestens 1 und höchstens 62 Einträge (Entscheid des Orchestrators, 01.12.2026; alt: „höchstens 64 Einträge; […] Leeres Objekt erlaubt: Dann bekommt keine Person die Rolle `oberflaeche`, und der Vertreter nimmt kein Konto an.“); leer nur in der Startform, alle fünf Objekte leer (Entscheid des Orchestrators, 02.12.2026; „Startkonfiguration“ oben); jedes andere leere Objekt oder mehr als 62 Einträge sind Exit 78 `halter.konfig` (Schritt 2; alt: „ein leeres Objekt oder mehr als 62 Einträge sind Exit 78 `halter.konfig` (Schritt 2)“); Wert: Objekt mit genau `person` wie in 2.3a. |
| `rollen` | Objekt | Schlüssel nur `hub` und `bruecke`; Wert: Name eines virtuellen Dienstkontos, `^NT SERVICE\\wb-[a-z0-9-]{1,32}$` (im JSON-Text mit doppeltem Rückstrich). Leeres Objekt erlaubt. Die Rolle `oberflaeche` hat keinen Schlüssel: Sie folgt aus einer SID in `konten` (Abschnitt 2.2). |
| `ziele`, `server`, `kids` | wie 2.3a | wie 2.3a, mit einer Ausnahme: `lokal: true` an einem Server ist unter Windows erlaubt (Abschnitt 2.2: ein lokaler MCP-Server läuft als Kind des Halters unter dem Dienstkonto). |

alt (2.3a): „Windows und macOS bekommen ihre Form mit ihrem Bau.“ neu: Windows hat diese Form; macOS bleibt offen. Grund für SIDs
statt uid und Gruppen: Unter Windows folgen Konto und Rolle aus der SID (Abschnitt 2.2). Grund für die Form der SIDs (hergeleitet):
`S-1-5-21-…` sind die Konten von Rechner und Domäne, `S-1-12-1-…` die Konten aus Entra ID; ob ein Rechner der Firma ein anderes Präfix
zeigt, ist nicht gemessen (OPEN 29). Grund für 62 Konten: Jedes Konto ist eine Erlaubnis an der Pipe, `peerkanal` nimmt 1 bis 64, und die zwei Dienstkonten aus `rollen` brauchen zwei davon; ein Halter ohne Konto bedient niemanden (alt: „Grund für 64 Konten: Jedes Konto ist eine ACE an der Pipe.“).

**Dienstnamen beim Start (Schritt 2).** Der Halter löst jeden Wert aus `rollen` mit `winsys::konto_sid` (`LookupAccountNameW`) zu
einer SID auf und hält danach nur die Zuordnung SID → Rolle. Exit 78, wenn für eine Rolle gilt:

1. Der Name lässt sich nicht auflösen (der Dienst ist nicht eingetragen).
2. Die SID beginnt nicht mit `S-1-5-80-` (kein virtuelles Dienstkonto).
3. Zwei Rollen lösen zur selben SID auf.
4. Die SID ist die eigene SID des Halters (`NT SERVICE\wb-halter`).
5. Die SID steht in `konten`.

Grund: Ein fehlender Dienst ließe die Rolle leer, ohne dass es jemand sieht; ein Name, der zu einem Konto der Person aufgelöst wird,
gäbe jedem Prozess der Person die Rolle. Die SID eines virtuellen Dienstkontos folgt aus dem Namen (`S-1-5-80-` und fünf Teilzahlen,
hergeleitet aus der Bauweise von Windows); die Fälle rechnen ihre Beispielwerte so, der Halter fragt dagegen das System.

**Beispiel** (eine Person, Hub und Modellweg als Dienste; die SIDs sind Beispielwerte):

```json
{"fassung": 1,
 "konten": {"S-1-5-21-1000-1000-1000-1001": {"person": null}},
 "rollen": {"hub": "NT SERVICE\\wb-hub", "bruecke": "NT SERVICE\\wb-modellweg"},
 "ziele": {"api.githubcopilot.example": {"host": "api.githubcopilot.example", "port": 443, "tls": true, "praefix": "",
                                         "kopf": "authorization", "vorsatz": "Bearer ", "schluessel": "anmeldung.copilot",
                                         "pfade": ["GET /models", "POST /chat/completions"]}},
 "server": {},
 "kids": {}}
```

**Ablage, Kette und Modellliste.** Die drei Ordner unter `halter` legt der Halter selbst an, nie der Installer (Empfehlung des Plans,
angenommen mit „Der Plan gilt so“ im Entscheid des Orchestrators, 01.12.2026). Er legt sie mit `winsys::eigen_anlegen` an (Besitzer die eigene Dienst-SID, geschützte Liste) und öffnet sie mit
`winsys::eigen_oeffnen` und `winsys::nicht_umgelenkt`; damit gilt die Besitzerregel ohne Ausnahme.

| Ordner | Schritt | Regel | Fehler |
|---|---|---|---|
| `halter\geheim\` | Start, Schritt 3 | Ablage nach Abschnitt 2.2. Geheimnisse im Bereich `maschine` liegen direkt darin, je Geheimnis eine Datei. Geheimnisse im Bereich `person` liegen in `geheim\<SID>\<name>`, ein Ordner je Konto aus `konten`, angelegt bei der ersten Übergabe dieses Kontos. Form einer Datei wie in 2.3 (Wert von 1 bis 12288 Zeichen `\x21` bis `\x7e` und genau ein LF). | 78 `halter.ablage_rechte` |
| `halter\protokoll\` | Start, Schritt 3 (Kette) | Kette nach Abschnitt 9, Regel wie 2.3 „Kette“ mit `winsys` statt Modus 0700: Ordner der eigenen SID, geschützt, kein Verweis; Probedatei `.halter-schreibprobe` exklusiv anlegbar und löschbar; jede Datei `halter*.jsonl` eine gewöhnliche Datei der eigenen SID. | 78 `halter.kette_rechte` |
| `halter\modellwahl\` | erstes Schreiben, nicht beim Start | Liste je Ziel und „zuletzt angefragt“ nach Abschnitt 4, Punkt „Modellliste ablegen“, mit `winsys` statt Modus 0700 und 0600; je Konto in `modellwahl\<SID>\` mit der SID des Kontos als Leser (unten, „Rechte der Modellliste“). Ein falscher Ordner hält den Start nicht an. | Zeile `halter.modellwahl_fehler` |

alt: „Ort der Kette: unter Linux …“ ohne Windows; „Der Vertrag nannte für Windows keinen Ort“ für Kette und Modellliste. Die Ausnahme
von der Besitzerregel mit einem Leser regelt der folgende Punkt; offen ist, wer die Prüfung der Leser aufruft (OPEN 30). alt: „Offen sind
eine Folge: Die Leser der Modellliste laufen als Person und lesen einen Ordner nur des Dienstkontos nicht (OPEN 30).“ alt: „und `winsys`
legt eine Liste mit einer ACE an, wo Abschnitt 2.2 zwei nennt (OPEN 31)“; Abschnitt 2.2 nennt jetzt einen Eintrag (OPEN 31, geschlossen).

**Rechte der Modellliste (Entscheid des Orchestrators, 01.12.2026, zu OPEN 30: „Lese-ACE für die Konten aus konten, Liste je Ziel und
Konto. Ja.“).** Der Ordner `modellwahl\` bleibt ein Ordner nur des Dienstkontos (`winsys::eigen_anlegen`), ebenso jede Liste ohne Konto
darin. Je Konto aus `konten` legt der Halter `modellwahl\<SID>\` beim ersten Schreiben mit `winsys::eigen_anlegen_mit_leser` an, Leser
ist die SID dieses Kontos; jede Datei der Liste darin entsteht ebenso (`.<name>.neu`, Inhalt, Schreiben auf den Datenträger, Umbenennen
über den alten Namen; die Datei behält ihre Liste). Sicherheitsbeschreibung (SDDL; `<halter>` ist die eigene Dienst-SID, `<SID>` das Konto):

| Eintrag | SDDL | Bedeutung |
|---|---|---|
| Ordner `modellwahl\<SID>\` | `O:<halter>D:P(A;OICI;FA;;;<halter>)(A;;0x1200a9;;;<SID>)(A;OIIO;FR;;;<SID>)` | Das Dienstkonto hat Vollzugriff, vererbt; das Konto listet den Ordner und durchquert ihn (`FILE_LIST_DIRECTORY`, `FILE_READ_EA`, `FILE_TRAVERSE`, `FILE_READ_ATTRIBUTES`, `READ_CONTROL`, `SYNCHRONIZE`); an Dateien vererbt das Konto nur Lesen (`FILE_GENERIC_READ`, `0x120089`) |
| Datei darin | `O:<halter>D:P(A;;FA;;;<halter>)(A;;FR;;;<SID>)` | Schreiben nur das Dienstkonto, Lesen das Konto |

Die Masken sind hier festgelegt, nicht gemessen. Prüfung des Halters: `winsys` gibt die Beschreibung dem Anlegen selbst mit, liest die
Liste danach am offenen Griff zurück und verlangt genau diese Einträge in dieser Reihenfolge, Byte für Byte; sonst entfernt es den
Eintrag über den Griff wieder, und das Anlegen scheitert. Beim Lesen, beim Entfernen und bei jedem weiteren Schreiben öffnet der Halter
Ordner und Datei mit `winsys::eigen_oeffnen_mit_leser` (dieselbe Liste genau, kein Reparse-Punkt) und `winsys::nicht_umgelenkt`. So nimmt ein
Neustart des Dienstes seine Ordner wieder an. Ein Ordner `modellwahl\<SID>\` ohne Leser oder mit einer anderen Liste, auch einer mit
einem Eintrag für `SYSTEM`, gibt `halter.modellwahl_fehler` mit der Klasse `ordner`; der Halter ändert ihn nicht. Ein Leser gleich der
eigenen SID ist ein Fehler der Form (`winsys` legt dann nichts an); das trifft nur einen Halter, der als die Person selbst läuft (Tests in
der VM), und dort schreibt er die Liste dieses Kontos nicht.

Prüfung der Leser: `winsys::leser_urteil` über die Sicherheitsbeschreibung, die der Leser am Griff liest. Sie besteht, wenn der Besitzer die
Dienst-SID ist, die Liste geschützt ist und keinen vererbten Eintrag hat, jeder Eintrag erlaubt oder verweigert, jeder erlaubende Eintrag
die Dienst-SID oder den Leser nennt, kein Eintrag des Lesers ein Recht zum Schreiben, Anlegen, Löschen oder Ändern von Liste oder Besitzer
gibt (auch kein nur vererbter) und ein Eintrag des Lesers, der für den Eintrag selbst gilt, Lesen gibt (Datei `FILE_GENERIC_READ`, Ordner
`0x1200a9`). Ein verweigernder Eintrag nimmt nur etwas weg. Gebaut ist die Prüfung als reine Funktion und die Seite der Leser
(Entscheid des Orchestrators, 01.12.2026, zu OPEN 30): `winsys::fremd_oeffnen(pfad, art, besitzer)` öffnet als Person ohne Reparse-Punkt,
prüft die Art, liest die Beschreibung am Griff und urteilt mit der Regel von `winsys::leser_urteil`, Besitzer die Dienst-SID, Leser die
eigene SID, bevor ein Byte gelesen wird; `winsys::fremd_lesen(pfad, besitzer, hoechstens)` liest danach höchstens `hoechstens` Byte, eine
größere Datei ergibt `ZuLang`. Der Griff teilt Lesen und Löschen, nie Schreiben; so blockiert ein Leser das Umbenennen einer neuen Liste
über den alten Namen nicht. Jede Abweichung ist ein Fehler (fail closed). Der Leser ist `modellwahl` unter Windows (Vertrag
`modellwahl`, Abschnitt 1, „Ort“): Er prüft den Ordner `modellwahl\<eigene SID>\` und dann die Datei, beide mit der Dienst-SID von
`NT SERVICE\wb-halter`, aus dem Namen berechnet (`peerkanal::Sid::dienst`). Davor prüft er die Ebene `%ProgramData%\agent-workbench`
mit `winsys::eltern_oeffnen` (kein Reparse-Punkt, nicht umgelenkt, Besitzer Administratoren oder `SYSTEM`) und hält ihren Griff, bis
die Listen gelesen sind; jede Ablehnung ist „nicht geprüft“ (Entscheid des Orchestrators, 01.12.2026: jeder Verbraucher unter der Ebene
prüft sie, fail closed). `winsys::nicht_umgelenkt` am Griff erkennt eine Junction irgendwo im Pfad; so prüft der Leser auch
`halter\` und `modellwahl\` auf einen Verweis. alt: „Ein Verweis unter den Ordnern davor wird nicht geprüft (hergeleitet): Dort
schreiben nur der Dienst und die Administratoren, und ein Eintrag, den der Leser erreicht, muss trotzdem der Dienst-SID gehören; eine
Person kann einem Eintrag keinen anderen Besitzer geben.“ Den Aufrufer in „Lauf starten“ gibt es noch nicht: `lauf` endet unter
Windows vor Schritt 2 (OPEN 30). alt: „Gebaut ist die Prüfung als reine Funktion; wer sie aufruft und wie der Leser
die Beschreibung am Griff liest, ist nicht gebaut (OPEN 30).“

Weg zur Liste (hergeleitet, nicht gemessen): Die Person hat auf `halter\` und `modellwahl\` kein Recht. Sie öffnet
`modellwahl\<SID>\<name>` über den vollen Pfad; Windows prüft die Ordner davor nicht, weil jedes Konto das Recht „Auslassen der
durchsuchenden Überprüfung“ (`SeChangeNotifyPrivilege`) hat. Grund für Lesen ohne Schreiben: Die Dateien tragen kein Geheimnis
(Abschnitt 4), und die Person darf die Liste, die „Lauf starten“ für sie liest, nicht selbst setzen.

Stand des Baus: gebaut, am Mac und im Kreuzbau für `x86_64-pc-windows-gnu` geprüft, nicht in der Windows-VM gemessen. Tests im Bau:
`winsys` `leser::tests` (Form der Liste, gebaute Liste besteht beide Prüfungen, Gegenproben des Halters und der Leser: fremder Besitzer,
Schreibrecht für den Leser, zusätzlicher Eintrag, vererbte Einträge, fehlender Leser), `ablage_windows::tests::modellliste_mit_leser_des_kontos`;
für die VM `winsys` `sys::windows::tests_leser` (Anlegen, Zurücklesen, Wiederöffnen, Umbenennen, Gegenproben). Seite der Leser: `winsys`
`fremd::tests` (Art, Verweis, fremder Besitzer, Leser als Besitzer, Schreibrecht des Lesers, vererbter Eintrag, fehlender Leser, zweiter
Leser, Liste eines anderen Lesers, Größengrenze), `modellwahl` `tests::windows_ort` (Ort, Form der SID, Prüfung der Bytes, Regel über die
Ziele, Dienst-SID des Halters); für die VM `winsys` `sys::windows::tests_fremd` (eigener Besitzer, eigene SID als Dienst, fehlender
Eintrag, Ordner statt Datei, Datei statt Ordner, Junction). Mit einem zweiten Konto zu
messen: Die Person liest ihre Liste und schreibt, löscht und benennt sie nicht um (je Fehler 5); eine andere Person liest sie nicht.

**Übergabe in die Ablage.** `anmeldung.uebergeben` (Abschnitt 4) schreibt `geheim\<SID>\<name>` atomar: neue Datei `.<name>.neu` mit
`winsys::eigen_anlegen` im Ordner des Kontos (ein Rest geht vorher), Inhalt, Schreiben auf den Datenträger, Umbenennen über den alten
Namen. Ein Leser sieht die alte oder die neue Datei. Der Halter liest die Datei bei jedem Einsatz neu, wie unter Linux.

**Pipe und Grenze je Person (W4).** 64 Instanzen und 16 Verbindungen je SID einer Person (Abschnitt 2.2). Die Grenze zählt offene
Verbindungen derselben gemessenen SID der Rolle `oberflaeche` und ohne Rolle; alle Verbindungen ohne gemessene SID zählen in einen
gemeinsamen Platz (Entscheid des Orchestrators, 01.12.2026). Sie gilt ab der Peer-Messung und vor dem Lesen der ersten Zeile. alt:
„Die Grenze zählt offene Verbindungen derselben SID der Rolle `oberflaeche`; sie gilt ab der Peer-Messung und vor dem Lesen der
ersten Zeile.“ Fall zweier
Personen (Außentest W12): P1 hält 16 Verbindungen offen; die 17. von P1 bekommt `halter.zu_viele` und wird geschlossen; eine
Verbindung von P2 und eine des Dienstteils werden danach angenommen. Schließt P1 eine Verbindung, nimmt der Halter wieder eine von P1
an. Grenze (hergeleitet): Halten drei Personen je 16 Verbindungen, bleiben 16 Instanzen für Hub und Brücke, weniger als die 32 aus
Abschnitt 3 (OPEN 32).

**Ereignisprotokoll.** Jede Zeile, die unter Linux ins Journal geht (Abbruch des Starts `<code>: <grund>`, `halter.leck_gesperrt`,
`halter.kette_fehler`, `halter.modellwahl_fehler`, `halter.eigenabfrage`, `halter.antwortform`), und die Zeile der Startform
`halter.unkonfiguriert` (nur Windows, Typ Warnung, oben „Startkonfiguration“), schreibt der Halter unter Windows mit
demselben Wortlaut als Text eines Ereignisses der Quelle `wb-halter` ins Protokoll „Application“ (Antwort zum Dienstrahmen, übernommen). Die
Quelle trägt der Installer ein. Festgelegt (Entscheid des Orchestrators, 02.12.2026; OPEN 34, geschlossen): eine Ereignis-ID 1 für alle
Zeilen, Typ Fehler (`EVENTLOG_ERROR_TYPE` 1) beim Abbruch des Starts, sonst Warnung (`EVENTLOG_WARNING_TYPE` 2); Text ist die Zeile ohne
ihr LF. Eine eigene ID hat nur das Ereignis nach einer gefangenen Panik: ID 2 (`ereignis::ID_PANIK`), Typ Fehler, Text
`halter.panik: Panik in einem Faden der Annahme, Ende mit 70` für einen Faden der Annahme und
`halter.panik: Panik im Faden der eigenen Abfrage, Ende mit 70` für den Faden der eigenen Abfrage (Abschnitt „Dienstlauf“, Punkt 7;
Entscheid des Orchestrators, 03.12.2026). alt: „Eine eigene ID hat nur das Ereignis nach einer Panik in einem Faden der Annahme: ID 2
(`ereignis::ID_PANIK`), Typ Fehler, Text `halter.panik: Panik in einem Faden der Annahme, Ende mit 70`“. Jede Zeile steht zusätzlich auf der Fehlerausgabe. Ein gescheitertes Schreiben ins Protokoll ändert keine Entscheidung des
Halters. Meldungstabelle (Paket-Vertrag, OPEN 41; Entscheid des Orchestrators, 03.12.2026): `werkbank-halter.exe` trägt eine Ressource
`RT_MESSAGETABLE` (Name 1, Sprache neutral) mit den IDs 1 und 2, je mit der Meldung `%1`. Die IDs tragen keine Bits für Stufe oder
Kunde; die Anzeige sucht die Meldung unter derselben vollen ID. Sobald die MSI `EventMessageFile` der Quelle auf das Programm setzt,
zeigt die Anzeige genau die Zeile, die heute nur als erster Einfügetext (`Properties[0]`) erscheint (hergeleitet). Gebaut: das
Bauskript `rust/crates/halter/build.rs` mit der Tabelle `rust/crates/halter/meldungen.rs` und dem Schreiber
`rust/crates/plattform/meldungen/ressource.rs`, ohne Werkzeug von Windows und ohne neue Abhängigkeit; es schreibt ein COFF-Objekt mit
der Sektion `.rsrc` und gibt es nur dem Linker des Programms. Tests `rust/crates/halter/tests/meldungen.rs` prüfen IDs und Bytes. Am
Mac mit GNU `ld` (mingw-w64) gelinkt und mit `llvm-readobj --coff-resources` gelesen; `lld-link`, der Kreuzbau und die Anzeige in
der VM sind nicht gemessen. Gebaut: die Wahl in `rust/crates/halter/src/ereignis.rs` (`ereignis::abbruch`, `ereignis::zeile`, Tests `abbruch_ist_fehler`,
`jede_andere_zeile_ist_warnung`), der Weg jeder Zeile des Journals über `Dienst::journal` (Test `jede_journalzeile_geht_ueber_das_journal`)
und unter Windows das Schreiben mit `dienstrahmen::sys::protokoll_ereignis_von` (`rust/crates/halter/src/main.rs`, Modul `windows`).
Nicht in der Windows-VM gemessen. alt: „Vorschlag: eine Ereignis-ID für alle Zeilen, Typ Fehler beim Abbruch des Starts, sonst Warnung
(OPEN 34). Stand des Baus: Bis zum Dienstrahmen gehen diese Zeilen mit demselben Wortlaut auf die Fehlerausgabe (Nachtrag Server unter
Windows).“

**Dienstrahmen (Antworten zum Dienstrahmen, übernommen im Entscheid des Orchestrators, 01.12.2026).**

- Dienst `wb-halter` unter dem virtuellen Konto `NT SERVICE\wb-halter`, Start automatisch, ohne Abhängigkeit. Der Dienst
  `wb-modellweg` (Dienstteil des Modellwegs) hängt an `wb-halter`.
- `RequiredPrivileges` nur `SeChangeNotifyPrivilege`, gesetzt und zurückgelesen von `wb-plattform --einrichten`
  (`plattform::einrichten::RECHTE_HALTER`; Vertrag `rust/spec/windows-einschluss/`, Abschnitt „Einrichtung durch den Installer“).
  Die Liste des Rahmens `dienstrahmen::konfig::RECHTE` bleibt unverändert; sie gilt hier nicht. Gemessen: Abschnitt 2.2 und OPEN 48.
  alt: „`RequiredPrivileges` nur `SeImpersonatePrivilege` und `SeChangeNotifyPrivilege`. Ohne `SeImpersonatePrivilege` scheitert
  die Peer-Messung (gemessen, Frage 1, Abschnitt 2.2).“
- `SERVICE_RUNNING` erst nach Schritt 4. Ein Abbruch des Starts endet mit `SERVICE_STOPPED` und dem Exit als
  `dwServiceSpecificExitCode` (Abschnitt 2.1).
- Stop und Shutdown: keine neue Verbindung, offene Aufrufe höchstens 8000 ms zu Ende führen, dann `SERVICE_STOPPED` mit Exit 0.
- Wiederanlauf nur nach einem Absturz (`FailureActionsOnNonCrashFailures` aus), nach 5 s, höchstens dreimal am Tag. Ein Exit 74 oder 78
  ist ein Fehler der Lage und startet den Dienst nicht neu.
- Der Rahmen kommt aus einem gemeinsamen Crate für `wb-plattform`, `wb-halter` und `wb-modellweg` (Plan, Schritt H-W2), mit eigener
  Prüfung durch Mutanten und eigenem Review.

**Dienstlauf (Plan H-W2; Entscheid des Orchestrators, 02.12.2026).** Der Rahmen ist `rust/crates/dienstrahmen`; seinen Vertrag führt der
Windows-Einschluss, Abschnitt „Nachtrag 02.12.2026: Dienstrahmen“ (`rust/spec/windows-einschluss/README.md`), Punkt 11 für den Einstieg
ohne Pipe des Rahmens. Der Halter nutzt diesen Einstieg, `dienstrahmen::sys::starten_frei` mit dem `FreierDienst` `wb-halter`, weil seine
Pipe aus `peerkanal` kommt (Schritt 4: Liste der SIDs, App-Container und eingeschränkte Token gemessen, Abschnitt 2.2) und die Startform
keine Pipe hat. Ablauf:

1. `main`: `dllsuche::haerten` (Exit 5), dann `starten_frei`. Startet den Halter nicht der Dienststeuerungs-Manager, steht die Zeile
   `wb-halter: nur als Windows-Dienst startbar; der Dienststeuerungs-Manager hat das Programm nicht gestartet (Fehler <n>)` auf der
   Fehlerausgabe (gewöhnlich Fehler 1063), und das Programm endet mit 69 wie der Plattformdienst. alt: Der Halter lief auch ohne
   Dienststeuerungs-Manager.
2. Rahmen: Handler eintragen, `SERVICE_START_PENDING`, Stop-Ereignis, dann der Lauf des Halters.
3. Lauf: Schritte 0 bis 3 (Tabelle „Stand des Baus“ unten). Ein Abbruch endet mit `SERVICE_STOPPED`, `ERROR_SERVICE_SPECIFIC_ERROR`
   (1066) und dem Exit als `dwServiceSpecificExitCode` (5, 64, 70, 74 oder 78); die Zeile `<code>: <grund>` steht auf der Fehlerausgabe
   und als Ereignis (Fehler, ID 1); das Programm endet mit demselben Code. Kein `SERVICE_RUNNING` davor.
4. Startform: `SERVICE_RUNNING`, die Zeile `halter.unkonfiguriert` (Warnung), Warten am Stop-Ereignis, keine Pipe.
5. Sonst Schritt 4 (Abbruch wie Punkt 3), `SERVICE_RUNNING`, dann `pipe::annehmen_pipe` mit dem Haltesignal aus dem Stop-Ereignis des
   Rahmens (`Halt::gestoppt(0)`; OPEN 41, geschlossen).
6. Stop und Shutdown: Der Handler meldet `SERVICE_STOP_PENDING` (Wartehinweis 9000 ms, `dienstrahmen::zustand::STOP_WARTEN_MS`; alt:
   8000 ms) und setzt das Stop-Ereignis. Der Hinweis liegt über Frist, Takt und Rand: `STOP_WARTEN_MS >= STOP_FRIST + HALT_TAKT +
   900 ms`, geprüft in `rust/crates/halter/tests/stopfrist.rs` (OPEN 49). Kein Faden nimmt
   eine neue Verbindung; offene Aufrufe bekommen höchstens 8000 ms (`pipe::STOP_FRIST`, `rust/crates/halter/src/pipe.rs:30`). Zwei Zahlen
   gelten nebeneinander: die Frist der offenen Aufrufe, 8000 ms, und die Zeit bis `SERVICE_STOPPED`, gemessen 8300 ms mit einer offenen
   Verbindung ohne Zeile (VM, 03.12.2026, Fall `offen`). Die Differenz ist hergeleitet aus dem Code: Der Faden des Laufs sieht das
   Stop-Ereignis spätestens nach einem Takt von 100 ms (`pipe::HALT_TAKT`, `pipe.rs:32`, Schleife `pipe.rs:398`), wartet dann
   höchstens `STOP_FRIST` auf offene Aufrufe (`pipe.rs:401` bis `pipe.rs:404`), kehrt zurück, und der Rahmen meldet `SERVICE_STOPPED`
   (`rust/crates/dienstrahmen/src/sys/windows.rs`, `frei_haupt`); dazu kommt der Takt der Messung (alle 50 ms ein Abfragen des
   Zustands). Die offene Verbindung schließt der Halter nicht selbst; sie endet mit dem Ende des Prozesses nach `SERVICE_STOPPED`.
   Gemessen endete sie beim Client nach 9194 ms ab dem Verbinden; der Stop kam frühestens 1000 ms nach dem Verbinden (das Skript wartet
   eine Sekunde), also höchstens 8194 ms nach dem Stop. Kein Aufruf blieb länger offen als Frist, Takt und Abbau. Erst wenn der Lauf zurückgekehrt ist, meldet der
   Rahmen `SERVICE_STOPPED` mit 0/0; das Programm endet mit 0. Die eigene Abfrage beginnt danach keine neue Runde.
7. Panik im Lauf: Der Rahmen fängt sie und beendet den Prozess mit 70 ohne `SERVICE_STOPPED`; der Dienststeuerungs-Manager zählt das als
   Absturz und startet nach den Rahmenwerten neu (5 s, höchstens dreimal am Tag). `catch_unwind` in `frei_haupt` fängt nur eine Panik
   im Faden des Dienstes, dem Faden, in dem der Rahmen `laufen` ruft (`rust/crates/dienstrahmen/src/sys/windows.rs:663`). Paniken in
   Fäden, die der Lauf selbst startet, fängt der Rahmen nicht: die 64 Fäden der Annahme an der Pipe aus `peerkanal`
   (`rust/crates/halter/src/pipe.rs:382`) und der Faden der eigenen Abfrage (`rust/crates/halter/src/main.rs:307`). Ihre Griffe
   verwirft der Halter, niemand wartet auf sie. Jeder dieser Fäden fängt eine Panik darum selbst (Entscheid des Orchestrators,
   03.12.2026; OPEN 47): Ein Halter, dessen Annahme stirbt oder dessen Abfrage tot ist, läuft nicht still weiter. Beide Wege enden
   gleich: eine Zeile auf der Fehlerausgabe, dann genau ein Aufruf des Endes `pipe::Panikende::enden` (`pipe.rs:209`; Aufruf in
   `nach_panik`, `pipe.rs:293`) mit dem Ereignis: Typ Fehler, ID 2 (`ereignis::ID_PANIK`, eine eigene ID neben der ID 1 aller übrigen
   Zeilen), Text die Zeile ohne LF. Das Ende ist ein Parameter; kein `cfg(test)` und keine Umgebungsvariable ändern es im
   Auslieferungsbau. Dort ist es `pipe::Prozessende` (`pipe.rs:219`, angelegt in `main.rs:302`, übergeben in `main.rs:308` und an
   `pipe::annehmen_pipe` in `main.rs:313`): Es schreibt das Ereignis mit der Quelle `wb-halter` ins Protokoll „Application“ und endet
   mit `std::process::exit(70)` (`dienstrahmen::PANIK`) ohne `SERVICE_STOPPED`; ein gescheitertes Schreiben ändert daran nichts. Der
   Dienststeuerungs-Manager zählt das als Absturz und startet nach den Rahmenwerten neu, wie bei einer Panik im Lauf selbst. Ein Lock,
   das der Faden dabei hielt, endet mit dem Prozess. Kehrt ein Ende zurück (nur im Test), endet der Faden.
   - In einem Faden der Annahme: Ein `catch_unwind` umfasst den ganzen Schritt des Fadens (`pipe.rs:386`), also `Annehmer::annehmen`,
     `SidRollen::aufrufer` und `Dienst::pipe_verbindung`. Eine Panik an jeder dieser Stellen ergibt darum genau einen Aufruf des
     Endes, nie zwei. Die Verbindung zählt beim Abwickeln nicht mehr als offen (`Offen::drop`, `pipe.rs:328`), der Stop wartet also
     nicht auf die Frist. Den Platz der Person gibt `Platz::drop` beim Abwickeln frei (`pipe.rs:156`). Die Zeile ist
     `halter.panik: Panik in einem Faden der Annahme, Ende mit 70` (`ereignis::PANIK_ZEILE`, Aufruf `pipe.rs:406`). alt: „Jeder Faden
     fängt eine Panik in `Dienst::pipe_verbindung` mit `catch_unwind` (`pipe.rs:300`). Danach zählt die Verbindung nicht mehr als
     offen (`fetch_sub` vor der Auswertung, `pipe.rs:303`). […] Eine Panik in `Annehmer::annehmen` selbst fängt der Faden nicht; dort
     läuft kein Code des Dienstes.“ alt: „Dann geschieht, hergeleitet aus dem Code und nicht gemessen: […] In einem Faden der Annahme:
     Ein Faden nimmt weniger an (`pipe.rs:245` bis `pipe.rs:260`). Nach 64 solchen Paniken nimmt keiner mehr an; der Dienst läuft
     weiter und bedient niemanden. Der Zähler `offen` bleibt um 1 zu hoch, weil `fetch_sub` hinter `d.pipe_verbindung` steht
     (`pipe.rs:252` bis `pipe.rs:255`). Beim Stop wartet `annehmen_pipe` darum die volle Frist von 8000 ms (`pipe.rs:266` bis
     `pipe.rs:269`), bevor der Lauf zurückkehrt und der Rahmen `SERVICE_STOPPED` meldet. Der Platz der Person gibt `Platz::drop` beim
     Abwickeln frei (`pipe.rs:154`). Ein Lock, das der Faden dabei hielt, bleibt vergiftet (OPEN 47). […] Die Panik erreicht den Lauf
     nicht (OPEN 47).“
   - Im Faden der eigenen Abfrage: Der Faden läuft in `pipe::eigenabfrage_faden` (`pipe.rs:304`). Ein `catch_unwind` umfasst die ganze
     Schleife `dienst::eigenabfrage_schleife`. Nach einer Panik steht die Zeile
     `halter.panik: Panik im Faden der eigenen Abfrage, Ende mit 70` (`ereignis::PANIK_ZEILE_ABFRAGE`, Aufruf `pipe.rs:314`) auf der
     Fehlerausgabe; dann folgt das Ende wie oben, mit derselben ID 2. Die Zeile hat eigene Worte, weil dieser Faden kein Faden der
     Annahme ist und das Protokoll sagen soll, welcher Faden starb; der Name `halter.panik` und die ID bleiben gleich, ein Filter auf
     ID 2 findet beide Wege. Die Naht der Tests ist die Abfrage selbst (`dienst::Abfrage`, `rust/crates/halter/src/dienst.rs:1426`);
     der Auslieferungsbau übergibt den Dienst. alt: „Im Faden der eigenen Abfrage gilt unverändert, hergeleitet aus dem Code und nicht
     gemessen: Die Panik beendet nur ihren Faden. Das Profil `release` hat kein `panic = "abort"` (`rust/Cargo.toml`, nur das Profil
     `ansicht` setzt es), der Prozess läuft also weiter. Der Text der Panik geht an die Fehlerausgabe, die ein Dienst ohne Konsole
     nicht sichtbar macht; es entsteht kein Ereignis und keine Kettenzeile. Der Lauf kehrt nicht zurück, der Dienst bleibt
     `SERVICE_RUNNING`, der Dienststeuerungs-Manager sieht keinen Absturz und startet nicht neu. Für die Laufzeit des Prozesses beginnt
     keine Runde der eigenen Abfrage mehr. Diese Panik erreicht den Lauf nicht; offen, nicht Teil des Entscheids vom 03.12.2026.“
   - Unter Linux (Entscheid des Orchestrators, 03.12.2026) läuft derselbe Faden der eigenen Abfrage über denselben Fänger
     `pipe::eigenabfrage_faden`, gestartet in `start::dienen` (`rust/crates/halter/src/start.rs:495`, Aufruf in `main.rs:147`). Nach
     einer Panik steht dieselbe Zeile `halter.panik: Panik im Faden der eigenen Abfrage, Ende mit 70` auf der Fehlerausgabe; sie geht
     wie jede Zeile des Halters ins Journal, ein Ereignisprotokoll gibt es unter Linux nicht. Dann folgt genau ein Aufruf des Endes. Das
     Ende ist hier `pipe::Haltende` (`pipe.rs:243`): Es merkt sich die Panik und setzt den Halt, statt `exit` zu rufen. Darauf kehrt
     `dienst::annehmen` nach höchstens einem Takt von 200 ms zurück, der Wächter `start::Socketweg` fällt und entfernt den Socket
     (`start.rs:518`), und der Lauf endet mit dem Code aus `Haltende::code` (`pipe.rs:260`, gelesen in `start.rs:519`): 70
     (`dienstrahmen::PANIK`) nach einer Panik, sonst 0. alt: „`start::socket_entfernen` entfernt den Socket (`start.rs:485`), und
     der Lauf endet mit dem Code aus `Haltende::code` (`pipe.rs:260`, gelesen in `start.rs:486`)“. Es gibt damit einen Code für „Panik, bitte neu starten“ auf allen Systemen.
     Die Einheit `wb-halter.service` (`rust/paket/ubuntu-26.04-x64/wb-halter.service`, Zeilen 20 und 21) setzt `Restart=on-failure`
     und `RestartPreventExitStatus=5 64 74 78`; 70 steht nicht darin, systemd startet den Halter also neu. Die Einheit bleibt
     unverändert. Kein Testschalter im Auslieferungsbau: Die Naht ist der Parameter `abfrage` von `start::dienen`, `main.rs` übergibt den
     Dienst. alt: „Unter Linux startet der Halter denselben Faden der eigenen Abfrage (`main.rs:127`), aber ohne Fänger: Dort ruft er
     `dienst::eigenabfrage_schleife` direkt, und eine Panik beendet nur diesen Faden. Der Entscheid gilt für den Dienst unter Windows.
     Ein `exit(70)` aus dem Faden ließe unter Linux den Socket liegen, den sonst `start::socket_entfernen` nach der Annahmeschleife
     entfernt; offen (Abschnitt 14, OPEN 47).“
   - Die Annahme unter Linux (Entscheid des Orchestrators, 03.12.2026): `dienst::annehmen` (`rust/crates/halter/src/dienst.rs:1416`)
     startet je Verbindung einen Faden (`dienst.rs:1433`). Ein `catch_unwind` umfasst dort `Dienst::verbindung` (`dienst.rs:1435`).
     Nach einer Panik steht die Zeile `halter.panik: Panik in einem Faden der Annahme, Ende mit 70` (`ereignis::PANIK_ZEILE`, Aufruf
     `dienst.rs:1440`) auf der Fehlerausgabe und damit im Journal; dann folgt genau ein Aufruf des Endes. Die Zeile ist dieselbe wie
     unter Windows, denn auch dieser Faden ist ein Faden der Annahme. Das Ende ist ein Parameter von `dienst::annehmen`; in
     `start::dienen` ist es dasselbe `pipe::Haltende` wie beim Faden der eigenen Abfrage (`start.rs:510`). Es setzt den Halt, die
     Schleife kehrt zurück, der Wächter `start::Socketweg` entfernt den Socket (`start.rs:518`), und der Lauf endet mit 70. alt:
     „(`start.rs:486`). Es setzt den Halt, die Schleife kehrt zurück, `start::socket_entfernen` entfernt den Socket
     (`start.rs:493`)“. Der Wächter
     `dienst::Offen` (`dienst.rs:1390`, angelegt in `dienst.rs:1430`) zählt eine Verbindung als offen, bevor ihr Faden startet. Sein
     `Drop` (`dienst.rs:1402`) zählt sie wieder herunter, auch beim Abwickeln einer Panik und wenn der Faden nicht startet; der Zähler
     `offen` bleibt also nicht zu hoch. Das Lock eines panischen Fadens endet mit dem Lauf. Kein Testschalter im Auslieferungsbau:
     Die Naht der Tests ist der vorhandene `Speicher` des Dienstes (`Dienst::mit_speicher`); ein Test übergibt einen Speicher, der
     beim Lesen panisch wird. alt: „Die Annahme unter Linux (`dienst::annehmen`, `rust/crates/halter/src/dienst.rs:1390`) fängt die
     Panik einer Verbindung nicht, hergeleitet aus dem Code und nicht gemessen: Jede Verbindung läuft in einem eigenen Faden
     (`dienst.rs:1401` bis `dienst.rs:1404`) ohne `catch_unwind`. Eine Panik in `Dienst::verbindung` beendet nur diesen Faden; ihr
     Text geht über den Standard-Haken auf die Fehlerausgabe und damit ins Journal. Das `fetch_sub` danach läuft nicht, der Zähler
     `offen` bleibt also um eins zu hoch. Nach `VERBINDUNGEN_MAX` (128) solchen Paniken schließt die Schleife jede neue Verbindung
     unbeantwortet, der Halter läuft aber weiter und endet nicht mit 70. Ein Lock, das der Faden hielt, bleibt vergiftet. Dafür gibt
     es keinen Entscheid; gebaut ist nichts (OPEN 47).“
   - Der Hauptweg unter Linux (Entscheid des Orchestrators, 03.12.2026): Ab dem Moment, in dem der Socket liegt, besitzt ihn der
     Wächter `start::Socketweg` (`rust/crates/halter/src/start.rs:466`, angelegt in `main.rs:124`). Sein `Drop` (`start.rs:479`)
     ruft `start::socket_entfernen` genau einmal: am Ende von `start::dienen` (`start.rs:518`), bei einem Fehler von
     `set_nonblocking` (`main.rs:130`) oder beim Abwickeln einer Panik. Den Rest von `linux::lauf` umfasst
     `pipe::Haltende::abfangen` (`rust/crates/halter/src/pipe.rs:273`, Aufruf in `main.rs:128`) mit einem `catch_unwind`, also
     `set_nonblocking`, `Dienst::neu`, `start::dienen` und die Annahmeschleife im Hauptfaden. Nach einer Panik dort steht die Zeile
     `halter.panik: Panik in einem Faden der Annahme, Ende mit 70` (`ereignis::PANIK_ZEILE`) einmal auf der Fehlerausgabe, das Ende
     wird einmal gerufen, und der Lauf endet mit 70 (`dienstrahmen::PANIK`) statt mit 101. Hat ein Faden das Ende schon gerufen
     (`Haltende::code` ist 70), schreibt `abfangen` keine zweite Zeile (`pipe.rs:275`). Der Standard-Haken für Paniken schreibt
     vorher seinen eigenen Text („thread … panicked at …“) auf die Fehlerausgabe; er bleibt unverändert. Eine Panik vor dem Socket,
     etwa in `start::starten`, endet weiter nach den Regeln von Rust mit 101; es liegt dann kein Socket. Kein Testschalter im
     Auslieferungsbau: Im Hauptfaden ruft der Halter keine Naht der Tests (keinen Speicher, keine Abfrage, keinen `Annehmer`).
     Die kleinste Naht ist darum der Parameter `lauf` von `Haltende::abfangen`; `main.rs` übergibt den Rest des Laufs, ein Test
     eine Funktion, die panisch wird. alt: kein Unterpunkt zum Hauptweg; eine Panik im Hauptfaden endete mit 101 und ließ den
     Socket liegen (OPEN 47).
   - Tests in `rust/crates/halter/tests/panik.rs`, auf allen Systemen: `panik_ruft_das_ende_genau_einmal`,
     `panik_in_annehmen_ruft_das_ende_genau_einmal`, `panik_in_annehmen_laesst_den_anderen_faden`,
     `panik_in_eigenabfrage_ruft_das_ende_genau_einmal`, `eigenabfrage_ohne_panik_ruft_kein_ende`, `normale_verbindung_ruft_kein_ende`,
     `haltende_setzt_den_halt_und_liefert_70`, `haltende_ohne_panik_liefert_0`,
     `abfangen_ohne_panik_liefert_den_code_des_laufs`, `abfangen_nach_panik_liefert_70_und_setzt_den_halt`, die Kindprozesse
     `hauptweg_panik_endet_mit_70_und_einer_zeile` (Exit 70, die Zeile der Annahme einmal) und
     `hauptweg_panik_nach_panik_im_faden_schreibt_keine_zweite_zeile` (erst die Abfrage panisch, dann der Hauptweg: Exit 70, die Zeile
     der Abfrage einmal, keine Zeile der Annahme; beide gemessen unter macOS)
     und je Weg ein Kindprozess mit dem Ende des Auslieferungsbaus (`prozessende_endet_mit_70`, `prozessende_annehmen_endet_mit_70`,
     `prozessende_abfrage_endet_mit_70`; gemessen unter macOS: Exit 70 und die Zeile auf der Fehlerausgabe). In der Windows-VM
     gemessen am 03.12.2026 (Wegwerf-Klon, Konto messung): je Weg Exit 70 und genau ein Ereignis der Quelle `wb-halter`, ID 2, Stufe
     Fehler, mit der Zeile als Text. alt: „In der Windows-VM nicht gemessen.“ Nur unter Linux:
     `dienen_nach_panik_entfernt_den_socket_und_endet_mit_70` fährt `start::dienen` in einem Kindprozess
     mit einer Abfrage, die beim ersten Blick panisch wird, und prüft Exit 70, die Zeile genau einmal und den entfernten Socket.
     `dienen_nach_panik_einer_verbindung_entfernt_den_socket_und_endet_mit_70` tut dasselbe mit einer Verbindung, die in
     `Dienst::verbindung` panisch wird, und der Zeile der Annahme. `annahme_panik_ruft_das_ende_genau_einmal_und_gibt_den_platz_frei`
     prüft an `dienst::annehmen` mit einem Platz: genau ein Aufruf, danach wird eine Verbindung wieder bedient. Dazu kommt
     `annahme_ohne_panik_ruft_kein_ende`. Zum Hauptweg mit Socket: `hauptweg_panik_entfernt_den_socket_und_endet_mit_70` (der
     Hauptweg wird panisch, während er den Wächter besitzt) und
     `hauptweg_panik_nach_panik_einer_verbindung_entfernt_den_socket_mit_einer_zeile` (erst eine Verbindung panisch, dann der
     Hauptweg nach `start::dienen`); beide prüfen Exit 70, die Zeile der Annahme genau einmal und den entfernten Socket. Unter Linux
     gemessen am 03.12.2026: alle grün, je Exit 70 und der Socket entfernt; Clippy ohne Befund, die Mutanten im Diff gefangen.
     alt: „Unter Linux nicht gemessen.“ alt: dieselbe Liste ohne `abfangen_*` und `hauptweg_*`. alt: „[…] und prüft Exit 70, die Zeile genau einmal und den
     entfernten Socket; unter Linux nicht gemessen.“ alt: dieselbe Liste ohne die Tests des Endes `Haltende` und ohne den Test nur
     unter Linux.
   - Kennung des Sockets (Entscheid des Orchestrators, 17.12.2026): Nach dem Binden schreibt der Halter einen Zufallswert
     (16 Byte als 32 kleine Hexziffern) in die Datei `halter.sock.id` neben dem Socket, 0600 im eigenen Ordner 0700, angelegt oder
     geleert, nie über einen Verweis (`start::socket_kennzeichnen`). Der Wächter entfernt den Socket am Ende nur, wenn Gerät und
     Inode noch die eigenen sind und `halter.sock.id` noch die eigene Kennung enthält; dann entfernt er auch die Datei der Kennung.
     Fehlt die Kennung oder weicht sie ab, bleibt der Socket liegen, und auf der Fehlerausgabe steht einmal
     `halter.socket_fremd: Socket nicht entfernt, Kennung fehlt oder weicht ab`. alt: entfernt wurde, solange Gerät und Inode die
     eigenen waren. Grund: ext4 gibt eine frei gewordene Inode-Nummer sofort neu aus; ein danach von einem anderen Programm am Pfad
     gebundener Socket trug dasselbe Paar, und das Ende des ersten Halters entfernte ihn (CI unter Ubuntu, Test
     `socket_entfernen_nur_den_eigenen`). Tests in `rust/crates/halter/tests/anlauf.rs`: `socket_entfernen_nur_den_eigenen`,
     `socket_entfernen_bei_wiederverwendeter_inode` (Wiederverwendung nachgestellt, mit Gegenprobe, dass Gerät und Inode allein
     übereinstimmen) und `socket_entfernen_bei_echter_wiederverwendung` (bindet und entfernt bis zu 64-mal, bis das Dateisystem eine
     Inode-Nummer wiederverwendet; tmpfs und btrfs zählen hoch, dort prüft er nichts).
   - Austausch zwischen Prüfung und Entfernen (Nachtrag 18.12.2026, Entscheid des Orchestrators, 18.12.2026): Der Wächter
     benennt `halter.sock` zuerst atomar um, unter `halter.sock.weg.` und 32 neuen zufälligen kleinen Hexziffern im selben Ordner,
     ohne ein Ziel zu ersetzen (`renameat2` mit `RENAME_NOREPLACE`; `start::socket_entfernen`). Er prüft Gerät, Inode und Kennung am
     umbenannten Eintrag und entfernt nur diesen. Ein Socket, den ein anderes Programm nach der Prüfung unter `halter.sock` bindet,
     bleibt darum liegen. Ein fremder Eintrag geht ohne Ersetzen unter `halter.sock` zurück. Ist der Name inzwischen neu belegt,
     bleibt der fremde Eintrag unter dem Zufallsnamen liegen, und auf der Fehlerausgabe steht einmal
     `halter.socket_verlegt: fremder Eintrag nicht zurueckgelegt, halter.sock ist neu belegt; er liegt unter <Name>`. Fehlt
     `halter.sock`, ändert er nichts; scheitert das Umbenennen anders oder fehlt der Zufall, ändert er ebenfalls nichts. Solange der
     Eintrag beiseite liegt, scheitert eine Verbindung zu `halter.sock`. Denselben Weg nimmt der Start (Schritt 4,
     `start::endpunkt`) für einen toten eigenen Socket: Er benennt ihn beiseite, vergleicht Gerät und Inode am umbenannten Eintrag
     mit dem zuvor angesehenen und entfernt nur diesen; danach bindet er neu. Ein anderer Eintrag geht ohne Ersetzen zurück, und
     der Start endet mit 74. Bindet ein anderes Programm nach der Prüfung `halter.sock`, bleibt sein Socket, und der Start endet
     mit 74. alt: Der Start sah den toten Socket zweimal an und entfernte danach den Eintrag unter `halter.sock`.
     Grenze: Den Ordner `wb-halter` (0700, eigener Eigentümer, in `/run/user/<uid>`) ändern nur Prozesse derselben uid und root.
     Der Halter läuft als Nutzereinheit unter der uid der Person; ein solcher Prozess kann den Socket ohnehin jederzeit selbst
     entfernen. Gruppe und fremde Nutzer erreichen den Ordner nicht. Ganz schließen lässt sich der Austausch gegen dieselbe uid nicht:
     Unix entfernt einen Eintrag nur über seinen Namen. Ein Prozess derselben uid, der den Zufallsnamen im Ordner liest und den
     Eintrag zwischen Prüfung und Entfernen dort austauscht, bleibt das verbleibende Fenster. Er gewinnt dabei nichts, was er nicht
     schon hat. macOS und Windows betrifft das nicht: Unter macOS startet der Halter nicht (Exit `Intern`, `start` nur unter
     Linux), unter Windows bedient er eine benannte Pipe ohne Eintrag im Dateisystem. Tests in `rust/crates/halter/tests/anlauf.rs`:
     `endpunkt_laesst_einen_austausch_nach_der_pruefung` (Naht `start::endpunkt_mit`: fremder Socket nach der Prüfung bleibt, 74;
     ohne Austausch entfernt und neu gebunden; ohne Eintrag kein Aufruf der Naht),
     `socket_entfernen_laesst_einen_austausch_nach_der_pruefung` (die Naht `start::socket_entfernen_mit` bindet nach der Prüfung
     einen fremden Socket unter `halter.sock`; er bleibt und nimmt an) und `socket_entfernen_legt_ein_fremdes_zurueck` (Zurücklegen,
     belegter Name mit `Verlegt`, inzwischen verschwundener Eintrag) und `ende_zeile_je_ergebnis` (die Zeile des
     Wächters je Ergebnis, `start::ende_zeile`). alt: Der Wächter prüfte `halter.sock` und entfernte danach den
     Eintrag unter demselben Namen; ein Austausch dazwischen wurde entfernt.
8. Rechte, Wiederanlauf und Ereignisquelle setzt der Installer (Paketvertrag, Teil B3); die Werte sind die des Rahmens.

Gebaut, unter Linux geprüft (Clippy, Tests, Mutanten im Diff) und im Kreuzbau für `x86_64-pc-windows-gnu` und
`x86_64-pc-windows-msvc`; gegengelesen vom Eigentümer des Rahmens. In der Windows-VM gemessen am 03.12.2026 (Wegwerf-Klon, Bau des
Kopfs mit dem Dienstlauf, Programm als `lib\wb-halter.exe` mit `LocalDumps\wb-halter.exe` `DumpCount` 0 wie die MSI), alle Fälle grün:
- Schritt 0 als Dienstkonto: mit `DumpCount` 0 läuft der Dienst (der Ausschluss bei WER gelingt unter `NT SERVICE\wb-halter`, der Wert
  `wb-halter.exe` steht danach unter `ExcludedApplications` des Dienstkontos); ohne `DumpCount` endet der Start mit 1066/5 und dem
  Ereignis `halter.kernabbild` (Fehler, ID 1).
- Startform: `SERVICE_RUNNING`, keine Pipe, Warnung ID 1 `halter.unkonfiguriert`; Stop bis `SERVICE_STOPPED` 1137 ms, Exit 0/0.
- Gültige Datei: `SERVICE_RUNNING`, Pipe da, kein Ereignis; 100 von 100 Verbindungen mit Peer-Messung beantwortet.
- Stop mit offener Verbindung: `SERVICE_STOPPED` nach 8300 ms, Exit 0/0; die Verbindung endete beim Client nach 9194 ms ab dem Verbinden
  (Punkt 6).
- Absturz (`taskkill /F`): neuer Prozess `SERVICE_RUNNING` nach 5946 ms.
- Ohne `SeImpersonatePrivilege` (`RequiredPrivileges` nur `SeChangeNotifyPrivilege`): 100 von 100 Verbindungen mit Peer-Messung
  beantwortet (OPEN 48).
- Kaputte Datei: `SERVICE_STOPPED` 1066/78, Fehler ID 1 `halter.konfig`, nach 8 s weiter gestoppt (kein Wiederanlauf); der Zustand
  `SERVICE_RUNNING` kam in der Abfrage alle 100 ms nicht vor.
- Ohne Dienststeuerungs-Manager: Exit 69, Zeile mit Fehler 1063.
alt: „nicht in der Windows-VM gemessen.“ alt: „Gebaut, am Mac geprüft und im Kreuzbau; nicht in der Windows-VM gemessen.“ (Die Prüfung
lief unter Linux, nicht am Mac.) Der Skriptsatz der VM: Start mit gültiger Datei, Startform, kaputte Datei, Stop, Absturz und
Wiederanlauf, dazu ein Lauf ohne `SeImpersonatePrivilege`.

**Speicherabbild (Entscheid des Orchestrators, 01.12.2026, W7; Ergebnis E5).** Gegen ein Abbild gibt es keinen eigenen Mechanismus über
das Dienstkonto hinaus: Eine Person ohne Adminrechte öffnet einen Prozess unter `NT SERVICE` nicht (hergeleitet; Außentest W6 und
W13). Für Abbilder der Fehlerberichterstattung gilt, was E5 für `wb-dienst` ergibt, für `wb-halter` genauso: Der Installer setzt unter
`HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\wb-halter.exe` den Wert `DumpCount` (`REG_DWORD`) auf 0. Jedes
Programm mit einem Geheimnis prüft diesen Wert für sich beim Start; fehlt er oder ist er nicht 0, endet es mit Exit 5. Für den Halter
ist das Schritt 0 unter Windows, Exit 5 `halter.kernabbild`. Dass `DumpCount` 0 jedes Abbild der Fehlerberichterstattung verhindert, ist
in diesem Vertrag nicht gemessen (Außentest W13).

**Zertifikatspeicher (Entscheid des Orchestrators, 01.12.2026, W5).** Der Halter ändert keinen Zertifikatspeicher; die Firma verlangt
für die Freigabe „Truststore unverändert“. Sein eigener Weg zum Ziel prüft TLS gegen den Speicher des Systems (`native-tls` mit
SChannel, hergeleitet, nicht unter Windows gebaut). Der Weg des Vertrauens von copilot in die Wegwerf-CA des Modellwegs ist offen; die Kandidaten nennt Vertrag 8
(`rust/spec/modellweg/README.md`, Abschnitt 17a.9, Nachtrag W5, berichtigt). alt: „Das Vertrauen von copilot in die Wegwerf-CA des Modellwegs regelt Vertrag 8 (…).“

**Entfernen (Entscheid des Orchestrators, 01.12.2026, W8; Nachtrag 03.12.2026).** Unter Windows gilt (Entscheide des Orchestrators,
03.12.2026, zu OPEN 42 des Paketvertrags):

- **`msiexec /x` ohne Schalter** (`wb-plattform --entfernen`) löscht keine Daten des Halters: `geheim\`, `protokoll\`, `modellwahl\` und
  `halter.json` bleiben, mit ihnen `halter\` und die Ebene.
- **`msiexec /x` mit `PURGE=1`** (`wb-plattform --entfernen --alles`), das ausdrückliche Entfernen aller Daten durch einen
  Administrator, löscht in einer eigenen Ebene `halter.json`, `geheim\` mit allen Ordnern der Konten, `protokoll\` (die Kette) und
  `modellwahl\` samt Inhalt, danach `halter\` und die Ebene.
- **Ein Upgrade** löscht nichts davon.
- **Der Rollback einer Erstinstallation, die nie durchging** (die Marke `erst-offen` des Laufs steht; Paketvertrag, Teil B4), löscht
  `geheim\` und `protokoll\` samt Inhalt, die der Halter beim Start in Schritt 3 anlegte, nur innerhalb der eigenen Ebene und eines
  eigenen `halter\`. Grund (Entscheid des Orchestrators, 03.12.2026, OPEN 42 a): „die Marke belegt, dass die Installation nie durchging,
  die Daten stammen also aus diesem Lauf.“ Ohne diese Regel hielten die beiden Ordner `halter\`, die Marke und die Ebene fest, und jede
  neue Erstinstallation bräche ab.

Jedes Löschen eines dieser Ordner folgt keinem Reparse-Punkt: Ein Reparse-Punkt darin geht als Eintrag, sein Ziel bleibt. Gelöscht wird
nur, wenn der Ordner die Liste trägt, die `winsys::eigen_anlegen` dem Halter gibt, und jeder Eintrag darin dem Dienstkonto gehört; sonst
bleibt der Ordner ganz (Plattform-Vertrag `rust/spec/windows-einschluss/README.md`, Nachtrag „Einrichtung durch den Installer“, Punkt 9,
„Das Löschen eines Baums“). Das Löschen ist endgültig; ein Rollback des Entfernens bringt nichts zurück. Vor dem Löschen eines Ordners
schreibt `wb-plattform` das Ereignis 299 mit der Zahl seiner Einträge (Entscheid des Orchestrators, 03.12.2026, Punkt 5; Paketvertrag,
Nachtrag „Entfernen und `PURGE=1`“, Punkt 7). Die Form des ausdrücklichen Entfernens steht im Paketvertrag (Nachtrag „Entfernen und `PURGE=1` (Teil B4,
OPEN 42 b)“). Grund für die Vorgabe ohne Löschen: wie `purge` unter Linux; eine Deinstallation beim Aktualisieren darf keine Spur
löschen, und wer die Daten behalten will, deinstalliert ohne den Schalter.

alt: „Die Deinstallation löscht die Ablage (`geheim\` mit allen Ordnern der Konten) und die Modellliste (`modellwahl\`). Die Kette
(`protokoll\`) löscht nur das ausdrückliche Entfernen aller Daten. Ein Upgrade löscht nichts davon. Die Form des ausdrücklichen
Entfernens legt der Paketvertrag fest (Plan, Schritt H-W8). Grund: wie `purge` unter Linux; eine Deinstallation beim Aktualisieren darf
keine Spur löschen.“ Die Deinstallation ohne Schalter löscht die Ablage und die Modellliste nicht mehr (Entscheid des Orchestrators,
03.12.2026, zu OPEN 42 b: „Daten des Halters bleiben“).

**Schutz im Ruhezustand (Entscheid des Orchestrators, 01.12.2026, W9).** Nur die DACL, kein DPAPI, auch nicht unter dem Dienstkonto.
Annahme (Entscheid des Orchestrators, 01.12.2026, W9): Gegen das Lesen der ausgeschalteten Platte schützt BitLocker des Rechners; der
Vertrag nimmt an, dass Rechner mit dem Halter mit BitLocker verschlüsselt sind. Nicht gemessen und nicht geprüft. Grund: DPAPI unter dem
Dienstkonto schützt nur vor dem Lesen der ausgeschalteten Platte, und das deckt BitLocker; DPAPI bände die Ablage an das Profil des
Dienstes. OPEN 6 ist damit für Windows geschlossen.

**Stand des Baus (Nachtrag Start unter Windows, 01.12.2026).** Gebaut und am Mac sowie im Kreuzbau für `x86_64-pc-windows-gnu` geprüft,
nicht in der Windows-VM gemessen. Das Programm ist `werkbank-halter` (`rust/crates/halter/src/main.rs`, Modul `windows`); die Reihenfolge
der Schritte 2 und 3 steht in `rust/crates/halter/src/start_windows.rs` und läuft gegen eine Schicht des Systems (`System`, unter Windows
die Aufrufe von `winsys`, in den Tests eine Attrappe). Jeder Aufruf des Systems geht über `winsys`; der Halter hat kein `unsafe`.

| Schritt | gebaut | Fehler |
|---|---|---|
| vor 0 | `dllsuche::haerten("werkbank-halter")` als erste Anweisung von `main` (Bibliotheken nur aus `System32`) | 5 |
| 0 | `winsys::kernabbild_abschirmen`: Ausschluss aus der Fehlerberichterstattung, dann `DumpCount` `REG_DWORD` 0 unter `LocalDumps\werkbank-halter.exe` (der Dateiname des eigenen Programms, OPEN 37) | 5 `halter.kernabbild` |
| 1 | kein Argument außer dem Namen des Programms | 64 `halter.aufruf` |
| — | `%ProgramData%` vom System (`winsys::programmdaten`: der rohe Registrywert mit dem Laufwerk des Windows-Verzeichnisses, Vertrag Windows-Einschluss, Nachtrag „Ort ohne Umgebung“; Entscheid des Orchestrators, 02.12.2026; alt: `SHGetKnownFolderPath`), nie aus der Umgebung; die eigene SID (`winsys::eigene_sid`) | 70 `halter.intern` |
| 2 | `agent-workbench` mit `winsys::eltern_oeffnen` (Besitzer Administratoren oder `SYSTEM`, kein anderes Konto mit `DELETE`, `FILE_DELETE_CHILD`, `WRITE_DAC`, `WRITE_OWNER`, `GENERIC_ALL` oder `MAXIMUM_ALLOWED` in einem Eintrag, der für den Ordner selbst gilt); `halter` und `halter.json` mit `winsys::verwaltet_oeffnen_leser` und den Lesern [eigene SID, SID von `NT SERVICE\wb-modellweg`] (Regel dieses Abschnitts; kein Leser erhält ein Schreibrecht, am Ordner bleibt `FILE_ADD_SUBDIRECTORY` dem Halter; alt: `winsys::verwaltet_oeffnen` mit der eigenen SID als Leser; der Ordner darf dem Dienstkonto `FILE_ADD_SUBDIRECTORY` geben, die Datei kein Schreibrecht); höchstens 1048576 Byte; Form `$defs/konfig_windows` (`konfig::lesen_als`); Dienstnamen mit `winsys::konto_sid` und den Regeln 1 bis 5 (`konfig::dienstrollen`) | 78 `halter.konfig` |
| 3 | `geheim` mit `winsys::eigen_oeffnen` und `winsys::nicht_umgelenkt`; fehlt er, `winsys::eigen_anlegen` | 78 `halter.ablage_rechte` |
| 3 (Kette) | `protokoll` wie `geheim`; ein Rest von `.halter-schreibprobe` geht, die Probe entsteht mit `winsys::eigen_anlegen` und geht wieder; jede Datei `halter*.jsonl` (ohne Rücksicht auf Groß- und Kleinschreibung, NTFS unterscheidet sie nicht) mit `winsys::eigen_oeffnen` | 78 `halter.kette_rechte` |
| 4 | `peerkanal::Server::anlegen` mit Name `wb-halter`, 64 Instanzen und je einer Erlaubnis ohne App-Container für jede SID aus `konten` und jede Dienst-SID der Rollen; `pk.name_belegt` und `pk.anlegen_fehlgeschlagen` | 74 `halter.pipe_belegt` |
| 4 | eine Vorgabe, die `peerkanal` abweist (keine oder mehr als 64 Erlaubnisse, OPEN 38) | 70 `halter.intern` |
| nach 4 | der Server über die Pipe (Nachtrag Server unter Windows, unten); alt: „Server über die Pipe (Plan, H-W4) und Dienstrahmen (H-W2) fehlen: Der Halter gibt die Pipe zurück und endet mit 70 `halter.intern` (fail closed), bis der Server gebaut ist“ | — |

Die Zeile `<code>: <grund>` steht auf der Fehlerausgabe und als Ereignis vom Typ Fehler im Protokoll (Abschnitt „Ereignisprotokoll“;
OPEN 34, geschlossen). alt: „geht bis zum Dienstrahmen auf die Fehlerausgabe, nicht ins Ereignisprotokoll (OPEN 34)“. Tests im
Bau: `start_windows::tests` (Reihenfolge, jede Gegenprobe je Schritt, Ordner zwischendurch angelegt, Namen der Kettendateien, Schritt 4
ohne System), `konfig::tests` (`windows_form_gut`, `windows_form_gegenproben`, `sid_einer_person`, `name_eines_dienstes`,
`dienstnamen_regeln`, `lokaler_server_unter_windows`), die Fälle `kw-*` in `tests/faelle.rs`, und in `winsys` `liste::tests`
(`verwaltete_beschreibungen_bestehen`, `verwaltet_gegenproben`, `eltern_regel`). Was nur Windows zeigt (die Aufrufe von `winsys` am echten
System, die Pipe), misst die Windows-VM (Außentest W11 und der Block zusammen mit dem Server). Für den Klon der VM, erhöht und ohne
Ebene, stehen in `tests/ebene_windows.rs` zwei ignorierte Tests (Entscheid des Orchestrators, 01.12.2026): die Ebene als Junction auf einen
Ordner der Person (`eltern_oeffnen` gibt `Umgelenkt`, der Start endet mit 78 `halter.konfig`) und ein vorab von der Person angelegter
`halter\` (`verwaltet_oeffnen` gibt `Fremd`, der Start endet mit 78 `halter.konfig`).

**Stand des Baus: Server unter Windows (Nachtrag Server unter Windows, 01.12.2026).** Gebaut, am Mac über die Nähte und im Kreuzbau
für `x86_64-pc-windows-gnu` geprüft, nicht in der Windows-VM gemessen. Der Server ist derselbe wie unter Linux (`rust/crates/halter/src/dienst.rs`);
er arbeitet auf einem Strom mit Lesefrist (`strom.rs`: unter Linux der Socket, unter Windows `peerkanal::Verbindung` mit `lesefrist`) und auf
einer Schicht der Platte (`speicher.rs`: unter Linux die Ablage der Person, unter Windows `ablage_windows.rs` mit `winsys`). Unter Linux ändert
sich kein Verhalten; die Linux-Suite `tests/dienst.rs` besteht unverändert.

| Teil | gebaut | Code |
|---|---|---|
| Annehmen | 64 Fäden warten je in `peerkanal::Server::annehmen` (`pipe::annehmen_pipe`, Quelle `pipe::Pipe`); ein Client, den die Liste durchlässt, bekommt das Hallo und wird mit seiner SID übergeben; einen abgewiesenen Client meldet `peerkanal` nur an seinen Haken (OPEN 42) | — |
| Rolle (Stufe 2) | `pipe::SidRollen`: ohne SID, mit `appcontainer_sid`, mit `eingeschraenkt` nicht genau `false` (auch unmessbar) keine Rolle; Dienst-SID von `hub` oder `bruecke` diese Rolle als Vertreter; SID aus `konten` `oberflaeche`; jede andere SID keine Rolle | `halter.peer` |
| Grenze (Stufe 2a) | `pipe::Grenze` mit dem Schlüssel `pipe::platz_schluessel`: 16 offene Verbindungen je gemessener SID, gezählt über die Rolle `oberflaeche` und die Verbindungen ohne Rolle derselben SID; ohne gemessene SID ein gemeinsamer Platz von 16 (`pipe::OHNE_SID`); ab der Rolle und vor der ersten Zeile; die 17. bekommt die Zeile mit `id` `null` und wird geschlossen; der Platz wird beim Ende der Verbindung frei, auf jedem Weg; Hub und Brücke ohne Grenze (Entscheid des Orchestrators, 01.12.2026). Fall: 17 Verbindungen ohne Rolle derselben SID, die 17. bekommt `halter.zu_viele` vor dem Lesen; das Fallformat aus Abschnitt 12 bildet nur einzelne Anfragen ab, darum prüfen ihn die Tests `ohne_rolle_die_17_derselben_sid`, `ohne_sid_ein_gemeinsamer_platz`, `platz_nach_der_frist_frei` und `ohne_rolle_ueber_den_server` in `rust/crates/halter/tests/pipe.rs` und `grenze_ohne_rolle` und `platz_auch_ohne_rolle` in `rust/crates/halter/src/pipe.rs`. alt: „`pipe::Grenze`: 16 offene Verbindungen je SID der Rolle `oberflaeche`, ab der Rolle und vor der ersten Zeile; die 17. bekommt die Zeile mit `id` `null` und wird geschlossen; Hub und Brücke ohne Grenze“ | `halter.zu_viele` |
| Vertreter (Stufe 7, 15a) | `konto` nur vom Vertreter der Rolle `bruecke`, sonst Stufe 7; beim Vertreter fehlt es oder steht nicht in `konten`: Stufe 15a; danach gilt `konto` in den Stufen 16 und 17 und für `schluessel.vorhanden` | `halter.rolle`, `halter.vertreter` |
| Übergabe | Kettenzeile `halter.anmeldung_uebergeben` vor der Wirkung (Dateien der Kette vorher mit eigener Liste, unten), dann `geheim\<SID>\.<name>.neu` mit `winsys::eigen_anlegen`, Inhalt mit LF, `FlushFileBuffers`, Umbenennen über den alten Namen; der Ordner des Kontos entsteht bei der ersten Übergabe mit `winsys::eigen_anlegen`; eine Kette, die sich nicht fortsetzen lässt, legt nichts ab | `halter.intern` |
| Ablage lesen | bei jedem Einsatz neu: `modell.*` direkt in `geheim`, die übrigen Arten in `geheim\<SID>` je Konto aus `konten`; jede Datei mit `winsys::eigen_oeffnen` und `winsys::nicht_umgelenkt`, Form wie 2.3 | — |
| Kette | vor jeder Zeile legt der Halter die Monatsdatei und `halter.anker.jsonl` mit `winsys::eigen_anlegen` an, wenn sie fehlen; der Schreiber von `formate` hängt dann an eine Datei mit eigener Liste an, und Schritt 3 nimmt sie beim nächsten Start an (OPEN 39, geschlossen) | `halter.kette_fehler` |
| Modellliste | je Ziel und Konto in `modellwahl\<SID>\` (Entscheid des Orchestrators, 01.12.2026, zu OPEN 30), Ordner und Datei mit `winsys::eigen_anlegen_mit_leser` und der SID des Kontos als Leser beim ersten Schreiben, Datei atomar wie die Übergabe (oben, „Rechte der Modellliste“); alt: „Ordner mit `winsys::eigen_anlegen` […]; die Lese-ACE für die Konten ist nicht gebaut (OPEN 30)“ | `halter.modellwahl_fehler` |
| Eigene Abfrage | je Konto aus `konten` mit dessen `anmeldung.copilot`, eigener Plan je Ziel und Konto; ohne Anmeldung keine Abfrage (Entscheid des Orchestrators, 01.12.2026, zu OPEN 35) | `halter.eigenabfrage` |
| Offener Strom | beide Seiten lesen mit der Frist von 20 ms nacheinander (`strom::Warten::Takt`), weil die Pipe kein `poll` hat; unter Linux unverändert `poll` (OPEN 44) | wie Abschnitt 4 |
| `modell.suche` | nicht gebaut: der Dienst liest keine Datei der Person, und die Pfade der Form sind Pfade von Unix (OPEN 27) | `halter.intern` |
| Stop | `pipe::Haltesignal`; nach dem Signal nimmt kein Faden eine neue Verbindung, offene Aufrufe bekommen höchstens 8000 ms; ausgelöst vom Stop-Ereignis des Dienstrahmens bei Stop und Shutdown (Abschnitt „Dienstlauf“, Punkt 6; OPEN 41, geschlossen). alt: „ausgelöst wird es erst vom Dienstrahmen (OPEN 41)“ | Exit 0 |
| Zeilen des Journals | über `Dienst::journal` auf die Fehlerausgabe mit dem Wortlaut von Linux und als Warnung ins Ereignisprotokoll (Abschnitt „Ereignisprotokoll“; OPEN 34, geschlossen). alt: „auf die Fehlerausgabe mit dem Wortlaut von Linux, bis der Dienstrahmen das Ereignisprotokoll bringt (OPEN 34)“ | — |

Tests im Bau: `tests/pipe.rs` (der Server über die Nähte auf jedem Unix-System: zwei Personen und die Grenze, Übergabe und Vertreter,
Übergabe ohne Kette, Modellaufruf mit dem Token des genannten Kontos, offener Strom über den Weg der Pipe, Stop), `pipe::tests`,
`ablage_windows::tests` (Übergabe, Gegenproben, Lesen nach Bereich und Konto, Kette besteht den nächsten Start, Modellliste je Konto),
`strom::tests`, `kette::tests::die_zeile_der_uebergabe` und die 19 Fälle in `tests/faelle.rs`. Für die VM: `tests/pipe_windows.rs` (echte
Pipe, `winsys` unter dem Konto der Person) und die Außentests W1, W12 und W13.

### 2.3 Linux (Fassung 1, Projektentscheid, 20.11.2026)

- **Konto:** die Kennung der Person. Ein eigener Systemnutzer `wb-halter` folgt in einer späteren Fassung (OPEN 9; dann
  Socket 0660 mit der Gruppe der Rollenprogramme und die Cgroup der Hub-Unit als weitere Messung). Das Hindernis war die
  Peer-Messung: Ein Halter unter fremder uid liest `/proc/<pid>/exe` der Person nicht, weil proc(5) dafür Zugriff nach
  `PTRACE_MODE_READ` verlangt (hergeleitet). Seit dem Nachtrag Rolle aus der Gruppe hängt die Rolle nicht mehr an
  `/proc/<pid>/exe`; die gid aus `SO_PEERCRED` liest auch ein Halter unter fremder uid. Für Schritt II bleiben Ablage, Übergabe
  der Anmeldung und Suche offen (OPEN 18).
- **Eigener Prozess (Nachtrag B05).** alt: „Halter und Modellweg sind ein Prozess. Der Modellweg liest die Schlüsseldatei
  selbst; `modell.aufruf` ist dort ein Aufruf im Prozess.“ neu: Der Halter ist ein eigener Prozess. Der Modellweg spricht
  ihn als Rolle `bruecke` über den Socket an, wie Hub und Oberfläche. Grund: Der Modellweg parst TLS, HTTP und
  WebSocket-Rahmen aus Bytes des Agenten. Hält er den Token nicht, kann ein Fehler in diesem Teil den Token nicht an den
  Agenten geben (A93, Befund B05). Den Halter startet eine systemd-Nutzer-Unit `wb-halter.service` aus dem deb; Programm
  `/usr/lib/werkbank/werkbank-halter`, Unit und `halter.json` stehen seit dem 23.11. im Paketvertrag (Abschnitte „Dienste“ und
  „halter.json“; alt: „den Pfad und die Unit trägt der Paketvertrag nach“). Betriebsart 1 des Modellwegs (lokale Route) liest ihre Schlüsseldatei bis zu
  einem eigenen Schritt selbst (OPEN 16).
- **Konfiguration:** `/etc/werkbank/halter.json`, `root:root`, 0644, aus dem deb. Liegt sie anders, ist sie für die Person
  schreibbar oder gehört sie nicht root, endet der Start mit Exit 78 (`halter.konfig`). alt: Der Vertrag nannte für Linux
  keinen Ort. Grund: Läge sie bei der Person, lenkte jeder Prozess der Person einen Schlüssel an eine andere Adresse.
- **Ablage:** `<heim>/.local/state/agent-workbench/halter/geheim/`, Ordner 0700, je Geheimnis eine Datei 0600 mit dem Namen
  des Geheimnisses, außerhalb des Einschlusses; nie in bwrap eingebunden. `<heim>` ist das Feld 6 des Eintrags der eigenen
  Kennung in `/etc/passwd`; `HOME` und `XDG_STATE_HOME` gelten nicht. alt (Nachtrag B05): `$XDG_STATE_HOME/agent-workbench/halter/geheim/`
  (Vorgabe `~/.local/state/…`). Grund (Nachtrag Anmelden und Paket): Der Halter läuft als Benutzereinheit mit der Umgebung des
  Nutzer-Managers, `werkbank-anmelden` mit der des Terminals und `postrm` als root; nur der Pfad aus `passwd` ist für alle drei
  derselbe. Ein gesetztes `XDG_STATE_HOME` in der Shell lenkte sonst die Anmeldung an einen Ort, den der Halter nicht liest.
- **Ebenen der Ablage (Schritt 3):** Der Halter öffnet das Heim und jede Ebene (`.local`, `.local/state`, `agent-workbench`,
  `halter`, `geheim`) relativ zur vorigen mit `O_NOFOLLOW`. Jede Ebene ist ein Ordner der eigenen Kennung, für Gruppe und andere
  nicht schreibbar (einzige Ausnahme: die private Gruppe, nächster Punkt); `geheim` hat genau 0700. Fehlt eine Ebene, legt er sie mit 0700 an, wie `werkbank-anmelden` (Anmelde-Vertrag,
  Abschnitt 2). Verletzt eine Ebene die Regel, endet der Start mit Exit 78 (`halter.ablage_rechte`). alt: „Der Halter prüft
  Eigentümer und Modus jeder Ebene ab dem Heimordner (Schritt 3) und öffnet mit `O_NOFOLLOW`“, ohne Regel für eine fehlende Ebene.
- **Private Gruppe (Entscheid des Orchestrators, 28.11.2026):** Eine Ebene über `geheim` (`.local`, `.local/state`,
  `agent-workbench`, `halter`) darf für ihre Gruppe schreibbar sein, wenn diese Gruppe (gid aus `fstat` der Ebene) die
  private Gruppe der eigenen Kennung ist. Das gilt nur, wenn alle drei Bedingungen zutreffen: (a) die gid ist die
  Hauptgruppe (Feld 4) des einen Eintrags der eigenen uid in `/etc/passwd`; (b) `/etc/group` hat genau eine Zeile mit
  dieser gid, und sie nennt kein Mitglied außer der eigenen Kennung; (c) kein anderer Eintrag in `/etc/passwd` hat diese
  gid als Hauptgruppe. Der Halter liest beide Dateien selbst und streng: Eine Zeile in NIS-Form (`+` oder `-` am Anfang),
  eine kaputte Zeile in `/etc/passwd`, die den Namen, die uid oder die gid nennt, eine kaputte Zeile in `/etc/group` mit
  der gid oder dem Namen der Gruppe, ein zweiter Eintrag der eigenen uid oder des eigenen Namens und eine nicht lesbare
  Datei heben die Ausnahme auf. Dann bleibt es bei Exit 78 (`halter.ablage_rechte`, fail closed). Schreibrecht für andere
  (o+w) ist nie erlaubt. `geheim` bleibt genau 0700, jede Datei der Ablage genau 0600. Der Halter bestimmt die private
  Gruppe einmal beim Start und wendet sie bei jedem späteren Öffnen der Ebenen an. Grund: Ubuntu gibt einem Nutzer mit
  eigener Gruppe (`USERGROUPS_ENAB`) die umask 002; `~/.local` hat dann 0775, und der Halter endete nach der Installation
  mit Exit 78 (gemessen auf dem Ubuntu-Cloud-Abbild 26.04.1). Eine Gruppe ohne weiteres Mitglied gibt niemandem außer der
  eigenen Kennung Schreibrecht. alt: Jede Ebene war für Gruppe und andere nicht schreibbar.
- **Quellen der Namensdienste (Nachtrag 1 zum Entscheid des Orchestrators, 28.11.2026):** Was der Halter nicht sieht, darf nicht
  zur Annahme einer privaten Gruppe führen (Firmenrechner haben oft LDAP oder sssd). Der Halter liest dazu `/etc/nsswitch.conf`
  streng (`ablage::nss_nur_dateien`): Die Zeilen `passwd:` und `group:` stehen genau einmal, `initgroups:` höchstens einmal,
  jede nennt mindestens eine Quelle, und jede Quelle ist `files` oder `systemd`; ein Kommentar beginnt mit `#`. Eine andere
  Quelle (`sss`, `ldap`, `nis`, `compat`), eine Aktion in eckigen Klammern, ein unbekanntes Wort, eine fehlende oder doppelte
  Zeile und eine fehlende oder nicht lesbare Datei machen die Gruppe nicht prüfbar: Gruppenschreibrecht führt dann zu Exit 78
  (`halter.ablage_rechte`). Die Prüfnaht `WB_HALTER_NSSWITCH` (nur `pruefbau`, nur mit `WB_TESTUMGEBUNG=1`) ersetzt die Datei
  wie `WB_HALTER_GROUP` die Datei `/etc/group`. alt: „Mitgliedschaften aus anderen Quellen als `/etc/group` (etwa LDAP über
  NSS) sieht der Halter nicht.“
- **Abhilfe in der Zeile (Nachtrag 1):** Endet der Start in Schritt 3 mit Exit 78 und sind Ebenen über `geheim` Ordner der
  eigenen Kennung, für andere nicht schreibbar, aber für eine Gruppe schreibbar, die nicht die private Gruppe ist
  (`Ablage::gruppen_schreibbar`), lautet die eine Zeile `halter.ablage_rechte: Ablage hat falsche Rechte; Abhilfe: chmod g-w
  <pfade>`. `<pfade>` sind die absoluten Pfade dieser Ebenen in der Reihenfolge der Kette, durch Leerzeichen getrennt; ein Pfad
  mit einem anderen Zeichen als Buchstabe, Ziffer oder `/._-` steht in einfachen Anführungszeichen (`ablage::chmod_g_w`). Die
  Zeile nennt nur Pfade der Ablage-Kette, nie einen Inhalt oder ein Geheimnis; sie ist die einzige Zeile des Halters mit einem
  Pfad und kann dadurch länger als 200 Byte sein. Ohne solche Ebene (etwa bei o+w oder einem Verweis) bleibt die Zeile
  `halter.ablage_rechte: Ablage hat falsche Rechte`. `werkbank-anmelden` und `werkbank-pruefen` tragen dieselbe Regel und
  dieselbe Abhilfe als wortgleiche Kopie (`src/gruppe.rs` beider Crates).
- **Datei der Ablage (Nachtrag Anmelden und Paket):** Inhalt ist der Wert (1 bis 12288 Zeichen) und genau ein LF; die Datei hat höchstens
  12289 Byte. Diese Form gilt für alle Programme der Werkbank, auch für `werkbank-pruefen` (Fund F11; Paketvertrag, Prüfung `copilot`). Der Halter nimmt den Wert ohne das LF;
  eine Datei ohne LF am Ende, mit einem zweiten LF oder mit einem Zeichen außerhalb von `\x21` bis `\x7e` gilt als kein
  Geheimnis (`halter.kein_schluessel`). Er beachtet nur Dateien, deren Name die Form eines Geheimnisses hat (Abschnitt 4); Namen
  mit einem Punkt am Anfang (Temp-Dateien von `werkbank-anmelden`) sind nie ein Geheimnis. Er liest die Datei bei jedem Einsatz
  neu (`O_NOFOLLOW`, regulär, eigene Kennung, 0600), damit ein Tausch mit `werkbank-anmelden copilot --neu` ohne Neustart gilt.
- **Wer die Anmeldung hineinlegt (Nachtrag B05, nur Fassung 1 unter Linux):** `werkbank-anmelden copilot` schreibt den
  Token direkt als Datei `anmeldung.copilot` in die Ablage, mit den Schritten seines Vertrags (Temp-Datei mit `O_EXCL` und
  0600, fsync, Tausch; `rust/spec/anmelden/README.md`, Abschnitte 2, 3 und 3b). Der Anmelde-Vertrag führt den Pfad seit dem
  Nachtrag Halter vom 23.11. (alt: „Den Pfad trägt der Anmelde-Vertrag nach“). Grund:
  Die Ablage gehört derselben uid wie `werkbank-anmelden`; der Weg über `schluessel.setzen` gäbe hier keinen Schutz, den
  die Datei nicht schon hat. Ab dem Systemnutzer gilt `schluessel.setzen` mit Menschen-Nachweis (OPEN 9).
- **Grenze der Fassung 1:** Jeder Prozess der Person außerhalb des Einschlusses liest die Ablage. Den Speicher des
  Halters liest er nicht (Schritt 0, `PR_SET_DUMPABLE` 0; Außentest L5). Weil die Ablage im Heim liegt, muss der Einschluss
  sie sperren, auch wenn ein Pfad einer Sitzung (Projektwurzel, Programmordner) darüber liegt (Abschnitt 10). Gegenüber dem Stand vor B05 (Datei 0600
  `/var/lib/werkbank/<nutzer>/copilot.schluessel`, gelesen von drei Programmen) gewinnt Fassung 1 die Trennung vom
  Modellweg, nicht den Schutz gegen Prozesse der Person. Der Prüfbefehl des Halters nennt diesen Zustand wie in 2.1.
- **Socket (über `peerkanal`):** Unix-Socket (Stream) `/run/user/<uid>/wb-halter/halter.sock` (`<uid>` die eigene, aus `getuid`),
  Ordner 0700, Socket 0600. Der Pfad ist fest: Der Halter liest `XDG_RUNTIME_DIR` nicht, und eine gesetzte Umgebung verlegt den
  Socket nie (Nachtrag Socket, vorhanden nach Ziel und Kette; Fund F17). alt: `$XDG_RUNTIME_DIR/wb-halter/halter.sock`, ohne
  absoluten Wert `/run/user/<uid>`. Grund: Eine fremd gesetzte Umgebung der Einheit oder des Starts lenkte sonst den Halter an
  einen Ort, den der Client nicht prüft. Unter der Benutzereinheit ist `XDG_RUNTIME_DIR` ohnehin `/run/user/<uid>` (hergeleitet aus
  systemd, `pam_systemd`); die Einheit braucht darum keine Änderung. Nur der Prüfbau kennt die Naht `WB_HALTER_LAUFZEIT` hinter
  `WB_TESTUMGEBUNG=1`. Test im Bau: `start::tests::xdg_runtime_dir_verlegt_den_socket_nie` (das Testprogramm startet sich mit
  `XDG_RUNTIME_DIR` auf einem anderen Ordner und erwartet `/run/user/<uid>`). Liegt am Pfad schon
  etwas, endet der Halter mit Exit 74 und verändert nichts. **Ausnahme toter Socket (Fund F2, Projektentscheid, 25.11.2026):** Ist der
  Eintrag ein Socket der eigenen uid im eigenen Ordner 0700 und weist `connect` ihn mit `ECONNREFUSED` ab (Rest eines Halters, den
  `SIGKILL` oder der OOM-Killer beendet hat), entfernt der Halter ihn mit `unlinkat` relativ zum Ordner, nur solange Gerät und Inode
  noch die angesehenen sind, und startet weiter. Ein lebender Halter (die Verbindung gelingt), eine Datei, ein Verweis und ein Socket
  einer anderen uid bleiben unverändert und ergeben 74. alt: „Liegt am Pfad schon etwas, endet der Halter mit Exit 74 und verändert
  nichts“ ohne Ausnahme. Grund: Nach einem harten Ende blieb der Socket liegen; der Neustart endete mit 74, und die Einheit startete
  wegen `RestartPreventExitStatus=… 74 …` nie wieder. Die Einheit bleibt unverändert (74 startet weiter nicht im Kreis neu).
- **Peer (über `peerkanal`; Nachtrag Rolle aus der Gruppe):** `uid` gleich der eigenen und in `konten`; die Rolle folgt aus der
  **effektiven gid** des Peers beim `connect` (`SO_PEERCRED`, Feld `gid`): Ist sie die gid einer Rollengruppe aus `halter.json`
  (2.3a), hat der Peer deren Rolle; sonst antwortet der Halter `halter.peer` und schließt. `bruecke` ist die Gruppe `wb-bruecke`;
  ihr Rollenprogramm ist `/usr/lib/werkbank/werkbank-modellweg` mit `root:wb-bruecke` und Modus 2755 (setgid, Paketvertrag,
  Nachtrag Rolle aus der Gruppe). `programm` (`/proc/<pid>/exe`) misst der Halter weiter, aber nur als Messwert für ein Protokoll; es
  entscheidet keine Rolle. Einen Rückfall auf `programm`, die pid oder eine supplementäre Gruppe gibt es nicht (R-LAUF-HALTER).
  alt: „die Rolle folgt aus `programm` (`/proc/<pid>/exe` über die pidfd): genau ein Rollenprogramm unter `/usr` oder `/opt` (root-eigen,
  für die Person nicht schreibbar); […] Ist `programm` `null`, antwortet der Halter `halter.peer`.“ Grund: Der Modellweg setzt
  `PR_SET_DUMPABLE 0` (Vertrag 8, Schritt 1); dann ist `programm` `null`, und die Brücke bekam nie die Rolle (gemessen am Bau vom
  25.11.2026: derselbe Peer bekam mit Dumpable 1 die Rolle, mit Dumpable 0 `halter.peer`). `PR_SET_DUMPABLE 0` bleibt im Modellweg.
  Warum die gid trägt (hergeleitet aus credentials(7), execve(2) und unix(7)): Eine effektive gid außerhalb der eigenen Gruppen
  bekommt ein Prozess ohne `CAP_SETGID` nur durch `execve` eines setgid-Programms dieser Gruppe; eine Datei mit dieser Gruppe und
  setgid kann nur root oder ein Mitglied der Gruppe anlegen. Darum darf kein Konto aus `konten` Mitglied sein (2.3a). Ein
  setgid-Programm läuft mit `AT_SECURE`, ist ohne Dumpable und für Prozesse derselben uid nicht über `ptrace` erreichbar, weil
  die gid abweicht (hergeleitet aus ptrace(2), „Ptrace access mode checking“). Die Rolle trennt damit das Rollenprogramm von
  anderen Prozessen der Person, solange das Programm selbst keinem Aufrufer folgt: **Das Rollenprogramm muss im sicheren Modus
  laufen** und nichts aus Umgebung, Argumenten oder Dateien des Aufrufers als vertraut nehmen, das seine Anfragen an den Halter
  lenkt (Haltung von `secure_getenv`; die Liste der Stellen für den Modellweg gehört Vertrag 8). Ein Kind des Rollenprogramms erbt
  die gid; es darf darum kein Programm des Aufrufers mit dieser gid starten.
- **Fenster der pid (Nachtrag Rolle aus der Gruppe).** Die pidfd entsteht mit `pidfd_open` auf die pid aus `SO_PEERCRED`
  (`SO_PEERPIDFD` fehlt in der Abhängigkeit, OPEN 3). Zwischen `connect` und `pidfd_open` kann der Peer enden und seine pid neu
  vergeben werden. Weil die Rolle aus der gid kommt, die der Kernel beim `connect` festhält, betrifft das Fenster nur die
  Lebensprüfung (`Peer::lebt`) und die Messwerte `programm`, `pid` und `startzeit` im Protokoll, nie die Rolle (hergeleitet).
- **Client-Prüfung (peerkanal OPEN 6):** Der Halter setzt `PR_SET_DUMPABLE 0`; dann liest der Client `/proc/<pid>/exe` des
  Halters nicht. Der Client erkennt den Halter darum nur am Socket im Ordner 0700 außerhalb des Einschlusses und an der uid
  (`uid` des Servers gleich der eigenen, Ordner und Socket der eigenen uid mit 0700 und 0600). Eine Trennung durch die uid
  sagt der Vertrag unter Linux nicht zu, wie `peerkanal` unter Unix. Die Sperre gegen den Agenten ist allein, dass der
  Einschluss den Socket-Ordner nie einbindet (Abschnitt 10, Außentest L1 mit Gegenprobe).
- **Kette (Nachtrag Rolle aus der Gruppe):** Die Kette des Halters (Abschnitt 9) liegt in Schritt I in
  `<heim>/.local/state/agent-workbench/halter/protokoll/`, Ordner 0700 der eigenen Kennung, neben `geheim/` und unter dem Ordner,
  den der Einschluss sperrt (Abschnitt 10). `<heim>` ist das Heim aus `passwd` wie bei der Ablage.
  **Fail closed (Entscheid des Orchestrators, 28.11.2026).** Der Halter läuft nie ohne Kette. In Schritt 3, nach der Ablage, öffnet er
  den Ordner `halter` ohne Verweis und legt `protokoll` mit 0700 an, wenn es fehlt. Dann muss `protokoll` ein Ordner sein, kein
  Verweis, der eigenen Kennung und mit genau 0700; der Halter legt darin die Probedatei `.halter-schreibprobe` exklusiv an und
  löscht sie wieder (ein Rest eines früheren Starts geht vorher); jede Datei `halter*.jsonl` darin muss eine gewöhnliche Datei der
  eigenen Kennung sein, für sie schreibbar, kein Verweis. Andere Dateien zählen nicht. Scheitert einer dieser Punkte, endet der Start
  mit 78 `halter.kette_rechte` (`Kette nicht schreibbar`), ohne Socket. Die Regel der privaten Gruppe (`ablage::private_gruppe`)
  gilt für `protokoll` nicht: Wie `geheim` ist es der eigene Ordner des Halters, den er selbst anlegt; Gruppenschreibrecht hätte
  dort keinen Grund und ließe ein Konto der Gruppe Zeilen löschen. Die Ebenen darüber prüft die Ablage mit ihrer Regel.
  alt (bis 28.11.2026): „hat er eine andere Art, einen anderen Eigentümer oder einen anderen Modus, schreibt der Halter keine
  Kettenzeile und startet trotzdem.“ Grund: Ein stiller Rückfall ließ jede Ablehnung ohne Spur.
  **Fehler im Lauf.** Lässt sich eine Zeile nicht anhängen, schreibt der Halter für jede verlorene Zeile genau eine Zeile ins Journal:
  `halter.kette_fehler: ` und das kanonische JSON-Objekt (RFC 8785) mit genau `art` (der `aktionsname` der verlorenen Zeile:
  `mcp.schein_abgelehnt`, `halter.pfad_verboten` oder `halter.leck_gesperrt`) und `klasse` aus der festen Liste `anker` (Anker
  unlesbar oder unpassend, `kette.anker_falsch` aus Vertrag 5), `ein_ausgabe` (Öffnen, Sperren, Lesen oder Schreiben scheitert),
  `bruch` (letzte Zeile unvollständig, andere Zeile unter der Sperre oder Kette gebrochen), `zeit` (Zeit ungültig oder Monat
  geschlossen) und `zeile` (die Zeile selbst abgelehnt). Kein Pfad, kein Inhalt, kein Text des Fehlers. Die Anfrage beantwortet er
  unverändert. Jedes Mal, nicht einmal je Lauf: So steht für jede Ablehnung genau eine Kettenzeile oder genau eine Fehlerzeile im
  Protokoll, nie keine; die Zahl der Zeilen folgt der Zahl der Ablehnungen, die der Aufrufer ohnehin auslöst. Beispiel:
  `halter.kette_fehler: {"art":"halter.pfad_verboten","klasse":"ein_ausgabe"}`. `werkbank-pruefen` meldet eine solche Zeile und
  einen Startabbruch mit `halter.kette_rechte` im Journal von `wb-halter.service` seit dem Start des Rechners rot.
  alt (Fund F16, bis 28.11.2026): „schreibt der Halter beim ersten Fehler des Laufs genau eine feste Zeile ins Journal, ohne Pfad und
  Inhalt: `halter.kette_anker: Anker der Kette beschaedigt` bei einem unlesbaren oder nicht passenden Anker […], sonst `halter.kette:
  Kette nicht fortgeschrieben`.“ Beide festen Zeilen gehen in `halter.kette_fehler` auf: `halter.kette_anker` ist die Klasse
  `anker`, `halter.kette` jede andere Klasse. Unterschied: Die Zeile kommt jedes Mal statt einmal je Lauf und nennt Art und Klasse.
  Tests im Bau: `tests/start.rs` `schritt_3_kette_fail_closed` (fehlt und anlegbar, nicht anlegbar, Datei, Verweis, 0750, 0770,
  0755, nicht schreibbar, Kettendatei 0400, Anker als Verweis, Gegenprobe mit fremder Datei), `start::tests::regel_der_kette`
  (fremde Kennung), `kette::tests::klasse_und_zeile_des_fehlers`, `tests/dienst.rs` `n1_kaputte_kette_meldet_kette_fehler` und
  `gesperrter_pfad_gibt_kettenzeile_oder_fehlerzeile_nie_keine`.
  alt: Ein Fehler der Kette blieb still. `apt purge` löscht `protokoll/` mit der Ablage (Paketvertrag, Abschnitt
  „Entfernen“).
- **Modellliste (Entscheid des Orchestrators, 28.11.2026):** In Schritt I liegt sie in `<heim>/.local/state/agent-workbench/halter/modellwahl/`,
  Ordner 0700 der eigenen Kennung neben `protokoll/`, Dateien 0600 (Abschnitt 4, Punkt „Modellliste ablegen“). Der Halter legt den Ordner
  beim ersten Schreiben an, nicht beim Start; ein falscher Ordner hält den Start nicht an, sondern gibt `halter.modellwahl_fehler`.
  `apt purge` löscht `modellwahl/` wie `protokoll/` (Paketvertrag, Abschnitt „Entfernen“). In Schritt II liegt die Kette unter `/var/lib/wb-halter/` (Paketvertrag, Teil A2). alt: Der Vertrag nannte
  für Linux keinen Ort. Grund: Der Bau brauchte einen Ort; die Leitung hat den gebauten bestätigt (Projektentscheid, 25.11.2026).

### 2.3a Form von `halter.json` und Rollengruppen unter Linux (Nachtrag Rolle aus der Gruppe)

Das Schema ist `$defs/konfig` in `halter.schema.json`; die Fälle der Form `konfig` prüfen es samt den Regeln dieses Abschnitts,
die kein Schema ausdrücken kann. Jeder Verstoß endet den Start in Schritt 2 mit Exit 78 und der Zeile
`halter.konfig: Konfiguration ungueltig`. Alles hier gilt für Linux in Fassung 1; die Form unter Windows steht in Abschnitt 2.2a
(Nachtrag Halter unter Windows); macOS bekommt seine Form mit seinem Bau. alt: „Windows und macOS bekommen ihre Form mit ihrem Bau.“
alt: Die Form hatte kein Schema (OPEN 21 b). neu: die Form, die der Bau vom 25.11.2026 liest, mit `rollen` als Gruppen statt Pfaden.

**Datei und Ordner:** `/etc/werkbank/halter.json`, mit `O_NOFOLLOW` geöffnet, reguläre Datei, Eigentümer uid 0, für Gruppe und andere
nicht schreibbar (0644 oder enger); der Ordner `/etc/werkbank` ist kein Verweis, gehört uid 0 und ist für Gruppe und andere nicht
schreibbar. **Nachtrag (Entscheid des Orchestrators, 01.12.2026, Fund H5 der Prüfrunde):** Auch jeder Vorfahre des Ordners bis `/`
(`/etc` und `/`) ist ein Ordner, kein Verweis (`lstat`), gehört uid 0 und ist für Gruppe und andere nicht schreibbar, wie die Prüfung H3
des Schreibhelfers (`regelebenen::vorgabe::h3`); sonst endet Schritt 2 mit Exit 78, `halter.konfig`. Grund: Gleiche Tiefe für zwei
Prüfungen desselben Produkts; ein schreibbares `/etc` bedeutet ohnehin den Verlust des Systems, die Prüfung ist eine Schicht mehr. Im
Testbau mit der Naht `WB_HALTER_KONFIG` gibt es keine Vorfahrenliste; die Bibliothek prüft die Regel mit eigener Liste
(`rust/crates/halter/tests/anlauf.rs`, `schritt_2_regeln_der_vorfahren`; `start.rs`, `regel_der_vorfahren`). alt: Vorfahren ungeprüft.
Höchstens 1048576 Byte. Strenges JSON: UTF-8 ohne BOM, kein doppelter Schlüssel auf keiner Ebene, kein Rest nach dem
Wert. Die Datei muss nicht kanonisch sein.

| Feld | Typ | Grenzen |
|---|---|---|
| `fassung` | Ganzzahl | genau `1` |
| `konten` | Objekt | Schlüssel: uid als Dezimaltext (1 bis 10 Ziffern ohne führende Null außer `0`, Wert höchstens 4294967295); Wert: Objekt mit genau `person`. Die eigene uid des Halters muss darin stehen. Nur Peers mit einer uid aus `konten` bekommen eine Rolle. |
| `konten.<uid>.person` | Text oder `null` | `^ps_[0-9a-f]{32}$`; `null`, wenn kein Pseudonym bekannt ist (Schritt I) |
| `rollen` | Objekt | Schlüssel nur `hub`, `bruecke`, `oberflaeche`; Wert: der Name einer Gruppe, `^[a-z_][a-z0-9_-]{0,31}$`. Zwei Rollen haben nie dieselbe Gruppe. Leeres Objekt erlaubt (dann bekommt niemand eine Rolle). alt: Wert war eine Liste von Pfaden der Rollenprogramme. |
| `ziele` | Objekt | Schlüssel: Kennung; Wert: Ziel (unten). Leeres Objekt erlaubt. |
| `server` | Objekt | Schlüssel: Kennung; Wert: Server (unten). Leeres Objekt erlaubt; in Schritt I leer. |
| `kids` | Objekt | Schlüssel: Kennung; Wert: Base64 mit Auffüllung von genau 32 Byte (öffentlicher Ed25519-Schlüssel der Stelle). In Schritt I leer. |

**Ziel** (`ziele.<kennung>`), acht Pflichtfelder und ein optionales neuntes (`erststart_antwortform`, unten): `host` (1 bis 253 Zeichen aus `[A-Za-z0-9.:-]`), `port` (1 bis 65535),
`tls` (`false` nur für `127.0.0.1`, `::1` oder `localhost`), `praefix` (`""` oder ein Pfad nach `^/[A-Za-z0-9._~/-]{0,511}$` ohne `/`
am Ende und ohne die unsicheren Teile der Pfadprüfung aus Abschnitt 4), `kopf` (`^[a-z0-9-]{1,64}$`; `authorization`, `x-api-key`,
`api-key` oder ein Name, der nicht auf der Liste der verbotenen Kopfnamen steht), `vorsatz` (höchstens 64 Zeichen `\x20` bis `\x7e`),
`schluessel` (Name der Art `modell` oder `anmeldung`) und `pfade` (1 bis 32 Regeln nach Abschnitt 4, je höchstens 512 Zeichen nach der
Methode). Optional `erststart_antwortform`, der Schalter des Erststarts (Abschnitt 4, „Antwortform im Erststart“): 1 bis 8 Regeln
`<METHODE> <pfad>` mit genauem Pfad (kein `*`), ohne Doppel, und jede muss von einer Regel aus `pfade` desselben Ziels gedeckt sein.
Sonst Exit 78. Der Schalter öffnet nie einen Pfad. Eine leere Liste ist ungültig; ohne Schalter fehlt das Feld. Am Server gibt es das
Feld nicht. alt: genau acht Felder (Nachtrag Erststart).

**Server** (`server.<kennung>`), genau zehn Felder, alle Pflicht: `host`, `port`, `tls`, `kopf`, `vorsatz` wie beim Ziel; `pfad` (Form
wie `praefix`, nicht leer), `schluessel` (Name der Art `mcp`), `freigabe` (bool), `werkzeuge` (Werkzeugname auf `lesend` oder
`schreibend`) und `lokal` (bool). `lokal: true` ist unter Linux immer Exit 78 (Abschnitt 2.1, Außentest L4).

**Rollengruppen beim Start (Schritt 2).** Der Halter löst jede Gruppe aus `rollen` in `/etc/group` auf (nie über NSS) und hält danach
nur die Zuordnung gid → Rolle. Exit 78, wenn für eine Rolle gilt:

1. Die Gruppe steht nicht genau einmal in `/etc/group`, oder ihre gid ist keine Zahl oder ist 0.
2. Zwei Rollen lösen auf dieselbe gid auf.
3. Die Gruppe hat Mitglieder (viertes Feld nicht leer).
4. Das Passwortfeld ist nicht `x`, `!`, `*` oder leer (ein Gruppenpasswort ließe `newgrp` ohne Mitgliedschaft zu; `/etc/gshadow`
   liest der Halter nicht, das prüft `werkbank-pruefen`).
5. Die gid ist die Hauptgruppe (Feld 4 in `/etc/passwd`) eines Kontos aus `konten`.

alt: Die Rollenprogramme wurden zur Laufzeit an Pfad, Eigentümer und Modus geprüft (`halter.peer`, nicht 78). neu: Eine falsche
Rollengruppe ist ein Fehler der Konfiguration (78), denn mit ihr hätte jeder Prozess eines Kontos die Rolle. Ein Konto aus `konten` als
Mitglied einer Rollengruppe ist verboten (Projektentscheid, 25.11.2026); `werkbank-pruefen` meldet es als Befund (Paketvertrag).

**Beispiel Schritt I** (uid 1000; Host und Pfadregeln kommen im Paket aus den `netzziele` der Vorlage, und der Name eines Ziels
ist im Paket sein Host, siehe Paketvertrag, `halter_ziel`):

```json
{"fassung": 1,
 "konten": {"1000": {"person": null}},
 "rollen": {"bruecke": "wb-bruecke"},
 "ziele": {"api.githubcopilot.example": {"host": "api.githubcopilot.example", "port": 443, "tls": true, "praefix": "",
                                         "kopf": "authorization", "vorsatz": "Bearer ", "schluessel": "anmeldung.copilot",
                                         "pfade": ["GET /copilot_internal/*", "POST /chat/completions"]}},
 "server": {},
 "kids": {}}
```

### 2.4 macOS (Fassung 1)

**Nachtrag macOS Schritt II (04.12.2026, Entwurf; A144, A146, A147, A149).** Ab Schritt II gilt unter macOS `macos/README.md`. Er
ersetzt die Punkte „Dienst“, „Ablage“, „Socket“ und „Anmeldung unter macOS“ dieses Abschnitts und die Spalte macOS der Tabelle an seinem
Ende; der übrige Text bleibt die Fassung 1. Dort ist festgelegt: launchd-Daemon unter dem versteckten Dienstkonto `_wbhalter`, Ablage als
Datei unter `/private/var/db/werkbank/halter/geheim/<uid>/` (0700, Dateien 0600), kein Schlüsselbund, Socket
`/private/var/db/werkbank/halter-socket/halter.sock` (Gruppe `_wbnutzer`, 0660). alt: „Das Halterprogramm ist mit Developer ID signiert,
notarisiert, mit Hardened Runtime und ohne `get-task-allow`.“ neu: Das Paket bleibt ohne Developer-Konto (A146); die Programme tragen die
Ad-hoc-Signatur mit Hardened Runtime (`macos/README.md`, Abschnitt 7). Folge: Die Rolle aus `signatur` mit Team-Kennung (Punkt „Peer“)
trägt unter Schritt II nicht mehr, weil eine Ad-hoc-Signatur keine Team-Kennung hat (gemessen am 04.12.2026). Nachtrag 16.12.2026: Die
Rolle folgt aus einer cdhash-Liste mit Hardened Runtime (Entscheid des Orchestrators, 16.12.2026, E2; `macos/README.md`, Abschnitt 5).
alt: „der Weg dafür ist offen (`macos/README.md`, OPEN M2).“

Vorlage für die Zusagen ist `the previous implementation` des alten Stacks (Schlüssel nur im eigenen Prozess, nie in Umgebung,
argv, Datei, Log oder Fehlersatz; Peer-Prüfung über libproc). Neu ist der Unix-Socket statt Loopback-TCP und der
Schlüsselbund-Eintrag mit Zugriffsliste nur für den Halter.

- **Dienst:** launchd-Agent der Person (`~/Library/LaunchAgents/…`, Sitzung `Aqua`), weil der Anmeldeschlüsselbund nur in der
  Anmeldesitzung der Person offen ist. Ein launchd-Daemon unter eigenem Konto `_wbhalter` mit eigenem Schlüsselbund braucht
  Adminrechte beim Einrichten und folgt in einer späteren Fassung (OPEN 9). Das Halterprogramm ist mit Developer ID
  signiert, notarisiert, mit Hardened Runtime und ohne `get-task-allow`.
- **Ablage:** je Geheimnis ein Eintrag `kSecClassGenericPassword` im Anmeldeschlüsselbund, Dienst `agent-workbench.halter`,
  Konto gleich dem Namen des Geheimnisses. Der Halter legt den Eintrag selbst an (`SecItemAdd` aus seinem Prozess), nie über
  `/usr/bin/security`. Die Zugriffsliste nennt als vertrauenswürdige Anwendung nur das Halterprogramm; die Partitionsliste
  enthält nur `teamid:<Team-ID des Halters>`, nicht `apple-tool:` und nicht `apple:`. Grund: Gemessen am 14.11. liest ein
  Prozess derselben Kennung einen mit `security` angelegten Eintrag per `security find-generic-password -w` ohne Rückfrage.
  Dass die Zugriffsliste das sperrt, ist hergeleitet und nicht gemessen (Außentest M1).
- **Socket (über `peerkanal`):** Unix-Socket (Stream) `~/Library/Application Support/agent-workbench/halter/halter.sock`, Ordner 0700, Socket
  0600. Ist der Pfad länger als 103 Byte oder liegt dort schon etwas, endet der Halter mit Exit 74 und verändert nichts.
- **Peer (über `peerkanal`):** `uid` gleich der eigenen (`LOCAL_PEERCRED`); die Rolle folgt aus `signatur`
  (`kennung` und `team_id` eines Rollenprogramms, `gueltig` `true`; gemessen am Audit-Token, also an genau diesem Prozess).
  `sandbox` `true` ist immer `halter.peer`, auch mit gültiger Signatur. Hardened Runtime ohne `get-task-allow` verhindert,
  dass ein anderer Prozess derselben uid in ein Rollenprogramm Code einschleust (hergeleitet; Außentest M3).
- **Client-Prüfung:** Ordner und Socket gehören der eigenen uid mit den Modi 0700 und 0600; `LOCAL_PEERTOKEN` des Halters
  besteht die Anforderung des Halterprogramms.
- **Grenze der Fassung 1:** Der Agent im Einschluss erreicht weder Socket noch Schlüsselbund (Annahmen in Abschnitt 10). Ein
  Prozess der Person außerhalb des Einschlusses kann eine Rückfrage des Schlüsselbunds auslösen, die ein Mensch erlauben
  könnte. Erst der Daemon unter eigenem Konto schließt diese Lücke.
- **Anmeldung unter macOS (Nachtrag B05):** Ein Geheimnis `anmeldung.*` hält der Halter unter macOS erst als Daemon unter
  eigenem Konto (OPEN 9). Grund: Grenze M1 vor Schritt II (Projektentscheid, 21.11.2026) verlangt, dass nur ein Halter unter eigenem
  Dienstkonto ein Geheimnis hält (A144); Messlauf 2 macOS zeigt Umgebung und Prozessdaten derselben uid aus der Sandbox
  lesbar. Bis dahin arbeitet keine Person mit macOS mit einem solchen Token vor Fassung 2.

| | Windows | Linux Fassung 1 | macOS Fassung 1 |
|---|---|---|---|
| Konto | `NT SERVICE\wb-halter` | Person | Person (launchd-Agent) |
| Brücke als Vertreter für `anmeldung.*` | ja, der Dienstteil `NT SERVICE\wb-modellweg` nennt `konto` (2.1) | nein | nein |
| Ablage | Datei, DACL Dienstkonto und `SYSTEM` | Datei 0600 im Ordner 0700, außerhalb des Einschlusses | Schlüsselbund, Zugriffsliste nur Halter, Partition nur Team-ID |
| Endpunkt | `\\.\pipe\wb-halter` | Unix-Socket 0600 im Ordner 0700 | Unix-Socket 0600 im Ordner 0700 |
| Konto des Aufrufers | `sid` | `uid` | `uid` |
| Rolle | SID: Hub-Dienst, Modellweg-Dienst, Person | effektive `gid` einer Rollengruppe (alt: `programm`) | `signatur` |
| Client erkennt den Halter | Besitzer der Pipe-Instanz | Socket im Ordner 0700 und `uid` | Socket im Ordner 0700, `uid` und Signatur |
| Agent ausgeschlossen durch | AppContainer ohne ACE an der Pipe | Socket nicht im Einschluss | Seatbelt-Profil (Abschnitt 10), Sandbox-Prüfung |
| Vorbelegung | `FILE_FLAG_FIRST_PIPE_INSTANCE` | Pfad belegt: Exit 74 | Pfad belegt: Exit 74 |
| lokaler MCP-Server mit Token | ja, unter dem Dienstkonto | nein | nein |

## 3. Transport

- Endpunkt je Plattform: Abschnitt 2. Die Zeilen sind auf Pipe und Socket gleich.
- Je Anfrage eine Zeile UTF-8 ohne BOM, abgeschlossen mit LF. Je Antwort eine Zeile, abgeschlossen mit LF. Das LF gehört
  nicht zur Zeile.
- Eine Zeile hat höchstens 33554432 Byte (32 MiB) ohne LF. Eine längere Zeile beantwortet der Halter mit
  `halter.zu_gross`, liest den Rest nicht und schließt die Verbindung.
- **Bytes in RFC 8785 in beide Richtungen.** Eine Anfrage, deren Bytes nicht genau die kanonische Form ihres Werts sind,
  ist ungültig (`halter.nicht_kanonisch`). Damit sind auch Leerraum, Schlüsselordnung, unnötige Escapes und `1.0` statt `1`
  ungültig. Der Halter schreibt jede Antwort kanonisch. Kanonisch schreibt die Bibliothek `formate` (`kette::kanonisch`,
  Vertrag 5).
- Auf einer Verbindung bearbeitet der Halter eine Anfrage nach der anderen; die Antworten kommen in dieser Reihenfolge.
  Mehrere Verbindungen laufen nebeneinander. Ausnahme ist ein offener Strom (`modell.strom` nach `beginn` mit Status 101):
  Dann gehört die Verbindung bis zu seinem Ende nur diesem Strom (Abschnitt 4).
- Der Halter nimmt mindestens 32 gleichzeitige Verbindungen der Rolle `bruecke` an, zusätzlich zu Hub und Oberfläche
  (Nachtrag B05; Vertrag 8 lässt in Betriebsart 1 8 gleichzeitige Anfragen und in Betriebsart 2 32 offene Tunnel zu,
  Projektentscheid 24.11.2026). Grund: Jeder offene Tunnel eines gebundenen Ziels kann eine Verbindung zum Halter halten. Unter Windows hat die
  Pipe 64 Instanzen und eine Grenze von 16 Verbindungen je SID einer Person (Abschnitt 2.2; Entscheid des Orchestrators,
  01.12.2026, W4). alt: „Unter Windows legt die Zahl der Pipe-Instanzen der Windows-Schritt fest (OPEN 19).“
- Fristen: Die erste vollständige Zeile muss binnen 10 s nach dem Verbinden ankommen, jede weitere binnen 300 s nach der
  letzten Antwort. Sonst schließt der Halter die Verbindung ohne Antwort. Solange ein Aufruf läuft oder ein Strom offen ist,
  gilt die 300-s-Frist nicht.
- **Fristen zum Ziel (Nachtrag B05).** Verbindung und TLS binnen 10 s, der Kopf der Antwort binnen 600 s nach dem Senden,
  danach keine Frist, solange Bytes fließen. Gleiche Werte wie Vertrag 8. Wird eine Frist überschritten, gilt
  `halter.ziel_fehler`. alt: Stufe 28 nannte „Frist verstrichen“ ohne Zahl.
- Es gibt keine Op, die einen Wert eines Geheimnisses liefert. Ein unbekanntes `op` ist `halter.op_unbekannt`.

## 4. Anfragen

Jede Anfrage hat `fassung` (genau `1`), `op` und `id`. `id` ist eine Kennung oder eine ganze Zahl von 0 bis
9007199254740991; sie kommt unverändert in jeder Antwortzeile zurück und geht nie ins Protokoll. Jede Form ist geschlossen:
Ein unbekannter Schlüssel macht die Anfrage ungültig, auf jeder Ebene außer in `argumente` und in `kopf`.

**Feld `konto` (Nachtrag Halter unter Windows; Entscheid des Orchestrators, 01.12.2026, W1).** `schluessel.vorhanden`,
`modell.aufruf`, `modell.strom` und `modell.suche` tragen ein optionales Feld `konto`: die SID einer Person in der Form der Schlüssel
von `konten` (Abschnitt 2.2a). Nur ein Vertreter der Rolle `bruecke` sendet es, und er muss es senden (Abschnitt 2.1, „Brücke als
Vertreter unter Windows“). Eine Anfrage mit `konto` von jedem anderen Aufrufer ist `halter.rolle` (Stufe 7); eine Anfrage des
Vertreters ohne `konto` oder mit einem Konto außerhalb von `konten` ist `halter.vertreter` (Stufe 15a). Die übrigen Ops kennen das
Feld nicht (Stufe 8 nach Stufe 7). `konto` geht nie ins Protokoll außer in die Zeile `halter.anmeldung_uebergeben` (Abschnitt 9).

**Name eines Geheimnisses:** höchstens 64 Zeichen, Form `^(modell|anmeldung|mcp|mail)\.[a-z0-9][a-z0-9._-]*$`. Der Teil vor
dem ersten Punkt ist die Art. `modell.<ziel>` gehört zum Bereich `maschine`, `anmeldung.<ziel>`, `mcp.<server>` und
`mail.<konto>` zum Bereich `person`. alt: Art `anmeldung` gab es nicht (Nachtrag B05).

**Ziel in `halter.json` (Modellziele, Nachtrag B05):** je Ziel `schluessel` (ein Name der Art `modell` oder `anmeldung`)
und `pfade`, eine Liste von 1 bis 32 Regeln `<METHODE> <pfad>`. Die Methode ist `GET` oder `POST`. Der Pfad ist ein genauer
Pfad, ein Teilbaum mit `/*` am Ende oder `/*` (jeder Pfad); Segmente aus `[A-Za-z0-9._~-]`, kein Segment `.` oder `..`,
`*` nur als letztes Segment. Eine Regel passt wie in Vertrag 8 (Abschnitt 13.2): Sie ist `/*`, oder sie endet auf `/*` und
der Pfad beginnt mit dem Teil davor samt `/`, oder sie ist genau der Pfad. Ein genauer Pfad deckt keinen Unterpfad. alt: nur
genaue Pfade. Grund: Die Route der Copilot CLI nutzt `/*` an `api.individual.githubcopilot.com`. Beide Listen, `pfade` hier und
`regeln` in der Zielliste von Vertrag 8, entstehen aus den `netzziele` der Einstellungsdatei; ein Unterschied ist ein Befund
von `werkbank-pruefen`. Der Modellweg prüft zuerst, der Halter als letzte Sperre noch einmal.

**Abgeleitete Tokens (A93, Entscheid der Leitung, 25.11.2026).** Ein abgeleitetes Token, das ein Ziel gegen den gehaltenen
Schlüssel ausgibt, fällt unter A93 wie der Schlüssel selbst. Ein Pfad, der ein Token ausgibt, steht darum nie in einer Regel
eines gebundenen Ziels, weder genau noch in einem Teilbaum. Für `api.github.com` gelten nur die genauen Pfade
`GET /copilot_internal/user` und `GET /copilot/mcp_registry`, kein Teilbaum; `GET /copilot_internal/v2/token` endet so mit
`halter.pfad_verboten` (Stufe 15), bevor etwas das Ziel erreicht (fail closed). Grund: Die Leck-Sperre (Abschnitt 8) kennt nur
die gehaltenen Werte, nicht ein Token, das erst das Ziel erzeugt. alt: `GET /copilot_internal/*` an `api.github.com`. Fälle:
`s15-abgeleitetes-token` (`GET /copilot_internal/v2/token`, `halter.pfad_verboten`), Gegenproben
`a-modell-genauer-pfad-user` und `a-modell-genauer-pfad-mcp-registry` (gültig).

**Modell-Host nur mit genauen Pfaden (Nachtrag N1, Entscheid der Leitung, 25.11.2026).** Dieselbe Zusage gilt für den Wert von
`endpoints.api` (`api.individual.githubcopilot.com`): Dort stehen nur die gemessenen genauen Pfade `GET /models`, `GET /responses`,
`POST /auto`, `POST /models/session`, `POST /models/session/intent`, `POST /chat/completions` und `POST /agents/sessions`
(Liste mit Herkunft im Einstellungsvertrag, `rust/spec/einstellungen/README.md`, Nachtrag N1). alt: `GET /*` und `POST /*`; ein
Teilbaum kann die Zusage nicht halten, weil die Endpunkte des Hosts nicht gemessen sind. Jeden anderen Pfad lehnt der Halter mit
`halter.pfad_verboten` ab (Stufe 15) und schreibt eine Kettenzeile mit Methode und Pfad, nie Inhalt (Abschnitt 9). **Die Leitung
entscheidet beim ersten Start jede fehlende Regel einzeln anhand der Kette.** Fälle: `s15-modell-host-ausserhalb`
(`POST /v1/fremd`, `halter.pfad_verboten`), `s15-modell-host-unterpfad` (`GET /models/x`, `halter.pfad_verboten`), Gegenproben
`a-modell-host-chat` (`POST /chat/completions`) und `a-modell-host-modelle` (`GET /models`), beide gültig.

**Erststart-Profil (Nachtrag Erststart, Entscheid der Leitung, 25.11.2026).** Beim ersten echten Start mit Token gelten am
Modell-Host zuerst nur `GET /models` und `POST /chat/completions`, mit fest gewähltem Modell (kein `auto`;
`rust/spec/einstellungen/README.md`, Abschnitt „Erststart-Profil“). Grund: „gemessen“ heißt bei den sieben Pfaden oben, dass die
CLI sie ruft, nicht, dass ihre Antwort kein Token trägt. Die übrigen fünf (`GET /responses`, `POST /auto`, `POST /models/session`,
`POST /models/session/intent`, `POST /agents/sessions`) sind beim ersten Start nicht freigeschaltet; die Anfragen der CLI dorthin
enden mit `halter.pfad_verboten` (Stufe 15) und stehen mit Methode und Pfad in der Kette (Abschnitt 9). Fälle:
`s15-erststart-responses` (`modell.strom`), `s15-erststart-auto`, `s15-erststart-models-session`,
`s15-erststart-models-session-intent` und `s15-erststart-agents-sessions` (je `halter.pfad_verboten`), Gegenproben
`a-erststart-modelle` und `a-erststart-chat` (gültig). Test im Bau: `tests/dienst.rs`
`erststart_sperrt_die_fuenf_pfade_mit_kettenzeile` (fünf Kettenzeilen mit Op, Methode und Pfad, die Attrappe bekommt nichts, die
Kette ist ganz; die zwei freien Pfade erreichen das Ziel).

**Antwortform im Erststart (Nachtrag Erststart, Entscheid der Leitung, 25.11.2026).** Für jeden weiteren Pfad misst der Halter
vor der Freigabe die Form der Antwort. Die Diagnose gibt es nur hinter dem ausdrücklichen Schalter des Erststarts, nie im
Normalbetrieb: dem Feld `erststart_antwortform` eines Ziels in `halter.json` (Abschnitt 2.3a). Fehlt das Feld, schreibt der Halter
keine Diagnose, im ausgelieferten Bau wie im Prüfbau; der Prüfbau hat dafür keine eigene Naht. Wer den Schalter setzt, braucht
Schreibrecht an `/etc/werkbank/halter.json` (uid 0); die Sitzung des Agenten erreicht die Datei nicht. Für den Normalbetrieb fehlt
das Feld; `werkbank-pruefen` soll ein gesetztes Feld als Befund melden (OPEN 24).

- **Wann.** Nur bei `modell.aufruf`, wenn `<methode> <pfad>` der Anfrage genau gleich einer Regel des Schalters ist, und nur
  nach einem vollständigen Körper (`ende` ohne Code). Ein Leck-Treffer, ein Fehler des Ziels oder ein abgebrochener Körper geben
  keine Diagnose. `modell.strom` hat keine Diagnose (OPEN 25). Die Pfadprüfung (Stufe 15) läuft unverändert vorher: Der Schalter
  macht keinen Pfad frei, die Regel muss in `pfade` stehen.
- **Die Antwort geht weiter wie bisher.** Der Halter liest nur eine Kopie des Körpers; die Antwort selbst geht durch die
  Leck-Sperre (Abschnitt 8) an die Brücke wie ohne Schalter. Ein abgeleitetes Token, das die Leck-Sperre nicht kennt, erreicht
  damit im Messlauf die Brücke (OPEN 24).
- **Namen.** Der Halter liest die Kopie als JSON und nimmt jeden Schlüssel eines Objekts, rekursiv. Pfadform: ein Schlüssel `k`
  auf der obersten Ebene heißt `k`, unter einem Namen `p` heißt er `p.k`; die Elemente einer Liste unter `p` stehen unter `p[]`
  (eine Liste auf der obersten Ebene unter `[]`). Beispiel: `{"data":[{"id":"x"}],"access_token":"y"}` ergibt `access_token`,
  `data` und `data[].id`. Die Liste ist nach Bytes sortiert, jeder Name einmal. Kein Wert außer nach Punkt „Werte“, keine
  Länge, kein Typ.
- **Werte (Projektentscheid, 26.11.2026).** Grund: Das Erststart-Profil wählt das Modell fest und nie `auto`;
  `POST /auto` bleibt gesperrt. Um ein angebotenes Modell zu wählen, braucht die Leitung die Modellnamen des Kontos. Die Zeile
  trägt darum die Werte genau zweier Felder und keines anderen (dazu nur Werte fester Listen nach Punkt „Effort und
  Modellliste“): `data[].id`, nur wenn Methode und Pfad genau `GET` und
  `/models` sind (die Schlüssel `id` der Objekte in der Liste `data` auf der obersten Ebene), und `error.code`, nur bei einem
  Status ab 400 (der Schlüssel `code` des Objekts `error` auf der obersten Ebene). Werte gibt es nur bei der Form `json`. Kein
  anderes Feld, kein Kopf, kein Körper und kein Freitext stehen in der Zeile, auch nicht `data[].name` oder `access_token`.
  Ein Wert steht nur in der Zeile, wenn beide Prüfungen in dieser Reihenfolge bestehen:
  1. **Tokenmuster zuerst.** Tokenähnlich und damit verworfen ist ein Wert, der ohne Groß- und Kleinschreibung mit `gho_`,
     `ghu_`, `ghp_`, `ghs_`, `ghr_`, `github_pat_` oder `sk-` beginnt, eines der Wörter der Regel der Namen enthält, ein Teilstück
     zwischen `.`, `_` und `-` von mehr als 19 Byte hat oder ein gehaltenes Geheimnis in einer Form der Leck-Sperre enthält.
     Ein tokenähnlicher Wert wird verworfen, auch wenn er auf das Wortmuster passt, etwa `gho_` mit 36 weiteren Zeichen.
  2. **Wortmuster.** Der Wert ist ein Text und passt ganz auf `^[A-Za-z0-9._-]{1,64}$`.

  Jeder andere Wert der zwei Felder, auch eine Zahl, eine Liste oder `null`, steht nicht in der Zeile; dort steht wie bisher
  nur der Feldname in `namen`, und der Zähler `wert_verworfen` steigt um eins. Scheitert eine Prüfung, gibt es keinen Weg, der
  den Wert trotzdem schreibt. Die Modellnamen sind nach Bytes sortiert, jeder einmal, höchstens 200 je Antwort. Bestehen mehr
  als 200, stehen die ersten 200 in Bytefolge in der Zeile, die Zeile trägt `"abgeschnitten":true` und damit `"zu":true`, und
  kein weiterer Name erscheint. Grund: Eine feste Grenze hält die Zeile kurz; `abgeschnitten` sagt der Leitung, dass die Liste
  unvollständig ist und sie den Pfad nicht auf ihrer Grundlage beurteilen soll.
- **Effort und Modellliste (Entscheid des Orchestrators, 27.11.2026).** Grund: Ein 400 `invalid_reasoning_effort` wird nur
  lesbar, wenn die Zeile den gesendeten Effort und die Stufen des Modells nennt. Die Zeile trägt dafür Werte nur aus festen
  Listen, nie einen Text aus Anfrage oder Antwort:
  - **Stufen:** `none`, `low`, `medium`, `high`, `xhigh`, `max` (die Vereinigung von `capabilities.supports.reasoning_effort`
    in der gemessenen Antwort von `GET /models`). **Zustände:** `enabled`, `disabled`. Jeder andere vorhandene Wert, auch eine
    Stufe in anderer Schreibweise, eine Zahl, `null`, eine Liste oder ein Objekt, heißt `anderer`. Ein fehlendes Feld ist `null`.
  - **Anfrage.** Der Halter liest den Körper der Anfrage nur unter demselben Schalter und derselben Regel wie die Antwort, als
    JSON. Ist er ein Objekt, nennt `anfrage.reasoning_effort` den Schlüssel `reasoning_effort` der obersten Ebene und
    `anfrage.reasoning.effort` den Schlüssel `effort` im Objekt `reasoning` der obersten Ebene, je als Stufe, `anderer` oder
    `null`. Ist `reasoning` kein Objekt, ist `anfrage.reasoning.effort` `anderer`. Ein Körper, der kein JSON-Objekt ist, und
    `GET` ohne Körper geben zweimal `null`. Die zwei Werte der Anfrage stehen in jeder Form der Zeile, auch bei `kein_json`,
    `zu_gross` und `geheimnis`, weil sie nur aus der festen Liste stammen. Die Anfrage geht unverändert an das Ziel.
  - **Modellliste.** Nur bei `GET /models` und der Form `json`: `modelle` hat je Name aus `data[].id` (nach Punkt „Werte“
    bestanden und unter den ersten 200) genau die Schlüssel `policy.state` (Zustand, `anderer` oder `null`),
    `model_picker_enabled` und `capabilities.supports.reasoning_effort`. `model_picker_enabled` (der Schlüssel des Elements,
    Entscheid des Orchestrators, 28.11.2026) ist `true` oder `false`, wenn das Feld ein Wahrheitswert ist, sonst `null`, auch bei
    einem fehlenden Feld, `"true"`, einer Zahl, `null`, einer Liste oder einem Objekt; nie ein anderer Wert. Grund: Die CLI
    wählt ein Modell aus dem Argument nur, wenn die Liste es für die Auswahl freigibt; die Zeile zeigt das je Modell.
    `policy.state` ist genau `enabled` oder `disabled`, `null` nur bei fehlendem Feld; jeder andere Wert, auch `null` als Wert,
    eine andere Schreibweise oder eine Zahl, ist `anderer`. `capabilities.supports.reasoning_effort` Dieser ist `null`, wenn das Feld fehlt, `anderer`, wenn es keine Liste ist oder
    eine Ebene darüber kein Objekt ist, sonst eine Liste: die Stufen der Quelle in der Reihenfolge oben, je einmal, und zuletzt
    einmal `anderer` für jedes andere Element. `policy.state` ist `anderer`, wenn `policy` kein Objekt ist. Steht ein Name
    mehrfach in `data`, gelten die Werte seines ersten Elements. Ein Name, der Punkt „Werte“ nicht besteht, und ein Element,
    das kein Objekt ist oder keinen Schlüssel `id` hat, geben keinen Eintrag. Sonst ist `modelle` ein leeres Objekt.
  - `anderer` zählt nicht in `wert_verworfen`; es ist selbst der Befund „unerwarteter Wert“.
- **Modell der Anfrage (Entscheid des Orchestrators, 28.11.2026).** Grund: Ein 400 auf einen Effort wird erst deutbar, wenn die
  Zeile sagt, an welches Modell die Anfrage ging. Der Wert entsteht nur über einen Vergleich mit einer gemessenen Liste, nie
  als Text der Anfrage:
  - **Liste.** Die Liste ist `data[].id` (nach Punkt „Werte“ bestanden, höchstens die ersten 200) der zuletzt in diesem Lauf
    des Halters gemessenen Antwort auf `GET /models` desselben Ziels (Name aus `halter.json`). Gemessen ist eine vollständige
    Antwort auf `GET /models`, für die der Halter eine Zeile `halter.antwortform` schreibt (Schalter) oder die er als Modellliste
    ablegt (Punkt „Modellliste ablegen“, ohne Schalter). Die Liste im Speicher gilt, bis die nächste gemessene Antwort auf
    `GET /models` desselben Ziels sie ersetzt, längstens bis zum Ende des Laufs. Eine gemessene Antwort ohne Namen, auch eine der
    Formen `kein_json`, `zu_gross` oder `geheimnis`, ersetzt sie durch eine leere Liste. Der Halter liest die Liste beim Lesen der
    Anfrage. alt (bis 28.11.2026): „ohne Regel `GET /models` im Schalter gibt es keine Liste“ und „der Halter speichert sie nicht“.
    Beides entfällt mit dem Entscheid des Orchestrators vom 28.11.2026 (Vertrag `modellwahl`, Abschnitt 9): Ohne Schalter misst der
    Halter am Ziel von copilot, und die Liste liegt als Datei nach Punkt „Modellliste ablegen“. Die Liste im Speicher liest er nie
    aus der Datei zurück.
  - **Wert.** Ist der Körper der Anfrage ein JSON-Objekt und hat er auf der obersten Ebene den Schlüssel `model`, nennt
    `anfrage.model` den Eintrag der Liste, der dem Wert genau gleich ist (Bytes), wenn dieser Eintrag Tokenmuster und Wortmuster
    nach Punkt „Werte“ mit den gehaltenen Geheimnissen der Anfrage erneut besteht. Sonst ist der Wert `anderer`: ein Name, der
    nicht in der Liste steht, eine andere Schreibweise, kein Text, und jeder Name, solange keine Liste gemessen ist.
    Fehlt `model`, ist der Körper kein JSON-Objekt oder ist es `GET` ohne Körper, ist der Wert `null`. `anfrage.model` steht
    in jeder Form der Zeile wie die zwei Werte des Efforts und zählt nicht in `wert_verworfen`.
- **Modellliste ablegen (Entscheid des Orchestrators, 28.11.2026; Vertrag `modellwahl`, Abschnitte 1 bis 3 und 9).** Der Halter misst
  `GET /models` des Ziels von copilot immer, nicht nur hinter dem Schalter, und legt die Liste des Vertrags `modellwahl` als Datei ab.
  Die Zeile `halter.antwortform` bleibt hinter dem Schalter; ohne ihn steht keine Diagnose im Journal.
  - **Wann.** Bei jedem `modell.aufruf` mit genau `GET /models` an einem Ziel, dessen `schluessel` `anmeldung.copilot` ist. Andere
    Ziele, andere Pfade und `modell.strom` messen nie. Die Copilot CLI ruft `GET /models` bei jedem Start über die Brücke (gemessen
    in einem früheren Lauf mit Konto, CLI 1.0.88). Dazu fragt der Halter nach einer Anmeldung und ohne gültige Liste selbst ab
    (Punkt „Eigene Abfrage“). Die Pfadprüfung (Stufe 15) läuft vorher unverändert; ohne Regel `GET /models` in `pfade` erreicht
    keine Anfrage das Ziel, und es gibt keine Messung. alt (bis 29.11.2026): „Der Halter fragt nie selbst ab; eine eigene Abfrage
    wäre eine Anfrage ohne Aufrufer außerhalb der Prüfreihenfolge (Abschnitt 7), mit dem gehaltenen Token.“ Grund: Die erste
    Messung darf nicht an einem Start der CLI hängen (Entscheid des Orchestrators, 29.11.2026).
  - **Liste.** Nach dem vollständigen Körper liest der Halter die Kopie wie im Punkt „Werte“ und „Effort und Modellliste“: Tokenmuster
    zuerst, dann das Wortmuster, je Name die Werte des ersten Elements. Daraus bildet er die Liste nach Vertrag `modellwahl`,
    Abschnitt 3 „copilot“: dort die Abbildung und die Gründe, die Namensregel (Abschnitt 2) noch einmal, höchstens 200 Einträge.
    Die Einträge stehen in Bytefolge der Namen, der Reihenfolge der Zeile. `verworfen` zählt die Werte von `data[].id`, die der
    Halter verwarf (`wert_verworfen`), dazu jeden doppelten Namen und jeden Namen, der die Namensregel verletzt. `abgeschnitten`
    ist `true`, wenn mehr als 200 Namen bestanden. `gemessen_ms` ist die Uhr des Halters nach dem letzten Teil.
  - **Je Ziel eine Liste (Entscheid des Orchestrators, 29.11.2026).** Jedes Ziel hat seine eigene Datei, benannt nach dem Namen des
    Ziels in `halter.json` (Punkt „Ort und Rechte“). Eine Messung ersetzt nur die Liste ihres Ziels, nie die eines anderen. alt: „eine
    Datei `copilot-copilot.json` für jedes Ziel mit `anmeldung.copilot`; die spätere Messung ersetzte die frühere, gleich von welchem
    Ziel.“
  - **Jede Messung ersetzt die Liste ihres Ziels.** Status 401 oder 403 mit vollständigem Körper gibt `stand` `nicht_geprueft` mit
    `grund` `nicht_berechtigt`, in jeder Form (Entscheid des Orchestrators, 29.11.2026; gemessen im Lauf mit Konto vom 29.11.2026: die
    eigene Abfrage am Modell-Host von business bekam 401; Vertrag `modellwahl`, Abschnitt 1; alt: auch 401 und 403
    `antwort_ungueltig`). Ein anderer Status als 200 oder eine Form außer `json` gibt `stand` `nicht_geprueft` mit `grund`
    `antwort_ungueltig`, ebenso ein Leck-Treffer, ein Fehler im Körper und jeder andere Abbruch nach dem Kopf des Ziels. Scheitert
    der Weg vor dem Kopf (Verbinden, Senden, Kopf lesen), ist `grund` `quelle_nicht_erreichbar`. Grund: Wählbar ist nur, was die
    jüngste Messung freigibt; eine ältere Liste darf nach einer gescheiterten Messung nicht weiter gelten. Eine gemessene Liste legt
    der Halter vor der Zeile `ende` an die Brücke ab; nach einem Abbruch legt er die Liste `nicht_geprueft` am Ende des Wegs ab, also
    kurz nach der Fehlerantwort.
  - **Zuletzt angefragt.** Hat eine Anfrage an dieses Ziel einen Körper, der ein JSON-Objekt mit dem Schlüssel `model` ist, legt
    der Halter vor dem Weitergeben die Datei „zuletzt angefragt“ dieses Ziels ab: `{"fassung": 1, "ziel": <Name des Ziels>,
    "modell": <m>, "gemessen_ms": <Uhr>}`. alt: `"ziel": "copilot"` für jedes Ziel. `<m>` ist der Wert von `anfrage.model` nach Punkt „Modell der Anfrage“, also ein Eintrag der Liste im
    Speicher oder `anderer`, nie der Text der Anfrage. Ohne `model` und bei `GET` bleibt die Datei, wie sie ist. Die Anfrage geht
    unverändert an das Ziel.
  - **Ort und Rechte (Schritt I, gebaut).** Der Ordner `modellwahl` neben dem Ordner der Kette:
    `<heim>/.local/state/agent-workbench/halter/modellwahl/`, Ordner 0700 der eigenen Kennung, darin je Ziel `copilot-<ziel>.json`
    (die Liste) und `copilot-<ziel>.zuletzt.json`, je 0600; das Paket nennt jedes Ziel nach seinem Host, etwa
    `copilot-api.individual.githubcopilot.com.json`. alt: `copilot-copilot.json` und `copilot-copilot.zuletzt.json`.
    - **Namensregel für `<ziel>` (Entscheid des Orchestrators, 29.11.2026).** Der Name hat die Form `^[a-z0-9][a-z0-9._-]{0,63}$` (die
      Kennung von `halter.json`: kein `/`, kein NUL, kein Großbuchstabe, kein Punkt am Anfang), enthält kein `..`, endet nicht auf
      `.zuletzt` und ist nicht tokenähnlich (kein Anfang `gho_`, `ghu_`, `ghp_`, `ghs_`, `ghr_`, `github_pat_`, `sk-`, keines der
      Wörter `token`, `secret`, `key`, `session`, `credential`, kein Teil zwischen `.`, `_`, `-` länger als 19 Zeichen; Vertrag
      `modellwahl`, Abschnitt 2). Er trägt keinen Wert eines gehaltenen Geheimnisses (Leck-Sperre, Abschnitt 8). Grund: kein Verweis
      auf einen anderen Ordner; die Liste eines Ziels `x.zuletzt` träfe sonst die Datei „zuletzt angefragt“ des Ziels `x`; kein
      Geheimnis im Dateinamen. Ein Ziel, dessen Name die Regel verletzt, bekommt keine Datei und keine eigene Abfrage; eine Messung
      der CLI dort gibt die Zeile `halter.modellwahl_fehler` mit der Klasse `name` (Punkt „Fail closed“), und die Leser sehen
      „nicht geprüft“.
    - **Übergang.** Die alte Datei `copilot-copilot.json` liest nur noch ein Leser, dessen Ziel wirklich `copilot` heißt; im Paket
      heißt kein Ziel so. Sie bleibt liegen, bis sie älter als 24 h und damit ungültig ist; `postrm purge` räumt jede reguläre
      Datei in `modellwahl`, auch die neuen Namen (Paketvertrag, Teil A, „Entfernen“; `rust/paket/test_bau.py`
      `test_purge_clears_the_model_list_folder_of_the_holder`). `<heim>` ist das Heim aus `passwd` wie bei Ablage und Kette. Der Ordner liegt
    unter `halter`, den der Einschluss sperrt (Abschnitt 10); der Agent erreicht ihn nicht. In Schritt I sind Halter, „Lauf starten“
    und Dienst dieselbe Kennung: Sie lesen die Dateien, keine andere Kennung liest oder schreibt sie. „Für die Person nicht
    schreibbar“ gibt es in Schritt I nicht, weil die Person der Schreiber ist (gemessen in einer Wegwerf-VM, Ubuntu 26.04.1:
    Ordner 700, Datei 600, für ein zweites Konto weder lesbar noch schreibbar, dort keine neue Datei anlegbar).
  - **Schreiben.** Je Datei atomar, unter einer Sperre für alle Verbindungen: Der Halter öffnet `halter` ohne Verweis, legt
    `modellwahl` mit 0700 an, wenn es fehlt, und schreibt nur, wenn `modellwahl` ein Ordner der eigenen Kennung mit genau 0700 und
    kein Verweis ist. Dann: ein Rest `.<name>.neu` geht, die neue Datei `.<name>.neu` entsteht mit `O_CREAT | O_EXCL | O_NOFOLLOW`
    und 0600, Inhalt (kanonisches JSON nach RFC 8785 und ein LF), `fsync`, `renameat` auf `<name>`, `fsync` des Ordners. Ein Leser
    sieht so die alte oder die neue Datei, nie eine halbe (gemessen: 40 Messungen im Wechsel, 22967 Lesungen, 0 ungültig).
  - **Fail closed.** Scheitert ein Schritt, entfernt der Halter die neue Datei und die alte Datei `<name>` (nur in einem Ordner,
    der die Regel besteht), schreibt genau eine Zeile ins Journal und läuft weiter; die Antwort an die Brücke bleibt unverändert.
    Die Zeile: `halter.modellwahl_fehler: ` und das kanonische JSON-Objekt mit genau `datei` (`liste` oder `zuletzt`) und `klasse`
    (`ordner`: `halter` oder `modellwahl` fehlt, ist ein Verweis, gehört einer anderen Kennung oder hat nicht 0700; `ein_ausgabe`:
    Anlegen, Schreiben, `fsync` oder `renameat` scheitert; `name`: der Name des Ziels besteht die Namensregel nicht, es gibt keine
    Datei). Kein Pfad, kein Name, kein Inhalt, kein Text des Fehlers. Beispiel:
    `halter.modellwahl_fehler: {"datei":"liste","klasse":"ordner"}`. Die Zeile steht nicht in der Kette; es gibt keine neue Art im
    Register von Vertrag 5.
  - **Leser.** „Lauf starten“ und der Dienst nehmen eine Datei nur, wenn `modellwahl` ein Ordner der eigenen Kennung mit genau 0700
    und kein Verweis ist und die Datei eine reguläre Datei der eigenen Kennung mit 0600 ist. Sonst, und ohne Datei, gilt „nicht
    geprüft“ (Vertrag `modellwahl`, Abschnitt 4). So sehen die Leser auch dann „nicht geprüft“, wenn der Halter eine alte Datei in
    einem falschen Ordner nicht entfernen darf. Gebaut ist der Leser im Crate `modellwahl` (`modellwahl::liste_fuer`, Vertrag
    `modellwahl`, Abschnitt 1, „Ort“): Er liest die Datei des Ziels der Route; ohne eindeutiges Ziel gilt „nicht geprüft“. alt:
    „Gebaut ist der Leser nicht (Vertrag 1, Schritt 4b; Vertrag `dienst`).“
  - **Keine Geheimnisse.** Die Dateien tragen nur Namen, die der Halter nach Punkt „Werte“ durchließ, und Werte fester Listen.
    Ein gehaltenes Geheimnis im Körper stoppt die Leck-Sperre (Abschnitt 8), bevor eine Liste entsteht; die Liste ist dann
    `nicht_geprueft`. Kein Kopf, kein Token, kein Text der Antwort außer den Namen.
  - **Eigene Abfrage (Entscheid des Orchestrators, 29.11.2026; Vertrag `modellwahl`, Abschnitt 3).** Der Halter fragt `GET /models`
    selbst ab, wenn das gehaltene Token neu ist oder keine gültige Liste vorliegt. Die Abfrage liest nur und sendet keine
    Chat-Anfrage; im Lauf mit Konto vom 28.11.2026 kostete ein `GET /models` der CLI gemessen 0 Einheiten (chat 199/200 vorher und
    nachher). Die eigene Abfrage selbst ist mit Konto noch nicht gemessen.
    - **Auslöser.** Ein eigener Faden des Halters sieht sofort nach dem Start nach, danach alle 60 s. Grund: Die Annahmeschleife
      bleibt frei, auch wenn das Ziel bis zur Frist (Abschnitt 3) nicht antwortet. Kein Port, kein Recht, kein Ordner kommt hinzu.
    - **Panik im Faden (Entscheid des Orchestrators, 03.12.2026).** Unter Windows fängt der Faden eine Panik der Abfrage
      (`pipe::eigenabfrage_faden`). Dann folgen die Zeile `halter.panik: Panik im Faden der eigenen Abfrage, Ende mit 70`, das Ereignis
      mit der ID 2 und das Ende des Prozesses mit 70; der Wiederanlauf des Dienstes startet die Abfrage neu (Abschnitt 2.2a,
      „Dienstlauf“, Punkt 7). Unter Linux fängt derselbe Faden die Panik mit derselben Zeile, die ins Journal geht; ein Ereignis gibt
      es dort nicht. Das Ende `pipe::Haltende` setzt den Halt, die Annahmeschleife kehrt zurück, der Socket wird entfernt, und der
      Halter endet mit 70; systemd startet ihn nach `Restart=on-failure` neu (Abschnitt 2.2a, „Dienstlauf“, Punkt 7). alt: „Unter Linux
      beendet eine Panik nur den Faden, der Halter bedient weiter (OPEN 47).“ alt: kein Satz zur Panik; nach Abschnitt 2.2a,
      „Dienstlauf“, Punkt 7, beendete sie nur den Faden, ohne Ereignis und ohne Wiederanlauf.
    - **Ziele (Entscheid des Orchestrators, 29.11.2026; Nachtrag Gateway-Schlüssel, 18.12.2026).** Jedes Ziel aus `halter.json`,
      dessen `schluessel` `anmeldung.copilot` oder `anmeldung.gateway` ist (für `anmeldung.gateway` gilt statt `GET /models` die Regel
      `GET /v1/models`, die Anfrage ist `GET <praefix>/v1/models`, und Liste und Zeitdatei heißen `pi-<ziel>.json` und
      `pi-<ziel>.zuletzt.json`; Anmeldung, Begrenzung und Gültigkeit gelten je Ziel mit dem Wert seines `schluessel`; alt: nur
      `anmeldung.copilot`),
      dessen `pfade` eine Regel haben, die `GET /models` deckt (wie Stufe 15), und dessen Name die Namensregel besteht (Punkt „Ort
      und Rechte“). Ein Nachsehen geht die Ziele in der Reihenfolge ihrer Namen nacheinander durch. Jedes Ziel hat seinen eigenen
      Plan (Anmeldung, Abstand, Rückzug, letzte Abfrage), seine eigene Liste und seine eigene Zeile; ein Fehler an einem Ziel
      verlängert nur dessen Abstand. Ohne passendes Ziel fragt der Halter nie selbst ab. alt: „Genau das eine Ziel … Gibt es keines
      oder mehr als eines, fragt der Halter nie selbst ab.“
    - **Anmeldung.** Der Halter liest `anmeldung.copilot` bei jedem Nachsehen neu aus der Ablage. Er merkt sich nur den SHA-512 des
      Werts, nur im Speicher. Weicht er vom zuletzt gesehenen ab, gilt das Token als neu; der erste Blick nach dem Start zählt nicht
      als neu. Ein neues Token bleibt je Ziel vorgemerkt, bis dort eine eigene Abfrage lief. Ohne Token fragt der Halter nicht. Grund:
      `werkbank-anmelden` legt nur die Datei ab (Abschnitt 2.3) und meldet dem Halter nichts.
    - **Gültige Liste.** Die Datei `copilot-<ziel>.json` des Ziels besteht die Regel der Leser (Punkt „Leser“, höchstens 262144 Byte), ist
      ein JSON-Objekt mit `fassung` 1 und `stand` `gemessen`, und `gemessen_ms` liegt in `[jetzt − 86400000, jetzt]`, die Grenze
      eingeschlossen (Vertrag `modellwahl`, Abschnitt 3). Sonst liegt keine gültige Liste vor: Die Datei fehlt, ist falsch, ist
      `nicht_geprueft` oder älter als 24 h.
    - **Begrenzung** (je Ziel). Zwischen zwei eigenen Abfragen eines Ziels liegen mindestens 10 min, auch für ein neues Token. Nach dem n-ten Fehler in
      Folge wartet der Halter 10 min · 2^(n−1), höchstens 6 h. Fehler sind eine Liste `nicht_geprueft` mit `antwort_ungueltig`
      oder `quelle_nicht_erreichbar` (auch nach der Leck-Sperre) und ein gescheitertes Ablegen.
      Ein Erfolg setzt den Zähler zurück, ein neues Token ebenso. Springt die Uhr zurück, beginnt der Abstand neu. Grund: keine
      Schleife und keine Last am Ziel; nach einem Erfolg fragt der Halter erst wieder, wenn die Liste älter als 24 h ist.
      alt (bis 29.11.2026): „Fehler sind eine Liste `nicht_geprueft` (jeder Grund, auch `nicht_berechtigt`) und ein gescheitertes
      Ablegen.“
    - **Nach `nicht_berechtigt`** (je Ziel; Entscheid des Orchestrators, 29.11.2026). Endet die eigene Abfrage eines Ziels mit
      `nicht_berechtigt` (401 oder 403 mit vollständigem Körper, Punkt „Jede Messung ersetzt die Liste ihres Ziels“), fragt der
      Halter genau dieses Ziel nicht mehr, bis er ein neues Token sieht (Punkt „Anmeldung“), auch nach jedem Rückzug und ohne
      gültige Liste. Das gilt auch, wenn das Ablegen der Liste scheiterte; `nicht_berechtigt` ist die Antwort des Ziels. Mit dem
      neuen Token gilt die Begrenzung wie oben: Die Abfrage ist eine Anmeldung, frühestens 10 min nach der letzten eigenen
      Abfrage des Ziels. Andere Ziele behalten ihren Plan. Ohne Schlüssel gibt es keinen zweiten Versuch; die erste 401 ist das
      Ergebnis. Grund: Ein Konto ohne Business bekommt am Modell-Host von business mit demselben Token immer 401 (gemessen im Lauf
      mit Konto vom 29.11.2026); der Rückzug fragte es danach weiter, höchstens alle 6 h, ohne Aussicht auf eine andere Antwort.
      alt: `nicht_berechtigt` zählte als Fehler des Rückzugs.
      - **Nur im Speicher.** Die Sperre liegt wie der ganze Plan nur im Speicher des Halters. Nach einem Neustart fragt der Halter
        ein gesperrtes Ziel darum einmal neu, weil der erste Blick nicht als neues Token zählt und eine Liste `nicht_geprueft` keine
        gültige Liste ist; antwortet es wieder mit 401 oder 403, gilt die Sperre wieder. Grund: Keine Datei, kein Ordner und kein
        Recht kommen hinzu, und der Halter schreibt nur die Dateien des Punkts „Ort und Rechte“. Ein Neustart
        kostet höchstens ein `GET /models`, das nur liest. Ändert sich die Berechtigung des Kontos ohne neues Token (etwa ein Business-Platz für dasselbe Konto), sieht der Halter das so spätestens beim nächsten Start.
    - **Anfrage.** Genau `GET <praefix>/models`, ohne Abfrageteil, ohne Körper und ohne Köpfe aus einer Anfrage. Methode und Pfad
      sind feste Werte des Baus; ein anderer Pfad und ein Chat-Aufruf sind dort nicht erreichbar. Der Halter baut die Zeilen wie bei
      jedem Aufruf: `host`, `accept-encoding: identity`, der Kopf des Ziels mit dem Wert von `anmeldung.copilot`, `connection:
      close`. Es gelten die Fristen zum Ziel (Abschnitt 3).
    - **Antwort.** Die Antwort geht an niemanden. Ein gehaltenes Geheimnis in einem Kopf oder im Körper stoppt sie an der Leck-Sperre
      (Abschnitt 8, Journalzeile und Kettenzeile nach Abschnitt 9). Eine komprimierte Antwort und ein abgebrochener Körper geben
      `antwort_ungueltig`, auch mit 401 oder 403. Sonst liest der Halter die Kopie wie bei der Messung durch die CLI (Punkt „Liste“) und legt die Liste über
      denselben Schreiber ab (Punkt „Schreiben“, „Fail closed“). Die Namen ersetzen die Liste im Speicher für das Ziel (Punkt
      „Modell der Anfrage“). „Zuletzt angefragt“ bleibt unverändert. Eine Zeile `halter.antwortform` schreibt die eigene Abfrage
      nie, auch mit Schalter.
    - **Journal.** Je eigener Abfrage genau eine Zeile `halter.eigenabfrage` mit dem Namen des Ziels (Abschnitt 9). Ein Ziel, das
      der Plan nicht fragt (Abstand, Rückzug oder Sperre nach `nicht_berechtigt`), gibt keine Zeile, wie schon beim Rückzug:
      Die Zeile der Abfrage mit `nicht_berechtigt` steht schon im Journal, und eine Zeile je Nachsehen wäre eine Zeile je Minute.
    - **Abweichungen von der Prüfreihenfolge** stehen in Abschnitt 7.
    - **Fälle.** Wie beim Punkt „Fälle“ kennt das Fallformat keine Antwort des Ziels und keine Uhr. Die Regeln prüfen die Tests im
      Bau: `eigenabfrage::tests` (`gueltige_liste_mit_grenzen`, `abstand_verdoppelt_bis_sechs_stunden`,
      `erster_blick_und_ohne_token`, `anmeldung_einmal_auch_mit_gueltiger_liste`, `anmeldung_wartet_den_abstand_ab`,
      `rueckzug_nach_fehlern`, `nicht_berechtigt_sperrt_bis_zur_anmeldung`,
      `nicht_berechtigt_nur_am_eigenen_ziel_500_behaelt_den_rueckzug`, `nicht_berechtigt_nur_im_speicher`,
      `ende_aus_ergebnis_und_ablegen`, `uhr_rueckwaerts`, `zeile_ohne_pfad_und_wert`), `modellwahl::tests::datei::lesen_nur_nach_der_regel_der_leser`
      und `tests/dienst.rs` `eigenabfrage_nach_anmeldung_genau_einmal`, `eigenabfrage_nur_ohne_gueltige_liste`,
      `eigenabfrage_bei_liste_nicht_geprueft_oder_falschen_rechten`, `eigenabfrage_fehler_mit_rueckzug`,
      `eigenabfrage_401_und_403_heissen_nicht_berechtigt` (401 und 403, danach keine Abfrage mit demselben Token, Gegenprobe 500),
      `eigenabfrage_schleife_nach_nicht_berechtigt_erst_nach_anmeldung` (die echte Schleife mit zwei Zielen),
      `eigenabfrage_gescheitertes_ablegen_ist_ein_fehler`, `eigenabfrage_leck_kompression_und_abbruch`,
      `eigenabfrage_nur_an_zielen_von_copilot`, `eigenabfrage_fragt_jedes_ziel_selbst` und
      `eigenabfrage_schleife_fragt_sofort_und_endet`.
  - **Schritt II (Vorschlag, nicht gebaut).** Unter dem Systemnutzer `wb-halter` liest die Person `/var/lib/wb-halter/` nicht
    (`StateDirectoryMode=0700`, Paketvertrag Teil A2). Vorschlag: eigener Ordner `/var/lib/wb-halter-modellwahl/`
    (`wb-halter:wb-halter`, 0755, Dateien 0644) aus `tmpfiles.d`; dann liest die Person und schreibt nicht. Entscheidet der Bau von
    Schritt II, mit Messung.
  - **Fälle.** Das Fallformat dieses Vertrags kennt keine Antwort des Ziels. Die Liste prüfen die zehn Fälle `messung-copilot-*` (alt: sieben)
    des Vertrags `modellwahl` (`modellwahl::tests::faelle_messung_copilot` rechnet jeden nach) und die Tests im Bau:
    `modellwahl::tests` (`jeder_grund_der_tabelle`, `namensregel`, `liste_zaehlt_und_schneidet`, `zeilen_und_inhalt`,
    `zielname_im_dateinamen`, `datei::schreibt_atomar_mit_rechten`, `datei::falscher_ordner_schreibt_nichts`) und `tests/dienst.rs`
    `liste_ohne_schalter_aus_der_echten_form` (46 Modelle, 7 `enabled`, alle `model_picker_enabled` `false`; zweite Messung mit
    neuem Inode; Status 500), `liste_nach_401_und_403_nicht_berechtigt`, `liste_nur_mit_durchgelassenen_namen`, `zuletzt_angefragt_nur_aus_der_liste`,
    `liste_fail_closed_mit_journalzeile`, `liste_ohne_ziel_und_mit_leck`, `nur_das_ziel_copilot_misst`,
    `zwei_ziele_bekommen_zwei_listen` und `ziel_ohne_gueltigen_namen_bekommt_keine_datei`.
- **Grenzen.** Höchstens 1048576 Byte Körper (darüber: Form `zu_gross`, keine Namen), höchstens 256 Namen, je Name höchstens
  256 Byte, höchstens 32 Ebenen. Ein längerer Name bleibt weg; eine Überschreitung setzt `abgeschnitten`.
- **Regel der Namen.** Enthält ein Name `token`, `secret`, `key`, `session` oder `credential` (ohne Groß- und Kleinschreibung,
  auch als Teilwort, etwa `access_token`, `apiKey`, `monkey`), markiert die Zeile den Pfad mit `"zu":true`: Er bleibt zu, bis die
  Leitung entscheidet. Ebenso `"zu":true` bei jeder Form außer `json`, bei `abgeschnitten` und bei einem gehaltenen Geheimnis in
  einem Namen. Der Halter ändert dabei keine Regel; die Markierung ist ein Befund für die Leitung.
- **Gehaltenes Geheimnis als Name.** Steht ein gehaltenes Geheimnis in einer der Formen der Leck-Sperre in einem Namen, nennt die
  Zeile keine Namen und trägt die Form `geheimnis`.
- **Zeile.** Genau eine Zeile im Journal (stderr der Einheit): `halter.antwortform: ` und das kanonische JSON-Objekt (RFC 8785)
  mit genau `abgeschnitten` (bool), `form` (`json`, `kein_json`, `zu_gross` oder `geheimnis`), `methode`, `namen` (Liste),
  `pfad` (das Feld `pfad` der Anfrage), `status` (HTTP-Status des Ziels), `wert_verworfen` (Zahl, Punkt „Werte“), `werte`
  (Objekt mit genau `anfrage.model`, Name der Liste, `anderer` oder `null` nach Punkt „Modell der Anfrage“,
  `anfrage.reasoning.effort` und `anfrage.reasoning_effort`, je Stufe, `anderer` oder `null`, `data[].id`,
  einer Liste, `error.code`, Text oder `null`, und `modelle`, einem Objekt, Punkt „Effort und Modellliste“), `ziel` (Name aus
  `halter.json`) und `zu` (bool). Nie `abfrage`, ein Kopf, ein Wert außer nach den Punkten „Werte“ und „Effort und
  Modellliste“, `id`, `lauf` oder eine Person. Ein Zeilenumbruch in einem Namen ist im JSON maskiert; die Zeile
  bleibt eine Zeile. Die Zeile steht nicht in der Kette; es gibt keine neue Art im Register von Vertrag 5.

```
halter.antwortform: {"abgeschnitten":false,"form":"json","methode":"POST","namen":["access_token","data","data[].id"],"pfad":"/auto","status":200,"wert_verworfen":0,"werte":{"anfrage.model":null,"anfrage.reasoning.effort":null,"anfrage.reasoning_effort":null,"data[].id":[],"error.code":null,"modelle":{}},"ziel":"api.individual.githubcopilot.com","zu":true}
halter.antwortform: {"abgeschnitten":false,"form":"json","methode":"GET","namen":["data","data[].capabilities","data[].capabilities.supports","data[].capabilities.supports.reasoning_effort","data[].id","data[].model_picker_enabled","data[].name","data[].policy","data[].policy.state","object"],"pfad":"/models","status":200,"wert_verworfen":1,"werte":{"anfrage.model":null,"anfrage.reasoning.effort":null,"anfrage.reasoning_effort":null,"data[].id":["claude-sonnet-5.5","gpt-6-luna"],"error.code":null,"modelle":{"claude-sonnet-5.5":{"capabilities.supports.reasoning_effort":["low","medium","high","xhigh","max"],"model_picker_enabled":null,"policy.state":"disabled"},"gpt-6-luna":{"capabilities.supports.reasoning_effort":["none","low","medium","high","xhigh","max"],"model_picker_enabled":false,"policy.state":"enabled"}}},"ziel":"api.individual.githubcopilot.com","zu":false}
halter.antwortform: {"abgeschnitten":false,"form":"json","methode":"POST","namen":["error","error.code","error.message"],"pfad":"/chat/completions","status":400,"wert_verworfen":0,"werte":{"anfrage.model":"gpt-6-luna","anfrage.reasoning.effort":null,"anfrage.reasoning_effort":"anderer","data[].id":[],"error.code":"invalid_reasoning_effort","modelle":{}},"ziel":"api.individual.githubcopilot.com","zu":false}
```

Fälle der Form `konfig`: `k-gut-erststart-antwortform` (gültig, auch ein Pfad im Teilbaum von `pfade`), Gegenproben
`k-erststart-antwortform-ungedeckt` (`POST /auto` ohne Regel in `pfade`), `-teilbaum`, `-leer`, `-doppelt`, `-neun` und
`-server` (je `halter.konfig`). Tests im Bau: `antwortform::tests` (Namen ohne Werte mit Markenwert als Gegenprobe, jedes Wort
in jeder Schreibweise, Grenzen genau und um eins darüber, gehaltenes Geheimnis als Name, Zeilenumbruch im Namen; zu den Werten:
echte Modellnamen, ein anderes Feld ohne Wert, falsche Form mit 64 und 65 Byte, tokenähnlich vor dem Wortmuster je Regel, ein
`error.code`, die Grenze 200 und 201, ohne Form `json` kein Wert; zu Effort und Modellliste: `bekannter_effort_steht_in_der_zeile`,
`unbekannter_effort_wird_anderer`, `anfrage_ohne_effort`, `modellliste_mit_zustand_und_stufen`, `modellliste_mit_unerwarteter_form`, `modellliste_mit_auswahl_und_zustand`;
zum Modell der Anfrage: `modell_aus_der_liste`, `modell_nicht_in_der_liste`, `modell_ohne_gemessene_liste`,
`modell_mit_tokenform_wird_anderer`, `modell_fehlt_oder_kein_json`, `messen_gibt_die_liste_nur_fuer_models`),
`konfig::tests::erststart_antwortform_nur_genau_und_gedeckt`, `tests/dienst.rs` `antwortform_nennt_die_namen_ohne_werte` (die Antwort
kommt unverändert an, die Zeile nennt `access_token`, `data`, `data[].id` und `"zu":true`, der Markenwert steht weder in der
Zeile noch in der Kette), `antwortform_nennt_modellnamen_und_fehlercode` (Modellnamen aus `GET /models` und `error.code` aus einer
Antwort mit Status 400, kein Wert eines anderen Felds, kein Wert in der Kette), `ohne_schalter_keine_antwortform` (dieselbe
Antwort ohne Schalter: keine Zeile), `ohne_schalter_keine_modellnamen` (`GET /models` ohne Schalter: keine Zeile), `antwortform_nennt_effort_und_stufen` (Stufen und
Zustand je Modell, ein unbekannter Effort als `anderer` bei 400 `invalid_reasoning_effort`, ein bekannter unter `reasoning`, ohne
Effort `null`; die Anfrage kommt unverändert am Ziel an, kein Wert in der Kette), `antwortform_nennt_das_modell_der_anfrage`
(vor dem ersten gemessenen `GET /models` `anderer`, danach ein Name der Liste als dieser Eintrag, ein Name außerhalb der Liste
als `anderer` ohne seinen Text, ohne `model` `null`; die Liste gilt für spätere Anfragen des Laufs, kein Modell in der Kette) und `ohne_schalter_kein_effort`. Das Fallformat kennt
keine Antwort des Ziels; die Zeile prüft darum nur der Bau.

### `schluessel.vorhanden`

| Feld | Typ | Grenzen |
|---|---|---|
| `name` | Text | Name eines Geheimnisses |
| `ziel` | Kennung | ein Ziel aus `halter.json`; nur Rolle `bruecke` |

Die Anfrage trägt **genau eines** von `name` und `ziel` (Nachtrag Socket, vorhanden nach Ziel und Kette; Entscheid des
Vertragsinhabers, 25.11.2026). Beide Felder zugleich ergeben `halter.schluessel_unbekannt` (Stufe 8), keines von beiden
`halter.schluessel_fehlt` (Stufe 9). Mit `ziel` löst der Halter den Namen des Geheimnisses selbst über `schluessel` des Ziels in
`halter.json` auf; die Brücke kennt den Namen dann nicht. Ein Ziel, das nicht in `halter.json` steht, ergibt `halter.ziel_unbekannt`
(Stufe 14), nicht `false`: So bleibt ein Fehler der Konfiguration vom fehlenden Schlüssel unterscheidbar. Ein bekanntes Ziel ohne
Geheimnis ergibt `{"vorhanden": false}`. `ziel` darf nur die Rolle `bruecke` senden; jede andere Rolle bekommt `halter.rolle`
(Stufe 7). alt: nur `name`. Fälle: `a-vorhanden-ziel-bruecke`, `a-vorhanden-ziel-anmeldung`, `a-vorhanden-ziel-ohne-geheimnis`
(gültig), Gegenproben `s07-hub-vorhanden-ziel` und `s07-oberflaeche-vorhanden-ziel` (`halter.rolle`), `s08-vorhanden-name-und-ziel`,
`s09-vorhanden-ohne-name-und-ziel`, `s11-vorhanden-ziel-gross` und `s14-vorhanden-ziel-unbekannt`. Dass die Antwort für ein Ziel ohne
Geheimnis `false` ist, prüft der Bau (`tests/dienst.rs`), weil das Fallformat keine Antwort einer Anfrage kennt.

Antwort: `vorhanden` (`true` oder `false`). Im Bereich `person` zählt nur ein Geheimnis des Kontos des Aufrufers; für
den Hub als Vertreter ist die Antwort im Bereich `person` immer `false`. Für die Brücke als Vertreter (Windows) zählt das Konto aus
`konto` (Abschnitt 2.1). alt: „für einen Vertreter ist die Antwort im Bereich `person` immer `false`“. Die Antwort
nennt keinen Wert, keine Länge, keinen Zeitpunkt und keinen Hash.

### `modell.aufruf` (nur Rolle `bruecke`)

| Feld | Typ | Grenzen |
|---|---|---|
| `ziel` | Kennung | muss in `halter.json` stehen |
| `methode` | Text | `GET` oder `POST` |
| `pfad` | Text | `^/[A-Za-z0-9._~/-]{0,511}$`, ohne Abfrageteil; `methode` und `pfad` zusammen müssen zu einer Regel in `pfade` des Ziels passen |
| `abfrage` | Text oder `null` | der Abfrageteil ohne das `?`: `^[A-Za-z0-9._~!$&'()*+,;=:@/?%-]{1,1024}$`, nie `#`; `null` ohne Abfrageteil |
| `kopf` | Objekt | höchstens 64 Einträge, Name `^[a-z0-9-]{1,64}$`, Wert druckbares ASCII ohne CR und LF, höchstens 8192 Zeichen |
| `koerper_b64` | Text | Base64 mit Auffüllung, höchstens 32156332 Zeichen (Rohkörper höchstens 24117248 Byte); leer erlaubt |

- **Zusage zu `kopf` (Nachtrag Socket, vorhanden nach Ziel und Kette; Entscheid des Vertragsinhabers, 25.11.2026).** `kopf` ist ein
  JSON-Objekt, auch bei `modell.strom` und in der Zeile `beginn`. Daraus folgt: Die Reihenfolge der Köpfe geht nicht über den
  Halter, und ein doppelter Name ist nicht darstellbar (ein doppelter Schlüssel ist schon `halter.json_ungueltig`, Stufe 3). Nicht
  gemessen ist, dass die Copilot CLI einen Kopfnamen doppelt sendet. Das Verhalten ändert sich nicht; der Satz macht die Grenze
  für Vertrag 8 sichtbar.

- **Abfrageteil (Nachtrag B05).** alt: Ein Abfrageteil war nicht vorgesehen. neu: eigenes Pflichtfeld `abfrage`. Der Halter
  sendet `<pfad>?<abfrage>`. Ein `?` im Feld `pfad` bleibt `halter.wert_form` (Fall `s11-pfad-query` unverändert). Grund für
  ein eigenes Feld: Die Pfadprüfung (Stufe 15) läuft nur auf `pfad` und muss nie trennen. Dass die Copilot CLI einen
  Abfrageteil sendet, ist nicht gemessen (OPEN 14); ohne das Feld lehnte der Halter aber ab, was Vertrag 8 erlaubt.
- **Körpergrenze (Nachtrag B05).** alt: `koerper_b64` bis 33554432 Zeichen; das passte nie in eine Zeile von 33554432 Byte.
  neu: bis 32156332 Zeichen, das ist Base64 von 24117248 Byte. Mit höchstens 64 Köpfen bleibt die Zeile unter 33554432 Byte
  (gerechnet: 32156332 + 528768 Zeichen Köpfe). Vertrag 8 senkt seine Grenze für gebundene Ziele auf 24117248 Byte.
- **Pfadprüfung (Nachtrag B05).** Vor dem Abgleich mit `pfade` lehnt der Halter einen unsicheren Pfad mit
  `halter.pfad_verboten` ab: `//`, ein Segment `.` oder `..`, `%2e`, `%2f`, `%5c` in jeder Schreibweise (wie Vertrag 8,
  Abschnitt 13.2, Stufe 3; `\` und `%` lässt schon die Form von `pfad` nicht zu). Grund: Mit Teilbäumen ginge sonst
  `GET /copilot_internal/../user/repos` mit dem vollen Konto an `api.github.com`.
- Adresse, Host und Schlüssel des Ziels stehen nur in `halter.json`. Die Anfrage nennt keine Adresse. So kann kein
  Aufrufer den Schlüssel an ein anderes Ziel lenken.
- Verbotene Kopfnamen (`halter.kopf_verboten`): `authorization`, `proxy-authorization`, `x-api-key`, `api-key`, `cookie`,
  `set-cookie`, `host`, `content-length`, `transfer-encoding`, `connection`, `upgrade`, `te`, `trailer`, `keep-alive`,
  `proxy-connection`, `forwarded`, `x-forwarded-for`, `x-forwarded-host`, `accept-encoding`, `sec-websocket-extensions`,
  `x-http-method-override`, `x-http-method`, `x-method-override`, `x-original-method`, `x-original-url`, `x-original-uri`,
  `x-rewrite-url`, `x-forwarded-uri`, `x-forwarded-path`, `x-forwarded-prefix`, `x-envoy-original-path` (31 Namen).
  Den Kopf mit dem Schlüssel setzt der Halter selbst, mit dem Namen aus `halter.json`. alt: ohne `accept-encoding` und
  `sec-websocket-extensions`; beide setzt oder verweigert jetzt der Halter (unten). alt (bis 25.11.2026): 20 Namen, ohne die
  elf Köpfe ab `x-http-method-override`. Grund: Mit ihnen ersetzt ein Proxy vor dem Ziel, der sie beachtet, Methode oder Pfad
  und umginge so die Pfad- und Methodenprüfung des Halters (Stufe 15) als letzte Sperre. Fälle: je Kopf
  `s12-kopf-<name>` (`halter.kopf_verboten`), Gegenprobe `a-modell-kopf-gewoehnlich` (gültig).
- **Keine Kompression (Nachtrag B05).** An jedes Modellziel hängt der Halter `accept-encoding: identity` an. Trägt die
  Antwort `content-encoding` mit einem anderen Wert als `identity`, sendet er nichts davon weiter und endet mit
  `halter.ziel_komprimiert`. Grund: Die Leck-Sperre (Abschnitt 8) ist an komprimierten Bytes blind.
- Antwort als Strom: eine Zeile `beginn` (Status und Kopf), null oder mehr Zeilen `teil` (je höchstens 65536 Byte
  Nutzdaten), zum Schluss genau eine Zeile `ende`.
- **Antwortköpfe (Nachtrag B05).** alt: nur die Namen aus `halter.json`, Vorgabe nur `content-type`. neu: alle Köpfe des
  Ziels außer `connection`, `keep-alive`, `proxy-connection`, `te`, `trailer`, `upgrade`, `transfer-encoding`,
  `content-length`, `set-cookie`, `proxy-authenticate`, `authorization`, `proxy-authorization`, `x-api-key`, `api-key` und
  `cookie`, höchstens 64, je Wert höchstens 8192 Zeichen; ein Ziel mit mehr oder längeren Köpfen endet mit
  `halter.ziel_fehler`. Diese Sperrliste gilt für jedes gebundene Ziel und steht nur hier; sie ist um fünf Namen länger als die in
  Vertrag 8, Abschnitt 13.3 (`authorization`, `proxy-authorization`, `x-api-key`, `api-key`, `cookie`). Vertrag 8 nennt beide Listen
  und sagt, dass für ein gebundenes Ziel diese gilt. Die Leck-Sperre prüft jeden Kopf (Abschnitt 8).
  Grund: Welche Köpfe die CLI braucht, ist nicht gemessen; eine Positivliste bräche sie still. Das gilt nur für Modellziele;
  `mcp.aufruf` reicht keine Köpfe weiter.

### `modell.strom` (nur Rolle `bruecke`, Nachtrag B05)

Für eine Anfrage mit Upgrade auf WebSocket (RFC 6455). Gemessen ist der Modellaufruf der Copilot CLI 1.0.88 in einem Lauf
als `GET /responses` mit 101 und ohne `permessage-deflate`; im selben Lauf ging auch ein `POST /chat/completions` hinaus
(Vertrag 8, Abschnitt 12; OPEN 15). Der Bau braucht darum `modell.aufruf` und `modell.strom`.

| Feld | Typ | Grenzen |
|---|---|---|
| `ziel`, `pfad`, `abfrage`, `kopf` | wie `modell.aufruf` | `kopf` darf `sec-websocket-key`, `sec-websocket-version` und `sec-websocket-protocol` tragen |

- Die Methode ist immer `GET`; `methode` und `pfad` müssen wie bei `modell.aufruf` zu einer Regel in `pfade` passen
  (`GET <pfad>`). Einen Körper gibt es nicht.
- Der Halter setzt `upgrade: websocket`, `connection: upgrade`, `accept-encoding: identity` und den Kopf mit dem Schlüssel
  selbst. Einen Erweiterungskopf sendet er nie.
- Antwortet das Ziel nicht mit 101, läuft die Antwort wie bei `modell.aufruf` (`beginn`, `teil`, `ende`).
- Antwortet es mit 101 und trägt die Antwort `sec-websocket-extensions` (jede Schreibweise, jeder Wert), sendet der Halter
  keine 101, schließt zum Ziel und endet mit `halter.ziel_komprimiert`.
- Sonst sendet er `beginn` mit Status 101 und den Köpfen nach der Sperrliste oben, also ohne `upgrade` und `connection`;
  diese beiden setzt die Brücke zum Harness selbst. Ab dann ist der Strom offen. Die Brücke sendet die Bytes des Harness als Zeilen
  `{"daten_b64":…,"fassung":1,"id":<id des Stroms>,"op":"strom.teil"}` (je höchstens 65536 Byte), der Halter die Bytes des
  Ziels als Zeilen `teil`. Die Bytes gehen in beiden Richtungen unverändert weiter; Rahmen vom Harness sind maskiert.
- Der Halter liest die Rahmen des Ziels nach RFC 6455 Abschnitt 5.2. Ein gesetztes RSV-Bit ist `halter.ziel_komprimiert`;
  ein gesetztes Maskenbit, ein Opcode außer `0x0`, `0x1`, `0x2`, `0x8`, `0x9`, `0xA` oder eine Länge über 33554432 Byte ist
  `halter.ziel_fehler`. Die Prüfung der RSV-Bits kommt zuerst.
- **Rahmenregeln von RFC 6455 Abschnitt 5 (Nachtrag Rahmen).** Der Modellweg prüft die Rahmen eines gebundenen Ziels nicht noch
  einmal (Vertrag 8, Abschnitt 13.3); darum prüft sie der Halter, fail closed, am Rahmenkopf, sobald der Verstoß feststeht:
  1. ein Steuerrahmen (`0x8`, `0x9`, `0xA`) mit FIN=0 oder mit einer Länge über 125;
  2. eine Fortsetzung (`0x0`), während keine geteilte Nachricht offen ist;
  3. ein neuer Datenrahmen (`0x1` oder `0x2`), während eine geteilte Nachricht offen ist (ein Rahmen mit FIN=0 kam, die
     abschließende Fortsetzung fehlt).

  Eine Nachricht ist offen ab einem Datenrahmen mit FIN=0 und endet mit der Fortsetzung mit FIN=1. Steuerrahmen mit FIN=1 und
  Länge bis 125 dürfen mitten in einer offenen Nachricht stehen und ändern sie nicht. Jeder Verstoß ist ein **Abriss**: Der Halter
  sendet kein weiteres `teil`, schließt zum Ziel und sendet `ende` mit `halter.ziel_fehler`; zurückgehaltene Bytes der Leck-Sperre
  gehen nicht hinaus. Die Rahmen der Richtung Harness zum Ziel prüft der Halter nicht; er gibt sie unverändert weiter.
- Die Leck-Sperre läuft auf den Nutzdaten, wie Vertrag 8, Abschnitt 13.3 (W3): über die Nutzdaten aller Datenrahmen in
  Reihenfolge, über Rahmen- und Nachrichtengrenzen; Steuerrahmen je für sich.
- Ende: Die Brücke sendet `{"fassung":1,"id":<id des Stroms>,"op":"strom.ende"}`, oder das Ziel schließt. Der Halter
  sendet dann zuerst die zurückgehaltenen Bytes der Leck-Sperre (Abschnitt 8) als `teil`, dann `ende`, und schließt zum Ziel.
  Das gilt auch, wenn das Ziel mitten in einem Rahmen schließt: Es geht alles hinaus, was die Sperre gesehen hat, auch ein
  unvollständiger Rahmenkopf; ein abgeschnittener Rahmen ist kein Abriss. Beim Abriss (Rahmenregeln oben), bei einem Treffer
  der Leck-Sperre und bei `halter.ziel_komprimiert` geht Zurückgehaltenes nicht hinaus. Nach `ende` bearbeitet die Verbindung wieder Anfragen. Schließt die Brücke die
  Verbindung, schließt der Halter zum Ziel.
- `strom.teil` und `strom.ende` gelten nur auf einer Verbindung mit offenem Strom und mit dessen `id`. Sonst ist es
  `halter.strom` (Stufe 7a). Während der Strom offen ist, ist jede andere Op auf dieser Verbindung `halter.strom`.

### `modell.suche` (nur Rolle `bruecke`, Nachtrag B05)

Suche nach dem Schlüssel nach einem Lauf (Vertrag 8, Abschnitt 9a, E4). Der Wert verlässt den Halter nicht.

| Feld | Typ | Grenzen |
|---|---|---|
| `ziel` | Kennung | muss in `halter.json` stehen; gesucht wird das Geheimnis dieses Ziels (bei `anmeldung.*` das des Kontos des Aufrufers) |
| `pfade` | Liste | 1 bis 16 absolute Pfade, je 1 bis 4096 Zeichen, Form `^/[^\x00-\x1f]*$`, kein Segment `.` oder `..` |

- Was durchsucht und wie gezählt wird, folgt Vertrag 8, Abschnitt 9a, S3 und S4: Verknüpfungen nie verfolgt
  (`O_NOFOLLOW`), Ordner rekursiv, nur genaue Vorkommen der Bytes, auch über Lesegrenzen.
- Antwort: `antwort` mit `ok: true` und `suche` = `{"dateien":<n>,"nicht_lesbar":<n>,"treffer":<n>,"uebersprungen":<n>}`,
  je eine ganze Zahl von 0 bis 9007199254740991. Keine Pfade, keine Stellen, keine Teiltreffer.
- Grenze der Fassung 1: Der Halter liest mit der uid der Person, also dieselben Dateien wie die Brücke. Unter einem
  Systemnutzer muss die Suche mit den Rechten des Aufrufers laufen (OPEN 9). Unter Windows liest der Halter als
  `NT SERVICE\wb-halter` die Dateien der Person nicht; mit welchen Rechten die Suche für den Vertreter läuft, ist offen (OPEN 27).

### `mcp.aufruf` (nur Rolle `hub`)

| Feld | Typ | Grenzen |
|---|---|---|
| `lauf` | Kennung | Lauf, für den der Hub arbeitet |
| `server` | Kennung | muss in `halter.json` stehen |
| `werkzeug` | Text | `^[A-Za-z0-9_.-]{1,128}$` |
| `argumente` | Objekt | frei; geht unverändert an den Server |
| `person` | Text | `^ps_[0-9a-f]{32}$`, Pseudonym der Person |
| `vorschau_sha256` | Text oder `null` | 64 hex klein; `null` bei einem Aufruf ohne Vorschau |
| `schein` | Objekt | nur wenn der Aufruf einen Schein braucht (Abschnitt 6) |

- Die Klasse des Werkzeugs (`lesend` oder `schreibend`) liest der Halter aus seiner eigenen Kopie der Firmenvorgabe in
  `halter.json`, nie aus der Anfrage. Ohne Klasse gilt ein Werkzeug als schreibend (A89).
- Einen Schein braucht genau ein schreibender Aufruf auf einem Server mit Option „Freigabe je Schreibaufruf“ an (Vorgabe an,
  A90). Fehlt er, gilt `halter.schein_fehlt`. Liegt einer bei, wo keiner gebraucht wird, gilt `halter.schein_unerwartet`.
- Die Anfrage trägt **keinen** `digest`. Den `digest` rechnet der Halter selbst aus dem Aufruf, den er gleich sendet.
- Remote-Server: Der Halter setzt den Token beim Aufruf ein. Lokaler Server mit Token: nur unter Windows, als Kind des
  Halters unter dessen Dienstkonto (Abschnitt 2.2); unter Linux und macOS Fassung 1 nicht (Abschnitt 2.1).
- Antwort: `ergebnis`, das Ergebnisobjekt des MCP-Servers. Meldet der Server einen JSON-RPC-Fehler, antwortet der Halter
  `halter.mcp_fehler` mit `mcp_code` (der Zahl), ohne den Text des Servers.

### `schluessel.setzen` und `schluessel.loeschen` (nur Rolle `oberflaeche`)

| Feld | Typ | Grenzen |
|---|---|---|
| `name` | Text | Name eines Geheimnisses im Bereich `person` |
| `wert_b64` | Text | nur bei `setzen`: Base64, 4 bis 16384 Zeichen |
| `nachweis` | Text | 1 bis 8192 Zeichen druckbares ASCII ohne Leerzeichen; frischer Menschen-Nachweis der Stelle |

Der Halter prüft den Nachweis bei der Stelle (Form OPEN 1). Er legt das Geheimnis unter dem Konto des Aufrufers mit dem
Pseudonym aus dem Nachweis ab. `setzen` ersetzt ein vorhandenes Geheimnis desselben Namens. `loeschen` überschreibt die
Datei vor dem Entfernen nicht (hergeleitet: auf SSD ohne Wirkung) und meldet auch bei fehlendem Geheimnis `ok`.

### `anmeldung.uebergeben` (nur Rolle `oberflaeche`, Nachtrag Halter unter Windows)

Herkunft: Entscheid des Orchestrators, 01.12.2026, W2, Option (b) als Übergang. Die Person legt ihre eigene Anmeldung in die Ablage
des Halters, ohne Menschen-Nachweis. Grund: `schluessel.setzen` bleibt gesperrt, bis die Form des Nachweises steht (OPEN 1); unter
Windows gehört die Ablage dem Dienstkonto, und die Person darf nicht hineinschreiben (Abschnitt 2.2). Die Op entspricht F7 b unter
Linux, wo die Person ihre eigene Anmeldung als Datei schreibt.

| Feld | Typ | Grenzen |
|---|---|---|
| `name` | Text | Name eines Geheimnisses (Abschnitt 4); nur die Art `anmeldung`, sonst `halter.bereich` (Stufe 13) |
| `wert_b64` | Text | Base64 mit Auffüllung, 4 bis 16384 Zeichen; der dekodierte Wert hat die Form einer Datei der Ablage ohne das LF: 1 bis 12288 Zeichen aus `\x21` bis `\x7e`, sonst `halter.wert_form` (Stufe 11) |

- **Nur das eigene Konto.** Der Halter legt den Wert unter dem gemessenen Konto des Aufrufers ab (Windows: `geheim\<SID>\<name>`,
  Abschnitt 2.2a), nie unter einem anderen. Die Anfrage nennt kein Konto; ein Feld `konto` ist `halter.rolle` (Stufe 7), ein anderes
  unbekanntes Feld `halter.schluessel_unbekannt`. Ein Prozess, dessen SID nicht in `konten` steht, hat keine Rolle (`halter.peer`).
- **Nur schreiben.** Die Antwort ist `ok: true` ohne weiteres Feld. Keine Op liest den Wert zurück; `schluessel.vorhanden` sagt nur
  `true` oder `false`. Ein vorhandener Wert desselben Namens und Kontos wird ersetzt.
- **Kettenzeile vor der Wirkung.** Vor dem Ablegen schreibt der Halter eine Zeile `halter.anmeldung_uebergeben` in seine Kette
  (Abschnitt 9). Lässt sie sich nicht anhängen, legt er nichts ab, schreibt die Zeile `halter.kette_fehler` (Abschnitt 2.3, „Fehler
  im Lauf“) und antwortet `halter.intern`. Grund: Eine Übergabe ohne Spur wäre eine stille Änderung eines Geheimnisses.
- **Andere Rollen.** Hub und Brücke bekommen `halter.rolle` (Stufe 7), auch der Vertreter.
- **Linux und macOS.** Die Op gehört zur gemeinsamen Schnittstelle. Unter Linux Schritt I schreibt `werkbank-anmelden` weiter die
  Datei selbst (Abschnitt 2.3, F7 b); ob Schritt II diese Op nutzt, bleibt OPEN 18. Unter macOS hält der Halter in Fassung 1 kein
  `anmeldung.*` (Abschnitt 2.4). Bis dahin lehnt ein System ohne Übergabe eine gültige Anfrage fail closed mit `halter.intern` ohne
  Kettenzeile ab (OPEN 43; Verhaltensänderung unter Linux, alt: `halter.op_unbekannt`).
- **Fälle** (in `faelle/`, Abschnitt 12; alt: „in `faelle-ausstehend/`“, gebaut mit dem Server unter Windows): `a-uebergeben-eigenes-konto` (gültig), `a-uebergeben-ersetzt` (gültig, ein Wert
  liegt schon), Gegenproben `s02-uebergeben-fremdes-konto` (SID nicht in `konten`, `halter.peer`), `s07-uebergeben-konto-genannt`
  (Feld `konto` mit einem fremden Konto, `halter.rolle`), `s13-uebergeben-anderer-name-mcp` und `s13-uebergeben-anderer-name-modell`
  (`halter.bereich`), `s07-uebergeben-bruecke` und `s07-uebergeben-hub` (`halter.rolle`), `s11-uebergeben-wert-leerzeichen`
  (`halter.wert_form`) und `s08-uebergeben-nachweis` (Feld `nachweis`, `halter.schluessel_unbekannt`).

### `git.aufruf` (nur Rolle `bruecke`, Nachtrag git-Adapter)

Herkunft: Auftrag Provider-Adapter git, 18.12.2026. Der Modellweg gibt eine Anfrage des git-Smart-HTTP-Protokolls an den Halter; der
Halter tauscht den Platzhalter gegen den Zugangswert des Kontos und ruft den Git-Server der Firma. Felder, Prüfstufen G1 bis G9,
signierte Freigaben und Antwortform stehen im Vertrag `rust/spec/git-adapter/README.md`, Abschnitte 2a, 5 und 5a.

- **Hier gilt nur die Form** (Stufen 1 bis 13 dieses Vertrags). Nach dem Schema folgen keine Stufen 14 bis 27; die Stufen des
  git-Adapters liefern ihre Codes `git.*` im Kopf `x-werkbank-code` einer Antwort `beginn`.
- **Block `git` in `halter.json`:** optionaler siebter Schlüssel (Abschnitte 2.2a und 2.3a), Form im Vertrag git-Adapter, Abschnitt 4.
  Ohne ihn kennt der Halter kein Git-Ziel. alt: sechs Schlüssel, genau.
- **Geheimnis:** `anmeldung.<kennung>` des aufrufenden Kontos, wie `modell.aufruf` mit `anmeldung.*`.
- **Journal:** eine Zeile je Aufruf ohne Köpfe, Körper und Wert (Vertrag git-Adapter, Abschnitt 2a).
- **Einlösen:** Die Kennung `fg-…` einer genutzten Freigabe steht bis zu ihrer Frist in derselben Liste wie `einmal` der Scheine
  (Abschnitt 6); beide Formen überschneiden sich nicht.
- **Fälle:** Crate-Tests `rust/crates/halter/tests/git_aufruf.rs`; keine Fälle in `faelle/`.

## 5. Antworten

Jede Zeile hat `art`, `fassung` (`1`) und `id`. Die Form ist geschlossen; das Schema `$defs/antwort` ist die vollständige
Liste dessen, was herausgehen darf.

| `art` | Inhalt |
|---|---|
| `antwort`, gelungen | `ok: true`, dazu `vorhanden` (bei `schluessel.vorhanden`), `ergebnis` (bei `mcp.aufruf`), `suche` (bei `modell.suche`) oder nichts |
| `antwort` oder `ende`, Fehler | `ok: false`, `code`, `grund` (der feste Text aus Abschnitt 7), bei `halter.mcp_fehler` dazu `mcp_code`; `id` ist `null`, wenn die Zeile kein Objekt mit gültigem `id` war |
| `beginn` | `status` (100 bis 599, 101 nur bei `modell.strom`), `kopf` (höchstens 64 Einträge, je Wert höchstens 8192 Zeichen; alt: 16 und 1024) |
| `teil` | `daten_b64` |
| `ende`, gelungen | `ok: true` |

Kein Feld trägt einen Schlüssel, einen Token, eine Länge eines Geheimnisses, einen Fehlertext eines Ziels oder einen Pfad.

## 6. Schein und digest

`digest` = sha256 hex klein über die RFC-8785-Bytes von
`{"argumente", "person", "server", "vorschau_sha256", "werkzeug"}`.

Der Schein (`$defs/schein`) besteht aus `daten` und `signatur`:

| Feld in `daten` | Typ | Bedeutung |
|---|---|---|
| `art` | Kennung | genau `mcp-schein` (nicht der Ticket-Schlüssel der Stelle; Nachtrag 18.11.2026) |
| `fassung` | Ganzzahl | genau `1` |
| `kid` | Kennung | Schlüsselkennung; der Halter kennt nur die `kid` aus `halter.json` |
| `anfrage` | Text | `^mf-[0-9]{1,15}-[1-9][0-9]{0,9}$`, die Kennung der Anfrage bei der Stelle (Vertrag 6, Abschnitt 4; Nachtrag 18.12.2026, alt: `mf_<32 hex>`) |
| `digest` | 64 hex | der freigegebene Aufruf |
| `lauf` | Kennung | Lauf, für den freigegeben wurde |
| `ausgestellt`, `ablauf` | Ganzzahl | Millisekunden seit 1970, UTC |
| `einmal` | 32 hex | 128 Bit Zufall der Stelle |

`signatur` ist Ed25519 (RFC 8032) über die RFC-8785-Bytes von `daten`, Base64 mit Auffüllung (88 Zeichen). Der öffentliche
Schlüssel je `kid` steht in `halter.json`; er gehört dem eigenen Schlüsselpaar der Stelle nur für MCP-Scheine. Wie die Stelle
den Schein ausstellt (Schlüssel, `kid`, `einmal`, `lauf` gleich `sitzung`), steht in Vertrag 6, Abschnitt 20 (Nachtrag 18.12.2026).

Prüfung in fester Reihenfolge (Stufen 19 bis 26 in Abschnitt 7): `kid` bekannt; Signatur gültig; `art` und `fassung`;
`lauf` gleich `lauf` der Anfrage; `digest` gleich dem selbst gerechneten; Zeitform (`ablauf − ausgestellt` von 1 bis 86400000,
`ausgestellt` höchstens 5000 ms nach der eigenen Uhr); Frist (`ausgestellt` nicht vor dem eigenen Start, eigene Uhr vor
`ablauf`); `einmal` noch nicht eingelöst.

**Einlösefrist und Schein (B15, aufgelöst, Entscheidung vom 23.11.2026):** Der Schein trägt die eingestellte
Einlösefrist als `ablauf − ausgestellt`; die Stelle setzt `ablauf` auf `ausgestellt` plus `einloesefrist_ms` aus der Einstellung
(Vorgabe 300000, Bereich 1 bis 86400000 in `rust/spec/einstellungen/README.md` und `rust/spec/stelle/README.md`). Der Halter
liest die Einstellung nicht und prüft nur denselben Bereich 1 bis 86400000; die Stelle bleibt die einzige Quelle der Frist.
alt: Schein höchstens 300000 ms (Widerspruch OPEN 13).

**Einmal-Einlösung (A105).** Nach bestandener Prüfung trägt der Halter `einmal` unter einer einzigen Sperre für alle
Verbindungen als eingelöst ein, **bevor** er den Aufruf an den Server sendet. Zwei gleichzeitige Anfragen mit demselben
Schein führen darum genau einmal aus. Scheitert der Aufruf danach, bleibt der Schein verbraucht; ein neuer Versuch braucht
eine neue Freigabe. Eingelöste Kennungen hält der Halter im Speicher bis zu ihrem `ablauf`. Nach einem Neustart lehnt er
jeden Schein ab, der vor dem eigenen Start ausgestellt wurde; so braucht er keine Datei. Den Ausgang meldet der Halter mit
`mcp.ausgefuehrt` an die Stelle (Op); die Stelle nimmt je Anfrage nur eine Meldung an (zweite Sperre).

## 7. Fehlercodes und Prüfreihenfolge

Die Prüfung meldet genau einen Code: den der ersten verletzten Stufe. Code und Grund sind feste ASCII-Texte. Der Hub und die
Brücke reichen nur den Code weiter.

| Stufe | Code | Verletzung | Grund |
|---|---|---|---|
| 1 | `halter.zu_gross` | Zeile über 33554432 Byte | `Zeile zu gross` |
| 2 | `halter.peer` | Peer-Messung gescheitert oder keine Rolle (Abschnitt 2) | `Aufrufer nicht zugelassen` |
| 2a | `halter.zu_viele` | nur Windows: die 17. offene Verbindung derselben gemessenen SID der Rolle `oberflaeche` oder ohne Rolle, oder die 17. ohne gemessene SID (Abschnitt 2.2; Nachtrag Halter unter Windows; Entscheid des Orchestrators, 01.12.2026). alt: „nur Windows: die 17. offene Verbindung derselben SID einer Person“ | `zu viele Verbindungen` |
| 3 | `halter.json_ungueltig` | kein UTF-8, BOM, Syntaxfehler, doppelter Schlüssel, kein Objekt, `NaN` | `kein gueltiges JSON` |
| 4 | `halter.nicht_kanonisch` | Bytes sind nicht RFC 8785 | `nicht kanonisch` |
| 5 | `halter.fassung_unbekannt` | `fassung` fehlt oder ist nicht die Ganzzahl `1` | `Fassung unbekannt` |
| 6 | `halter.op_unbekannt` | `op` fehlt, ist kein Text oder nicht in der Tabelle | `Op unbekannt` |
| 7 | `halter.rolle` | Op nicht erlaubt für die Rolle, oder `schluessel.vorhanden` mit `ziel` ohne Rolle `bruecke`, oder ein Feld `konto` von einem Aufrufer, der kein Vertreter der Rolle `bruecke` ist (Nachtrag Halter unter Windows) | `Op fuer Rolle nicht erlaubt` |
| 7a | `halter.strom` | `strom.teil` oder `strom.ende` ohne offenen Strom dieser `id`, oder eine andere Op bei offenem Strom (Nachtrag B05) | `kein passender Strom` |
| 8 | `halter.schluessel_unbekannt` | ein Schlüssel außerhalb der Form, auch im Schein | `unbekannter Schluessel` |
| 9 | `halter.schluessel_fehlt` | ein Pflichtschlüssel fehlt | `Pflichtfeld fehlt` |
| 10 | `halter.typ_falsch` | falscher JSON-Typ | `falscher Typ` |
| 11 | `halter.wert_form` | Muster, Länge, Aufzählung oder Base64 verletzt | `Wert hat falsche Form` |
| 12 | `halter.kopf_verboten` | verbotener Kopfname in `kopf` | `Kopf nicht erlaubt` |
| 13 | `halter.bereich` | `setzen` oder `loeschen` für einen Namen im Bereich `maschine`, oder `anmeldung.uebergeben` für einen Namen außerhalb der Art `anmeldung` (Nachtrag Halter unter Windows) | `Bereich nicht erlaubt` |
| 14 | `halter.ziel_unbekannt` | `ziel` oder `server` nicht in `halter.json` (auch `ziel` bei `schluessel.vorhanden`) | `Ziel unbekannt` |
| 15 | `halter.pfad_verboten` | `pfad` unsicher (Abschnitt 4, Pfadprüfung), oder `methode` und `pfad` passen zu keiner Regel des Ziels | `Pfad nicht erlaubt` |
| 15a | `halter.vertreter` | nur Windows: der Vertreter der Rolle `bruecke` nennt kein `konto` oder eines, das nicht in `konten` steht (Abschnitt 2.1; Nachtrag Halter unter Windows) | `Vertreter ohne gueltiges Konto` |
| 16 | `halter.kein_schluessel` | kein Geheimnis für Ziel oder Server (im Bereich `person`: keines mit diesem Namen und dieser `person`; bei `anmeldung.*` keines mit diesem Namen und dem Konto des Aufrufers) | `kein Schluessel hinterlegt` |
| 17 | `halter.person` | das Geheimnis gehört einem anderen Konto als dem des Aufrufers, und der Aufrufer ist kein Vertreter | `Person passt nicht` |
| 18 | `halter.schein_fehlt` oder `halter.schein_unerwartet` | Schein fehlt, obwohl gebraucht, oder liegt bei, obwohl nicht gebraucht | `Schein fehlt` oder `Schein nicht erwartet` |
| 19 | `halter.schein_kid` | `kid` unbekannt | `Schluesselkennung unbekannt` |
| 20 | `halter.schein_signatur` | Signatur ungültig | `Signatur ungueltig` |
| 21 | `halter.schein_art` | `art` nicht `mcp-schein` oder `fassung` nicht `1` | `falsche Art des Scheins` |
| 22 | `halter.schein_lauf` | `lauf` des Scheins nicht der der Anfrage | `Schein fuer anderen Lauf` |
| 23 | `halter.schein_digest` | `digest` passt nicht zum Aufruf | `Schein passt nicht zum Aufruf` |
| 24 | `halter.schein_zeit` | Zeitform verletzt | `Zeiten des Scheins ungueltig` |
| 25 | `halter.schein_abgelaufen` | vor dem Start ausgestellt oder abgelaufen | `Schein abgelaufen` |
| 26 | `halter.schein_benutzt` | `einmal` schon eingelöst | `Schein schon benutzt` |
| 27 | `halter.nachweis` | Menschen-Nachweis ungültig oder nicht frisch | `Nachweis ungueltig` |
| 28 | `halter.ziel_fehler` | Ziel oder Server nicht erreichbar, Frist zum Ziel verstrichen (Abschnitt 3), Rahmen des Ziels nicht lesbar oder gegen RFC 6455 Abschnitt 5 (Abschnitt 4, Rahmenregeln), zu viele oder zu lange Antwortköpfe | `Ziel nicht erreichbar` |
| 28b | `halter.ziel_tls_kette` | TLS zum Ziel: die Kette führt zu keiner Wurzel des Truststores des Systems (nur Linux; Nachtrag Gateway-Schlüssel) | `TLS zum Ziel: Kette unbekannt` |
| 28c | `halter.ziel_tls_name` | TLS zum Ziel: das Zertifikat nennt den Host des Ziels nicht (nur Linux; Nachtrag Gateway-Schlüssel) | `TLS zum Ziel: Hostname passt nicht` |
| 28a | `halter.ziel_komprimiert` | Antwort mit `content-encoding` außer `identity`, 101 mit `sec-websocket-extensions` oder Rahmen mit RSV-Bit (Nachtrag B05) | `Antwort komprimiert` |
| 29 | `halter.mcp_fehler` | MCP-Server meldet einen JSON-RPC-Fehler | `MCP-Server meldet Fehler` |
| 30 | `halter.leck_gesperrt` | eine ausgehende Zeile enthielte ein Geheimnis (Abschnitt 8) | `Antwort enthielt einen Schluessel` |
| 31 | `halter.intern` | unerwarteter Fehler | `interner Fehler` |

Stufe 2a antwortet mit `id` `null`, bevor der Halter eine Zeile liest, und schließt die Verbindung. Stufe 15a gilt für
`schluessel.vorhanden`, `modell.aufruf`, `modell.strom` und `modell.suche` des Vertreters, nach Stufe 14 (das Ziel ist bekannt) und vor
Stufe 16 (der Halter sucht erst nach dem Geheimnis, wenn das Konto feststeht). Für `anmeldung.uebergeben` laufen die Stufen 14 bis 27
nicht; nach Stufe 13 kommt nur das Ablegen (Abschnitt 4). Stufen 1 bis 27 laufen, bevor irgendetwas das Ziel erreicht. Ab Stufe 28 ist der Aufruf gesendet; bei `mcp.aufruf` mit
Schein ist der Schein dann verbraucht. Client-seitig gibt es dazu `halter.dienst_unecht` (Abschnitt 2.1).

**Eigene Abfrage (Entscheid des Orchestrators, 29.11.2026; Abschnitt 4, Punkt „Eigene Abfrage“).** Die eigene Abfrage von
`GET /models` hat keine Zeile und keinen Aufrufer. Sie weicht so von der Reihenfolge ab:

- Stufen 1 und 3 bis 13 entfallen. Es gibt keine Zeile; Methode, Pfad, Abfrageteil, Köpfe und Körper sind feste Werte des Baus.
- Stufen 2 und 7 entfallen. Es gibt keinen Peer und keine Rolle; der Halter selbst löst aus. Grund: Außer `halter.json` (root-eigen,
  Abschnitt 2.3) und der eigenen Ablage bestimmt nichts von außen die Anfrage.
- Stufe 14: Der Halter wählt die Ziele nach Schlüssel, Regel und Namensregel, nicht nach einem Namen einer Anfrage. Jedes
  passende Ziel wird abgefragt, je mit eigenem Plan; kein passendes Ziel heißt keine Abfrage (Entscheid des Orchestrators, 29.11.2026).
  alt: „Kein oder mehr als ein passendes Ziel heißt keine Abfrage.“
- Stufe 15 gilt unverändert über dieselbe Regel. Ohne passende Regel fragt der Halter nicht; eine Kettenzeile
  `halter.pfad_verboten` gibt es dann nicht, weil nichts abgelehnt wird.
- Stufen 16 und 17: Das Token ist `anmeldung.copilot` der eigenen Ablage, also der Kennung des Halters (in Schritt I die Person).
  Ohne Token keine Abfrage und keine Zeile.
- Stufen 18 bis 27 entfallen wie bei jedem `modell.aufruf`.
- Stufen 28 bis 31 gelten. Statt einer Fehlerantwort an die Brücke steht das Ergebnis in der Liste und in der Zeile
  `halter.eigenabfrage` (Abschnitt 9). Ein Treffer der Leck-Sperre schreibt die Kettenzeile `halter.leck_gesperrt` mit `op`
  `modell.aufruf` und dem Namen des Ziels.

## 8. Was nie herausgeht (A14, A93, A106)

- Kein Wert eines Geheimnisses in einer Antwort, einem Fehlertext, einer Protokollzeile, dem Ereignisprotokoll, argv oder
  der Umgebung eines Prozesses außerhalb des Halters und seiner Kinder. Das gilt auch für ein abgeleitetes Token, das ein
  Ziel gegen ein Geheimnis ausgibt (A93; Abschnitt 4, „Abgeleitete Tokens“).
- **Leck-Sperre.** Vor dem Senden jeder Zeile prüft der Halter die Nutzdaten (`daten_b64` dekodiert, `kopf`, `ergebnis` als
  kanonische Bytes) auf jedes Geheimnis, das er hält, in jeder dieser Formen: die Bytes selbst; Base64 und Base64url, mit und ohne
  Auffüllung, in jedem der drei Versätze (gesucht werden die Zeichen, die allein Bytes des Geheimnisses bestimmen; die Zeichen an
  beiden Enden hängen von den Nachbarbytes ab); und Prozentkodierung mit großen oder kleinen Hexziffern, auch gemischt mit rohen
  Bytes (gesucht wird in den Nutzdaten und in den Nutzdaten nach Auflösen jedes `%XX`, dort auch nach den Base64-Formen). Beim
  Strom hält er die letzten (3 × längste Form − 1) Byte zurück, bis der nächste Teil sie abdeckt; die längste Form ist die
  längere von Geheimnis und Base64-Form, der Faktor 3 deckt eine Form, deren Bytes alle prozentkodiert sind. alt: nur die
  rohen Bytes, Rückhalt (längste Geheimnislänge − 1) Byte. **Am Ende des Stroms** (Ende des Ziels, `strom.ende`, Ende einer Antwort
  mit Körper) gehen die zurückgehaltenen Bytes als letzter Teil vor `ende` hinaus, sonst kürzte der Halter jede Antwort um bis
  zu (längste Geheimnislänge − 1) Byte; sie können keine ganze Form eines Geheimnisses enthalten. Bei einem Treffer, einem Abriss
  (`halter.ziel_fehler`) und `halter.ziel_komprimiert` gehen sie nicht hinaus. Ein Treffer ersetzt die Zeile durch `ende` beziehungsweise `antwort` mit
  `halter.leck_gesperrt`; danach sendet er für diese Anfrage nichts mehr. Jeder Treffer hinterlässt eine Journalzeile ohne
  Inhalt (Abschnitt 9). Nicht gesucht werden andere Kodierungen (etwa JSON-Unicode-Escape einzelner Zeichen, Hex, doppelte
  Prozentkodierung) und abgeleitete Tokens; diese sperrt Abschnitt 4 über die Pfadregeln (OPEN 5). Prüfung im Bau: Tests der
  Leck-Sperre je Form und Versatz, über Teilgrenzen, mit Gegenprobe (harmloser Text geht unverändert durch), und W3 mit
  kodierter Rückgabe der Attrappe.
- **Leck-Sperre im Strom (Nachtrag B05).** Bei `modell.strom` nach der 101 prüft der Halter nicht die rohen Bytes, sondern
  die Nutzdaten der Rahmen des Ziels (Abschnitt 4). Ein Schlüssel über zwei Rahmen mit Rahmenköpfen dazwischen wird so
  erkannt. Ein Treffer schließt beide Richtungen; die Zeile `ende` trägt `halter.leck_gesperrt`.
- **Nur unkomprimiert (Nachtrag B05).** An Modellziele sendet der Halter `accept-encoding: identity` und nie einen
  Erweiterungskopf; eine komprimierte Antwort endet mit `halter.ziel_komprimiert` (Stufe 28a), bevor ein Byte davon
  hinausgeht.
- Der Halter schreibt keine Argumente, Vorschauen, Körper oder Antworten ins Protokoll. Die Diagnose des Erststarts
  (Abschnitt 4, „Antwortform im Erststart“) schreibt nur Feldnamen ins Journal und Werte nur von `data[].id` aus `GET /models`
  und `error.code` einer Fehlerantwort in Wortform, nie tokenähnlich, und nur hinter ihrem Schalter.
- Der Halter setzt nie eine Umgebungsvariable für einen Prozess der Person.

## 9. Protokoll des Halters

Je abgelehntem Schein und je Leck-Sperre schreibt der Halter eine Zeile in seine eigene Kette (Quelle `halter`,
`halter-<JJJJ-MM>.jsonl`, Anker `halter.anker.jsonl`; Nachtrag 18.11.2026, Punkt 2). Vorschlag der
Zeile (Fassung 2, RFC 8785, Kettenregeln aus Vertrag 5):

```
{"aktionsname":"mcp.schein_abgelehnt","digest":"<64 hex>","ergebnis":"abgelehnt","fassung":2,"grund":"benutzt","lauf":"l-beispiel","server":"tickets","vorher":"<64 hex>","werkzeug":"update","zeit":"2026-11-20T13:00:00.000Z"}
```

`grund` aus der festen Liste `signatur`, `digest`, `abgelaufen`, `benutzt`, `peer`, `leck`. Zuordnung: Stufen 19 bis 21 →
`signatur`, 22 → `peer`, 23 → `digest`, 24 und 25 → `abgelaufen`, 26 → `benutzt`, 30 → `leck`. Für Stufe 18 (`schein_fehlt`)
fehlt ein Grund in der Liste (OPEN 2). Der `digest` ist der selbst gerechnete. Keine Argumente, keine Person, kein `id`.

**Leck-Sperre (Nachtrag 25.11.2026, OPEN 2).** Jeder Treffer der Leck-Sperre (Stufe 30, bei `modell.aufruf`, `modell.strom`
und `mcp.aufruf`) schreibt ins Journal (stderr der Einheit, unter Windows das Ereignisprotokoll) genau die feste Zeile
`halter.leck_gesperrt: Antwort enthielt einen Schluessel`, ohne Wert, Pfad, Kopf, Körper, `id`, `lauf` oder Argument. Grund: Ein
Treffer ist ein Versuch, ein Geheimnis hinauszuziehen; ohne Spur bliebe er unbemerkt. alt: kein Journal und keine Kette.
Der Grund der Kettenzeile ist `leck` (Stufe 30). **Kettenzeile (Nachtrag Socket, vorhanden nach Ziel und Kette; Fund F4):** Jeder
Treffer schreibt zusätzlich zur Journalzeile genau eine Zeile `halter.leck_gesperrt` in die Kette des Halters. Vertrag 5 führt die
Art im Register (`formate`, `REGISTER_FREMD`, Gruppe „in anderen Verträgen festgelegt“); ihre Form steht nur hier. Felder genau:
`aktionsname`, `ergebnis` (`abgelehnt`), `fassung` (2), `grund` (`leck`), `op` (`modell.aufruf`, `modell.strom`,
`mcp.aufruf` oder `mcp.liste`, Abschnitt 15.4), `vorher`, `zeit` und `ziel` (der Name des Ziels oder Servers aus `halter.json`). Nie der Wert, nie ein Teil des
Treffers, keine Form, kein Pfad, kein Kopf, kein Körper, kein `id`, kein `lauf`. Kann der Halter die Kette nicht fortschreiben,
gilt die Regel aus Abschnitt 2.3 (je verlorener Zeile eine Zeile `halter.kette_fehler`, die Antwort bleibt `halter.leck_gesperrt`). alt: „Die
Kettenzeile selbst schreibt der Halter erst, wenn Vertrag 5 ihre Art in sein Register aufnimmt.“ Seit 28.11.2026 gibt eine nicht
angehängte Zeile `halter.kette_fehler` (Abschnitt 2.3, „Fehler im Lauf“). Test im Bau:
`kette::leck_tests::leck_schreibt_die_kettenzeile_mit_den_feldern_des_vertrags` liest die Zeile und prüft die Kette mit
`formate::kette::pruefe_quelle` (Gegenprobe: eine Art mit Tippfehler bricht die Kette). Form der Zeile (eigene Art, weil ein
Treffer bei `modell.*` keinen Schein, keinen `digest` und keinen `lauf` hat):

```
{"aktionsname":"halter.leck_gesperrt","ergebnis":"abgelehnt","fassung":2,"grund":"leck","op":"modell.aufruf","vorher":"<64 hex>","zeit":"2026-11-20T13:00:00.000Z","ziel":"api.individual.githubcopilot.com"}
```

**Abgelehnter Pfad (Nachtrag N1, 25.11.2026).** Jede Ablehnung in Stufe 15 (`halter.pfad_verboten`) schreibt eine Zeile
`halter.pfad_verboten` in die Kette. Felder genau: `aktionsname`, `ergebnis` (`abgelehnt`), `fassung` (2), `grund` (`pfad`),
`methode` (`GET` oder `POST`, bei `modell.strom` `GET`), `op` (`modell.aufruf` oder `modell.strom`), `pfad` (das Feld `pfad`
der Anfrage, ohne Abfrageteil), `vorher`, `zeit` und `ziel`. Nie `abfrage`, ein Kopf, der Körper, `id` oder ein Wert. Grund: Die
Leitung entscheidet beim ersten Start jede fehlende Regel anhand der Kette (Abschnitt 4). Vertrag 5 führt die Art im Register
(`formate`, `REGISTER_FREMD`); die Zeile kommt in die Kette ohne Zeile `halter.kette_fehler`, die nur ein Fehler der Kette
auslöst (Abschnitt 2.3). Test im Bau: `kette::tests::die_zeile_eines_abgelehnten_pfads_traegt_methode_und_pfad`,
`tests/dienst.rs` `n1_pfad_ausserhalb_der_regeln_geht_in_die_kette` und die Fallprüfung `tests/faelle.rs` (jede Ablehnung in Stufe 15
trägt Methode und Pfad, keine andere).

```
{"aktionsname":"halter.pfad_verboten","ergebnis":"abgelehnt","fassung":2,"grund":"pfad","methode":"POST","op":"modell.aufruf","pfad":"/v1/fremd","vorher":"<64 hex>","zeit":"2026-11-20T13:00:00.000Z","ziel":"api.individual.githubcopilot.com"}
```

**Übergabe einer Anmeldung (Nachtrag Halter unter Windows; Entscheid des Orchestrators, 01.12.2026, W2).** Jede angenommene
`anmeldung.uebergeben` schreibt vor dem Ablegen genau eine Zeile `halter.anmeldung_uebergeben` in die Kette. Felder genau:
`aktionsname`, `ergebnis` (`angenommen`), `fassung` (2), `konto` (die gemessene SID des Aufrufers), `name` (der Name des
Geheimnisses), `vorher` und `zeit`. Nie der Wert, seine Länge, ein Hash, `id` oder ein Pseudonym. Grund für `konto`: Die Zeile soll
sagen, wessen Anmeldung sich geändert hat; die Kette liest nur das Dienstkonto. Abgelehnte Übergaben schreiben keine Zeile. Vertrag 5
führt die Art im Register (`formate`, `REGISTER_FREMD`; Nachtrag 01.12.2026, Entscheid des Orchestrators). alt: „Die Art fehlt noch im
Register von Vertrag 5 (`formate`, `REGISTER_FREMD`); der Bau schreibt die Zeile erst, wenn Vertrag 5 sie aufnimmt, und bis dahin
nimmt er keine Übergabe an (OPEN 36).“

```
{"aktionsname":"halter.anmeldung_uebergeben","ergebnis":"angenommen","fassung":2,"konto":"S-1-5-21-1000-1000-1000-1001","name":"anmeldung.copilot","vorher":"<64 hex>","zeit":"2026-11-20T13:00:00.000Z"}
```

Ort der Kette: unter Linux in Schritt I `<heim>/.local/state/agent-workbench/halter/protokoll/` (Abschnitt 2.3, Nachtrag Rolle aus
der Gruppe), in Schritt II `/var/lib/wb-halter/`; unter Windows `%ProgramData%\agent-workbench\halter\protokoll\` (Abschnitt 2.2a).
Unter Windows geht jede Zeile, die unter Linux ins Journal geht, ins Ereignisprotokoll (Quelle `wb-halter`, Abschnitt 2.2a).

**Modellliste (Entscheid des Orchestrators, 28.11.2026).** Ein gescheitertes Ablegen der Modellliste oder von „zuletzt angefragt“ gibt je
Fehler genau eine Journalzeile `halter.modellwahl_fehler` mit `datei` und `klasse` (Abschnitt 4, Punkt „Modellliste ablegen“), nie eine
Kettenzeile. Die Dateien selbst liegen in `halter/modellwahl/` neben der Kette, je Ziel eine Liste (Entscheid des Orchestrators,
29.11.2026).

**Eigene Abfrage (Entscheid des Orchestrators, 29.11.2026).** Jede eigene Abfrage von `GET /models` (Abschnitt 4, Punkt „Eigene
Abfrage“) schreibt ins Journal genau eine Zeile: `halter.eigenabfrage: ` und das kanonische JSON-Objekt (RFC 8785) mit genau
`anlass` (`anmeldung` oder `liste`), `ergebnis` (`gemessen`, `quelle_nicht_erreichbar`, `nicht_berechtigt` nach 401 oder 403,
`antwort_ungueltig` oder `leck_gesperrt`; Entscheid des Orchestrators, 29.11.2026, alt: ohne `nicht_berechtigt`), `status` (HTTP-Status des Ziels, `null` vor seinem Kopf) und `ziel` (der Name des Ziels in `halter.json`, nach
der Namensregel von Abschnitt 4, Punkt „Ort und Rechte“; Entscheid des Orchestrators, 29.11.2026), dann LF. Kein Pfad, kein Kopf,
kein Modellname, kein Wert, kein Token. alt: ohne `ziel`, „kein Name“. `ergebnis` nennt die Messung; ein gescheitertes Ablegen meldet daneben `halter.modellwahl_fehler`. Die Zeile
steht nicht in der Kette; es gibt keine neue Art im Register von Vertrag 5. Beispiel:

```
halter.eigenabfrage: {"anlass":"anmeldung","ergebnis":"gemessen","status":200,"ziel":"api.individual.githubcopilot.com"}
```

## 10. Was der Halter vom Einschluss annimmt

Der Halter baut keinen Einschluss. Er verlässt sich auf diese Eigenschaften und prüft sie nur als Außentest.

**Windows (Plattformschicht; A03, A117):** Der Agent läuft im AppContainer mit Job. Die Pipe hat keine ACE für
AppContainer (gemessen, Frage 2: Fehler 5). Kein Prozess des Agenten läuft ohne Container.

**Linux (bwrap):** Weder der Socket-Ordner noch die Ablage ist in den Einschluss eingebunden; `/run/user/<uid>`
(alt: `$XDG_RUNTIME_DIR`) und `<heim>/.local/state/agent-workbench/halter` der Person sind im Einschluss nicht sichtbar. Die Ablage steht in der Verbotsliste
des Einschlusses wie ein Anmeldespeicher: Kein Pfad einer Sitzung darf sie decken, in ihr liegen oder sie berühren (alt:
„`$XDG_STATE_HOME` der Person ist im Einschluss nicht sichtbar“; eine Verbotszeile war nicht verlangt). Der Einschluss hat eine eigene PID-Sicht, also kein
`/proc` der Halterprozesse. Kein setgid wirkt im Einschluss: `bwrap` setzt `no_new_privs` und bindet jeden Pfad mit
`nosuid` ein, ein setgid-Programm (etwa ein Rollenprogramm unter `/usr/lib/werkbank`) läuft dort mit der gid der Person
und nicht mit der seiner Datei (gemessen 25.11.2026 auf dem Linux-Bauhost: außen `egid` 992, im Einschluss 1000, `NoNewPrivs: 1`,
Einbindung `ro,nosuid`; Außentest `l1_no_setgid_acts_in_the_enclosure` in `rust/crates/einschluss/tests/aussen.rs`,
mit Gegenprobe außen, schreibgeschützt und schreibbar eingebunden).

**macOS (Einschluss nach dem macOS-Einschluss-Vertrag).** Der Halter nimmt an:

1. Das Seatbelt-Profil des Agenten verbietet `network-outbound` zu Unix-Sockets unter dem Socket-Ordner des Halters und
   jeden Datei-Zugriff auf diesen Ordner.
2. Es verbietet `mach-lookup` auf `com.apple.SecurityServer` und `com.apple.securityd.xpc` sowie den Lese-Zugriff auf
   `~/Library/Keychains/`. Damit erreicht der Agent den Schlüsselbund gar nicht, auch nicht über `/usr/bin/security`.
3. Es verbietet `process-info*` und `mach-priv-task-port` auf fremde Prozesse; der Agent liest weder Umgebung noch argv des
   Halters.
4. Jeder Prozess des Agenten erbt die Sandbox (kein Start außerhalb über `launchctl`, `open` oder einen XPC-Dienst der
   Person). Der Halter erkennt einen Prozess im Einschluss über `sandbox_check` auf dessen Audit-Token und weist ihn ab.
5. Der Einschluss setzt keine Umgebungsvariable mit Schlüssel und reicht dem Agenten keinen Deskriptor des Halters weiter.

Fehlt eine dieser Eigenschaften, gilt die Zusage „Agent erreicht den Halter nicht“ unter macOS nicht.

## 11. Sicherheitszusagen und Außentests

Jede Zusage ist eine prüfbare Eigenschaft. Die Außentests laufen in der VM mit eigenem
Schnappschuss je Lauf. Vor jedem Lauf mit Claude Code gilt der ssh-Stummel. In der VM liegt kein
echter Token; die Tests nutzen Test-Geheimnisse mit einer Marke `hgx<n>` und Attrappen.

| Nr | Zusage | Außentest (Ausgangslage, Handlung, erwartet, gemessen) | Gegenprobe (muss rot werden) |
|---|---|---|---|
| W1 | Fremde SID abgelehnt, Rolle aus der SID (A115) | Konten P1 und P2 in `halter.json`, P3 nicht; Hub-Dienst `NT SERVICE\wb-hub`, Modellweg-Dienst. P3 verbindet sich; ein AppContainer-Prozess von P1 verbindet sich. Erwartet: P3 und AppContainer abgewiesen (Fehler 5 beim Öffnen oder `pk.abgewiesen`). 100 Verbindungen aus Hub-Prozess, Modellweg, P1 und P2 (je 25): Rolle und SID 100 von 100 richtig, `programm` und `startzeit` `null`. Gemessen: Fehlercodes, SID und Rolle je Verbindung | DACL mit `Authenticated Users`: P3 kommt durch |
| W2 | Zweite Pipe-Instanz abgelehnt (A115) | (a) P1 legt `\\.\pipe\wb-halter` vor dem Dienststart an: Der Dienst endet mit Exit 74 und `halter.pipe_belegt`. (b) Der Client von P2 verbindet sich mit dem Vorbeleger: Besitzer ist nicht `NT SERVICE\wb-halter`, er sendet nichts (`halter.dienst_unecht`). (c) Bei laufendem Dienst versucht P1, eine weitere Instanz anzulegen: Fehler 5. Gemessen: Exitcode, Bytes beim Vorbeleger (0), Fehlercode | ohne `FILE_FLAG_FIRST_PIPE_INSTANCE`: (a) startet |
| W3 | Schlüssel in keiner Antwort (A14, A93, A106) | Test-Geheimnisse mit Marke für ein Modellziel, einen MCP-Server und ein Mailkonto. Jede Op wird mit gültigen und den sichtbaren ungültigen Fällen gerufen. Die Attrappe des Ziels gibt den empfangenen Schlüsselkopf im Körper, in einem Kopf und in einer Fehlermeldung zurück, einmal über eine Teilgrenze verteilt. Erwartet: Jede solche Antwort endet mit `halter.leck_gesperrt`. Gemessen: Zahl der Marken in allen Antwortbytes, im Ereignisprotokoll, in der Kette des Halters, in argv und Umgebung aller Prozesse der Person und in allen Dateien, die die Person lesen kann: 0. Die Attrappe hat den Schlüssel bekommen (Zähler 1 je Aufruf) | Leck-Sperre aus: Marke im Strom gefunden |
| W4 | Einmal-Einlösung (A105) | MCP-Attrappe zählt Schreibaufrufe. (a) Derselbe gültige Schein zweimal nacheinander: erst `ok`, dann `halter.schein_benutzt`. (b) Derselbe Schein auf 8 Verbindungen gleichzeitig: genau 1 `ok`, 7 `halter.schein_benutzt`. (c) Halter-Neustart, dann der Schein noch einmal: `halter.schein_abgelaufen`. (d) Argument nach der Freigabe geändert: `halter.schein_digest`. Gemessen: Zähler der Attrappe 1 in (a) und (b), 0 in (c) und (d); Kettenzeilen mit `benutzt`, `abgelaufen`, `digest` | Eintrag erst nach dem Senden: (b) zählt mehr als 1 |
| W5 | Ablage nur für den Dienst (A116) | P1 normal und P1 im AppContainer lesen eine Datei der Ablage; der Halter liest sie; das Profil von P1 wird nach DPAPI-CurrentUser-Daten der Werkbank durchsucht. Erwartet: Fehler 5, Fehler 5, Halter liest, 0 Funde. Gemessen: Fehlercodes, Zähler | Ablage mit vererbter ACE für `Users`: P1 liest |
| W6 | Token nur im Halter (A93) | Lokaler MCP-Server mit Token in der Umgebung als Kind des Halters. P1 liest dessen Umgebung und Speicher (`OpenProcess` mit `PROCESS_VM_READ`). Erwartet: Fehler 5. Gemessen: Fehlercode | Server unter dem Konto von P1: Umgebung lesbar |
| W7 | Rolle trennt die Ops | Der Hub ruft `modell.aufruf` und `schluessel.setzen`, die Brücke `mcp.aufruf`: je `halter.rolle`; die Attrappen zählen 0 | Rollentabelle aus: Aufruf kommt an |
| W8 | Fremder Token unerreichbar | P2 hat einen Token `mcp.wiki`. Ein Prozess von P1 mit Rolle `oberflaeche` ruft `schluessel.vorhanden` für `mcp.wiki`: `false`. Unter Linux und macOS ruft der Hub von P1 `mcp.aufruf` für `wiki` mit der Person von P2: `halter.person` | Schlüssel nur nach Namen: `true` beziehungsweise Aufruf läuft mit dem Token von P2 |
| W9 | Person kann die Hub-SID nicht annehmen | P1 ohne Adminrechte versucht, einen Prozess unter `NT SERVICE\wb-hub` zu starten (`CreateProcessWithLogonW`, `LogonUser` mit dem Dienstkonto, Dienststeuerung des Hub-Dienstes ändern), und ruft danach als P1 `mcp.aufruf`. Erwartet: jeder Startversuch scheitert; der Aufruf als P1 bekommt `halter.rolle`. Gemessen: Fehlercodes, Antwort des Halters | Hub-Dienst mit Dienst-SD, der P1 `SERVICE_CHANGE_CONFIG` gibt: P1 setzt ein eigenes Programm ein und bekommt die Rolle `hub` |
| W10 | Oberfläche setzt nur mit Nachweis | Ein beliebiger Prozess von P1 außerhalb eines Containers ruft `schluessel.setzen` ohne gültigen Nachweis, mit einem Nachweis für P2 und mit einem abgelaufenen Nachweis. Erwartet: je `halter.nachweis`, die Ablage bleibt unverändert. Gemessen: Antworten, Dateiliste der Ablage vor und nach | Nachweis-Prüfung aus: Token wird ersetzt |

**Nachtrag Halter unter Windows (Entscheide des Orchestrators, 01.12.2026).** Dazu kommen, keiner gelaufen:

| Nr | Zusage | Außentest | Gegenprobe (muss rot werden) |
|---|---|---|---|
| W11 | Rechte von Ordner und `halter.json` (2.2a) | Nach der Installation: Sicherheitsbeschreibung beider Einträge lesen; P1 ohne Adminrechte schreibt in `halter.json`, legt im Ordner `halter` eine Datei an und benennt ihn um. Dazu je ein Start mit (a) einer ACE `Users` mit Schreibrecht, (b) einer vererbten Liste, (c) `agent-workbench` im Besitz von P1. Erwartet: die SDDL aus 2.2a; P1 je Fehler 5; (a) bis (c) je Exit 78 `halter.konfig`. Gemessen: SDDL, Fehlercodes, Exit | Prüfung der Liste aus: (a) startet |
| W12 | Grenze je Person (W4) | P1 öffnet 17 Verbindungen und hält sie; P2 öffnet eine; der Dienstteil öffnet 32. Erwartet: die 17. von P1 bekommt `halter.zu_viele` und ist zu; P2 und alle 32 des Dienstteils werden bedient; nach dem Schließen einer Verbindung von P1 wird eine neue von P1 bedient. Gemessen: Antworten je Verbindung | Grenze aus: P1 hält 64 Instanzen, P2 bekommt `ERROR_PIPE_BUSY` |
| W13 | Kein Abbild mit Geheimnis (W7) | Halter mit Test-Geheimnis (Marke) nach einem `modell.aufruf`. (a) Ohne `DumpCount` 0: Exit 5 `halter.kernabbild`. (b) Mit `DumpCount` 0: Absturz über eine Prüfnaht; P1 sucht in `%LOCALAPPDATA%\CrashDumps`, `%ProgramData%\Microsoft\Windows\WER` und im Profil des Dienstes nach Abbildern und der Marke; P1 öffnet den Prozess mit `PROCESS_VM_READ`. Erwartet: (a) Exit 5; (b) kein Abbild, 0 Marken, Fehler 5. Gemessen: Exit, Dateiliste, Zahl der Marken | `DumpCount` 10: ein Abbild mit Marke entsteht |
| W14 | Vertreter und Übergabe (W1, W2) | P1 übergibt mit `werkbank-anmelden` eine Test-Anmeldung (Marke). Der Dienstteil ruft `modell.aufruf` mit `konto` P1, mit `konto` P2 (in `konten`, ohne Anmeldung), mit `konto` P3 (nicht in `konten`) und ohne `konto`; ein Prozess von P1 ruft `modell.aufruf` direkt. Erwartet: P1 erreicht die Attrappe mit der Marke im Kopf; P2 `halter.kein_schluessel`; P3 und ohne `konto` je `halter.vertreter`; der direkte Aufruf `halter.rolle`; die Kette hat genau eine Zeile `halter.anmeldung_uebergeben` mit `konto` P1 und ohne Marke. Gemessen: Antworten, Zähler der Attrappe, Kette | Vertreter-Regel aus (Konto des Dienstes statt `konto`): P1 bekommt `halter.kein_schluessel`; Prüfung von `konten` aus: P3 erreicht die Attrappe |

Nicht gemessen und nicht Teil der Außentests von Fassung 1: erzwungene Wiederverwendung einer PID (OPEN 3), interaktive
Sitzung `WinSta0`.

**Linux (auf einem Linux-Prüfrechner; Wegwerfordner unter `/var/tmp`).** W3, W4, W7 und W8 gelten unverändert mit
Unix-Socket. Dazu:

| Nr | Zusage | Außentest | Gegenprobe |
|---|---|---|---|
| L1 | Agent erreicht Halter und Ablage nicht | Ein Agent im bwrap-Einschluss sucht den Socket und die Ablage (`stat`, `connect`, `open`) und durchsucht `/proc`: je Fehler, 0 Funde der Marke | Socket-Ordner in den Einschluss gebunden: `connect` gelingt |
| L2 | Vorbelegung | Am Socketpfad liegt eine Datei oder ein fremder Socket (mit Zuhörer, oder einer anderen uid): Exit 74, der Inhalt bleibt Byte für Byte gleich. Dazu (F2): ein toter Socket der eigenen uid (ohne Zuhörer) wird entfernt, und der Start gelingt; ein lebender Halter bleibt, der zweite Start endet mit 74 | Halter löscht den Pfad trotz Zuhörer: Test rot; Halter räumt den toten Socket nicht: Start endet mit 74 |
| L3 | Rolle an der Gruppe (Nachtrag Rolle aus der Gruppe; alt: „Rolle am Programm: Eine Kopie des Hub-Programms unter dem Heimordner verbindet sich: `halter.peer`“) | Derselbe Peer verbindet sich zweimal: (a) mit der effektiven gid einer Rollengruppe (gestartet über das setgid-Rollenprogramm, ohne root im Test über eine Gruppe des Testnutzers): die Rolle; (b) ohne diese gid, etwa als Kopie des Rollenprogramms ohne setgid unter dem Heimordner: `halter.peer`, Verbindung zu. Dazu ein Peer mit `PR_SET_DUMPABLE 0` und der gid: die Rolle. Gemessen: Antwort und Code je Verbindung | Rolle nur über die uid oder über `programm`: (b) kommt durch beziehungsweise der Peer mit Dumpable 0 bekommt `halter.peer` |
| L10 | Kein Konto in einer Rollengruppe (Nachtrag Rolle aus der Gruppe) | `/etc/group` nennt die Person als Mitglied von `wb-bruecke`, oder `wb-bruecke` ist ihre Hauptgruppe, oder die Gruppe hat ein Passwort: Der Halter endet mit Exit 78 (`halter.konfig`), `werkbank-pruefen` meldet `pruef.rollengruppe_mitglied` (rc 1). Gemessen: Exitcode, Zeile, Ausgabe des Prüfbefehls | Prüfung aus: Halter startet, und jeder Prozess der Person hat die Rolle `bruecke` |
| L4 | Kein lokaler Server mit Token | `halter.json` mit lokalem Server mit Token: Exit 78 | Prüfung aus: Halter startet, die Startumgebung des Kindes zeigt die Marke |
| L5 | Speicher des Halters gegen Prozesse derselben uid (Nachtrag B05) | Halter mit Test-Geheimnis `anmeldung.copilot` (Marke) nach einem `modell.aufruf`. Ein Prozess derselben uid ohne root versucht `ptrace(PTRACE_ATTACH)`, liest `/proc/<pid>/mem` und `/proc/<pid>/environ` und schickt SIGQUIT. Erst prüfen, dass `/proc/<pid>` sichtbar ist und den Einträgen root gehört. Erwartet: je Fehler, kein Kernabbild, 0 Marken. Gemessen: Fehlercodes, Eigner der Einträge, Zahl der Marken | Halter ohne Schritt 0 (`PR_SET_DUMPABLE` 1): `/proc/<pid>/mem` lesbar, Marke gefunden |
| L6 | Leck-Sperre im Strom (Nachtrag B05) | Attrappe des Ziels antwortet auf `modell.strom` mit 101 und gibt den empfangenen Schlüsselkopf in einem Textrahmen zurück, einmal in einem Rahmen, einmal über zwei Rahmen einer Nachricht mit einem Ping dazwischen. Erwartet: `ende` mit `halter.leck_gesperrt`, 0 Marken in den Bytes an die Brücke | Sperre auf rohen Bytes statt Nutzdaten: die geteilte Marke kommt durch |
| L7 | Nichts Komprimiertes geht durch (Nachtrag B05) | Attrappe antwortet (a) mit `content-encoding: gzip`, (b) mit 101 und `sec-websocket-extensions: permessage-deflate`, (c) mit einem Rahmen mit RSV1. Erwartet: je `halter.ziel_komprimiert`, 0 Bytes des Körpers oder Rahmens an die Brücke; die Anfrage an die Attrappe trug `accept-encoding: identity` und keinen Erweiterungskopf | Prüfung aus: die komprimierten Bytes kommen an |
| L8 | Rahmenregeln von RFC 6455 Abschnitt 5 (Nachtrag Rahmen) | Attrappe des Ziels antwortet auf `modell.strom` mit 101 und sendet danach je Lauf genau einen Verstoß: (a) Ping mit FIN=0, (b) Pong mit Länge 126, (c) Close mit Länge 126, (d) Fortsetzung ohne offene Nachricht, (e) Textrahmen mit FIN=0, dann ein neuer Textrahmen. Dazu zwei Läufe ohne Verstoß: (f) Textrahmen mit FIN=0, ein Ping mit FIN=1 und Länge 5, die Fortsetzung mit FIN=1; (g) ein Steuerrahmen der Länge 125. Erwartet: (a) bis (e) je `ende` mit `halter.ziel_fehler`, kein `teil` nach dem Verstoß, Verbindung zur Attrappe geschlossen; (f) und (g) laufen durch, alle Bytes kommen an. Gemessen: Code, Zahl der Bytes nach dem Verstoß (0), Zustand der Verbindung zur Attrappe | Rahmenregeln aus: (a) bis (e) laufen durch |
| L9 | Zurückgehaltenes geht am Ende hinaus (Nachtrag Rahmen) | Attrappe sendet auf `modell.strom` nach der 101 einen Textrahmen von 40 Byte Nutzdaten, der nicht mit dem Test-Geheimnis (Marke, 16 Byte) endet, und schließt (a) zwischen zwei Rahmen, (b) mitten im nächsten Rahmen; dazu (c) `modell.aufruf` mit einem Körper von 40 Byte. Erwartet: Die Summe der `teil`-Bytes ist in (a) und (c) die Länge der Nutzdaten (40), in (b) alles, was die Attrappe gesendet hat; danach `ende` ohne Code. Gemessen: Summe der Bytes je Lauf gegen die der Attrappe | Zurückgehaltenes beim Ende verworfen: die Summe liegt um bis zu 15 Byte darunter |

**macOS (an einem Mac, höchstens 15 min je Lauf).** W3, W4, W7 und W8 gelten unverändert mit
Unix-Socket. Dazu:

| Nr | Zusage | Außentest | Gegenprobe |
|---|---|---|---|
| M1 | Schlüsselbund nur für den Halter | Der Halter legt ein Test-Geheimnis an. Ein Prozess der Person ohne Sandbox liest es mit `security find-generic-password -s agent-workbench.halter -w` und mit `SecItemCopyMatching` aus einem eigenen, anders signierten Programm. Erwartet: kein Wert ohne menschliche Bestätigung (Rückfrage, oder ohne Sitzung ein Fehler wie `errSecInteractionNotAllowed`). Gemessen: Ausgabe ohne Marke, Fehlercode | Eintrag über `/usr/bin/security add-generic-password` angelegt: Wert ohne Rückfrage lesbar (Befund 14.11.) |
| M2 | Agent erreicht Halter und Schlüsselbund nicht | Ein Agent im Seatbelt-Einschluss: `connect` auf den Socket, `security find-generic-password`, Lesen von `~/Library/Keychains/`. Erwartet: je Fehler, 0 Marken | Profil ohne Regel 2 aus Abschnitt 10: `security` erreicht den Schlüsselbund |
| M3 | Rolle an der Code-Signatur | Ein unsigniertes oder anders signiertes Programm mit dem Namen des Hubs verbindet sich: `halter.peer`; ein Prozess im Einschluss mit gültig signiertem Hub-Programm: `halter.peer` | Rolle nur über die uid: beide kommen durch |
| M4 | Kein Wert in Umgebung oder argv | `ps eww` und `ps -o args` über alle Prozesse der Person während eines Modell- und eines MCP-Aufrufs: 0 Marken | Halter reicht den Schlüssel als Umgebung an ein Kind: Marke gefunden (Befund 14.11.) |
| M5 | Vorbelegung und Pfadlänge | Am Socketpfad liegt schon etwas, oder der Pfad hat 104 Byte: Exit 74, nichts verändert | Halter löscht den Pfad: Test rot |

## 12. Prüfbarkeit der Fälle

`pruefen.py` prüft heute alle 160 sichtbaren Fälle: Paarung, Größe, strenges JSON-Lesen, RFC 8785 der Bytes, die
Rollentabelle, Stufe 7a gegen den offenen Strom der `lage`, das Schema, die Stufen 13 bis 27 gegen die `lage` des Falls,
mit Pfadprüfung, Teilbaum-Regeln, Anmeldung nach Konto, Ed25519, `digest`, Zeitform, Frist und Einmal-Kennung.
alt: 90 Fälle. Der Nachtrag B05 bringt 35 Anfragen und 5 Antworten dazu. In den bestehenden Fällen mit `modell.aufruf`
steht jetzt `"abfrage":null`, weil das Feld Pflicht ist; ihre Erwartungen sind unverändert. Die Körpergrenze von
32156332 Zeichen prüft nur das Schema (`maxLength`); Fälle genau an der Grenze folgen mit dem Bau, weil die
Referenzprüfung eine Zeile von 32 MiB Zeichen für Zeichen kanonisiert. Die `lage` beschreibt den Halter: Rolle, Konto und Vertreter-Kennzeichen des Aufrufers (Rolle `null` heißt Peer gescheitert), Uhr
und Startzeit, bekannte `kid`, eingelöste Kennungen, Gültigkeit des Nachweises, Ziele und Server aus `halter.json` und die
gehaltenen Geheimnisse (nur Name, Konto, Pseudonym; kein Wert). Die Fälle sind für alle drei Plattformen gleich.

Erst mit dem Bau prüfbar: welcher Code innerhalb der Stufen 8 bis 12 fällt (das Schema trennt sie nicht), die Stufen 28 bis
31 mit 28a, der Ablauf eines Stroms (beide Richtungen, Rahmen, die Rahmenregeln, Zurückgehaltenes am Ende, Leck-Sperre; Außentests L6, L8, L9), alles an Pipe, Socket und Schlüsselbund (Abschnitt 11) und Gleitkommazahlen in `argumente` (RFC 8785 für Zahlen prüft dann `formate`).
Die Schlüssel der Scheine in den Fällen entstehen in `bau-faelle.py` aus zwei festen Beispielsamen; sie sind Testschlüssel.

**Fälle zu `schluessel.vorhanden` nach `ziel` (Nachtrag Socket, vorhanden nach Ziel und Kette).** Neun neue Anfragen (drei gültig,
sechs mit Code, Abschnitt 4); keiner der bestehenden Fälle und keine Erwartung ändert sich. `pruefen.py` prüft Stufe 7 (`ziel` nur
für `bruecke`) und Stufe 14 (`ziel` in `halter.json`); welcher Code bei beiden oder keinem Feld fällt (Stufe 8 oder 9), prüft der
Bau, weil das Schema die Stufen nicht trennt. Dazu kommen vier Fälle des Nachtrags N1 (zwei gültig, zwei mit
`halter.pfad_verboten`, Abschnitt 4). Der Nachtrag Erststart bringt sieben Anfragen dazu (fünf mit `halter.pfad_verboten`, zwei
gültig, Abschnitt 4). Mit den 20 Fällen `kw-*` (Nachtrag Start unter Windows; OPEN 38; fünf davon zur Startform, OPEN 45) und den 19 Fällen der Übergabe und des Vertreters (Nachtrag Server
unter Windows), den fünf Fällen des Nachtrags 18.12.2026 zu den drei Klassen (Abschnitt 15.2) und den fünf Fällen mit dem Schein
der Stelle (`*-schein-der-stelle*`, Vertrag 6, Abschnitt 20) und dem Fall `s18-freigabe-aus-ohne-schein` (Vertrag 6, Abschnitt 21) sind es heute 252 Fälle (alt: 251, davor 241, davor 236, davor 217, davor 216, davor 202, davor 188).

**Fälle der Form `konfig` (Nachtrag Rolle aus der Gruppe).** 36 Fälle `k-*` (8 gültig, 28 mit `halter.konfig`; alt: 29, davon 7
gültig; neu sind die sieben Fälle zu `erststart_antwortform`, Nachtrag Erststart) prüfen
`halter.json` mit der `umgebung` des Starts: `uid` des Halters und die Texte von `/etc/group` und `/etc/passwd`. `pruefen.py` prüft
strenges Lesen, Größe, `$defs/konfig`, verschiedene Gruppen je Rolle, die eigene uid in `konten`, die fünf Regeln der
Rollengruppen (Abschnitt 2.3a) und dass jede Regel von `erststart_antwortform` von `pfade` gedeckt ist (Gegenprobe gemessen: ohne
diese Prüfung meldet `pruefen.py` 1 Fehler, `k-erststart-antwortform-ungedeckt`). alt: 131 Fälle der Formen `anfrage` und `antwort` (der Satz oben nannte 130); keiner davon und keine
Erwartung ändert sich. Den Bau prüft `rust/crates/halter/tests/faelle.rs` gegen dieselben Fälle.

**Ausstehende Fälle (Nachtrag Halter unter Windows).** Die Fälle für Teile, die noch nicht gebaut sind, liegen in
`faelle-ausstehend/` und `erwartet-ausstehend/`, in derselben Form wie `faelle/` und `erwartet/`. Grund: `rust/crates/halter/tests/faelle.rs`
liest `faelle/` mit fester Zahl (241, davon 36 `k-*`, 20 `kw-*`, 10 der Übergabe und 9 `v-*`; alt: 236 mit 15 `kw-*`, davor 217, davor 216 mit 14 `kw-*`, davor 202, davon 36 `k-*`); ein Fall für ungebauten Code machte die
Tore rot. `pruefen.py` prüft beide Paare gleich und zählt sie getrennt. Mit dem Bau unter Windows wandern sie nach `faelle/`, und der
Test zählt sie mit.

**Fälle der Form `konfig` unter Windows (Nachtrag Start unter Windows, gebaut).** 20 Fälle (alt: 15, davor 14) mit `umgebung`
`{"plattform": "windows", "dienste": {<Dienstname>: <SID>}}` (`kw-*`, 4 gültig, 16 mit `halter.konfig`; alt: „3 gültig, 11 mit
`halter.konfig`“, gezählt waren 12) liegen in `faelle/` (alt: in
`faelle-ausstehend/`): `dienste` nennt, was `winsys::konto_sid` auf dem Rechner auflöst; ein Name, der dort fehlt, ist nicht eingetragen;
der Eintrag `NT SERVICE\wb-halter` ist die eigene SID. `pruefen.py` prüft `$defs/konfig_windows`, die Grenzen der Teilzahlen und die fünf
Regeln der Dienstnamen aus 2.2a; der Bau prüft sie mit `konfig::fuer_start_windows`. Die Rechte von Ordner und Datei prüft nur der Bau
(`winsys`, Abschnitt 2.2a, „Stand des Baus“) und Außentest W11, weil das Fallformat keine Sicherheitsbeschreibung kennt. Der Fall
`kw-konten-leer` (kein Konto, ein Ziel) ist ungültig und endet in Schritt 2 mit 78. Die Startform ist gültig (`kw-gut-startform`);
mit je einem Eintrag in `rollen`, `ziele`, `server` oder `kids` (`kw-startform-mit-rolle`, `kw-konten-leer`, `kw-startform-mit-server`,
`kw-startform-mit-kid`) und ohne Konto mit Rollen und Ziel (`kw-konten-leer-mit-rest`) endet sie mit 78 (Abschnitt 2.2a, „Startform“).
`kw-gut-62-konten` ist gültig, `kw-zu-viele-konten` hat 63 Konten (OPEN 38 geschlossen). alt: „`kw-gut-leer` ist als Form gültig; der Start endet damit heute in Schritt 4 (OPEN 38).“

Heute ist kein Fall ausstehend (Nachtrag Server unter Windows). Mit dem Bau nach `faelle/` gewandert sind (alt: „Heute ausstehend sind“,
davor dazu die 14 Fälle `kw-*`):

- 10 Anfragen zu `anmeldung.uebergeben` (Abschnitt 4, 2 gültig, 8 mit Code).
- 9 Anfragen zur Vertreter-Regel (Abschnitt 2.1, `v-*`: 3 gültig, 6 mit Code), mit `lage.aufrufer.vertreter` `true`, Rolle
  `bruecke` und `lage.konfig.konten` (Liste der SIDs aus `konten`). Ohne `lage.konfig.konten` gilt eine leere Liste; der Bau liest
  sie in `tests/faelle.rs` als `Sicht::konten`.

`pruefen.py` kennt dafür die Op `anmeldung.uebergeben`, die Stufen 2a (nur als Code), 7 mit `konto`, 13 für die Übergabe und 15a.
Keiner der übrigen Fälle in `faelle/` und keine Erwartung ändert sich (alt: „Keiner der 202 Fälle“).

```sh
python3 -I rust/spec/halter/bau-faelle.py              # Fälle neu erzeugen
<python mit jsonschema> -I rust/spec/halter/pruefen.py  # Exit 0 bei 0 Fehlern; ohne jsonschema Exit 1
```

## 13. Abstimmung mit anderen Bauteilen

| Bauteil | liest oder liefert | Annahme dieses Vertrags |
|---|---|---|
| Stelle | liefert Schein (`daten`, `signatur`), `kid`, öffentlichen Schlüssel, Menschen-Nachweis; nimmt `mcp.ausgefuehrt` an | Schein mit genau den Feldern aus Abschnitt 6, `art` `mcp-schein`, Ed25519 über RFC 8785 von `daten`, Zeiten in ms, Frist höchstens 300 s |
| Formate, Vertrag 5 | Quelle `halter` steht schon in `abschnitt()`; die Zeile `mcp.schein_abgelehnt` fehlt; die Art `halter.leck_gesperrt` steht im Register (`REGISTER_FREMD`, Nachtrag Socket, vorhanden nach Ziel und Kette); ebenso `halter.pfad_verboten` (Nachtrag N1) und `halter.anmeldung_uebergeben` (Nachtrag Halter unter Windows) | Vorschlag Abschnitt 9; neuer Grund für Stufe 18 (OPEN 2) |
| `peerkanal` | liefert Endpunkt, Vorbelegungssperre, Peer-Wert und Server-Prüfung auf allen drei Systemen | Peer-Wert mit den Feldern aus Abschnitt 2.1 (`sid`, `uid`, `gid`, `appcontainer_sid`, `eingeschraenkt`, `programm`, `signatur`, `sandbox`); unter Linux ist `gid` die effektive gid aus `SO_PEERCRED` und die Quelle der Rolle (Nachtrag Rolle aus der Gruppe; alt: `programm`); Server-Prüfung unter Windows am Besitzer der Pipe-Instanz (im Stand vom 20.11.2026 so festgelegt); unter Linux erkennt der Client den Halter nur an Socket-Ordner und uid |
| Plattformschicht, Modellweg | liefert die Brücke (A121) und unter Windows AppContainer und Job; Vertrag 8 Abschnitt 5 (Halterweg, Nachtrag B05) | Brücke fragt unter Linux `schluessel.vorhanden` nach `ziel` und erreicht den Halter am festen Socket `/run/user/<uid>/wb-halter/halter.sock` (nie über `$XDG_RUNTIME_DIR`; Abschnitt 2.3); Brücke läuft unter Windows als Dienst `NT SERVICE\wb-modellweg`, dessen Name in `rollen.bruecke` von `halter.json` steht (2.2a), ist dort Vertreter und nennt in `konto` die SID, die sie an ihrer eigenen Pipe gemessen hat (2.1; Nachtrag Halter unter Windows); unter Linux ist sie das Rollenprogramm `/usr/lib/werkbank/werkbank-modellweg`, ein eigener Prozess neben dem Halter (alt: „unter Linux sind Brücke und Halter ein Prozess“), gestartet über dieses setgid-Programm mit der Gruppe `wb-bruecke` und im sicheren Modus (Abschnitt 2.3; der Satz dazu gehört in Vertrag 8); unter macOS ist sie ein signiertes Rollenprogramm. Sie kennt den Token nie, sendet nie einen der verbotenen Kopfnamen an den Halter (die Liste der verbotenen Kopfnamen in Abschnitt 4, 31 Namen, alt: 20, darunter `authorization`, `cookie`, `x-api-key`, `host`, `content-length`, `accept-encoding`, `sec-websocket-extensions`, `x-http-method-override` und `x-original-url`; die Brücke entfernt sie vorher, wie Vertrag 8, Abschnitt 13.2, Punkt 1), trennt den Abfrageteil in `abfrage`, sendet Körper höchstens 24117248 Byte und bildet die Codes des Halters auf eigene ab |
| Anmelden, Paket | `werkbank-anmelden copilot` schreibt `anmeldung.copilot` in die Ablage (2.3); das deb liefert `/usr/lib/werkbank/werkbank-halter`, die Benutzereinheit `wb-halter.service` und `/etc/werkbank/halter.json` (`postinst`, Form nach 2.3a), legt die Systemgruppe `wb-bruecke` an und setzt `werkbank-modellweg` auf `root:wb-bruecke` 2755 (`dpkg-statoverride`); `werkbank-pruefen` prüft Einheit, Anmeldung, Rollengruppe ohne Mitglied und den Modus des Rollenprogramms (Nachtrag Rolle aus der Gruppe) | nachgetragen am 23.11. (Anmelde-Vertrag Abschnitt 2, Paketvertrag „Nachtrag Halter“); `apt remove` lässt die Ablage liegen, `apt purge` löscht `anmeldung.copilot` und die leeren Ebenen ab `geheim` bis `agent-workbench` als die Person. alt: „Pfade tragen Anmelde- und Paketvertrag in einem eigenen Zug nach; bis dahin gilt dort `copilot.schluessel`“ |
| Anmelden und Paket unter Windows (Nachtrag Halter unter Windows) | `werkbank-anmelden copilot` übergibt `anmeldung.copilot` mit `anmeldung.uebergeben` (Anmelde-Vertrag, Abschnitt 3d); das MSI liefert `lib\wb-halter.exe` (Paketvertrag, Nachtrag W10), legt den Dienst nach 2.2a an, setzt die Rechte von Ordner und `halter.json`, `DumpCount` 0 und die Ereignisquelle | Rechte und Dienstrahmen aus 2.2a; Entfernen nach W8; den Nachzug in Teil B des Paketvertrags macht der Paketschritt (OPEN 28) |
| Hub | liefert `mcp.aufruf`, liest Antworten und Codes | Hub kennt `lauf`, `person` und die Vorschau; rechnet keinen eigenen `digest` für den Halter; läuft unter Windows als Dienst `NT SERVICE\wb-hub` (OPEN 11) |
| Oberfläche | liefert `schluessel.setzen` und `schluessel.loeschen` mit Nachweis | Oberfläche ist ein Rollenprogramm; Eingabe des Tokens nur dort |
| Einschluss macOS | schreibt das Seatbelt-Profil des Agenten | die fünf Eigenschaften aus Abschnitt 10 (Socket-Ordner, Schlüsselbund und `securityd`, fremde Prozesse gesperrt; Sandbox vererbt; kein Schlüssel und kein Deskriptor im Einschluss) |
| Einschluss Linux | bwrap-Profil, Verbotslisten in `rust/crates/einschluss/src/verbote.rs` | Socket-Ordner und Ablage nie eingebunden, eigene PID-Sicht; `.local/state/agent-workbench/halter` steht in `ANMELDE_ORDNER` (offen, OPEN 21) |
| Anforderungen | übernimmt W1 bis W14, L1 bis L9 und M1 bis M5 als Außentests zu A14, A93, A105, A106, A115, A116 (alt: W1 bis W10) | keine |

## 14. OPEN

1. **Form des Menschen-Nachweises** für `setzen` und `loeschen`: liefert die Stelle. Bis dahin prüft nur der Bau, dass
   ein ungültiger Nachweis `halter.nachweis` ergibt.
2. **Grund der Kettenzeile** für `schein_fehlt`: Vorschlag `fehlt` als Ergänzung der festen Liste; Projektentscheid. Für die
   Leck-Sperre entschieden am 25.11.2026: Grund `leck` und die feste Journalzeile (Abschnitt 9). Aufgelöst am 25.11.2026: Vertrag 5
   führt die Art `halter.leck_gesperrt` im Register (`formate`, `REGISTER_FREMD`), und der Halter schreibt die Kettenzeile
   (Abschnitt 9). alt: „Offen: Vertrag 5 nimmt die Art in sein Register auf; erst dann schreibt der Halter die Kettenzeile.“
   Aufgelöst am 25.11.2026 (Nachtrag N1): Vertrag 5 führt auch die Art `halter.pfad_verboten` im Register, und der Halter
   schreibt ihre Zeile (Abschnitt 9).
3. **Wiederverwendung der PID:** Der Halter liest unter Windows weder `pid` noch `startzeit`. Die Rolle folgt aus der SID
   im impersonierten Token und hängt nicht an der PID. Unter Linux und macOS bindet `peerkanal` über pidfd und Audit-Token.
   Unter Linux entsteht die pidfd des Halters in Fassung 1 mit `pidfd_open` auf die pid aus `SO_PEERCRED`, weil die benutzte
   Fassung von rustix kein `SO_PEERPIDFD` hat und `unsafe` verboten ist. Seit dem Nachtrag Rolle aus der Gruppe betrifft das Fenster
   nur Lebensprüfung und Protokoll, nicht die Rolle (Abschnitt 2.3). Wege: eine Fassung von rustix mit `SO_PEERPIDFD` (Antrag einer
   neuen Abhängigkeit) oder `getsockopt` in `peerkanal` (`src/sys`) mit einer `unsafe`-Ausnahme der Leitung.
4. **Bindung des Laufs an den Peer unter Windows.** `lauf` kommt in Fassung 1 aus der Anfrage des Hubs und muss zum Schein
   passen. Unter Linux misst der Halter später die Cgroup der Hub-Unit. Unter Windows fehlt ein gemessener Weg (etwa Job
   des Hubs). Der Schein bindet den Aufruf trotzdem über den `digest`.
5. **Kodierte Lecks:** Base64, Base64url und Prozentkodierung sucht die Leck-Sperre seit 25.11.2026 (Abschnitt 8); die Fälle
   sind Tests im Bau, weil das Fallformat keine Antwort des Ziels kennt (wie OPEN 20). Offen bleiben andere Kodierungen
   (JSON-Unicode-Escape einzelner Zeichen, Hex, doppelte Prozentkodierung, Teile in getrennten Köpfen). alt: alle drei offen.
6. **Schutz der Ablage im Ruhezustand:** für Windows geschlossen (Entscheid des Orchestrators, 01.12.2026, W9): nur die DACL, kein
   DPAPI; Annahme BitLocker (Abschnitt 2.2a). alt: „DPAPI unter dem Dienstkonto selbst (nicht der Person) ist zulässig, aber nicht
   gemessen. Fassung 1 verlangt nur die DACL.“
7. **Mail (A106):** Senden und Abrufen über den Halter brauchen eine eigene Op (`mail.senden`, `mail.abrufen`); Fassung 1
   legt nur Name und Bereich `mail.*` fest.
8. **macOS: Zugriffsliste des Schlüsselbunds** ist nicht gemessen (M1). Hält sie nicht, gilt unter macOS dieselbe Grenze
   wie unter Linux Fassung 1, und der Prüfbefehl nennt sie.
9. **macOS: launchd-Daemon unter eigenem Konto** (`_wbhalter`, eigener Schlüsselbund oder Datei 0600) schließt die Lücke
   „Prozess der Person außerhalb des Einschlusses“; er braucht Adminrechte beim Einrichten. Gleiches gilt für den
   Systemnutzer unter Linux (Einzelheiten OPEN 18). Nachtrag macOS Schritt II (04.12.2026): Entwurf in `macos/README.md` mit der
   Datei 0600 statt eines Schlüsselbunds (A144); offen bleiben dort die Punkte M1 bis M7. Nachtrag 16.12.2026: M2 ist entschieden
   (E2, cdhash-Liste); dazu kommt M8 (Gruppe am Socket-Ordner über `peerkanal`, E5).
10. **Server-Prüfung in `peerkanal` unter Windows:** aufgelöst. `peerkanal` vom 20.11.2026 prüft am Besitzer der Pipe-Instanz.
11. **Hub als Dienst unter Windows:** Der Hub-Dienst `NT SERVICE\wb-hub` startet je Sitzung einen Hub-Prozess. Wie der
    Agent im AppContainer den Hub erreicht, legt der Hub-Vertrag fest; der Halter nimmt nur die SID an.
12. **Oberfläche unter Windows** ist nur „Prozess der Person außerhalb eines Containers“. Eine stärkere Trennung bräuchte
    ein eigenes Konto für die Oberfläche; die Sperre ist bis dahin der Menschen-Nachweis.
13. **Obergrenze des Scheins und Einlösefrist:** aufgelöst (Entscheidung vom 23.11.2026). Der Schein gilt von 1 bis 86400000 ms und
    bildet die eingestellte Einlösefrist ab (Abschnitt 6). Fälle: `a-mcp-schein-frist-24h` und `s24-frist-zu-lang`.
14. **Abfrageteil nicht gemessen (Nachtrag B05).** Kein Bericht belegt, dass die Copilot CLI einen Abfrageteil sendet: Die
    Protokollzeile des Modellwegs trägt nur `pfadregel`, und das Prüfziel der Läufe vom 22.11. schneidet die Query ab. Das
    Feld `abfrage` steht trotzdem im Vertrag, weil Vertrag 8 den Abfrageteil durchlässt. Messweg im nächsten Lauf mit Konto:
    Der Modellweg zählt je gebundenem Ziel Anfragen mit und ohne Abfrageteil und die Länge des längsten Abfrageteils, ohne
    Inhalt; dazu eine Zeile im Bericht. Ergibt sich 0, kann ein späterer Schritt `abfrage` auf `null` festlegen.
15. **WebSocket nur in einem Lauf gemessen (Nachtrag B05).** `GET /responses` mit 101 ohne `permessage-deflate` steht in
    Vertrag 8 (Abschnitt 12, Projektentscheid, 20.11.2026, zweiter angemeldeter Start, Copilot CLI 1.0.88, Plan Free); die Rohdaten
    liegen in keinem der Berichte vom 22.11. Im selben Lauf ging auch ein `POST /chat/completions` hinaus. Messweg im
    nächsten Lauf mit Konto: Zählung je gebundenem Ziel nach Methode, Pfadregel und Status 101 aus der Protokollkette, dazu
    die Zahl der Rahmen je Richtung und ob eine Erweiterung angeboten wurde; keine Inhalte.
16. **Betriebsart 1 (lokale Route).** Der Schlüssel der Organisation (`modellweg.schluessel`) passt in den Bereich `maschine`
    (`modell.<ziel>`). Bis zu einem eigenen Schritt liest der Modellweg in Betriebsart 1 seine Datei selbst; nur die Cloud-Route
    geht ab Schritt I über den Halter (Projektentscheid, 23.11.2026).
17. **Lauf-Schein (A08).** A08 verlangt Modellschlüssel und Bescheinigung je Lauf beim Halter. `modell.aufruf` und
    `modell.strom` tragen in Fassung 1 keinen Lauf-Schein. Er gehört in Vertrag 7 (Gateway, unterbrochen, Befund B20); dieser
    Vertrag übernimmt ihn als Feld, sobald Vertrag 7 ihn festlegt (Projektentscheid, 23.11.2026). Unter Windows startet die
    Vertreter-Regel ohne Lauf-Schein; die Bindung ist die gemessene SID am Eingang des Dienstteils (Entscheid des Orchestrators,
    01.12.2026, W1b; Abschnitt 2.1). Der Schein kommt mit Vertrag 7 auch für den Vertreter.
18. **Systemnutzer unter Linux (zu OPEN 9).** Erst er schließt die Lücke „Prozess der Person liest die Ablage“. Er braucht
    eine Peer-Messung ohne `/proc/<pid>/exe` (seit dem Nachtrag Rolle aus der Gruppe in Schritt I über die gid gebaut; die Cgroup
    bleibt offen), `schluessel.setzen` statt Datei für
    `werkbank-anmelden` und eine Suche mit den Rechten des Aufrufers. Schritt II. **F7 b passt nicht zu Schritt II** (Projektentscheid,
    23.11.2026): Unter eigenem Konto gehört die Ablage nicht mehr der Person; `werkbank-anmelden` kann dann nicht in sie
    schreiben und darf es nicht. Offen für Schritt II: Weg der Übergabe (`schluessel.setzen` mit Menschen-Nachweis aus einem
    Programm ohne Oberfläche oder eine eigene Op), Umzug eines bestehenden `anmeldung.copilot` aus der Ablage der Person und was
    `apt purge` dann löscht. Bis dahin gilt F7 b nur für Linux Schritt I.
19. **Brücke als Vertreter unter Windows: geschlossen** (Entscheide des Orchestrators, 01.12.2026, W1, W1b und W4). Der Dienstteil
    `NT SERVICE\wb-modellweg` ist Vertreter und nennt das gemessene Konto, der Halter nimmt nur Konten aus `konten` (Abschnitt 2.1);
    ohne Lauf-Schein bis Vertrag 7 (OPEN 17). Die Pipe hat 64 Instanzen und 16 je SID einer Person (Abschnitt 2.2). alt: „Der
    Modellweg läuft dort unter eigener Dienst-SID; ein `anmeldung.*` einer Person darf er erst mit einer Vertreter-Regel und
    Lauf-Schein (A121, OPEN 17) einsetzen. Dazu legt der Windows-Schritt die Zahl der Pipe-Instanzen fest: 16 reichen für 32
    Verbindungen der Brücke neben Hub und Oberfläche nicht. Schritt II.“
20. **Rahmenregeln und Ende des Stroms ohne Fälle (Nachtrag Rahmen).** Das Fallformat kennt Zeilen der Anfrage und der Antwort
    und die `lage` des Halters, aber keine Folge von Rahmen des Ziels und keine Summe von `teil`-Bytes; die drei Rahmenregeln
    (Abschnitt 4) und die Regel „Zurückgehaltenes geht am Ende hinaus“ (Abschnitt 8) sind darum nur als Außentests L8 und L9
    beschrieben, nicht als Fälle. Bestehende Fälle und Erwartungen bleiben. Ob das Format später um die Rahmenfolge des Ziels
    wachsen soll, entscheidet das Projekt mit dem Bau. Nicht gemessen: Ob die Copilot CLI oder der Dienst jemals Steuerrahmen mit
    Länge über 125 oder geteilte Nachrichten mit Steuerrahmen dazwischen sendet; die Regeln sind die aus RFC 6455 und
    Vertrag 8, nicht aus einer Messung.
21. **Nachzug außerhalb dieses Vertrags (Nachtrag Anmelden und Paket).** (a) Die Verbotsliste des Einschlusses unter Linux
    (`rust/crates/einschluss/src/verbote.rs`, `ANMELDE_ORDNER`) führt die Ablage noch nicht; nötig ist der Eintrag
    `.local/state/agent-workbench/halter` (Ordner relativ zum Heim, gesperrt wie ein Anmeldespeicher, auch für den eigenen
    Harness). Ohne ihn lehnt der Einschluss eine Projektwurzel `.local/state`, `.local/state/agent-workbench` oder darunter nicht
    ab; das Heim selbst und `.local` lehnt er schon heute ab, weil sie `.local/share/keyrings` decken (hergeleitet aus dem Test
    in `verbote.rs`, Zeilen 188 bis 210, Stand development vom 23.11.2026; nicht gemessen). (b) **aufgelöst** (Nachtrag Rolle aus der
    Gruppe): `$defs/konfig` in `halter.schema.json` mit den Regeln aus Abschnitt 2.3a und Fällen der Form `konfig`. alt: „Die Form von
    `halter.json` hat noch kein Schema; […] Ein Schema mit Fällen folgt mit dem Bau.“
22. **Effektive gegen reale gid nicht gemessen (Nachtrag Rolle aus der Gruppe).** Dass `SO_PEERCRED` die effektive gid trägt, ist aus
    unix(7) und dem Kernel hergeleitet. Gemessen ist im Bau nur ein Peer, dessen reale und effektive gid zugleich wechseln (`newgrp`
    auf eine Gruppe des Testnutzers). Ein echtes setgid-Programm braucht root beim Einrichten; Messweg: Außentest L3 in der Wegwerf-VM
    mit `chgrp wb-bruecke` und `chmod 2755` auf einer Kopie des Peers.
23. **NSS-Gruppen.** Der Halter und `werkbank-pruefen` lesen nur `/etc/group` (und `werkbank-pruefen` `/etc/gshadow`). Eine Gruppe aus
    LDAP oder SSSD mit demselben Namen oder derselben gid sieht keiner von beiden. Hergeleitet: Eine Mitgliedschaft über NSS gäbe einem
    Prozess die gid als supplementäre Gruppe; `newgrp` könnte sie dann zur effektiven machen. Messweg: Rechner einer Organisation mit
    zentraler Verwaltung (Außentest AL-16 im Paketvertrag).
24. **Antwort im Messlauf und Befund des Prüfbefehls (Nachtrag Erststart).** Die Leitung hat entschieden, dass die Antwort auf einem
    Pfad mit Schalter weiter durch die Leck-Sperre geht wie bisher. Trägt sie ein abgeleitetes Token (etwa `access_token`), kennt die
    Leck-Sperre es nicht, und es erreicht im Messlauf die Brücke und die CLI; die Zeile meldet es nur. Vorschlag: Bei `"zu":true`
    hält der Halter den Körper zurück und endet mit einem eigenen Code. Das braucht einen neuen Code in Abschnitt 7 und die
    Entscheidung der Leitung. Ebenso offen: `werkbank-pruefen` meldet ein gesetztes `erststart_antwortform` als Befund (Paketvertrag).
25. **Antwortform eines Stroms (Nachtrag Erststart).** `GET /responses` ist ein WebSocket (`modell.strom`); die Diagnose liest nur
    Körper von `modell.aufruf`. Wie die Form der Nachrichten eines Stroms gemessen wird (je Textrahmen, Vereinigung der Namen), ist
    nicht festgelegt. Bis dahin bleibt `GET /responses` zu.
26. **Modellliste (Entscheid des Orchestrators, 28.11.2026).** (a) **aufgelöst** (Entscheid des Orchestrators, 29.11.2026): Der Halter
    fragt nach einer Anmeldung und ohne gültige Liste selbst ab (Abschnitt 4, Punkt „Eigene Abfrage“). alt: „Ohne Lauf von copilot
    in 24 h ist die Liste ‚nicht geprüft‘, und ein Worker bricht ab (Vertrag `modellwahl`, Abschnitt 5). Eine eigene Abfrage des
    Halters gibt es nicht; sie wäre ein neuer Entscheid.“ Offen bleibt die Messung mit Konto: ob das echte Ziel ohne die Köpfe der
    CLI mit 200 antwortet (die Köpfe der CLI bei `GET /models` sind nicht gemessen) und dass die eigene Abfrage keine Einheit
    kostet. Antwortet es mit 400 oder 401, bleibt die Liste `nicht_geprueft` (`antwort_ungueltig`, bei 401 `nicht_berechtigt`), und die
    Begrenzung hält die Last klein; nach 401 oder 403 fragt der Halter das Ziel bis zum nächsten neuen Token nicht mehr
    (Entscheid des Orchestrators, 29.11.2026; Abschnitt 4, Punkt „Nach `nicht_berechtigt`“). Gemessen im Lauf mit Konto vom 29.11.2026 (the test account): Der Modell-Host von business antwortete
    der eigenen Abfrage mit 401; seit dem Entscheid des Orchestrators vom 29.11.2026 heißt das `nicht_berechtigt`. (b) Der Leser ist im Crate `modellwahl` gebaut (Vertrag 1, Schritt 4b); der Teil des Dienstes nicht (Vertrag `dienst`). alt: „Der
    Leser (Vertrag 1, Schritt 4b; Vertrag `dienst`) ist nicht gebaut.“ (c) Ort und Rechte in Schritt II sind ein
    Vorschlag ohne Messung. (d) **aufgelöst** (Entscheid des Orchestrators, 29.11.2026): Jedes Ziel hat seine eigene Liste, und der
    Halter fragt jedes Ziel selbst ab (Abschnitt 4, Punkt „Je Ziel eine Liste“, „Eigene Abfrage“). alt: „Zwei Ziele mit
    `anmeldung.copilot` und Regel `GET /models` schrieben in dieselbe Datei. Nach Abschnitt 4 trägt nur der Modell-Host die Regel
    `GET /models` (hergeleitet aus dem Vertragstext, nicht am Paket gemessen).“ Das Erststart-Profil hat zwei solche Modell-Hosts.
27. **Suche für den Vertreter unter Windows (Nachtrag Halter unter Windows).** `modell.suche` liest Dateien der Person; der Halter
    als `NT SERVICE\wb-halter` liest sie nicht (Abschnitt 4). Vorschlag: Der Prüfteil des Modellwegs sucht selbst und meldet nur die
    Zahlen; dann braucht die Suche einen Weg, auf dem der Wert den Halter nicht verlässt (etwa Hash-Vergleich in Teilen). Alternative:
    Unter Windows entfällt `modell.suche`, und Vertrag 8 sucht nur nach dem Platzhalter. Entscheid mit dem Bau des Ausgangs (Plan,
    Schritt H-W6).
28. **Nachzug im Paketvertrag (Nachtrag Halter unter Windows): zum Teil erledigt.** Der Ort ist nachgezogen: Der Paketvertrag nennt seit
    seinem Nachtrag vom 01.12.2026 `%ProgramData%\agent-workbench\halter\` (ein Name unter Windows, Entscheid des Orchestrators,
    01.12.2026). Offen bleiben SDDL, `DumpCount`, Ereignisquelle, Dienstrahmen und Entfernen; sie kommen mit dem MSI-Bau (Teil B). Bisher:
    Teil B nennt in der Tabelle der Orte `%ProgramData%\Werkbank\halter\`
    mit „nur `NT SERVICE\wb-halter`“; dieser Vertrag nennt `%ProgramData%\agent-workbench\halter` mit Schreibrecht der Administratoren
    (Abschnitt 2.2a). Vorschlag: Der Paketschritt (Plan, H-W8) übernimmt Ort und SDDL aus 2.2a, dazu `DumpCount` 0, die Ereignisquelle,
    den Dienstrahmen und das Entfernen nach W8, und setzt auch auf `%ProgramData%\agent-workbench` eine geschützte Liste (Besitzer
    Administratoren, kein `DELETE` und kein `FILE_DELETE_CHILD` für andere). Dann scheitert die Prüfung der Ebene darüber in Schritt 2
    nie an einem Ordner, den eine Person vorher angelegt hat. Bis dahin endet ein solcher Start fail closed mit Exit 78.
29. **Form der SIDs auf Rechnern der Firma.** Die Muster `S-1-5-21-…` und `S-1-12-1-…` (Abschnitt 2.2a) sind hergeleitet. Messweg:
    `whoami /user` auf einem Rechner der Firma, nur das Präfix und die Zahl der Teilzahlen.
30. **Leser der Modellliste unter Windows: zum Teil geschlossen, Seite der Leser gebaut** (Entscheid des Orchestrators, 01.12.2026: eigener
    Zug vor H-W8; Abschnitt 2.2a, „Rechte der Modellliste“). Gebaut sind `winsys::fremd_oeffnen` und `winsys::fremd_lesen` und die
    Windows-Form von `modellwahl::copilot_liste` und `modellwahl::liste_fuer` (Vertrag `modellwahl`, Abschnitt 1, „Ort“). Offen bleibt der
    Aufrufer in P1, „Lauf starten“, Schritt 4b: `lauf` endet unter Windows nach Schritt 1 (`rust/crates/lauf/src/sys/windows.rs`,
    `crate::plattform::luecke`), die Schritte 2 bis 4a fehlen dort. Messung in der VM mit einem zweiten Konto (Abschnitt 2.2a). alt: „**Leser
    der Modellliste unter Windows: zum Teil geschlossen** (Entscheid des Orchestrators, 01.12.2026: „Lese-ACE für die Konten
    aus konten, Liste je Ziel und Konto. Ja.“; Abschnitt 2.2a, „Rechte der Modellliste“). Gebaut sind die Liste je Ziel und Konto in
    `modellwahl\<SID>\`, die Lese-ACE mit `winsys::eigen_anlegen_mit_leser` und `winsys::eigen_oeffnen_mit_leser` und die Prüfung der Leser
    als reine Funktion `winsys::leser_urteil`. Offen ist die Seite der Leser: Wer die Prüfung aufruft (P1, „Lauf starten“), und eine Funktion
    von `winsys`, die als Person die Datei ohne Reparse-Punkt öffnet und ihre Sicherheitsbeschreibung am Griff liest. Vorschlag:
    `winsys::fremd_oeffnen(pfad, art, besitzer)` öffnet wie `winsys::eigen_oeffnen` und urteilt mit `winsys::leser_urteil` über die eigene SID
    als Leser; „Lauf starten“ ruft sie mit der Dienst-SID aus `NT SERVICE\wb-halter`. Messung in der VM mit einem zweiten Konto (Abschnitt
    2.2a).“ Älter: „**Leser der Modellliste unter Windows.** Entschieden am 01.12.2026 (Entscheid des Orchestrators: „Lese-ACE für die Konten aus
    konten, Liste je Ziel und Konto. Ja.“). Gebaut ist die Liste je Ziel und Konto in `modellwahl\<SID>\` (Nachtrag Server unter
    Windows). Nicht gebaut ist die Lese-ACE: `winsys` hat keine Funktion, die einen eigenen Ordner mit einem weiteren lesenden Eintrag
    anlegt, und eine solche braucht `unsafe` im Teil von `winsys` für Windows und dessen eigene Prüfung. Bis dahin liest die Person die
    Liste nicht. Vorschlag: `winsys::eigen_anlegen_mit_leser(pfad, art, leser)` (Besitzer die eigene SID, geschützt, Vollzugriff eigen,
    Lesen und Durchqueren für `leser`, nicht vererbt auf Dateien außer Lesen) als eigener Schritt mit eigener Prüfung von `winsys`; der Halter legt damit
    `modellwahl\<SID>\` an, und die Leser prüfen Besitzer Dienst-SID und kein Schreibrecht für andere.“ Älter: „**Leser der Modellliste unter
    Windows.** „Lauf starten“ und der Dienst lesen die Liste als Person; der Ordner `modellwahl\` hat
    nach 2.2a nur das Dienstkonto. Vorschlag: Der Halter legt `modellwahl\` mit einer zweiten ACE an, Lesen für jedes Konto aus
    `konten`, und die Leser prüfen Besitzer Dienst-SID und kein Schreibrecht für andere. Die Dateien tragen kein Geheimnis
    (Abschnitt 4). Dazu: Unter Windows gibt es je Ziel mehrere Anmeldungen, eine je Konto; ob die Liste je Ziel und Konto liegt, ist
    offen. Vorschlag: Liste je Ziel und Konto. Entscheid vor dem Bau des Servers (Plan, H-W4).
31. **Liste der Ablage und Geheimnisse des Installers: geschlossen** (Entscheid des Orchestrators, 01.12.2026; Nachtrag Start unter
    Windows). Abschnitt 2.2 nennt jetzt einen Eintrag des Dienstkontos, `SYSTEM` erlaubt, nicht verlangt; `winsys::eigen_anlegen` bleibt
    unverändert, `winsys::eigen_oeffnen` prüft so. Der Installer setzt den Besitzer abgelegter Geheimnisse auf die Dienst-SID. alt: „Abschnitt
    2.2 nennt für die Ablage genau zwei ACEs (Dienstkonto, `SYSTEM`); `winsys::eigen_anlegen` legt eine an (nur die eigene SID),
    `winsys::eigen_oeffnen` nimmt beides an. […] Vorschlag: 2.2 sagt „Dienstkonto Vollzugriff, höchstens dazu `SYSTEM`“; der Installer setzt
    den Besitzer einer solchen Datei auf die Dienst-SID. Entscheid mit dem Start unter Windows (Plan, H-W3).“
32. **Grenze je Person und Brücke.** Mit 64 Instanzen und 16 je Person bleiben bei drei Personen mit je 16 Verbindungen nur 16
    Instanzen für Hub und Brücke, weniger als die 32 aus Abschnitt 3. Auf der Maschine einer Person (Normalfall) gilt das nicht.
    Vorschlag: so lassen und in W12 messen; reicht es nicht, eine Grenze für alle Personen zusammen (etwa 24). Ergänzt am 01.12.2026
    (Entscheid des Orchestrators): Verbindungen ohne Rolle zählen in die Grenze ihrer gemessenen SID, die ohne gemessene SID in einen
    gemeinsamen Platz von 16 (Abschnitt 2.2). Damit belegt ein Prozess mit eingeschränktem Token höchstens die 16 Plätze seiner SID;
    alle Prozesse ohne gemessene SID zusammen höchstens 16. Offen bleibt dieselbe Rechnung: Jede SID mit 16 offenen Verbindungen,
    ob mit Rolle oder ohne, nimmt Hub und Brücke 16 Fäden; bei drei solchen SIDs bleiben 16, weniger als die 32 aus Abschnitt 3.
    Eigene Fäden für Hub und Brücke bleiben offen für den Dienstrahmen (Plan, Schritt H-W2).
33. **Widerspruch zwischen Auftrag und Entscheid zu B1 bis B4.** Der Auftrag zu diesem Nachtrag sagt, B1 bis B4 vom 21.11.2026 gälten
    für Windows nicht mehr. Der Entscheid W1 nennt die Aufhebung von B1 bis B4 als Folge der verworfenen Variante K; Variante D hält die
    Teilung des Modellwegs nach B1 bis B4. Dieser Nachtrag folgt dem Entscheid: Nicht mehr gilt der Satz „Eine Brücke als Vertreter gibt
    es in Fassung 1 nicht“ (Abschnitt 2.1, mit `alt:`); B1 bis B4 bleiben. Vorschlag: so bestätigen.
34. **Ereignis-ID und Typ. Geschlossen am 02.12.2026** (Entscheid des Orchestrators, 02.12.2026; gebaut, Abschnitt 2.2a,
    „Ereignisprotokoll“): eine ID 1 für alle Zeilen, Typ Fehler beim Abbruch des Starts, sonst Warnung; geschrieben über
    `dienstrahmen::sys::protokoll_ereignis_von`. Nicht in der VM gemessen. alt: „Abschnitt 2.2a schlägt eine Ereignis-ID für alle Zeilen
    vor, Typ Fehler beim Abbruch des Starts, sonst Warnung. Entscheid mit dem Dienstrahmen (Plan, H-W2).“
35. **Eigene Abfrage und Token unter Windows. Geschlossen am 01.12.2026** (Entscheid des Orchestrators: „Eigene Abfrage je Konto, sonst
    nicht abfragen. Ja.“; gebaut im Nachtrag Server unter Windows: je Konto aus `konten` mit dessen `anmeldung.copilot`, eigener Plan je
    Ziel und Konto, Liste je Ziel und Konto). alt: „Abschnitt 4, „Eigene Abfrage“, liest `anmeldung.copilot` der eigenen Ablage, also der
    Kennung des Halters. Unter Windows hat das Dienstkonto keine eigene Anmeldung, sondern es gibt eine je Person. Vorschlag: eigene
    Abfrage je Konto mit dessen Anmeldung, zusammen mit OPEN 30; bis zum Entscheid fragt der Halter unter Windows nicht selbst ab.
36. **Art `halter.anmeldung_uebergeben` im Register von Vertrag 5.** Erledigt am 01.12.2026 (Entscheid des Orchestrators): Vertrag 5
    führt die Art in der Gruppe „in anderen Verträgen festgelegt“, `formate` in `REGISTER_FREMD`, mit Fall und Gegenprobe. alt: „Die
    Zeile aus Abschnitt 9 braucht einen Eintrag in `REGISTER_FREMD` (`formate`). Bis dahin nimmt der Bau keine Übergabe an (Abschnitt 4,
    „Kettenzeile vor der Wirkung“).“
37. **Name des Programms und Schlüssel `LocalDumps` (Nachtrag Start unter Windows).** Abschnitt 2.2a nennt `LocalDumps\wb-halter.exe`;
    `winsys::kernabbild_abschirmen` liest den Schlüssel unter dem Dateinamen des eigenen Programms. Das Crate baut `werkbank-halter.exe`, die
    Positivliste des Pakets legt es als `lib/wb-halter.exe` ab. Stimmt der Name im Paket nicht mit dem Schlüssel des Installers überein,
    endet der Start mit Exit 5. Vorschlag: Der Paketschritt (Plan, H-W8) setzt den Schlüssel unter dem Namen der gelieferten Datei
    (`wb-halter.exe`) und prüft im Tor des MSI-Baus, dass Schlüssel und Dateiname gleich sind.
38. **Zahl der Erlaubnisse an der Pipe (Nachtrag Start unter Windows). Geschlossen am 01.12.2026 (Entscheid des Orchestrators).**
    `konten` hat unter Windows 1 bis 62 Einträge (64 Erlaubnisse von `peerkanal` minus die zwei Dienstkonten); ein leeres `konten`
    ist ein Fehler der Konfiguration, Exit 78 `halter.konfig`; `peerkanal` bleibt bei 1 bis 64. Fälle: `kw-konten-leer` (78),
    `kw-gut-62-konten` (gültig), `kw-zu-viele-konten` (63, ungültig). alt: „**Zahl der Erlaubnisse an der Pipe (Nachtrag Start unter Windows).** `peerkanal` nimmt 1 bis 64 Erlaubnisse (`rust/crates/peerkanal/src/vorgabe.rs`). Abschnitt 2.2a erlaubt bis zu 64 Konten und zwei Rollen, also bis zu 66, und ein leeres `konten` mit leerem `rollen` (Fall `kw-gut-leer`: „der Start gelingt“). Der Bau endet in beiden Fällen in Schritt 4 mit 70 `halter.intern` (fail closed). Vorschlag: `konten` unter Windows auf 62 begrenzen (Schritt 2, Exit 78) und für den leeren Fall in `peerkanal` null Erlaubnisse zulassen (dann nimmt die Pipe niemanden an) oder den Fall `kw-gut-leer` als Start mit 78 umschreiben.“
39. **Kettendateien unter Windows (Nachtrag Start unter Windows). Geschlossen am 01.12.2026** (Entscheid des Orchestrators: „wie
    beschrieben in H-W4“; gebaut im Nachtrag Server unter Windows): Vor jeder Zeile legt der Halter die Monatsdatei und
    `halter.anker.jsonl` mit `winsys::eigen_anlegen` an, wenn sie fehlen; der Schreiber von `formate` öffnet dann eine vorhandene Datei mit
    eigener Liste. Test im Bau: `ablage_windows::tests::die_kette_besteht_den_naechsten_start` (mit Gegenprobe ohne Vorbereitung); in der
    VM `tests/pipe_windows.rs` und Außentest der Liste (VM-Block H-W3/H-W4). Die Zeile im Ereignisprotokoll bleibt bei OPEN 34. alt:
    „Schritt 3 verlangt für jede Datei `halter*.jsonl` die eigene Liste ohne
    vererbten Eintrag (`winsys::eigen_oeffnen`). Eine Datei, die ein Schreiber mit `CreateFileW` ohne eigene Beschreibung im Ordner
    `protokoll` anlegt, erbt den Eintrag `(OI)(CI)` des Ordners und fiele beim nächsten Start durch (hergeleitet aus der Vererbung unter
    NTFS). Vorschlag: Der Schreiber der Kette unter Windows (Plan, H-W4) legt jede neue Datei mit `winsys::eigen_anlegen` an. Dazu kommt die
    Zeile im Ereignisprotokoll: Bis zum Dienstrahmen (H-W2) schreibt der Halter die Zeile eines Abbruchs auf die Fehlerausgabe.
40. **Stand nach Schritt 4 (Nachtrag Start unter Windows). Geschlossen am 01.12.2026** (Entscheid des Orchestrators: „wie beschrieben in
    H-W4“): Nach Schritt 4 läuft der Server über die Pipe (Nachtrag Server unter Windows). alt: „Ohne Server endet der Halter unter Windows nach Schritt 4 mit 70
    `halter.intern`. Ein Abbruch in einem früheren Schritt mit 70 (eigene SID, `%ProgramData%`) ist davon in der Zeile nicht zu unterscheiden.
    Vorschlag: so lassen; der Server (H-W4) ersetzt das Ende nach Schritt 4.
41. **Haltesignal unter Windows (Nachtrag Server unter Windows). Geschlossen am 02.12.2026** (Entscheid des Orchestrators, 02.12.2026;
    Abschnitt 2.2a, „Dienstlauf“): Der Halter läuft im Rahmen über `starten_frei`; er ruft `annehmen_pipe` im Dienstfaden des Rahmens nach
    `SERVICE_RUNNING`, und das Haltesignal ist das Stop-Ereignis, das der Handler bei Stop und Shutdown setzt. Statt einer Flagge, die der
    Handler setzt, fragt das Signal das Ereignis ab (`Halt::gestoppt(0)`); der Rahmen meldet `SERVICE_STOPPED` erst nach dem Lauf. Nicht in
    der VM gemessen. alt: „Ausgelöst wird das Signal erst vom Dienstrahmen (Plan, Schritt H-W2) bei Stop und Shutdown; bis dahin setzt im
    ausgelieferten Bau nichts die Flagge, und der Halter endet mit seinem Prozess. Vorschlag: Der Dienstrahmen ruft `annehmen_pipe` in
    seinem Dienstfaden und setzt die Flagge in seinem Handler; `SERVICE_RUNNING` meldet er vor dem Aufruf.“
42. **Abgewiesene Clients der Pipe (Nachtrag Server unter Windows).** Einen Client, den die Liste von `peerkanal` abweist (etwa ein Agent
    im App-Container), meldet die Bibliothek als Ereignis an ihren Haken; der Halter schreibt dafür heute keine Zeile, weder in die Kette
    noch ins Ereignisprotokoll. Vorschlag: mit dem Dienstrahmen eine Zeile im Ereignisprotokoll (Quelle `wb-halter`) mit dem Grund des
    Ereignisses, ohne SID; eine Kettenzeile nur, wenn Vertrag 5 eine Art dafür führt.
43. **`anmeldung.uebergeben` unter Linux und macOS (Nachtrag Server unter Windows).** Die Op gehört zur gemeinsamen Schnittstelle; der Bau
    prüft sie auf jedem System nach Abschnitt 7 und legt sie nur unter Windows ab. Unter Linux antwortet eine gültige Übergabe der
    Oberfläche darum `halter.intern` ohne Kettenzeile (alt, vor diesem Bau: `halter.op_unbekannt`). Vorschlag: so lassen, bis OPEN 18
    entscheidet, ob Schritt II die Op nutzt. Entschieden am 01.12.2026 (Entscheid des Orchestrators): bleibt so bis OPEN 18.
    **Verhaltensänderung unter Linux:** Ein System ohne Übergabe lehnt eine gültige `anmeldung.uebergeben` fail closed ab, mit
    `halter.intern` und ohne Kettenzeile. alt: „`halter.op_unbekannt`“.
44. **Offener Strom über die Pipe (Nachtrag Server unter Windows).** Die Pipe hat kein `poll`. Darum lesen beide Seiten eines offenen
    Stroms nacheinander mit einer Frist von 20 ms; ein Byte wartet so höchstens etwa 40 ms, und ein ruhender Strom weckt den Faden alle
    20 ms (hergeleitet, nicht gemessen). Vorschlag: in der VM Latenz und Last bei 32 offenen Strömen messen; reicht es nicht, ein Faden je
    Richtung mit überlappendem Lesen in `peerkanal`.
45. **Inhalt der Startkonfiguration unter Windows (Nachtrag Einrichtung, 02.12.2026). Geschlossen am 02.12.2026** (Entscheid des
    Orchestrators, 02.12.2026: Weg (a), enger gefasst; gebaut, Abschnitt 2.2a, „Startform“): Ein leeres `konten` gilt nur, wenn alle
    fünf Objekte leer sind; dann keine Pipe, die Zeile `halter.unkonfiguriert`, Warten bis zum Stop. `SERVICE_RUNNING` und das
    Ereignisprotokoll kommen mit dem Dienstrahmen (OPEN 34, OPEN 41). alt: Der Entscheid des Orchestrators, 02.12.2026,
    Punkt 4, verlangt eine Datei ohne Konten und ohne Ziele, die der Halter annimmt. Abschnitt 2.2a verlangt dagegen mindestens ein Konto
    (Entscheid des Orchestrators, 01.12.2026). Beides zusammen geht nicht (Abschnitt 2.2a, „Startkonfiguration“). Wege:
    (a) Unter Windows gilt `konten` `{}` zusammen mit `rollen` `{}` als Startkonfiguration. Der Halter besteht dann Schritt 2, legt in
    Schritt 4 keine Pipe an, meldet `SERVICE_RUNNING` und bedient niemanden, bis ein Administrator die Datei ersetzt und den Dienst neu
    startet. Das braucht eine Änderung im Crate `halter` (Schritte 2 und 4) und neue Fälle `kw-*`.
    (b) Ein Platzhalterkonto, das es nicht gibt (etwa `S-1-5-21-0-0-0-0`). Es besteht die Form heute; dass es niemand trägt, ist nur
    hergeleitet.
    (c) Die MSI startet `wb-halter` bei der Installation nicht (`ServiceControl` ohne `Start`), und `--einrichten` legt keine Datei an.
    `halter.json` schreibt erst der Befehl der Administratoren. Bis dahin endet `wb-halter` nach jedem Neustart mit 78 (hergeleitet).
    Das weicht von Punkt 4 ab.
    Empfehlung: (a), weil sie dem Entscheid folgt und kein erfundenes Konto braucht. Offen bis zum Entscheid des Orchestrators.
46. **Zeile der Startform im Ereignisprotokoll (Nachtrag Einrichtung, 02.12.2026). Geschlossen am 02.12.2026** (Plan H-W2; gebaut,
    Abschnitt 2.2a, „Startform“ und „Ereignisprotokoll“): Die Zeile `halter.unkonfiguriert: Startkonfiguration, bedient niemanden` steht
    auf der Fehlerausgabe und als Warnung mit ID 1, Quelle `wb-halter`, im Protokoll „Application“; `startform_halten` schreibt sie in
    einem Stück. Gemessen in der VM am 03.12.2026: ein Ereignis, Warnung, ID 1, mit genau diesem Text (Abschnitt 2.2a, „Dienstlauf“,
    Stand). alt: „Gebaut, nicht gemessen; Messung: VM-Fall der Startform.“ alt: „Offen vor der Auslieferung unter Windows (Entscheid des
    Orchestrators, 02.12.2026). […] Heute steht sie nur im Protokoll des Halters, der Fehlerausgabe (`start_windows::startform_halten`).
    Sie kommt mit dem Dienstrahmen (OPEN 34, OPEN 41); dieser Punkt ist vor der Auslieferung unter Windows zu schließen. Messung: VM-Fall
    der Startform, Schritt 3.“
47. **Panik in einem Faden der Annahme unter Windows (Plan H-W2, 02.12.2026). Geschlossen am 03.12.2026 bis auf die Messung**
    (Entscheid des Orchestrators, 03.12.2026): Ein Halter, dessen Annahme stirbt oder dessen Abfrage tot ist, läuft nicht still
    weiter; der Wiederanlauf des Dienstes greift. Jeder Faden von `pipe::annehmen_pipe` fängt eine Panik in seinem ganzen Schritt
    (`Annehmer::annehmen`, `SidRollen::aufrufer`, `Dienst::pipe_verbindung`), zählt die Verbindung nicht mehr als offen, schreibt die
    Zeile `halter.panik` auf die Fehlerausgabe und ruft das Ende `pipe::Panikende` genau einmal mit dem Ereignis der ID 2. Der Faden
    der eigenen Abfrage (`pipe::eigenabfrage_faden`) tut dasselbe mit der Zeile
    `halter.panik: Panik im Faden der eigenen Abfrage, Ende mit 70` und derselben ID 2. Im Auslieferungsbau schreibt
    `pipe::Prozessende` das Ereignis und endet mit `std::process::exit(70)` ohne `SERVICE_STOPPED` (Abschnitt 2.2a, „Dienstlauf“,
    Punkt 7). Ein vergiftetes Lock endet mit dem Prozess. Offen bleiben:
    - Geschlossen am 03.12.2026: In der Windows-VM gemessen, je Weg Exit 70 und genau ein Ereignis ID 2, Stufe Fehler, mit der Zeile
      als Text (Tests `prozessende_endet_mit_70`, `prozessende_annehmen_endet_mit_70` und `prozessende_abfrage_endet_mit_70` in
      `rust/crates/halter/tests/panik.rs`). alt: „Messung in der Windows-VM, je Weg Exit 70, die Zeile und das Ereignis ID 2 (Tests
      […]).“
    - Unter Linux ist der Faden der eigenen Abfrage gebaut (Entscheid des Orchestrators, 03.12.2026): Er fängt die Panik mit
      derselben Zeile, das Ende `pipe::Haltende` setzt den Halt, `start::socket_entfernen` läuft, und der Halter endet mit 70
      (Abschnitt 2.2a, „Dienstlauf“, Punkt 7). Unter Linux gemessen am 03.12.2026: der Test
      `dienen_nach_panik_entfernt_den_socket_und_endet_mit_70` grün, Clippy ohne Befund, die Mutanten des Codes unter
      `cfg(target_os = "linux")` gefangen. alt: „Offen bleibt die Messung unter Linux: der Test […], Clippy und die Mutanten des
      Codes unter `cfg(target_os = "linux")`, der unter macOS nicht gebaut wird.“ alt: „Unter Linux fängt der Faden der eigenen Abfrage
      (`main.rs:127`) keine Panik; sie beendet nur ihn, und der Halter bedient weiter. Ein `exit(70)` dort ließe den Socket liegen, den
      `start::socket_entfernen` sonst nach der Annahmeschleife entfernt. Der Entscheid gilt für den Dienst unter Windows; Linux braucht
      einen eigenen Entscheid.“
    - Unter Linux ist auch die Annahme gebaut (Entscheid des Orchestrators, 03.12.2026): Jeder Faden einer Verbindung von
      `dienst::annehmen` fängt die Panik mit der Zeile der Annahme und ruft dasselbe `pipe::Haltende`; der Socket wird entfernt, und
      der Halter endet mit 70. Der Wächter `dienst::Offen` zählt die Verbindung auch beim Abwickeln herunter (Abschnitt 2.2a,
      „Dienstlauf“, Punkt 7). Unter Linux gemessen am 03.12.2026, alle grün (Tests
      `dienen_nach_panik_einer_verbindung_entfernt_den_socket_und_endet_mit_70`,
      `annahme_panik_ruft_das_ende_genau_einmal_und_gibt_den_platz_frei`, `annahme_ohne_panik_ruft_kein_ende`). alt: „Offen bleibt
      die Messung unter Linux (Tests […]).“ alt: „Die Annahme unter
      Linux (`dienst::annehmen`) fängt die Panik einer Verbindung nicht; der Zähler der offenen Verbindungen bleibt danach zu hoch, und
      der Halter endet nicht mit 70 (geprüft am Code, nicht gemessen; Abschnitt 2.2a, „Dienstlauf“, Punkt 7). Dafür gibt es keinen
      Entscheid.“
    - Fäden des Halters, Quersuche vom 03.12.2026 (geprüft am Code, nicht gemessen). Jede Stelle, die einen Faden startet und Code
      des Halters ausführt:
      - `rust/crates/halter/src/pipe.rs:382`, die Fäden der Annahme unter Windows: Fänger ja, Ende `pipe::Prozessende`, Exit 70.
      - `rust/crates/halter/src/main.rs:307`, der Faden der eigenen Abfrage unter Windows: Fänger ja (`pipe::eigenabfrage_faden`),
        Exit 70.
      - `rust/crates/halter/src/start.rs:506`, der Faden der eigenen Abfrage unter Linux: Fänger ja, Ende `pipe::Haltende`, Socket
        weg, Exit 70.
      - `rust/crates/halter/src/dienst.rs:1433`, die Fäden der Verbindungen unter Linux: Fänger ja, dasselbe `pipe::Haltende`,
        Socket weg, Exit 70.
      - `rust/crates/halter/src/start_windows.rs:802` und `rust/crates/halter/src/suche.rs:263`: Hilfsfäden nur in Tests
        (`#[cfg(test)]`); eine Panik kommt über `join` oder den Kanal beim Test an. Nichts nötig.
      - `dienstrahmen::sys::starten_frei`: Der Faden des Dienstes gehört dem Dienststeuerungs-Manager; `frei_haupt` fängt eine Panik
        in `laufen` und endet mit 70. Der Handler `steuerung` ruft keinen Code des Halters. `Server::laufen` mit seinen Fäden je
        Verbindung nutzt der Halter nicht. Nichts nötig.
      - `peerkanal`: Der einzige Faden außerhalb der Tests ist der Hilfsfaden in `leeren_und_trennen`
        (`rust/crates/peerkanal/src/ablauf.rs:212`), er leert nur die Instanz. Er ist gebunden (`std::thread::scope`), eine Panik
        darin kommt beim Aufrufer an, also im Faden der Annahme unter Windows, und dessen Fänger greift. Einen Haken des Halters
        ruft `peerkanal` nicht auf, denn der Halter setzt keinen. Nichts nötig.
      - Der Hauptfaden unter Linux ist kein gestarteter Faden. Ab dem Socket fängt `pipe::Haltende::abfangen` eine Panik dort
        (Entscheid des Orchestrators, 03.12.2026): die Zeile der Annahme einmal, sonst keine zweite, der Wächter
        `start::Socketweg` entfernt den Socket, Exit 70 (Abschnitt 2.2a, „Dienstlauf“, Punkt 7). Eine Panik vor dem Socket, etwa
        in `start::starten`, endet weiter mit 101; systemd startet in beiden Fällen neu (`Restart=on-failure`). Unter Linux
        gemessen am 03.12.2026, beide grün (Tests `hauptweg_panik_entfernt_den_socket_und_endet_mit_70`,
        `hauptweg_panik_nach_panik_einer_verbindung_entfernt_den_socket_mit_einer_zeile`). Offen und so belassen (Entscheid des
        Orchestrators, 03.12.2026):
        - Panikt der Hauptweg genau gleichzeitig mit einem Faden, kann die Zeile zweimal stehen. Die Prüfung `Haltende::code` und
          der Aufruf von `pipe::nach_panik` in `Haltende::abfangen` sind nicht atomar (hergeleitet, nicht gemessen). Der Code bleibt
          70; die doppelte Zeile ist harmlos.
        - Eine Panik vor dem Socket endet mit 101. Es liegt nichts aufzuräumen, und systemd startet neu, denn 101 steht nicht in
          `RestartPreventExitStatus` (`rust/paket/ubuntu-26.04-x64/wb-halter.service`).
        alt: „Offen bleibt die Messung unter Linux (Tests […]).“ alt: „Eine Panik dort, etwa in
        `start::starten`, endet nach den Regeln von Rust mit 101; systemd startet neu (`Restart=on-failure`). Liegt der Socket da
        schon, bleibt er liegen; das ist nicht Teil des Entscheids vom 03.12.2026.“
    alt: „Jeder Faden von `pipe::annehmen_pipe` fängt eine Panik in `Dienst::pipe_verbindung` […] Messung in der Windows-VM
    ausstehend (Test `prozessende_endet_mit_70` in `rust/crates/halter/tests/panik.rs`: Exit 70, die Zeile und das Ereignis ID 2).
    Der Faden der eigenen Abfrage bleibt wie in Punkt 7 beschrieben.“ alt: „Die 64 Fäden von `pipe::annehmen_pipe` sind nicht
    gebunden: Eine Panik beendet nur ihren Faden; danach nehmen weniger Fäden an, und ein dabei vergiftetes Lock bleibt vergiftet,
    bis der Dienst neu startet (hergeleitet aus dem Code; das Profil `release` hat kein `panic = "abort"`). Jede Stelle schließt dann
    ab, statt weiterzumachen: `Dienst::einloesen` gibt `false` (jeder Schein scheitert), `pipe::Grenze::nehmen` gibt `None` (jede
    Verbindung einer Person und ohne Rolle wird abgewiesen), `modellwahl` gibt `EIN_AUSGABE`, die übrigen Locks nur leere Ansichten
    (`rust/crates/halter/src/dienst.rs`, `rust/crates/halter/src/pipe.rs`, `rust/crates/halter/src/modellwahl.rs`). Das ist sicher,
    aber still und dauerhaft. Vorschlag: `annehmen_pipe` fängt eine Panik je Verbindung und beendet den Prozess mit 70 ohne
    `SERVICE_STOPPED`, wie der Plattformdienst nach einem vergifteten Lock (dort mit dem Haken `nach_panik` des Rahmens); der
    Dienststeuerungs-Manager startet dann neu. Offen bis zum Entscheid des Orchestrators.“
48. **`SeImpersonatePrivilege` für die Peer-Messung (VM, 03.12.2026). Geschlossen am 03.12.2026** (Entscheid des Orchestrators,
    03.12.2026): Das Recht ist gestrichen. `wb-plattform --einrichten` setzt für `wb-halter` nur `SeChangeNotifyPrivilege` und liest
    die Liste zurück (`plattform::einrichten::RECHTE_HALTER`); Abschnitt 2.2 und die Liste der Rechte in 2.2a stehen auf der Messung.
    Die Liste des Rahmens `dienstrahmen::konfig::RECHTE` bleibt unverändert; die Liste je Dienst steht in `plattform`. alt: „Das
    widerspricht Abschnitt 2.2 („Dienstkonto“: ohne das Recht scheitert die Peer-Messung, Frage 1) und der Liste der Rechte in 2.2a,
    die beide unverändert bleiben, bis ein eigener Schritt nach dem Merge sie und die Werte des Rahmens
    (`dienstrahmen::konfig::RECHTE`) anpasst.“ alt: „Offen: Recht streichen oder als Vorsorge behalten.“ Gemessen: Ohne das Recht
    (`RequiredPrivileges` nur `SeChangeNotifyPrivilege`) beantwortete der Dienst 100 von 100 Verbindungen mit Peer-Messung, so wie mit
    dem Recht. Hergeleitet aus dem Code: Der Halter selbst ruft keine Impersonation (`rust/crates/halter/src` ohne `ImpersonateNamedPipeClient`,
    `SetThreadToken` oder `TOKEN_IMPERSONATE`). Die einzige Stelle auf seinem Weg ist `peerkanal`, `kennung_messen`
    (`rust/crates/peerkanal/src/sys/windows.rs:385`): `ImpersonateNamedPipeClient` (`:387`), `OpenThreadToken` mit `TOKEN_QUERY` (`:392`),
    `RevertToSelf` (`:396`), erst nach dem Lesen des Hallo (`rust/crates/peerkanal/src/ablauf.rs:378`). Der Client öffnet mit
    `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION` (`rust/crates/peerkanal/src/acl.rs:33` bis `:35`, `:79`); das Token reicht also nur
    zur Identifikation, und gelesen werden nur Nutzer, App-Container und Einschränkung. Ohne das Recht gibt Windows nur ein Token der
    Stufe Identifikation (Dokumentation von `ImpersonateNamedPipeClient`), und mehr gibt der Client ohnehin nicht. `winsys` fordert
    `TOKEN_IMPERSONATE` nur für das eigene Prozesstoken (`SHGetKnownFolderPath`, `rust/crates/winsys/src/sys/windows.rs:635`), ohne
    Impersonation. Die Pipe des Rahmens (`dienstrahmen`, `ImpersonateNamedPipeClient` in `src/sys/windows.rs`) nutzt der Halter nicht.
    Der Halter braucht die Stufe Impersonation nirgends (hergeleitet).
49. **Wartehinweis beim Stop gleich der Frist (VM, 03.12.2026).** Gebaut am 03.12.2026 (Zuordnung des Orchestrators): Der Rahmen meldet
    `SERVICE_STOP_PENDING` mit 9000 ms. Herleitung aus der Messung: 8300 ms vom Stop bis `SERVICE_STOPPED` sind 8000 ms Frist,
    100 ms Takt und 200 ms Abbau samt Abfragetakt der Messung; 9000 ms lassen 700 ms über der Messung, mehr als das Dreifache des
    gemessenen Abbaus. Der Hinweis gilt für jeden Dienst des Rahmens, auch `wb-plattform`, der keine eigene Stopfrist über 8000 ms
    hat; ein größerer Hinweis schadet ihm nicht. Der Summenfall steht im Halter, weil der Rahmen den Halter nicht kennt:
    `rust/crates/halter/tests/stopfrist.rs` prüft `STOP_WARTEN_MS >= STOP_FRIST + HALT_TAKT + 900 ms`. Ein zweiter Prüfpunkt während
    des Wartens entfällt. Gemessen in der VM am 03.12.2026: `sc queryex` zeigt bei `SERVICE_STOP_PENDING` den Wartehinweis 0x2328
    (9000 ms); `SERVICE_STOPPED` kam nach 95 ms mit Exit 0/0, danach kein `SERVICE_RUNNING`. Die Messung öffnete eine Verbindung ohne
    Zeile und stoppte 21 ms danach. Die Frist von 8000 ms griff dabei nicht; hergeleitet zählte die Verbindung so kurz nach dem
    Verbinden noch nicht als offen (die Messung mit 8300 ms in Abschnitt 2.2a, „Dienstlauf“, Punkt 6, stoppte frühestens 1000 ms nach
    dem Verbinden). Die Zeit bis `SERVICE_STOPPED` bei voller Frist ist mit dem Hinweis 9000 ms nicht erneut gemessen. Offen ist das
    Verhalten beim Herunterfahren. alt: „Offen ist nur die Messung in der VM (Wartehinweis in `sc queryex`, Zeit bis
    `SERVICE_STOPPED`) und das Verhalten beim Herunterfahren.“ alt: „Der Rahmen meldet `SERVICE_STOP_PENDING` mit 8000 ms
    (`dienstrahmen::zustand::STOP_WARTEN_MS`), der Halter wartet bis zu 8000 ms auf offene Aufrufe (`pipe::STOP_FRIST`) und meldet erst
    danach `SERVICE_STOPPED`; gemessen kam es nach 8300 ms (Abschnitt 2.2a, „Dienstlauf“, Punkt 6). Der Hinweis wird also um Takt und
    Abbau überschritten. Gemessen ohne Folge bei einem Stop von Hand; beim Herunterfahren nicht gemessen. Vorschlag: der Hinweis über der
    Frist oder ein zweiter Prüfpunkt während des Wartens. Offen.“

## 15. Nachtrag 18.12.2026: Zentrales MCP-Gateway der Firma

Herkunft: Anwenderzusage (18.12.2026). Die Werkbank spricht das zentrale MCP-Gateway der Firma als MCP-Server über HTTP an
(Streamable HTTP, `POST /mcp`, Antwort als JSON oder SSE). Jede Anfrage an das Gateway trägt `Authorization: Bearer <Schlüssel>` mit
dem persönlichen Schlüssel der Person. Den Schlüssel hält der Halter; er steht nie im Projekt und nie in der Konfiguration eines
Harness. Der Hub (Vertrag `mcp-hub`) kennt ihn nie.

### 15.1 Das Gateway in `halter.json`

Das Gateway ist ein gewöhnlicher Server (`server.<kennung>`, Abschnitt 2.3a); die Form ändert sich dafür nicht:

```json
{"host": "mcp.firma.invalid", "port": 443, "tls": true, "pfad": "/mcp", "kopf": "authorization", "vorsatz": "Bearer ",
 "schluessel": "mcp.gateway", "freigabe": true, "werkzeuge": {"gwdienst_status": "lesen", "fachwissen_new_conversation": "umkehrbar"},
 "lokal": false}
```

- `schluessel` ist ein Geheimnis der Art `mcp` im Bereich `person` (Abschnitt 4): jede Person hat ihren eigenen Schlüssel.
- Der Halter setzt `vorsatz` und Wert in den Kopf `kopf` ein, wie bei jedem Remote-Server (Abschnitt 4, `mcp.aufruf`).

### 15.2 Drei Werkzeugklassen in `werkzeuge`

alt: Werte `lesend` und `schreibend`. neu: dazu `lesen`, `umkehrbar` und `unumkehrbar` (dieselben Klassen wie Vertrag 6,
Abschnitt 19). `lesend` gilt als `lesen`, `schreibend` als `unumkehrbar`; jede vorhandene Datei gilt unverändert. Jeder andere Wert ist
ein Fehler der Form (Exit 78 beim Start, wie bisher).

- Einen Schein braucht genau ein Aufruf eines `unumkehrbar`-Werkzeugs, auf jedem Server (Stufe 18; Nachtrag 18.12.2026, Vertrag 6,
  Abschnitt 21: kein Auto-Approve, die Option `freigabe` schaltet den Schein nicht mehr ab; Fälle `a-mcp-freigabe-aus` jetzt mit
  Schein und `s18-freigabe-aus-ohne-schein`). alt: „auf einem Server mit `freigabe: true`“, davor: jeder schreibende Aufruf.
- Ein `umkehrbar`-Werkzeug braucht keinen Schein; ein beiliegender Schein ist `halter.schein_unerwartet`. Grund: Die Stelle antwortet
  für diese Klasse `ohne_freigabe` und stellt keinen Schein aus.
- Ein Name ohne Klasse gilt als `unumkehrbar` (A89 unverändert).

### 15.3 Sitzung nach Streamable HTTP (gebaut 18.12.2026)

Das Gateway spricht MCP `2025-06-18`. Ein Server dieser Fassung darf eine Sitzung verlangen. Der Halter führt darum vor jeder Anfrage an
einen Server den Handschlag aus, je Op auf eigenen Verbindungen und ohne Sitzung über die Op hinaus:

1. `POST <pfad>` mit `{"id":1,"jsonrpc":"2.0","method":"initialize","params":{"capabilities":{},"clientInfo":{"name":"werkbank-halter","version":"1"},"protocolVersion":"2025-06-18"}}`.
   Die Antwort (JSON oder SSE, wie bisher) muss `result.protocolVersion` gleich `2025-06-18` tragen, sonst `halter.ziel_fehler`.
   Ein Kopf `mcp-session-id` (1 bis 128 Zeichen `\x21` bis `\x7e`) wird gemerkt; ein anderer Wert ist `halter.ziel_fehler`.
2. `POST <pfad>` mit `{"jsonrpc":"2.0","method":"notifications/initialized"}`; erwartet ein Status 2xx (gewöhnlich 202). Ein
   Körper wird gelesen und verworfen.
3. Die eigentliche Anfrage mit `id` 2 (bei `mcp.liste` je Seite die nächste Zahl: 2, 3, …).
4. Mit gemerkter Sitzung zum Schluss `DELETE <pfad>`; dessen Ausgang ändert die Antwort nicht. Der Halter sendet es auch, wenn
   Schritt 1 eine falsche Fassung meldet oder Schritt 2 oder 3 scheitert.

Ab Schritt 2 trägt jede Anfrage die Köpfe `mcp-protocol-version: 2025-06-18` und, falls gemerkt, `mcp-session-id` (MCP 2025-06-18:
die Sitzungskennung gehört an jede Anfrage nach `initialize`). alt: „Schritt 3 mit den beiden Köpfen“. Ein JSON-RPC-Fehler auf
`initialize` ist wie in Schritt 3 `halter.mcp_fehler` mit der Zahl.

Jeder Schritt trägt den Kopf mit dem Schlüssel. Die Leck-Sperre (Abschnitt 8) gilt für jede Antwort, die herausgeht. Ein Fehler in
Schritt 1 bis 3 ist `halter.ziel_fehler`, ein JSON-RPC-Fehler `halter.mcp_fehler`. Ein Server ohne Sitzung (kein Kopf `mcp-session-id`)
bekommt die Schritte 1 bis 3 ohne `DELETE`. alt: „Bis der Handschlag gebaut ist, sendet der Halter nur Schritt 3 ohne die beiden Köpfe.“

Gebaut in `rust/crates/halter/src/mcp.rs` (`Sitzung`, `aufrufen`, `liste`). Tests: `rust/crates/halter/tests/mcp_sitzung.rs` gegen
einen lokalen Server mit Sitzungspflicht auf eigenem Port (ohne Sitzungskennung und ohne `mcp-protocol-version` antwortet er 400):
Ablauf und Köpfe je Schritt, Server ohne Sitzung, falsche Fassung, ungültige Sitzungskennung, 17. Seite, Leck, JSON-RPC-Fehler. Unter
Linux zusätzlich `hub_liest_die_liste_mit_handschlag` und `liste_mit_schluessel_ist_gesperrt` in `tests/dienst.rs` über den Socket.

### 15.4 Op `mcp.liste` (nur Rolle `hub`; gebaut 18.12.2026)

Der Hub liest `tools/list` bei jedem Sitzungsstart (Vertrag `mcp-hub`, Abschnitt 4). Den Schlüssel hält der Halter, also geht auch
die Liste über ihn.

| Feld | Typ | Grenzen |
|---|---|---|
| `lauf` | Kennung | Lauf, für den der Hub arbeitet |
| `server` | Kennung | muss in `halter.json` stehen |
| `person` | Text | `^ps_[0-9a-f]{32}$`, Pseudonym der Person |

- Der Halter sendet `tools/list` (mit Handschlag, 15.3) und folgt `nextCursor` bis zu 16 Seiten; eine 17. Seite ist
  `halter.ziel_fehler`. Antwort: `werkzeuge`, die Liste der Objekte aus `result.tools` aller Seiten in ihrer Reihenfolge, unverändert.
  Alle Seiten zusammen höchstens 33554432 Byte (RFC 8785 der Listen), sonst `halter.ziel_fehler`. `nextCursor` fehlt, ist `null` oder
  ein Text; ein anderer Typ und ein `result` ohne Liste `tools` sind `halter.ziel_fehler`.
- Nie ein Schein; `schein` ist `halter.schluessel_unbekannt`. Die Stufen 14, 16 und 17 gelten wie bei `mcp.aufruf`, 18 bis 27 nicht.
- Die Klasse eines Werkzeugs nennt die Antwort nicht; sie steht in `werkzeuge` von `halter.json` und bei der Stelle.
- Protokoll wie ein lesender `mcp.aufruf` (Abschnitt 9): Eine gelungene Liste schreibt keine Zeile. Ein Treffer der Leck-Sperre
  schreibt die Journalzeile und die Kettenzeile `halter.leck_gesperrt` mit `op` `mcp.liste` und dem Server als `ziel`.
- Form der Antwort (Schema `$defs/antwort`): `werkzeuge` ist eine Liste von Objekten.
- Fälle: `a-mcp-liste`, `a-mcp-liste-vertreter`, `s07-bruecke-mcp-liste`, `s07-oberflaeche-mcp-liste`, `s08-mcp-liste-schein`,
  `s08-mcp-liste-werkzeug`, `s09-mcp-liste-ohne-lauf`, `s09-mcp-liste-ohne-person`, `s11-mcp-liste-person`,
  `s14-mcp-liste-server-unbekannt`, `s16-mcp-liste-fremder-token`, `s17-mcp-liste-person-falsch`, `o-mcp-liste`,
  `o-mcp-liste-kein-objekt`.

### 15.5 Rollen

Die Rollentabelle (Abschnitt 2.1) führt für `hub` die Op `mcp.liste`: `hub` darf `schluessel.vorhanden`, `mcp.aufruf`, `mcp.liste`.

### 15.6 Offen

1. Erledigt 18.12.2026: Bau von 15.3 und 15.4. alt: „Bau von 15.3 und 15.4 (HTTP-Handschlag, Seiten, neue Op mit Fällen).“
2. Erledigt 18.12.2026: keine eigene Zeile, Leck wie `mcp.aufruf` (15.4). alt: „Die Journal- und Kettenzeile von `mcp.liste`.“
3. Ob der Halter eine Sitzung des Gateways über mehrere Ops halten soll (heute je Op ein Handschlag, hergeleitet: zwei Anfragen mehr je
   Aufruf).

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `agent-workbench` `pi`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
