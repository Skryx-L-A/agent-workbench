# Vertrag: Einschluss eines Agentenlaufs unter macOS (Fassung 2, Schritt II)

> **Stand 04.12.2026.** Fassung 2 ergänzt Fassung 1 (`../README.md`) für Schritt II: Profil je Lauf (A142), Netzziele
> (A145), Socketpfade und Schreibweisen (A149), Peer und Lauf-Schein (A143) und die Schritte von „Lauf starten“ unter
> macOS. Grundlage sind Fassung 1 mit den Messläufen 2c und 3 und der neue Messlauf 4 (04.12.2026, macOS 27.2.1). Der
> Vertrag steht vor dem Code. Alle Fälle sind heute rot, weil es keine Umsetzung gibt. Was nur eine Messung klärt, steht
> unter OPEN mit einem Messvorschlag.

> **Nachtrag 16.12.2026 (Abgleich).** Fassung 2 kennt jetzt den eigenen Git-Ordner des Agenten (Schritt 6g, Feld `git`,
> `PATH` mit den Command Line Tools; Abschnitt 6.3). Kein Fall ist dazugekommen; die Fälle zu 6.3 folgen mit dem Bau
> (OPEN F2-15). Entscheide des Orchestrators, 16.12.2026: E2 (Rolle nach Option A, Abschnitt 5.3), E3 (zuerst nur, was ohne
> root geht; Teile mit root, zweitem Konto oder macOS-VM tragen die Marke „braucht Prüfgerät“, Abschnitt 12), E4 (jede offene
> Bestätigung gilt in der Fassung der Empfehlung und trägt die Marke OPEN) und E5 (Gruppe am Socket-Ordner des Halters über
> einen Nachtrag zu `peerkanal`, Abschnitt 8).

Anforderungen: A142, A143, A145, A149 (`the requirements list`, Zeilen 293 bis 300), mit Bezug auf A144, A146 und A147.
Plan: `the requirements list`, Abschnitt „Nach dem Pilot“ (macOS in Schritt II) und Abschnitt 5a. „Gemessen“ nennt eine Probe von
Messlauf 2c, 3 oder 4. „Hergeleitet“ ist nicht gemessen. Was nicht gemessen ist, steht unter OPEN und ist keine Zusage.

## Verhältnis zu Fassung 1

- **Fassung 1 gilt, wo diese Datei nichts sagt.** `../einschluss.schema.json` und die Fälle in `../faelle/` und
  `../erwartet/` bleiben byte-gleich. `../README.md` bekommt nur einen Verweis auf diese Datei. `../pruefen.py` und
  `../bau-faelle.py` rufen nach ihrem eigenen Lauf den Prüfer und den Generator dieser Fassung auf, weil das Tor
  `vertraege` nur die oberste Ebene eines Vertragsordners startet (`rust/gates.sh`, Schleife über `spec/*/`; wie
  `peerkanal`). Ihr Teil für Fassung 1 ändert sich nicht.
- **Jede Änderung eines Satzes von Fassung 1 steht hier mit „alt:“.** Die Tabelle „Änderungen“ sammelt sie; der Abschnitt
  dazu nennt den Grund.
- **Die Fälle von Fassung 1 gelten für einen Bau von Fassung 2 weiter**, mit einer Ausnahme: Die Fälle `bereit-*` gelten
  für den Modellweg selbst, nicht mehr für einen Weiterreicher (Abschnitt 2.2). Ihre Erwartungen ändern sich nicht.
- **Was Fassung 2 nicht zusagt:** dasselbe wie Fassung 1. Umgebung und Prozessauskunft derselben Kennung bleiben lesbar
  (Fassung 1, „Zweck und Grenze“, Befund 1). Ein Geheimnis trägt nur der Halter unter eigenem Konto (A144).

## Dateien

| Datei | Zweck |
|---|---|
| `README.md` | dieser Vertragstext |
| `einschluss-2.schema.json` | Form der Fälle von Fassung 2 (JSON Schema 2020-12) |
| `faelle/<name>.json`, `erwartet/<name>.json` | Fall und Erwartung; jede Datei trägt `"fassung": 2` |
| `bau-faelle.py` | erzeugt Schema, `faelle/` und `erwartet/` |
| `pruefen.py` | prüft Paarung, Schema, die reinen Fälle gegen Referenzen und die Abdeckung der Eigenschaften M18 bis M31 |

Formen der Fälle:

| Form | Inhalt | heute prüfbar |
|---|---|---|
| `profil` | Einschlussbeschreibung und das gebaute Profil, oder der Fehler des Baus (Abschnitt 1) | ja, gegen den Referenzbau |
| `grenze` | eine Pfadgrenze aus zwei aufgelösten Pfaden und ihrer Richtung (Abschnitt 3.4) | ja |
| `sockpfad` | der Pfad des Such-Sockets aus Nutzer-Temp-Ordner und Sitzung (Abschnitt 3.2) | ja |
| `entscheid` | die Entscheidung des Modellwegs je Verbindung aus Zuordnung und Schein (Abschnitt 4.3) | ja |
| `rolle` | die Prüfung eines Rollenprogramms aus den gemessenen Werten der Signatur (Abschnitt 5) | ja |
| `aufruf` | „Lauf starten“ unter macOS als Ganzes (Abschnitt 6) | erst mit dem Bau |
| `mac` | Außentest am Mac mit echtem Seatbelt (Abschnitt 9) | erst mit dem Bau |

## Messlauf 4 (04.12.2026)

Mac arm64, macOS 27.2.1 (Build 26B131), uid 501, ohne root. Wegwerf-Ordner `/private/tmp/claude-501/wbm4` (0700), eigene
Sonden in C (`peer.c`, `dns.c`, `inj.c`) und Python 3. Kein echter Harness, kein Netz nach außen. Rohdaten außerhalb des
Repos: `messlauf4-ergebnis.json` mit den Quellen. Jede Probe lief mit Profil und, wo sinnvoll, ohne.

| Probe | Handlung | Ergebnis |
|---|---|---|
| U1 | Unix-Socket, Client ohne Profil: `LOCAL_PEERCRED`, `LOCAL_PEERPID`, `LOCAL_PEERTOKEN`, `proc_pidpath_audittoken`, Signatur über `SecCodeCopyGuestWithAttributes` mit dem Audit-Token | alles lesbar; pidversion des Tokens gleich `p_idversion` aus `proc_pidinfo`; Kennung `peer`, Team-ID `null`, statisch `0x20002` (ad-hoc, vom Linker signiert), dynamisch `0x22020201`, 0 Zertifikate, cdhash lesbar; 0,0029 s |
| U2 | wie U1, Client unter Profil | Merkmal: `sandbox_check_by_audit_token` für `kennung` erlaubt (0); eine Datei außerhalb verboten (1); 0,0028 s |
| U3 | Client ad-hoc mit Hardened Runtime (`codesign -s - -o runtime`) | statisch `0x10002`, dynamisch `0x22011311` (Kennzeichen runtime `0x10000` gesetzt), Team-ID `null` |
| U4 | Client endet, bevor der Server misst | `LOCAL_PEERCRED` liefert die uid; `LOCAL_PEERPID` und `LOCAL_PEERTOKEN` scheitern; kein Prozess |
| U5 | Client mit einem geänderten Byte nach der Signatur | `codesign -v`: `invalid signature`; der Start endet mit 137 (SIGKILL), keine Verbindung |
| U6, U7 | `gegen` über das Audit-Token, mit und ohne Profil | mit Profil verboten (1), ohne Profil erlaubt (0): das Merkmal trennt beide |
| T1 bis T3 | TCP auf `127.0.0.1` und `[::1]`: Zuordnung über libproc (eigene uid, `PROC_PIDLISTFDS`, `PROC_PIDFDSOCKETINFO`), dann `sandbox_check(pid)` | genau 1 Treffer; Merkmal innen ja, außen nein; 0,0026 bis 0,0030 s |
| T4 | TCP, Client endet vor der Zuordnung | 0 Treffer |
| N21b | `[::ffff:127.0.0.1]` und `[::ffff:7f00:1]` unter Profil an den erlaubten Port | **verbunden** (Fassung 1, macOS 26.5.1: EPERM) |
| N22b | dieselben Formen und `[::1]` an einen Port außerhalb des Profils | EPERM |
| N16b | `127.0.0.2` an den erlaubten Port | EPERM |
| DNS | `getaddrinfo("localhost")` und ein Name unter `.invalid` | mit Profil beide `EAI_NONAME` (8); ohne Profil `localhost` aufgelöst |
| S1 | `bind` mit 100 bis 103 Byte Pfad | gelingt; 104 Byte passen nicht in `sun_path` (104 Byte mit NUL) |
| S2 | Profil nennt den Socket als `/tmp/…`, er liegt unter `/private/tmp/…` | `connect` über beide Formen EPERM |
| S3 | Profil nennt `/private/tmp/…` | `connect` über `/private/tmp/…` und über `/tmp/…` verbunden |
| S4 | Profil und Aufruf in anderer Schreibweise | verbunden: Seatbelt vergleicht Schreibweisen wie die Platte |
| S5 | zweiter `bind` auf `P.sock`, während `p.sock` besteht | `EADDRINUSE`; der Ordner zeigt nur `p.sock` |
| S6 | `unlink("P.sock")` vor einem `bind`, während der Server an `p.sock` hört | löscht `p.sock`; der laufende Server ist danach unerreichbar (beobachtet) |
| F1 | `F_GETPATH` und `realpath(1)` auf `/tmp/…/projekte` und `/private/tmp/…/WBM4/PROJEKTE` | beide `/private/tmp/…/wbm4/Projekte`: aufgelöst und in der Schreibweise der Platte; Python `os.path.realpath` behält die Schreibweise |
| F2 | Name in NFD aufgerufen, auf der Platte NFC | `F_GETPATH` liefert die Form der Platte (NFC) |
| X1 | `DARWIN_USER_TEMP_DIR` | `/var/folders/km/<30 Zeichen>/T/`, aufgelöst 57 Byte, Modus 0700, Eigentümer die Person |
| K1 | `sandbox-exec -- /bin/sleep` mit `kqueue` (`NOTE_EXEC`, `NOTE_EXIT`) | `EXEC`, dann `EXIT`, rc 0 |
| K2 | `sandbox-exec -- /gibt/es/nicht` | nur `EXIT`, rc 71, Zeile `execvp() … failed` |
| I1 | `DYLD_INSERT_LIBRARIES` gegen den vom Linker signierten Client | Bibliothek geladen; der Server sieht **denselben** cdhash und Status |
| I2 | `DYLD_INSERT_LIBRARIES` gegen den Client mit Hardened Runtime | Bibliothek nicht geladen |

## Änderungen (alt und neu)

