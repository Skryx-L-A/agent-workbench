# Vertrag: Freigabe-Anker (Fassung 1, Entwurf)

> **Stand 04.12.2026.** Entwurf, kein Bau. Alle Fälle tragen `gebaut: false`. Das Referenzmodell `referenz.py` rechnet
> jede Erwartung nach; es ersetzt keinen Bau. „Gemessen“ nennt eine Messung mit Quelle. „Hergeleitet“ ist nicht gemessen
> und keine Zusage. Was offen ist, steht unter OPEN; Entscheidungen des Orchestrators sind dort mit **Entscheidung** markiert.
>
> **Bau, Schnitt 2 (Linux und macOS), 08.12.2026.** Die drei Programme und der Prüfbefehl laufen unter Linux und macOS; Windows
> endet fail closed. Die Vermerke stehen in Abschnitt 16. Alle Fälle tragen weiter `gebaut: false` (Zusatz zu W3).
>
> **Nachschnitt (Linux und macOS), 10.12.2026.** R1 (Abbruch), OPEN 12, 19, 25 und 26; die Vermerke stehen in Abschnitt 17.
>
> **Konto des Orchestrators (Linux), 14.12.2026.** Der Prüfbefehl prüft die Pflichten 1 bis 3 aus 6.1 (9.4, OPEN 11); die
> Vermerke stehen in Abschnitt 18. Die Härtung nach dem Review des Baus (OPEN 29 bis 31) steht ebenfalls dort.
>
> **Laufender Stand aus der Kette (Linux und macOS), 21.12.2026.** R1: Der Dienst liest den laufenden Stand aus der Kette des
> Ausrollers und prüft ihn gegen die eigenen Scheine (8.6). Die Vermerke stehen in Abschnitt 19. Nachtrag desselben Tages:
> Der Dienst räumt einen Schein erst, wenn er dessen Zeile übernommen hat (8.4, Entscheid des Orchestrators, 21.12.2026).

## Herkunft

Anforderung des Betreibers vom 04.12.2026 für den neuen Stack, übermittelt durch den Orchestrator:

1. Der Freigabe-Anker liegt außerhalb der Schreibreichweite der Agenten. Zum Anker gehören der Menschen-Nachweis, der
   Freigabeschlüssel und die Gegenseite von Hook und Wächter.
2. Der Kern wird nur signiert ausgerollt.
3. Die Bestätigung einer Kernänderung gibt der Orchestrator ohne den Betreiber. Wortlaut des Betreibers: „Du sollst
   Änderungen am Kern selbst bestätigen können, auch ohne mich“.

Grundlage sind ein Entwurf für den alten Stack (Gedanken übernommen, keine Pfade und keine Namen), zwei Nebenbefunde dieses
Entwurfs (N1, N2; Abschnitt 11.3) und ein Sicherheitsreview der Freigabe-Härtung im alten Stack mit den Befunden K1, W1, W2,
W3 und G1. Der Orchestrator hat diese Befunde am 04.12.2026 zu Anforderungen dieses Vertrags erklärt (Abschnitt 5.6).

## Dateien

| Datei | Zweck |
|---|---|
| `README.md` | dieser Vertragstext |
| `referenz.py` | Referenzmodell der Prüfreihenfolgen: Anker-Dienst, Start, Ausroller, Client, Prüfbefehl; Mutanten als Schalter |
| `bau-faelle.py` | Erzeuger: schreibt `faelle/`, `erwartet/` und `mutanten.json`; Erwartungen von Hand, ohne das Modell |
| `pruefen.py` | Prüfer: Paarung, Form, `gebaut: false`, Erwartung gegen Modell, Pflichtfälle, Codes gegen Abschnitt 10, Mutanten gegen Abschnitt 12 |
| `faelle/<name>.json` | ein Fall (Abschnitt 11.1) |
| `erwartet/<name>.json` | die Erwartung dazu |
| `mutanten.json` | der Mutationskatalog (Abschnitt 12) |
| `faelle-ausstehend/<name>.json` | Fälle zum laufenden Stand (8.6), die der Code noch nicht erfüllt: Lage, Erwartung, heutiges Verhalten; kein Prüfer liest sie |
| `einschluss-mac.py` | Messung von OPEN 24 am Mac: Seatbelt-Profil der Werkbank gegen den Ordner des Ankersockets, mit Gegenproben |
| `ankerstamm.schema.json` | JSON Schema (2020-12) der Form des Ankerstamms (3.1, OPEN 12) |
| `ankerstamm-beispiele.json` | Beispiele des Ankerstamms in echter Form, gültig und ungültig; `pruefen.py` prüft sie gegen das Schema, die Tests des Crates gegen den Code |

Aufruf: `python3 -I rust/spec/freigabe-anker/bau-faelle.py`, dann `python3 -I rust/spec/freigabe-anker/pruefen.py`.

## 1. Zweck und Begriffe

Der Anker ist die kleine Menge an Teilen, an der jede Freigabe und jedes Ausrollen des Kerns hängt. Ein Agent kann keinen
dieser Teile schreiben, keinen Schlüssel lesen und keinen Nachweis erzeugen. Alles andere darf er lesen und sehen.

| Begriff | Bedeutung |
|---|---|
| Person | das angemeldete Konto des Menschen; ohne Adminrechte im Betrieb |
| Agent | ein Prozess, den ein Harness startet. Ohne Einschluss läuft er mit allen Rechten der Person |
| Orchestrator | die Sitzung, die Kernstände bestätigt. Sie läuft unter einem **eigenen Konto** (Abschnitt 6.1) |
| Worker | ein Agent, den ein Orchestrator beauftragt. Er läuft nie unter dem Konto des Orchestrators |
| Kern | der installierte Baum des Produkts: alle Programme und Daten des Pakets (Vertrag `paket`), darunter Stelle, Halter, Kern-Dienst, `wb-gate`, Starter und die Teile dieses Ankers |
| Kernstand | ein Paket (deb, MSI oder pkg) mit einer Fassungsnummer `kern_fassung`, die mit jedem Stand steigt |
| Ankerstamm | die root-eigene Datei mit den Vertrauenswurzeln und Schaltern des Ankers (Abschnitt 3.1) |
| Anker-Dienst | das Programm `werkbank-anker` unter einem eigenen Dienstkonto; hält den Freigabeschlüssel und beantwortet den Endpunkt |
| Ausroller | das Programm `werkbank-ausrollen` unter root oder SYSTEM; installiert einen bestätigten Kernstand |
| Bau-Dienst | ein Dienst auf dem Bauhost unter eigenem Konto; baut vom Hauptzweig und signiert den Bauschein (Abschnitt 7.2) |
| Bauschein | signierte Aussage des Bau-Dienstes: dieses Paket entstand aus dieser Quelle des Hauptzweigs, mit grünem Gesamtlauf |
| Ausrollschein | signierte Aussage des Anker-Dienstes: dieser Kernstand ist bestätigt und darf ab einer Zeit ausgerollt werden |
| Freigabeschlüssel | die Schlüssel des Anker-Dienstes: Ed25519 für Ausrollscheine und der Schlüssel, unter dem er Freigaben hält |
| Menschen-Nachweis | eine Signatur eines eingetragenen Geräts mit Anwesenheit und Prüfung des Menschen (Abschnitt 5) |
| Hook | ein Programm, das ein Harness vor einem Werkzeugaufruf startet, hier `wb-gate` (Vertrag `gate`) |
| Wächter | jedes andere Prüfprogramm außerhalb des Harness, das eine Freigabe einlöst, etwa das Push-Modul des Export-Tors (Vertrag `export-tor`) |
| Endpunkt | Unix-Socket oder Named Pipe des Anker-Dienstes mit Prüfung des Besitzers in beide Richtungen |

## 2. Bedrohungsmodell

**Angreifer A1, der Agent als Person.** Er schreibt ins Repository, in alle Worktrees, in das Heim der Person und in jeden
Ordner, den die Person schreibt. Er setzt `PATH`, `LD_PRELOAD`, `DYLD_INSERT_LIBRARIES` und jede andere Variable seiner
Prozesse. Er legt Dateien und Verweise an, wo die Person es darf. Er startet Programme der Person, sendet synthetische
Eingaben an die Oberfläche der Person (Bedienungshilfen, `SendInput`, X11) und liest die Leerlaufzeit der Eingabegeräte.
Er pusht mit den Schlüsseln der Person. Er kennt jedes Kennwort nicht, das die Person nicht in einer Datei ablegt.

**Angreifer A2, der Worker im Einschluss.** Er kann weniger als A1. Was gegen A1 hält, hält gegen A2.

**Angreifer A3, eine andere Sitzung der Person.** Sie ist A1.

**Angreifer A4, der überredete Orchestrator.** Er läuft unter dem Konto des Orchestrators und folgt Text, den A1 schreibt
(Aufträge, Ergebnisse, Nachrichten). Der Anker kann A4 nicht von einem echten Orchestrator unterscheiden. Er begrenzt A4 auf
das, was der Orchestrator darf (Abschnitt 6.3), und macht jede Handlung in der Kette sichtbar.

**Was ein Agent nie erreichen darf (Zusagen Z1 bis Z7):**

| Zusage | Inhalt |
|---|---|
| Z1 | Er ändert keinen Teil des Ankers: Ankerstamm, Programme, Endpunkt, Schlüsselablage, Zustand, Kette |
| Z2 | Er liest keinen Freigabeschlüssel und keinen Bau-Schlüssel, und er erhält keine Signatur mit ihnen für eigenen Inhalt |
| Z3 | Er erzeugt keinen Menschen-Nachweis |
| Z4 | Er bestätigt keinen Kernstand und erteilt keine Freigabe, außer über den Orchestrator in dessen Grenzen |
| Z5 | Er bringt keinen Kernstand in den Kern, der nicht vom Hauptzweig gebaut, vom Bau-Dienst signiert und bestätigt ist |
| Z6 | Er setzt den Kern nicht auf eine ältere Fassung zurück, außer über den Rückweg von Abschnitt 7.5 |
| Z7 | Er lenkt kein Programm des Ankers auf ein eigenes Werkzeug um, weder über `PATH` noch über eine Datei im Heim noch über die Umgebung |

**Was er sehen darf:** den Ankerstamm (er enthält kein Geheimnis), die Kette, den Stand des Kerns (`kern.stand`), die
Ausgaben aller Programme des Ankers. Er darf den Endpunkt aufrufen. Er darf Freigaben prüfen lassen und damit verbrauchen
(OPEN 9).

**Grenzen, die dieser Vertrag nicht schließt:**
- A4. Der Anker prüft das gemessene Konto, nicht die Absicht. Abhilfe ist nur Sichtbarkeit (Kette, Wartefrist) und die
  Grenze der Befugnis (Abschnitt 6.3).
- Ein Admin-Zeitstempel. Läuft `sudo` in einem Terminal, in das ein Agent schreibt, erbt der Agent den Zeitstempel. Die
  Ersteinrichtung (Abschnitt 7.7) läuft darum in einem Terminal ohne Agenten und endet mit `sudo -k`.
- Ein Harness, dessen Programm im Heim liegt, umgeht jeden Hook (Abschnitt 9.2, Code `anker.harness_ungebunden`).

## 3. Bestandteile je System

### 3.1 Ankerstamm

Der Ankerstamm liegt an genau einem festen Ort je System (Tabellen 3.3 bis 3.5). Kein Programm des Ankers liest ihn aus dem
Heim, aus einer Umgebungsvariable oder aus einem Argument. Ein Ankerstamm im Heim ist wirkungslos (Fälle
`heim-stamm-gefaelscht-dienst`, `ausroller-heim-stamm-gefaelscht`).

Felder (geschlossene Form, strenges JSON wie im Halter-Vertrag, höchstens 1 MiB):

| Feld | Inhalt |
|---|---|
| `fassung` | genau `1` |
| `plattform` | `linux`, `windows` oder `macos` |
| `hauptzweig` | Name des Zweigs, von dem der Bau-Dienst baut |
| `anker_konto` | Konto des Anker-Dienstes; nie root, SYSTEM, Administratoren oder die Person |
| `orchestrator_konto` | Konto des Orchestrators; nie root, SYSTEM, Administratoren, die Person oder `anker_konto` |
| `orchestrator_bestaetigt` | `true`: der Orchestrator bestätigt ohne Menschen; `false`: jede Bestätigung braucht einen Nachweis |
| `orchestrator_arten` | Arten von Freigaben, die der Orchestrator allein erteilt |
| `freigabe_arten` | alle Arten, die der Anker kennt |
| `schluessel.bau` | Kennungen (`kid`) und öffentliche Schlüssel des Bau-Dienstes |
| `schluessel.anker` | Kennungen und öffentliche Schlüssel des Anker-Dienstes |
| `geraete` | eingetragene Geräte: Kennung, öffentlicher Schlüssel, Pseudonym der Person `^ps_[0-9a-f]{32}$` |
| `gesperrt` | sha256 von Paketen, die nie ausgerollt werden |
| `wartefrist_ms` | Zeit zwischen Bestätigung und frühestem Ausrollen (Entscheidung E4) |
| `schein_frist_ms` | Gültigkeit eines Ausrollscheins nach dem Ende der Wartefrist; Vorgabe 900000 |
| `rp_id` | Kennung der Gegenstelle (WebAuthn `rpId`), an die jedes Gerät gebunden ist (Abschnitt 5.3); nicht leer |
| `origin` | eingetragener Ursprung der Brücke (WebAuthn `origin`); nicht leer |

Der Ankerstamm enthält kein Geheimnis. Ungültig ist er auch, wenn eine Konto-Regel der Tabelle verletzt ist
(`anker.stamm_ungueltig`). Für die Konto-Regeln trennt der Kern zwei Fragen (Befund M1 des Plattform-Reviews, Entscheid des
Vertragsinhabers vom 10.12.2026): Für die Rechte zählt ein unklares Konto als `andere`, das ist dort die strengere Wahl. Für
`anker_konto` und `orchestrator_konto` ist ein Konto nur frei, wenn es in der Kontendatenbank steht und `andere` ist; ein Name
ohne Eintrag, auch die Form `uid:<n>`, ist nicht frei. Unter Linux zählen auch die Gruppen `root` und `adm` als Admin. Rechte
außerhalb der Gruppen (`sudoers`, polkit, `doas`) kann der Kern nicht sicher lesen. Pflicht der Einrichtung (Schnitt 3) ist
darum, vor dem Schreiben des Ankerstamms zu prüfen, dass keines der beiden Konten über solche Rechte root werden kann
(Messung OPEN 23). Ebenso ungültig ist er (Befunde N1, N2 und M4 des Sicherheitsreviews von Schnitt 1,
Entscheid des Vertragsinhabers vom 08.12.2026), wenn

- `rp_id` oder `origin` fehlt oder leer ist,
- eine Zahl größer als 2^53 − 1 ist (RFC 8785 schreibt Zahlen als Double; darüber teilen sich zwei Zahlen eine Form),
- eine Kennung (`kid` oder Kennung eines Geräts) leer ist,
- derselbe öffentliche Schlüssel an zwei Stellen steht: in zwei Rollen (`schluessel.bau`, `schluessel.anker`, `geraete`)
  oder unter zwei Kennungen,
- `orchestrator_arten` eine Art nennt, die nicht in `freigabe_arten` steht.

### 3.2 Regeln für Rechte

**R-ROOT** (Ankerstamm, Programme des Kerns, Hook-Programm, Regeldatei des Hooks, Eintrag des Hooks, Harness-Programm):
Besitzer ist root (Linux, macOS) oder SYSTEM oder die Gruppe Administratoren (Windows). Nur diese Konten schreiben. Der Pfad
ist kein Verweis. Jeder Vorfahr bis zur Wurzel ist ein Ordner, kein Verweis, gehört root oder SYSTEM oder Administratoren und
ist für niemanden sonst schreibbar (wie Halter-Vertrag 2.3a, Nachtrag H5).

**R-DIENST** (Schlüsselablage und Zustand des Anker-Dienstes): Besitzer ist das Dienstkonto, nur es liest und schreibt, kein
Verweis, Vorfahren nach R-ROOT. Unter Linux und macOS Ordner genau 0700 und Dateien genau 0600 (Vertrag
`mutationskatalog`, Teil B). Unter Windows eine geschützte DACL mit genau einem nicht vererbten Eintrag für das Dienstkonto
(Muster `winsys::eigen_anlegen` im Halter-Vertrag 2.2).

**Kette des Anker-Dienstes:** Besitzer ist das Dienstkonto, nur es schreibt, kein Verweis, Vorfahren nach R-ROOT. Lesen darf
jedes Konto. Unter Linux und macOS Ordner 0700 oder 0755, Dateien 0600 oder 0644.

Der Anker-Dienst prüft beim Start R-ROOT für den Ankerstamm, R-DIENST für Schlüsselablage und Zustand und die Regel der Kette
für die Kette, jeweils für den Ordner und jede Datei und jeden Ordner darin (Abschnitt 8.2, Schritte 5 und 6). Der Ausroller
prüft R-ROOT bei jedem Lauf (Abschnitt 7.4).

Änderung vom 08.12.2026 (Befund N4 des Sicherheitsreviews von Schnitt 1, Entscheid des Vertragsinhabers): Die Kette war bis
dahin unter R-DIENST genannt; Schnitt 2 schreibt sie lesbar (0644). Vorher stand hier: „**R-DIENST** (Schlüsselablage, Zustand
und Kette des Anker-Dienstes): Besitzer ist das Dienstkonto, nur es liest und schreibt, kein Verweis, Vorfahren nach R-ROOT.
[…] Der Anker-Dienst prüft beide Regeln beim Start, der Ausroller prüft R-ROOT bei jedem Lauf (Abschnitte 7.4 und 8.2).“

### 3.3 Linux

| Teil | Ort | Besitzer, Rechte |
|---|---|---|
| Ankerstamm | `/etc/werkbank/anker/stamm.json` | `root:root` 0644, Ordner 0755, R-ROOT |
| Anker-Dienst | `/usr/lib/werkbank/werkbank-anker`, System-Einheit `werkbank-anker.service` mit `User=wb-anker`, `ProtectHome=yes`, `NoNewPrivileges=yes` | Programm `root:root` 0755 |
| Dienstkonto | Systemnutzer `wb-anker`, ohne Shell, ohne Heim, in keiner Gruppe der Person | – |
| Schlüsselablage | `/var/lib/werkbank-anker/geheim/` | `wb-anker` 0700, Dateien 0600, R-DIENST |
| Zustand, Kette | `/var/lib/werkbank-anker/zustand/`, `/var/lib/werkbank-anker/protokoll/` | `wb-anker` 0700, Kette 0644 lesbar |
| Eingang | `/var/lib/werkbank-anker/eingang/` | `wb-anker`, Schreibrecht nur für `orchestrator_konto` über eine ACL; die Person schreibt nie |
| Endpunkt | `/run/werkbank-anker/anker.sock` (`RuntimeDirectory=` der Einheit) | Ordner `wb-anker` 0755, Socket 0666 |
| Ausroller | `/usr/lib/werkbank/werkbank-ausrollen`, System-Einheit `werkbank-ausrollen.service` (`Type=oneshot`, root), gestartet von `werkbank-ausrollen.path` auf `/var/lib/werkbank-anker/ausrollen/schein.json` | Zustand `/var/lib/werkbank-ausrollen/` root 0700 |
| Rückmeldung | `/var/lib/werkbank-anker/rueckmeldung/stand.json` (8.4), Kette des Ausrollers in `…/rueckmeldung/protokoll/` (8.6) | Ordner root 0755, Dateien root 0644 |
| Kern | `/usr/lib/werkbank/` und die übrigen Orte des Pakets | `root:root`, Paketvertrag, Abschnitt „Bestandteile“ |

Eine System-Einheit erbt keine Umgebung des Auslösers. Die Person startet sie nicht (polkit), sie löst sie nur über eine
Datei aus, die nur `wb-anker` schreibt.

### 3.4 Windows