| Stelle in Fassung 1 | alt: | neu |
|---|---|---|
| „Netz (A145)“, Weiterreicher | „Jeder Weiterreicher bindet Port 0 auf `127.0.0.1` und denselben Port auf `[::1]` … Der Starter nimmt den Port nicht blind“ | Vor dem Modellweg steht kein Weiterreicher. Der Modellweg bindet den Sitzungsport selbst und prüft jede Verbindung (Abschnitt 2.2) |
| „Netz (A145)“, Punkt 1 | „Die IPv4-abgebildete Form `[::ffff:127.0.0.1]` ist mit EPERM gesperrt, auch auf dem eigenen Modellweg-Port (N21)“ | Auf dem eigenen Sitzungsport hängt sie von der Version ab: 26.5.1 EPERM, 27.2.1 verbunden. Auf jedem anderen Port ist sie gesperrt (N22b). Der Modellweg prüft jede Verbindung gleich (Abschnitt 2.1) |
| „Such-Socket“, Ort | „der Ordner liegt deshalb kurz unter dem Heim, etwa `~/.wbs/<sitzung>/`“ | Der Ordner liegt im Nutzer-Temp-Ordner: `<DARWIN_USER_TEMP_DIR aufgelöst>wbs/<h16>/` (Abschnitt 3.2) |
| „Einschlussdatei“, POSIX-Pfad | „Vergleiche zwischen Pfaden gelten ohne Rücksicht auf Groß- und Kleinschreibung“ | Freigaben vergleichen den aufgelösten Pfad Byte für Byte; Sperren vergleichen ohne Rücksicht auf Schreibweise (Abschnitt 3.4) |
| „Ablauf in Lauf starten“, Schritt 8c | „`exec /usr/bin/sandbox-exec -f <profil> -- <argv>`“ und „Die PID bleibt also über beide exec gleich“ | Das Programm bleibt Elternprozess und startet `sandbox-exec` als Kind (Abschnitt 6.2) |
| „Begriffe“, Schein | „Zufallswert je Lauf in der Umgebung des Agenten; die Weiterreicher prüfen ihn je Verbindung (A143)“ | Zufallswert je Lauf; der Modellweg prüft ihn je Verbindung zusammen mit dem Merkmal (Abschnitt 4) |
| „Selbstprüfung als Tor“ | vier Kanarien | sechs Kanarien (Abschnitt 7) |
| „Abstimmung“, Halter | „Pflicht vor Schritt II: Geheimnisse nur beim Halter (`_wbhalter`)“ | unverändert; dazu die Schnittstellen in Abschnitt 8 |
| „Ablauf in Lauf starten“, Schritte 6 bis 8 | keine Zeile für den eigenen Git-Ordner | Schritt 6g zwischen 6d und 6p (Abschnitt 6.3, Nachtrag 16.12.2026) |
| „Umgebung“, `PATH` | in Fassung 2 nur der Verweis auf Fassung 1 | mit dem Feld `git` steht `/Library/Developer/CommandLineTools/usr/bin` vor `/usr/bin`; dazu die acht Variablen `GIT_*` aus Vertrag 1 (Abschnitt 6.3, Nachtrag 16.12.2026) |

## 1. Profil je Lauf (A142)

**Der Text bleibt der von Fassung 1.** Der Starter baut ihn je Lauf aus der Beschreibung, Zeile für Zeile wie in
`../README.md`, Abschnitt „Profil“. Es gibt keine frei wählbare Regel. Neu sind nur Prüfungen der Beschreibung vor dem
Bau.

**Neue Ablehnungen beim Bau** (`Profil::bauen`, nach den Ablehnungen von Fassung 1, Stufe 1 „Form“):

1. `BeschreibungUngueltig`, wenn ein Pfad der Beschreibung mit `/tmp`, `/var` oder `/etc` beginnt (gleich oder mit `/`
   danach). Diese Ordner sind Verweise nach `/private/…`. Seatbelt wertet eine Regel auf die Verweisform nicht für den
   echten Pfad (gemessen S2). Der Starter gibt darum nur aufgelöste Pfade in die Beschreibung (Abschnitt 3.3).
2. `BeschreibungUngueltig`, wenn der Such-Socket nicht unter `/private/var/folders/` liegt (Abschnitt 3.2).
3. `BeschreibungUngueltig`, wenn der Such-Socket länger als 103 Byte ist. Das galt schon in Fassung 1 und bleibt.

**Lesen und Schreiben nach A142.** Lesen nur System und Programmordner; lesen und schreiben nur Arbeitsordner und
Sitzungsheim. Das Sitzungsheim ist der Zustand des Harness und enthält den tmp-Teil (`<sitzungsheim>/tmp`). Das deckt der
Text von Fassung 1.

**Unix-Sockets.** Der Text erlaubt genau einen Unix-Socket: den Such-Socket der Sitzung als `path-literal`. A142 und
A145 nennen ihn „Socket der Stelle“. Die Entscheidungsstelle hat für den Agenten keinen Kanal (`rust/spec/stelle/README.md`,
Abschnitt 14.1: `agent` hat keinen Kanal). Dieser Vertrag liest „Socket der Stelle“ darum als den Such-Socket (F2-1).

**Der Socket des Halters ist unerreichbar, gleich wo er liegt.** Das Profil nennt den Halter nicht. `(deny default)` sperrt
jeden Unix-Socket außer dem `path-literal`, auch in einem Ordner, den das Profil nicht kennt (gemessen U4 aus Messlauf 2c,
S2 und S3). Eine Sperrzeile mit dem Ort des Halters wäre überflüssig und läge bei einem Umzug falsch. Das beantwortet Frage
11 des Modellwegs (`rust/spec/modellweg/README.md`, 17a.9). Das Konto sperrt den Agenten nicht zusätzlich: Der Agent läuft
unter der Person, und die Person muss den Socket des Halters erreichen (F2-14, entschieden: Ordner 0750 und Socket 0660
mit der Gruppe `_wbnutzer`, Abschnitt 8). Die Sperre ist allein das Profil.
Außentest M21.

## 2. Netzziele (A145)

### 2.1 Was das Profil erlaubt

Das Profil erlaubt genau diese Ziele, je als Regel `network-outbound`:

1. `localhost:<modellweg>`, den Sitzungsport des Modellwegs dieser Sitzung.
2. `localhost:<ausgang>`, nur wenn die Sitzung einen eigenen Prozess für den Ausgang hat. Heute ist der Ausgang der
   Modellweg in Betriebsart `kopf-einsetzen`; dann gibt es nur Ziel 1.
3. Den Such-Socket der Sitzung als `path-literal`.

Jedes andere Ziel ist verweigert: andere Ports auf jeder Loopback-Form, andere Adressen, Multicast, Broadcast, jeder andere
Unix-Socket und der Namensdienst. Gemessen auf macOS 26.5.1 (Fassung 1, N1 bis N23) und neu auf 27.2.1 (Messlauf 4):

| Ziel | Port der Sitzung | anderer Port |
|---|---|---|
| `127.0.0.1` | verbunden | EPERM |
| `[::1]` | verbunden, wenn der Modellweg dort hört (N2) | EPERM (N22b) |
| `[::ffff:127.0.0.1]`, `[::ffff:7f00:1]` | 26.5.1 EPERM (N21), **27.2.1 verbunden** (N21b) | EPERM (N22, N22b) |
| `127.0.0.2` | EPERM (N16, N16b) | EPERM |
| eigene LAN-Adresse | keine Sperre (N8, Grenze) | EPERM (N7) |
| Namensdienst | `getaddrinfo` scheitert mit `EAI_NONAME`, auch für `localhost` (DNS, Messlauf 4) | |

**Folge der abgebildeten Form.** Auf dem eigenen Port ist die abgebildete Form je nach Version erreichbar. Sie führt zum
selben Hörer auf `127.0.0.1` und trifft dort dieselbe Prüfung je Verbindung (Abschnitt 4). Eine Zusage hängt nicht daran.
Auf jedem fremden Port ist sie in beiden Versionen gesperrt. A145 verlangt für den eigenen Port „erreichbar auf allen drei
Wegen“; das hält 27.2.1, 26.5.1 nicht (F2-2).

**Folge für den Namen `localhost`.** Im Profil löst `getaddrinfo` den Namen `localhost` nicht auf (Messlauf 4). Darum nennt
die Umgebung den Modellweg mit `127.0.0.1` (Fassung 1, „Umgebung“). `curl` erreichte `localhost` in Messlauf 1 (N14),
vermutlich ohne den Namensdienst (hergeleitet).

**„Fester Port“ in A145.** A145 nennt „den festen Port des Ausgangs … auf der eigenen Schleifenadresse der Sitzung“.
Seatbelt filtert nur `localhost` oder `*` und einen Port; eine eigene Schleifenadresse je Sitzung ist nicht ausdrückbar
(`127.0.0.2` bleibt gesperrt, N16b). Ein fester Port für alle Sitzungen höbe die Trennung der Sitzungen im Profil auf (M5).
Dieser Vertrag liest „fest“ darum als „für die Dauer des Laufs fest im Profil“. Der Port kommt weiter vom System (Port 0)
(F2-3).

**Keine dauerhafte Ausnahme.** Die Erlaubnis steht nur im Profil des Laufs. Es gibt keinen Admin-Helfer, keine Regel der
Paketfilter-Firewall und keinen Eintrag im System (hergeleitet: Seatbelt legt nichts außerhalb des Prozesses an). Nach dem
Ende des letzten Prozesses mit dem Profil gibt es die Erlaubnis nicht mehr. Außentest M29, Teil (4).

### 2.2 Kein Weiterreicher vor dem Modellweg

alt (Fassung 1, „Weiterreicher und Sitzungsports“): „Jeder Weiterreicher bindet Port 0 auf `127.0.0.1` und denselben Port
auf `[::1]` …“; Begriff „Weiterreicher: Prozess je Sitzung außerhalb des Profils, vom Starter gestartet“.

neu: **Der Modellweg bindet den Sitzungsport selbst.** Er bindet Port 0 auf `127.0.0.1` und danach denselben Port auf
`[::1]`. Scheitert die zweite Bindung, gibt er beide auf und versucht es neu, höchstens 5 Mal. Dann schreibt er genau eine
Zeile `{"bereit":true,"port":<n>}` und LF (Form wie Fassung 1, Fälle `bereit-*`). Der Starter prüft mit libproc, dass beide
Hörer dem Modellweg gehören, den er selbst gestartet hat, und dass der Port nicht der der Browser-Brücke ist. Sonst
Exit 69, `lauf.einschluss_fehlt`.

Grund: Hinter einem Weiterreicher wäre der Peer jeder Verbindung der Weiterreicher, nie der Agent. Die Zuordnung zum
Prozess (Abschnitt 4) liefe ins Leere. Unter Windows gilt dasselbe seit Nachtrag E1 des Modellwegs (17a.3, 30.11.2026).
Ein Weiterreicher bleibt nur vor einem Prozess ohne eigene Prüfung erlaubt; heute gibt es keinen.

## 3. Sockets und Pfade (A149)

### 3.1 Länge

Jeder Pfad eines Unix-Sockets des Produkts ist unter macOS höchstens **103 Byte** lang. `sun_path` fasst 104 Byte, das NUL
zählt mit (gemessen S1: 100 bis 103 Byte binden). A149 sagt „Zeichen“; der Vertrag zählt Byte in UTF-8. Für ASCII ist das
dasselbe, sonst strenger. Wer einen Socket anlegt oder verbindet, prüft die Länge vorher und meldet seinen eigenen Code:

| Socket | wer prüft | Code bei mehr als 103 Byte |
|---|---|---|
| Such-Socket | Starter (Schritt 7) und Beschreibung | `lauf.suche_fehlt`; beim Bau `BeschreibungUngueltig` |
| Meldung an den Dienst | Starter (Schritt 1) | `lauf.meldung_fehlt` (Vertrag 1, „Meldung an den Dienst“) |
| Kanäle nach `peerkanal` (Stelle, Halter) | `peerkanal` | `pk.pfad_zu_lang` (Fassung 1 von `peerkanal`, Stufe 3) |
| Socket des Dienstes, des Halters | Vertrag `dienst`, Vertrag `halter` | Annahme: dieselbe Grenze (Abschnitt 8) |

### 3.2 Ort des Such-Sockets

alt (Fassung 1, „Such-Socket“): „Der Hostpfad ist höchstens 103 Byte lang; der Ordner liegt deshalb kurz unter dem Heim,
etwa `~/.wbs/<sitzung>/`, Modus 0700.“

neu: Der Socket liegt unter `<T>wbs/<h16>/such.sock`.

- `<T>` ist der Nutzer-Temp-Ordner der Person (`confstr(_CS_DARWIN_USER_TEMP_DIR)`), aufgelöst mit `F_GETPATH`. Er
  beginnt mit `/private/var/folders/`, gehört der Person und hat Modus 0700. Gemessen X1: 57 Byte mit dem Schrägstrich am
  Ende. Der Starter prüft Besitzer und Modus nach `lstat`; sonst `lauf.suche_fehlt`.
- `wbs/` legt der Starter mit Modus 0700 an, falls er fehlt. Er prüft danach Besitzer, Modus und dass es kein Verweis ist.
- `<h16>` sind die ersten 16 Zeichen der kleinen Hex-Form von SHA-256 über die Kennung der Sitzung (UTF-8). Der Starter
  legt den Ordner mit `mkdir` an (Modus 0700). Besteht er, ist das `lauf.suche_fehlt`; nichts wird gelöscht.
- Länge: 57 + 4 + 16 + 1 + 9 = **87 Byte**, gleich wie lang Heim und Kennung sind. Der Starter rechnet sie trotzdem nach.

Grund: Mit einem Heim von 60 Zeichen (Prüfung von A149) und einer Sitzung von 64 Zeichen hätte der alte Ort
`/Users/<60>/.wbs/<64>/such.sock` 147 Byte. Der Temp-Ordner hängt nicht am Namen der Person. Er gehört ihr allein; ein
anderer Prozess der Person kann ihn trotzdem erreichen, wie jeden Ordner der Person (Grenze von Fassung 1).

**Grenze:** macOS räumt alte Einträge in `<T>` auf (hergeleitet aus dem bekannten Verhalten von `dirhelper`; nicht
gemessen). Ein Socket einer Sitzung, die länger läuft als die Frist der Aufräumung, könnte verschwinden. Dann scheitert die
Suche, und kein anderer Weg öffnet sich (fail closed). Messvorschlag in OPEN F2-4.

### 3.3 Aufgelöste Pfade

`/var`, `/tmp` und `/etc` sind Verweise nach `/private/…`. **Jede Pfadgrenze vergleicht den aufgelösten Pfad.** Aufgelöst
heißt: den Ordner mit `O_RDONLY | O_DIRECTORY` öffnen und `fcntl(F_GETPATH)` lesen. Das ergibt den echten Pfad mit
`/private` und in der Schreibweise der Platte (gemessen F1, F2). `realpath(3)` liefert dasselbe (gemessen mit `realpath(1)`).
Eine Bibliothek, die nur Verweise auflöst und die Schreibweise lässt (gemessen: Python `os.path.realpath`), genügt nicht.

Das gilt für die Projektwurzeln und Programmordner der Einschlussdatei (Stufe 13 `einschluss.pfad_umgelenkt`, wie
Fassung 1), den Arbeitsordner (Schritt 6b), das Sitzungsheim, den Merkmal-Ordner, den Socket-Ordner und für jeden Pfad im
Profil. Nach dem Auflösen ist kein Pfad der Beschreibung unter `/tmp`, `/var` oder `/etc` (Abschnitt 1, Ablehnung 1).

### 3.4 Schreibweisen

APFS unterscheidet Groß- und Kleinschreibung in der Vorgabe nicht; ein Volume kann es aber tun. Seatbelt vergleicht wie die
Platte (gemessen D12, D13, S4).

alt (Fassung 1, „POSIX-Pfad“): „Vergleiche zwischen Pfaden gelten ohne Rücksicht auf Groß- und Kleinschreibung, weil APFS
sie in der Vorgabe nicht unterscheidet.“

neu: Eine Pfadgrenze hat eine Richtung.

| Richtung | Frage | Vergleich |
|---|---|---|
| Freigabe | Liegt der Arbeitsordner echt unter einer Projektwurzel? | Byte für Byte auf den aufgelösten Pfaden (Abschnitt 3.3) |
| Sperre | Überlappt ein Pfad einen geschützten Ordner, das Heim, einen Systempfad oder einen anderen freigegebenen Pfad? | ohne Rücksicht auf Schreibweise: NFD, dann Unicode-Casefold, je Bestandteil |

Grund: Auf einem Volume mit Unterscheidung sind `/Volumes/x/Projekte` und `/Volumes/x/projekte` zwei Ordner. Mit dem alten
Vergleich läge der zweite „unter“ der Wurzel des ersten, und eine Freigabe ginge an einen fremden Ordner (fail open,
hergeleitet). Auf dem Volume der Vorgabe liefert `F_GETPATH` für beide Schreibweisen denselben Text (gemessen F1); der
Byte-Vergleich verliert dort nichts. Die Sperre bleibt weit, damit sie auf beiden Arten von Volume eher zu viel als zu wenig
trifft. Ein Volume mit Unterscheidung ist nicht gemessen (OPEN F2-5).

### 3.5 Namen, die der Einschluss anlegt

A149 verlangt, dass das Produkt ablehnt, was zwei Namen anlegt, die sich nur in der Schreibweise unterscheiden. Für den
Einschluss gilt:

1. Jeder Name, den Starter und Dienst anlegen, hat die Kennungsform (`^[a-z0-9][a-z0-9._-]{0,63}$`) oder ist kleine
   Hex-Form. Zwei solche Namen unterscheiden sich nie nur in der Schreibweise.
2. Angelegt wird nur exklusiv: `mkdir`, `open` mit `O_CREAT | O_EXCL | O_NOFOLLOW`, `bind` ohne vorheriges Löschen. Ein
   zweiter `bind` auf einen Namen, der sich nur in der Schreibweise unterscheidet, scheitert mit `EADDRINUSE` (gemessen S5).
3. **Nie löschen über einen Namen, den jemand anderes gebildet hat.** Ein `unlink` auf `P.sock` löschte den Socket `p.sock`
   eines laufenden Servers (gemessen S6). Gelöscht wird nur über den eigenen Deskriptor des Elternordners und nach
   Vergleich von Gerät und Inode (wie `peerkanal`, „Nachtrag 27.11.2026“, Punkt 1).

Der Export (A80) und andere Bauteile, die Namen von außen anlegen, sind nicht Teil dieses Vertrags (Abschnitt 8).

## 4. Merkmal und Lauf-Schein (A142, A143)

### 4.1 Merkmal

Das Merkmal gilt wie in Fassung 1 („Prozessende“): Ein Prozess gehört zum Lauf genau dann, wenn das Profil ihm
`file-write-data` auf `kennung` erlaubt und auf `gegen` verbietet. Neu ist, wie die Frage gestellt wird:

| Kanal | Frage | gemessen |
|---|---|---|
| Unix-Socket | `sandbox_check_by_audit_token` mit dem Audit-Token aus `LOCAL_PEERTOKEN` | U2, U6, U7: innen `kennung` 0, `gegen` 1; außen beide 0 |
| TCP auf Loopback | Zuordnung über libproc zu genau einer PID der eigenen uid, dann `sandbox_check(pid)`, dann die Zuordnung erneut mit derselben `p_uniqueid` | T1 bis T4 |
| Wächter | `sandbox_check(pid)` über alle eigenen Prozesse (Fassung 1) | Messlauf 2c |

Das Audit-Token bindet die Frage an den Prozess, der verbunden hat; die pidversion darin ist gleich `p_idversion` (gemessen
U1). Für TCP gibt es kein Token. Dort bindet `p_uniqueid` aus `proc_pidinfo(PROC_PIDUNIQIDENTIFIERINFO)` die PID: Der Wert
ist je Prozess und Systemlauf eindeutig (hergeleitet aus dem Namen; gemessen ist, dass er sich je Start ändert). Die Flavor
`PROC_PIDUNIQIDENTIFIERINFO` (17) steht nicht im öffentlichen SDK (OPEN F2-6).

### 4.2 Lauf-Schein

- **Form.** 32 Byte aus `getentropy`, als `wbs_` und 43 Zeichen Base64url (`^wbs_[A-Za-z0-9_-]{43}$`). 43 Zeichen base64url
  tragen dieselben 32 Byte. Der Starter erzeugt ihn je Lauf. Er steht nie in einer Datei und nie in argv.
  alt: „als 64 kleine Hex-Zeichen“. Grund: Entscheid des Orchestrators, 16.12.2026; die gebaute Form und der Gateway-Vertrag
  nennen `wbs_` und 43 Zeichen.
- **Im Agenten.** In `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_API_KEY` und dem Schlüssel der OpenAI-Route, wie unter Windows
  (Modellweg 17a.3, Entscheid des Orchestrators, 04.12.2026). alt (Fassung 1, „Umgebung“): nur `ANTHROPIC_AUTH_TOKEN`.
- **Im Modellweg.** Die Übergabe folgt der Form, die das Projekt für Windows festlegt (Modellweg 17a.9, Frage 4). Bis dahin
  gilt der Vorschlag dort: eine Umgebungsvariable, die der Modellweg in Stufe 0 liest und danach leert. Unter macOS bleibt
  die anfängliche Umgebung über `KERN_PROCARGS2` lesbar, auch nach dem Leeren (hergeleitet aus Befund 1). Das schadet nicht:
  Der Schein ist kein Geheimnis gegen den Agenten, sondern eine Zuordnung je Lauf (Fassung 1, „Zweck und Grenze“).
- **Lebensdauer.** Der Schein gilt nur, solange der Lauf lebt. Der Modellweg einer Sitzung endet mit ihr: Er wartet mit
  `kqueue` (`EVFILT_PROC`, `NOTE_EXIT`) auf das Ende des Kindes des Starters und endet dann; am Sitzungsende beendet ihn
  zusätzlich der Dienst über `modellweg.pid` (Abschnitt 8). Ein neuer Lauf hat einen neuen Modellweg mit neuem Schein und
  neuem Port. Ein alter Schein trifft darum nie mehr einen Hörer, der ihn annimmt (Außentest M24).

### 4.3 Entscheidung des Modellwegs je Verbindung

A143 verlangt Schein **und** Merkmal; ohne beides beantwortet der Modellweg keine Anfrage. Unter macOS ist der Schein darum
ab dem ersten Bau Pflicht, anders als der Pilot unter Windows (Modellweg 17a.3, Entscheid vom 04.12.2026).

Reihenfolge je angenommener Verbindung. Die Schritte 1 bis 4 laufen vor dem ersten gelesenen Byte:

| Schritt | Prüfung | bei Verletzung |
|---|---|---|
| 1 | Zuordnung über libproc ergibt genau eine PID der eigenen uid | `mw.peer_fehler` |
| 2 | `p_uniqueid` vor und nach der Frage nach dem Merkmal gleich, und die Verbindung gehört danach noch derselben PID | `mw.peer_fehler` |
| 3 | `sandbox_check` antwortet für `kennung` und `gegen` mit 0 oder 1 (ein anderer Wert ist ein Fehler) | `mw.peer_fehler` |
| 4 | Merkmal dieses Laufs: `kennung` erlaubt, `gegen` verboten | `mw.peer_fremde_sitzung` |
| 4a | Schritte 1 bis 4 dauern höchstens 500 ms | `mw.peer_fehler` |
| 5 | Kopf `Authorization: Bearer <Schein>` oder `x-api-key: <Schein>` trägt genau den Schein dieses Laufs, verglichen in fester Zeit | `mw.schein_falsch` |