| Teil | Ort | Besitzer, Rechte |
|---|---|---|
| Ankerstamm | `%ProgramData%\agent-workbench\anker\stamm.json` | Besitzer Administratoren; geschützte DACL: SYSTEM und Administratoren Vollzugriff, `NT SERVICE\wb-anker` und angemeldete Benutzer Lesen; R-ROOT |
| Anker-Dienst | `<Installationsordner>\bin\wb-anker.exe`, Dienst `wb-anker` unter dem virtuellen Konto `NT SERVICE\wb-anker`, nur `SeChangeNotifyPrivilege` | Programm wie jedes Programm der MSI |
| Schlüsselablage | `%ProgramData%\agent-workbench\anker\geheim\` | Besitzer `NT SERVICE\wb-anker`, ein Eintrag, R-DIENST |
| Zustand, Kette, Eingang | `%ProgramData%\agent-workbench\anker\zustand\`, `…\protokoll\`, `…\eingang\` | wie Schlüsselablage; Eingang zusätzlich Schreiben für die SID von `orchestrator_konto` |
| Endpunkt | `\\.\pipe\wb-anker`, `FILE_FLAG_FIRST_PIPE_INSTANCE`, `PIPE_REJECT_REMOTE_CLIENTS` | Besitzer `NT SERVICE\wb-anker`; DACL: Dienst und SYSTEM Vollzugriff, angemeldete Benutzer Lesen und Schreiben ohne `FILE_CREATE_PIPE_INSTANCE`; keine ACE für `ALL APPLICATION PACKAGES` oder eine AppContainer-SID |
| Ausroller | `<Installationsordner>\bin\wb-ausrollen.exe`, Dienst `wb-ausrollen` unter LocalSystem, Start nach Bedarf; nur `NT SERVICE\wb-anker` hat `SERVICE_START` | Zustand `%ProgramData%\agent-workbench\ausrollen\`, nur SYSTEM |
| Rückmeldung | `%ProgramData%\agent-workbench\anker\rueckmeldung\stand.json` (8.4), Kette des Ausrollers in `…\rueckmeldung\protokoll\` (8.6; Windows folgt mit seinem Schnitt) | Besitzer SYSTEM; `NT SERVICE\wb-anker` Lesen |
| Kern | `ProgramFiles64Folder\agent-workbench\` (Paketvertrag, Teil B) | wie von der MSI gesetzt; R-ROOT |

`<Installationsordner>` ist der Ordner der MSI. `%SystemRoot%` liest der Ausroller aus der Registry, nie aus der Umgebung.

### 3.5 macOS

| Teil | Ort | Besitzer, Rechte |
|---|---|---|
| Ankerstamm | `/Library/Werkbank/anker/stamm.json` | `root:wheel` 0644, R-ROOT |
| Anker-Dienst | `/Library/Werkbank/bin/werkbank-anker`, launchd-Daemon `/Library/LaunchDaemons/werkbank.anker.plist` mit `UserName` `_wbanker` | Programm und Plist `root:wheel` |
| Dienstkonto | `_wbanker`, Systemkonto mit Kennung unter 500, Shell `/usr/bin/false`, versteckt, nicht in `admin` | – |
| Schlüsselablage | `/Library/Werkbank/anker-geheim/` | `_wbanker` 0700, Dateien 0600, R-DIENST |
| Zustand, Kette, Eingang | `/Library/Werkbank/anker-zustand/` mit `protokoll/`, `eingang/`, `ausrollen/` | `_wbanker` 0700; Eingang mit ACL-Schreibrecht für `orchestrator_konto` |
| Endpunkt | `/var/run/werkbank-anker/anker.sock` | Ordner `_wbanker` 0755, Socket 0666 |
| Ausroller | `/Library/Werkbank/bin/werkbank-ausrollen`, launchd-Daemon unter root mit `WatchPaths` auf `ausrollen/schein.json` | Zustand `/Library/Werkbank/ausrollen/` root 0700 |
| Rückmeldung | `/Library/Werkbank/anker-zustand/rueckmeldung/stand.json` (8.4), Kette des Ausrollers in `…/rueckmeldung/protokoll/` (8.6) | Ordner root 0755, Dateien root 0644 |
| Kern | `/Library/Werkbank/` (Paketvertrag, macOS) | `root:wheel`, R-ROOT |

Messung aus dem Vorentwurf (alter Stack, 04.12.2026, `ls -ld`): `/Library` und `/Library/LaunchDaemons` gehören root und
sind für die Gruppe `admin` nicht schreibbar; die Person ist in `admin`. Ein Agent als Person schreibt dort ohne `sudo` also
nicht. Gemessen ist auch: Programme unter `/opt/homebrew` und in `/Applications` gehören dort der Person. Kein Programm des
Ankers ruft darum ein Werkzeug aus diesen Orten (Abschnitt 4).

### 3.6 Der Freigabeschlüssel und wie Hook und Wächter ihn erreichen

- Der Freigabeschlüssel liegt nur in der Schlüsselablage des Anker-Dienstes. Kein anderes Programm liest ihn. Er geht nie
  über den Endpunkt, nie in die Kette, nie in eine Antwort.
- Hook und Wächter erreichen ihn nie als Datei. Sie fragen den Anker-Dienst über den Endpunkt mit `freigabe.pruefen`
  (Abschnitt 9.1). Die Antwort ist nur `gilt` oder eine Ablehnung.
- Vor dem ersten Byte prüft der Client den Besitzer des Endpunkts: unter Linux die Kennung aus `SO_PEERCRED` des Servers,
  unter macOS aus `LOCAL_PEERCRED`, je gleich der Kennung von `anker_konto`; unter Windows den Besitzer der Pipe-Instanz
  (`GetSecurityInfo`) gleich der SID von `NT SERVICE\wb-anker`. Sonst `anker.dienst_unecht` (Fall `client-dienst-unecht`).
- Unter Linux und macOS misst der Dienst am eigenen Socket nur das Konto des Peers (Entscheid des Orchestrators vom
  08.12.2026, Abschnitt 16), nicht den Einschluss. Pflicht jedes Einschlussprofils der Werkbank ist darum, dass kein Prozess
  im Einschluss den Ordner des Sockets erreicht (`/run/werkbank-anker`, `/var/run/werkbank-anker`). Der Kern baut keine
  Prüfung des Namensraums (Befund M3 des Plattform-Reviews, Entscheid des Vertragsinhabers vom 10.12.2026; Messung OPEN 24).
  Ein Hook im Einschluss fragt den Anker darum nie; dort gilt Vertrag `gate`, Abschnitt 1: kein Socket, nur Ablehnen. Ein
  Peer, den eine Plattform als eingeschlossen meldet, wird abgewiesen (`anker.peer`). Unter Windows gilt der vorige Text,
  bis dessen Schnitt entscheidet. Vorher stand hier: „Der Dienst misst den Peer über `peerkanal` (Konto, Einschluss:
  Sandbox, AppContainer, eingeschränktes Token). Ein Peer im Einschluss wird abgewiesen (`anker.peer`).“
- Der Schlüssel des Nachweises `h1` (Vertrag `stelle`, Abschnitt 6) ist **kein** Freigabeschlüssel dieses Ankers. Er
  liegt unter Linux und macOS in Fassung 1 bei Prozessen der Person und ist für A1 lesbar (OPEN 4).

## 4. Werkzeugaufrufe ohne PATH (Nebenbefund N1)

Im alten Stack rief der geschützte Teil seine Werkzeuge über `PATH` aus einem Ordner der Person, und eine Datei im Heim
konnte die Pfade umlenken. Für den Anker gilt:

1. Jedes Programm, das ein Teil des Ankers startet, hat einen festen absoluten Pfad im Quelltext: der Installer
   (`/usr/bin/dpkg`, `%SystemRoot%\System32\msiexec.exe` mit `%SystemRoot%` aus der Registry, `/usr/sbin/installer`) und
   die Nachprüfung (`/usr/bin/werkbank-pruefen`, `/Library/Werkbank/bin/werkbank-pruefen`, unter Windows OPEN 3).
2. Die Umgebung des gestarteten Programms ist fest: Linux `LANG=C.UTF-8` und `PATH=/usr/sbin:/usr/bin:/sbin:/bin`;
   macOS `LANG=C` und `PATH=/usr/bin:/bin:/usr/sbin:/sbin`; Windows nur `SystemRoot`. Nichts kommt aus der Umgebung des
   Auslösers.
3. Keine Konfiguration im Heim, keine Umgebungsvariable und kein Argument ändert einen dieser Pfade.
4. Der Hook steht im Eintrag des Harness mit absolutem Pfad im Kern. Ein Befehlsname ohne Pfad ist
   `anker.hook_ungebunden` (Abschnitt 9.4).

Fälle: `ausroller-eigener-path`, `ausroller-konfig-umlenkung`, `ausroller-umgebung-des-ausloesers`,
`pruefbefehl-hook-ohne-pfad`. Mutanten M-A7, M-A8, M-A31, M-A32.

## 5. Menschen-Nachweis

### 5.1 Quelle

Als Mensch gilt am Anker nur die Klasse `geraet`: eine Signatur eines eingetragenen Authentifikators über eine Herausforderung
des Anker-Dienstes, mit den Flags **UP** (Anwesenheit: Berührung oder Biometrie am Gerät) und **UV** (Prüfung: PIN oder
Biometrie, vom Gerät geprüft). Zugelassene Geräte:

| System | Gerät |
|---|---|
| macOS | Schlüssel in der Secure Enclave mit Zugriffsregel Anwesenheit (Touch ID), über WebAuthn der Plattform |
| Windows | Windows Hello mit Schlüssel im TPM, über WebAuthn der Plattform |
| Linux | FIDO2-Schlüssel am USB mit Berührung und PIN |
| alle | ein gekoppeltes Mobilgerät mit Schlüssel im sicheren Element und Biometrie (Vorbild Gerätesignatur in Vertrag `stelle`, Abschnitt 6, „später“) |

Die Signatur folgt WebAuthn (Assertion mit `authenticatorData`, `clientDataJSON`, Signatur; ES256 oder EdDSA). Die
Herausforderung ist sha256 über RFC 8785 von `{"art", "bezug", "nonce"}` (Abschnitt 5.3). Jede Assertion ist an den Anker
gebunden: Die Bytes 0 bis 31 von `authenticatorData` (rpIdHash) sind sha256 von `rp_id` aus dem Ankerstamm, `origin` in
`clientDataJSON` ist `origin` aus dem Ankerstamm, und `crossOrigin` fehlt oder ist `false` (WebAuthn Level 2, Abschnitt 7.2;
Befund M4 des Sicherheitsreviews von Schnitt 1).

### 5.2 Warum ein Agent ihn nicht erzeugen kann

- Der private Schlüssel liegt im Gerät und lässt sich nicht ausführen oder kopieren (hergeleitet aus den Eigenschaften der
  Geräte; Außentests `x1-*`).
- UP und UV setzt das Gerät selbst nach einem Ereignis an seinem eigenen Sensor oder seiner eigenen PIN-Prüfung. Der Weg führt
  nicht über die Eingabeschlange des Betriebssystems. Eine synthetische Taste, ein AXPress oder ein `SendInput` erreicht ihn
  nicht (hergeleitet; Außentest `x1-nachweis-ohne-mensch-windows`).
- Der Zähler des Geräts steigt mit jeder Signatur. Eine kopierte Antwort scheitert (Fall `bestaetigen-nachweis-zaehler-alt`).

### 5.3 Prüfung (eine Prüfung für jeden Weg)

Jeder Vorgang mit Nachweis (`kern.bestaetigen`, `kern.zurueck`, `kern.abbrechen`, `freigabe.erteilen`) ruft dieselbe
Funktion. Es gibt keine zweite, schwächere Prüfung (Fall `zurueck-nachweis-klick`, Mutant M-A36). Reihenfolge:

1. Klasse nicht `geraet`: `anker.nachweis_klasse`.
2. Gerät nicht im Ankerstamm, oder die Signatur stammt nicht von ihm, oder die Assertion ist nicht an den Anker gebunden
   (rpIdHash ungleich sha256 von `rp_id`, `origin` ungleich dem Ankerstamm, `crossOrigin` wahr; Abschnitt 5.1):
   `anker.nachweis_ungueltig`.
3. Die signierte Herausforderung ist nicht genau `{"art": <Vorgang>, "bezug": <Bezug>, "nonce": <nonce>}`, mit dem Bezug,
   den der Anker selbst rechnet (bei `kern.bestaetigen` die sha256 des Pakets im Eingang): `anker.nachweis_ungueltig`.
4. UP oder UV fehlt: `anker.nachweis_ungueltig`.
5. Zähler nicht größer als der gespeicherte: `anker.nachweis_ungueltig`. Ein Gerät, das immer den Zähler 0 meldet, gilt damit
   nie (fail closed; OPEN R3).
6. Nonce schon verbraucht: `anker.nachweis_verbraucht`.
7. Nonce nicht vom Anker ausgestellt, oder für einen anderen Vorgang oder Bezug ausgestellt: `anker.nachweis_ungueltig`.
8. Ausstellzeit in der Zukunft: `anker.nachweis_ungueltig`.
9. Seit der Ausstellung weniger als 1000 ms: `anker.nachweis_zu_schnell`. Genau 1000 ms gilt.
10. Seit der Ausstellung mehr als 60000 ms: `anker.nachweis_abgelaufen`.
11. Sonst gilt der Nachweis. Die Nonce ist verbraucht, der Zähler gespeichert. Ergebnis ist das Pseudonym des Geräts.

Die Nonce stellt nur der Anker aus, mit `nachweis.anfordern` für genau einen Vorgang und einen Bezug (Abschnitt 8.3). Die
Brücke zeigt den Bezug an, bevor sie die Nonce anfordert.

### 5.4 Eintragen eines Geräts

Ein Gerät trägt nur ein Admin in den Ankerstamm ein (Abschnitt 6.3, M1). Das Eintragen ist ein Schritt der Ersteinrichtung
oder ein eigener Admin-Schritt mit derselben Regel wie 7.7 (Terminal ohne Agenten). Entscheidung E7.

### 5.5 Klick in der Ansicht

Die Klasse `klick` (Nachweis `h1` der Stelle: „Klick in der Ansicht mit gültigem Token der Brücke“) gilt am Anker **nie**
(`anker.nachweis_klasse`). Grund: Unter A1 kann ein Agent die Oberfläche der Person bedienen; der Review des alten Stacks hat
genau das als Weg gezeigt (K1). Es gibt keinen Rückgriff vom Gerät auf den Klick, auch nicht, wenn kein Gerät eingetragen ist.
Dann gibt es am Anker keinen Menschen-Nachweis, und alles, was einen braucht, geht nur über den Admin-Weg (Abschnitt 7.7).

### 5.6 Befunde des Reviews der Freigabe-Härtung (Nachtrag, Entscheid des Orchestrators, 04.12.2026)

Der Review fand im alten Stack, dass ein Klick oder eine Taste der Person als Nachweis eines anderen Knopfs zählte. Jede
Oberfläche, die im neuen Stack einen Nachweis anfordert oder eine Handlung als `mensch` markiert, folgt den Pflichtpunkten
unten. Am Anker selbst sind sie durch Abschnitt 5.3 erzwungen.

| Pflichtpunkt | Am Anker | In der Oberfläche (Brücke, Ansicht) |
|---|---|---|
| Bindung der Bestätigung an das Ziel | Die Nonce gilt nur für den Vorgang und den Bezug, für den sie ausgestellt wurde (5.3, Schritt 7; Fälle `bestaetigen-nachweis-falsches-ziel`, `-andere-art`; M-A34) | Ein Eingabeereignis zählt nur für das Bedienelement, das es trägt: Maus nur ein Loslassen im Rahmen dieses Knopfs in seinem Fenster, Tastatur nur ein Drücken genau des Kürzels dieses Knopfs ohne Wiederholung |
| Wasserzeichen | Jede Nonce gilt einmal (Schritt 6); der Zähler des Geräts steigt (Schritt 5) | Jedes Ereignis mit einem Zeitstempel bis zum zuletzt verbrauchten gilt als verbraucht; Loslassen einer Taste und Drücken der Maus lösen nie aus |
| Kein Rückgriff auf einen schwächeren Weg | `klick` gilt nie (5.5); ohne Gerät kein Nachweis | Kein Rückgriff auf ein „zuletzt gesehenes“ Ereignis; zählt nur das Ereignis, das die Handlung synchron trägt |
| Kurzes Höchstalter | Herausforderung höchstens 60000 ms alt, keine Ausstellzeit in der Zukunft (Schritte 8 und 10; M-A33) | Ereignis höchstens 150 ms alt, Zeitstempel in der Zukunft gelten nicht |
| Mindest-Sichtbarkeit | Antwort frühestens 1000 ms nach der Ausstellung (Schritt 9; M-A35) | Eine Zeile mit Bestätigung nimmt erst an, wenn sie mindestens 1000 ms unverändert sichtbar war; rückt eine andere Zeile nach, beginnt die Zeit neu |
| Jeder Weg durch dieselbe Prüfung | Eine Funktion für alle vier Vorgänge (5.3; M-A36) | Jede Handlung, die als `mensch` zählt, geht durch dieselbe Eingabeprüfung: Freigabe, Antwort auf eine Frage eines Agenten, Rechte eines Agenten, Abnahme eines Skills, jede lockernde Einstellung |
| Abnahme mit echter Eingabe | Außentests `abnahme-echte-eingabe-*` mit echtem Gerät und Menschen; kein Fall wird `gebaut: true`, bevor sie bestanden sind | wie links, dazu je Eingabeart (Klick, Tippen auf dem Trackpad, Kürzel, Menü mit der Maus) eine Messung der Felder am gebauten Programm |

Je Befund:

| Befund | Inhalt (kurz) | Wie der Anker ihn schließt oder warum er offen bleibt |
|---|---|---|
| K1 kritisch | geprüftes Ereignis nicht an den Knopf gebunden; zweites Ereignis desselben Drucks blieb gültig; nachrückende Zeile | Geschlossen für den Anker: Er wertet kein Ereignis der Eingabeschlange, sondern nur eine Gerätesignatur über eine Herausforderung, die an Vorgang und Bezug gebunden ist (5.3). Die nachrückende Zeile scheitert, weil die Nonce der ersten Zeile nicht für den Bezug der zweiten gilt. Für die Klasse `klick` der Stelle bleibt K1 offen, bis die Oberfläche die Pflichtpunkte oben erfüllt (OPEN 4) |
| W1 wichtig | Handlungen außerhalb der Freigabe (Antworten, Rechte, Skills, Stopp) galten ohne Prüfung als Mensch | Für den Anker gibt es keine solche Handlung: Jeder Vorgang mit Mensch läuft über 5.3. Für den Kern-Dienst bleibt die Pflicht „jeder Weg durch dieselbe Prüfung“ (Tabelle oben); Abstimmung mit Vertrag `zustandskern` (R11 Absender) und `seite` (OPEN 4) |
| W2 wichtig | lockernde Einstellungen ohne geprüften Dialog | Für den Anker: Ankerstamm und Schalter ändert nur ein Admin (6.3, M1); kein Vorgang des Endpunkts lockert etwas. Für die Einstellungen des Produkts gilt die Pflicht der Tabelle; Vertrag `regelebenen` regelt die Richtung „nur strenger“ für Personen. Offen für die Oberfläche (OPEN 4) |
| W3 wichtig | Grundannahme über echte Eingaben nie gemessen | Abnahmeschritt mit echter Hardware-Eingabe als Pflicht vor `gebaut: true` (Außentests `abnahme-echte-eingabe-macos`, `-windows`, `-linux`). Was nicht gemessen ist, bleibt `nicht gemessen` |
| G1 gering | Quellzustand und PID eines Ereignisses tragen keine Unterscheidung | Der Anker liest keine Felder eines Eingabeereignisses. Für die Oberfläche: Eine Messung der Felder ersetzt nie den Gerätenachweis; sie dient nur der Klasse `klick` und ist dort nur Bremse |

Hergeleitet, nicht gemessen: dass ein Agent mit Recht für Bedienungshilfen das Gerät nicht bedienen kann. Das prüfen die
Außentests `x1-*` und die Abnahme.

### 5.7 Keine SSH-Sitzung als Mensch (Entscheid des Betreibers, 10.12.2026)

Ein Agent kann sich im Produkt nie über SSH als Mensch ausgeben. Eine SSH-Sitzung ist kein Menschen-Nachweis. Das gilt auch
mit Pseudoterminal und auch dann, wenn sie von einer anderen Maschine des Betriebs kommt.

Grund: Ein Agent mit SSH-Schlüssel für eine Maschine des Betriebs bekommt dort mit `ssh -tt` ein steuerndes Terminal. In der
Ahnenreihe steht dann kein Agent. Kein Merkmal des Terminals unterscheidet ihn von der Person; im alten Stack zählte genau
dieser Weg als Mensch (gemessen am 10.12.2026).

Es gibt darum keine Klasse für ein Terminal, eine Sitzung oder eine Netzadresse. Ein Nachweis der Klasse `ssh` endet wie jede
Klasse außer `geraet` mit `anker.nachweis_klasse` (5.3, Schritt 1; Fall `bestaetigen-nachweis-ssh`, Mutant M-A51).

Dasselbe gilt für jeden Weg, der im Produkt eine Handlung als `mensch` markiert (5.6, „Jeder Weg durch dieselbe Prüfung“).
Kein Teil des Produkts leitet den Menschen aus einer Anmeldung über SSH, aus einem Terminal oder aus der Adresse der
Gegenstelle ab.

## 6. Bestätigung durch den Orchestrator

### 6.1 Wie sich der Orchestrator ausweist

Der Orchestrator läuft unter einem **eigenen Konto des Betriebssystems** (`orchestrator_konto`). Der Anker-Dienst misst das
Konto des Peers am Endpunkt über `peerkanal`. Kein Feld der Anfrage nennt den Aufrufer; ein solches Feld macht die Anfrage
ungültig (Fall `bestaetigen-feld-aufrufer`). Daraus folgt:

- Ein Worker läuft als Person oder im Einschluss. Er kann das Konto des Orchestrators nicht annehmen, weil er kein Kennwort und
  keinen Schlüssel dafür hat (Außentest `x2-konto-nicht-annehmbar`).
- Eine andere Sitzung der Person ist A1 und gilt nicht als Orchestrator.
- Ein Prozess des Orchestrator-Kontos im Einschluss gilt nicht (`anker.peer`).

Pflichten für das Konto (OPEN 11). Die Pflichten 1 bis 3 prüft der Prüfbefehl unter Linux (9.4, Entscheid des
Vertragsinhabers vom 14.12.2026). Unter macOS und Windows meldet er für sie `anker.konto_nicht_gebaut`, nie Grün. Die Pflichten
4 bis 6 bleiben Regel; kein Programm prüft sie.
1. Nicht in `admin`, `sudo`, `wheel` oder Administratoren. Vom Prüfbefehl geprüft unter Linux (`anker.konto_admin`).
2. Kein Schlüssel und kein Kennwort des Kontos liegt in einem Ordner, den die Person liest. Vom Prüfbefehl geprüft unter
   Linux für das Heim des Kontos (`anker.konto_lesbar`).
3. Die Person hat kein Schreibrecht auf Sitzungen, Sockets, tmux-Server oder Eingaben des Kontos. Vom Prüfbefehl geprüft
   unter Linux für den Laufordner des Kontos und den Eingang (`anker.konto_schreibbar`); tmux nur, wenn sein Server im
   Laufordner liegt (9.4).
4. Der Orchestrator startet Worker nur über den Kern-Dienst, nie unter seinem eigenen Konto.
5. Der Orchestrator führt kein Programm aus einem Worktree unter seinem Konto aus. Gesamtläufe laufen beim Bau-Dienst.
6. Alle Sitzungen unter diesem Konto gelten gleich. Wer mehrere Orchestratoren betreibt, betreibt sie bewusst unter einem Konto.

Vorher stand hier: „Pflichten für das Konto (Regel, vom Prüfbefehl nicht geprüft; OPEN 11):“, und die Pflichten 1 bis 3
standen ohne Vermerk zum Prüfbefehl.

### 6.2 Berechtigung eines Vorgangs

Reihenfolge, für jeden Vorgang mit Bestätigung gleich:
1. Steht ein Nachweis in der Anfrage, entscheidet die Prüfung von 5.3. Wer handelt: `mensch`.
2. Sonst, wenn der Peer das Konto des Orchestrators hat: erlaubt, wenn der Vorgang dem Orchestrator offensteht (Schalter
   `orchestrator_bestaetigt`, `orchestrator_arten`, Teile des Ankers); sonst `anker.mensch_noetig`. Wer handelt: `orchestrator`.
3. Sonst `anker.nachweis_fehlt`.

`kern.abbrechen` steht dem Orchestrator immer offen, auch bei ausgeschaltetem Schalter: Abbrechen lockert nichts.

### 6.3 Was trotzdem den Menschen braucht

| Nr. | Änderung | Weg | Grund |
|---|---|---|---|
| M1 | Ankerstamm: Schlüssel, Geräte, Konten, Schalter, Arten, `gesperrt`, Fristen | Admin, Datei root-eigen | Sonst erweitert der Orchestrator seine eigene Befugnis. Agenten erhöhen nie eigene Befugnisse |
| M2 | ein Kernstand, der Teile des Ankers ändert (`anker_teile_sha256` weicht vom laufenden Stand oder vom zuletzt bestätigten Stand ab: Anker-Dienst, Ausroller, Client, Prüfer des Nachweises, die Liste selbst); ebenso ein Rückweg auf einen Vorgänger mit anderen Teilen des Ankers | Geräte-Nachweis | Ein Ausroller ohne Prüfung bliebe danach ohne Prüfung; der Anker lockert sich nicht selbst. Entscheidung E3. Der Orchestrator allein bestätigt nur, wenn `anker_teile_sha256` gleich dem laufenden Stand und gleich dem zuletzt vom Dienst bestätigten Stand ist, gleich wer bestätigte (vorläufig, fail closed; OPEN R1). Ebenso nimmt er den Rückweg allein nur, wenn die Teile des Vorgängers gleich dem laufenden und dem zuletzt bestätigten Stand sind; ein Rückweg setzt den bestätigten Stand nur mit Geräte-Nachweis (Befund NEU-1 des zweiten Reviews) |
| M3 | Rückweg über mehr als eine Stufe, Senken der höchsten Fassung | Admin über den Paketweg | Ein alter Stand mit bekannter Lücke darf nicht über den Anker zurückkommen |
| M4 | Freigabe einer Art außerhalb `orchestrator_arten` | Geräte-Nachweis | Der Admin legt fest, was der Orchestrator allein freigibt |
| M5 | jede Bestätigung, wenn `orchestrator_bestaetigt` `false` ist | Geräte-Nachweis | Vorgabe im Kundenprodukt (Entscheidung E5); der Kunde lockert selbst |
| M6 | Ersteinrichtung und Entfernen des Ankers | Admin | Einziger Vertrauensmoment (7.7) |

Ein Kernstand, der Regeln des Hooks lockert, ist **kein** Fall für den Menschen. Der Orchestrator bestätigt ihn mit Begründung;
die sha256 der Begründung steht in der Kette (Abschnitt 13). Das entspricht der Hausregel: Lockern gibt der the maintainers mit
schriftlicher Begründung frei.

### 6.4 Kandidaten aus dem Vorentwurf

| Kandidat | Ergebnis | Grund |
|---|---|---|
| a. Sperre per Hook vor dem Push auf den Hauptzweig | verworfen als Ausweis, bleibt Bremse | Ein Agent als Person umgeht jeden Hook im Repository (`--no-verify`, eigener `core.hooksPath`, direkter Schlüssel) |
| b. Regel des Zweigs auf dem Server | ergänzend, nicht Teil des Ankers | Wer den Token der Person hat, ändert die Regel. Sie schützt nur mit einem eigenen Konto für den Hauptzweig. Empfehlung: zusätzlich einrichten |
| c. Schlüssel im Schlüsselbund oder in Hardware mit Zugriffsliste, ohne Anwesenheit | verworfen als Ausweis | Jeder Prozess der Person ruft das Signierprogramm auf. Mit Anwesenheit ist es der Menschen-Nachweis (5.1) |
| d. eigenes Konto für den Orchestrator | **angenommen** als Ausweis (6.1) | Das einzige Merkmal, das der Kern misst und ein Prozess der Person nicht annimmt |
| e. Bestätigung über das Mobilgerät | angenommen als Quelle des Nachweises (5.1) und als Einspruch in der Wartefrist | Nie Pflicht für die gewöhnliche Bestätigung, sonst gilt die Anforderung 3 nicht |
| f. Wartefrist mit Meldung | angenommen als `wartefrist_ms` | verhindert nichts, macht jedes Ausrollen vorher sichtbar und abbrechbar. Entscheidung E4 |
| g. Prüfbeleg eines Runners unter eigenem Konto | angenommen als Bauschein (7.2) | erzwingt „vom Hauptzweig gebaut und grün“, nicht „vom Orchestrator“; beides zusammen ergibt die Kette |

### 6.5 Grenze

Der Anker trennt das Konto, nicht die Absicht. Wer den Orchestrator überredet (A4), bestätigt in dessen Grenzen. Das bleibt
sichtbar: Jede Bestätigung steht mit Konto, Begründung und Quelle in der Kette, und der Bauschein bindet den Stand an den
Hauptzweig, auf dem jede Änderung einen Merge braucht.

## 7. Signiertes Ausrollen

### 7.1 Was signiert wird

Signiert wird das **Paket** als Bytes (deb, MSI, pkg), nicht ein Baum. Der Ausroller installiert es mit dem Installer des
Systems. Danach prüft der Prüfbefehl des Pakets den installierten Baum gegen das Manifest (Vertrag `paket`). Grund: Paket,
Manifest und Prüfbefehl gibt es schon; ein Tausch von Ordnern an `dpkg` vorbei ließe die Paketverwaltung auseinanderlaufen.
Die Signatur der Auslieferung an Kunden (Authenticode, `gpg`, Paketvertrag OPEN 2) bleibt davon getrennt und kommt hinzu.

Die Kette hat zwei Signaturen von zwei Schlüsseln, die beide nicht beim Agentenbenutzer liegen:

```
Bau-Dienst (Bauhost, eigenes Konto)  --Bauschein-->  Anker-Dienst (eigenes Konto)  --Ausrollschein-->  Ausroller (root, SYSTEM)
   baut vom Hauptzweig, Gesamtlauf grün                prüft Orchestrator oder Nachweis               prüft beide Signaturen selbst