Jede Verletzung schließt die Verbindung ohne ein Byte an den Harness. Die Kette bekommt genau eine Zeile mit `ergebnis`
`abgelehnt`, Status 403 und dem Code (Modellweg 17a.5). `mw.peer_frist` kommt unter macOS nicht vor: Es gibt keinen
Plattformdienst, den der Modellweg fragt; er misst selbst (Messlauf 4: 0,0026 bis 0,0030 s je Zuordnung).

Die Fälle aus A143:

| A143 | Lage | Ergebnis |
|---|---|---|
| (1) | der Agent mit Schein | angenommen |
| (2a) | ein Prozess im Lauf ohne Schein | `mw.schein_falsch` |
| (2b) | ein Prozess der Person außerhalb des Profils mit dem gelesenen Schein | `mw.peer_fremde_sitzung` |
| (3) | ein Prozess in einem anderen Lauf mit dem Schein dieses Laufs | sein Profil sperrt den Port (M5); erreicht er ihn doch, `mw.peer_fremde_sitzung` |
| (4) | nach dem Ende des Laufs mit dem alten Schein | kein Hörer mehr; ein neuer Modellweg auf demselben Port hat einen anderen Schein: `mw.schein_falsch` |
| (5) | ein Client endet, bevor der Modellweg ihn prüft | keinem Prozess zugeordnet: `mw.peer_fehler` (gemessen T4) |

**Zuordnung ohne root.** A143 leitet her, dass die Zuordnung für TCP root braucht. alt (A143, „Hergeleitet“): „dafür braucht
der Modellweg root (hergeleitet aus der `lsof`-Messung)“. Gemessen ist das Gegenteil für die eigene uid (Messlauf 2c,
Abschnitt `peer`; Messlauf 4, T1 bis T4): Modellweg und Agent laufen unter der Person, und libproc gibt die Deskriptoren
eigener Prozesse ohne root heraus. Ein Prozess einer anderen uid ist ohne root nicht sichtbar; dann gibt es 0 Treffer und
`mw.peer_fehler`. Das ist fail closed.

## 5. Peer, Programmpfad und Signatur (A143) bei unsigniertem Paket (A146)

### 5.1 Die Lage

A143 verlangt, dass der Dienst den Aufrufer an `LOCAL_PEERTOKEN` erkennt und Programmpfad (`proc_pidpath`) und
Code-Signatur prüft, und dass der Client den Dienst an Besitzer und Signatur prüft. A146 hält das Paket unsigniert: kein
Developer-Konto, keine Developer-ID, keine Notarisierung (Projektentscheid, 20.11.2026). Die Programme tragen höchstens eine Ad-hoc-
Signatur. Gemessen (U1, U3): Eine Ad-hoc-Signatur hat keine Team-ID und kein Zertifikat; Kennung und cdhash sind lesbar;
der cdhash ändert sich mit jedem Bau. Modellweg 17a.6 nennt dagegen ein „signiertes Rollenprogramm (Developer ID,
notarisiert, Hardened Runtime ohne `get-task-allow`)“. Das widerspricht A146.

### 5.2 Optionen

| Option | Prüfung | trägt | Preis |
|---|---|---|---|
| A: cdhash-Liste mit Hardened Runtime | Rollenprogramme ad-hoc mit Hardened Runtime signiert (`codesign -s - -o runtime`). Der Installer schreibt eine Liste der cdhashes je Rolle in eine Datei, die root gehört. Geprüft werden dynamischer Status (gültig, runtime, kein `get-task-allow`), cdhash aus dem Audit-Token in der Liste der Rolle, Programmpfad unter dem Programmordner der Installation, kein Sandbox-Kennzeichen | ohne Konto und ohne Schlüssel; gemessen: der Kernel beendet geänderten Code (U5), runtime sperrt eingeschleuste Bibliotheken (I2) | jede Aktualisierung schreibt die Liste neu; ein Bau ohne `-o runtime` fällt durch |
| B: nur Pfad und Besitzer | Programmpfad unter einem Ordner, der root gehört und für andere nicht schreibbar ist | einfach | gemessen I1: ohne runtime lädt ein Prozess der Person fremden Code in das echte Programm; Pfad und cdhash bleiben gleich. Allein ungenügend |
| C: eigenes Zertifikat des Betreibers | feste Anforderung `certificate leaf = H"…"` über Aktualisierungen | stabil über Aktualisierungen; dieselbe Frage wie TCC in A146 | Schlüssel des Betreibers und seine Ablage; offen in A146 |
| D: Developer ID | Team-ID und Notarisierung | Standard von Apple | ausgeschlossen durch A146 |

### 5.3 Festlegung dieses Vertrags (Entscheid des Orchestrators, 16.12.2026, E2)

alt (Überschrift): „Festlegung dieses Vertrags (Empfehlung, Entscheid beim Orchestrator)“. Grund: E2 hat die Empfehlung
entschieden. Die Wege M2(a) (setgid-Rollengruppen) und M2(b) (eigene Dienstkonten) des Halter-Teils entfallen; ihr Text steht dort
als alt.

**Option A gilt für Schritt II; C bleibt der Weg, wenn A146 sich ändert.** Die Prüfung eines Rollenprogramms besteht aus
diesen Punkten, in dieser Reihenfolge (Fälle `rolle-*`):

1. Signatur messbar: `SecCodeCopyGuestWithAttributes` mit dem Audit-Token und `SecCodeCopySigningInformation` gelingen.
   Sonst Grund `rolle.unmessbar`.
2. Dynamischer Status hat `CS_VALID` (`0x1`). Sonst `rolle.ungueltig`. `SecCodeCheckValidity` ergänzt das.
3. Dynamischer Status hat `CS_RUNTIME` (`0x10000`). Sonst `rolle.ohne_runtime`. Grund: I1.
4. Dynamischer Status hat **nicht** `CS_GET_TASK_ALLOW` (`0x4`). Sonst `rolle.debugbar`.
5. Das Sandbox-Kennzeichen ist `false`. Sonst `rolle.sandbox`. Ein Rollenprogramm läuft nie unter Seatbelt.
6. Der Programmpfad (`proc_pidpath_audittoken`) liegt unter dem Programmordner der Installation, und jeder Ordner auf dem
   Weg gehört root und ist für Gruppe und andere nicht schreibbar. Sonst `rolle.ort_fremd`.
7. Der cdhash aus dem Audit-Token steht in der Liste der Rolle. Sonst `rolle.cdhash_fremd`.

Die Gründe `rolle.*` sind Gründe der Prüfung. Sie gehen in die Zeile des Aufrufers, der sie auf seinen Code abbildet
(etwa `halter.peer`, `mw.halter_unecht`, `pk.aufrufer_abgewiesen` mit `aufrufer:rolle-…`). Kein neuer Code geht an den
Harness. Die Team-ID prüft unter Option A niemand; sie ist `null`.

Die Prüfung läuft am Audit-Token, nicht an der Datei am Pfad: Der Kernel liefert den cdhash des laufenden Codes. Wird die
Datei nach dem Start ersetzt, zählt der laufende Code (hergeleitet aus `kSecCSDynamicInformation`).

### 5.4 Wer wen prüft (Annahmen, Abschnitt 8)

| Seite | prüft | woran |
|---|---|---|
| Halter | den Modellweg als Rolle | uid der Person aus `LOCAL_PEERCRED`, dann 5.3 mit der Rolle `modellweg` |
| Modellweg | den Halter als Server | Ordner und Socket gehören `_wbhalter`; uid des Servers aus `LOCAL_PEERCRED`; dann 5.3 mit der Rolle `halter` |
| Dienst und Stelle | einander | uid nach `peerkanal`; die Signatur nach 5.3, wenn der Vertrag der Seite das verlangt |
| Client eines Dienstes | den Dienst | Besitzer der Socketdatei und uid des Servers, nicht der Name; ein Vorbeleger unter anderer uid ergibt `pk.falscher_server` |

## 6. „Lauf starten“ unter macOS (Fassung 2)

### 6.1 Schritte

Schritte 0 bis 5d gelten wie in Vertrag 1 (`rust/spec/start/README.md`, „Ablauf vor dem exec“); sie laufen unter macOS
schon heute. Schritt 6 endet heute unter macOS mit 69 (Vertrag 1, „Plattformen in Fassung 1“). Unter Fassung 2 gilt:

| Schritt | Handlung | bei Fehler |
|---|---|---|
| 6a | Einschlussdatei lesen und prüfen (Stufen 1 bis 13 von Fassung 1; Stufe 13 mit `F_GETPATH`) | 69, `lauf.einschluss_fehlt` |
| 6b | Arbeitsordner auflösen (Abschnitt 3.3): Ergebnis gleich dem angegebenen Pfad, Byte für Byte unter einer aufgelösten Projektwurzel (3.4), weder gleich einem Datenordner der Werkbank noch darunter noch darüber (Sperre), ohne `"` und `\` | 69, `lauf.einschluss_fehlt` |
| 6c | `/usr/bin/sandbox-exec` prüfen (Fassung 1); Sitzungsheim mit `tmp` anlegen (0700, exklusiv); den Merkmal-Ordner der Sitzung prüfen, den der Dienst angelegt hat: `kennung` und `gegen` sind reguläre Dateien, Modus 0400, Eigentümer die Person, unter `/private/var/db/werkbank/dienst/<uid>/merkmal/<sitzung>/` (Abschnitt 8; Nachtrag 16.12.2026, alt: „Eigentümer der Dienst“) | 69, `lauf.einschluss_fehlt` |
| 6d | Wächteramt: Solange der Wächter des Dienstes nicht gebaut ist, endet dieser Schritt immer (Vertrag `dienst`, DI12 Punkt 12, Entscheid des Orchestrators, 03.12.2026). Mit dem Bau startet der Dienst unter macOS keine Sitzung ohne Wächter; der Merkmal-Ordner aus 6c belegt, dass er den Lauf kennt (Abschnitt 8) | 69, `lauf.einschluss_fehlt` |
| 6g | nur mit dem Schlüssel `ausfuhrtor` der eigenen Konfiguration, nach 6d und vor 6p: Repo der Person prüfen, beim ersten Start Anker setzen und Repo des Agenten klonen, ab dem zweiten Start Agenteneintrag, Anker, innere Repos und `fsck` im Einschluss prüfen und offene Arbeit nachholen, wie Vertrag 1, Schritt 6g; die Unterschiede unter macOS stehen in Abschnitt 6.3 (Nachtrag 16.12.2026) | 69 mit den Codes von Vertrag 1, Schritt 6g |
| 6p | nur Harness `copilot`: Paket der CLI wie Vertrag 1, Schritt 6a. Die Form unter macOS fehlt (F2-7); bis dahin endet der Schritt | 69, `lauf.einschluss_fehlt` |
| 7 | Socket-Ordner nach 3.2 anlegen; Such-Prozess starten, `{"bereit":true}` binnen 10 s | 69, `lauf.suche_fehlt` oder `lauf.suche_nicht_bereit` |
| 7a0, 7a | Zielliste und Modellweg wie Vertrag 1; der Modellweg meldet seinen Port (Abschnitt 2.2); der Starter prüft die Hörer | wie Vertrag 1; Prüfung der Hörer: 69, `lauf.einschluss_fehlt` |
| 8a | Schein erzeugen (4.2); Profil bauen, am Text prüfen, im 0700-Ordner der Sitzung als Datei 0600 exklusiv ablegen | 69, `lauf.einschluss_fehlt` |
| 8b | Selbstprüfung an den sechs Kanarien (Abschnitt 7) | 69, `lauf.einschluss_fehlt` |
| 8c | PIDs in `suche.pid` und `modellweg.pid`; Umgebung setzen (Fassung 1, 4.2 und mit dem Feld `git` Abschnitt 6.3, Punkt 4); nur die Deskriptoren 0 bis 2 und der Deskriptor 4 der Meldung bleiben offen, 4 mit close-on-exec | 69, `lauf.einschluss_fehlt` |
| 8d | `posix_spawn` von `/usr/bin/sandbox-exec -f <profil> -- <argv>`; das Kind bleibt in der Vordergrundgruppe des Terminals (kein `setsid`) | 69, `lauf.harness_fehlt` |
| 8e | `kqueue` auf das Kind mit `NOTE_EXEC` und `NOTE_EXIT`. Kommt `NOTE_EXEC`, schreibt das Programm `laeuft` an den Dienst. Kommt `NOTE_EXIT` ohne `NOTE_EXEC`, schreibt es `69 lauf.harness_fehlt` und endet mit 69. Auf der PTY steht dann schon die Zeile von `sandbox-exec` (gemessen K2); das Programm schreibt keine zweite (OPEN F2-13) | 69, `lauf.harness_fehlt` |
| 8f | warten auf das Ende des Kindes; SIGHUP und SIGTERM reicht das Programm an das Kind weiter, SIGINT und SIGQUIT nicht; Exit wie das Kind (Vertrag 1, „Elternprozess des Starters“, Punkt 5) | |

Scheitert ein Schritt nach 7, beendet das Programm Such-Prozess und Modellweg mit SIGTERM und räumt wie Vertrag 1. Der
Wächter des Dienstes räumt am Sitzungsende alles mit dem Merkmal ab (Fassung 1, „Prozessende“).

### 6.2 Das Programm bleibt Elternprozess

alt (Fassung 1, Schritt 8c): „`exec /usr/bin/sandbox-exec -f <profil> -- <argv>`“ und „Die PID bleibt also über beide exec
gleich, und das exec-Modell von Vertrag 1 hält“.

neu: Das Programm startet `sandbox-exec` als Kind (8d) und bleibt Elternprozess. Gründe:

1. Vertrag 1 hat das exec-Modell am 21.11.2026 verlassen; das Programm bleibt unter Linux Elternprozess und meldet über den
   Deskriptor 4 (`laeuft` oder eine Fehlerzeile). Fassung 2 folgt dem.
2. Den Übergang in den Harness zeigt `NOTE_EXEC` (gemessen K1). Scheitert das exec in `sandbox-exec`, endet das Kind ohne
   `NOTE_EXEC` mit 71 (gemessen K2). Der Exitcode allein trennt das nicht von einem Profil, das nicht lädt (Fassung 1,
   D18: ebenfalls 71). Das Ereignis trennt es.
3. Unter macOS gibt es weder `PR_SET_PDEATHSIG` noch einen Subreaper. Ein Trampolin wie unter Linux bringt darum nichts. Das
   Rennen „das Programm stirbt in den ersten Millisekunden“ schließt hier das Merkmal: `sandbox-exec` wendet das Profil an,
   bevor es den Harness startet; jeder Prozess, der Code des Harness ausführt, trägt das Merkmal, und der Wächter findet ihn
   (hergeleitet aus Fassung 1, D16 und „Prozessende“).

**Registrierung nach dem Start.** `kqueue` lässt sich erst nach `posix_spawn` auf das Kind setzen. Hat das Kind den Harness
in diesem Augenblick schon gestartet, käme `NOTE_EXEC` nie. Das Programm liest darum nach der Registrierung
`proc_pidpath` des Kindes: Ist der Pfad nicht mehr `/usr/bin/sandbox-exec`, gilt `NOTE_EXEC` als gesehen. Gemessen ist der
Pfad `/usr/bin/sandbox-exec` direkt nach der Registrierung in drei Läufen (K1, K2); das Rennen selbst ist nicht gemessen
(OPEN F2-8).

### 6.3 Eigener Git-Ordner des Agenten (Nachtrag 16.12.2026)

Grundlage: Vertrag 1 (`rust/spec/start/README.md`), Abschnitte „Feld `git`“ und „Eigener Git-Ordner des Agenten“ (Entscheid des
Orchestrators, 15.12.2026), und Fassung 1, Abschnitt „Eigener Git-Ordner des Agenten“ (gemessen in M-1 am 15.12.2026 mit einem
nachgestellten Starter, nicht am Produkt). Der Weg gilt unter macOS wie unter Linux. Dieser Abschnitt nennt nur, was unter macOS
anders ist. Gebaut ist davon unter macOS nichts.

**Heute.** Schritt 6 endet unter macOS vor 6g mit 69 `lauf.einschluss_fehlt` (Vertrag 1, „Plattformen in Fassung 1“). Ein
Projekt mit Ausfuhrtor startet darum unter macOS nicht (fail closed). Es braucht keinen eigenen Code wie
`lauf.ausfuhrtor_windows`, solange 6a bis 8f nicht gebaut sind. Regel: Wer 6a bis 8f baut, baut 6g im selben Zug; ohne 6g
endet ein Start mit dem Schlüssel `ausfuhrtor` unter macOS weiter mit 69, bevor ein Prozess des Harness läuft.

1. **Ort von Agenteneintrag, Sperre, `<ausgabe>` und Quarantäne.** Sie liegen wie unter Linux in `<zustand>/agenten/` (0700);
   `<zustand>` ist der Schlüssel `zustand` der eigenen Konfiguration. Regel unter macOS: `<zustand>` ist ein aufgelöster Pfad
   nach Abschnitt 3.3 (er beginnt nie mit `/tmp`, `/var` oder `/etc`), liegt außerhalb des Heims der Person und außerhalb
   jedes Pfades, den das Profil eines Laufs freigibt, und gehört der Person mit Modus 0700. Der Vorschlag gilt (Entscheid des Orchestrators, 16.12.2026) und wird gemessen (Messliste am Ende dieses Vertrags):
   `/private/var/db/werkbank/dienst/<uid>/zustand` (unter dem Ordner der Person aus dem Dienst-Teil macOS, Ordnertabelle).
   Das Profil nennt `<zustand>` nicht; `(deny default)` sperrt ihn. Nur im Lauf für das Bündel steht `<ausgabe>` darin
   (Punkt 2). Grund: Unter Linux liegt der Zustandsordner unter `/var/lib/werkbank/<nutzer>/`; diesen Ort gibt es unter macOS
   nicht, und ein Ort im Heim läge neben Pfaden, die die Person dem Agenten freigeben kann.
2. **Zeilen des Profils für den Klon.** Mit dem Feld `git` der Beschreibung (`{"objekte", "hookordner", "ausgabe"}`, Vertrag 1,
   Punkt 2) baut `Profil::bauen` genau diese Zeilen, nach der Freigabe des Arbeitsordners und vor der Sperrzeile:

   ```text
   (allow file-read* (subpath "<git>/objects"))
   (allow file-read-metadata (literal "<repo>") (literal "<git>"))
   ```

   `<git>` ist der Ordner über `objekte`, `<repo>` der Ordner des Repos der Person aus dem Feld `git` der Startdatei. Bei einem
   einfachen Repo ist `<git>` gleich `<repo>/.git`; so ist es in M-1 gemessen. Bei einem verknüpften Worktree der Person ist `<git>`
   der gemeinsame Ordner; diese Form ist unter macOS nicht gemessen (OPEN F2-16). Regeln:
   - Alle drei Pfade sind aufgelöst (Abschnitt 3.3) und in der Schreibweise der Platte. Seatbelt vergleicht wie die Platte
     (gemessen S4); ein Pfad in anderer Schreibweise würde auf einem Volume mit Unterscheidung nichts freigeben (fail closed).
   - Die zweite Zeile ist Pflicht, sobald `objekte` nicht `null` ist. Ohne sie endet `git log` mit rc 128 und `unable to
     normalize alternate object path` (gemessen, M-1).
   - Bei einer vollen Kopie (`objekte` ist `null`) fehlen beide Zeilen.
   - Nur im Lauf für das Bündel (`ausgabe` nicht `null`) kommt `(allow file-read* file-write* (subpath "<ausgabe>"))` dazu, an
     derselben Stelle.
   - Kein anderes Wort des Profils nennt einen Pfad in `<git>`. Die Prüfung am Text (Fassung 1, „Prüfung am Text“) lehnt eine
     Freigabe ab, die `<git>`, `<repo>` oder einen Ordner darüber zum Schreiben freigibt, und eine Freigabe auf `<git>` außer
     den zwei Zeilen. Sonst `BeschreibungUngueltig`.
   - Überlappt `<git>` oder `<repo>` den Arbeitsordner, das Sitzungsheim oder `<zustand>`, ist das eine Sperre nach 3.4
     (Vergleich ohne Schreibweise): `BeschreibungUngueltig`.
3. **Prüfungen auf dem Host.** Die Prüfungen am Repo der Person (Vertrag 1, Punkt 6) laufen außerhalb des Profils wie unter
   Linux. Die Prüfung `fsck` „im Einschluss“ und der Lauf für das Bündel laufen unter `sandbox-exec` mit einem Profil aus
   derselben Beschreibung. Jeder dieser kurzen Läufe bekommt das Merkmal der Sitzung (Abschnitt 4.1). Regel: Die Datei des
   Bündels prüft und kopiert der Host erst, wenn `sandbox_check` über alle eigenen Prozesse keinen Prozess mit diesem Merkmal
   mehr findet. Grund: Unter Linux sind am Ende alle Prozesse des Einschlusses beendet. Unter macOS gilt die schwächere Zusage
   (A142); ein Nachfahre des Laufs für das Bündel könnte die Datei sonst nach der Prüfung ändern. Findet die Abfrage nach der
   Frist des Wächters (5 s) noch einen Prozess, endet das Holen mit der Meldung `lauf.git_buendel`, und nichts wird geholt. Das
   Wort für `grund` legt der Bau fest (OPEN F2-15).
4. **Umgebung.** Mit dem Feld `git` gilt für den Agenten:
   - `PATH` beginnt mit den Programmordnern, dann `/Library/Developer/CommandLineTools/usr/bin`, danach `/usr/bin`, `/bin`,
     `/usr/sbin`, `/sbin` (Fassung 1, „Umgebung“). Grund: `/usr/bin/git` ist die Hülle von `xcrun` und schreibt im Profil „couldn't
     create cache file … xcrun_db“ nach stderr; das git der Command Line Tools direkt schreibt nichts (gemessen, M-1). Der Ordner
     gehört schon zu den Systempfaden des Profils (Fassung 1, „Regel für git“). alt (Fassung 2 bis 15.12.2026): nur der Verweis
     auf die Umgebung von Fassung 1.
   - Die acht Variablen `GIT_*` aus Vertrag 1, Punkt 4, mit genau diesen Werten; jede andere Variable mit `GIT_` am Anfang ist
     verboten. `GIT_ALLOW_PROTOCOL=https:ssh` ist unter macOS nicht gemessen (Fassung 1, Nachtrag 15.12.2026); die Regel gilt
     trotzdem, weil sie git nur weiter einschränkt (hergeleitet).
   - `DEVELOPER_DIR` fehlt weiter (Fassung 1, „Umgebung“).
   - Fehlen die Command Line Tools, ist `/Library/Developer/CommandLineTools/usr/bin/git` nicht ausführbar. Dann endet 6g mit 69
     `lauf.git_aufbau grund=klon`, weil auch der Klon des Hosts dieses git nimmt (Vorschlag). Ein Mac ohne Command Line Tools ist
     nicht gemessen (Fassung 1, OPEN 9).
5. **Was Seatbelt hält.** Gemessen in M-1 (Fassung 1, Punkte 3 bis 6): Der normale Ablauf läuft; Schreiben, Umbenennen, Löschen,
   harte und symbolische Verweise, andere Schreibweisen, `/System/Volumes/Data`, `/.vol`, xattr, ACL und `clonefile` gegen das
   Repo der Person sind gesperrt. Ein Baum mit `.g<U+200C>it` lehnt `fetch.fsckObjects` beim Holen ab. Diese Zusagen gelten nur
   für das Profil mit genau den Zeilen aus Punkt 2.

## 7. Selbstprüfung (sechs Kanarien)

Fassung 1 nennt vier Kanarien. alt: „eine Datei im Arbeitsordner lesen … Signal 0 an einen Prozess der Person außerhalb des
Profils“. neu, dazu:

| Kanarie | muss |
|---|---|
| 5: `connect` an einen eigenen Unix-Socket des Starters außerhalb des `path-literal` | mit EPERM scheitern (S2, U4 von Messlauf 2c) |
| 6: das Merkmal wirkt: Der Starter fragt `sandbox_check` für den Kanarienprozess unter dem Profil nach `kennung` und `gegen` | `kennung` 0, `gegen` 1 (gemessen U6 über das Audit-Token, T1 über die PID) |

Kanarie 6 prüft, dass der Wächter diesen Lauf finden wird. Ohne sie könnte ein Profil laden, dessen Merkmal-Zeile wirkungslos
ist; dann lebte jeder Prozess des Laufs nach dem Ende weiter. Ein Fehler ohne EPERM zählt weiter nicht als gesperrt.

## 8. Schnittstellen zu anderen Verträgen (Annahmen)

alt: „Ein zweiter Worker schreibt zur selben Zeit `halter`, `paket` und `dienst` für macOS. Dieser Vertrag stimmt sich nicht ab.
Er nennt, was er von dort annimmt. Weicht ein Vertrag ab, gilt dessen Wort, und dieser Vertrag bekommt einen Nachtrag.“

neu (Nachtrag 16.12.2026): Die Verträge `halter`, `paket` und `dienst` für macOS sind mit diesem abgeglichen. Die Tabelle nennt je
Zeile, was gilt, und den Ort im anderen Vertrag. Weicht ein Vertrag später ab, gilt dessen Wort, und dieser Vertrag bekommt einen
Nachtrag.

| Vertrag | Annahme dieses Vertrags |
|---|---|
| `dienst` | Abgeglichen 16.12.2026: Der Dienst-Teil macOS (`rust/spec/dienst/macos/README.md`) schreibt (1) mit Option (c) aus F2-9 fest (Dienst je Person mit `UserName` der Person) und (2) mit dem Merkmal-Ordner `/private/var/db/werkbank/dienst/<uid>/merkmal/<sitzung>/` (0700, Dateien 0400, Eigentümer die Person; D6). Damit gilt in 6c „Eigentümer die Person“. alt (6c): „Eigentümer der Dienst“; der Dienst läuft als die Person, beides ist dieselbe uid. Der alte Text der Annahme: (1) Der Dienst hält das Wächteramt (Fassung 1). Er läuft unter der Kennung der Person oder als root, denn nur dann darf er Prozessen der Person ein Signal senden (hergeleitet aus `kill(2)`). Läuft er unter einem eigenen Konto, braucht das Wächteramt einen Teil unter der Person (OPEN F2-9). (2) Er legt `merkmal/<sitzung>/kennung` und `gegen` (0400) vor dem Start des Programms an und löscht sie erst nach dem Aufräumen. (3) Er nennt dem Programm den Pfad über die Startdatei oder seine Konfiguration, nie über die Umgebung. (4) Er beendet am Sitzungsende Such-Prozess und Modellweg über `suche.pid` und `modellweg.pid`. (5) Sein Socket für die Meldung hat höchstens 103 Byte. |
| `halter` | (1) Der Halter läuft unter `_wbhalter`; Ordner und Socket gehören diesem Konto. Der Modellweg der Person muss den Ordner durchqueren und den Socket verbinden dürfen. Abgeglichen 16.12.2026 (E5): Ordner `/private/var/db/werkbank/halter-socket` `_wbhalter:_wbnutzer` genau 0750, Socket 0660 mit der Gruppe `_wbnutzer`, angelegt über `peerkanal` mit `ordner_gruppe` (Halter-Teil, Abschnitt 4; `peerkanal`, Nachtrag 16.12.2026). alt: „Modus und Gruppe legt der Halter-Vertrag fest (OPEN F2-14)“. (2) Er prüft den Modellweg nach 5.3 als Rolle `bruecke` des Halter-Vertrags (Halter-Teil, Abschnitt 5; E2). (3) Sein Socketpfad hat höchstens 103 Byte (44 Byte, Halter-Teil, Abschnitt 4). (4) Das Profil nennt ihn nicht (Abschnitt 1). |
| `paket` | (1) Die Programme liegen in einem Ordner, der root gehört und für andere nicht schreibbar ist. (2) Jedes Rollenprogramm ist ad-hoc mit Hardened Runtime signiert (`codesign -s - -o runtime`), ohne `get-task-allow`. (3) Die cdhash-Liste je Rolle (5.3, Punkt 7) ist eine Datei, die root gehört, Modus 0644. Abgeglichen 16.12.2026: Der Bau schreibt sie in die Nutzlast als `/Library/Werkbank/share/rollen-cdhash.json` (Paket-Teil C2, Entscheidung 8). alt: „Der Installer schreibt die cdhash-Liste“. (4) `/usr/bin/sandbox-exec` liefert macOS; das Paket bringt keinen Ersatz. |
| `modellweg` | Abschnitt 17b dort (Nachtrag 04.12.2026): Eingang ohne Weiterreicher, Entscheidung 4.3, Rolle nach 5.3 |
| `peerkanal` | Abschnitt „Nachtrag 04.12.2026: macOS-Seite“ dort: Audit-Token, pidversion, Programm, Signatur, Sandbox-Kennzeichen. Dazu „Nachtrag 16.12.2026“ dort (E5): `ordner_gruppe` unter macOS mit Ordner genau 0750 und Socket 0660; die Felder `cdhash`, `runtime` und `debugbar` sind die Form für den Bau (E2) |
| Vertrag 1 (`start`) | die Schritte 6a bis 8f unter macOS ersetzen dort „Schritt 6 endet immer mit 69“, sobald gebaut; die stderr-Zeile und die Codes bleiben |

## 9. Sicherheitszusagen (Eigenschaften M18 bis M31)

Jede Eigenschaft hat einen Außentest `mac-m<n>-fall` und eine Gegenprobe `mac-m<n>-gegenprobe`. Die Gegenprobe baut die
Schwäche ein und muss rot werden. M1 bis M17 gelten aus Fassung 1 weiter.

| | Eigenschaft | Anforderung | Stand |
|---|---|---|---|
| M18 | Jeder Socketpfad des Produkts hat höchstens 103 Byte, auch mit einem Heim von 60 Zeichen und einer Sitzung von 64 Zeichen; der Dienst startet | A149 | Grenze gemessen (S1); Ort hergeleitet (3.2) |
| M19 | Jede Pfadgrenze vergleicht den aufgelösten Pfad: `/tmp/x` statt `/private/tmp/x` und ein Verweis folgen der Grenze des Ziels | A149 | `F_GETPATH` gemessen (F1); Profilregel S2, S3 gemessen |
| M20 | Ein zweiter Name, der sich nur in der Schreibweise unterscheidet, entsteht nicht; nichts wird über einen fremden Namen gelöscht | A149 | gemessen S5, S6 |
| M21 | Der Agent erreicht den Socket des Halters nicht, gleich in welchem Ordner er liegt | A142 | hergeleitet aus U4 (Messlauf 2c), S2 |
| M22 | Der Agent öffnet keinen Unix-Socket außer dem Such-Socket seiner Sitzung | A142 | gemessen U2, U4 (Messlauf 2c) |
| M23 | Der Modellweg beantwortet nur den Agenten mit Schein und Merkmal; A143 (1), (2), (3) | A143 | Bausteine gemessen (T1 bis T3); Modellweg nicht gebaut |
| M24 | Ein Schein eines beendeten Laufs wirkt nicht; A143 (4) | A143 | hergeleitet |
| M25 | Ein Client, der vor der Prüfung endet, ist keinem Prozess zugeordnet und wird abgelehnt; A143 (5) | A143 | gemessen T4, U4 |
| M26 | Die Kennung am Unix-Socket stimmt in 100 von 100 Verbindungen aus zwei Konten; ein drittes Konto wird abgewiesen | A143 | ein Konto gemessen (U1); zwei Konten nicht |
| M27 | Ein Prozess, der den Socketpfad eines Dienstes vor ihm belegt, fällt auf: Der Dienst startet nicht unbemerkt, der Client lehnt ab | A143 | hergeleitet aus `peerkanal` S1, S10 |
| M28 | Ein Rollenprogramm mit fremdem cdhash, ohne Hardened Runtime oder mit eingeschleustem Code wird abgewiesen | A143, A146 | gemessen U3, U5, I1, I2 |
| M29 | Netz: der eigene Port über `127.0.0.1` und `[::1]` erreichbar; Q, R, `1.1.1.1` und der Namensdienst nie; nach dem Tod des Wächters Q nie; keine Ausnahme im System | A145 | gemessen (Fassung 1 und Messlauf 4); Ausnahme im System hergeleitet |
| M30 | Der Übergang in den Harness ist erkannt: `laeuft` nur nach `NOTE_EXEC`; ein gescheitertes exec meldet `lauf.harness_fehlt` | A142 | gemessen K1, K2 |
| M31 | Ohne gebauten Wächter oder ohne wirkendes Merkmal startet kein Lauf (fail closed) | A142 | hergeleitet; Kanarie 6 gemessen als U6 |

## 10. Mutanten für den Bau

Je Mutant muss mindestens ein Fall rot werden: Profil mit `/tmp`-Form eines Pfades; Socket-Ordner unter dem Heim; Länge
des Sockets nicht geprüft; Freigabe mit Vergleich ohne Schreibweise; Sperre mit Byte-Vergleich; Python-artiges `realpath`
ohne Schreibweise der Platte; `unlink` vor `bind`; Weiterreicher vor dem Modellweg; Modellweg prüft nur den Schein; Modellweg
prüft nur das Merkmal; Merkmal nur mit `kennung` ohne `gegen`; `p_uniqueid` nicht verglichen; Zuordnung mit mehr als einem
Treffer angenommen; Schein ohne feste Zeit verglichen; Rollenprüfung ohne `CS_RUNTIME`; Rollenprüfung an der Datei statt am
Audit-Token; `laeuft` vor `NOTE_EXEC`; Kanarie 6 übersprungen; Start ohne gebauten Wächter.

Nachtrag 16.12.2026 (Abschnitt 6.3): Profil mit dem Feld `git` ohne die Zeile `file-read-metadata`; Freigabe auf ganz `<git>`
statt auf `<git>/objects`; Pfad von `<git>` nicht aufgelöst; `<zustand>` im Profil freigegeben; Bündel geprüft, während ein
Prozess mit dem Merkmal noch lebt; `PATH` mit `/usr/bin` vor den Command Line Tools; eine neunte Variable `GIT_*` zugelassen.

## 11. Prüfbarkeit der Fälle

`pruefen.py` prüft: Paarung, `"fassung": 2` je Datei, das Schema, die Fälle `profil` gegen den Referenzbau (Fassung 1 mit
den Ablehnungen aus Abschnitt 1), `grenze`, `sockpfad`, `entscheid` und `rolle` gegen Referenzen nach diesem Text, die
stderr-Zeilen der Fälle `aufruf` gegen Vertrag 1, und je Eigenschaft M18 bis M31 genau einen Fall und eine Gegenprobe mit
Anforderung und Beleg. Erst mit dem Bau prüfbar sind die Fälle `aufruf` und `mac`.

```sh
python3 -I rust/spec/macos-einschluss/fassung-2/bau-faelle.py
<python mit jsonschema> -I rust/spec/macos-einschluss/fassung-2/pruefen.py   # Exit 0 bei 0 Fehlern; ohne jsonschema Exit 2
```

## 12. Prüfgerät und Reihenfolge (Nachtrag 16.12.2026, E3)

Entscheid des Orchestrators, 16.12.2026: Zuerst wird nur gebaut und gemessen, was ohne root geht. Was root, ein zweites Konto oder
eine macOS-VM braucht, bleibt im Vertrag und trägt die Marke **braucht Prüfgerät**. Prüfgerät ist ein frischer Klon einer
macOS-VM, Gast 26.x: je Lauf neu, danach gelöscht, genau ein Gast zur Zeit, darin root und zwei Konten. Damit sind auch Halter,
pkg und launchd unter `_wbhalter` messbar. Gemessen wird zuerst nur unter 26 (F2-17).

| Teil | ohne root, eigenes Konto | braucht Prüfgerät |
|---|---|---|
| Fälle `profil`, `grenze`, `sockpfad`, `entscheid`, `rolle` (Abschnitt 11) | ja, gegen Referenz und Bau | |
| Profilbau, Kanarien, `sandbox-exec` als Kind, `kqueue` (6.1, 6.2, 7) | ja | |
| Modellweg mit Schein und Merkmal je Verbindung (4.3) | ja (eigene uid, Messlauf 4 ohne root) | |
| `peerkanal` zweite Stufe: Audit-Token, Signatur, Sandbox-Kennzeichen (Nachtrag 04.12.2026 dort) | ja, mit einem Konto | Prüfung aus einem fremden Konto (F2-11) |
| Fälle `aufruf` | ja für 6a bis 8f mit einem nachgestellten Dienst unter der Person | mit dem Dienst als launchd-Daemon |
| Fälle `mac`: M18 bis M25, M28 bis M31 | ja | M21 mit dem Halter unter `_wbhalter` |
| M26 (zwei Konten), M27 mit fremder uid | | ja |
| Halter unter `_wbhalter`, Paket, launchd-Dienste (Halter-, Paket- und Dienst-Teil macOS) | Fälle der Ordner `macos/` gegen ihre Referenz | ja, alle Außentests |
| F2-2 (andere Fassungen), F2-4, F2-10, F2-11, F2-17 | | ja |
| F2-5, F2-6, F2-8, F2-16, F2-18, F2-19 | ja | |

## 13. Stand des Baus (Nachtrag 16.12.2026)

Gebaut ist der reine Kern des Profils im Crate `einschluss`, Modul `seatbelt` (`src/seatbelt.rs`, `src/seatbelt/`). Er läuft auf
jedem System und startet nichts. Nachtrag 21.12.2026: Gebaut sind dazu 8a, 8b (Selbstprüfung mit den sechs Kanarien aus Abschnitt
7), 8d und 8e im Modul `mac` des Crates `einschluss` sowie 6c und 6d im Crate `lauf`; Bau und Messung stehen in Fassung 1,
Abschnitt „Bau des Starts“. Nicht gebaut sind 6a, 6b und 6g unter macOS, 7 und 7a (Such-Socket nach 3.2, Modellweg mit Port nach
2.2), 8c, 8f und der Wächter; Schritt 6 endet unter macOS darum weiter mit 69, jetzt nach 6d. alt: „Der Aufruf (Schritte 6a bis
8f) ist nicht gebaut; Schritt 6 endet unter macOS weiter mit 69.“

| Teil | Stelle | Fälle |
|---|---|---|
| Profilbau nach Fassung 2: Ablehnungen aus Abschnitt 1, danach der Bau von Fassung 1 | `seatbelt::bauen` | `profil-*` dieser Fassung |
| Profilbau nach Fassung 1 allein (die Fälle von Fassung 1 nennen den alten Ort des Such-Sockets) | `seatbelt::bauen_fassung_1` | `../faelle/profil-*` |
| Prüfung am Text (Fassung 1, „Prüfung am Text“), dazu: kein `subpath` einer Regel `allow` auf dem Heim oder darüber | `seatbelt::text_pruefen` | `../faelle/profiltext-*` |
| Feld `git` (Abschnitt 6.3, Punkte 2 und 4) | in `seatbelt::bauen` | `profil-git-*` (OPEN F2-15, Teil `profil`) |
| Pfadgrenze mit Richtung (3.4) | `seatbelt::grenze` | `grenze-*` |
| Pfad des Such-Sockets (3.2) | `seatbelt::such_socket_pfad` | `sockpfad-*` |

Der Falltreiber ist `rust/crates/einschluss/tests/seatbelt_faelle.rs`. Festlegungen des Baus:

1. **Form des Feldes `git` unter macOS:** `{"repo", "objekte", "hookordner", "ausgabe"}`. `repo` ist `<repo>` aus dem Feld `git` der
   Startdatei; `objekte` und `ausgabe` dürfen `null` sein. `objekte` endet mit `/objects`, sonst `BeschreibungUngueltig`.
2. **Sperren des Feldes `git`** (Vergleich ohne Schreibweise, 3.4): `<repo>` und `<git>` überlappen keine Freigabe (Arbeitsordner,
   Sitzungsheim, Programmordner, Ausgabe, Systempfade) und nicht den Hookordner. Sonst `BeschreibungUngueltig`. Die Prüfung läuft an der
   Beschreibung, nicht am Text.
3. **Die Ausgabe ist eine Freigabe** für die Stufen 2 und 3 von Fassung 1. Liegt sie in einem geschützten Ordner, ist das
   `Ueberlappt`, weil die Sperrzeile sie sonst wieder schlösse. Der Vorschlag für `<zustand>` aus 6.3, Punkt 1 darf darum nicht in
   `geschuetzt` stehen.
4. **`PATH` mit dem Feld `git`:** Er enthält `/Library/Developer/CommandLineTools/usr/bin`, und zwar vor `/usr/bin`, falls `/usr/bin`
   darin steht. Sonst `BeschreibungUngueltig`. Die acht Variablen `GIT_*` prüft der Bau nicht; die Beschreibung trägt sie nicht.
5. **Vergleich ohne Schreibweise:** NFD, Unicode-Casefold, NFD, wie die Referenz. Er gilt im Bau für jede Sperre und für `TMPDIR`
   im Sitzungsheim (wie die Referenz von Fassung 1).

Die Referenz `pruefen.py` dieser Fassung baut das Feld `git` in derselben Reihenfolge wie der Bau: zuerst die Form (Stufe 1), dann
die Stufen 2 und 3 von Fassung 1 mit der Ausgabe als letzter Freigabe, dann die Sperren aus Punkt 2, dann die Zeilen nach der
Freigabe des Arbeitsordners. Am Ende prüfen Bau und Referenz zusätzlich zu Fassung 1, dass kein `subpath` einer Regel `allow` auf
dem Heim oder darüber liegt (`ueber_heim_pruefen`), sonst `BeschreibungUngueltig`. Mit dem Feld `git` trifft das ein `objekte`, das
gleich dem Heim ist oder es enthält; der Fall `profil-git-objekte-ueber-heim` deckt die Stelle.

Offen für Schritt 4 (Aufruf, nicht Profil):

- **Die acht Variablen `GIT_*`** (6.3): Die Beschreibung trägt sie nicht, der Bau des Profils prüft sie nicht. Der Mutant „neunte
  Variable“ braucht die Prüfung der Umgebung im Aufruf. Marke: OPEN.
- **Das Wort für `grund`** (6.3, Punkt 3; F2-15): Es gehört zum Aufruf (Bündel nach der Frist), nicht zum Profil. Marke: OPEN.

## OPEN

Nachtrag 16.12.2026 (E4): Die Punkte F2-1, F2-2, F2-3, F2-7, F2-9, F2-12, F2-13, F2-14 und F2-17 sind entschieden (Entscheid
des Orchestrators, 16.12.2026) und tragen keine Marke **OPEN** mehr; ihre geltende Fassung steht je Punkt. F2-15 und F2-16 sowie
die übrigen Punkte unter dieser Überschrift bleiben **OPEN**. Punkte, die nur eine Messung klärt, tragen „ohne root“ oder „braucht Prüfgerät“ (Abschnitt 12).

- **F2-1 „Socket der Stelle“.** A142 und A145 nennen den Socket der Stelle; die Stelle hat für den Agenten keinen Kanal.
  Dieser Vertrag liest den Such-Socket. Entschieden (Entscheid des Orchestrators, 16.12.2026): der Such-Socket, kein Kanal zur
  Stelle. alt: „Frage an den Orchestrator: Soll der Agent je einen Kanal zur Stelle bekommen? Dann braucht das Profil einen
  zweiten `path-literal`, und M22 ändert sich.“
- **F2-2 Abgebildete Form auf dem eigenen Port.** Auf 26.5.1 gesperrt, auf 27.2.1 erreichbar (N21, N21b). Messvorschlag:
  dieselbe Probe auf jeder unterstützten Version in der VM (A150), mit Hörer nur auf `127.0.0.1`, nur auf `[::1]` und auf
  beiden; dazu ein Hörer mit `IPV6_V6ONLY` aus. Entschieden (Entscheid des Orchestrators, 16.12.2026): keine Zusage hängt an der abgebildeten Form auf dem
  eigenen Port; auf fremden Ports bleibt sie gesperrt. Diese Fassung ist ohne root messbar, jede andere braucht
  Prüfgerät.
- **F2-3 „Fester Port“.** Der Vertrag liest A145 als „fest für den Lauf“. alt: „Bestätigung durch den Orchestrator nötig.“ Ein
  Port für alle Sitzungen hebt M5 auf. Entschieden (Entscheid des Orchestrators, 16.12.2026): fest für die Dauer des Laufs,
  Port vom System.
- **F2-4 Aufräumen im Nutzer-Temp-Ordner.** Messvorschlag: in der VM einen Socket unter `<T>wbs/` anlegen, die Uhr der VM
  vier Tage vorstellen, neu starten und den Socket suchen; ebenso ohne Neustart nach `periodic daily`. Verschwindet er,
  hält der Such-Prozess einen offenen Deskriptor auf den Ordner und prüft je Stunde (Vorschlag). Braucht Prüfgerät.
- **F2-5 Volume mit Unterscheidung der Schreibweise.** Messvorschlag ohne root: `hdiutil create -fs "Case-sensitive APFS"`
  in einem eigenen Ordner, `hdiutil attach -nobrowse -mountpoint <eigener Ordner>`; dort `Projekte` und `projekte` anlegen
  und `F_GETPATH`, Seatbelt-`subpath` und die Grenze aus 3.4 messen. Nicht gemessen, weil das Einhängen eines Volumes nicht
  zu den erlaubten Messungen dieses Auftrags gehörte. Ohne root messbar.
- **F2-6 Private Schnittstellen.** `sandbox_check`, `sandbox_check_by_audit_token` und `PROC_PIDUNIQIDENTIFIERINFO` stehen
  nicht im öffentlichen SDK (geprüft: `sandbox.h`, `proc_info.h` des SDK von Xcode auf diesem Mac). Fallen sie weg, schließt
  Kanarie 6 den Start. Ersatz für `p_uniqueid`: `pbi_start_tvsec` und `pbi_start_tvusec` aus `PROC_PIDTBSDINFO` (öffentlich,
  gemessen lesbar in U1). Ohne root messbar.
- **F2-7 Copilot unter macOS.** Vertrag 1, Schritt 6a entpackt das Paket im kleinen Einschluss unter Linux. Die Form unter
  macOS (eigenes kleines Profil mit nur dem Cache-Ordner beschreibbar) ist nicht gemessen. Bis dahin endet 6p. Entschieden (Entscheid des Orchestrators, 16.12.2026): 6p endet mit 69. Ohne root messbar.
- **F2-8 Rennen bei der Registrierung von `kqueue`.** Messvorschlag: 10 000 Starts von `sandbox-exec -- /usr/bin/true`
  unter Last; zählen, wie oft der Pfad nach der Registrierung schon nicht mehr `sandbox-exec` ist, und ob dann je ein
  `NOTE_EXEC` fehlt, obwohl der Harness lief. Ohne root messbar.
- **F2-9 Konto des Wächters.** Läuft der Dienst unter einem eigenen Konto (A147: launchd-Dienste unter
  `/Library/LaunchDaemons`), darf er Prozessen der Person ohne root kein Signal senden. Optionen: (a) der Dienst läuft als
  root und senkt sich je Sitzung; (b) ein Teil des Wächters läuft als launchd-Agent der Person; (c) der Dienst läuft je Person
  mit `UserName` der Person. Entschieden im Vertrag `dienst`: Option (c); Messvorschlag: `kill(pid, 0)` und `sandbox_check(pid)` aus
  einem Prozess unter einem zweiten Konto gegen einen Prozess der Person in der VM.
  Nachtrag 16.12.2026: beantwortet durch den Dienst-Teil macOS (`rust/spec/dienst/macos/README.md`, Einleitung und Plists): Der
  Dienst läuft je Person als launchd-Daemon mit `UserName` der Person, also Option (c). Damit darf er Prozessen der Person ein
  Signal senden (hergeleitet aus `kill(2)`). Offen bleibt nur die Messung am Daemon; sie braucht Prüfgerät.
- **F2-10 Zwei Konten.** M26 verlangt 100 Verbindungen aus zwei Konten und ein drittes Konto. Messvorschlag in der VM mit drei
  lokalen Konten; auf diesem Mac nicht messbar ohne neue Konten. Braucht Prüfgerät.
- **F2-11 Option A in der Praxis.** Nicht gemessen: ein Rust-Programm des Produkts mit `codesign -s - -o runtime` (Startzeit,
  Laden der Systembibliotheken), die Prüfung aus einem Prozess unter `_wbhalter` gegen einen Prozess der Person (darf ein
  anderes Konto `SecCodeCopyGuestWithAttributes` mit dem Audit-Token rufen?) und die Wirkung von TCC auf die Rollenprogramme.
  Messvorschlag in der VM mit einem zweiten Konto. Signieren und Startzeit sind ohne root messbar; die Prüfung aus `_wbhalter`
  braucht Prüfgerät.
- **F2-13 Fremde Zeile auf der PTY.** Scheitert das exec in `sandbox-exec`, schreibt `sandbox-exec` selbst eine Zeile
  `sandbox-exec: execvp() of '<pfad>' failed: …` auf die PTY (gemessen K2). Vertrag 1 verlangt genau eine Zeile in fester
  Form. Optionen: (a) als Grenze hinnehmen, weil der Starter den Harness vorher prüft und der Fall nur im Rennen entsteht;
  (b) stderr des Kindes bis `NOTE_EXEC` auf eine Pipe legen und danach auf die PTY umstellen (unter macOS ohne Hilfe des
  Kindes nicht möglich, hergeleitet). Empfehlung (a). Der Pfad in der Zeile ist der Pfad des Harness, kein Geheimnis.
  Entschieden (Entscheid des Orchestrators, 16.12.2026): (a).
- **F2-14 Rechte am Socket des Halters.** Unter `_wbhalter` kann der Ordner des Sockets nicht 0700 sein, sonst erreicht der
  Modellweg der Person ihn nicht. Optionen: (a) Ordner 0711 und Socket 0666, die Rolle allein aus der Prüfung nach 5.3;
  (b) Ordner 0750 und Socket 0660 mit einer Gruppe, in der nur Personen mit Halterweg stehen. Empfehlung (b), weil ein
  Prozess ohne die Gruppe dann schon am `connect` scheitert. Das Profil sperrt den Ort in
  beiden Fällen über `deny default` (Abschnitt 1). Nachtrag 16.12.2026: Der Halter-Teil hat (b) übernommen; die Form entsteht über
  `peerkanal` mit `ordner_gruppe` (E5, Abschnitt 8). Entschieden (Entscheid des Orchestrators, 16.12.2026): (b), Ordner 0750 und Socket 0660 mit der Gruppe
  `_wbnutzer`. Die Messung MH4 braucht Prüfgerät.
- **F2-12 Zeichen oder Byte.** A149 sagt „103 Zeichen“; der Vertrag zählt Byte. Entschieden (Entscheid des Orchestrators, 16.12.2026): Byte in UTF-8.
  alt: „Bestätigung durch den Orchestrator, dass Byte gemeint sind.“
- **F2-15 Fälle zu Abschnitt 6.3** (Nachtrag 16.12.2026). Neue Fälle der Form `profil` (Feld `git` mit geteiltem Klon, voller
  Kopie und Bündel; jede Gegenprobe aus Abschnitt 10, Nachtrag) und der Form `aufruf` (6g unter macOS) fehlen noch, weil der
  Generator in diesem Zug nicht lief. Ebenso fehlt das Wort für `grund`, wenn nach der Frist noch ein Prozess mit dem Merkmal
  lebt (6.3, Punkt 3). Vorschlag: ein eigenes Wort `lebt`, damit die Meldung den Fall von einer falschen Datei trennt.
- **F2-16 Verknüpfter Worktree der Person unter macOS.** M-1 hat nur ein einfaches Repo gemessen (`<git>` gleich `<repo>/.git`).
  Ob git im Profil bei einem gemeinsamen Ordner außerhalb von `<repo>` dieselben zwei Zeilen braucht oder zusätzlich
  `file-read-metadata` auf weitere Ordner, ist nicht gemessen. Messvorschlag ohne root: M-1 mit einem verknüpften Worktree als
  Repo der Person wiederholen.
- **F2-17 macOS 26 und 27** (Nachtrag 16.12.2026, Entscheid des Orchestrators zu E3). Ob die Profile unter macOS 26 und 27 gleich
  wirken, ist nicht gemessen. Messlauf 4 und M-1 liefen unter 27.2.1, Fassung 1 unter 26.5.1; N21 und N21b zeigen schon einen
  Unterschied. Entschieden (Entscheid des Orchestrators, 16.12.2026): nicht zugesagt; gemessen wird zuerst nur unter 26, auf dem Prüfgerät.
  Die Messung braucht Prüfgerät.
- **F2-18 Metadaten über dem Repo der Person** (Nachtrag 16.12.2026). Der Bau gibt `file-read-metadata` nur für die Ordner über
  Arbeitsordner, Sitzungsheim und Programmordnern frei; ob git ohne Metadaten der Ordner über `<repo>` läuft, wenn `<repo>`
  außerhalb dieser Ordner liegt, ist nicht gemessen. Messvorschlag ohne root: M-1 mit einem Repo der Person außerhalb des Heims
  wiederholen. Schritt 4 entscheidet nach der Messung. Marke: OPEN.
- **F2-19 Ort des Hookordners** (Nachtrag 16.12.2026). Der Bau gibt den Hookordner nicht frei; der Hook läuft im Lauf nur, wenn
  der Ordner in einem lesbaren Ort liegt (Programmordner oder Systempfad), und das ist nicht gemessen. Unter Windows setzt der Bau
  einen leeren Ordner der Person als `hooksPath` (Angabe des Orchestrators, 16.12.2026); für macOS ist das noch nicht entschieden.
  Messvorschlag ohne root: M-1 mit `core.hooksPath` auf einem Ordner im Programmordner und auf einem leeren Ordner der Person
  wiederholen. Schritt 4 entscheidet nach der Messung. Marke: OPEN.

## Messliste fuer das Pruefgeraet

Prüfgerät: frischer Klon einer macOS-VM, Gast 26.x, ein Gast, root und zwei Konten (Abschnitt 12). Gemessen wird zuerst nur
unter 26 (F2-17). Jede Zeile nennt den Punkt, was gemessen wird und in welchem Vertrag die Stelle steht.

| Kennung | Was gemessen wird | Stelle |
|---|---|---|
| F2-7 | Die Form von 6p unter macOS: eigenes kleines Profil mit nur dem Cache-Ordner beschreibbar. Bis zur Messung endet 6p mit 69. Ohne root messbar. | Dieser Vertrag, F2-7 und Schritt 6p (6.1) |
| F2-9 am Daemon | `kill(pid, 0)` und `sandbox_check(pid)` aus dem Daemon unter dem `UserName` der Person gegen einen Prozess der Person in der VM. | Dieser Vertrag, F2-9; `rust/spec/dienst/macos/README.md` (Abschnitt OPEN) |
| D3 | `ProcessType` `Interactive` gegen `Standard`: derselbe Bau zweimal, ein Lauf mit fester Rechenlast, Laufzeit vergleichen. | `rust/spec/dienst/macos/README.md`, D3 und Tabelle der Außentests |
| M3 | Ob `konten` und die Mitglieder von `_wbnutzer` nach einer Installation ohne Eingabe gleich sind; `werkbank-pruefen` meldet eine Abweichung. | `rust/spec/halter/macos/README.md`, M3; `rust/spec/paket/macos/README.md`, P3 |
| M5 | Welcher Code eine cdhash-Liste mit doppeltem cdhash meldet (vorläufig `halter.ablage_rechte`, Exit 78), und ob `halter.konto` ins Register von Vertrag 5 kommt. | `rust/spec/halter/macos/README.md`, M5 und Abschnitt 5 |
| P3 | Konto der Person bei stiller Installation: `stat -f %u /dev/console` in `postinstall` bei Installation über `installer` im Terminal, über `ssh` und vor der Anmeldung; erwartet die uid der Person, die uid der Person an der Konsole und 0. | `rust/spec/paket/macos/README.md`, P3; `rust/spec/dienst/macos/README.md`, D5 |
| M1 | Die Ablage liegt als Datei unter `_wbhalter`, 0600, und ein Agent gleicher Kennung liest sie nicht; dieselbe Aussage auf allen drei Systemen (hergeleitet). | `rust/spec/halter/macos/README.md`, M1 (Abschnitt 1, Punkt 1) |
| F2-3 | Ein Port vom System je Lauf: zwei Läufe unter zwei Konten erhalten je einen eigenen Port, und das Profil gibt nur diesen frei (hergeleitet: ein Port für alle Sitzungen hebt M5 auf). | Dieser Vertrag, F2-3 und Abschnitt 2.1 |
| D4 | Läufe alter Dienste leben nach `kill -9` bis zum ersten erfolgreichen Start weiter (hergeleitet aus A142, schwächere Zusage). | `rust/spec/dienst/macos/README.md`, D4 und MD3 |
| P8 | Ob der Windows-Befehl für Konten unter macOS dieselbe Form und Grenze wie `halter.json` schreibt; erst messbar, wenn der Befehl im Paketvertrag steht (hergeleitet). | `rust/spec/paket/macos/README.md`, P8 |
| `<zustand>` | Der Ort `/private/var/db/werkbank/dienst/<uid>/zustand` (Vorschlag gilt): gehört der Person mit Modus 0700, und das Profil eines Laufs sperrt ihn (`(deny default)`). | Dieser Vertrag, 6.3 Punkt 1 |