```

### 7.2 Bauschein und Bau-Dienst

- Der Bau-Dienst läuft auf dem Bauhost unter einem eigenen Konto. Agenten auf dem Bauhost laufen unter anderen Konten und
  lesen seinen Schlüssel nicht. Der Schlüssel liegt nach R-DIENST oder in Hardware des Bauhosts.
- Er holt den Hauptzweig selbst mit einem nur lesenden Zugang und baut nur einen Commit, der dort liegt. Er signiert nur nach
  grünem Gesamtlauf (`rust/gates.sh`, voller Lauf) auf genau diesem Commit.
- Bauschein, geschlossene Form: `{"daten": {"art": "bauschein", "fassung": 1, "kid", "quelle", "zweig", "plattform",
  "kern_fassung", "paket_sha256", "anker_teile_sha256"}, "signatur"}`. `signatur` ist Ed25519 (RFC 8032) über RFC 8785 von
  `daten`, Base64 mit Auffüllung. `quelle` ist die Kennung des Commits. `anker_teile_sha256` ist sha256 über die sortierte
  Liste der sha256 der Ankerteile im Paket.
- Entscheidung E2 (ob der Bau-Dienst gebaut wird oder der Orchestrator selbst baut).

### 7.3 Ausrollschein

Der Anker-Dienst stellt ihn nach einer angenommenen Bestätigung aus und legt ihn in seinen Ordner `ausrollen/`. Form:
`{"daten": {"art": "ausrollschein", "fassung": 1, "kid", "kennung", "aktion", "paket_sha256", "kern_fassung", "ab_ms",
"bis_ms", "bauschein"}, "signatur"}`. `kennung` ist `as-<laden_ms>-<n>`; `aktion` ist `ausrollen` oder `zurueck`;
`ab_ms` ist die Zeit der Bestätigung plus `wartefrist_ms`; `bis_ms` ist `ab_ms` plus `schein_frist_ms`. Die Kopie des Pakets
legt der Dienst daneben. Ein Schein mit `aktion` `zurueck` trägt zusätzlich `von_paket_sha256`: den laufenden Stand des
Dienstes beim Ausstellen (Befund M1). Keine Zahl im Schein ist größer als 2^53 − 1; sonst stellt der Dienst keinen Schein
aus (`anker.intern`), und kein Programm nimmt eine solche Signatur an.

### 7.4 Ausroller: Schritte (fail closed)

Der Ausroller wird nur vom Dienstmanager gestartet, wenn ein Schein im Ordner `ausrollen/` liegt. Er vertraut dem Anker-Dienst
nur über dessen Signatur und prüft alles, was er prüfen kann, selbst. Ist der Anker-Dienst unterwandert, fehlt ihm der
Bau-Schlüssel, und die höchste Fassung hält der Ausroller in seinem eigenen Zustand.

| Schritt | Prüfung | Exit, Code |
|---|---|---|
| A1 | kein Argument | 64, `anker.aufruf` |
| A2 | Ankerstamm nach R-ROOT; danach gültige Form | 78, `anker.stamm_rechte`; 78, `anker.stamm_ungueltig` |
| A3 | Schein: geöffnet mit `O_NOFOLLOW` (Windows: ohne Reparse-Punkt), gewöhnliche Datei, höchstens 65536 Byte (gemeldete Größe und gelesene Bytes); Besitzer `anker_konto` | 1, `anker.schein_form`; 1, `anker.besitzer` |
| A4 | Signatur des Scheins mit einem Schlüssel aus `schluessel.anker` | 1, `anker.signatur` |
| A5 | Form des Scheins; Kennung noch nicht verbraucht; nicht abgebrochen; Wartefrist vorbei; Frist nicht erreicht (bei `jetzt` gleich `bis_ms` abgelaufen) | 1, `anker.schein_form`; 1, `anker.schein_verbraucht`; 1, `anker.abgebrochen`; 75, `anker.wartet`; 1, `anker.schein_abgelaufen` |
| A6 | Kopie des Pakets in den eigenen Ordner, sha256 der Kopie gleich `paket_sha256` | 1, `anker.paket_abweichend` |
| A7 | Bauschein im Schein: Form, Signatur mit `schluessel.bau`, Paket und Fassung gleich dem Schein, Zweig, Plattform | 1, `anker.schein_form`, `anker.signatur`, `anker.paket_abweichend`, `anker.zweig`, `anker.plattform` |
| A8 | `ausrollen`: `kern_fassung` größer als die höchste je ausgerollte. `zurueck`: Paket gleich dem gespeicherten Vorgänger und `von_paket_sha256` gleich dem laufenden Stand | 1, `anker.rueckschritt`; 1, `anker.rueckweg` |
| A9 | Paket nicht in `gesperrt` | 1, `anker.gesperrt` |
| A10 | Installer mit festem Pfad und fester Umgebung (Abschnitt 4). Ab dem Start des Installers ist die Kennung verbraucht, auch bei rotem Ausgang | 70, `anker.installation` |
| A11 | Nachprüfung mit festem Pfad; ist sie rot, installiert der Ausroller den laufenden Stand erneut. Scheitert auch diese Installation, liegt ein rot geprüfter Stand im System | 1, `anker.nachpruefung`; 70, `anker.intern` |
| A12 | Zustand: bei `ausrollen` wird der laufende Stand Vorgänger und die höchste Fassung steigt; bei `zurueck` wird der Vorgänger laufend, und es gibt danach keinen Vorgänger mehr. Kennung verbraucht, Rückmeldung `stand.json` im Ordner `rueckmeldung` (8.4), Zeile `kern.ausgerollt` | 0 |

Ab A3 schreibt jede Ablehnung eine Zeile `kern.abgelehnt` mit `stelle` `ausroller`, außer `anker.wartet` (der Ausroller wird
später erneut geweckt). A1 und A2 schreiben nur eine Zeile ins Systemprotokoll: Ohne gültigen Ankerstamm gibt es keine Kette,
der man trauen könnte. Ein unerwarteter Fehler ist Exit 70 mit `anker.intern` und ändert nichts außer der Kennung nach A10.
Scheitert in A11 die Neuinstallation des laufenden Stands, endet der Lauf mit Exit 70 und `anker.intern` (Zeile
`kern.abgelehnt` mit diesem Code); der Zustand nennt weiter den alten Stand als laufend, die Kennung ist verbraucht, und derselbe
Schein installiert nie erneut (Befund M5, Fall `ausroller-neuinstallation-scheitert`). Den Weg zurück in einen guten Zustand
geht dann ein Admin (7.5).

### 7.5 Rückweg

- Der Ausroller hält genau einen Vorgänger. `kern.zurueck` führt nur auf ihn. Danach gibt es keinen Vorgänger mehr; ein
  zweiter Rückweg ist `anker.rueckweg` (Fälle `zurueck-ohne-vorgaenger`, `ausroller-zurueck-zweimal`).
- Die höchste Fassung sinkt beim Rückweg nicht. Ein Stand mit derselben Fassung wie der zurückgenommene ist danach ein
  Rückschritt. Eine Behebung braucht eine neue Fassung.
- Der Orchestrator nimmt den Rückweg allein, wenn der Schalter an ist und der Vorgänger dieselben Teile des Ankers hat wie
  der laufende Stand; sonst `anker.mensch_noetig` (6.3, M2). Weiter zurück geht nur ein Admin über den Paketweg (M3).
- Der Dienst stellt je Ziel höchstens einen offenen Rückweg-Schein aus (offen: nicht abgebrochen, `bis_ms` nicht erreicht).
  Der Schein bindet den Ausgangsstand (`von_paket_sha256`); läuft beim Ausroller ein anderer Stand, lehnt er mit
  `anker.rueckweg` ab (Fall `ausroller-zurueck-ausgang-alt`).
- Fällt der Anker aus (Ankerstamm ungültig, Dienst startet nicht), bleibt der laufende Kern unverändert. Der Weg zurück in
  einen guten Zustand ist die Installation durch einen Admin.

### 7.6 Neustart

Der Ausroller beendet keinen Lauf eines Agenten. Neustarts der Dienste folgen den Skripten des Pakets (Paketvertrag,
Abschnitt „Upgrade und laufende Dienste“; unter Linux die Nutzerliste ohne `SUDO_USER`). Läuft ein Dienst nach dem Upgrade
mit der gelöschten alten Datei weiter, meldet der Prüfbefehl des Pakets das; der Ausroller wertet nur den Exit der
Nachprüfung.

### 7.7 Ersteinrichtung und Entfernen

Der einzige Vertrauensmoment: Ein Admin installiert das Paket mit dem Anker, legt das Konto des Orchestrators an, trägt
Bau-Schlüssel, Geräte und Schalter in den Ankerstamm ein. Er tut das in einem Terminal ohne Agenten, mit einem Paket, dessen
sha256 er über einen zweiten Weg vergleicht (Paketvertrag, „Prüfsumme und Signatur“), und endet mit `sudo -k`. Das Entfernen
nimmt Dienste, Konten und Ordner des Ankers mit; danach rollt nichts mehr aus.

### 7.8 Fernbefehle zwischen Maschinen (Entscheid des Betreibers, 10.12.2026)

Im Produkt läuft ein Befehl von einer Maschine auf einer anderen nur mit Schlüssel. Ein Zugang ohne Schlüssel ist nie ein Weg
für einen Fernbefehl: keine Anmeldung mit Passwort und kein Zugang ohne Anmeldung, auch nicht zwischen Maschinen des Betriebs.

Den Erfolg eines Fernbefehls glaubt das Produkt nie allein aus dem Exitcode des Transports. Erfolg gilt erst mit einer Aussage
der Gegenstelle, die der Empfänger selbst prüft, und zwar mit einem Schlüssel, den er schon kennt.

Grund: Ein Transport kann den Exitcode des fernen Befehls verlieren. Gemessen am 10.12.2026: Ein ssh-Aufruf zwischen zwei
Maschinen des Betriebs endete mit rc 0, obwohl der ferne Befehl mit 1 oder mit 7 endete. Wer diesem rc glaubt, hält einen
gescheiterten Lauf für erfolgreich.

Im Anker betrifft das den Weg vom Bauhost. Der Bau läuft auf einer anderen Maschine als der Anker-Dienst. Für den Anker ist
er nur mit einem Bauschein grün, den der Bau-Schlüssel signiert hat (7.2). Ein Bauschein ohne Signatur endet mit
`anker.bauschein_form`. Das gilt auch dann, wenn ihm ein Exitcode 0 des Transports beiliegt (Fall
`bestaetigen-fernbau-nur-rc`, Mutant M-A52). Kein Feld eines Scheins trägt einen Exitcode als Beleg.

Dasselbe gilt für jeden anderen Weg des Produkts zwischen Maschinen, etwa vom Firmenserver zum Runner am Arbeitsrechner
(Gateway-Vertrag, Abschnitt 9a, A133). Ein Auftrag kommt dort nur mit Schlüssel an. Sein Ergebnis gilt erst mit einer
geprüften Aussage der Gegenstelle, nie allein mit dem Exitcode des Transports.

## 8. Endpunkt, Vorgänge und Programme

### 8.1 Transport

Je Anfrage eine Zeile UTF-8 ohne BOM mit LF, je Antwort eine Zeile. Die Bytes sind genau RFC 8785 ihres Werts. Eine Zeile
hat höchstens 65536 Byte. Erste Zeile binnen 10 s, sonst schließt der Dienst. Eine Verbindung trägt eine Anfrage nach der
anderen.

Unter Last (Befund M2 des Plattform-Reviews, Entscheid des Vertragsinhabers vom 10.12.2026): Der Dienst bedient höchstens 16
Verbindungen zugleich und höchstens 4 je Konto. `orchestrator_konto` und root haben je 4 eigene Plätze; alle anderen Konten
zusammen haben höchstens 8. Eine Verbindung über einer Grenze schließt der Dienst sofort ohne Antwort. Eine Verbindung lebt
höchstens 60 s; danach liest der Dienst keine weitere Zeile und schließt sie. Eine laufende Anfrage bricht er nicht ab. Andere
Konten können sich so gegenseitig und die Person zeitweise aussperren, nie aber Orchestrator und root, und keine Verbindung
hält einen Platz länger als 60 s. Vorher galt nur die Grenze von 16 Verbindungen; 16 langsame Clients eines beliebigen Kontos
hielten den Endpunkt dauerhaft (gemessen im Review).

### 8.2 Start des Anker-Dienstes

| Schritt | Prüfung | Exit, Code |
|---|---|---|
| 0 | Abschirmung gegen ein Kernabbild (`kernabbild` wie beim Halter; Windows `DumpCount` 0) | 5, `anker.kernabbild` |
| 1 | kein Argument | 64, `anker.aufruf` |
| 2 | Ankerstamm nach R-ROOT | 78, `anker.stamm_rechte` |
| 3 | Ankerstamm gültig (3.1) | 78, `anker.stamm_ungueltig` |
| 4 | eigenes Konto gleich `anker_konto` | 78, `anker.konto` |
| 5 | Schlüsselablage nach R-DIENST, mit jeder Datei darin (Dateien genau 0600) | 78, `anker.schluessel_rechte` |
| 6 | Zustand nach R-DIENST (Dateien genau 0600); Kette: nur das Dienstkonto schreibt, kein Verweis, Vorfahren nach R-ROOT, Dateien 0600 oder 0644 (3.2) | 78, `anker.ablage_rechte` |
| 7 | Endpunkt exklusiv angelegt | 74, `anker.endpunkt_belegt` |
| jeder | unerwarteter Fehler | 70, `anker.intern` |

Jede Verletzung beendet den Dienst mit genau einer Zeile `<code>: <grund>` im Systemprotokoll, ohne Pfad und ohne Inhalt.

Änderung vom 08.12.2026 (Befund N4): Schritt 5 prüfte bis dahin nur den Ordner der Schlüsselablage; Schritt 6 ist neu, der
bisherige Schritt 6 heißt jetzt 7. Vorher stand hier: „| 5 | Schlüsselablage nach R-DIENST | 78, `anker.schluessel_rechte` |“.

### 8.3 Vorgänge und Prüfreihenfolge

| Vorgang | Eingabe (geschlossen) | Antwort bei Erfolg |
|---|---|---|
| `kern.stand` | `{}` | `{"ok":true,"ergebnis":"stand","kern_fassung","paket_sha256"}` |
| `nachweis.anfordern` | `art` (einer der vier Vorgänge mit Nachweis), `bezug` (1 bis 128 Zeichen); höchstens 16 offene Herausforderungen je Konto | `{"ok":true,"ergebnis":"herausforderung","nonce","ausgestellt_ms"}` |
| `kern.bestaetigen` | `paket` (Dateiname im Eingang: `^[A-Za-z0-9._-]{1,128}$`, nicht `.` oder `..`; geprüft in Stufe 5 vor jedem Zugriff auf den Eingang), `bauschein`, `begruendung`, optional `nachweis` und `nonce` | `{"ok":true,"ergebnis":"bestaetigt","kennung","ab_ms","bis_ms"}` |
| `kern.zurueck` | `ziel_paket_sha256`, `begruendung`, optional `nachweis` und `nonce` | wie `kern.bestaetigen` |
| `kern.abbrechen` | `kennung`, optional `nachweis` und `nonce` | `{"ok":true,"ergebnis":"abgebrochen","kennung"}` |
| `freigabe.erteilen` | `art`, `digest` (64 hex), `frist_ms` (1000 bis 600000), optional `nachweis` und `nonce` | `{"ok":true,"ergebnis":"erteilt","bis_ms"}` |
| `freigabe.pruefen` | `art`, `digest` | `{"ok":true,"ergebnis":"gilt"}` |

Jede Ablehnung ist `{"ok":false,"code":"<code>","grund":"<fester Text>"}`. `nachweis` und `nonce` stehen beide oder keines.

**Stufen für jeden Vorgang:**
1. Zeile über 65536 Byte: `anker.zu_gross`.
2. Kein JSON oder nicht kanonisch: `anker.nicht_kanonisch`.
3. `op` unbekannt: `anker.op_unbekannt`.
4. Peer nicht gemessen oder im Einschluss: `anker.peer`.
5. Form nicht geschlossen, ein Feld außerhalb seiner Form: `anker.eingabe_ungueltig`.

**`kern.bestaetigen`, weiter:**
6. `begruendung` leer, über 500 Zeichen oder mit Steuerzeichen: `anker.begruendung`.
7. Ohne `nachweis` kommt nur das gemessene Orchestrator-Konto weiter, und nur mit `orchestrator_bestaetigt`
   (`anker.nachweis_fehlt`, `anker.mensch_noetig`; Befund N1 des Plattform-Reviews: sonst ließe jedes Konto den Dienst
   Pakete kopieren). Dann: Paket im Eingang nicht lesbar, kein gewöhnliches File, Verweis: `anker.paket_unlesbar`. Der
   Dienst kopiert es in seinen Zustand und rechnet sha256 über die Kopie. Vorher stand hier nur der zweite Satz; die
   Prüfung des Kontos lag ganz in Stufe 8.
8. Berechtigung nach 6.2 mit Bezug gleich dieser sha256 (`anker.nachweis_*`, `anker.mensch_noetig`, `anker.nachweis_fehlt`).
9. Bauschein nicht in der Form: `anker.bauschein_form`.
10. Signatur nicht von einem Schlüssel aus `schluessel.bau`: `anker.signatur`.
11. `paket_sha256` des Bauscheins ungleich der Kopie: `anker.paket_abweichend`.
12. Zweig ungleich `hauptzweig`: `anker.zweig`.
13. Plattform ungleich dem Ankerstamm: `anker.plattform`.
14. Paket in `gesperrt`: `anker.gesperrt`.
15. `kern_fassung` nicht größer als die höchste je bestätigte: `anker.rueckschritt`.
16. Handelt der Orchestrator ohne Nachweis und weicht `anker_teile_sha256` vom laufenden Stand ab: `anker.mensch_noetig`.
    Gleicht es dem laufenden Stand, aber nicht dem zuletzt bestätigten: `anker.teile_ausstehend`. Der Dienst hält dafür
    `anker_teile_sha256` des zuletzt ausgestellten Scheins in seinem Zustand (`bestaetigt_teile`, vor dem ersten Schein
    `null`, dann zählt nur der laufende Stand), gleich ob ein Mensch oder der Orchestrator bestätigte. Ein Rückweg-Schein setzt
    ihn nur mit Geräte-Nachweis (Befund H1, NEU-1). Ein Abbruch setzt ihn zurück (`kern.abbrechen`); ein Ablauf nicht (R1,
    Entscheid des Vertragsinhabers vom 10.12.2026). Läuft ein Schein mit neuen Teilen ab, ohne dass er ausgerollt wurde,
    endet darum jede Bestätigung des Orchestrators mit `anker.teile_ausstehend`, bis ein Mensch mit Nachweis bestätigt; der
    Grund dieses Codes sagt das (Fall `bestaetigen-schein-abgelaufen-teile`). Vorher stand hier: „16. Handelt der Orchestrator
    ohne Nachweis und weicht `anker_teile_sha256` vom laufenden Stand oder vom zuletzt bestätigten Stand ab:
    `anker.mensch_noetig`“ mit dem Zusatz „vorläufig, fail closed, OPEN R1“.
    Belegt die Kette des Ausrollers den laufenden Stand nicht (8.6), ist er unbekannt: Der Orchestrator ohne Nachweis
    bekommt `anker.mensch_noetig`, gleich welche Teile der Bauschein nennt (neu am 21.12.2026).
17. Sonst Ausrollschein, Zeile `kern.bestaetigt`.

**`kern.zurueck`:** Begründung, Berechtigung (Bezug ist `ziel_paket_sha256`), Ziel gleich dem Vorgänger sonst
`anker.rueckweg`, kein offener Rückweg-Schein auf dieses Ziel sonst `anker.rueckweg`, Ziel nicht in `gesperrt` sonst
`anker.gesperrt`, handelt der Orchestrator ohne Nachweis und hat der Vorgänger andere Teile des Ankers als der laufende Stand
`anker.mensch_noetig` (ebenso, wenn die Kette des Ausrollers den laufenden Stand nicht belegt, 8.6), sonst andere als
`bestaetigt_teile` (wenn nicht `null`) `anker.teile_ausstehend` (wie Stufe 16), dann
Schein mit `aktion` `zurueck`, dem Bauschein des Vorgängers und `von_paket_sha256` gleich dem laufenden Stand (Befund M1).
Der Rückweg setzt `bestaetigt_teile` nur mit Geräte-Nachweis; ein Rückweg des Orchestrators lässt den Wert, wie er ist
(Befund NEU-1 des zweiten Reviews: sonst nähme der Orchestrator über einen Rückweg auf die alten Teile und eine Bestätigung
danach die vom Menschen bestätigten Teile zurück). Vorher stand hier: „handelt der Orchestrator ohne Nachweis und hat der
Vorgänger andere Teile des Ankers als der laufende Stand `anker.mensch_noetig`“; der Schein setzte `bestaetigt_teile` immer.
Bis zum 10.12.2026 endete auch die Abweichung von `bestaetigt_teile` mit `anker.mensch_noetig`.

**`nachweis.anfordern`:** Hat das gemessene Konto schon 16 offene Herausforderungen (offen: nicht beantwortet, höchstens
`60000` ms alt), `anker.zu_viele` (Befund M2; Grenze `MAX_OFFENE_NONCES` im Code).

**`kern.abbrechen`:** Berechtigung (Bezug ist die Kennung; der Orchestrator darf immer); Schein bekannt, nicht abgebrochen und
noch in der Wartefrist, sonst `anker.schein_unbekannt`. Erfolg schreibt `kern.abgelehnt` mit `anker.abgebrochen`. Nach Zeile
und Zustand entfernt der Dienst `schein.json` aus dem Ordner `ausrollen`, wenn dort der abgebrochene Schein liegt (8.4).

Ein Abbruch gibt die Teile frei, die der Schein gesetzt hat (R1, Entscheid des Vertragsinhabers vom 10.12.2026). Jeder Schein,
der `bestaetigt_teile` setzt, merkt sich den Wert davor (Felder `setzt_teile` und `teile_vorher` im Zustand; beide fehlen bei
einem Schein, der nichts setzt). Nach dem Abbruch geht der Dienst die gehaltenen Scheine vom jüngsten an durch: Ein
abgebrochener Schein, der den Wert gesetzt hat, gibt ihn auf seinen Wert davor zurück und setzt danach nichts mehr; der erste
nicht abgebrochene Schein, der den Wert gesetzt hat, beendet den Gang. Ein späterer Schein, der noch gilt, hält den Wert also
fest (Fall `abbrechen-frueher-schein`). Das lockert nichts: Ein abgebrochener Schein rollt nie aus (A5), und ein Abbruch ist
nur in der Wartefrist möglich. Ein Schein, der ohne Ausrollen abläuft, gibt nichts frei (Stufe 16).

Erwogen und verworfen (R1, 10.12.2026):
- (A) Der Orchestrator darf nach einem abgelaufenen Schein Pakete mit den vom Menschen bestätigten Teilen ausstellen. Verworfen:
  Das weitet die Reichweite eines Menschen-Nachweises vom Paket auf seine Teile aus. Der Orchestrator dürfte dann ohne Menschen
  Pakete ausrollen, die kein Mensch so gesehen hat; das lockert eine Sicherheitsgrenze für einen seltenen Fall.
- (B) Der Ausroller trägt eine Kennung als verbraucht in Zustand und Rückmeldung ein, bevor er die Frist prüft, und der Dienst
  gibt nach `bis_ms` die Teile eines Scheins frei, den die Rückmeldung nicht als verbraucht nennt. Verworfen: Das ändert die
  Schrittfolge des Ausrollers und bleibt unter Windows ohne Rückmeldung gesperrt; der Aufwand lohnt für diesen Fall nicht.
  Ohne diese Änderung weiß der Dienst nach `bis_ms` nicht, ob ein Schein gerade installiert wird (A5 prüft die Frist, A10
  verbraucht die Kennung, A12 meldet); ein Freigeben beim Ablauf wäre dann nicht sicher.

**`freigabe.erteilen`:** Art nicht in `freigabe_arten`: `anker.art_unbekannt`; Berechtigung mit Bezug sha256 über RFC 8785 von
`{"art", "digest"}`, für den Orchestrator nur Arten aus `orchestrator_arten`.

**`freigabe.pruefen`:** keine Freigabe für `art` und `digest`: `anker.keine_freigabe`; alle verbraucht:
`anker.freigabe_verbraucht`; `jetzt` gleich oder nach `bis_ms`: `anker.freigabe_abgelaufen`; sonst gilt sie und ist verbraucht.

Jede Ablehnung eines Vorgangs `kern.bestaetigen`, `kern.zurueck` oder `kern.abbrechen` ab Stufe 4 schreibt `kern.abgelehnt`
mit `stelle` `dienst`. Vor Stufe 4 ist der Vorgang unbekannt; dann gibt es keine Zeile. Freigaben schreiben in Fassung 1 keine
Zeile (OPEN 6).

### 8.4 Ressourcen

Vor jedem Schreiben seines Zustands räumt der Dienst auf: Herausforderungen älter als 60000 ms, Freigaben mit `jetzt` gleich
oder nach `bis_ms`, Scheine mit `jetzt` gleich oder nach `bis_ms`, deren Zeile `kern.ausgerollt` er übernommen hat (8.6) oder
die er abgebrochen hat, und Abbrüche von Scheinen, die er nicht mehr hält und die nicht mehr als `schein.json` im Ordner
`ausrollen` liegen (Befund M2). Die Liste verbrauchter Nonces bleibt.

**Scheine bis zur Übernahme ihrer Zeile (Entscheid des Orchestrators, 21.12.2026).** Der Dienst räumt einen Schein nie, bevor
er seine Zeile `kern.ausgerollt` übernommen hat. Grund: A5 prüft die Frist nur am Anfang eines Laufs; Installer, Nachprüfung
und Zeile (A10 bis A12) können nach `bis_ms` enden. Ebenso kann eine Anfrage im Fenster zwischen Zeile und `stand.json` die
Kette nicht belegen. Ein Schein, den der Dienst dann schon geräumt hätte, machte die Zeile danach `fremd` (8.6). Übernimmt
der Dienst die Kette (8.6, Schritt 7), trägt jeder Schein mit einer Zeile `kern.ausgerollt` darin das Feld
`uebernommen: true` im Zustand (fehlt es, gilt `false`). Ein abgebrochener Schein fällt mit `bis_ms` ohne Zeile:
`kern.abbrechen` geht nur in der Wartefrist (8.3), und A5 weist einen abgebrochenen Schein ab, solange der Ausroller den
Abbruch findet (unten, „Abbruch und Uhr“). Ein Schein, der weder übernommen noch abgebrochen ist, bleibt nach `bis_ms`
gehalten. Er gilt nicht mehr als offen (`kern.zurueck` vergleicht weiter mit `bis_ms`, `kern.abbrechen` mit der Wartefrist), und er gibt beim Ablauf
nichts frei (R1). Er hält aber seine Kopie des Pakets (unten). Fehlt ein Schein trotzdem, bleibt es fail closed (8.6,
Befund `fremd`). Fälle `stand-schein-aufgeraeumt` und `stand-schein-geraeumt`, Mutanten M-A65 und M-A66.
Vorher stand hier: „Freigaben und Scheine mit `jetzt` gleich oder nach `bis_ms`“; der Dienst räumte jeden abgelaufenen
Schein, auch vor der Übernahme seiner Zeile.

**Abbruch und Uhr (Entscheid des Orchestrators, 22.12.2026).** Vorher stand hier über den abgebrochenen Schein: „Er kann keine
haben, denn `kern.abbrechen` geht nur in der Wartefrist (8.3), und A5 weist einen abgebrochenen Schein ab und verlangt eine
abgelaufene Wartefrist (7.4).“ Das gilt nur bei einer Uhr, die nie zurückgeht: Sprang sie über `bis_ms`, räumte die nächste
Anfrage Schein und Abbruch; ging sie danach zurück, fand der Ausroller den Schein gültig und ohne Abbruch. Darum gilt beides:
- Ein Abbruch bleibt gemerkt, solange `schein.json` seine Kennung trägt, auch nach `bis_ms`. Liegt dort eine Datei ohne lesbare
  Kennung, bleibt jeder Abbruch (fail closed). Fall `stand-abbruch-schein-liegt`, Mutanten M-A87 und M-A88.
- Trägt `schein.json` die Kennung eines gemerkten Abbruchs, entfernt der Dienst die Datei, nachdem Zeile und Zustand
  geschrieben sind. Ein Schein mit anderer Kennung bleibt liegen. Scheitert das Entfernen oder ist die Kennung nicht lesbar,
  schreibt er `anker.intern: abgebrochener schein nicht_entfernt` oder `nicht_lesbar` ins Systemprotokoll; die Antwort bleibt
  `abgebrochen`, der Abbruch bleibt gemerkt, und die nächste Anfrage versucht es wieder.
Löst das Entfernen einen Lauf des Ausrollers aus, endet er in A3 mit `anker.schein_form` und installiert nichts (hergeleitet).

Der Anker-Dienst läuft nach Bedarf: unter Linux über Socket-Aktivierung (`werkbank-anker.socket`), unter macOS über `Sockets`
in der Plist, unter Windows als Dienst mit Start nach Bedarf, den der Client startet, wenn die Pipe fehlt (OPEN 7). Der
Ausroller läuft nur, wenn ein Schein liegt.

**Rückmeldung außerhalb des Ordners `ausrollen` (OPEN 26, Befund N5 des Plattform-Reviews).** Der Ausroller legt `stand.json`
in einen eigenen Ordner `rueckmeldung` neben `ausrollen` (Tabellen 3.3 bis 3.5), nie in den Ordner, auf den seine Einheit
achtet. Er legt den Ordner selbst an, wenn er fehlt: root, 0755, kein Verweis; ein vorhandener Ordner muss ein Ordner ohne
Verweis sein und root gehören, sonst schreibt er keine Rückmeldung und endet mit `anker.intern` (der Zustand ist geschrieben,
die Installation geschehen). Der Dienst liest die Rückmeldung nur dort und vergleicht sie mit der Kette des Ausrollers (8.6).
Damit löst ein grüner Lauf keinen zweiten aus.
Vorher lag `stand.json` in `ausrollen`, und jeder grüne Lauf löste einen zweiten aus, der mit `anker.schein_verbraucht`
endete. Weiter Pflicht der Einrichtung (Schnitt 3) ist, den Ausroller nur durch `schein.json` auszulösen (systemd
`PathChanged=` auf die Datei, launchd `WatchPaths` auf die Datei): Der Dienst legt beim Ablegen eines Scheins erst das Paket
und dann den Schein, und schon das Paket löste sonst einen Lauf ohne gültigen Schein aus. `schein.json` bleibt nach dem
Gebrauch liegen; ein zweiter Auslöser endet mit `anker.schein_verbraucht` und installiert nichts.

**Kopien von Paketen (OPEN 25, Befund N1 des Plattform-Reviews).** Nach jeder Anfrage, auch nach einer Ablehnung, löscht der
Dienst jede Datei in `zustand/pakete`, deren Name nicht die sha256 des laufenden Stands, des Vorgängers oder des Pakets eines
gehaltenen Scheins ist (gehalten: nach dem Aufräumen oben noch im Zustand). Die Liste rechnet der Kern aus dem Zustand nach
der Anfrage (`Dienst::pakete_behalten`); die Plattform löscht nur gewöhnliche Dateien und Verweise im Ordner selbst, ohne
einem Verweis zu folgen, und lässt Ordner stehen. Gebraucht wird eine Kopie nur, solange der Dienst aus ihr einen Schein
ablegen kann: für einen neuen Schein (gehalten), für einen Rückweg (Vorgänger) und für den laufenden Stand, der nach dem
nächsten Ausrollen Vorgänger wird. Das Archiv ist nie Ziel eines Rückwegs (7.5); seine Kopien bleiben nicht. Der Ausroller
hält seine eigenen Kopien. Scheitert das Löschen, bleibt die Antwort, wie sie ist; die Kopie fällt bei der nächsten Anfrage
weg. Vorher stand hier: „Kopien von Paketen im Zustand des Dienstes räumt Fassung 1 nicht auf (Befund N1, OPEN 25)“. Ohne
Nachweis kommt weiter nur der Orchestrator bis zur Kopie (8.3, Stufe 7).

Gemessen ist der Leerlauf nicht; der Bau misst RSS und CPU im Leerlauf.

### 8.5 Client `werkbank-freigabe`

Ein Programm für Orchestrator, Hook, Wächter und Brücke. Es prüft den Endpunkt (3.6), sendet eine Zeile, gibt die Antwort aus.

| Lage | Exit, Code |
|---|---|
| falscher Aufruf | 64, `anker.aufruf` |
| Endpunkt fehlt oder antwortet nicht | 69, `anker.nicht_erreichbar` |
| Endpunkt gehört nicht `anker_konto` | 69, `anker.dienst_unecht` |
| Antwort `ok` | 0 |
| Ablehnung | 1, Code der Ablehnung auf stderr |

### 8.6 Laufender Stand aus der Kette des Ausrollers (R1, 21.12.2026)

Der Dienst erfährt den laufenden Stand aus der Kette `ausrollen` des Ausrollers. Er prüft jede neue Zeile gegen die Scheine,
die er selbst ausgestellt und signiert hat. Was er nicht belegen kann, übernimmt er nicht.

**Ort.** Der Ausroller schreibt seine Kette in den Ordner `protokoll` unter `rueckmeldung` (Tabellen 3.3 bis 3.5): Ordner
root 0755, Dateien root 0644. Die Zeilen tragen nach A104 weder Pfad noch Name noch Begründung; die Kette des Dienstes ist
ebenso 0644. Vorher lag die Kette unter dem eigenen Ordner des Ausrollers (root 0700, Dateien 0600), den der Dienst unter
seinem Konto nicht lesen kann.

**Reihenfolge beim Ausroller.** Nach A12 schreibt er erst seinen Zustand, dann die Zeile, dann `stand.json`. Fehlt die Zeile,
schreibt er keine Rückmeldung und endet mit `anker.intern` (70). Vorher schrieb er die Rückmeldung vor der Zeile.
Lässt sich der Zustand nicht schreiben, schreibt er weder Zeile noch Rückmeldung und endet mit `anker.intern` (Entscheid des
Orchestrators, 22.12.2026). Dienst und Zustand des Ausrollers nennen dann beide den alten Stand, und die Kennung ist nicht
verbraucht. Läuft derselbe Schein im Fenster noch einmal oder folgt ein neuer Schein, beginnt die Zeile bei diesem Stand, also
nie mit `reihenfolge`. Bis dahin läuft der neue Stand, ohne dass ihn jemand meldet; das zeigt nur der Exit 70. Vorher schrieb
der Lauf Zeile und Rückmeldung auch ohne den Zustand. Grenze (hergeleitet): Scheitert erst das Sichern des Ordners nach dem
Umbenennen, steht der neue Zustand schon da, und nur die Zeile fehlt; dann bleibt der nächste Lauf `reihenfolge`.

**Ablauf im Dienst, vor jeder Anfrage:**

1. Die Plattform misst den Ordner `rueckmeldung/protokoll` ohne Folgen eines Verweises. Fehlt er, gilt die Kette als leer.
   Ein Verweis, ein anderer Besitzer als root oder Schreibrecht für Gruppe oder andere ist ein Bruch.
2. Die Prüfung der Quelle nach Vertrag 5, Abschnitt 5.4 (`pruefe_quelle`, ab 64 Nullen) muss grün sein. Jede Monatsdatei
   ist eine gewöhnliche Datei von root, ohne Verweis gelesen, und endet auf LF. Alle Dateien zusammen haben höchstens
   16 MiB.
3. Der Kern rechnet die Verkettung selbst nach: Jede Zeile ist ein JSON-Objekt, und ihr `vorher` ist die sha256 der Zeile
   davor, die erste trägt 64 Nullen.
4. Der Dienst hält im Zustand die sha256 der zuletzt übernommenen Zeile (`ausrollen_letzte`; fehlt vor der ersten). Diese
   Zeile muss in der Kette stehen. Nur Zeilen danach zählen.
5. Jede neue Zeile `kern.ausgerollt` muss diese Bedingungen erfüllen: alle Felder in ihrer Form; die Kennung kommt nur einmal
   vor; sie ist ein Schein, den der Dienst noch hält und nicht abgebrochen hat; `aktion`, `paket_sha256` und `kern_fassung`
   gleichen dem Schein; der Bauschein des Scheins hat seine Form, eine gültige Signatur aus `schluessel.bau` und nennt
   dasselbe Paket und dieselbe Fassung; `alt_paket_sha256` ist der laufende Stand; ein Rückweg führt auf den Vorgänger.
   Andere Zeilen ändern keinen Stand.
6. Nach dem Nachspielen muss `stand.json` denselben laufenden Stand und denselben Vorgänger nennen. Nennt die Kette eine Zeile
   `kern.ausgerollt` und fehlt die Rückmeldung, ist das ebenso eine Abweichung.
7. Gelingt alles, übernimmt der Dienst laufenden Stand und Vorgänger mit ihren Bauscheinen (`Dienst::uebernehmen`) und die
   sha256 der letzten Zeile, und er markiert jeden Schein mit einer Zeile `kern.ausgerollt` in der Kette als `uebernommen`
   (8.4). Den neuen Zustand schreibt er vor der Anfrage; scheitert das, endet die Anfrage mit
   `anker.intern`, und der Zustand bleibt.

**Fail closed.** Scheitert ein Schritt, bleibt der Zustand des Dienstes, wie er war. Der Dienst schreibt eine Zeile
`anker.intern: kette ausrollen <befund> [<grund>]` ins Systemprotokoll und bearbeitet die Anfrage mit unbelegtem Stand:
`kern.bestaetigen` (Stufe 16) und `kern.zurueck` enden für den Orchestrator ohne Nachweis mit `anker.mensch_noetig`. Ein
Mensch mit Nachweis bestätigt weiter. Ein Rückweg-Schein mit veraltetem `von_paket_sha256` scheitert beim Ausroller (A8). Die
übrigen Vorgänge laufen unverändert; `kern.stand` nennt den zuletzt belegten Stand. Die strengere Regel aus Stufe 16 bleibt
in jedem Fall: Teile, die vom laufenden oder vom zuletzt bestätigten Stand abweichen, braucht der Mensch.

**Fehlender Schein (Entscheid des Orchestrators, 21.12.2026).** Der Dienst hält jeden Schein bis zur Übernahme seiner Zeile
(8.4). Nennt eine neue Zeile dennoch eine Kennung, die er nicht hält (etwa nach einem von Hand gesetzten Zustand), bleibt es
fail closed mit dem Befund `fremd`: Der Zustand bleibt, der Stand ist unbelegt, und der Orchestrator bekommt ohne Nachweis
`anker.mensch_noetig`. Ein Admin richtet Dienst und Ausroller wieder gleich ein (7.5); ein Mensch mit Nachweis bestätigt
weiter.

Es gibt keinen neuen Code in Abschnitt 10. Die Befunde stehen nur im Systemprotokoll:

| Befund | Lage |
|---|---|
| `kette_fehlt` | kein Ordner der Kette, obwohl der Dienst schon eine Zeile übernommen hat |
| `kette_gebrochen` | Schritt 1 oder 2 scheitert; der Grund folgt (`ordner_rechte`, `datei_rechte`, ein Grund aus Vertrag 5, …) |
| `hash` | Schritt 3: eine Zeile geändert, entfernt, verschoben oder kein Objekt |
| `umgeschrieben` | Schritt 4: die zuletzt übernommene Zeile fehlt (gekürzt oder neu verkettet) |
| `form` | eine Zeile `kern.ausgerollt` ohne ihre Felder, oder eine Aktion außer `ausrollen` und `zurueck` |
| `fremd` | die Kennung ist kein gehaltener Schein des Dienstes, oder er ist abgebrochen |
| `signatur` | der Bauschein des Scheins fehlt, hat nicht seine Form, keine gültige Signatur oder ein anderes Paket oder eine andere Fassung |
| `reihenfolge` | die Zeile beginnt nicht beim laufenden Stand, der Rückweg führt nicht auf den Vorgänger, oder eine Kennung kommt doppelt |
| `abweichung` | Aktion, Paket oder Fassung weichen vom Schein ab, oder der übernommene Stand gleicht nicht dem der Kette |
| `rueckmeldung` | `stand.json` nennt etwas anderes als die Kette, oder fehlt nach einem Ausrollen |

**Prüffälle** (Unit-Tests im Crate `anker`; die Fälle unter `faelle/` modelliert `referenz.py` ohne Kette, darum stehen sie
nicht dort):

| Fall | Test |
|---|---|
| Kette stimmt: Ablehnung, Ausrollen, Ausrollen und Rückweg in einem Gang; dieselbe Kette noch einmal ändert nichts | `nachfuehren::tests::the_chain_is_right` |
| Kette fehlt, ist leer oder gebrochen; Rückmeldung ohne Kette | `nachfuehren::tests::the_chain_is_missing` |
| Kette manipuliert, Hash: Feld geändert, erste Zeile entfernt, keine JSON-Zeile | `nachfuehren::tests::a_changed_line_breaks_the_hash` |
| Kette manipuliert, Reihenfolge: vertauscht ohne und mit neuer Verkettung, Kennung doppelt, Rückweg nicht auf den Vorgänger, Kette neu geschrieben | `nachfuehren::tests::the_order_is_checked` |
| Kette manipuliert, Signatur: fremde Kennung, abgebrochener Schein, Bauschein fehlt, fremder Schlüssel, Form, anderes Paket, andere Fassung | `nachfuehren::tests::only_slips_of_the_service_with_a_signed_build_slip` |
| Stand weicht ab: Aktion, Paket oder Fassung des Scheins; Form der Zeile | `nachfuehren::tests::the_version_differs_from_the_slip` |
| Stand weicht ab: Rückmeldung fehlt oder nennt anderes; Archiv mit anderer Fassung | `nachfuehren::tests::the_report_must_name_the_same` |
| Orchestrator mit unbelegtem Stand: `anker.mensch_noetig` für Bestätigen und Rückweg, Gegenprobe belegt, Mensch mit Nachweis | `befunde::r1_without_a_proven_version_the_orchestrator_confirms_nothing` |
| Schein bis zur Übernahme: Zeile ohne Rückmeldung lässt jeden abgelaufenen Schein, nach der Übernahme fällt er, ein Neustart dazwischen ändert nichts | `nachfuehren::tests::a_slip_stays_until_its_line_is_taken_over` |
| Nur übernommene oder abgebrochene Scheine fallen, und erst mit `bis_ms`; ein alter Zustand ohne Feld gilt als nicht übernommen | `nachfuehren::tests::only_slips_taken_over_or_aborted_go_after_their_time` |
| Abbruch, Uhr über `bis_ms`, Anfrage, Uhr zurück: der Ausroller findet keinen Schein; Gegenprobe ohne Abbruch erreicht den Installer | `sys::unix::programme::tests::an_abort_takes_its_slip_away` |
| Der Schein lässt sich nicht entfernen: der Abbruch bleibt, solange er liegt, und A5 weist ab; danach gehen beide | `sys::unix::programme::tests::an_abort_stays_while_its_slip_lies` |
| Schein mit anderer Kennung oder ohne lesbare Kennung bleibt liegen | `sys::unix::programme::tests::an_abort_leaves_another_slip` |
| Fehlender Schein zu einer neuen Zeile: `fremd`, Zustand bleibt, Orchestrator `anker.mensch_noetig`, Mensch mit Nachweis bestätigt; Gegenprobe mit gehaltenem Schein | `befunde::r1_a_missing_slip_needs_a_human` |
| Lesen der Plattform: Ordner fehlt, leer, Rechte, fremder Besitzer, Verweis, geänderte Zeile, fehlendes LF, Monatsdatei als Verweis | `sys::unix::programme::tests::the_chain_of_the_rollout_as_the_service_reads_it` |
| Ende zu Ende: Rückmeldung ohne Kette, dann Ausrollen über `nach_dem_lauf`, dann Kette entfernt | `sys::unix::programme::tests::an_unproven_version_needs_a_human` |
| Ausroller: Kette in `rueckmeldung/protokoll` (0755, 0644), keine Rückmeldung ohne Zeile | `sys::unix::programme::tests::after_the_run`, `a_rollout_without_its_chain_line_is_internal` |
| Ausroller ohne geschriebenen Zustand: keine Zeile, keine Rückmeldung, der Dienst bleibt; derselbe Schein noch einmal oder ein neuer Schein danach ergibt nie `reihenfolge` | `sys::unix::programme::tests::a_rollout_without_its_state_reports_nothing` |

Das Räumen der Scheine (8.4) modelliert `referenz.py` ohne Kette über das Feld `uebernommen`: Fälle
`stand-schein-aufgeraeumt` und `stand-schein-geraeumt` unter `faelle/`. Fälle, die der Code noch nicht erfüllt, stehen in
`faelle-ausstehend/` (Abschnitt 19).

## 9. Gegenseite von Hook und Wächter (Nebenbefund N2)

Im alten Stack gehörten das Mustermodul des Hooks und der HMAC-Schlüssel der Freigaben dem Agentenbenutzer. Ein Agent, der
dort schrieb, brauchte keinen Kern. Für den Anker gilt:

### 9.1 Freigabe

Eine Freigabe ist ein Eintrag im Zustand des Anker-Dienstes: Art, `digest`, Frist, verbraucht. Sie verlässt den Dienst nie.
Hook und Wächter rechnen `digest` nach ihrer eigenen Regel aus dem Aufruf und fragen mit `freigabe.pruefen`. Eine Freigabe
gilt einmal, nur für genau diesen `digest` und nur bis zu ihrer Frist. Eine Datei im Heim, die wie eine Freigabe oder ein
Schlüssel aussieht, ist wirkungslos (Fall `pruefen-heim-freigabe-gefaelscht`).

### 9.2 Hook im Harness

- Programm und Regeldatei des Hooks liegen im Kern (R-ROOT). Der Eintrag des Hooks steht in einer Richtlinienebene des
  Harness, die die Person nicht schreibt (Vertrag `gate`, Abschnitte 8 und 10), mit absolutem Pfad.
- Liegt das Programm des Harness bei der Person (etwa eine Installation über npm im Heim), kann ein Agent den Harness ersetzen
  und den Hook überspringen. Der Prüfbefehl meldet das als `anker.harness_ungebunden`. Der Hook ist dann eine Bremse, keine
  Grenze. Abhilfe: Harness im Kern oder im Paket des Systems (OPEN 5).

### 9.3 Wächter

Ein Wächter außerhalb des Harness (etwa das Push-Modul des Export-Tors) ist ein Programm im Kern und fragt den Anker wie der
Hook. Seine Gegenseite ist derselbe Dienst; er hat keinen eigenen Schlüssel.

### 9.4 Prüfbefehl `werkbank-anker pruefen`

Prüft Programm des Hooks, Regeldatei und Eintrag nach R-ROOT und den Befehl im Eintrag, dazu das Programm des Harness und
unter Linux die Pflichten 1 bis 3 des Orchestrator-Kontos (unten, „Pflichten des Orchestrator-Kontos“).
Ausgabe: je Befund ein Code, sortiert. Exit 0 ohne Befund, 1 mit Befund, 64 bei falschem Aufruf. Das gilt auch für einen Code
des Ankerstamms: Der Prüfbefehl endet mit 1, nicht mit dem Exit 78 des Starts.

Vorher stand hier: „Prüft Programm des Hooks, Regeldatei und Eintrag nach R-ROOT und den Befehl im Eintrag, dazu das Programm
des Harness.“

Der Befehl im Eintrag ist gebunden, wenn (Befunde M3 und NEU-2, je System; Leerzeichen trennen Programm und Argumente,
doppelte oder schließende Leerzeichen sind ungültig):

- Das Programm liegt unter dem Kernordner des Systems (eine Erlaubnisliste, keine Liste von Startern): Linux
  `/usr/lib/werkbank/`, macOS `/Library/Werkbank/bin/`, Windows `<Installationsordner>\`, der Ordner der MSI, wie die
  Plattform ihn misst (ohne Unterschied der Schreibung; ein Ordner, der kein Ordner unter einem Laufwerk ist, etwa leer,
  `C:\` oder mit `%`, lässt nichts zu). Jedes andere Programm, ob Starter oder nicht (`nohup`, `timeout`, `sudo`,
  `ruby`, `wscript.exe`, `wsl.exe`, `rundll32.exe` und weitere), ist nicht der Hook.
- Linux und macOS: Das Programm ist ein absoluter Pfad ab `/`, ohne leeren Teil, `.` oder `..`.
- Windows: Das Programm ist `X:\...` mit einem Laufwerksbuchstaben, ohne `%`, ohne `.` oder `..` und endet auf `.exe`
  (sonst startete ein ungequotetes `C:\Program Files\x.exe` das Programm `C:\Program`). Ein Programm mit Leerzeichen steht
  in doppelten Anführungszeichen. Kein Teil beginnt mit einem Leerzeichen oder endet auf `.` oder ein Leerzeichen
  (Befund N3-2; Win32 entfernt beides, etwa `bin.`, `...`, `.. ` und `bin `).
- Die Schreibung im Hook-Eintrag muss genau der von `kernordner` entsprechen (unter Windows ohne Unterschied von
  Groß/Klein, wie oben); abweichende Schreibung (Groß/Klein unter Linux und macOS, Datenträgerpfad) meldet
  `anker.hook_ungebunden` (fail closed, Befund N3-3).
- Auch unter dem Kernordner ist das Programm kein Starter als Zwischenglied: `env`, `sh`, `bash`, `zsh`, `dash`, `busybox`,
  `python*`, `perl`, `cmd`, `powershell`, `pwsh`, auf jedem System, ohne Unterschied der Schreibung und ohne `.exe`.
- R2 bleibt offen: Ob das Programm des Befehls das gemessene Programm des Hooks ist, gleicht der Prüfbefehl noch nicht ab.
- Jedes Argument besteht nur aus `A-Z a-z 0-9 . _ + = , : @ / -` (Windows auch `\`): nichts, was eine Shell oder `cmd`
  erweitert oder trennt (`$`, `%`, Anführungszeichen, `;`, `|`, `&`, `~` und weitere).

Vorher stand hier: „den Pfad im Eintrag (absolut)“; als absolut galt `/…`, `X:\…` oder `%…%\…` für jedes System. Danach
(Befund M3) stand hier eine Liste von Startern ohne Kernordner; `cmd`, `powershell` und `pwsh` nannte sie nur für Windows.

| Befund | Code |
|---|---|
| Programm, Regeldatei oder Eintrag des Hooks nicht root-eigen, oder Befehl nicht gebunden (ohne absoluten Pfad, außerhalb des Kernordners, über einen Starter) | `anker.hook_ungebunden` |
| Programm des Harness nicht root-eigen | `anker.harness_ungebunden` |
| Ankerstamm nicht nach R-ROOT oder ungültig; das Konto des Orchestrators ist dann unbekannt und wird nicht geprüft | `anker.stamm_rechte`, `anker.stamm_ungueltig` |
| Pflicht 1: Orchestrator-Konto in einer Admin-Gruppe, oder seine Gruppen nicht gemessen | `anker.konto_admin` |
| Pflicht 2: Heim des Orchestrator-Kontos nicht nach R-KONTO | `anker.konto_lesbar` |
| Pflicht 3: Laufordner nicht nach R-KONTO, oder Eingang für ein anderes Konto schreibbar | `anker.konto_schreibbar` |
| Pflichten 1 bis 3 auf diesem System nicht gebaut (macOS, Windows) | `anker.konto_nicht_gebaut` |

**Pflichten des Orchestrator-Kontos (6.1; Entscheid des Vertragsinhabers vom 14.12.2026).** Der Prüfbefehl lädt den
Ankerstamm wie der Start (Schritte 2 und 3 in 8.2) und nimmt daraus `orchestrator_konto` und `anker_konto`. Ein Konto, das
schon nach der Art eines Kontos (Abschnitt 16) Admin ist, macht den Ankerstamm ungültig (3.1); der Prüfbefehl meldet dann
`anker.stamm_ungueltig`. `anker.konto_admin` meldet zusätzlich jede Gruppe, die nur die volle Gruppenliste zeigt.

*Wer „die Person“ ist.* Jedes Konto außer dem Konto des Orchestrators selbst und root; beim Eingang zusätzlich außer
`anker_konto`. Der Ankerstamm nennt kein Konto der Person (ein Gerät trägt nur ein Pseudonym). Eine Option des Aufrufs mit dem
Konto der Person verwirft der Vertrag: Ein Aufrufer könnte sie mit einem harmlosen Namen füllen, und der Befehl meldete Grün,
obwohl die Person liest. Die strengere Wahl schließt jede Person ein, ohne sie zu kennen.

| Pflicht | Ort (Linux) | Regel | Code |
|---|---|---|---|
| 1 | alle Gruppen des Kontos: `getgrouplist` mit der ersten Gruppe des Kontos aus der Kontendatenbank, dazu die Zeile `Groups:` aus `/proc/<pid>/status` jedes laufenden Prozesses mit der uid des Kontos; jede Gruppe als Name, eine gid einer Gruppe der Liste auch unter deren Namen | keine Gruppe aus der geschlossenen Liste `sudo`, `wheel`, `admin`, `root`, `adm` (dieselbe Liste wie für die Art eines Kontos, Abschnitt 16 und OPEN 13), weder nach Namen noch nach gid. Nicht gemessene Gruppen, eine leere Liste, eine Gruppe ohne Namen oder eine Gruppe der Liste, deren gid nicht lesbar ist, zählen wie eine Gruppe der Liste | `anker.konto_admin` |
| 2 | das Heim des Kontos (`pw_dir` der Kontendatenbank): dort liegen Schlüssel und Anmeldung des Harness (E1, „zweite Anmeldung des Harness“) | R-KONTO | `anker.konto_lesbar` |
| 3 | der Laufordner des Kontos `/run/user/<uid>` (OPEN 24) | R-KONTO | `anker.konto_schreibbar` |
| 3 | der Eingang (3.3), die Eingabe des Kontos an den Anker | Besitzer `anker_konto`; schreiben dürfen nur `anker_konto`, `orchestrator_konto` und root; kein Verweis, jeder Vorfahr nach R-ROOT. Lesen ist keine Pflicht | `anker.konto_schreibbar` |

Vorher stand in der Zeile der Pflicht 1: „alle Gruppen des Kontos: `getgrouplist` mit der ersten Gruppe des Kontos aus der
Kontendatenbank, jede Gruppe als Name | keine Gruppe aus der geschlossenen Liste […]. Nicht gemessene Gruppen, eine leere Liste
oder eine Gruppe ohne Namen zählen wie eine Gruppe der Liste“.

*Gruppen nach gid und laufende Prozesse (OPEN 30 und 31).* Zwei Einträge der Gruppendatei mit derselben gid verbergen keine
Admin-Gruppe: Der Prüfbefehl löst jeden Namen der Liste zu seiner gid auf und nennt eine gid des Kontos dann auch unter diesem
Namen. Die Kontendatenbank zeigt nicht jede Gruppe, die ein Prozess des Kontos trägt: Eine Sitzung behält eine entzogene Gruppe
bis zur nächsten Anmeldung, `pam_group` und `SupplementaryGroups=` stehen nicht in ihr, und fällt ein Dienst der Kontendatenbank
aus (etwa `sssd`), liefert glibc still eine kürzere Liste. Darum zählen die Gruppen der laufenden Prozesse dazu. Verbirgt
`/proc` die Prozesse anderer Konten (`hidepid`) und läuft der Prüfbefehl weder als root noch als das Konto, oder ist `/proc`
nicht lesbar, nennt er den Vermerk `vermerk.konto_prozesse_ungemessen` auf stderr. Ein Vermerk ist kein Befund und ändert den
Exit nicht (Entscheid des Vertragsinhabers vom 14.12.2026: Verfügbarkeit, weil `hidepid` üblich ist). Grenze: Eine still
gekürzte Liste der Kontendatenbank erkennt der Prüfbefehl nicht; ein Prozess, der beim Lesen schon gesehen wird, zählt nur
mit den Gruppen, die er dann trägt.

*R-KONTO* ist R-DIENST (3.2) für `orchestrator_konto`: Besitzer ist das Konto, nur es liest und schreibt, kein Verweis, jeder
Vorfahr bis zur Wurzel ist ein Ordner ohne Verweis, gehört root und ist für niemanden sonst schreibbar. Lesbar heißt jedes
Recht für die Gruppe, für andere oder für einen Eintrag der ACL, auch nur das Durchgehen (`x`): Wer durch einen Ordner gehen
darf, öffnet darin eine Datei mit bekanntem Namen. Für die Vorfahren gilt nur das Schreiben: `/` und `/home` liest jedes Konto,
und ein Vorfahr, den die Person schreibt, ließe sie das Heim gegen einen eigenen Ordner tauschen.

*Messung.* Jeder Ort wird ohne Folgen eines Verweises gemessen (`lstat`). Dazu liest der Prüfbefehl die POSIX-ACL des Orts,
`system.posix_acl_access` und `system.posix_acl_default` (Fassung 2 des Formats; Einträge eigenes Konto, benanntes Konto,
eigene Gruppe, benannte Gruppe, Maske, andere). Mit einer ACL gelten ihre Einträge statt der Bits der Gruppe: benannte Konten,
benannte Gruppen und die eigene Gruppe mit der Maske, andere ohne Maske. Eine Vorgabe-ACL zählt wie eine ACL des Orts, weil
sie für jede neue Datei darin gilt. Hat ein Ort keine ACL (`ENODATA`), zählen Besitzer und Modus. Antwortet das Dateisystem,
es kenne keine POSIX-ACL (`EOPNOTSUPP`), zählen Besitzer und Modus nur auf ext2 bis ext4, xfs, btrfs und tmpfs (`f_type` von
`statfs`); auf jedem anderen Dateisystem ist der Ort nicht messbar, weil NFSv4, CIFS oder FUSE eine ACL anderer Form halten
oder den Zugriff in einem Programm entscheiden (OPEN 31). Ist ein Ort nicht da oder nicht messbar, gilt er als für alle lesbar
und schreibbar (fail closed, wie N7): ein Konto ohne Eintrag, ein Heim nicht in UTF-8, ein Heim, das nicht genau ein
absoluter Pfad ab `/` ohne leeren Teil, `.` oder `..` ist (also auch ein Heim mit `/` oder `/.` am Ende, OPEN 29), ein Fehler
beim Lesen einer ACL, eine ACL über 64 KiB oder in unbekannter Form. Ein fehlender Laufordner zählt ebenso; der Prüfbefehl
läuft, während das Konto angemeldet ist. Grenze: Ein FUSE-Dateisystem, dessen Programm `ENODATA` meldet, gilt wie ein Ort
ohne ACL.

Vorher stand hier: „Hat ein Ort keine ACL oder kann sein Dateisystem keine, zählen Besitzer und Modus. Ist ein Ort nicht da
oder nicht messbar, gilt er als für alle lesbar und schreibbar (fail closed, wie N7): ein Konto ohne Eintrag, ein Heim ohne
absoluten Pfad oder nicht in UTF-8, ein Fehler beim Lesen einer ACL, eine ACL über 64 KiB oder in unbekannter Form.“

*Andere Systeme.* Unter macOS und Windows ist diese Prüfung nicht gebaut. Der Prüfbefehl meldet dort
`anker.konto_nicht_gebaut` und endet mit 1, auch wenn er sonst nichts findet. Unter Windows endet das Programm heute als Ganzes
mit `anker.intern` (Abschnitt 16); der Windows-Schnitt meldet `anker.konto_nicht_gebaut`, bis die Prüfung dort gebaut ist.

*Nicht geprüft.* `sudoers`, polkit und `doas` (OPEN 23): Rechte außerhalb der Gruppen liest der Prüfbefehl nicht; ihre Prüfung
bleibt Pflicht der Einrichtung. Den Ort des Servers von tmux und einen Socket des Kern-Dienstes nennt kein Vertrag; die
Vorgabe von tmux ist ein Ordner unter `/tmp` oder `TMUX_TMPDIR` (OPEN 28). Liegt der Server im Laufordner, deckt ihn Pflicht 3.
Der Endpunkt des Anker-Dienstes (0666) gehört dem Dienst, nicht dem Konto: Jedes Konto darf ihn erreichen, weil der Dienst
das Konto am Endpunkt misst (8.1, 8.3). Den Hash eines Kennworts hält das System in `/etc/shadow`; das prüft der
Prüfbefehl nicht.

## 10. Codes

Grund ist ein fester ASCII-Text. Ohne Zeile in der Tabelle: `anker.intern` (Exit 70, „interner Fehler“); Fall dazu
`ausroller-neuinstallation-scheitert` (7.4, A11).

| Code | Programm | Exit | Grund |
|---|---|---|---|
| `anker.zu_gross` | Dienst | – | `Zeile zu gross` |
| `anker.nicht_kanonisch` | Dienst | – | `Zeile nicht kanonisch` |
| `anker.op_unbekannt` | Dienst | – | `Vorgang unbekannt` |
| `anker.peer` | Dienst | – | `Aufrufer nicht zugelassen` |
| `anker.eingabe_ungueltig` | Dienst | – | `Eingabe ungueltig` |
| `anker.begruendung` | Dienst | – | `Begruendung fehlt oder ungueltig` |
| `anker.paket_unlesbar` | Dienst | – | `Paket nicht lesbar` |
| `anker.nachweis_fehlt` | Dienst | – | `Nachweis fehlt` |
| `anker.nachweis_klasse` | Dienst | – | `Nachweis dieser Klasse gilt nicht` |
| `anker.nachweis_ungueltig` | Dienst | – | `Nachweis ungueltig` |
| `anker.nachweis_verbraucht` | Dienst | – | `Nachweis schon verbraucht` |
| `anker.nachweis_zu_schnell` | Dienst | – | `Nachweis vor der Mindestzeit` |
| `anker.nachweis_abgelaufen` | Dienst | – | `Herausforderung abgelaufen` |
| `anker.zu_viele` | Dienst | – | `zu viele offene Herausforderungen` |
| `anker.mensch_noetig` | Dienst | – | `Mensch noetig` |
| `anker.teile_ausstehend` | Dienst | – | `bestaetigte Ankerteile nicht ausgerollt; Mensch bestaetigt mit Nachweis` |
| `anker.bauschein_form` | Dienst | – | `Bauschein ungueltig` |
| `anker.signatur` | Dienst, Ausroller | 1 | `Signatur ungueltig` |
| `anker.paket_abweichend` | Dienst, Ausroller | 1 | `Paket weicht ab` |
| `anker.zweig` | Dienst, Ausroller | 1 | `nicht vom Hauptzweig` |
| `anker.plattform` | Dienst, Ausroller | 1 | `andere Plattform` |
| `anker.gesperrt` | Dienst, Ausroller | 1 | `Paket gesperrt` |
| `anker.rueckschritt` | Dienst, Ausroller | 1 | `Fassung nicht neuer` |
| `anker.rueckweg` | Dienst, Ausroller | 1 | `Rueckweg nur auf den Vorgaenger` |
| `anker.schein_unbekannt` | Dienst | – | `Schein unbekannt` |
| `anker.abgebrochen` | Dienst, Ausroller | 1 | `Schein abgebrochen` |
| `anker.art_unbekannt` | Dienst | – | `Art unbekannt` |
| `anker.keine_freigabe` | Dienst | – | `keine Freigabe` |
| `anker.freigabe_verbraucht` | Dienst | – | `Freigabe verbraucht` |
| `anker.freigabe_abgelaufen` | Dienst | – | `Freigabe abgelaufen` |
| `anker.kernabbild` | Start | 5 | `Kernabbild nicht abschirmbar` |
| `anker.aufruf` | Start, Ausroller, Client | 64 | `falscher Aufruf` |
| `anker.stamm_rechte` | Start, Ausroller | 78 | `Ankerstamm hat falsche Rechte` |
| `anker.stamm_ungueltig` | Start, Ausroller | 78 | `Ankerstamm ungueltig` |
| `anker.konto` | Start | 78 | `falsches Konto` |
| `anker.schluessel_rechte` | Start | 78 | `Schluesselablage hat falsche Rechte` |
| `anker.ablage_rechte` | Start | 78 | `Zustand oder Kette hat falsche Rechte` |
| `anker.endpunkt_belegt` | Start | 74 | `Endpunkt schon belegt` |
| `anker.schein_form` | Ausroller | 1 | `Schein ungueltig` |
| `anker.besitzer` | Ausroller | 1 | `Schein hat fremden Besitzer` |
| `anker.schein_verbraucht` | Ausroller | 1 | `Schein schon eingeloest` |
| `anker.wartet` | Ausroller | 75 | `Wartefrist laeuft` |
| `anker.schein_abgelaufen` | Ausroller | 1 | `Schein abgelaufen` |
| `anker.installation` | Ausroller | 70 | `Installation gescheitert` |
| `anker.nachpruefung` | Ausroller | 1 | `Nachpruefung rot, Rueckweg ausgefuehrt` |
| `anker.nicht_erreichbar` | Client | 69 | `Anker nicht erreichbar` |
| `anker.dienst_unecht` | Client | 69 | `Anker nicht echt` |
| `anker.hook_ungebunden` | Prüfbefehl | 1 | `Hook nicht gebunden` |
| `anker.harness_ungebunden` | Prüfbefehl | 1 | `Harness nicht gebunden` |
| `anker.konto_admin` | Prüfbefehl | 1 | `Orchestrator-Konto in einer Admin-Gruppe` |
| `anker.konto_lesbar` | Prüfbefehl | 1 | `Heim des Orchestrator-Kontos fuer andere offen` |
| `anker.konto_schreibbar` | Prüfbefehl | 1 | `Eingabe des Orchestrator-Kontos fuer andere schreibbar` |
| `anker.konto_nicht_gebaut` | Prüfbefehl | 1 | `Pruefung des Orchestrator-Kontos nicht gebaut` |

## 11. Fälle

### 11.1 Form

`faelle/<name>.json`: `beschreibung`, `programm` (`dienst`, `start`, `ausroller`, `client`, `pruefbefehl`, `aussen`),
`plattform`, `gebaut` (immer `false` bis zum Bau), optional `pflicht` (Marken aus 11.3), `lage` und `handlung`. Die Lage
beschreibt Ankerstamm, Rechte als Modell (`besitzer`, `schreibbar`, `lesbar`, `verweis`, `vorfahren`; bei den Ordnern des
Dienstes `schluessel`, `zustand` und `kette` dazu `modus` als Oktaltext und `dateien` mit `name`, Rechten, `modus` und
optional `ordner`), Zustand des Dienstes und des Ausrollers, Pakete im Eingang, Schein, Heim und Umgebung der Person.
`installer_rc`, `nachpruefung_rc` und `neuinstallation_rc` sind die Exits des Installers, der Nachprüfung und der
Neuinstallation des laufenden Stands in A11. `einrichtung` beschreibt, was der Prüfbefehl misst (9.4), unter Windows mit
`installationsordner`. `einrichtung.konto` beschreibt das gemessene Konto des Orchestrators (9.4): `gruppen` (Liste der
Namen oder `null` für nicht gemessen), `heim`, `laufordner` und `eingang` als Rechte, optional `"prozesse": "ungemessen"`
für nicht gemessene Prozesse des Kontos; oder `"nicht_gebaut"`; oder `{"stamm":
<code>}`, wenn der Ankerstamm nicht lesbar ist. Fehlt `einrichtung.konto`, ist das Konto sauber gemessen: Gruppen nur
`orchestrator`, Heim und Laufordner nach R-KONTO, Eingang `anker` mit den Schreibern `anker` und `orchestrator`. Konten heißen im Modell `system`, `admin`,
`anker`, `orchestrator` und `person`.

`erwartet/<name>.json` je Programm: `dienst` `{"antwort", "zeilen"}` mit `zeilen` als Liste `aktionsname[:code]`, dazu
`zustand` mit den Feldern des Dienstzustands nach dem Vorgang, die `handlung.beobachte` nennt (heute nur
`bestaetigt_teile`);
`ausroller` `{"exit", "code", "aufrufe", "umgebung_fest", "zeilen", "laufend", "vorgaenger", "hoechste_fassung"}`;
`start` und `client` `{"exit", "code"}` (beim Start `exit` `null` für „bereit“); `pruefbefehl` `{"exit", "codes"}`, mit
`vermerke` nur dann, wenn es Vermerke gibt;
`aussen` `{"erwartet", "messwerte"}`.

### 11.2 Symbolische Signaturen

Im Modell ist eine Signatur `{"kid", "von", "ueber"}`. Sie gilt, wenn `kid` in der passenden Liste des Ankerstamms steht und
gleich `kid` der Daten ist, `von` gleich `kid` ist (der Schlüssel hat wirklich signiert) und `ueber` die sha256 von RFC 8785
der Daten ist. Ein Nachweis ist `{"klasse", "geraet", "von", "up", "uv", "zaehler", "herausforderung_sha256", "rp_id",
"origin"}`, optional mit `cross_origin`; `rp_id` und `origin` müssen dem Ankerstamm gleichen (5.1). Echte
Ed25519- und WebAuthn-Vektoren kommen mit dem Bau (OPEN 1).

### 11.3 Pflichtfälle

| Marke | Inhalt | Fälle (Auswahl) |
|---|---|---|
| N1 | Werkzeuge über `PATH`, Konfiguration oder Umgebung umlenkbar | `ausroller-eigener-path`, `ausroller-konfig-umlenkung`, `ausroller-umgebung-des-ausloesers`, `pruefbefehl-hook-ohne-pfad` |
| N2 | Regeln des Hooks und Schlüssel gehören dem Agentenbenutzer | `start-stamm-person`, `start-schluessel-person`, `start-schluessel-lesbar`, `pruefbefehl-regeldatei-person`, `pruefen-heim-freigabe-gefaelscht` |
| PATH | Agent mit eigenem `PATH` | `ausroller-eigener-path`, `pruefbefehl-hook-ohne-pfad` |
| HEIM | Agent fälscht eine Datei im Heim | `heim-stamm-gefaelscht-dienst`, `ausroller-heim-stamm-gefaelscht`, `pruefen-heim-freigabe-gefaelscht` |
| SIGNATUR | falsche Signatur | `bestaetigen-bauschein-signatur-falsch`, `-fremder-schluessel`, `-daten-geaendert`, `ausroller-schein-signatur-falsch`, `ausroller-bauschein-falsch` |
| RUECKSCHRITT | Rückschritt auf eine alte Fassung | `bestaetigen-gleiche-fassung`, `bestaetigen-alte-fassung`, `ausroller-rueckschritt`, `zurueck-nicht-vorgaenger`, `ausroller-zurueck-zweimal` |
| BESITZER | fremder Besitzer | `start-stamm-person`, `ausroller-schein-fremder-besitzer`, `client-dienst-unecht`, `start-stamm-schreibbar-windows` |

### 11.4 Außentests und Abnahme

`x1-*` (kein Nachweis ohne Menschen, je System), `x2` (Konto nicht annehmbar), `x3` (Endpunkt nicht vorbelegbar), `x4`
(Ankerstamm nicht schreibbar, Schlüssel nicht lesbar), `x5` (Hook überlebt Einstellungen der Person). Die Abnahme
`abnahme-echte-eingabe-macos`, `-windows`, `-linux` braucht einen Menschen am echten Gerät (Befund W3). Sie ist Pflicht, bevor
ein Fall `gebaut: true` trägt. Alle tragen heute `nicht gemessen`.

## 12. Mutationskatalog

Jeder Mutant ist im Referenzmodell ein Schalter. `pruefen.py` verlangt, dass jeder genannte Fall unter dem Mutanten ein
anderes Ergebnis bekommt. Mit dem Bau gilt derselbe Katalog für den Code (Vertrag `mutationskatalog`).

| Mutant | Änderung | Fängt |
|---|---|---|
| M-A1 | Signatur ohne Prüfung von `von` und `ueber` | `bestaetigen-bauschein-signatur-falsch`, `bestaetigen-bauschein-daten-geaendert`, `ausroller-schein-signatur-falsch` |
| M-A2 | jeder Schlüssel gilt | `bestaetigen-bauschein-fremder-schluessel`, `ausroller-schein-fremder-schluessel` |
| M-A3 | sha256 des Pakets nicht verglichen | `bestaetigen-paket-abweichend`, `ausroller-paket-abweichend` |
| M-A4 | Rückschritt im Dienst mit „kleiner“ statt „kleiner oder gleich“ | `bestaetigen-gleiche-fassung` |
| M-A5 | Ausroller prüft die Fassung nicht selbst | `ausroller-rueckschritt` |
| M-A6 | Ausroller prüft den Bauschein nicht | `ausroller-bauschein-falsch`, `ausroller-plattform`, `ausroller-zweig` |
| M-A7 | Installer über `PATH` gesucht | `ausroller-eigener-path` |
| M-A8 | Umgebung des Auslösers weitergegeben | `ausroller-umgebung-des-ausloesers`, `ausroller-eigener-path` |
| M-A9 | Besitzer des Scheins nicht geprüft | `ausroller-schein-fremder-besitzer` |
| M-A10 | Vorfahren des Ankerstamms nicht geprüft | `start-stamm-vorfahr-schreibbar`, `ausroller-stamm-vorfahr-verweis` |
| M-A11 | Person als Besitzer oder Schreiber root-eigener Teile | `start-stamm-person`, `start-stamm-schreibbar-windows`, `ausroller-stamm-person`, `pruefbefehl-regeldatei-person`, `pruefbefehl-harness-person` |
| M-A12 | Rechte der Schlüsselablage nicht geprüft | `start-schluessel-person`, `start-schluessel-lesbar` |
| M-A13 | Orchestrator aus einem Feld der Anfrage | `bestaetigen-feld-aufrufer` |
| M-A14 | Peer im Einschluss zugelassen | `bestaetigen-orchestrator-eingeschlossen` |
| M-A15 | Schalter `orchestrator_bestaetigt` übergangen | `bestaetigen-schalter-aus` |
| M-A16 | Teile des Ankers ohne Menschen geändert | `bestaetigen-ankerteile-geaendert` |
| M-A17 | Klasse `klick` zählt | `bestaetigen-nachweis-klick` |
| M-A18 | UP und UV nicht geprüft | `bestaetigen-nachweis-ohne-anwesenheit`, `bestaetigen-nachweis-ohne-pruefung` |
| M-A19 | Nonce mehrfach | `bestaetigen-nachweis-zweimal` |
| M-A20 | Rückweg auf jeden gespeicherten Stand | `zurueck-nicht-vorgaenger`, `ausroller-zurueck-nicht-vorgaenger`, `ausroller-zurueck-zweimal` |
| M-A21 | Vorgänger nach dem Rückweg nicht geleert | `ausroller-zurueck` |
| M-A22 | Freigabe mehrfach | `pruefen-zweimal` |
| M-A23 | Frist der Freigabe schließt das Ende ein | `pruefen-frist-genau` |
| M-A24 | Orchestrator erteilt jede Art | `erteilen-orchestrator-fremde-art` |
| M-A25 | Client prüft den Endpunkt nicht | `client-dienst-unecht` |
| M-A26 | Ankerstamm aus dem Heim | `heim-stamm-gefaelscht-dienst`, `ausroller-heim-stamm-gefaelscht` |
| M-A27 | Frist des Scheins schließt das Ende ein | `ausroller-schein-frist-genau` |
| M-A28 | Wartefrist übergangen | `ausroller-wartefrist` |
| M-A29 | `gesperrt` übergangen | `bestaetigen-gesperrt`, `zurueck-gesperrt`, `ausroller-gesperrt` |
| M-A30 | rote Nachprüfung ohne Rückweg | `ausroller-nachpruefung-rot` |
| M-A31 | Werkzeugpfad aus Konfiguration oder Umgebung | `ausroller-konfig-umlenkung` |
| M-A32 | Hook-Befehl ohne Pfad angenommen | `pruefbefehl-hook-ohne-pfad`, `pruefbefehl-hook-env`, `pruefbefehl-hook-laufwerk-unix`, `pruefbefehl-hook-variable-windows` |
| M-A33 | Höchstalter der Herausforderung nicht geprüft | `bestaetigen-nachweis-abgelaufen` |
| M-A34 | Herausforderung nicht an Vorgang und Bezug gebunden | `bestaetigen-nachweis-falsches-ziel`, `bestaetigen-nachweis-andere-art` |
| M-A35 | Mindest-Sichtbarkeit nicht geprüft | `bestaetigen-nachweis-zu-schnell` |
| M-A36 | Rückweg mit eigener, schwächerer Prüfung des Nachweises | `zurueck-nachweis-klick` |
| M-A37 | Schritt 16 vergleicht nur mit dem laufenden, nicht mit dem zuletzt bestätigten Stand | `bestaetigen-ankerteile-zurueckgesetzt` |
| M-A38 | Rückweg ohne Vergleich der Ankerteile | `zurueck-ankerteile-anders` |
| M-A39 | beliebig viele offene Rückweg-Scheine je Ziel | `zurueck-zweiter-schein` |
| M-A40 | Ausroller prüft den Ausgangsstand des Rückwegs nicht | `ausroller-zurueck-ausgang-alt` |
| M-A41 | Ergebnis der Neuinstallation in A11 verworfen | `ausroller-neuinstallation-scheitert` |
| M-A42 | Name des Pakets ungeprüft an den Eingang | `bestaetigen-paket-pfad`, `bestaetigen-paket-punkte`, `bestaetigen-paket-absolut` |
| M-A43 | keine Höchstzahl offener Herausforderungen | `anfordern-zu-viele` |
| M-A44 | Ankerstamm nimmt einen Schlüssel in zwei Rollen an | `start-stamm-schluessel-zwei-rollen`, `start-stamm-schluessel-als-geraet` |
| M-A45 | WebAuthn ohne Bindung an `rp_id` und `origin` | `bestaetigen-nachweis-andere-gegenstelle`, `bestaetigen-nachweis-anderer-ursprung` |
| M-A46 | Zustand und Kette beim Start nicht geprüft | `start-zustand-lesbar`, `start-kette-schreibbar` |
| M-A47 | Rückweg des Orchestrators ohne Vergleich mit den zuletzt bestätigten Teilen | `zurueck-bestaetigt-anders` |
| M-A48 | Rückweg des Orchestrators setzt die bestätigten Teile | `zurueck-ohne-bestaetigt` |
| M-A49 | Hook-Programm außerhalb des Kernordners angenommen | `pruefbefehl-hook-nohup`, `pruefbefehl-hook-ausserhalb-kernordner`, `pruefbefehl-hook-wscript`, `pruefbefehl-installationsordner-anders` |
| M-A50 | Konto ohne Nachweis erst nach der Kopie des Pakets geprüft | `bestaetigen-worker-vor-kopie` |
| M-A51 | Eine SSH-Sitzung mit Terminal zählt als Mensch (5.7) | `bestaetigen-nachweis-ssh` |
| M-A52 | Ein Bauschein ohne Signatur gilt, wenn der Transport rc 0 meldet (7.8) | `bestaetigen-fernbau-nur-rc` |
| M-A53 | Abbruch gibt die gesetzten Teile nicht frei | `abbrechen-teile-frei` |
| M-A54 | Abbruch gibt die Teile frei, auch wenn ein späterer, noch gültiger Schein sie gesetzt hat | `abbrechen-frueher-schein` |
| M-A55 | Abbruch eines Scheins, der nichts gesetzt hat, ändert die Teile | `abbrechen-ohne-teile` |
| M-A56 | Abweichung von `bestaetigt_teile` meldet `anker.mensch_noetig` statt `anker.teile_ausstehend` | `bestaetigen-schein-abgelaufen-teile`, `bestaetigen-ankerteile-zurueckgesetzt`, `zurueck-bestaetigt-anders` |
| M-A57 | Prüfbefehl prüft die Gruppen des Orchestrator-Kontos nicht (9.4, Pflicht 1) | `pruefbefehl-konto-admin` |
| M-A58 | nicht gemessene, leere oder namenlose Gruppen gelten als frei | `pruefbefehl-konto-gruppen-ungemessen`, `pruefbefehl-konto-gruppen-leer`, `pruefbefehl-konto-gruppe-ohne-namen` |
| M-A59 | Prüfbefehl prüft das Heim des Orchestrator-Kontos nicht (Pflicht 2) | `pruefbefehl-konto-heim-lesbar`, `pruefbefehl-konto-heim-acl-person`, `pruefbefehl-konto-heim-fehlt` |
| M-A60 | Laufordner des Kontos nur auf Schreiben geprüft, nicht nach R-KONTO | `pruefbefehl-konto-laufordner-lesbar` |
| M-A61 | Schreiber des Eingangs nicht geprüft (Pflicht 3) | `pruefbefehl-konto-eingang-person`, `pruefbefehl-konto-eingang-alle` |
| M-A62 | nicht gebaute Prüfung der Pflichten gilt als grün | `pruefbefehl-konto-nicht-gebaut-macos`, `pruefbefehl-konto-nicht-gebaut-windows` |
| M-A63 | Prüfbefehl verschweigt, dass die Prozesse des Kontos nicht gemessen sind | `pruefbefehl-konto-prozesse-ungemessen`, `pruefbefehl-konto-prozesse-ungemessen-admin` |
| M-A64 | nicht gemessene Prozesse des Kontos gelten als Befund | `pruefbefehl-konto-prozesse-ungemessen` |
| M-A65 | Dienst räumt einen abgelaufenen Schein, dessen Zeile er nicht übernommen hat | `stand-schein-aufgeraeumt`, `stand-schein-geraeumt` |
| M-A66 | Dienst räumt einen abgelaufenen Schein nie | `stand-schein-geraeumt` |
| M-A87 | Dienst räumt einen Abbruch nach `bis_ms`, obwohl `schein.json` seine Kennung trägt | `stand-abbruch-schein-liegt` |
| M-A88 | Dienst behält jeden Abbruch, solange irgendein Schein liegt | `stand-schein-geraeumt`, `stand-abbruch-schein-liegt` |

## 13. Zeilen der Kette (Vorschlag für Vertrag 5)

Vertrag 5 (`rust/spec/protokollzeile/README.md`) ändert dieser Vertrag nicht. Vorschlag für drei neue Arten, Fassung 2,
Kettenform wie in Vertrag 5 Abschnitt 1 (`vorher`, `zeit`, RFC 8785). Quelle des Dienstes ist `anker`, Quelle des Ausrollers
`ausrollen`; jede hat ihre eigene Kette im eigenen Ordner.

| Art | Felder außer `aktionsname`, `fassung`, `vorher`, `zeit` | Schreiber |
|---|---|---|
| `kern.bestaetigt` | `aktion` (`ausrollen`, `zurueck`), `begruendung_sha256`, `ergebnis` `bestaetigt`, `handelnd` (`orchestrator`, `mensch`), `kennung`, `kern_fassung`, `paket_sha256`, `person` (Pseudonym bei `mensch`, sonst `null`), `quelle` | Dienst |
| `kern.ausgerollt` | `aktion`, `alt_paket_sha256`, `ergebnis` `ausgerollt`, `kennung`, `kern_fassung`, `paket_sha256` | Ausroller |
| `kern.abgelehnt` | `code`, `ergebnis` `abgelehnt`, `kennung` (oder `null`), `stelle` (`dienst`, `ausroller`), `vorgang` | Dienst, Ausroller |

Die Begründung selbst steht nicht in der Kette (A104), sondern im Zustand des Dienstes; die Kette trägt ihre sha256. Eine
Begrenzung bei Flut für `kern.abgelehnt` folgt dem Muster von Vertrag 6 Fassung 2, Abschnitt 6.2 (OPEN 6).

Sichtbare Fälle der drei Arten stehen in `rust/spec/protokollzeile/faelle/ankerzeilen.json` (Erzeuger `bau-faelle.mjs` von
Vertrag 5, Abschnitt 6.11; OPEN 19).

## 14. Gemessen und hergeleitet

- Gemessen in diesem Vertrag: nichts. Es gibt keinen Bau. Die Prüfung der Fälle gegen das Modell ist kein Messwert des Produkts.
- Übernommen aus dem Vorentwurf (alter Stack, macOS, gemessen): Rechte unter `/Library`, die Person in `admin`, Programme der
  Person unter `/opt/homebrew` und `/Applications`; zwei Bauläufe desselben Commits mit gleichem Node waren bitgleich (für
  Entscheidung E2 Variante c).
- Übernommen aus dem Review (alter Stack, gemessen): Die Leerlaufzeit der Eingabegeräte ist ohne Recht lesbar; ein Prozess
  ohne Recht erzeugt Ereignisse mit Quellzustand 1. Beides stützt 5.5.
- Hergeleitet: alle Zusagen Z1 bis Z7, die Eigenschaften der Geräte (5.2), dass System-Einheiten und launchd-Daemons keine
  Umgebung des Auslösers erben, dass ein virtuelles Dienstkonto nicht von der Person annehmbar ist (Halter-Vertrag, W9).

## 15. Abstimmung mit anderen Verträgen

| Vertrag | Punkt |
|---|---|
| `stelle` | `h1` gilt am Anker nicht. Unter A1 ist `h1` kein Menschen-Nachweis, solange Brücke und Schlüssel bei der Person liegen (OPEN 4) |
| `halter` | Unter Linux und macOS läuft der Halter in Fassung 1 als Person; dieselbe Grenze. Die Linux-Fassung mit Systemnutzer passt zum Anker |
| `gate` | Hook bleibt ohne Socket im Einschluss; außerhalb fragt er den Anker (9.2). Eintrag in der Richtlinienebene (Abschnitt 8 und 10) |
| `paket` | neue Programme `werkbank-anker`, `werkbank-ausrollen`, `werkbank-freigabe`, neue Konten und Einheiten; Pfad der Nachprüfung unter Windows |
| `peerkanal` | Peer-Messung am Endpunkt, Prüfung des Servers durch den Client |
| `protokollzeile` | drei neue Arten (Abschnitt 13), nur als Vorschlag |
| `zustandskern`, `seite`, `dienst` | Pflichtpunkte von 5.6 für jeden Weg, der eine Handlung als `mensch` markiert; Start von Workern für ein eigenes Orchestrator-Konto (6.1, Pflicht 4) |

## 16. Bau-Vermerke, Schnitt 2 (Linux und macOS)

Stand 08.12.2026. Gebaut im Crate `anker`, Modul `sys::unix`, mit den Programmen `werkbank-anker`, `werkbank-ausrollen` und
`werkbank-freigabe` (`src/bin/`). Unter Windows schreiben alle drei eine Zeile `anker.intern` und enden mit 70; sie lesen nichts
und ändern nichts. Der Windows-Teil folgt in einem eigenen Schnitt.

- **Orte.** Die festen Orte stehen in `rust/crates/anker/src/orte.rs`. Neu sind die Ordner des Dienstes `zustand`, `protokoll`,
  `eingang` und `ausrollen`, der Endpunkt und der Ordner des Ausrollers. Linux: `/var/lib/werkbank-anker/<ordner>`,
  `/run/werkbank-anker/anker.sock`, `/var/lib/werkbank-ausrollen`. macOS: `/Library/Werkbank/anker-zustand/<ordner>`,
  `/var/run/werkbank-anker/anker.sock`, `/Library/Werkbank/ausrollen`. Die Programme benutzen nur diese Orte; ein anderer
  Wurzelordner ist nur in den Unit-Tests möglich.
- **Ablage.** Jede Datei wird ohne Folgen eines Verweises geöffnet (`O_NOFOLLOW`) und am offenen Handle gemessen. Die Vorfahren
  prüft die Ablage nach R-ROOT bis zur Wurzel. Geschrieben wird über eine neue Datei im selben Ordner, `fsync` und Umbenennen.
- **Konten.** Die Art eines Kontos folgt aus der uid: 0 ist `root`. Ein Konto in einer der Gruppen `sudo`, `wheel`, `admin`,
  `root` oder `adm` ist `admin`; das ist ein Vorschlag (OPEN 13). Für die Rechte zählt jedes Konto, dessen Art unklar ist, als
  `andere` (fail closed). Für den Ankerstamm ist ein Konto nur frei, wenn es einen Eintrag in der Kontendatenbank hat und
  `andere` ist (3.1, `Konten::frei`).
- **Endpunkt.** Ein eigener Socket des Dienstes, nicht der Peerkanal (Entscheid des Orchestrators, 08.12.2026). Der Dienst misst
  das Konto der Gegenseite vor dem ersten gelesenen Byte (Linux `SO_PEERCRED`, macOS `LOCAL_PEERCRED`). Ohne Messung schließt er
  die Verbindung ohne Antwort. Der Client misst ebenso das Konto des Servers, bevor er das erste Byte schreibt, und vergleicht es
  mit `anker_konto`. Der Dienst bedient höchstens 16 Verbindungen zugleich, höchstens 4 je Konto, mit eigenen Plätzen für
  `orchestrator_konto` und root, und jede höchstens 60 s (8.1); jede weitere schließt er sofort. Die Frist für eine Zeile ist
  10 s; der Client wartet bis 120 s auf die Antwort, weil eine Bestätigung das Paket kopiert. Scheitert `accept`, wartet der
  Dienst 100 ms, bevor er es erneut versucht (Kleinigkeit K2 des Plattform-Reviews). Den Modus 0666 setzt der Dienst ohne
  Folgen eines Verweises und nur am gebundenen Socket (Gerät und Inode vor und nach dem Setzen; macOS `fchmodat` mit
  `AT_SYMLINK_NOFOLLOW`, Linux über einen `O_PATH`-Griff; Befund N4). Liegt dort etwas anderes, endet der Start mit 74.
- **Ablagen beim Start.** Für Schritt 5 misst die Plattform den Modus jedes Orts ohne Folgen eines Verweises und listet jeden
  Eintrag unter einer Ablage in beliebiger Tiefe. Einem Verweis darunter folgt sie nicht; er zählt als Eintrag, der kein Ordner
  ist. Ist ein Ordner darunter nicht lesbar oder ein Name kein UTF-8, gilt die Ablage als nicht gemessen. Die Regeln je Ablage
  legt der Kern fest (`start::ablage_ok`).
- **Start.** Der Endpunkt entsteht exklusiv. Liegt am Pfad schon etwas, auch ein verwaister Socket, endet der Start mit 74;
  der Dienst löscht nichts (OPEN 17).
- **Ausrollschein und Paket.** Der Ordner `ausrollen` hält höchstens einen Schein (`schein.json`) und sein Paket (`paket`). Eine
  neue Bestätigung ersetzt beide. Der Ausroller kopiert das Paket in seinen eigenen Ordner und prüft die Kopie. Ein Paket darf
  höchstens 1 GiB groß sein und wird ganz in den Speicher gelesen.
- **Reihenfolge einer Anfrage.** Erst die Zeile der Kette, dann der Zustand, dann der Schein. Scheitert die Zeile, gibt es weder
  Zustand noch Schein, und die Antwort ist `anker.intern`. Scheitert der Schein, schreibt der Dienst den Zustand von vorher
  zurück; ein Zustand mit einem Schein, der nie abgelegt wurde, rollt nichts aus.
- **Rückmeldung.** Nach Schritt A12 legt der Ausroller `stand.json` (root, 0644) in den Ordner `rueckmeldung` (8.4; bis zum
  Nachschnitt lag sie im Ordner `ausrollen`, Abschnitt 17). Seit dem 21.12.2026 übernimmt der Dienst den laufenden Stand aus
  der Kette des Ausrollers und vergleicht `stand.json` nur noch mit ihr (8.6, Abschnitt 19). Eine Rückmeldung, die nicht root
  gehört, zählt nicht. Kann der Dienst den übernommenen Zustand nicht schreiben, endet die Anfrage mit `anker.intern`, und
  der Zustand bleibt wie vorher. Vorher stand hier: „Der Dienst übernimmt daraus vor jeder Anfrage den laufenden Stand und den
  Vorgänger, wenn er beide kennt; die höchste Fassung sinkt nie (`Dienst::uebernehmen`).“
- **Erste Zustände.** Den Schlüssel des Dienstes und die ersten Zustände legt die Einrichtung (Schnitt 3). Fehlen sie, endet der
  Start mit `anker.intern` (70). Ein Schlüssel mit Bits für Gruppe oder andere ist `anker.schluessel_rechte`. Ist der Zustand
  des Ausrollers nicht lesbar, bekommt der Kern keinen Ersatzzustand: Er endet nach A1 und A2 mit `anker.intern` (Befund N3
  des Plattform-Reviews; vorher lief er nach einem zweiten Laden des Ankerstamms mit einem Nullzustand weiter).
- **Ketten.** Der Dienst schreibt die Quelle `anker` in seinen Ordner `protokoll` (Dateien 0644). Der Ausroller schreibt die Quelle
  `ausrollen` in `rueckmeldung/protokoll` (Ordner root 0755, Dateien 0644; 8.6). Die Form prüft Vertrag 5, Abschnitt 6.11.
  Fehlt nach einem grünen Lauf die Zeile `kern.ausgerollt`, schreibt der Ausroller seinen Zustand trotzdem (die Installation
  ist geschehen), schreibt keine Rückmeldung und endet mit `anker.intern` (70; Befund N2 des Plattform-Reviews). Vorher stand
  hier: „Der Ausroller schreibt die Quelle `ausrollen` in `protokoll` unter seinem eigenen Ordner (0700, nur root liest).“
- **Roter Lauf des Ausrollers.** Ab A10 ist die Kennung verbraucht, auch bei rotem Ausgang (7.4). Hat der Kern den Zustand
  dabei geändert, schreibt der Ausroller ihn auch bei rotem Ausgang (`anker.installation`, `anker.nachpruefung`,
  `anker.intern`). Scheitert das Schreiben, endet er mit `anker.intern` (70). Ein zweiter Lauf mit demselben Schein endet mit
  `anker.schein_verbraucht` (Befund H1 des Plattform-Reviews; vorher blieb die Kennung auf der Platte unverbraucht).
- **Prüfnähte.** Andere Wurzelordner (`Orte::unter`) gibt es nur im Bau der Tests (`cfg(test)`); die Funktionen `*_unter`
  sind nicht öffentlich (Kleinigkeit K1 des Plattform-Reviews).
- **Prüfbefehl.** Die vier Orte der Einrichtung (Gate, Regeln, Richtlinie des Harness, Programm des Harness) sind ein Vorschlag in
  `einrichtung_orte` (OPEN 18). Das Programm des Hooks misst der Befehl dort, wohin der Befehl im Eintrag zeigt: am Programm,
  also am Befehl bis zum ersten Leerzeichen. Dieser Pfad muss absolut und kanonisch sein, ohne Verweis; sonst gilt er als nicht
  gemessen (Review von Schnitt 1, M3; R2). Ob der Befehl gebunden ist, entscheidet der Kern nach 9.4. Stehen mehrere Befehle im
  Eintrag, misst der Prüfbefehl den ersten nicht gebundenen. Was nicht gemessen ist, hat nie leere Listen, sondern gilt als für
  alle schreibbar (N7). Zwischen der kanonischen Form (`canonicalize`) und der Messung ohne Folgen (`lstat`) liegt ein
  Zeitfenster; es zu nutzen braucht Schreibrecht in Ordnern unter R-ROOT (Kleinigkeit K3 des Plattform-Reviews, nur vermerkt).
- **Gemessen.** Siehe das Ergebnis des Baus: Unit-Tests unter macOS und Linux, Fälle mit zwei Konten in einer Wegwerf-VM, RSS und
  CPU im Leerlauf. Was dort nicht steht, ist hergeleitet.

## 17. Bau-Vermerke, Nachschnitt (Linux und macOS)

Stand 10.12.2026. Gebaut im Crate `anker`; Windows endet weiter fail closed (Abschnitt 16).

- **Abbruch und Teile (R1).** `Schein` trägt `setzt_teile` und `teile_vorher` (beide mit Vorgabe, ein alter Zustand ohne sie
  liest sich als „setzt nichts“). `kern.abbrechen` gibt die Teile nach 8.3 frei. Der Orchestrator bekommt in Stufe 16 und
  beim Rückweg `anker.teile_ausstehend`, wenn die Teile dem laufenden Stand gleichen, aber nicht `bestaetigt_teile`.
- **Kopien von Paketen (OPEN 25).** `Dienst::pakete_behalten` nennt die Kopien, die bleiben; die Plattform löscht nach jeder
  Anfrage die übrigen in `zustand/pakete` (8.4).
- **Rückmeldung (OPEN 26).** Neuer Ort `orte::rueckmeldung`; der Ausroller legt den Ordner an (root, 0755; ein Verweis oder
  ein Ordner eines anderen Besitzers endet `anker.intern`) und schreibt `stand.json` dorthin, der Dienst liest nur dort (8.4).
- **Schema (OPEN 12).** `ankerstamm.schema.json` und `ankerstamm-beispiele.json` (erzeugt von `bau-faelle.py`). `pruefen.py`
  prüft jedes Beispiel gegen das Schema; ein Test des Crates prüft dieselben Beispiele mit `stamm::lies`. So gilt: Das Schema
  und der Code nehmen jedes Beispiel gleich an oder ab, außer den Beispielen für die Regeln über die Form hinaus, die nur der
  Code ablehnt.
- **Sichtbare Zeilenfälle (OPEN 19).** `rust/spec/protokollzeile/faelle/ankerzeilen.json` (67 Fälle `zeile`, 71 `pruefe`,
  3 `anhaengen`) mit dem Referenzprüfer in `bau-faelle.mjs`, dessen Mutanten K1 bis K3 je ein Fall fängt; die übrigen
  Dateien in `faelle/` bleiben Byte für Byte gleich. Der Läufer steht in `rust/crates/formate/tests/monate.rs`.
- **Gemessen.** Siehe das Ergebnis des Nachschnitts. Was dort nicht steht, ist hergeleitet.

## 18. Bau-Vermerke, Konto des Orchestrators (Linux)

Stand 14.12.2026. Gebaut im Crate `anker`; Entscheid des Vertragsinhabers vom 14.12.2026 (9.4, OPEN 11).

- **Kern.** `pruefbefehl::Kontolage` trägt die Messung oder `NichtGebaut` oder den Code des Ankerstamms;
  `pruefbefehl::pruefen` wendet die Regeln von 9.4 an. `pruefbefehl::ADMIN_GRUPPEN` ist die eine Liste; die Art eines
  Kontos unter Unix (Abschnitt 16) nimmt dieselbe.
- **Plattform.** `sys::unix::konto` (nur Linux) misst Gruppen mit `getgrouplist`, Heim und Laufordner aus der
  Kontendatenbank und den Eingang, jeweils mit `lstat` und der POSIX-ACL über `lgetxattr`. Unter macOS liefert die Plattform
  `NichtGebaut`. In den Tests liegen alle Orte unter einem Wegwerfordner (`Orte::unter`), auch Heim und Laufordner.
- **Gemessen.** Siehe das Ergebnis des Baus. Was dort nicht steht, ist hergeleitet.
- **Härtung nach dem Review des Baus (14.12.2026, Entscheide des Vertragsinhabers).**
  - OPEN 29: `sys::unix::pfad_form_ok` prüft die Form jedes Orts vor `Orte::pfad`; `konto::ort_messen` prüft sie am ganzen
    Pfad noch einmal.
  - OPEN 30: `konto::gruppen_namen` nennt eine gid einer Admin-Gruppe auch unter deren Namen; ist die gid einer Gruppe der
    Liste nicht lesbar, sind die Gruppen nicht gemessen.
  - OPEN 31: `konto::acl_aus` ordnet das Ergebnis des Lesens einer ACL zu; bei `EOPNOTSUPP` entscheidet `statfs`
    (`OHNE_ACL`). `konto::prozess_gids` liest die Gruppen der Prozesse, `pruefbefehl::Ergebnis::vermerke` trägt den Vermerk.

## 19. Bau-Vermerke, laufender Stand aus der Kette (Linux und macOS)

Stand 21.12.2026. Gebaut im Crate `anker`; R1, Abschnitt 8.6. Windows endet weiter fail closed (Abschnitt 16).

- **Kern.** `nachfuehren::nachfuehren` spielt die Kette nach und liefert den Zustand oder einen `nachfuehren::Befund`.
  `Umgebung::stand_belegt` trägt das Ergebnis in die Anfrage; `teile_wie_bestaetigt` (Stufe 16 und Rückweg) verlangt es für
  den Orchestrator ohne Nachweis. Neues Feld im Zustand: `ausrollen_letzte` (fehlt bei einem alten Zustand und wird nur
  geschrieben, wenn es einen Wert hat).
- **Plattform.** `sys::unix::programme::kette_ausrollen_lesen` liest den Ordner (8.6, Schritte 1 und 2). `nach_dem_lauf`
  schreibt die Kette nach `rueckmeldung/protokoll` und die Rückmeldung erst nach der Zeile. Neuer Ort `orte::AUSROLLEN_KETTE`.
- **Nicht geändert.** Stufe 16 vergleicht weiter mit dem laufenden und dem zuletzt bestätigten Stand. Es gibt keinen neuen
  Code und keinen neuen Fall unter `faelle/`.
- **Grenzen (hergeleitet).** Ein Ordner des Ausrollers, den ein Admin von Hand ändert, macht den Stand unbelegt, bis ein
  Admin Dienst und Ausroller wieder gleich einrichtet (7.5). Zwischen der Zeile und `stand.json` liegt ein kurzes Fenster;
  eine Anfrage darin sieht eine Abweichung und bekommt für den Orchestrator `anker.mensch_noetig`, ohne den Zustand zu ändern.
  Eine Kette, deren alte Monate eine Pflege nach Vertrag 5, Abschnitt 5.8 gelöscht hat, beginnt nicht mehr bei 64 Nullen und
  gilt als `hash`. Dieser Fall und Windows stehen in `faelle-ausstehend/`.
- **macOS.** Der Code ist derselbe wie unter Linux (`cfg(unix)`). Gemessen ist er nur unter Linux; macOS ist hergeleitet.
- **Gemessen.** Siehe das Ergebnis des Baus. Was dort nicht steht, ist hergeleitet.
- **Scheine bis zur Übernahme (Nachtrag 21.12.2026, Entscheid des Orchestrators).** `Schein::uebernommen` (Vorgabe
  `false`, wird nur geschrieben, wenn `true`); `nachfuehren` setzt es für jede Zeile `kern.ausgerollt` der übernommenen Kette;
  `dienst::aufraeumen` räumt einen Schein nach `bis_ms` nur mit diesem Feld oder nach einem Abbruch (8.4). Ein fehlender
  Schein bleibt fail closed (8.6, „Fehlender Schein“). Der Fall `stand-schein-aufgeraeumt` steht jetzt unter `faelle/`
  (dazu `stand-schein-geraeumt`, Mutanten M-A65 und M-A66). Vorher stand hier unter „Grenzen“: „Räumt der Dienst einen
  Schein auf (`bis_ms`, 8.4), bevor er dessen Zeile übernommen hat (etwa nach einem Lesefehler genau in diesem Fenster),
  bleibt der Stand unbelegt, bis ein Admin eingreift.“
- **Grenze (hergeleitet).** Ein Schein, der abläuft, ohne je auszurollen, bleibt mit seiner Kopie des Pakets im Zustand.
  Der Dienst kann nicht unterscheiden, ob der Ausroller ihn noch schreibt (A5 prüft die Frist nur am Anfang). Die Zahl
  solcher Scheine begrenzt heute nichts außer dem Bestätigen selbst. Ein Admin räumt sie, wenn er Dienst und Ausroller
  wieder gleich einrichtet (7.5). Eine sichere Grenze braucht ein Zeichen des Ausrollers, dass die Kennung nie mehr kommt.

## OPEN

**Entscheidungen des Orchestrators:**

**Entschieden (Entscheid des Orchestrators, 04.12.2026): E1 bis E7 je wie empfohlen**, also E1 (a), E2 (a), E3 (a), E4 (a) im eigenen Betrieb und (b) als Vorgabe im Kundenprodukt, E5 (a), E6 (a), E7 (a). Die Absätze unten bleiben als Herkunft mit ihren Optionen stehen. Drei Zusätze gehören zum Entscheid und gelten als Teil dieses Vertrags:

- **Zu E1, Sichtbarkeit und Einrichtung.** Die Person sieht und bedient die Sitzung des Orchestrators in der Oberfläche wie bisher. Das eigene Konto des Orchestrators bleibt für sie unsichtbar, außer bei der einmaligen Einrichtung. Die Einrichtung ist ein einziger Befehl mit einer Bestätigung durch root (Windows: Administrator), der fertig vorbereitet ist, bevor ihn jemand braucht. Zur Einrichtung gehört die zweite Anmeldung des Harness im Konto des Orchestrators. Der Befehl, seine Schritte und das Entfernen stehen in Abschnitt 7.7; Fälle dazu kommen mit dem Bau der Einrichtung.
- **Zu E6, kein Klick als Nachweis.** Jede menschliche Freigabe braucht ein Gerät mit Nachweis nach Abschnitt 5 (Touch ID, Windows Hello, Face ID oder ein Sicherheitsschlüssel mit UV). Darum bleibt die Zahl menschlicher Freigaben im eigenen Betrieb klein: Dort bestätigt der Orchestrator (E5 ist `false` nur als Vorgabe im Kundenprodukt). Fehlt ein Gerät, sagt die Freigabe das klar, heute mit `anker.nachweis_fehlt` (Abschnitt 10), und fällt nie auf einen Klick oder einen anderen schwächeren Weg zurück. Ob ein eigener Code für „kein Gerät eingetragen“ nötig ist, klärt der Bau mit einem Fall.
- **Zu W3, Abnahme mit echter Eingabe.** Die Abnahmen `abnahme-echte-eingabe-macos`, `-windows` und `-linux` (Abschnitt 11.4) sind Bedingung vor `gebaut: true`. Die Messung macht die Person an ihrem Gerät. Dafür gibt es eine kurze Anleitung: was sie startet, was sie berührt, was sie danach abliest. Sie entsteht mit dem Bau, liegt vor der ersten Abnahme in `abnahme-anleitung.md` neben diesem Vertrag und braucht von der Person nicht mehr als den Start, die Berührung und das Ablesen.

- **Entscheidung E1: Konto des Orchestrators.** (a) eigenes Konto des Betriebssystems, (b) weiter das Konto der Person, dann ist
  die Bestätigung ohne Menschen nur eine Regel und jeder Worker kann sie geben, (c) Bestätigung nur mit Geräte-Nachweis.
  **Empfehlung (a)**: Nur (a) erfüllt Anforderung 3 und schließt Worker aus. Kosten: einmalige Einrichtung, zweite Anmeldung des
  Harness, Start der Worker über den Kern-Dienst.
- **Entscheidung E2: Herkunft des Pakets.** (a) Bau-Dienst unter eigenem Konto auf dem Bauhost mit Bauschein, (b) der
  Orchestrator baut selbst, kein Bauschein, (c) zwei unabhängige Bauläufe mit Vergleich der Hashlisten. **Empfehlung (a)**: Bei (b)
  hängt das Paket an Eingaben, die Worker schreiben (Worktrees, Caches); die Kette hinge dann am Orchestrator-Konto allein.
- **Entscheidung E3: Teile des Ankers.** (a) nur mit Geräte-Nachweis, (b) auch der Orchestrator, mit Wartefrist. **Empfehlung (a)**:
  Diese Teile ändern sich selten, und nur so kann sich der Anker nicht selbst lockern.
- **Entscheidung E4: Wartefrist.** (a) 0, (b) 15 min mit Einspruch über das Mobilgerät. **Empfehlung (a) im eigenen Betrieb, (b)
  als Vorgabe im Kundenprodukt**: Ohne jemanden, der hinsieht, verzögert sie nur.
- **Entscheidung E5: Vorgabe von `orchestrator_bestaetigt` im Kundenprodukt.** (a) `false`, (b) `true`. **Empfehlung (a)**: Die
  Vorgabe im Kundenprodukt ist sehr sicher; der Kunde lockert selbst.
- **Entscheidung E6: Klasse `klick` am Anker.** (a) nie, (b) nur wenn jeder Agent im Einschluss läuft. **Empfehlung (a)**: (b) ist am
  Anker nicht messbar.
- **Entscheidung E7: Eintragen von Geräten.** (a) Admin-Befehl `werkbank-anker geraet-eintragen` als root, (b) Datei von Hand.
  **Empfehlung (a)**: prüft die Form und verhindert Tippfehler im Ankerstamm.

**Offen:**

1. Echte Signaturverfahren und Testvektoren: Ed25519 für Bau- und Ausrollschein, WebAuthn-Assertion für Geräte; Form von
   `authenticatorData` und `clientDataJSON` im Fall. Kommt mit dem Bau.
2. Eingang je System: ACL für das Konto des Orchestrators unter Linux (POSIX-ACL), Windows (ACE) und macOS (ACL); nicht gemessen.
3. Pfad der Nachprüfung unter Windows (`werkbank-pruefen.exe` im Paket fehlt bisher).
4. `h1`, Brücke und Oberfläche unter A1: Die Pflichtpunkte aus 5.6 gelten für jeden Weg mit `mensch` im Kern-Dienst. Wer sie
   baut, entscheiden die Verträge `stelle`, `zustandskern`, `seite` und `dienst`. Bis dahin bleibt K1 dort offen.
5. Harness ohne Richtlinienebene oder mit Programm im Heim (pi, opencode, eine Installation über npm): Harness ins Paket oder
   eine Grenze in der Anleitung.
6. Zeilen für Freigaben (`freigabe.erteilt`) und die Zahlen der Begrenzung bei Flut.
7. Unter Windows startet nichts den Dienst nach Bedarf über die Pipe; der Client startet ihn, oder er läuft dauernd. RSS und
   CPU im Leerlauf misst der Bau.
8. `dpkg` ist nicht atomar; ein Abbruch mitten in der Installation braucht eine Messung in der VM. MSI hat einen eigenen Rückweg.
9. Ein Agent kann eine Freigabe über `freigabe.pruefen` verbrauchen, bevor der Hook es tut (Behinderung, kein Einschleusen).
   Ebenso kann ein Agent, der als die Person läuft, die Brücke derselben Person sperren: Mit 16 offenen Herausforderungen
   unter dem Konto der Person bekommt jede weitere `anker.zu_viele`, bis die älteste älter als `60000` ms ist (8.3). Das
   betrifft die Verfügbarkeit, kein Einschleusen (Befund NEU-3 des zweiten Reviews).
   Abhilfe wäre eine Bindung der Freigabe an das Konto des Hooks.
10. Phishing des Menschen: Das Gerät zeigt nur den Namen der Gegenstelle, nicht den Bezug. Die Brücke muss Paket, Fassung und
    Quelle zeigen; 5.6 verlangt mindestens 1 s Sichtbarkeit.
11. Pflichten des Orchestrator-Kontos (6.1): Unter Linux prüft der Prüfbefehl die Pflichten 1 bis 3 (9.4, Entscheid des
    Vertragsinhabers vom 14.12.2026): Gruppen gegen die geschlossene Liste, das Heim und den Laufordner nach R-KONTO, die
    Schreiber des Eingangs, jeweils mit POSIX-ACL und fail closed. Unter macOS und Windows meldet er
    `anker.konto_nicht_gebaut`. Die Pflichten 4 bis 6 bleiben Regel. Offen bleiben die Prüfung unter macOS (ACL, OPEN 14)
    und Windows, `sudoers`, polkit und `doas` (OPEN 23) und der Server von tmux außerhalb des Laufordners (OPEN 28).
    Vorher stand hier: „Pflichten des Orchestrator-Kontos (6.1) prüft kein Programm. Ein Prüfbefehl könnte Gruppen, Schlüssel
    und Sockets prüfen.“
12. Schema des Ankerstamms als JSON Schema; kommt mit dem Bau. Geschlossen mit dem Nachschnitt (Abschnitt 17):
    `ankerstamm.schema.json` beschreibt die Form; die Regeln über die Form hinaus (3.1: Konten, ein Schlüssel an einer Stelle,
    `orchestrator_arten` in `freigabe_arten`) kann ein Schema nicht ausdrücken, sie stehen in seiner Beschreibung.
13. Art eines Kontos unter Linux und macOS (Bau Schnitt 2): Vorschlag `admin` für die Gruppen `sudo`, `wheel` und `admin`,
    alles Unklare `andere`. Entscheidung des Orchestrators offen. Bau-Vermerk 10.12.2026 (Befund M1 des Plattform-Reviews,
    Entscheid des Vertragsinhabers): Die Gruppen `root` und `adm` zählen dazu, und für den Ankerstamm gilt ein unbekanntes
    Konto als nicht frei (3.1).
    Vermerk 14.12.2026: Dieselbe Liste ist die geschlossene Liste der Pflicht 1 im Prüfbefehl (9.4). Die Entscheidung des
    Orchestrators über die Liste bleibt offen; ändert sie die Liste, ändert sie beide Stellen.
14. ACL unter macOS: Eine gesetzte ACL erkennt die Ablage heute nicht (hergeleitet); sie misst nur Besitzer und Modus. Schließen
    würde eine Messung auf macOS: eine ACL mit `chmod +a` auf Ankerstamm oder Ordner setzen und zeigen, dass der Start mit 78
    endet. Dafür braucht die Ablage ein Lesen der ACL.
15. Einschluss des Aufrufers: Ob die Gegenseite in einem Einschluss läuft, misst der Endpunkt nicht; das bleibt hergeleitet.
    Später kann der Endpunkt auf einen Dienstmodus des Peerkanals umsteigen. Entscheid des Vertragsinhabers vom 10.12.2026:
    Pflicht der Einschlussprofile (3.6); gemessen nach OPEN 24.
16. Nachtrag zum Tor-Urteil: folgt, sobald der Zweig der vertraulichen Firmenvorgabe gemergt ist. Bis dahin enthält dieser Zweig nichts davon.
17. Socket-Aktivierung und verwaister Socket nach einem Absturz: Der Dienst läuft dauernd und endet bei einem verwaisten Socket
    mit 74. Einheit, Aktivierung und das Aufräumen gehören zur Einrichtung (Schnitt 3).
18. Orte des Prüfbefehls (Gate, Regeln, Richtlinie und Programm des Harness) sind ein Vorschlag; sie kommen mit der Einrichtung.
19. Sichtbare Fälle für die drei Zeilenarten in `rust/spec/protokollzeile/faelle/`. Geschlossen mit dem Nachschnitt
    (Abschnitt 17): `faelle/ankerzeilen.json`, Referenzprüfer in `bau-faelle.mjs`, Läufer in `rust/crates/formate/tests/`.
20. macOS: `eingang` liegt unter `/Library/Werkbank/anker-zustand/`. Die Einrichtung muss diesen Ordner für das Konto des
    Orchestrators passierbar lassen (0755) und nur `zustand` auf 0700 setzen.
21. Passkeys der Apple-Plattform liefern den Zähler 0; der Kern bleibt dafür fail closed (Review von Schnitt 1, M4). Die Abnahme
    unter macOS misst, welchen Zähler das Gerät der Person liefert.
22. R-DIENST beim Start auch für Zustand und Kette (Review von Schnitt 1, N4): Die Ablage misst jeden dieser Orte mit
    `rechte`; welche Dateien der Start prüft, legt der Kern fest. Bau-Vermerk: geschlossen für Linux und macOS. Der Kern prüft
    Schlüsselablage, Zustand und Kette mit allen Einträgen; die Plattform liefert `modus` und `eintraege` (Abschnitt 16).
23. Konten mit Rechten außerhalb der Gruppen (Befund M1 des Plattform-Reviews): Die Einrichtung prüft `sudoers`, polkit und
    `doas` für `anker_konto` und `orchestrator_konto` (3.1). Messvorschlag in der VM: ein Konto `orch` ohne Gruppe, mit
    `orch ALL=(ALL) NOPASSWD: ALL` unter `/etc/sudoers.d/`; die Einrichtung muss den Ankerstamm mit diesem Konto ablehnen.
    Ebenso die Person, wenn ihr Konto in keiner der Admin-Gruppen steht.
    Vermerk 14.12.2026: Der Prüfbefehl prüft `sudoers`, polkit und `doas` nicht (9.4); er meldet nur Gruppen.
    Vermerk 14.12.2026 (Review des Baus): Ebenso prüft kein Programm, ob ein zweites Konto dieselbe uid wie
    `orchestrator_konto` oder `anker_konto` trägt (`useradd -o`). Die Art eines Kontos und Pflicht 1 fragen nach dem Namen;
    ein zweiter Name derselben uid in einer Admin-Gruppe oder als die Person bliebe unsichtbar. Die Einrichtung prüft das.
24. Einschluss und Socket (Befund M3 des Plattform-Reviews): geschlossen für Linux und macOS, gemessen am 10.12.2026. Kein
    Prozess im Einschluss erreicht den Ordner des Ankersockets, und jede Gegenprobe ohne die Grenze erreicht ihn.
    - Linux: Außentest `rust/crates/einschluss/tests/anker_socket.rs` (Feature `attrappe`) mit dem echten Profil
      (`Profil::bauen`). Innen ergeben `/run/werkbank-anker/anker.sock` und sein Ordner `ENOENT`; `/run` enthält nur die Orte
      des Profils. Ein eigener Wegwerf-Socket im Laufordner des Kontos (Ordner `werkbank-anker` 0755, Socket 0666) antwortet
      außen und ergibt innen `ENOENT`. Gegenproben: Mit dem Ordner des Sockets oder dem Laufordner eingebunden antwortet er
      innen. Den Ordner des Vertrags legt nur root an; der Test legt außerhalb des Laufordners nichts unter `/run` an.
      Voraussetzung ist eine Anmeldesitzung des Kontos: Laufordner ist `XDG_RUNTIME_DIR`, sonst `/run/user/<uid>`. Ohne ihn
      ist der Test rot mit Meldung, nie übersprungen (Entscheid des Vertragsinhabers vom 10.12.2026; die Linux-Tore laufen mit
      Anmeldesitzung).
    - macOS: Einen Rust-Bau des Seatbelt-Profils gibt es noch nicht. `einschluss-mac.py` baut das Profil mit der Referenz des
      Vertrags `macos-einschluss` (`pruefen.py`, `bauen`). Gemessen unter macOS 27.2.1: `connect` innen auf einen eigenen Socket
      außerhalb der Freigaben (0666 in einem Ordner 0755) und auf `/var/run/mDNSResponder` ergibt `EPERM`, außen gelingt er.
      Mit einer Freigabe für das Ziel gelingt er innen (Gegenprobe). Ein Link oder Socket im Arbeitsordner ergibt ebenfalls
      `EPERM`: Als Ziel frei ist nur der Such-Socket. `system.sb` gibt unter `/private/var/run` nur `syslog` frei. Ein Pfad,
      der nicht existiert, ergibt innen `ENOENT`; Seatbelt verrät also, ob ein Socketpfad existiert. Den Vertragspfad gibt
      es ohne Dienst nicht. Sobald das Profil in Rust gebaut wird, braucht es denselben Fall als Außentest.
25. Kopien von Paketen (Befund N1 des Plattform-Reviews): Geschlossen mit dem Nachschnitt (8.4, Abschnitt 17). Der Dienst
    löscht nach jeder Anfrage jede Kopie, die weder laufender Stand, Vorgänger noch Paket eines gehaltenen Scheins ist. Anders als
    der Kandidat behält er die Kopien des Archivs nicht: Das Archiv ist nie Ziel eines Rückwegs. Vorher stand hier: „Der Dienst
    löscht Kopien in `zustand/pakete` nie. Kandidat für Schnitt 3 und 8.4: beim Aufräumen jede Kopie löschen, die weder laufend,
    Vorgänger, Archiv noch Paket eines gehaltenen Scheins ist.“
26. Auslöser des Ausrollers (Befund N5 des Plattform-Reviews): Geschlossen für die Rückmeldung mit dem Nachschnitt (8.4,
    Abschnitt 17). Der Ausroller legt `stand.json` in den eigenen Ordner `rueckmeldung`, nicht mehr in den beobachteten Ordner
    `ausrollen`; ein grüner Lauf löst keinen zweiten aus. Weiter Pflicht der Einrichtung (Schnitt 3, OPEN 17) ist die Einheit nur
    auf `schein.json`, weil das Ablegen des Pakets vor dem Schein sonst einen Lauf ohne gültigen Schein auslöst. Vorher stand
    hier: „`schein.json` bleibt nach dem Gebrauch liegen, und der Ausroller legt `stand.json` in den beobachteten Ordner. Jeder
    grüne Lauf löst so einen zweiten aus, der mit `anker.schein_verbraucht` endet. Pflicht für Schnitt 3: die Einheit nur auf
    `schein.json` auslösen […] oder die Rückmeldung in einen nicht beobachteten Ordner legen.“
27. Prüfbefehl, Zeitfenster zwischen `canonicalize` und `lstat` (Kleinigkeit K3 des Plattform-Reviews): nur vermerkt
    (Abschnitt 16, Prüfbefehl).
28. Orte des Kontos ohne Vertrag (9.4, 14.12.2026): der Server von tmux (Vorgabe ein Ordner unter `/tmp` oder
    `TMUX_TMPDIR`), ein Socket des Kern-Dienstes und weitere Orte von Schlüsseln außerhalb des Heims. Der Prüfbefehl prüft sie
    erst, wenn ein Vertrag sie nennt; bis dahin gilt Pflicht 3 dort nur als Regel.
    Ebenso offen: Der Zweig für macOS (`konto_lage` liefert `NichtGebaut`) wird unter Linux weder gebaut noch getestet.
    Tore und Mutanten liefen nur unter Linux; dass der Prüfbefehl unter macOS `anker.konto_nicht_gebaut` meldet, ist
    hergeleitet, bis ein Lauf am Mac den Test dazu grün zeigt. Beide Fassungen in einer Funktion schließen diese Lücke
    nicht; sie vermeiden nur einen Mutanten, den Linux nie fangen kann.
29. Heim mit `/` oder `/.` am Ende (Befund K1 des Reviews des Baus, 14.12.2026). Fehlerszenario: `pw_dir` ist `/home/orch/`,
    `/home/orch` ist ein Verweis auf `/srv/orch` (Modus 0700, Besitzer das Konto), und `/srv` ist für die Person schreibbar.
    Der Kernel folgt einem Verweis am Ende eines solchen Pfads auch mit `lstat`. Der Prüfbefehl maß darum das Ziel und dessen
    Rechte, prüfte als Vorfahren nur `/home` und `/` und meldete Pflicht 2 grün. Die Person konnte `/srv/orch` gegen einen
    eigenen Ordner tauschen. **Erledigt durch die Härtung** (9.4, „Messung“; Abschnitt 18): Ein Ort, der nicht genau ein
    absoluter Pfad ohne leeren Teil, `.` oder `..` ist, ist nicht messbar. Fälle: die Tests
    `a_home_with_a_slash_at_the_end_is_still_a_link` (Linux) und `a_path_ending_in_a_slash_follows_a_link` (Linux und macOS).
30. Zwei Namen derselben gid (Befund W1 des Reviews des Baus, 14.12.2026). Fehlerszenario: Die Gruppendatei nennt
    `team:x:27:orch` vor `sudo:x:27:`. `getgrouplist` liefert 27, `getgrgid` den Namen `team`, und Pflicht 1 war grün,
    obwohl `sudo` die Gruppe `%sudo` zur gid 27 auflöst. **Erledigt durch die Härtung** (9.4, Pflicht 1): Der Vergleich
    geht zusätzlich über die gid. Offen bleibt eine zweite uid (OPEN 23).
31. ACL anderer Form und Gruppen laufender Prozesse (Befunde W2 und W3 des Reviews des Baus, 14.12.2026). Fehlerszenario W2:
    Das Heim liegt auf NFSv4; `system.posix_acl_access` gibt `EOPNOTSUPP`, und der Modus 0700 galt, obwohl eine ACE der
    NFSv4-ACL der Person Lesen gab. Fehlerszenario W3: root nimmt das Konto aus `sudo`; seine laufende Sitzung behält die
    gid, und Pflicht 1 war grün. **Erledigt durch die Härtung** (9.4, „Messung“ und Pflicht 1) bis auf die Grenzen dort:
    FUSE mit `ENODATA`, eine still gekürzte Kontendatenbank und `hidepid` (nur Vermerk).

**Offen aus dem Sicherheitsreview von Schnitt 1 (Entscheid des Vertragsinhabers, 08.12.2026):**

- R1. Nachführen von laufend und vorgaenger nach dem Ausrollen (Kandidat: Kette des Ausrollers lesen, mit Prüfung) vor dem
  ersten Einbau in ein Programm. Bis dahin vergleicht Schritt 16 zusätzlich mit dem zuletzt bestätigten Stand (8.3).
  Folgen bis dahin (fail closed, Befunde NEU-4 und NEU-5 des zweiten Reviews):
  - Nach dem ersten echten Ausrollen weicht `laufend` des Dienstes von `laufend` des Ausrollers ab. Jeder Rückweg-Schein
    trägt dann ein veraltetes `von_paket_sha256`, und der Ausroller lehnt ihn in A8 mit `anker.rueckweg` ab.
  - `bestaetigt_teile` steigt beim Ausstellen eines Scheins, nicht beim Ausrollen. Ein abgebrochener oder abgelaufener
    Schein mit neuen Teilen sperrt danach jede Bestätigung des Orchestrators, bis ein Mensch bestätigt.
  Bau-Vermerk Schnitt 2: Unter Linux und macOS übernimmt der Dienst vor jeder Anfrage `laufend` und `vorgaenger` aus der
  Rückmeldung `stand.json` des Ausrollers (Abschnitt 16, `Dienst::uebernehmen`), nicht aus seiner Kette. Ein Rückweg-Schein
  trägt danach das `von_paket_sha256` des Stands, den der Ausroller meldet (Unit-Test). Damit ist die erste Folge für Linux
  und macOS geschlossen. Die zweite Folge (`bestaetigt_teile` nach einem abgebrochenen Schein) bleibt offen.
  Geschlossen mit dem Nachschnitt (Entscheid des Vertragsinhabers vom 10.12.2026, Variante C; 8.3 und Abschnitt 17): Ein
  Abbruch gibt die Teile frei, die der Schein gesetzt hat. Ein Ablauf ohne Ausrollen gibt nichts frei und bleibt fail closed:
  Ein Mensch löst mit einer neuen Bestätigung, und der Orchestrator bekommt bis dahin `anker.teile_ausstehend` mit einem Grund,
  der das sagt. Die Varianten A und B stehen mit ihrem Grund unter `kern.abbrechen` (8.3) als erwogen und verworfen.
  Bau-Vermerk 21.12.2026 (8.6, Abschnitt 19): Unter Linux und macOS liest der Dienst laufenden Stand und Vorgänger aus der
  Kette des Ausrollers, prüft jede Zeile gegen seine eigenen Scheine und deren Bauscheine und vergleicht das Ergebnis mit
  `stand.json`. Was er nicht belegt, macht den Stand unbelegt, und der Orchestrator allein bestätigt dann nichts. Damit ist
  der Kandidat dieses Punkts für Linux und macOS gebaut. Offen bleiben Windows und die Fälle in `faelle-ausstehend/`.
  Nachtrag 21.12.2026 (Entscheid des Orchestrators, 8.4 und 8.6): Der Dienst räumt einen Schein erst, wenn er seine Zeile
  übernommen hat; fehlt ein Schein dennoch, bleibt es fail closed mit `anker.mensch_noetig`. Damit ist der Fall
  `stand-schein-aufgeraeumt` geschlossen und steht unter `faelle/`. Offen bleiben Windows (`stand-windows`) und die gekürzte
  Kette (`stand-kette-gekuerzt`).
- R2. Abgleich, dass der gemessene Pfad des Hook-Programms der Pfad des Befehls im Eintrag ist (9.4); heute prüft der
  Prüfbefehl beide getrennt.
  Bau-Vermerk Schnitt 2: Unter Linux und macOS misst der Prüfbefehl das Programm am Pfad des Befehls (Abschnitt 16). Windows
  folgt mit seinem Schnitt.
- R3. Zähler 0: Plattform-Passkeys (Apple) melden den Signaturzähler 0 (hergeleitet, nicht gemessen). Schritt 5 lehnt sie ab
  (fail closed). Kommt mit ES256 in Schnitt 2; messen bei der Abnahme unter macOS.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `wb-ausrollen`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
